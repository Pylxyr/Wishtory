//! How every database is opened: the history, its safety copies, and whatever somebody put in their place.
//!
//! A database can hold more than rows. `SQLite` runs what stands in a trigger, a view or a default value as if the app
//! had asked for it, and believes the sizes a file states about itself. Wishtory makes neither triggers nor views, so
//! here they do nothing, whoever made them. See "Defense Against The Dark Arts" in the documentation of `SQLite`.

use rusqlite::{Connection, OpenFlags, config::DbConfig};
use std::path::Path;

/// Opens the file, or makes it with the flags for that. Nothing of it has been read yet.
pub fn open(path: &Path, flags: OpenFlags) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(path, flags)?;
    for (config, on) in [
        // Functions named in the file itself may not have an effect outside it.
        (DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false),
        // The deletes that go from an account to its pulls are no triggers, and still happen.
        (DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, false),
        (DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false),
        // No statement can write into the file past the tables. It forbids nothing the app does: `VACUUM`, `ATTACH`,
        // renaming a table, `user_version` and the change to WAL are not part of it.
        (DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true),
    ] {
        conn.set_db_config(config, on)?;
    }
    conn.execute_batch("PRAGMA cell_size_check = ON;")?;
    Ok(conn)
}

/// The same for a file that is only read.
pub fn open_to_read(path: &Path) -> rusqlite::Result<Connection> {
    open(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
}
