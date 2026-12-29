//! A permanent record of what model requests cost, in a file separate from any vocabulary.

mod summary;

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, params};

use crate::database::{self, OpenError};

pub use summary::{Bar, Period, Series, Split, Summary, Totals, summarize};

/// What a request was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    InitialStory,
    Conversation,
}

impl Action {
    /// How it is stored. Changing one would split its history in two.
    pub fn name(self) -> &'static str {
        match self {
            Self::InitialStory => "initial story",
            Self::Conversation => "conversation",
        }
    }
}

/// Why the app was being used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    ActualUsage,
    /// Trying out the app, a prompt or a model.
    TestUsage,
}

impl Context {
    pub const ALL: &[Self] = &[Self::ActualUsage, Self::TestUsage];

    /// How it is stored. Changing one would split its history in two.
    pub fn name(self) -> &'static str {
        match self {
            Self::ActualUsage => "actual usage",
            Self::TestUsage => "test usage",
        }
    }
}

/// One request that was, or may have been, charged for.
#[derive(Debug, Clone, PartialEq)]
pub struct Expense {
    pub at: DateTime<Utc>,
    /// In US dollars. `None` if the cost never arrived, which doesn't mean it was free.
    pub cost: Option<f64>,
    pub model: String,
    /// An [`Action`]'s name. Kept as text so that a record from a newer version still loads.
    pub action: String,
    /// A [`Context`]'s name, kept as text for the same reason.
    pub context: String,
}

#[derive(Debug, thiserror::Error)]
pub enum SpendingError {
    #[error("Couldn’t open the spending record: {0}")]
    Folder(std::io::Error),
    #[error("Couldn’t use the spending record: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("The spending record was made by a newer version of this app.")]
    TooNew,
    #[error("The file for the spending record is another program’s database.")]
    Foreign,
    #[error(
        "The spending record has to be updated for this version of the app, but it couldn’t be \
         backed up first: {0}. It hasn’t changed."
    )]
    NotBackedUp(std::io::Error),
}

impl From<OpenError> for SpendingError {
    fn from(error: OpenError) -> Self {
        match error {
            OpenError::Folder(error) => Self::Folder(error),
            OpenError::Database(error) => Self::Database(error),
            OpenError::TooNew => Self::TooNew,
            OpenError::Foreign => Self::Foreign,
            OpenError::Backup(error) => Self::NotBackedUp(error),
        }
    }
}

/// Only ever add to the end. See `saved/README.md`.
const MIGRATIONS: &[&str] = &[
    include_str!("../saved/spending/migration-1.sql"),
    include_str!("../saved/spending/migration-2.sql"),
];

/// The file is opened for each use, so a problem with it can clear up without a restart.
pub struct SpendingLog {
    path: PathBuf,
}

impl SpendingLog {
    /// The file and its folder are created when first needed.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn add(&self, expense: &Expense) -> Result<(), SpendingError> {
        self.open()?.execute(
            "INSERT INTO expenses (at, cost_usd, model, action, context) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![expense.at, expense.cost, expense.model, expense.action, expense.context],
        )?;
        Ok(())
    }

    /// Everything recorded, oldest first.
    pub fn expenses(&self) -> Result<Vec<Expense>, SpendingError> {
        let db = self.open()?;
        let mut query = db
            .prepare("SELECT at, cost_usd, model, action, context FROM expenses ORDER BY at, id")?;
        let rows = query.query_map([], |row| {
            Ok(Expense {
                at: row.get(0)?,
                cost: row.get(1)?,
                model: row.get(2)?,
                action: row.get(3)?,
                context: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn open(&self) -> Result<Connection, SpendingError> {
        let backup = || database::before_update(&self.path);
        Ok(database::open(&self.path, MIGRATIONS, Some(&backup))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expense(at: &str, cost: Option<f64>) -> Expense {
        Expense {
            at: at.parse().unwrap(),
            cost,
            model: "maker/model".into(),
            action: Action::Conversation.name().into(),
            context: Context::TestUsage.name().into(),
        }
    }

    #[test]
    fn keeps_expenses_after_reopening_in_order_of_time() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("not made yet").join("spending.sqlite");
        let later = expense("2026-12-24T10:00:00.250Z", Some(0.000011));
        let earlier = expense("2026-12-24T09:59:59Z", None);
        SpendingLog::new(&path).add(&later).unwrap();
        SpendingLog::new(&path).add(&earlier).unwrap();
        assert_eq!(
            SpendingLog::new(&path).expenses().unwrap(),
            [earlier, later]
        );
    }

    #[test]
    fn starts_empty() {
        let folder = tempfile::tempdir().unwrap();
        let log = SpendingLog::new(folder.path().join("spending.sqlite"));
        assert_eq!(log.expenses().unwrap(), []);
    }

    #[test]
    fn stores_times_in_utc() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("spending.sqlite");
        SpendingLog::new(&path)
            .add(&expense("2026-12-24T23:30:00-05:00", None))
            .unwrap();
        let stored: String = Connection::open(&path)
            .unwrap()
            .query_row("SELECT at FROM expenses", [], |row| row.get(0))
            .unwrap();
        assert!(stored.starts_with("2026-12-25"), "{stored}");
        assert!(stored.ends_with("+00:00"), "{stored}");
    }

    #[test]
    fn older_records_count_as_actual_usage() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("spending.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(MIGRATIONS[0]).unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
        db.execute_batch(
            "INSERT INTO expenses (at, cost_usd, model, action)
             VALUES ('2026-12-24 10:00:00+00:00', 0.5, 'maker/model', 'conversation')",
        )
        .unwrap();
        let old = Expense {
            context: Context::ActualUsage.name().into(),
            ..expense("2026-12-24T10:00:00Z", Some(0.5))
        };
        let new = expense("2026-12-24T11:00:00Z", None);
        let log = SpendingLog::new(&path);
        log.add(&new).unwrap();
        assert_eq!(log.expenses().unwrap(), [old, new]);
    }

    #[test]
    fn leaves_a_newer_file_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("spending.sqlite");
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "user_version", MIGRATIONS.len() as u32 + 1)
            .unwrap();
        let log = SpendingLog::new(&path);
        assert!(matches!(log.expenses(), Err(SpendingError::TooNew)));
    }

    #[test]
    fn many_at_once_are_all_kept() {
        let folder = tempfile::tempdir().unwrap();
        let log = SpendingLog::new(folder.path().join("spending.sqlite"));
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| log.add(&expense("2026-12-24T10:00:00Z", None)).unwrap());
            }
        });
        assert_eq!(log.expenses().unwrap().len(), 8);
    }

    // The samples are never changed. See `saved/README.md`.
    const SAMPLES: [&str; 2] = [
        include_str!("../saved/spending/sample-1.sql"),
        include_str!("../saved/spending/sample-2.sql"),
    ];

    fn sample_expenses() -> [Expense; 2] {
        [
            Expense {
                at: "2026-12-26T10:00:00Z".parse().unwrap(),
                cost: Some(0.5),
                model: "maker/model".into(),
                action: Action::InitialStory.name().into(),
                context: Context::ActualUsage.name().into(),
            },
            expense("2026-12-26T11:00:00.250Z", None),
        ]
    }

    #[test]
    fn reads_every_format() {
        assert_eq!(
            SAMPLES.len(),
            MIGRATIONS.len(),
            "a migration needs a sample"
        );
        for (number, sample) in (1..).zip(SAMPLES) {
            let folder = tempfile::tempdir().unwrap();
            let path = folder.path().join("spending.sqlite");
            database::samples::create(&path, MIGRATIONS, number, sample);
            let mut expected = sample_expenses();
            if number == 1 {
                // It didn't say, and then it was actual usage.
                expected[1].context = Context::ActualUsage.name().into();
            }
            assert_eq!(SpendingLog::new(&path).expenses().unwrap(), expected);
        }
    }

    #[test]
    fn an_older_record_is_copied_before_it_is_updated() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("spending.sqlite");
        database::samples::create(&path, MIGRATIONS, 1, SAMPLES[0]);
        let before = database::samples::table(&path, "expenses");
        let log = SpendingLog::new(&path);
        log.expenses().unwrap();
        log.add(&expense("2026-12-26T12:00:00Z", None)).unwrap();

        let folder = folder.path().join("spending-backups");
        let files: Vec<_> = std::fs::read_dir(folder).unwrap().collect();
        let [Ok(backup)] = &files[..] else {
            panic!("expected one backup");
        };
        assert_eq!(database::samples::version(&backup.path()), 1);
        let kept = database::samples::table(&backup.path(), "expenses");
        assert_eq!(kept, before);
    }

    #[test]
    fn writes_the_newest_format() {
        let folder = tempfile::tempdir().unwrap();
        let sample = folder.path().join("sample.sqlite");
        let newest = SAMPLES.last().unwrap();
        database::samples::create(&sample, MIGRATIONS, MIGRATIONS.len(), newest);
        let written = folder.path().join("written.sqlite");
        for expense in sample_expenses() {
            SpendingLog::new(&written).add(&expense).unwrap();
        }
        let read = |path| database::samples::table(path, "expenses");
        assert_eq!(read(&written), read(&sample));
    }

    #[test]
    fn every_context_is_in_the_sample() {
        for context in Context::ALL {
            let sampled = |expense: &Expense| expense.context == context.name();
            assert!(sample_expenses().iter().any(sampled), "{context:?}");
        }
    }
}
