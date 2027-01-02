//! Copies of the vocabulary, to go back to. They are in a folder beside it.

use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDateTime, Utc};
use rusqlite::{Connection, OpenFlags, backup::Progress};
use serde::Serialize;
use tempfile::NamedTempFile;

use super::{MIGRATIONS, Vocabulary, VocabularyError};
use crate::database::{self, BACKUP_TIME, OpenError};

/// Why a backup was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupReason {
    /// The user asked for it.
    Asked,
    /// Another one was about to be restored.
    BeforeRestore,
    /// A list of words was about to be added.
    BeforeList,
    /// A newer version of the app was about to change how the vocabulary is stored.
    BeforeUpdate,
}

impl BackupReason {
    const ALL: &[Self] = &[
        Self::Asked,
        Self::BeforeRestore,
        Self::BeforeList,
        Self::BeforeUpdate,
    ];

    /// How it is written in the name of the file.
    fn name(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::BeforeRestore => "before-restore",
            Self::BeforeList => "before-list",
            Self::BeforeUpdate => database::BEFORE_UPDATE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Backup {
    /// The name of its file, which identifies it.
    pub name: String,
    pub at: DateTime<Utc>,
    pub reason: BackupReason,
    /// How many words it has. `None` if it can't be read.
    pub words: Option<u32>,
}

impl Vocabulary {
    /// Keeps a copy of everything as it is now.
    pub fn back_up(&self, reason: BackupReason, now: DateTime<Utc>) -> Result<(), VocabularyError> {
        let folder = self.backups_folder();
        std::fs::create_dir_all(&folder).map_err(VocabularyError::Backup)?;
        // Only gets its name once it is complete.
        let file = NamedTempFile::new_in(&folder).map_err(VocabularyError::Backup)?;
        self.open()?
            .backup("main", file.path(), None::<fn(Progress)>)?;
        let path = folder.join(file_name(now, reason));
        file.persist_noclobber(path)
            .map_err(|error| VocabularyError::Backup(error.error))?;
        Ok(())
    }

    /// How many words there are now. `None` if they can't be read, which is when a backup is needed
    /// most. An error if they are fine but can't be backed up, because then restoring wouldn't work
    /// either.
    pub fn count_if_readable(&self) -> Result<Option<usize>, VocabularyError> {
        match self.words() {
            Ok(words) => Ok(Some(words.len())),
            Err(error @ VocabularyError::NotBackedUp(_)) => Err(error),
            Err(error) => {
                log::warn!("Couldn’t read the vocabulary: {error}");
                Ok(None)
            }
        }
    }

    /// The newest first. Files with other names aren't listed.
    pub fn backups(&self) -> Result<Vec<Backup>, VocabularyError> {
        let folder = self.backups_folder();
        let files = match std::fs::read_dir(&folder) {
            Ok(files) => files,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(VocabularyError::Backup(error)),
        };
        let mut backups = Vec::new();
        for file in files {
            let file = file.map_err(VocabularyError::Backup)?;
            let Ok(name) = file.file_name().into_string() else {
                continue;
            };
            if let Some((at, reason)) = read_file_name(&name) {
                let words = count_words(&file.path())
                    .inspect_err(|error| log::warn!("Couldn’t read the backup {name}: {error}"));
                backups.push(Backup {
                    name,
                    at,
                    reason,
                    words: words.ok(),
                });
            }
        }
        backups.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(backups)
    }

    /// Makes everything as it was in a backup, after backing up what is there now. If anything
    /// fails, the vocabulary stays as it is.
    pub fn restore(&self, name: &str, now: DateTime<Utc>) -> Result<(), VocabularyError> {
        // Also makes sure that it is the name of a file in the folder, and not a path.
        read_file_name(name).ok_or(VocabularyError::NoBackup)?;
        let folder = self.backups_folder();
        let backup = folder.join(name);
        if !backup.is_file() {
            return Err(VocabularyError::NoBackup);
        }
        // A copy is brought up to date, so that the backup itself never changes.
        let copy = NamedTempFile::new_in(&folder).map_err(VocabularyError::Backup)?;
        std::fs::copy(&backup, copy.path()).map_err(VocabularyError::Backup)?;
        check(copy.path())?;
        self.back_up(BackupReason::BeforeRestore, now)?;
        // In one transaction, which waits for anything else that is using the file.
        self.open()?
            .restore("main", copy.path(), None::<fn(Progress)>)?;
        Ok(())
    }

    fn backups_folder(&self) -> PathBuf {
        database::backups_folder(&self.path)
    }
}

/// Makes sure that a file can take the place of the vocabulary, and updates it if it is older.
fn check(path: &Path) -> Result<(), VocabularyError> {
    let damaged = |error: rusqlite::Error| {
        log::warn!("The backup can’t be used: {error}");
        VocabularyError::BadBackup("it is damaged")
    };
    // Otherwise an empty file would count as a new vocabulary.
    count_words(path).map_err(damaged)?;
    let db = database::open(path, MIGRATIONS, None).map_err(|error| match error {
        OpenError::TooNew => {
            VocabularyError::BadBackup("it was made by a newer version of this app")
        }
        OpenError::Foreign => VocabularyError::BadBackup("it is another program’s database"),
        OpenError::Database(error) => damaged(error),
        OpenError::Folder(error) | OpenError::Backup(error) => VocabularyError::Backup(error),
    })?;
    let result: String = db
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(damaged)?;
    if result != "ok" {
        log::warn!("The backup can’t be used: {result}");
        return Err(VocabularyError::BadBackup("it is damaged"));
    }
    Ok(())
}

fn count_words(path: &Path) -> rusqlite::Result<u32> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.query_row("SELECT count(*) FROM words", [], |row| row.get(0))
}

fn file_name(at: DateTime<Utc>, reason: BackupReason) -> String {
    database::backup_name(at, reason.name())
}

/// `None` unless it is exactly a name that this app gives.
fn read_file_name(name: &str) -> Option<(DateTime<Utc>, BackupReason)> {
    let (time, reason) = name.strip_suffix(".sqlite")?.split_once('_')?;
    let at = NaiveDateTime::parse_from_str(time, BACKUP_TIME)
        .ok()?
        .and_utc();
    let mut reasons = BackupReason::ALL.iter().copied();
    let reason = reasons.find(|known| known.name() == reason)?;
    (file_name(at, reason) == name).then_some((at, reason))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{event, review, temporary, word};
    use super::*;
    use crate::SavedPractice;
    use crate::database::samples;
    use crate::vocabulary::EventKind;

    const TABLES: [&str; 5] = [
        "words",
        "reviews",
        "undone_reviews",
        "word_events",
        "settings",
    ];

    fn at(time: &str) -> DateTime<Utc> {
        time.parse().unwrap()
    }

    fn everything(vocabulary: &Vocabulary) -> Vec<impl PartialEq + std::fmt::Debug> {
        let tables = TABLES.iter();
        tables
            .map(|name| samples::table(&vocabulary.path, name))
            .collect()
    }

    /// Puts a file among the backups, and returns its name.
    fn place(vocabulary: &Vocabulary, make: impl FnOnce(&Path)) -> String {
        let name = file_name(at("2026-12-01T00:00:00Z"), BackupReason::Asked);
        std::fs::create_dir_all(vocabulary.backups_folder()).unwrap();
        make(&vocabulary.backups_folder().join(&name));
        name
    }

    #[test]
    fn restoring_brings_everything_back_and_can_be_taken_back() {
        let (_folder, vocabulary) = temporary();
        assert_eq!(vocabulary.backups().unwrap(), []);
        vocabulary.add_words(&[word("猫"), word("狗")]).unwrap();
        vocabulary.set_ignored(&["狗".into()], true).unwrap();
        let undone = review("猫", "2026-12-02T08:00:00Z");
        vocabulary.add_review(&undone).unwrap();
        vocabulary
            .add_review(&review("猫", "2026-12-01T08:00:00Z"))
            .unwrap();
        vocabulary.undo(undone.id).unwrap();
        let lookup = event("猫", "2026-12-01T09:00:00Z", EventKind::LookedUp);
        vocabulary.add_event(&lookup).unwrap();
        let set = "UPDATE settings SET value = '0.85' WHERE name = 'recall'";
        vocabulary.open().unwrap().execute(set, []).unwrap();
        let before = everything(&vocabulary);
        let first = at("2026-12-03T10:00:00.120Z");
        vocabulary.back_up(BackupReason::Asked, first).unwrap();

        let many: Vec<_> = (0..2000).map(|n| word(&n.to_string())).collect();
        vocabulary.add_words(&many).unwrap();
        vocabulary.set_ignored(&["狗".into()], false).unwrap();
        vocabulary
            .add_review(&review("狗", "2026-12-04T08:00:00Z"))
            .unwrap();
        let after = everything(&vocabulary);
        assert_ne!(before, after);

        let name = vocabulary.backups().unwrap()[0].name.clone();
        let second = at("2026-12-05T10:00:00Z");
        vocabulary.restore(&name, second).unwrap();
        assert_eq!(everything(&vocabulary), before);
        let backups = vocabulary.backups().unwrap();
        let listed: Vec<_> = backups.iter().map(|b| (b.at, b.reason, b.words)).collect();
        let expected = [
            (second, BackupReason::BeforeRestore, Some(2002)),
            (first, BackupReason::Asked, Some(2)),
        ];
        assert_eq!(listed, expected);

        vocabulary
            .restore(&backups[0].name, at("2026-12-06T10:00:00Z"))
            .unwrap();
        assert_eq!(everything(&vocabulary), after);
        // The vocabulary still works, and there is nothing else in the folder.
        vocabulary.add_words(&[word("马")]).unwrap();
        let files = std::fs::read_dir(vocabulary.backups_folder()).unwrap();
        assert_eq!(files.count(), 3);
    }

    #[test]
    fn a_backup_from_an_older_version_is_updated_but_not_changed_itself() {
        let (_folder, vocabulary) = temporary();
        let sample = include_str!("../../saved/vocabulary/sample-1.sql");
        let name = place(&vocabulary, |path| {
            samples::create(path, MIGRATIONS, 1, sample);
        });
        let path = vocabulary.backups_folder().join(&name);
        let file = std::fs::read(&path).unwrap();
        let words = samples::table(&path, "words");

        vocabulary
            .restore(&name, at("2026-12-05T10:00:00Z"))
            .unwrap();

        assert_eq!(samples::table(&vocabulary.path, "words"), words);
        assert_eq!(samples::version(&vocabulary.path), MIGRATIONS.len());
        assert_eq!(std::fs::read(&path).unwrap(), file);
    }

    #[test]
    fn an_older_vocabulary_is_backed_up_before_it_is_updated() {
        let older = [
            include_str!("../../saved/vocabulary/sample-1.sql"),
            include_str!("../../saved/vocabulary/sample-2.sql"),
        ];
        // The later tables aren't in every version.
        let read =
            |path: &Path| ["sqlite_schema", "words", "reviews"].map(|t| samples::table(path, t));
        for (number, sample) in (1..).zip(older) {
            let (_folder, vocabulary) = temporary();
            samples::create(&vocabulary.path, MIGRATIONS, number, sample);
            let before = read(&vocabulary.path);
            vocabulary.prepare();
            vocabulary.add_words(&[word("马")]).unwrap();

            let backups = vocabulary.backups().unwrap();
            let [backup] = &backups[..] else {
                panic!("expected one backup");
            };
            assert_eq!(backup.reason, BackupReason::BeforeUpdate);
            assert_eq!(backup.words, Some(2));
            let path = vocabulary.backups_folder().join(&backup.name);
            assert_eq!(samples::version(&path), number);
            assert_eq!(read(&path), before);

            assert_eq!(vocabulary.words().unwrap().len(), 3);
            vocabulary.restore(&backup.name, Utc::now()).unwrap();
            assert_eq!(vocabulary.words().unwrap().len(), 2);
            assert_eq!(samples::version(&vocabulary.path), MIGRATIONS.len());
            // Bringing the restored copy up to date doesn't make another.
            assert_eq!(vocabulary.backups().unwrap().len(), 2);
        }
    }

    #[test]
    fn a_vocabulary_that_cannot_be_backed_up_is_not_updated() {
        let (_folder, vocabulary) = temporary();
        let sample = include_str!("../../saved/vocabulary/sample-1.sql");
        samples::create(&vocabulary.path, MIGRATIONS, 1, sample);
        let before = std::fs::read(&vocabulary.path).unwrap();
        // A file where the folder should be.
        std::fs::write(vocabulary.backups_folder(), "").unwrap();

        let error = vocabulary.words().unwrap_err().to_string();

        assert!(error.contains("couldn’t be backed up first"), "{error}");
        // The page with the backups says so too, instead of suggesting to restore one.
        let count = vocabulary.count_if_readable();
        assert!(matches!(count, Err(VocabularyError::NotBackedUp(_))));
        assert_eq!(std::fs::read(&vocabulary.path).unwrap(), before);
    }

    #[test]
    fn a_backup_that_cannot_be_used_changes_nothing() {
        let too_new = |path: &Path| {
            let db = database::open(path, MIGRATIONS, None).unwrap();
            db.pragma_update(None, "user_version", 1000).unwrap();
        };
        // Its start is intact, but half of the words are gone.
        let cut_off = |path: &Path| {
            let whole = Vocabulary::new(path);
            let many: Vec<_> = (0..2000).map(|n| word(&n.to_string())).collect();
            whole.add_words(&many).unwrap();
            let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
            let length = file.metadata().unwrap().len();
            file.set_len(length / 2).unwrap();
        };
        type Maker<'a> = &'a dyn Fn(&Path);
        // Only a page in the middle is damaged, and the words can still be counted.
        let damaged_inside = |path: &Path| {
            let whole = Vocabulary::new(path);
            let many: Vec<_> = (0..2000).map(|n| word(&n.to_string())).collect();
            whole.add_words(&many).unwrap();
            let root = "SELECT rootpage FROM sqlite_schema WHERE name = 'reviews'";
            let db = whole.open().unwrap();
            let page: u32 = db.query_row(root, [], |row| row.get(0)).unwrap();
            let size: u32 = db
                .query_row("PRAGMA page_size", [], |row| row.get(0))
                .unwrap();
            drop(db);
            let mut file = std::fs::read(path).unwrap();
            let (page, size) = (page as usize, size as usize);
            file[(page - 1) * size..page * size].fill(0xff);
            std::fs::write(path, file).unwrap();
            assert_eq!(count_words(path).unwrap(), 2000);
        };
        let makers: [(Maker, &str); 5] = [
            (&|path| std::fs::write(path, "").unwrap(), "damaged"),
            (
                &|path| std::fs::write(path, "not a database").unwrap(),
                "damaged",
            ),
            (&too_new, "newer version"),
            (&cut_off, "damaged"),
            (&damaged_inside, "damaged"),
        ];
        for (make, reason) in makers {
            let (_folder, vocabulary) = temporary();
            vocabulary.add_words(&[word("猫")]).unwrap();
            let before = everything(&vocabulary);
            let name = place(&vocabulary, make);
            let error = vocabulary.restore(&name, at("2026-12-05T10:00:00Z"));
            let error = error.unwrap_err().to_string();
            assert!(error.contains(reason), "{error}");
            assert_eq!(everything(&vocabulary), before);
            assert_eq!(vocabulary.backups().unwrap().len(), 1);
        }
    }

    #[test]
    fn nothing_is_restored_if_the_vocabulary_cannot_be_backed_up_first() {
        let (_folder, vocabulary) = temporary();
        let now = at("2026-12-05T10:00:00Z");
        vocabulary.back_up(BackupReason::Asked, now).unwrap();
        let name = vocabulary.backups().unwrap()[0].name.clone();
        vocabulary.add_words(&[word("猫")]).unwrap();
        let before = everything(&vocabulary);
        // The name that the backup would get is taken.
        let taken = file_name(now, BackupReason::BeforeRestore);
        std::fs::write(vocabulary.backups_folder().join(taken), "").unwrap();

        let error = vocabulary.restore(&name, now);

        assert!(matches!(error, Err(VocabularyError::Backup(_))));
        assert_eq!(everything(&vocabulary), before);
    }

    #[test]
    fn a_damaged_vocabulary_can_be_replaced_with_a_backup() {
        let (_folder, vocabulary) = temporary();
        let many: Vec<_> = (0..5000).map(|n| word(&n.to_string())).collect();
        vocabulary.add_words(&many).unwrap();
        let before = everything(&vocabulary);
        let first = at("2026-12-05T10:00:00Z");
        vocabulary.back_up(BackupReason::Asked, first).unwrap();
        let mut file = std::fs::read(&vocabulary.path).unwrap();
        let quarter = file.len() / 4096 / 4 * 4096;
        let end = file.len();
        file[end - quarter..].fill(0xff);
        std::fs::write(&vocabulary.path, file).unwrap();
        assert_eq!(vocabulary.count_if_readable().unwrap(), None);

        let name = vocabulary.backups().unwrap()[0].name.clone();
        vocabulary
            .restore(&name, at("2026-12-05T11:00:00Z"))
            .unwrap();

        assert_eq!(everything(&vocabulary), before);
        assert_eq!(vocabulary.count_if_readable().unwrap(), Some(5000));
    }

    #[test]
    fn only_its_own_files_are_listed_and_restored() {
        let (_folder, vocabulary) = temporary();
        vocabulary.add_words(&[word("猫")]).unwrap();
        place(&vocabulary, |path| {
            std::fs::write(path.with_file_name("notes.txt"), "").unwrap();
            std::fs::write(path.with_file_name("copy.sqlite"), "").unwrap();
        });
        assert_eq!(vocabulary.backups().unwrap(), []);
        for name in [
            "",
            "copy.sqlite",
            "../words.sqlite",
            "2026-12-01T00-00-00-000Z_asked.sqlite",
            "2026-12-01T00-00-00-000Z_asked/../../words.sqlite",
        ] {
            let error = vocabulary.restore(name, at("2026-12-05T10:00:00Z"));
            assert!(matches!(error, Err(VocabularyError::NoBackup)), "{name}");
        }
    }

    #[test]
    fn vocabularies_have_separate_backups() {
        let folder = tempfile::tempdir().unwrap();
        let real = Vocabulary::new(folder.path().join("vocabulary.sqlite"));
        let test = Vocabulary::new(folder.path().join("vocabulary-test.sqlite"));
        real.back_up(BackupReason::Asked, Utc::now()).unwrap();
        assert_eq!(real.backups().unwrap().len(), 1);
        assert_eq!(test.backups().unwrap(), []);
        let other = Vocabulary::new(folder.path().join("vocabulary.db"));
        assert_eq!(other.backups().unwrap(), []);
        // Backups have been made there, so it can't change.
        assert!(folder.path().join("vocabulary-backups").is_dir());
    }

    #[test]
    fn a_practice_goes_on_without_words_that_a_restore_took_away() {
        let (_folder, vocabulary) = temporary();
        vocabulary.add_words(&[word("猫")]).unwrap();
        let start = at("2026-12-05T10:00:00Z");
        vocabulary.back_up(BackupReason::Asked, start).unwrap();
        vocabulary.add_words(&[word("狗")]).unwrap();
        let practice = SavedPractice {
            started: start,
            cards: vec!["猫".into(), "狗".into()],
            ..SavedPractice::default()
        };
        assert_eq!(
            vocabulary.drill(&practice, &start).unwrap().left,
            ["猫", "狗"].map(crate::CardId::word)
        );

        let name = vocabulary.backups().unwrap()[0].name.clone();
        vocabulary
            .restore(&name, at("2026-12-05T11:00:00Z"))
            .unwrap();

        assert_eq!(
            vocabulary.drill(&practice, &start).unwrap().left,
            [crate::CardId::word("猫")]
        );
    }
}
