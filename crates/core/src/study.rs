//! Study mode: which parts of a text can be looked up, and what each of them means.

use std::io;
use std::sync::Arc;

use serde::Serialize;
use tokio::sync::OnceCell;

use crate::splitter::is_chinese;
use crate::{DataState, Dictionary, Entry, LanguageData, Lookup, PieceKind, Splitter};

#[derive(Debug, thiserror::Error)]
pub enum StudyError {
    /// The message is shown to the user as it is.
    #[error("{0}")]
    Data(String),
    #[error("Couldn’t read the language data: {0}")]
    Read(#[from] io::Error),
}

/// Part of a text. Joining all of a text's parts gives it back exactly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub text: String,
    /// Whether it is a Chinese word that can be looked up.
    pub word: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Explanation {
    /// Likeliest first. Empty if the dictionary only has the word's characters.
    pub entries: Vec<Entry>,
    /// The different characters of a longer word, without any that aren't in the dictionary.
    /// Empty for a single character, which `entries` already covers.
    pub characters: Vec<Character>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Character {
    pub character: char,
    /// Likeliest first, and never empty.
    pub entries: Vec<Entry>,
}

struct Tools {
    splitter: Splitter,
    dictionary: Dictionary,
}

/// Loads the language data once, when it is first needed or [`Self::prepare`] is called, and then
/// keeps it in memory.
pub struct Study {
    data: Arc<LanguageData>,
    tools: OnceCell<Tools>,
}

impl Study {
    pub fn new(data: Arc<LanguageData>) -> Self {
        Self {
            data,
            tools: OnceCell::new(),
        }
    }

    /// Gets everything ready, so that the other calls answer at once. Waits for the download if
    /// it is running, and starts it if the data isn't there.
    pub async fn prepare(&self) -> Result<(), StudyError> {
        self.tools().await.map(drop)
    }

    pub async fn split(&self, text: &str) -> Result<Vec<Part>, StudyError> {
        Ok(self.tools().await?.split(text))
    }

    /// Takes a simplified word.
    pub async fn explain(&self, word: &str) -> Result<Explanation, StudyError> {
        Ok(self.tools().await?.explain(word))
    }

    async fn tools(&self) -> Result<&Tools, StudyError> {
        self.tools
            .get_or_try_init(|| async {
                if let DataState::Failed { message } = self.data.download().await {
                    return Err(StudyError::Data(message));
                }
                let data = self.data.clone();
                let tools = tokio::task::spawn_blocking(move || {
                    Ok::<_, io::Error>(Tools {
                        splitter: data.splitter()?,
                        dictionary: data.dictionary()?,
                    })
                });
                let tools = tools.await.map_err(io::Error::other).flatten();
                Ok(tools.inspect_err(|error| log::warn!("study mode: {error}"))?)
            })
            .await
    }
}

impl Tools {
    fn split(&self, text: &str) -> Vec<Part> {
        self.splitter
            .split(text)
            .into_iter()
            .map(|piece| Part {
                text: piece.text.into(),
                word: piece.kind == PieceKind::Word
                    && self.dictionary.look_up(piece.text) != Lookup::NotFound,
            })
            .collect()
    }

    fn explain(&self, word: &str) -> Explanation {
        let mut characters: Vec<Character> = Vec::new();
        if word.chars().nth(1).is_some() {
            for character in word.chars().filter(|&c| is_chinese(c)) {
                let entries = self.entries(&character.to_string());
                if !entries.is_empty() && characters.iter().all(|c| c.character != character) {
                    characters.push(Character { character, entries });
                }
            }
        }
        Explanation {
            entries: self.entries(word),
            characters,
        }
    }

    fn entries(&self, word: &str) -> Vec<Entry> {
        match self.dictionary.look_up(word) {
            Lookup::Found(entries) => entries.to_vec(),
            Lookup::Characters(_) | Lookup::NotFound => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CEDICT: &str = "\
電 电 [dian4] /electric/
腦 脑 [nao3] /brain/
電腦 电脑 [dian4 nao3] /computer/
謝 谢 [xie4] /to thank/
謝謝 谢谢 [xie4 xie5] /to thank/thanks/
長 长 [chang2] /long/
長 长 [zhang3] /to grow/
T恤 T恤 [T xu4] /T-shirt/
恤 恤 [xu4] /to pity/
";

    fn tools() -> Tools {
        Tools {
            splitter: Splitter::new(CEDICT, ""),
            dictionary: Dictionary::new(CEDICT, ""),
        }
    }

    fn characters(word: &str) -> Vec<char> {
        let explanation = tools().explain(word);
        explanation.characters.iter().map(|c| c.character).collect()
    }

    #[test]
    fn only_words_in_the_dictionary_can_be_looked_up() {
        let text = "Is 电脑 long?\n谢谢，囧！";
        let parts = tools().split(text);
        let words: Vec<_> = parts.iter().filter(|p| p.word).map(|p| &*p.text).collect();
        assert_eq!(words, ["电脑", "谢谢"]);
        assert_eq!(parts.iter().map(|p| &*p.text).collect::<String>(), text);
    }

    #[test]
    fn a_word_comes_with_its_characters() {
        let explanation = tools().explain("电脑");
        assert_eq!(explanation.entries[0].definitions, ["computer"]);
        assert_eq!(explanation.characters[1].entries[0].definitions, ["brain"]);
        assert_eq!(characters("电脑"), ['电', '脑']);
    }

    #[test]
    fn characters_are_only_listed_when_they_add_something() {
        assert!(characters("长").is_empty());
        assert_eq!(characters("谢谢"), ['谢']);
        assert_eq!(characters("T恤"), ['恤']);
        assert_eq!(characters("电囧"), ['电']);
    }

    #[test]
    fn every_reading_is_given() {
        let entries = tools().explain("长").entries;
        let pinyin: Vec<_> = entries.iter().map(|e| &*e.pinyin).collect();
        assert_eq!(pinyin, ["cháng", "zhǎng"]);
    }

    #[test]
    fn a_word_the_dictionary_lacks_has_no_entries_of_its_own() {
        let explanation = tools().explain("长电");
        assert!(explanation.entries.is_empty());
        assert_eq!(explanation.characters.len(), 2);
    }
}
