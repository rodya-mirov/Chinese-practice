//! Opens a SQLite file, creating or updating it first if needed.

use std::path::Path;

use rusqlite::{Connection, TransactionBehavior};

#[derive(Debug, thiserror::Error)]
pub(crate) enum OpenError {
    #[error(transparent)]
    Folder(#[from] std::io::Error),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error("the file was made by a newer version of this app")]
    TooNew,
    #[error("the file is another program’s database")]
    Foreign,
}

/// Each migration takes the database from the version before it to the next.
pub(crate) fn open(path: &Path, migrations: &[&str]) -> Result<Connection, OpenError> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut db = Connection::open(path)?;
    // Takes the write lock first, so that two windows can't both create the tables.
    let update = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: u32 = update.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    // A new file has no tables. One that has some but no version isn't ours to change.
    let tables: u32 =
        update.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
    if version == 0 && tables > 0 {
        return Err(OpenError::Foreign);
    }
    let missing = migrations
        .get(version as usize..)
        .ok_or(OpenError::TooNew)?;
    for (migration, number) in missing.iter().zip(version + 1..) {
        update.execute_batch(migration)?;
        update.pragma_update(None, "user_version", number)?;
    }
    update.commit()?;
    Ok(db)
}
