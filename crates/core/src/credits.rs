//! The free data and software that the app relies on, for the acknowledgements page.

use serde::Serialize;

use crate::word_lists::{HSKHSK_URL, OFFICIAL_URL, OPENHSK_URL};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Credit {
    pub name: &'static str,
    pub used_for: &'static str,
    pub url: &'static str,
    pub license: &'static str,
    pub license_url: Option<&'static str>,
    /// The license's text, where a link to it isn't enough.
    pub notice: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Credits {
    /// What understanding Chinese text relies on.
    pub language: &'static [Credit],
    /// The libraries the app uses directly.
    pub libraries: Vec<Credit>,
}

pub fn credits() -> Credits {
    Credits {
        language: LANGUAGE,
        libraries: LIBRARIES
            .iter()
            .map(|&(name, used_for, license, url)| Credit {
                name,
                used_for,
                url,
                license,
                license_url: None,
                notice: None,
            })
            .collect(),
    }
}

impl Credits {
    /// Whether the page links to this address. Nothing else should be opened for it.
    pub fn link_to(&self, url: &str) -> bool {
        self.language
            .iter()
            .chain(&self.libraries)
            .any(|credit| credit.url == url || credit.license_url == Some(url))
    }
}

const LANGUAGE: &[Credit] = &[
    Credit {
        name: "CC-CEDICT",
        used_for: "The Chinese-English dictionary, published by MDBG: the list of words, their pinyin and their meanings. The app rearranges it: it puts likelier readings first, writes pinyin with tone marks, and gives words that only add 儿 the meanings of the word without it.",
        url: "https://www.mdbg.net/chinese/dictionary?page=cc-cedict",
        license: "Creative Commons Attribution-ShareAlike 4.0",
        license_url: Some("https://creativecommons.org/licenses/by-sa/4.0/"),
        // The license asks for a link, not for its text.
        notice: None,
    },
    Credit {
        name: "Unihan",
        used_for: "The Unicode Consortium’s database of Chinese characters: how common each reading of a character is.",
        url: "https://www.unicode.org/charts/unihan.html",
        license: "Unicode License V3",
        license_url: Some("https://www.unicode.org/license.txt"),
        notice: Some(include_str!("credits/unicode.txt")),
    },
    Credit {
        name: "HSK word lists",
        used_for: "The words of each level, chosen by the Center for Language Education and Cooperation (formerly Hanban) and Chinese Testing International, who run the HSK. Only the words and their levels are used, with credit, to help people learn Chinese for free. They belong to their makers, who haven’t put them under an open license.",
        url: OFFICIAL_URL,
        license: "The official site’s legal notice",
        license_url: Some("https://www.chinesetest.cn/legal-notice"),
        notice: None,
    },
    Credit {
        name: "hskhsk.com",
        used_for: "The copy of the HSK 2.0 lists that the app’s words were taken from. Repeated words were removed. The license is for its author’s own work.",
        url: HSKHSK_URL,
        license: "MIT",
        license_url: None,
        notice: Some(include_str!("credits/hskhsk.txt")),
    },
    Credit {
        name: "OpenHSK",
        used_for: "The copy of the HSK 3.0 lists that the app’s words were taken from. Only the words were kept, and repeated ones were removed. The license is for its authors’ own work.",
        url: OPENHSK_URL,
        license: "Creative Commons Attribution 4.0",
        license_url: Some("https://creativecommons.org/licenses/by/4.0/"),
        notice: None,
    },
    Credit {
        name: "jieba",
        used_for: "How common each word is, for splitting text into words.",
        url: "https://github.com/fxsjy/jieba",
        license: "MIT",
        license_url: Some("https://github.com/fxsjy/jieba/blob/master/LICENSE"),
        notice: Some(include_str!("credits/jieba.txt")),
    },
    Credit {
        name: "jieba-rs",
        used_for: "Splitting text into words.",
        url: "https://github.com/messense/jieba-rs",
        license: "MIT",
        license_url: Some("https://github.com/messense/jieba-rs/blob/main/LICENSE"),
        notice: Some(include_str!("credits/jieba-rs.txt")),
    },
];

const EITHER: &str = "MIT or Apache 2.0";

/// Name, use, license and address. A test checks that no direct dependency is left out.
const LIBRARIES: &[(&str, &str, &str, &str)] = &[
    ("Tauri", "The app’s window", EITHER, "https://tauri.app"),
    ("Svelte", "Drawing the screens", "MIT", "https://svelte.dev"),
    ("SQLite", "Storage", "Public domain", "https://sqlite.org"),
    (
        "rusqlite",
        "Storage",
        "MIT",
        "https://github.com/rusqlite/rusqlite",
    ),
    (
        "fsrs",
        "Working out when each word is due",
        "BSD 3-Clause",
        "https://github.com/open-spaced-repetition/fsrs-rs",
    ),
    (
        "reqwest",
        "Internet requests",
        EITHER,
        "https://github.com/seanmonstar/reqwest",
    ),
    ("tokio", "Background work", "MIT", "https://tokio.rs"),
    (
        "async-trait",
        "Background work",
        EITHER,
        "https://github.com/dtolnay/async-trait",
    ),
    (
        "serde",
        "Reading and writing data",
        EITHER,
        "https://serde.rs",
    ),
    (
        "serde_json",
        "Reading and writing data",
        EITHER,
        "https://github.com/serde-rs/json",
    ),
    (
        "chrono",
        "Dates and times",
        EITHER,
        "https://github.com/chronotope/chrono",
    ),
    (
        "fastrand",
        "Random choices",
        EITHER,
        "https://github.com/smol-rs/fastrand",
    ),
    (
        "flate2",
        "Unpacking downloads",
        EITHER,
        "https://github.com/rust-lang/flate2-rs",
    ),
    (
        "zip",
        "Unpacking downloads",
        "MIT",
        "https://github.com/zip-rs/zip2",
    ),
    (
        "sha2",
        "Checking downloads",
        EITHER,
        "https://github.com/RustCrypto/hashes",
    ),
    (
        "tempfile",
        "Saving files safely",
        EITHER,
        "https://github.com/Stebalien/tempfile",
    ),
    (
        "security-framework",
        "The macOS Keychain",
        EITHER,
        "https://github.com/kornelski/rust-security-framework",
    ),
    (
        "thiserror",
        "Error messages",
        EITHER,
        "https://github.com/dtolnay/thiserror",
    ),
    (
        "uuid",
        "Telling chats apart",
        EITHER,
        "https://github.com/uuid-rs/uuid",
    ),
    ("log", "Logging", EITHER, "https://github.com/rust-lang/log"),
    (
        "env_logger",
        "Logging",
        EITHER,
        "https://github.com/rust-cli/env_logger",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_direct_dependency_is_credited() {
        let credits = credits();
        let credited = |name: &str| {
            // Tauri's own packages count as Tauri.
            (name.starts_with("tauri") || name == "chinese-practice-core")
                || credits
                    .language
                    .iter()
                    .chain(&credits.libraries)
                    .any(|credit| credit.name == name)
        };
        for manifest in [
            include_str!("../Cargo.toml"),
            include_str!("../../../src-tauri/Cargo.toml"),
        ] {
            let mut shipped = false;
            let mut count = 0;
            for line in manifest.lines() {
                if line.starts_with('[') {
                    shipped = line.ends_with("dependencies]")
                        && !line.contains("dev-dependencies")
                        && !line.contains("build-dependencies");
                } else if shipped && let Some((name, _)) = line.split_once('=') {
                    let name = name.split('.').next().unwrap().trim();
                    assert!(credited(name), "{name} isn't credited");
                    count += 1;
                }
            }
            assert!(count > 0);
        }
    }

    #[test]
    fn links_only_to_what_is_credited() {
        let credits = credits();
        assert!(credits.link_to("https://creativecommons.org/licenses/by-sa/4.0/"));
        assert!(credits.link_to("https://tauri.app"));
        for edition in crate::EDITIONS {
            assert!(credits.link_to(edition.official_url));
            assert!(credits.link_to(edition.source_url));
        }
        assert!(!credits.link_to("https://example.com"));
        assert!(!credits.link_to(""));
    }
}
