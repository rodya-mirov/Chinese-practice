//! Opens a SQLite file, creating or updating it first if needed.

use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, TransactionBehavior, backup::Progress};
use tempfile::{NamedTempFile, TempPath};

#[derive(Debug, thiserror::Error)]
pub(crate) enum OpenError {
    #[error(transparent)]
    Folder(#[from] io::Error),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error("the file was made by a newer version of this app")]
    TooNew,
    #[error("the file is another program’s database")]
    Foreign,
    #[error("it has to be updated, but couldn’t be backed up first: {0}")]
    Backup(io::Error),
}

/// Each migration takes the database from the version before it to the next.
///
/// An older file is copied before it is updated, to the path that `backup` gives. If that fails,
/// it isn't updated. Only leave `backup` out for a file that is itself a copy.
pub(crate) fn open(
    path: &Path,
    migrations: &[&str],
    backup: Option<&dyn Fn() -> PathBuf>,
) -> Result<Connection, OpenError> {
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
    // A new file has nothing to keep.
    let backup = backup.filter(|_| version > 0 && !missing.is_empty());
    let backup = backup
        .map(|backup| {
            let backup = backup();
            copy(path, &backup).map(|copy| (copy, backup))
        })
        .transpose()
        .map_err(OpenError::Backup)?;
    for (migration, number) in missing.iter().zip(version + 1..) {
        update.execute_batch(migration)?;
        update.pragma_update(None, "user_version", number)?;
    }
    // Only now, because a file that can't be updated is as it was, and would otherwise get another
    // backup each time it is opened.
    let backup = backup
        .map(|(copy, backup)| {
            copy.persist_noclobber(&backup)?;
            Ok(backup)
        })
        .transpose()
        .map_err(OpenError::Backup)?;
    if let Err(error) = update.commit() {
        if let Some(backup) = backup {
            // If this fails too, there is just a backup that wasn't needed.
            let _ = std::fs::remove_file(backup);
        }
        return Err(error.into());
    }
    Ok(db)
}

/// Copies a database to a temporary file in the folder of `backup`.
fn copy(path: &Path, backup: &Path) -> io::Result<TempPath> {
    let folder = backup.parent().unwrap_or(Path::new(""));
    std::fs::create_dir_all(folder)?;
    let file = NamedTempFile::new_in(folder)?.into_temp_path();
    // Through SQLite, because closing the file in any other way would drop the lock on it. And with
    // a connection of its own, because one that is about to write can't be copied from.
    Connection::open(path)
        .and_then(|db| db.backup("main", &file, None::<fn(Progress)>))
        .map_err(io::Error::other)?;
    Ok(file)
}

/// Each database has its own, so that a test can't restore the real words or the reverse.
pub(crate) fn backups_folder(path: &Path) -> PathBuf {
    // Only the usual extension is left out, because `words.db` may be beside `words.sqlite`.
    let usual = path.extension().is_some_and(|e| e == "sqlite");
    let name = if usual {
        path.file_stem()
    } else {
        path.file_name()
    };
    let mut name = name.unwrap_or_default().to_owned();
    name.push("-backups");
    path.with_file_name(name)
}

/// The time in the name of a backup. Sorting the names sorts the backups.
pub(crate) const BACKUP_TIME: &str = "%Y-%m-%dT%H-%M-%S-%3fZ";

pub(crate) const BEFORE_UPDATE: &str = "before-update";

pub(crate) fn backup_name(at: DateTime<Utc>, reason: &str) -> String {
    format!("{}_{reason}.sqlite", at.format(BACKUP_TIME))
}

/// Where a database is copied to before it is updated.
pub(crate) fn before_update(path: &Path) -> PathBuf {
    backups_folder(path).join(backup_name(Utc::now(), BEFORE_UPDATE))
}

/// For checking the files in `saved`, which are never changed.
#[cfg(test)]
pub(crate) mod samples {
    use rusqlite::types::Value;

    use super::*;

    /// A file as it was when `sample` was the newest, with its number counted from 1.
    pub fn create(path: &Path, migrations: &[&str], number: usize, sample: &str) {
        let db = open(path, &migrations[..number], None).unwrap();
        db.execute_batch(sample).unwrap();
    }

    /// The names of a table's columns, and then every row.
    pub fn table(path: &Path, name: &str) -> (Vec<String>, Vec<Vec<Value>>) {
        let db = Connection::open(path).unwrap();
        let mut query = db.prepare(&format!("SELECT * FROM {name}")).unwrap();
        let columns: Vec<String> = query.column_names().map(Into::into).collect();
        let rows = query.query_map([], |row| (0..columns.len()).map(|n| row.get(n)).collect());
        let rows = rows.unwrap().collect::<Result<_, _>>().unwrap();
        (columns, rows)
    }

    pub fn version(path: &Path) -> usize {
        let db = Connection::open(path).unwrap();
        db.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
            .unwrap() as usize
    }

    /// Every file in the folder for backups, whatever it is called.
    pub fn backups(path: &Path) -> Vec<PathBuf> {
        let Ok(files) = std::fs::read_dir(backups_folder(path)) else {
            return Vec::new();
        };
        files.map(|file| file.unwrap().path()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = "CREATE TABLE notes (text TEXT) STRICT;";
    const SECOND: &str = "ALTER TABLE notes ADD COLUMN stars INTEGER NOT NULL DEFAULT 3;
        UPDATE notes SET text = text || '!';";
    /// Changes the tables and the rows before it fails.
    const BROKEN: &str = "CREATE TABLE tags (name TEXT) STRICT;
        INSERT INTO tags VALUES ('new');
        DELETE FROM notes;
        INSERT INTO missing VALUES (1);";
    const FIXED: &str = "CREATE TABLE tags (name TEXT) STRICT;";

    /// A file in the first version, with two rows.
    fn older() -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("notes.sqlite");
        let sample = "INSERT INTO notes VALUES ('一'), ('二');";
        samples::create(&path, &[FIRST], 1, sample);
        (folder, path)
    }

    fn update(path: &Path, migrations: &[&str]) -> Result<Connection, OpenError> {
        open(path, migrations, Some(&|| before_update(path)))
    }

    type Contents = (usize, [(Vec<String>, Vec<Vec<rusqlite::types::Value>>); 2]);

    /// The version, what tables there are, and the rows.
    fn contents(path: &Path) -> Contents {
        let tables = ["sqlite_schema", "notes"].map(|name| samples::table(path, name));
        (samples::version(path), tables)
    }

    #[test]
    fn a_failed_migration_changes_nothing_and_can_be_corrected() {
        let (_folder, path) = older();
        let before = contents(&path);
        // More than once, because the app opens it for each use.
        for _ in 0..3 {
            let error = update(&path, &[FIRST, SECOND, BROKEN]);
            assert!(matches!(error, Err(OpenError::Database(_))));
            assert_eq!(contents(&path), before);
            assert_eq!(samples::backups(&path), [] as [PathBuf; 0]);
        }

        update(&path, &[FIRST, SECOND, FIXED]).unwrap();
        let (version, [_, (columns, rows)]) = contents(&path);
        assert_eq!(version, 3);
        assert_eq!(columns, ["text", "stars"]);
        let row = |text: &str| vec![text.to_owned().into(), 3.into()];
        assert_eq!(rows, [row("一!"), row("二!")]);
        let [backup] = &samples::backups(&path)[..] else {
            panic!("expected one backup");
        };
        assert_eq!(contents(backup), before);
    }

    #[test]
    fn only_an_older_file_is_backed_up() {
        let (_folder, path) = older();
        update(&path, &[FIRST]).unwrap();
        let new = path.with_file_name("new.sqlite");
        update(&new, &[FIRST, SECOND]).unwrap();
        update(&new, &[FIRST, SECOND]).unwrap();
        for path in [&path, &new] {
            assert!(!backups_folder(path).exists());
        }
    }

    #[test]
    fn several_windows_make_one_backup() {
        let (_folder, path) = older();
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| update(&path, &[FIRST, SECOND]).unwrap());
            }
        });
        assert_eq!(samples::version(&path), 2);
        assert_eq!(samples::backups(&path).len(), 1);
    }

    #[test]
    fn a_file_that_cannot_be_backed_up_is_not_updated() {
        let (_folder, path) = older();
        let before = std::fs::read(&path).unwrap();
        // A file where the folder should be.
        std::fs::write(backups_folder(&path), "").unwrap();
        let error = update(&path, &[FIRST, SECOND]);
        assert!(matches!(error, Err(OpenError::Backup(_))));
        assert_eq!(std::fs::read(&path).unwrap(), before);

        // The name is taken, which is only noticed at the end.
        std::fs::remove_file(backups_folder(&path)).unwrap();
        std::fs::create_dir(backups_folder(&path)).unwrap();
        let taken = backups_folder(&path).join("taken.sqlite");
        std::fs::write(&taken, "mine").unwrap();
        let error = open(&path, &[FIRST, SECOND], Some(&|| taken.clone()));
        assert!(matches!(error, Err(OpenError::Backup(_))));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(std::fs::read(&taken).unwrap(), b"mine");
        assert_eq!(samples::backups(&path), [taken]);
    }

    #[test]
    fn a_backup_goes_when_the_update_cannot_be_finished() {
        let (_folder, path) = older();
        let before = contents(&path);
        // SQLite only checks this reference when the transaction ends.
        let dangling = "CREATE TABLE stars (note INTEGER PRIMARY KEY);
            CREATE TABLE tags (star INTEGER REFERENCES stars DEFERRABLE INITIALLY DEFERRED);
            INSERT INTO tags VALUES (1);";
        let error = update(&path, &[FIRST, dangling]);
        assert!(matches!(error, Err(OpenError::Database(_))));
        assert_eq!(contents(&path), before);
        assert_eq!(samples::backups(&path), [] as [PathBuf; 0]);
    }
}
