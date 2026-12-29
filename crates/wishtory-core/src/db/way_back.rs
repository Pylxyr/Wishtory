//! The way back when the history does not open because its file is damaged: the newest safety copy that is whole takes its
//! place, and the damaged file is kept in the folder of the copies.
//!
//! It can stop anywhere, also because the power fails, and one whole file is there at the next start:
//!
//! 1. The copy is written beside the history under another name, down to the disk, and checked.
//! 2. The damaged file and its log are kept, also under another name until they are complete.
//! 3. The new file gets the name that says it is the history from now on. Up to here the damaged one is untouched.
//! 4. The log of the damaged one goes, because `SQLite` writes one it finds into whatever has the name of the history. Then
//!    the new file takes that name in one step. Whoever opens the history next does this first when it was not done.

use super::{
    connect,
    safety::{self, SafetyCopy, beside, copy_to_the_disk, remove_unfinished},
};
use crate::error::AppError;
use std::path::{Path, PathBuf};

/// What `SQLite` puts beside a file and reads into it later.
const LOGS: [&str; 3] = ["-journal", "-wal", "-shm"];

/// The file that is the history from now on.
fn new(history: &Path) -> PathBuf {
    beside(history, ".new")
}

/// The same while it is written.
fn unfinished(history: &Path) -> PathBuf {
    beside(history, ".new.part")
}

/// Whether there is a history that `SQLite` cannot read. One that another program holds is not called damaged.
pub fn is_damaged(history: &Path) -> bool {
    let is_there = history.metadata().is_ok_and(|file| file.len() > 0);
    is_there
        && connect::open_to_read(history).is_ok_and(|conn| safety::is_sound(&conn) == Some(false))
}

/// The copy that can take the place of a damaged history. `None` for one that can be read, and where no copy helps.
pub fn newest_copy(history: &Path) -> Option<SafetyCopy> {
    is_damaged(history)
        .then(|| safety::newest_sound(&safety::folder(history)))
        .flatten()
}

/// Puts a copy in the place of a damaged history, in one step.
pub fn go_back(history: &Path, id: &str) -> Result<(), AppError> {
    let pending = new(history);
    if pending.exists() && ready(&pending, None).is_ok() {
        return install(history, &pending); // the choice was made before
    }
    if !is_damaged(history) {
        return Err(AppError::Message(
            "The file of your saved history is not damaged, or another program is using it, so nothing was changed. Start Wishtory again."
                .into(),
        ));
    }
    let done = write_new(history, id)
        .and_then(|()| keep_the_old(history))
        .and_then(|()| decide(history));
    done.inspect_err(|_| remove_unfinished(&unfinished(history)))?;
    install(history, &pending)
}

pub fn write_new(history: &Path, id: &str) -> Result<(), AppError> {
    let folder = safety::folder(history);
    // Only a name from the list is ever turned into a path.
    if !safety::list(&folder).iter().any(|copy| copy.id == id) {
        return Err(AppError::Message(
            "That safety copy is no longer there, so nothing was changed. Start Wishtory again."
                .into(),
        ));
    }
    let working = unfinished(history);
    remove_unfinished(&working);
    copy_to_the_disk(&safety::file(&folder, id), &working)?;
    ready(&working, Some(id))
}

/// Recheck a pending replacement after an interruption. Until it is readable
/// the damaged history and all its logs must stay exactly as they were.
fn ready(working: &Path, original: Option<&str>) -> Result<(), AppError> {
    let mut copy = connect::open(working, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    safety::prepare_recovery(&mut copy, original)?;
    // Only the database itself will be renamed. Finish any upgrade writes
    // here, even when the old database used a separate write-ahead log.
    copy.execute_batch("PRAGMA journal_mode = DELETE;")?;
    drop(copy);
    std::fs::OpenOptions::new()
        .write(true)
        .open(working)?
        .sync_all()?;
    Ok(())
}

pub fn keep_the_old(history: &Path) -> Result<(), AppError> {
    safety::keep_damaged(history, &safety::folder(history))
}

pub fn decide(history: &Path) -> Result<(), AppError> {
    std::fs::rename(unfinished(history), new(history))?;
    safety::sync_folder(history);
    Ok(())
}

/// Does what is left when a new history was decided on. To be called before anything opens the history.
///
/// # Errors
/// When another program holds a file. The damaged history must not be opened then.
pub fn finish(history: &Path) -> Result<(), AppError> {
    let new = new(history);
    if !new.exists() {
        remove_unfinished(&unfinished(history));
        return Ok(());
    }
    ready(&new, None)?;
    install(history, &new)
}

fn install(history: &Path, new: &Path) -> Result<(), AppError> {
    let put_in_place = || -> std::io::Result<()> {
        for log in LOGS {
            match std::fs::remove_file(beside(history, log)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        std::fs::rename(new, history)?;
        safety::sync_folder(history);
        Ok(())
    };
    put_in_place().map_err(|e| {
        AppError::Message(format!(
            "The safety copy is ready, but another program is using the damaged file of your saved history ({e}). Close that program, then start Wishtory again: the copy takes its place then."
        ))
    })
}
