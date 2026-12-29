//! Lists of words that can be added to the vocabulary all at once.
//!
//! The words are in the text files in `word_lists/`, one on each line. A file has only the words
//! that its level adds to the ones below it.

use serde::Serialize;

use crate::Word;

/// One version of the HSK, with the lists of its levels.
#[derive(Debug, Serialize)]
pub struct Edition {
    pub id: &'static str,
    pub name: &'static str,
    /// Helps to choose between the editions.
    pub summary: &'static str,
    /// When its lists were last revised.
    pub revised: &'static str,
    pub made_by: &'static str,
    /// Where the copy in this app came from.
    pub source: &'static str,
    pub source_url: &'static str,
    pub official_url: &'static str,
    /// The lowest first.
    #[serde(skip)]
    levels: &'static [&'static str],
}

const MADE_BY: &str = "The Center for Language Education and Cooperation (formerly Hanban) and Chinese Testing International, who run the HSK, China’s standardized test of Chinese for non-native speakers";
pub(crate) const OFFICIAL_URL: &str = "https://www.chinesetest.cn";
pub(crate) const HSKHSK_URL: &str = "https://github.com/glxxyz/hskhsk.com";
pub(crate) const OPENHSK_URL: &str = "https://github.com/aixwork/hsk-3.0-word-list";

pub const EDITIONS: &[Edition] = &[
    Edition {
        id: "hsk-2.0",
        name: "HSK 2.0",
        summary: "The six-level test that was launched in 2010. Its lists are shorter.",
        revised: "2012",
        made_by: MADE_BY,
        source: "hskhsk.com",
        source_url: HSKHSK_URL,
        official_url: OFFICIAL_URL,
        levels: &[
            include_str!("word_lists/hsk-2.0-level-1.txt"),
            include_str!("word_lists/hsk-2.0-level-2.txt"),
            include_str!("word_lists/hsk-2.0-level-3.txt"),
        ],
    },
    Edition {
        id: "hsk-3.0",
        name: "HSK 3.0",
        summary: "The newer standard, with nine levels. Its lists are longer, and have nearly all the words of the same level of HSK 2.0.",
        revised: "November 2025",
        made_by: MADE_BY,
        source: "OpenHSK",
        source_url: OPENHSK_URL,
        official_url: OFFICIAL_URL,
        levels: &[
            include_str!("word_lists/hsk-3.0-level-1.txt"),
            include_str!("word_lists/hsk-3.0-level-2.txt"),
            include_str!("word_lists/hsk-3.0-level-3.txt"),
        ],
    },
];

/// The words up to a level of an edition. A level includes the ones below it.
#[derive(Debug, Clone, Copy)]
pub struct WordList {
    levels: &'static [&'static str],
}

impl WordList {
    /// `level` counts from 1.
    pub fn find(edition: &str, level: usize) -> Option<Self> {
        let edition = EDITIONS.iter().find(|known| known.id == edition)?;
        edition.list(level)
    }

    /// In simplified form, the lowest level first.
    pub fn words(self) -> impl Iterator<Item = &'static str> {
        self.levels.iter().flat_map(|level| level.lines())
    }
}

impl Edition {
    fn list(&self, level: usize) -> Option<WordList> {
        let levels = self.levels.get(..level).filter(|some| !some.is_empty())?;
        Some(WordList { levels })
    }

    /// How many words the list of each level has.
    pub fn sizes(&self) -> Vec<usize> {
        let lists = (1..).map_while(|level| self.list(level));
        lists.map(|list| list.words().count()).collect()
    }
}

/// The words of the lists that the dictionary doesn't have.
pub(crate) fn missing_from_dictionary(simplified: &str) -> Option<Word> {
    let (traditional, pinyin, meaning) = match simplified {
        "打篮球" => ("打籃球", "dǎ lán qiú", "to play basketball"),
        "踢足球" => ("踢足球", "tī zú qiú", "to play soccer; to play football"),
        _ => return None,
    };
    Some(Word {
        simplified: simplified.into(),
        traditional: traditional.into(),
        pinyin: pinyin.into(),
        meaning: meaning.into(),
        ignored: false,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_lists_are_complete_and_repeat_nothing() {
        let sizes = EDITIONS.iter().map(|edition| (edition.id, edition.sizes()));
        let expected = [
            ("hsk-2.0", vec![150, 301, 598]),
            ("hsk-3.0", vec![300, 497, 988]),
        ];
        assert!(sizes.eq(expected));
        for edition in EDITIONS {
            let words: Vec<_> = edition.list(3).unwrap().words().collect();
            let chinese = |c: char| ('\u{4e00}'..='\u{9fff}').contains(&c);
            assert!(
                words
                    .iter()
                    .all(|w| !w.is_empty() && w.chars().all(chinese))
            );
            assert_eq!(words.iter().collect::<HashSet<_>>().len(), words.len());
        }
    }

    #[test]
    fn a_level_includes_the_ones_below_it() {
        for edition in EDITIONS {
            let words = |level| edition.list(level).unwrap().words().collect::<Vec<_>>();
            assert!(words(2).starts_with(&words(1)));
            assert!(words(3).starts_with(&words(2)));
        }
    }

    #[test]
    fn only_lists_that_exist_are_found() {
        assert!(WordList::find("hsk-3.0", 3).is_some());
        for (edition, level) in [("hsk-3.0", 0), ("hsk-3.0", 4), ("hsk-1.0", 1)] {
            assert!(WordList::find(edition, level).is_none());
        }
    }
}
