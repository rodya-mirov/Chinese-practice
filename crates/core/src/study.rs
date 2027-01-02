//! Study mode: which parts of a text can be looked up, and what each of them means.

use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::{Arc, RwLock};

use chrono::{DateTime, TimeZone, Utc};
use serde::Serialize;
use tokio::sync::OnceCell;
use uuid::Uuid;

use crate::splitter::is_chinese;
use crate::word_lists::missing_from_dictionary;
use crate::{
    BackupReason, CardId, DataState, Dictionary, Drill, Entry, LanguageData, ListedConstruction,
    Lookup, PieceKind, SavedPractice, ScheduledWord, Splitter, State, Vocabulary, VocabularyError,
    Word, WordList,
};

#[derive(Debug, thiserror::Error)]
pub enum StudyError {
    /// The message is shown to the user as it is.
    #[error("{0}")]
    Data(String),
    #[error("Couldn’t read the language data: {0}")]
    Read(#[from] io::Error),
    #[error(transparent)]
    Vocabulary(#[from] VocabularyError),
    #[error("The dictionary doesn’t have that word.")]
    UnknownWord,
}

/// Part of a text. Joining all of a text's parts gives it back exactly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub text: String,
    /// Whether it is a Chinese word that can be looked up.
    pub word: bool,
    /// Whether it is in the user's vocabulary, as far as that can be read.
    pub saved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Explanation {
    /// Likeliest first. From the user's vocabulary if the dictionary doesn't have the word. Empty
    /// if only its characters are known.
    pub entries: Vec<Entry>,
    /// The different characters of a longer word, without any that aren't in the dictionary.
    /// Empty for a single character, which `entries` already covers.
    pub characters: Vec<Character>,
    /// Whether it is in the user's vocabulary. `None` if that can't be read.
    pub saved: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Character {
    pub character: char,
    /// Likeliest first, and never empty.
    pub entries: Vec<Entry>,
}

/// The flashcards of a chat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Practice {
    /// Its words that are up for review or were looked up in it, each once. Due ones come first,
    /// then those that were only looked up, then new ones. Otherwise they are in the order of the
    /// chat. After an interruption, those that aren't finished, in the order of the [`Drill`].
    pub cards: Vec<Card>,
    /// The construction of its story, if that is up for review. Its card comes before the others.
    pub construction: Option<ListedConstruction>,
    pub drill: Drill,
}

impl Practice {
    /// The words on the cards.
    pub fn words(&self) -> Vec<String> {
        let words = self.cards.iter().map(|card| &card.word.word.simplified);
        words.cloned().collect()
    }

    /// What has to be remembered to go on with it later.
    pub fn to_save(&self, started: DateTime<Utc>) -> SavedPractice {
        let construction = self.construction.as_ref();
        SavedPractice {
            started,
            cards: self.words(),
            construction: construction.map(|listed| listed.construction.id.clone()),
            ..SavedPractice::default()
        }
    }
}

/// A word to practise.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    #[serde(flatten)]
    pub word: ScheduledWord,
    /// The same as in study mode, likeliest first. From the user's vocabulary if the dictionary
    /// doesn't have the word.
    pub entries: Vec<Entry>,
    /// How often it was looked up in the chat.
    pub looked_up: u32,
}

/// A word that isn't in the vocabulary.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OtherWord {
    #[serde(flatten)]
    pub word: Word,
    /// The same as in study mode, likeliest first.
    pub entries: Vec<Entry>,
}

/// What adding a list of words would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListPreview {
    /// How many words the list has.
    pub words: usize,
    /// Those that aren't in the vocabulary, in the order of the list.
    pub new: Vec<Word>,
    /// How many words the vocabulary has now.
    pub vocabulary: usize,
}

struct Tools {
    /// Gets the vocabulary's words too.
    splitter: RwLock<Splitter>,
    dictionary: Dictionary,
}

/// Loads the language data once, when it is first needed or [`Self::prepare`] is called, and then
/// keeps it in memory.
pub struct Study {
    data: Arc<LanguageData>,
    vocabulary: Arc<Vocabulary>,
    tools: OnceCell<Tools>,
}

impl Study {
    /// Works without the vocabulary too, if there is a problem with it.
    pub fn new(data: Arc<LanguageData>, vocabulary: Arc<Vocabulary>) -> Self {
        Self {
            data,
            vocabulary,
            tools: OnceCell::new(),
        }
    }

    /// Gets everything ready, so that the other calls answer at once. Waits for the download if
    /// it is running, and starts it if the data isn't there.
    pub async fn prepare(&self) -> Result<(), StudyError> {
        self.tools().await.map(drop)
    }

    pub async fn split(&self, text: &str) -> Result<Vec<Part>, StudyError> {
        let tools = self.tools().await?;
        let saved = self.vocabulary(|vocabulary| words(&vocabulary)).await;
        Ok(tools.split(text, &saved.unwrap_or_default()))
    }

    /// Finds the words of a chat that aren't in the vocabulary, as they would be added, each once and
    /// in the order of its texts.
    pub async fn new_words(&self, texts: &[String]) -> Result<Vec<OtherWord>, StudyError> {
        let tools = self.tools().await?;
        let vocabulary = self.vocabulary.clone();
        let words = tokio::task::spawn_blocking(move || vocabulary.words());
        let words = words.await.map_err(io::Error::other)??;
        let saved = words.into_iter().map(|word| word.simplified).collect();
        let mut met = HashSet::new();
        let mut others = Vec::new();
        for part in texts.iter().flat_map(|text| tools.split(text, &saved)) {
            if part.word && !part.saved && met.insert(part.text.clone()) {
                let entries = tools.entries(&part.text);
                let word = tools.new_word(&part.text);
                others.extend(word.map(|word| OtherWord { word, entries }));
            }
        }
        Ok(others)
    }

    /// Finds the flashcards for the texts of a chat: its words that are up for review, and those
    /// that were looked up in it, which are the lookups recorded for these `messages`. The words
    /// that its story was asked for count even inside a longer word, such as 雪 in 下雪. Otherwise
    /// they could be asked for again and again without ever getting a card. So do those that were
    /// looked up, because the text may have been split in another way then.
    ///
    /// `construction` is the id of the one that its story was asked for and uses. It gets a card only
    /// if it is up for review.
    ///
    /// If it was `started` before, it goes on with those of the same cards that aren't finished,
    /// whatever is up for review now.
    pub async fn practice<Tz>(
        &self,
        texts: &[String],
        asked: &[String],
        construction: Option<&str>,
        messages: &[Uuid],
        started: Option<&SavedPractice>,
        now: DateTime<Tz>,
    ) -> Result<Practice, StudyError>
    where
        Tz: TimeZone + 'static,
        DateTime<Tz>: Send,
    {
        let tools = self.tools().await?;
        let vocabulary = self.vocabulary.clone();
        let messages = messages.to_vec();
        let practice = started.cloned();
        let at = now.clone();
        let read = tokio::task::spawn_blocking(move || {
            let drill = practice.map(|practice| vocabulary.drill(&practice, &now));
            Ok::<_, VocabularyError>((
                vocabulary.schedule(&now)?,
                vocabulary.constructions(&now)?,
                vocabulary.lookups_in(&messages)?,
                drill.transpose()?,
            ))
        });
        let (schedule, constructions, lookups, drill) = read.await.map_err(io::Error::other)??;
        let saved = schedule.iter().map(|w| w.word.simplified.clone()).collect();
        let mut words: HashMap<_, _> = schedule
            .into_iter()
            .map(|word| (word.word.simplified.clone(), word))
            .collect();
        // Taken out when it is first met, so each is there once.
        let mut card = |word: &String| {
            let word = words.remove(word)?;
            let entries = tools.entries_or_saved(&word.word.simplified, Some(&word.word));
            let looked_up = lookups.get(&word.word.simplified).copied();
            Some(Card {
                word,
                entries,
                looked_up: looked_up.unwrap_or_default(),
            })
        };
        if let Some(drill) = drill {
            let (mut cards, mut left) = (Vec::new(), None);
            for id in &drill.left {
                match id {
                    CardId::Word(word) => cards.extend(card(word)),
                    CardId::Construction(id) => left = Some(id),
                }
            }
            let mut constructions = constructions.into_iter();
            return Ok(Practice {
                cards,
                construction: constructions.find(|one| Some(&one.construction.id) == left),
                drill,
            });
        }

        let mut cards = Vec::new();
        for text in texts {
            let whole = asked.iter().chain(lookups.keys());
            let places = whole.map(|word| (text.find(&**word), word.clone()));
            let mut found: Vec<_> = places.filter(|(place, _)| place.is_some()).collect();
            let mut end = 0;
            for part in tools.split(text, &saved) {
                let start = end;
                end += part.text.len();
                found.push((Some(start), part.text));
            }
            found.sort_by_key(|(place, _)| *place);
            cards.extend(found.iter().filter_map(|(_, word)| card(word)));
        }
        cards.retain(|card| card.word.up || card.looked_up > 0 && !card.word.word.ignored);
        // New words are always up for review, if they aren't ignored.
        cards.sort_by_key(|card| match card.word.schedule.state {
            State::New => 2,
            _ if card.word.up => 0,
            _ => 1,
        });
        let mut constructions = constructions.into_iter();
        let mut practice = Practice {
            cards,
            construction: constructions
                .find(|one| Some(&*one.construction.id) == construction && one.up),
            drill: Drill::default(),
        };
        let saved = practice.to_save(at.to_utc());
        let vocabulary = self.vocabulary.clone();
        let drill = tokio::task::spawn_blocking(move || vocabulary.drill(&saved, &at));
        practice.drill = drill.await.map_err(io::Error::other)??;
        Ok(practice)
    }

    /// Adds a word to the vocabulary, with what the dictionary says about it. Does nothing if it is
    /// there already.
    pub async fn add(&self, word: &str) -> Result<(), StudyError> {
        let tools = self.tools().await?;
        let word = tools.new_word(word).ok_or(StudyError::UnknownWord)?;
        let vocabulary = self.vocabulary.clone();
        let added = tokio::task::spawn_blocking(move || vocabulary.add_words(&[word]));
        added.await.map_err(io::Error::other)??;
        Ok(())
    }

    /// What adding a list would do. Changes nothing.
    pub async fn preview(&self, list: WordList) -> Result<ListPreview, StudyError> {
        let tools = self.tools().await?;
        let vocabulary = self.vocabulary.clone();
        let words = tokio::task::spawn_blocking(move || vocabulary.words());
        let words = words.await.map_err(io::Error::other)??;
        let saved: HashSet<_> = words.iter().map(|word| &*word.simplified).collect();
        let new = list.words().filter(|word| !saved.contains(word));
        Ok(ListPreview {
            words: list.words().count(),
            new: new.filter_map(|word| tools.list_word(word)).collect(),
            vocabulary: words.len(),
        })
    }

    /// Adds the words of a list that aren't in the vocabulary yet, as new ones, after backing it
    /// up. Returns how many there were. If anything fails, nothing is added.
    pub async fn add_list(&self, list: WordList, now: DateTime<Utc>) -> Result<usize, StudyError> {
        let new = self.preview(list).await?.new;
        if new.is_empty() {
            return Ok(0);
        }
        let vocabulary = self.vocabulary.clone();
        let added = tokio::task::spawn_blocking(move || {
            vocabulary.back_up(BackupReason::BeforeList, now)?;
            vocabulary.add_words(&new)
        });
        Ok(added.await.map_err(io::Error::other)??)
    }

    /// How often each of these words is in a text, in the same order.
    pub async fn count(&self, words: &[String], text: &str) -> Result<Vec<usize>, StudyError> {
        let parts = self.split(text).await?;
        let uses = |word: &String| parts.iter().filter(|part| part.text == *word).count();
        Ok(words.iter().map(uses).collect())
    }

    /// Writes to the log how often a story uses the words it was asked for.
    pub async fn log_uses(&self, words: &[String], text: &str) {
        if words.is_empty() {
            return;
        }
        match self.count(words, text).await {
            Ok(uses) => {
                let uses = words.iter().zip(uses);
                let uses: Vec<_> = uses.map(|(word, n)| format!("{word} {n}×")).collect();
                log::info!("words to practise in the story: {}", uses.join(", "));
            }
            Err(error) => log::warn!("The words to practise weren’t counted: {error}"),
        }
    }

    /// Takes a simplified word.
    pub async fn explain(&self, word: &str) -> Result<Explanation, StudyError> {
        let tools = self.tools().await?;
        let wanted = word.to_string();
        let saved = self.vocabulary(move |vocabulary| {
            let word = vocabulary.word(&wanted);
            word.inspect_err(|error| log::warn!("study mode: {error}"))
                .ok()
        });
        Ok(tools.explain(word, saved.await))
    }

    /// Reads from the vocabulary each time, because it can change while the app is open.
    async fn vocabulary<T: Send + 'static>(
        &self,
        read: impl FnOnce(Arc<Vocabulary>) -> Option<T> + Send + 'static,
    ) -> Option<T> {
        let vocabulary = self.vocabulary.clone();
        let read = tokio::task::spawn_blocking(move || read(vocabulary));
        read.await.ok().flatten()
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
                        splitter: RwLock::new(data.splitter()?),
                        dictionary: data.dictionary()?,
                    })
                });
                let tools = tools.await.map_err(io::Error::other).flatten();
                Ok(tools.inspect_err(|error| log::warn!("study mode: {error}"))?)
            })
            .await
    }
}

/// In one text, without repeating any.
fn distinct<'a>(texts: impl Iterator<Item = &'a str>) -> String {
    let mut distinct = Vec::new();
    for text in texts {
        if !distinct.contains(&text) {
            distinct.push(text);
        }
    }
    distinct.join(" / ")
}

/// The vocabulary has them all in one text, which can be empty.
fn definitions(meaning: &str) -> Vec<String> {
    let definitions = meaning.split("; ").filter(|text| !text.is_empty());
    definitions.map(Into::into).collect()
}

/// Every word in the vocabulary, in simplified form.
fn words(vocabulary: &Vocabulary) -> Option<HashSet<String>> {
    let words = vocabulary
        .words()
        .inspect_err(|error| log::warn!("study mode: {error}"));
    Some(words.ok()?.into_iter().map(|w| w.simplified).collect())
}

impl Tools {
    /// So that the splitter finds the vocabulary's words, also ones added while the app is open.
    fn add_words(&self, saved: &HashSet<String>) {
        let splitter = self.splitter.read().unwrap();
        let mut new: Vec<_> = saved.iter().filter(|w| !splitter.has_word(w)).collect();
        drop(splitter);
        if !new.is_empty() {
            // Each one's frequency depends on those before it, so the order is always the same.
            new.sort();
            let mut splitter = self.splitter.write().unwrap();
            new.into_iter().for_each(|word| splitter.add_word(word));
        }
    }

    fn split(&self, text: &str, saved: &HashSet<String>) -> Vec<Part> {
        self.add_words(saved);
        self.splitter
            .read()
            .unwrap()
            .split(text)
            .into_iter()
            .map(|piece| {
                let saved = saved.contains(piece.text);
                Part {
                    text: piece.text.into(),
                    word: piece.kind == PieceKind::Word
                        && (saved || self.dictionary.look_up(piece.text) != Lookup::NotFound),
                    saved,
                }
            })
            .collect()
    }

    /// `saved` is what the vocabulary has for the word, or `None` if it couldn't be read.
    fn explain(&self, word: &str, saved: Option<Option<Word>>) -> Explanation {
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
            entries: self.entries_or_saved(word, saved.as_ref().and_then(Option::as_ref)),
            characters,
            saved: saved.as_ref().map(Option::is_some),
        }
    }

    /// What the dictionary has for a word, or else what the vocabulary has.
    fn entries_or_saved(&self, word: &str, saved: Option<&Word>) -> Vec<Entry> {
        let mut entries = self.entries(word);
        if entries.is_empty()
            && let Some(word) = saved
        {
            entries.push(Entry {
                traditional: word.traditional.clone(),
                pinyin: word.pinyin.clone(),
                definitions: definitions(&word.meaning),
            });
        }
        entries
    }

    /// A word as it would be added to the vocabulary: one, with all its readings. `None` if the
    /// dictionary only has its characters.
    fn new_word(&self, simplified: &str) -> Option<Word> {
        let all = self.entries(simplified);
        // Surnames and spellings of other words only matter if there is nothing else.
        let minor = |entry: &&Entry| entry.is_surname() || entry.is_variant();
        let mut entries: Vec<_> = all.iter().filter(|entry| !minor(entry)).collect();
        if entries.is_empty() {
            entries = all.iter().collect();
        }
        let first = entries.first()?;
        // Names have a capital letter, as in 东北: "dōng běi", "Dōng běi". That is one reading.
        let alike = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        let mut readings: Vec<&str> = Vec::new();
        for entry in &entries {
            if !readings.iter().any(|reading| alike(reading, &entry.pinyin)) {
                readings.push(&entry.pinyin);
            }
        }
        // Such as "variant of 岁[suì], year" for 岁, about the traditional form.
        let itself = format!("variant of {simplified}[");
        let mut meanings = Vec::new();
        for entry in &entries {
            for definition in &entry.definitions {
                if definition.starts_with(&itself) && !entry.is_variant() {
                    continue;
                }
                // The first reading goes without saying.
                let meaning = if alike(&entry.pinyin, &first.pinyin) {
                    definition.clone()
                } else {
                    format!("{definition} ({})", entry.pinyin)
                };
                // Such as 那里, which has two traditional spellings.
                if !meanings.contains(&meaning) {
                    meanings.push(meaning);
                }
            }
        }
        Some(Word {
            simplified: simplified.into(),
            traditional: distinct(entries.iter().map(|entry| &*entry.traditional)),
            pinyin: distinct(readings.into_iter()),
            meaning: meanings.join("; "),
            ignored: false,
        })
    }

    /// A word of one of the app's own lists, as it would be added. The dictionary has them all,
    /// but a later version of it could lose one, and the rest of the list is still useful then.
    fn list_word(&self, simplified: &str) -> Option<Word> {
        let word = self.new_word(simplified);
        let word = word.or_else(|| missing_from_dictionary(simplified));
        if word.is_none() {
            log::warn!("The dictionary doesn’t have {simplified}, so it is left out of the list.");
        }
        word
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
    use crate::{BackupReason, Grade};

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
            splitter: RwLock::new(Splitter::new(CEDICT, "")),
            dictionary: Dictionary::new(CEDICT, ""),
        }
    }

    fn characters(word: &str) -> Vec<char> {
        let explanation = tools().explain(word, None);
        explanation.characters.iter().map(|c| c.character).collect()
    }

    #[test]
    fn only_words_in_the_dictionary_can_be_looked_up() {
        let text = "Is 电脑 long?\n谢谢，囧！";
        let parts = tools().split(text, &HashSet::new());
        let words: Vec<_> = parts.iter().filter(|p| p.word).map(|p| &*p.text).collect();
        assert_eq!(words, ["电脑", "谢谢"]);
        assert_eq!(parts.iter().map(|p| &*p.text).collect::<String>(), text);
    }

    #[test]
    fn a_word_comes_with_its_characters() {
        let explanation = tools().explain("电脑", None);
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
        let entries = tools().explain("长", None).entries;
        let pinyin: Vec<_> = entries.iter().map(|e| &*e.pinyin).collect();
        assert_eq!(pinyin, ["cháng", "zhǎng"]);
    }

    #[test]
    fn a_word_the_dictionary_lacks_has_no_entries_of_its_own() {
        let explanation = tools().explain("长电", Some(None));
        assert!(explanation.entries.is_empty());
        assert_eq!(explanation.characters.len(), 2);
        assert_eq!(explanation.saved, Some(false));
    }

    fn word(simplified: &str) -> Word {
        Word {
            simplified: simplified.into(),
            traditional: "長電".into(),
            pinyin: "cháng diàn".into(),
            meaning: "one thing; another".into(),
            ignored: false,
        }
    }

    #[test]
    fn a_saved_word_the_dictionary_lacks_is_explained_by_the_vocabulary() {
        let explanation = tools().explain("长电", Some(Some(word("长电"))));
        assert_eq!(explanation.saved, Some(true));
        assert_eq!(explanation.entries[0].pinyin, "cháng diàn");
        assert_eq!(explanation.entries[0].definitions, ["one thing", "another"]);
        let unexplained = Word {
            meaning: String::new(),
            ..word("长电")
        };
        let explanation = tools().explain("长电", Some(Some(unexplained)));
        assert!(explanation.entries[0].definitions.is_empty());
        // Otherwise the dictionary knows more.
        let explanation = tools().explain("电脑", Some(Some(word("电脑"))));
        assert_eq!(explanation.entries.len(), 1);
        assert_eq!(explanation.entries[0].definitions, ["computer"]);
    }

    /// With the language data above, in a folder of its own.
    fn study(folder: &std::path::Path, vocabulary: Vocabulary) -> Study {
        for (file, text) in [
            ("cedict.txt", CEDICT),
            ("jieba-frequencies.txt", ""),
            ("unihan-readings.txt", ""),
        ] {
            std::fs::write(folder.join(file), text).unwrap();
        }
        Study::new(Arc::new(LanguageData::new(folder)), Arc::new(vocabulary))
    }

    #[tokio::test]
    async fn words_of_the_vocabulary_are_found_and_marked() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        let vocabulary = Vocabulary::new(&path);
        // Neither the dictionary nor its characters have the last one.
        let words = [word("长电"), word("谢谢"), word("囧囧")];
        vocabulary.add_words(&words).unwrap();
        let study = study(folder.path(), Vocabulary::new(&path));

        let parts = study.split("电脑长电，谢谢囧囧。").await.unwrap();
        let shown: Vec<_> = parts.iter().map(|p| (&*p.text, p.word, p.saved)).collect();
        assert_eq!(
            shown,
            [
                ("电脑", true, false),
                ("长电", true, true),
                ("，", false, false),
                ("谢谢", true, true),
                ("囧囧", true, true),
                ("。", false, false),
            ]
        );
        assert_eq!(study.explain("谢谢").await.unwrap().saved, Some(true));
        assert_eq!(study.explain("电脑").await.unwrap().saved, Some(false));

        let asked = ["谢谢", "脑", "长电", "长"].map(String::from);
        let uses = study.count(&asked, "谢谢，电脑，长电，长，谢谢！").await;
        // 电脑 isn't a use of 脑.
        assert_eq!(uses.unwrap(), [2, 0, 1, 1]);

        // Added while the app is open, one of them only known to the vocabulary.
        vocabulary.add_words(&[word("电脑"), word("脑长")]).unwrap();
        assert_eq!(study.split("脑长").await.unwrap().len(), 1);
        assert!(study.split("电脑").await.unwrap()[0].saved);
        assert_eq!(study.explain("电脑").await.unwrap().saved, Some(true));
    }

    #[tokio::test]
    async fn practice_has_each_word_that_is_up_for_review_once() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        let vocabulary = Vocabulary::new(&path);
        let ignored = Word {
            ignored: true,
            ..word("恤")
        };
        let words = [word("电脑"), word("谢谢"), word("长"), word("脑"), ignored];
        vocabulary.add_words(&words).unwrap();
        let time = |at: &str| at.parse::<DateTime<Utc>>().unwrap();
        let grade = |word, grade, at| {
            vocabulary
                .grade(&CardId::word(word), grade, 1_000, &time(at))
                .unwrap()
        };
        grade("长", Grade::Easy, "2027-01-01T12:00:00Z");
        grade("谢谢", Grade::Easy, "2027-02-01T12:00:00Z");
        let study = study(folder.path(), Vocabulary::new(&path));

        let texts = ["电脑", "谢谢，电脑很长。恤。", "Is 长 here?"].map(String::from);
        let practice = async |now| {
            let practice = study
                .practice(&texts, &[], None, &[], None, time(now))
                .await
                .unwrap();
            let cards = practice.cards.into_iter();
            cards
                .map(|card| card.word.word.simplified)
                .collect::<Vec<_>>()
        };
        // The due one comes first. 脑 is only in another word.
        assert_eq!(practice("2027-02-01T13:00:00Z").await, ["长", "电脑"]);
        // Once they are practised, only the forgotten one is up for review.
        grade("长", Grade::Good, "2027-02-01T13:00:00Z");
        grade("电脑", Grade::Again, "2027-02-01T13:00:00Z");
        assert_eq!(practice("2027-02-01T13:01:00Z").await, ["电脑"]);
    }

    #[test]
    fn a_new_word_has_all_its_readings() {
        let long = tools().new_word("长").unwrap();
        assert_eq!(long.traditional, "長");
        assert_eq!(long.pinyin, "cháng / zhǎng");
        assert_eq!(long.meaning, "long; to grow (zhǎng)");
        assert!(!long.ignored);

        let cedict = "\
張 张 [zhang1] /to open up/sheet/
張 张 [Zhang1] /surname Zhang/
面 面 [mian4] /face/
麵 面 [mian4] /flour/face/
麪 面 [mian4] /variant of 麵|面[mian4]/
王 王 [Wang2] /surname Wang/
東北 东北 [Dong1 bei3] /Northeast China/Manchuria/
東北 东北 [dong1 bei3] /northeast/
明朝 明朝 [Ming2 chao2] /Ming Dynasty (1368-1644)/
明朝 明朝 [ming2 zhao1] /tomorrow morning/
腳 脚 [jiao3] /foot/
腳 脚 [jue2] /role (variant of 角[jue2])/
";
        let tools = Tools {
            splitter: RwLock::new(Splitter::new(cedict, "")),
            dictionary: Dictionary::new(cedict, ""),
        };
        let word = |word| {
            let word = tools.new_word(word).unwrap();
            (word.traditional, word.pinyin, word.meaning)
        };
        let expected = |a: &str, b: &str, c: &str| (a.into(), b.into(), c.into());
        assert_eq!(word("张"), expected("張", "zhāng", "to open up; sheet"));
        assert_eq!(word("面"), expected("面 / 麵", "miàn", "face; flour"));
        assert_eq!(word("王"), expected("王", "Wáng", "surname Wang"));
        // Places and dynasties aren't surnames, though they have capital letters too.
        let northeast = "northeast; Northeast China; Manchuria";
        assert_eq!(word("东北"), expected("東北", "dōng běi", northeast));
        let dynasty = "Ming Dynasty (1368-1644); tomorrow morning (míng zhāo)";
        assert_eq!(
            word("明朝"),
            expected("明朝", "Míng cháo / míng zhāo", dynasty)
        );
        let foot = "foot; role (variant of 角[jué]) (jué)";
        assert_eq!(word("脚"), expected("腳", "jiǎo / jué", foot));
    }

    #[test]
    fn meanings_do_not_only_point_to_other_entries() {
        let cedict = "\
麵條 面条 [mian4 tiao2] /noodles/
麵條兒 面条儿 [mian4 tiao2 r5] /erhua variant of 麵條|面条[mian4 tiao2]/
女孩 女孩 [nu:3 hai2] /girl; lass/
女孩兒 女孩儿 [nu:3 hai2 r5] /erhua form of 女孩[nu:3 hai2]/
好玩 好玩 [hao3 wan2] /amusing/fun/
好玩 好玩 [hao4 wan2] /to be playful/
好玩兒 好玩儿 [hao3 wan2 r5] /erhua variant of 好玩[hao3 wan2]/
沒門兒 没门儿 [mei2 men2 r5] /erhua variant of 沒門|没门[mei2 men2]/
嵗 岁 [sui4] /variant of 歲|岁[sui4], year/years old/
歲 岁 [sui4] /year/
花 花 [hua1] /flower/variant of 花[hua1]/
花兒 花儿 [hua1 r5] /erhua variant of 花[hua1]/
";
        let tools = Tools {
            splitter: RwLock::new(Splitter::new(cedict, "")),
            dictionary: Dictionary::new(cedict, ""),
        };
        let meaning = |word| tools.new_word(word).unwrap().meaning;
        assert_eq!(meaning("面条儿"), "noodles");
        assert_eq!(meaning("女孩儿"), "girl; lass");
        // Only the reading that it is a form of.
        assert_eq!(meaning("好玩儿"), "amusing; fun");
        // Better than nothing.
        assert_eq!(meaning("没门儿"), "erhua variant of 没门[méi mén]");
        // The note is only about the traditional form.
        assert_eq!(meaning("岁"), "years old; year");
        // Cards and lookups show these, and not what is saved.
        assert_eq!(tools.entries("面条儿")[0].definitions, ["noodles"]);
        let saved = word("面条儿");
        let entries = tools.entries_or_saved("面条儿", Some(&saved));
        assert_eq!(entries[0].definitions, ["noodles"]);
        assert_eq!(meaning("花儿"), "flower");
        let noodles = tools.new_word("面条儿").unwrap();
        assert_eq!(noodles.traditional, "麵條兒");
        assert!(noodles.pinyin.starts_with("miàn tiáo"));
    }

    #[tokio::test]
    async fn a_practice_opens_without_words_that_a_restore_took_away() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        let vocabulary = Vocabulary::new(&path);
        vocabulary.add_words(&[word("谢谢")]).unwrap();
        let now = Utc::now();
        vocabulary.back_up(BackupReason::Asked, now).unwrap();
        vocabulary.add_words(&[word("电脑")]).unwrap();
        let study = study(folder.path(), Vocabulary::new(&path));
        let texts = ["谢谢，电脑。".to_string()];
        let practice = study
            .practice(&texts, &[], None, &[], None, now)
            .await
            .unwrap();
        let started = SavedPractice {
            started: now,
            cards: practice.words(),
            ..SavedPractice::default()
        };
        assert_eq!(started.cards, ["谢谢", "电脑"]);

        let name = vocabulary.backups().unwrap()[0].name.clone();
        vocabulary.restore(&name, now).unwrap();

        let practice = study
            .practice(&texts, &[], None, &[], Some(&started), now)
            .await;
        assert_eq!(practice.unwrap().words(), ["谢谢"]);
    }

    #[tokio::test]
    async fn words_outside_the_vocabulary_can_be_added() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        let vocabulary = Vocabulary::new(&path);
        vocabulary.add_words(&[word("谢谢")]).unwrap();
        let study = study(folder.path(), Vocabulary::new(&path));
        let texts = ["长，谢谢，囧。", "电脑很长。"].map(String::from);
        let practice = async || {
            let practice = study
                .practice(&texts, &[], None, &[], None, Utc::now())
                .await
                .unwrap();
            let cards = practice
                .cards
                .into_iter()
                .map(|card| card.word.word.simplified);
            let others = study.new_words(&texts).await.unwrap().into_iter();
            let others = others.map(|other| other.word.simplified);
            (cards.collect::<Vec<_>>(), others.collect::<Vec<_>>())
        };
        // Without what the dictionary doesn't have. Asking changes nothing.
        for _ in 0..2 {
            assert_eq!(
                practice().await,
                (vec!["谢谢".into()], vec!["长".into(), "电脑".into()])
            );
        }

        study.add("电脑").await.unwrap();
        study.add("电脑").await.unwrap();
        let added = vocabulary.word("电脑").unwrap().unwrap();
        assert_eq!(added.meaning, "computer");
        assert!(
            vocabulary
                .reviews(&CardId::word("电脑"))
                .unwrap()
                .is_empty()
        );
        // It is new, and the skipped one is offered again.
        assert_eq!(
            practice().await,
            (vec!["谢谢".into(), "电脑".into()], vec!["长".into()])
        );
        let unknown = study.add("囧").await;
        assert!(matches!(unknown, Err(StudyError::UnknownWord)));
    }

    #[tokio::test]
    async fn a_list_adds_only_what_is_missing_and_can_be_taken_back() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        let vocabulary = Vocabulary::new(&path);
        let known = [word("爱"), word("猫")];
        vocabulary.add_words(&known).unwrap();
        vocabulary.set_ignored(&["爱".into()], true).unwrap();
        vocabulary
            .grade(&CardId::word("爱"), Grade::Good, 1000, &Utc::now())
            .unwrap();
        let before = vocabulary.words().unwrap();
        // A small dictionary with some words of the first level, and one of the second.
        let study = study(folder.path(), Vocabulary::new(&path));
        let cedict =
            "爱 爱 [ai4] /love/\n書 书 [shu1] /book/\n茶 茶 [cha2] /tea/\n白 白 [bai2] /white/\n";
        std::fs::write(folder.path().join("cedict.txt"), cedict).unwrap();
        let first = WordList::find("hsk-2.0", 1).unwrap();
        let second = WordList::find("hsk-2.0", 2).unwrap();

        let preview = study.preview(first).await.unwrap();
        assert_eq!((preview.words, preview.vocabulary), (150, 2));
        let names = |words: &[Word]| {
            words
                .iter()
                .map(|w| w.simplified.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&preview.new), ["茶", "书"]);
        assert_eq!(vocabulary.words().unwrap(), before);
        assert_eq!(vocabulary.backups().unwrap(), []);

        assert_eq!(study.add_list(first, Utc::now()).await.unwrap(), 2);
        let words = vocabulary.words().unwrap();
        assert_eq!(words[..2], before);
        assert_eq!(words[2..], preview.new);
        assert_eq!(vocabulary.reviews(&CardId::word("爱")).unwrap().len(), 1);
        assert!(vocabulary.reviews(&CardId::word("书")).unwrap().is_empty());
        // Again, there is nothing to add, and so nothing to back up either.
        assert_eq!(study.preview(first).await.unwrap().new, []);
        assert_eq!(study.add_list(first, Utc::now()).await.unwrap(), 0);
        let backups = vocabulary.backups().unwrap();
        assert_eq!(backups.len(), 1);
        assert_eq!(backups[0].reason, BackupReason::BeforeList);

        // The next level only adds its own, with what the dictionary doesn't have.
        let new = study.preview(second).await.unwrap().new;
        assert_eq!(names(&new), ["白", "打篮球", "踢足球"]);
        assert!(
            new.iter()
                .all(|w| !w.pinyin.is_empty() && !w.meaning.is_empty())
        );

        vocabulary.restore(&backups[0].name, Utc::now()).unwrap();
        assert_eq!(vocabulary.words().unwrap(), before);
    }

    #[tokio::test]
    async fn a_list_that_cannot_be_backed_up_first_is_not_added() {
        let folder = tempfile::tempdir().unwrap();
        let vocabulary = Vocabulary::new(folder.path().join("words.sqlite"));
        // In the way of the folder for backups.
        std::fs::write(folder.path().join("words-backups"), "").unwrap();
        let study = study(
            folder.path(),
            Vocabulary::new(folder.path().join("words.sqlite")),
        );
        let list = WordList::find("hsk-2.0", 2).unwrap();
        assert!(study.add_list(list, Utc::now()).await.is_err());
        assert_eq!(vocabulary.words().unwrap(), []);
    }

    #[tokio::test]
    async fn practice_finds_words_that_were_asked_for_inside_longer_ones() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        let vocabulary = Vocabulary::new(&path);
        let words = [
            word("长"),
            word("脑"),
            word("电"),
            word("电脑"),
            word("谢谢"),
        ];
        vocabulary.add_words(&words).unwrap();
        let study = study(folder.path(), Vocabulary::new(&path));

        let texts = ["长。", "电脑，电脑。"].map(String::from);
        let asked = ["脑", "谢谢"].map(String::from);
        let practice = async || {
            let practice = study
                .practice(&texts, &asked, None, &[], None, Utc::now())
                .await
                .unwrap();
            let cards = practice.cards.into_iter();
            cards
                .map(|card| card.word.word.simplified)
                .collect::<Vec<_>>()
        };
        // The longer word has its own card. 电 wasn't asked for, and 谢谢 isn't there at all.
        assert_eq!(practice().await, ["长", "电脑", "脑"]);
        let now = Utc::now();
        vocabulary
            .grade(&CardId::word("脑"), Grade::Easy, 1_000, &now)
            .unwrap();
        assert_eq!(practice().await, ["长", "电脑"]);
    }

    #[tokio::test]
    async fn practice_explains_words_as_study_mode_does() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        // The dictionary doesn't have the second one.
        let mine = Word {
            pinyin: "jiǒng jiǒng".into(),
            meaning: "one; two".into(),
            ..word("囧囧")
        };
        let vocabulary = Vocabulary::new(&path);
        vocabulary.add_words(&[word("长"), mine]).unwrap();
        let study = study(folder.path(), Vocabulary::new(&path));
        let texts = ["长，囧囧，电脑。".into()];
        let practice = study.practice(&texts, &[], None, &[], None, Utc::now());
        let Practice { cards, drill, .. } = practice.await.unwrap();
        // A drill that only starts has everything left, and says what the grades would do.
        assert_eq!((drill.left.len(), drill.done, drill.halfway), (2, 0, 0));
        assert_eq!(drill.outcomes.unwrap().easy, Some(8));
        let others = study.new_words(&texts).await.unwrap();

        let entries = [&cards[0].entries, &cards[1].entries, &others[0].entries];
        for (word, entries) in ["长", "囧囧", "电脑"].into_iter().zip(entries) {
            assert_eq!(*entries, study.explain(word).await.unwrap().entries);
        }
        assert_eq!(cards[0].entries.len(), 2);
        assert_eq!(cards[1].entries[0].definitions, ["one", "two"]);
        // The interface gets everything about a word in one object.
        let json = serde_json::to_value(&cards[0]).unwrap();
        assert_eq!(json["simplified"], "长");
        assert_eq!(json["state"], "new");
        assert_eq!(json["entries"][0]["pinyin"], "cháng");
    }

    #[tokio::test]
    async fn practice_has_the_construction_of_the_story_if_it_is_up_for_review() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        let vocabulary = Vocabulary::new(&path);
        vocabulary.add_words(&[word("长")]).unwrap();
        let study = study(folder.path(), Vocabulary::new(&path));
        let texts = ["长。".to_string()];
        let now = Utc::now();
        let practice = async |asked, started: Option<&SavedPractice>| {
            let practice = study.practice(&texts, &[], asked, &[], started, now);
            practice.await.unwrap()
        };
        let id = "jiushi-ye";
        // It can't be an ignored one.
        vocabulary.ignore_constructions(&[id.into()], true).unwrap();
        assert_eq!(practice(Some(id), None).await.construction, None);
        vocabulary
            .ignore_constructions(&[id.into()], false)
            .unwrap();
        assert_eq!(practice(None, None).await.construction, None);

        let first = practice(Some(id), None).await;
        let card = CardId::Construction(id.into());
        assert_eq!(first.construction.as_ref().unwrap().construction.id, id);
        assert_eq!(first.drill.left, [card.clone(), CardId::word("长")]);

        // It goes on until it is finished.
        let started = first.to_save(now);
        let resumed = practice(None, Some(&started)).await;
        assert_eq!(resumed.construction, first.construction);
        vocabulary.grade(&card, Grade::Easy, 0, &now).unwrap();
        let resumed = practice(None, Some(&started)).await;
        assert_eq!(resumed.construction, None);
        assert_eq!((resumed.drill.left.len(), resumed.drill.done), (1, 1));
        // And then it isn't up for review any more.
        assert_eq!(practice(Some(id), None).await.construction, None);
    }

    #[tokio::test]
    async fn practice_goes_on_after_an_interruption() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        let vocabulary = Vocabulary::new(&path);
        let words = [word("长"), word("脑"), word("谢谢"), word("囧囧")];
        vocabulary.add_words(&words).unwrap();
        let study = study(folder.path(), Vocabulary::new(&path));
        let started: DateTime<Utc> = "2027-01-01T12:00:00Z".parse().unwrap();
        let practice = SavedPractice {
            started,
            cards: ["谢谢", "长", "脑", "囧囧"].map(String::from).into(),
            ..SavedPractice::default()
        };
        let texts = ["长，电脑，谢谢。囧囧。".into()];
        let resume = async |now: DateTime<Utc>| {
            let practice = study.practice(&texts, &[], None, &[], Some(&practice), now);
            let Practice { cards, drill, .. } = practice.await.unwrap();
            let done = drill.done;
            let cards = cards.into_iter().map(|card| card.word.word.simplified);
            (done, cards.collect::<Vec<_>>().join(" "))
        };
        let expected = |done, cards: &str| (done, cards.to_string());
        assert_eq!(resume(started).await, expected(0, "谢谢 长 脑 囧囧"));

        // One that was forgotten comes back last, also in another week.
        let later = started + chrono::TimeDelta::minutes(5);
        vocabulary
            .grade(&CardId::word("谢谢"), Grade::Again, 0, &later)
            .unwrap();
        vocabulary
            .grade(&CardId::word("脑"), Grade::Easy, 0, &later)
            .unwrap();
        vocabulary.set_ignored(&["囧囧".into()], true).unwrap();
        // A word that was added meanwhile doesn't get a card.
        study.add("电脑").await.unwrap();
        let next_week = started + chrono::TimeDelta::days(7);
        assert_eq!(resume(next_week).await, expected(1, "长 谢谢"));
    }

    #[tokio::test]
    async fn practice_has_the_words_that_were_looked_up() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("words.sqlite");
        let vocabulary = Vocabulary::new(&path);
        let ignored = Word {
            ignored: true,
            ..word("恤")
        };
        let words = ["长", "谢谢", "脑", "电", "囧囧"].map(word);
        vocabulary.add_words(&words).unwrap();
        vocabulary.add_words(&[ignored]).unwrap();
        let first: DateTime<Utc> = "2027-01-01T12:00:00Z".parse().unwrap();
        let later = first + chrono::TimeDelta::days(3);
        // Only 囧囧 is due by then, and 长 is new.
        for word in ["谢谢", "脑", "电"] {
            vocabulary
                .grade(&CardId::word(word), Grade::Easy, 0, &first)
                .unwrap();
        }
        vocabulary
            .grade(&CardId::word("囧囧"), Grade::Again, 0, &first)
            .unwrap();
        let [story, message, elsewhere] = [0; 3].map(|_| Uuid::new_v4());
        let look_up = |word: &str, place| vocabulary.log_lookup(word.into(), Some(place));
        look_up("谢谢", story);
        look_up("谢谢", message);
        look_up("谢谢", message);
        look_up("谢谢", elsewhere);
        // Only inside 电脑 now, as if that had been split in another way.
        look_up("脑", story);
        look_up("囧囧", message);
        look_up("恤", story);
        look_up("电脑", story);
        look_up("电", elsewhere);
        vocabulary.log_lookup("电".into(), None);

        let study = study(folder.path(), Vocabulary::new(&path));
        let texts = ["长，谢谢，电，电脑。恤。", "谢谢囧囧。"].map(String::from);
        let places = [story, message];
        let practice = async |started: Option<&SavedPractice>, now| {
            let practice = study.practice(&texts, &[], None, &places, started, now);
            let practice = practice.await.unwrap();
            let cards = practice.cards.into_iter();
            cards
                .map(|card| (card.word.word.simplified, card.looked_up))
                .collect::<Vec<_>>()
        };
        let card = |word: &str, looked_up| (word.to_string(), looked_up);
        // Due, then only looked up, then new.
        let all = [
            card("囧囧", 1),
            card("谢谢", 3),
            card("脑", 1),
            card("长", 0),
        ];
        assert_eq!(practice(None, later).await, all);

        // After an interruption, with the same cards.
        let started = SavedPractice {
            started: later,
            cards: all.iter().map(|(word, _)| word.clone()).collect(),
            ..SavedPractice::default()
        };
        vocabulary
            .grade(&CardId::word("囧囧"), Grade::Easy, 0, &later)
            .unwrap();
        vocabulary
            .grade(&CardId::word("谢谢"), Grade::Good, 0, &later)
            .unwrap();
        look_up("脑", message);
        look_up("电", message);
        assert_eq!(
            practice(Some(&started), later).await,
            [card("脑", 2), card("长", 0)]
        );
    }

    #[tokio::test]
    async fn practice_needs_the_vocabulary() {
        let folder = tempfile::tempdir().unwrap();
        let study = study(folder.path(), Vocabulary::new(folder.path()));
        let practice = study
            .practice(&["电脑".into()], &[], None, &[], None, Utc::now())
            .await;
        assert!(matches!(practice, Err(StudyError::Vocabulary(_))));
        let others = study.new_words(&["电脑".into()]).await;
        assert!(matches!(others, Err(StudyError::Vocabulary(_))));
    }

    #[tokio::test]
    async fn works_without_a_vocabulary() {
        let folder = tempfile::tempdir().unwrap();
        // A folder can't be opened as a file.
        let study = study(folder.path(), Vocabulary::new(folder.path()));
        let parts = study.split("电脑").await.unwrap();
        assert_eq!((parts[0].word, parts[0].saved), (true, false));
        let explanation = study.explain("电脑").await.unwrap();
        assert_eq!(explanation.saved, None);
        assert_eq!(explanation.entries.len(), 1);
    }
}
