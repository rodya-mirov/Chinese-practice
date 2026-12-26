//! Looks up words in the dictionary the app has downloaded:
//! `cargo run -p chinese-practice-core --example look_up -- 长 东西`

#[path = "shared/language.rs"]
mod language;

use chinese_practice_core::{Entry, Lookup};

fn main() {
    let started = std::time::Instant::now();
    let dictionary = language::data()
        .dictionary()
        .expect("the app has downloaded the language data");
    eprintln!("loaded in {:?}", started.elapsed());

    for word in std::env::args().skip(1) {
        match dictionary.look_up(&word) {
            Lookup::Found(entries) => show(&word, entries),
            Lookup::Characters(characters) => {
                println!("{word}: not found, but its characters are");
                for (character, entries) in characters {
                    show(&character.to_string(), entries);
                }
            }
            Lookup::NotFound => println!("{word}: not found"),
        }
    }
}

fn show(word: &str, entries: &[Entry]) {
    println!("{word}");
    for entry in entries {
        let definitions = entry.definitions.join(" / ");
        println!("  {} ({}) {definitions}", entry.pinyin, entry.traditional);
    }
}
