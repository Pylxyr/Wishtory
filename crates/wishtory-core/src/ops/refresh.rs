//! Downloading a history and saving it.

use crate::{
    authkey,
    db::{AccountPulls, Db, SyncMarks},
    error::AppError,
    fetch::{self, Fetched, Report},
    logging::Level,
    models::Game,
};
use tokio_util::sync::CancellationToken;

/// How many cached history links are tried before giving up (each failed try is one cheap request).
const MAX_LINK_TRIES: usize = 4;

/// A download that was saved.
pub struct Refreshed {
    pub game: Game,
    pub uid: String,
    pub fetched: usize,
    /// Ids of the pulls that were not saved before.
    pub added: Vec<String>,
    /// Present when something is missing; the saved part is still usable.
    pub warning: Option<String>,
}

/// What a refresh works with besides the game.
pub struct Refresh<'a> {
    pub db: &'a Db,
    /// Read everything the server still has instead of stopping where the saved history is complete.
    pub full: bool,
    pub report: Report<'a>,
    pub cancel: &'a CancellationToken,
}

impl Refresh<'_> {
    /// With a link the person pasted.
    pub async fn from_link(&self, game: Game, url: &str) -> Result<Refreshed, AppError> {
        self.say("Checking your link…".into());
        wlog!(
            Level::Debug,
            "{}: fetching with a pasted link",
            game.as_str()
        );
        let fetched = self
            .download(game, url)
            .await
            .inspect_err(|e| wlog!(Level::Warn, "{}: fetch failed: {e}", game.as_str()))?;
        self.save(game, fetched).await
    }

    /// Reads the game's cache (read-only), then tries the cached links newest first until one is still valid. A stale
    /// link can sit in front of a fresh one in the cache file.
    pub async fn from_game(&self, game: Game) -> Result<Refreshed, AppError> {
        self.say("Looking for your game's cache…".into());
        wlog!(
            Level::Debug,
            "{}: reading the game's cache (read-only)",
            game.as_str()
        );
        let urls = self
            .db
            .run(move |_| authkey::extract_all(game))
            .await
            .inspect_err(|e| wlog!(Level::Warn, "{}: cache read failed: {e}", game.as_str()))?;
        wlog!(
            Level::Debug,
            "{}: {} cached history link(s) found (trying up to {MAX_LINK_TRIES})",
            game.as_str(),
            urls.len()
        );
        let tries = urls.len().min(MAX_LINK_TRIES);
        self.say(format!(
            "Found {tries} saved link{}. Checking the latest…",
            if tries == 1 { "" } else { "s" }
        ));
        let mut last = AppError::HistoryPageNotOpened;
        for (i, url) in urls.into_iter().take(MAX_LINK_TRIES).enumerate() {
            if i > 0 {
                self.say(format!(
                    "That link expired. Trying the next one ({} of {tries})…",
                    i + 1
                ));
            }
            match self.download(game, &url).await {
                Ok(fetched) => {
                    wlog!(Level::Debug, "{}: link {} accepted", game.as_str(), i + 1);
                    return self.save(game, fetched).await;
                }
                Err(AppError::AuthExpired) => {
                    wlog!(
                        Level::Debug,
                        "{}: link {} has expired",
                        game.as_str(),
                        i + 1
                    );
                    last = AppError::AuthExpired;
                }
                Err(e) => {
                    wlog!(Level::Warn, "{}: fetch failed: {e}", game.as_str());
                    return Err(e);
                }
            }
        }
        wlog!(
            Level::Warn,
            "{}: no usable history link ({last})",
            game.as_str()
        );
        Err(last)
    }

    fn say(&self, message: String) {
        (self.report)(message, None);
    }

    async fn download(&self, game: Game, url: &str) -> Result<Fetched, AppError> {
        // One small query; it runs while the first page is being processed.
        let known = |uid: &str| {
            if self.full {
                SyncMarks::new()
            } else {
                self.db.sync_marks(game, uid).unwrap_or_default()
            }
        };
        fetch::fetch_all(game, url, self.report, &known, self.cancel).await
    }

    /// Saves a finished download, which is no longer cancelled: either all of it is saved or nothing.
    async fn save(&self, game: Game, fetched: Fetched) -> Result<Refreshed, AppError> {
        let Fetched {
            uid,
            timezone,
            pulls,
            marks,
            warning,
        } = fetched;
        self.say(format!("Saving {} pulls to this PC…", pulls.len()));
        let block = AccountPulls {
            game,
            uid,
            tz: timezone,
            pulls,
        };
        self.db
            .run(move |db| {
                let saved = db.save_download(&block, &marks)?;
                wlog!(
                    Level::Info,
                    "{}: saved UID {} ({} fetched, {} new, {} repeated from a file)",
                    game.as_str(),
                    block.uid,
                    block.pulls.len(),
                    saved.added.len(),
                    saved.repeats_removed
                );
                Ok(Refreshed {
                    game,
                    uid: block.uid,
                    fetched: block.pulls.len(),
                    added: saved.added,
                    warning,
                })
            })
            .await
    }
}
