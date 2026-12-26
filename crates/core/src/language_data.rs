//! The free language data that reading aids need. It is downloaded once and then kept.

use std::fmt::Write as _;
use std::io::{self, Cursor, Read, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use flate2::read::GzDecoder;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use tokio::sync::watch;
use zip::ZipArchive;

use crate::{Dictionary, Splitter};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a download may stand still. A slow one that keeps moving is fine.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// The only fields of Unihan that are kept.
const UNIHAN_FIELDS: [&str; 2] = ["kHanyuPinlu", "kTGHZ2013"];

/// How a download is turned into the file that is kept.
#[derive(Debug, Clone, Copy)]
enum Format {
    Plain,
    /// The format has its own checksum.
    Gzip,
    /// The zip file of the whole Unihan database.
    Unihan,
}

#[derive(Debug, Clone)]
struct Source {
    /// The name it is kept under. If what is kept ever changes, it needs a new name, so that
    /// copies made by older versions of the app aren't used.
    file: &'static str,
    url: String,
    format: Format,
    /// Only for downloads that never change.
    sha256: Option<String>,
}

const CEDICT: &str = "cedict.txt";
const UNIHAN: &str = "unihan-readings.txt";
const JIEBA: &str = "jieba-frequencies.txt";

fn sources() -> Vec<Source> {
    vec![
        // Replaced with a new version nearly every day, so its checksum can't be known.
        Source {
            file: CEDICT,
            url: "https://www.mdbg.net/chinese/export/cedict/cedict_1_0_ts_utf-8_mdbg.txt.gz"
                .into(),
            format: Format::Gzip,
            sha256: None,
        },
        Source {
            file: UNIHAN,
            url: "https://www.unicode.org/Public/18.0.0/ucd/Unihan.zip".into(),
            format: Format::Unihan,
            sha256: Some("4c93ea9c1f636451729a840978f1667a53886af37ba854fdcce109721c63d43e".into()),
        },
        Source {
            file: JIEBA,
            url: "https://raw.githubusercontent.com/fxsjy/jieba/dafc73425e618c1a0d562f84362b46bedf579bdb/jieba/dict.txt"
                .into(),
            format: Format::Plain,
            sha256: Some("7197c3211ddd98962b036cdf40324d1ea2bfaa12bd028e68faa70111a88e12a8".into()),
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum DataState {
    /// Not there, and no download has been tried yet.
    Missing,
    Downloading,
    Ready,
    /// The message is shown to the user as it is.
    Failed {
        message: String,
    },
}

#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error("Couldn’t download the language data. Check your internet connection and try again.")]
    Connection(#[source] reqwest::Error),
    #[error("Couldn’t download the language data. The website answered with error {0}.")]
    Refused(u16),
    #[error("The language data arrived damaged. Try again.")]
    Damaged,
    #[error("Couldn’t save the language data: {0}")]
    Save(#[source] io::Error),
    #[error("The language data download stopped unexpectedly.")]
    Stopped,
}

/// A folder with a copy of the data. It has nothing to do with any vocabulary database.
pub struct LanguageData {
    folder: PathBuf,
    sources: Vec<Source>,
    state: watch::Sender<DataState>,
}

impl LanguageData {
    /// Doesn't download anything yet. The folder is created when first needed.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self::with(folder.into(), sources())
    }

    fn with(folder: PathBuf, sources: Vec<Source>) -> Self {
        // A file only ever appears under its own name once it is complete.
        let ready = sources.iter().all(|s| folder.join(s.file).is_file());
        let state = if ready {
            DataState::Ready
        } else {
            DataState::Missing
        };
        Self {
            folder,
            sources,
            state: watch::Sender::new(state),
        }
    }

    pub fn state(&self) -> DataState {
        self.state.borrow().clone()
    }

    /// Downloads whatever isn't there yet, and returns how that ended. If a download is already
    /// running, this waits for it instead of starting another.
    pub async fn download(&self) -> DataState {
        let mut changes = self.state.subscribe();
        let started = self.state.send_if_modified(|state| {
            let start = matches!(state, DataState::Missing | DataState::Failed { .. });
            if start {
                *state = DataState::Downloading;
            }
            start
        });
        if started {
            let end = match self.download_missing().await {
                Ok(()) => DataState::Ready,
                Err(failure) => {
                    log::warn!("language data: {failure} ({failure:?})");
                    DataState::Failed {
                        message: failure.to_string(),
                    }
                }
            };
            self.state.send_replace(end);
        }
        changes
            .wait_for(|state| *state != DataState::Downloading)
            .await
            .expect("the sender is in self")
            .clone()
    }

    /// Reads the files, which takes a moment. Fails if they haven't been downloaded.
    pub fn splitter(&self) -> io::Result<Splitter> {
        Ok(Splitter::new(&self.read(CEDICT)?, &self.read(JIEBA)?))
    }

    /// Like [`Self::splitter`], but for looking up words.
    pub fn dictionary(&self) -> io::Result<Dictionary> {
        Ok(Dictionary::new(&self.read(CEDICT)?, &self.read(UNIHAN)?))
    }

    fn read(&self, file: &str) -> io::Result<String> {
        std::fs::read_to_string(self.folder.join(file))
    }

    async fn download_missing(&self) -> Result<(), Failure> {
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .build()
            .expect("the HTTP client's settings are fixed and valid");
        // One website that fails doesn't keep the others from being tried.
        let mut result = Ok(());
        for source in &self.sources {
            if !self.folder.join(source.file).is_file() {
                result = result.and(self.download_one(&http, source).await);
            }
        }
        result
    }

    async fn download_one(&self, http: &reqwest::Client, source: &Source) -> Result<(), Failure> {
        let response = http
            .get(&source.url)
            .send()
            .await
            .map_err(Failure::Connection)?;
        if !response.status().is_success() {
            return Err(Failure::Refused(response.status().as_u16()));
        }
        let bytes = response.bytes().await.map_err(Failure::Connection)?;

        let path = self.folder.join(source.file);
        let source = source.clone();
        tokio::task::spawn_blocking(move || {
            let text = unpack(&source, &bytes)?;
            save(&path, &text).map_err(Failure::Save)?;
            log::info!("language data: downloaded {}", source.file);
            Ok(())
        })
        .await
        .map_err(|_| Failure::Stopped)?
    }
}

/// Checks a download and returns the text to keep.
fn unpack(source: &Source, bytes: &[u8]) -> Result<String, Failure> {
    if let Some(expected) = &source.sha256
        && sha256(bytes) != *expected
    {
        return Err(Failure::Damaged);
    }
    let text = match source.format {
        Format::Plain => String::from_utf8(bytes.to_vec()).map_err(|_| Failure::Damaged)?,
        Format::Gzip => {
            let mut text = String::new();
            GzDecoder::new(bytes)
                .read_to_string(&mut text)
                .map_err(|_| Failure::Damaged)?;
            text
        }
        Format::Unihan => unihan_readings(bytes).map_err(|_| Failure::Damaged)?,
    };
    // Every source marks its comments this way, so this is a file without any data in it.
    if text
        .lines()
        .all(|l| l.trim().is_empty() || l.starts_with('#'))
    {
        return Err(Failure::Damaged);
    }
    Ok(text)
}

fn sha256(bytes: &[u8]) -> String {
    let mut hex = String::new();
    for byte in Sha256::digest(bytes) {
        write!(hex, "{byte:02x}").expect("writing to a string can't fail");
    }
    hex
}

fn unihan_readings(bytes: &[u8]) -> io::Result<String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    let mut all = String::new();
    zip.by_name("Unihan_Readings.txt")?
        .read_to_string(&mut all)?;
    let mut kept = String::new();
    for line in all.lines() {
        // Such as "U+957F	kHanyuPinlu	zhǎng(1879) cháng(1179)".
        let field = line.split('\t').nth(1);
        if line.starts_with("U+") && field.is_some_and(|field| UNIHAN_FIELDS.contains(&field)) {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    Ok(kept)
}

/// Writes the file under another name first, so that an interrupted one is never taken for
/// complete.
fn save(path: &Path, text: &str) -> io::Result<()> {
    let folder = path.parent().expect("the file is in the data folder");
    std::fs::create_dir_all(folder)?;
    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests;
