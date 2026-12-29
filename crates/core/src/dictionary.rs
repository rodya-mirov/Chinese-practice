//! Looks up the pinyin and meanings of Chinese words.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::cedict::{self, Line};
use crate::pinyin;

mod first;

/// One reading of a word, or one of several unrelated words that are written and read alike.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub traditional: String,
    /// With tone marks, and a space between syllables.
    pub pinyin: String,
    /// In English. Never empty.
    pub definitions: Vec<String>,
}

impl Entry {
    /// Whether it is only a surname. Places, peoples and dynasties have capital letters too.
    pub(crate) fn is_surname(&self) -> bool {
        self.definitions.iter().all(|d| d.starts_with("surname "))
    }

    /// Whether it only points to another way of writing the same word.
    pub(crate) fn is_variant(&self) -> bool {
        only_variants(self.definitions.iter().map(String::as_str))
    }

    /// The word and pinyin that this only adds 儿 to, if the dictionary says nothing else about it.
    /// Such as 面条 and "miàn tiáo" for 面条儿, which is an "erhua variant of 面条[miàn tiáo]".
    fn without_er(&self) -> Option<(&str, &str)> {
        let [definition] = &self.definitions[..] else {
            return None;
        };
        let word = ["erhua variant of ", "erhua form of "]
            .iter()
            .find_map(|start| definition.strip_prefix(start))?;
        word.strip_suffix(']')?.split_once('[')
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup<'a> {
    /// Every entry of the word, likeliest first.
    Found(&'a [Entry]),
    /// The word isn't in the dictionary, but at least one of its characters is. These are all of
    /// them in order, and one that isn't in the dictionary has no entries.
    Characters(Vec<(char, &'a [Entry])>),
    NotFound,
}

/// CC-CEDICT, with each word's entries put in order.
pub struct Dictionary {
    entries: HashMap<String, Vec<Entry>>,
}

impl Dictionary {
    /// Takes the text of CC-CEDICT and of Unihan's readings.
    pub fn new(cedict: &str, unihan: &str) -> Self {
        let readings = Readings::new(unihan);
        let mut lines: HashMap<&str, Vec<Line>> = HashMap::new();
        for line in cedict::lines(cedict) {
            lines.entry(line.simplified).or_default().push(line);
        }
        let mut entries: HashMap<String, Vec<Entry>> = lines
            .into_iter()
            .map(|(word, mut lines)| {
                if lines.len() > 1 {
                    // Ties stay in the order of the file.
                    lines.sort_by_cached_key(|line| readings.order(line));
                }
                (word.into(), lines.into_iter().map(entry).collect())
            })
            .collect();
        explain_er(&mut entries);
        Self { entries }
    }

    /// Takes a simplified word.
    pub fn look_up(&self, word: &str) -> Lookup<'_> {
        if let Some(entries) = self.entries.get(word) {
            return Lookup::Found(entries);
        }
        let characters: Vec<_> = word
            .chars()
            .map(|c| {
                let entries = self.entries.get(c.encode_utf8(&mut [0; 4]) as &str);
                (c, entries.map_or(&[][..], Vec::as_slice))
            })
            .collect();
        if characters.iter().all(|(_, entries)| entries.is_empty()) {
            return Lookup::NotFound;
        }
        Lookup::Characters(characters)
    }
}

/// What Unihan says about the readings of single characters.
struct Readings<'a> {
    /// How often each reading occurs, from `kHanyuPinlu`.
    counts: HashMap<(char, &'a str), u32>,
    /// The modern standard readings, from `kTGHZ2013`.
    standard: HashMap<char, HashSet<&'a str>>,
}

impl<'a> Readings<'a> {
    fn new(unihan: &'a str) -> Self {
        let mut counts = HashMap::new();
        let mut standard: HashMap<char, HashSet<&str>> = HashMap::new();
        for line in unihan.lines() {
            let mut fields = line.split('\t');
            let (Some(code), Some(field), Some(value)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let code = code.strip_prefix("U+");
            let Some(character) = code
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .and_then(char::from_u32)
            else {
                continue;
            };
            for part in value.split(' ') {
                match field {
                    // Such as "zhǎng(1879)".
                    "kHanyuPinlu" => {
                        if let Some((reading, count)) = part.split_once('(')
                            && let Ok(count) = count.trim_end_matches(')').parse()
                        {
                            counts.insert((character, reading), count);
                        }
                    }
                    // Such as "482.140:zhòu", or with several places before the colon.
                    "kTGHZ2013" => {
                        if let Some((_, reading)) = part.split_once(':') {
                            standard.entry(character).or_default().insert(reading);
                        }
                    }
                    _ => {}
                }
            }
        }
        Self { counts, standard }
    }

    /// Entries that sort lower come first.
    fn order(&self, line: &Line) -> impl Ord + use<> {
        let corrected = first::FIRST.contains(&(line.simplified, line.traditional, line.pinyin));
        let reading = pinyin::with_marks(line.pinyin);

        let mut characters = line.simplified.chars();
        let single = characters.next().filter(|_| characters.next().is_none());
        let nonstandard = single
            .and_then(|character| self.standard.get(&character))
            .is_some_and(|standard| !standard.contains(reading.as_str()));
        let count = single
            .and_then(|character| self.counts.get(&(character, reading.as_str())))
            .copied()
            .unwrap_or(0);

        let unlikely = nonstandard || is_name(line) || is_variant(line);
        (!corrected, unlikely, Reverse(count))
    }
}

/// Surnames, places and the like, which CC-CEDICT gives capital letters.
fn is_name(line: &Line) -> bool {
    line.pinyin.starts_with(|c: char| c.is_ascii_uppercase())
}

/// Whether the entry only points to another way of writing the same word.
fn is_variant(line: &Line) -> bool {
    only_variants(line.definitions.split('/'))
}

fn only_variants<'a>(mut definitions: impl Iterator<Item = &'a str>) -> bool {
    definitions.all(|definition| {
        // Such as "old variant of" or "(literary) variant of", but not "to weigh (variant of".
        definition
            .split_once("variant of ")
            .is_some_and(|(before, _)| !before.trim_start_matches('(').contains('('))
    })
}

/// Gives words that only add 儿 to another one the definitions of that one, because "erhua variant
/// of 面条" says nothing to someone who is learning 面条儿. It stays if the other one isn't there.
fn explain_er(entries: &mut HashMap<String, Vec<Entry>>) {
    let mut found = Vec::new();
    for (word, own) in &*entries {
        for (index, entry) in own.iter().enumerate() {
            let Some((plain, pinyin)) = entry.without_er() else {
                continue;
            };
            // About its traditional form, such as for 花儿.
            let itself = format!("variant of {plain}[");
            let plain = entries.get(plain).into_iter().flatten();
            let plain = plain.filter(|plain| plain.pinyin == pinyin && !plain.is_variant());
            let definitions = plain.flat_map(|plain| plain.definitions.clone());
            let definitions: Vec<_> = definitions.filter(|d| !d.starts_with(&itself)).collect();
            if !definitions.is_empty() {
                found.push((word.clone(), index, definitions));
            }
        }
    }
    for (word, index, definitions) in found {
        if let Some(own) = entries.get_mut(&word) {
            own[index].definitions = definitions;
        }
    }
}

fn entry(line: Line) -> Entry {
    Entry {
        traditional: line.traditional.into(),
        pinyin: pinyin::with_marks(line.pinyin),
        definitions: line.definitions.split('/').map(readable).collect(),
    }
}

/// Definitions mention other words as `個|个[ge4]`. This makes that `个[gè]`.
fn readable(definition: &str) -> String {
    let mut readable = String::with_capacity(definition.len());
    let mut rest = definition;
    while let Some(at) = rest.find(['|', '[']) {
        readable.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if rest[at..].starts_with('|') {
            // Only the simplified form is kept. The traditional one before it ends here.
            let start = readable
                .rfind(|c: char| c.is_whitespace() || "()[],;:\"“”/".contains(c))
                .map_or(0, |i| {
                    i + readable[i..].chars().next().map_or(0, char::len_utf8)
                });
            readable.truncate(start);
            rest = after;
        } else if let Some((inside, after)) = after.split_once(']') {
            readable.push('[');
            readable.push_str(&pinyin::with_marks(inside));
            readable.push(']');
            rest = after;
        } else {
            readable.push('[');
            rest = after;
        }
    }
    readable.push_str(rest);
    readable
}

#[cfg(test)]
mod tests;
