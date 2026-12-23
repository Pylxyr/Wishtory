//! The analyses of the last accounts looked at, so opening a page does not read and count the whole history again.

use crate::{
    analysis::{Analysis, GameData},
    db::Db,
    error::AppError,
    models::Game,
};
use std::sync::{Arc, Mutex, PoisonError};

/// Enough for the accounts a person switches between. One of 50,000 pulls takes some 10 MB.
const KEEP: usize = 4;

/// The versions of the signed feeds an analysis was made with. Each only ever goes up while the app runs, or back to
/// one whose analysis is the same as before.
type Versions = (u64, u64, u64);

struct Kept {
    uid: String,
    versions: Versions,
    analysis: Arc<Analysis>,
}

/// Most recently used first.
#[derive(Default)]
pub struct Analyses(Mutex<Vec<Kept>>);

impl Analyses {
    /// The analysis of an account as it is saved now. The lock is held while one is made: the pages of an account ask
    /// for it at the same moment, and the second one then finds it finished.
    pub fn get(
        &self,
        db: &Db,
        game: Game,
        uid: &str,
        data: GameData<'_>,
    ) -> Result<Arc<Analysis>, AppError> {
        let gone = || AppError::Message("That account is no longer saved in Wishtory.".into());
        let versions = (
            data.names.catalog().catalog_version,
            data.banners.banners_version,
            data.rules.rules_version,
        );
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let stamp = db.stamp(game, uid)?.ok_or_else(gone)?;
        let found = kept
            .iter()
            .position(|k| k.analysis.game == game && k.uid == uid);
        if let Some(at) = found {
            let known = kept.remove(at);
            if known.analysis.stamp == stamp && known.versions == versions {
                let analysis = known.analysis.clone();
                kept.insert(0, known);
                return Ok(analysis);
            }
        }
        let account = db.load(game, uid)?.ok_or_else(gone)?;
        let analysis = Arc::new(Analysis::new(account, data));
        kept.truncate(KEEP - 1);
        kept.insert(
            0,
            Kept {
                uid: uid.to_owned(),
                versions,
                analysis: analysis.clone(),
            },
        );
        Ok(analysis)
    }
}
