//! Downloading a history and saving it.

use crate::{
    authkey,
    db::{AccountPulls, Db, Ticket},
    error::AppError,
    fetch::{self, Fetched, Known, Report},
    logging::Level,
    models::Game,
};
use std::collections::VecDeque;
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
    /// Second copies of a pull, saved from a file, that the game's own list exposed.
    pub repeats_removed: usize,
    /// Present when something is missing; the saved part is still usable.
    pub warning: Option<String>,
    /// The copy of the history from before, when saved pulls were changed or removed.
    pub safety_copy_id: Option<String>,
}

/// The cached links that are still to be tried.
struct Links {
    game: Game,
    /// Best guess first.
    waiting: VecDeque<String>,
    tried: usize,
    /// Why the first link failed that had not simply expired. This is what the person can do something about.
    trouble: Option<AppError>,
}

impl Links {
    fn new(game: Game, links: Vec<String>) -> Self {
        let mut waiting = VecDeque::from(links);
        waiting.truncate(MAX_LINK_TRIES);
        Self {
            game,
            waiting,
            tried: 0,
            trouble: None,
        }
    }

    fn left(&self) -> usize {
        self.waiting.len()
    }

    fn next(&mut self) -> Option<String> {
        let link = self.waiting.pop_front()?;
        self.tried += 1;
        Some(link)
    }

    fn failed(&mut self, link: &str, e: AppError) {
        // A server that cannot be reached, or wants to be left alone, would only be asked again.
        if matches!(e, AppError::Network(_) | AppError::RateLimited) {
            let server = fetch::server_of(self.game, link);
            self.waiting
                .retain(|other| fetch::server_of(self.game, other) != server);
        }
        if !matches!(e, AppError::AuthExpired) {
            self.trouble.get_or_insert(e);
        }
    }

    /// What the person has to know when a later link worked: it may be the history of another account.
    fn warning(&self, warning: Option<String>) -> Option<String> {
        let Some(trouble) = &self.trouble else {
            return warning;
        };
        let first = format!(
            "An older link from the game's cache was used, which may be of another account, because the newest one \
             did not work: {trouble}"
        );
        Some(warning.map_or(first.clone(), |more| format!("{first} {more}")))
    }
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
        let began = self.db.begin_download();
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
        self.save(game, fetched, began).await
    }

    /// Reads the game's cache (read-only), then tries the cached links newest first until one works. A stale link can
    /// sit in front of a fresh one in the cache file, and a second install may work when the first does not.
    pub async fn from_game(&self, game: Game) -> Result<Refreshed, AppError> {
        let began = self.db.begin_download();
        self.say("Looking for your game's cache…".into());
        wlog!(
            Level::Debug,
            "{}: reading the game's cache (read-only)",
            game.as_str()
        );
        let search = self.db.run(move |_| authkey::extract_all(game));
        let links = self
            .cancel
            .run_until_cancelled(search)
            .await
            .unwrap_or(Err(AppError::Cancelled))
            .inspect_err(|e| wlog!(Level::Warn, "{}: cache read failed: {e}", game.as_str()))?;
        wlog!(
            Level::Debug,
            "{}: {} cached history link(s) found (trying up to {MAX_LINK_TRIES})",
            game.as_str(),
            links.len()
        );
        let mut links = Links::new(game, links);
        let count = links.left();
        self.say(format!(
            "Found {count} saved link{}. Checking the latest…",
            if count == 1 { "" } else { "s" }
        ));
        while let Some(link) = links.next() {
            match self.download(game, &link).await {
                Ok(mut fetched) => {
                    wlog!(
                        Level::Debug,
                        "{}: link {} accepted",
                        game.as_str(),
                        links.tried
                    );
                    fetched.warning = links.warning(fetched.warning);
                    return self.save(game, fetched, began).await;
                }
                Err(AppError::Cancelled) => return Err(AppError::Cancelled),
                Err(e) => {
                    wlog!(
                        Level::Warn,
                        "{}: link {} did not work: {e}",
                        game.as_str(),
                        links.tried
                    );
                    let expired = matches!(e, AppError::AuthExpired);
                    links.failed(&link, e);
                    if links.left() > 0 {
                        self.say(format!(
                            "{} Trying the next one…",
                            if expired {
                                "That link expired."
                            } else {
                                "That link did not work."
                            }
                        ));
                    }
                }
            }
        }
        Err(links.trouble.unwrap_or(AppError::AuthExpired))
    }

    fn say(&self, message: String) {
        (self.report)(message, None);
    }

    async fn download(&self, game: Game, url: &str) -> Result<Fetched, AppError> {
        // Two small queries; they run while the first page is being processed.
        let known = |uid: &str, now: i64| Known::of(self.db, (game, uid), now, self.full);
        fetch::fetch_all(game, url, self.report, &known, self.cancel).await
    }

    /// Saves a finished download, which is no longer cancelled: either all of it is saved or nothing. Nothing is when
    /// pulls were taken out of the history since `began`.
    async fn save(
        &self,
        game: Game,
        fetched: Fetched,
        began: Ticket,
    ) -> Result<Refreshed, AppError> {
        self.say(format!("Saving {} pulls to this PC…", fetched.pulls.len()));
        let warning = fetched.warning.clone();
        let download = fetched.into_download(game, began);
        self.db
            .run(move |db| {
                let saved = db.save_download(&download)?;
                let AccountPulls { uid, pulls, .. } = download.account;
                wlog!(
                    Level::Info,
                    "{}: saved UID {uid} ({} fetched, {} new, {} repeated from a file)",
                    game.as_str(),
                    pulls.len(),
                    saved.added.len(),
                    saved.repeats_removed
                );
                Ok(Refreshed {
                    game,
                    uid,
                    fetched: pulls.len(),
                    added: saved.added,
                    repeats_removed: saved.repeats_removed,
                    warning,
                    safety_copy_id: saved.safety_copy_id,
                })
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(key: &str, server: &str) -> String {
        format!("https://gs.hoyoverse.com/x?authkey={key}&game_biz=hk4e_{server}")
    }

    /// Tries links of these servers with these outcomes, and returns the numbers of those that were tried.
    fn try_all(servers: &[&str], outcomes: &[fn() -> AppError]) -> (Vec<usize>, Links) {
        let all: Vec<String> = servers.iter().map(|s| link("k", s)).collect();
        let numbered = all
            .iter()
            .enumerate()
            .map(|(n, link)| format!("{link}&n={n}"));
        let mut links = Links::new(Game::Hk4e, numbered.collect());
        let mut tried = Vec::new();
        while let Some(link) = links.next() {
            let n: usize = link.rsplit('=').next().unwrap().parse().unwrap();
            tried.push(n);
            links.failed(&link, outcomes[n]());
        }
        (tried, links)
    }

    const EXPIRED: fn() -> AppError = || AppError::AuthExpired;
    const UNREACHABLE: fn() -> AppError = || AppError::Network("no connection".into());
    const NO_PULLS: fn() -> AppError = || AppError::Api("No pulls were returned.".into());

    #[test]
    fn every_failure_leads_to_the_next_link_that_can_work() {
        // Two installs: the server of the first cannot be reached, so only the other one is asked again.
        let (tried, links) = try_all(
            &["global", "cn", "global", "cn"],
            &[UNREACHABLE, EXPIRED, EXPIRED, EXPIRED],
        );
        assert_eq!(tried, [0, 1, 3]);
        assert!(matches!(links.trouble, Some(AppError::Network(_))));
        // An account that never pulled, then an older link of another one.
        let (tried, links) = try_all(&["global", "global"], &[NO_PULLS, EXPIRED]);
        assert_eq!(tried, [0, 1]);
        assert!(matches!(links.trouble, Some(AppError::Api(_))));
        // Only expired ones: there is nothing else to say.
        let (tried, links) = try_all(&["global"; 6], &[EXPIRED; 6]);
        assert_eq!(tried, [0, 1, 2, 3], "no more than {MAX_LINK_TRIES}");
        assert!(links.trouble.is_none());
        assert_eq!(links.warning(Some("a note".into())).unwrap(), "a note");
    }

    #[test]
    fn using_an_older_link_after_trouble_is_not_kept_quiet() {
        let (_, links) = try_all(&["global", "global"], &[NO_PULLS, EXPIRED]);
        let warning = links.warning(Some("a note".into())).unwrap();
        assert!(warning.contains("another account") && warning.contains("No pulls"));
        assert!(warning.ends_with("a note") && !warning.contains("authkey"));
        assert!(links.warning(None).is_some());
    }
}
