//! Splits text from standard input into words with the language data the app has downloaded:
//! `pbpaste | cargo run -p chinese-practice-core --example split`

use std::io::Read;

use chinese_practice_core::{LanguageData, PieceKind};

fn main() {
    let folder = std::env::var_os("CHINESE_PRACTICE_LANGUAGE_DATA")
        .filter(|path| !path.is_empty())
        .map_or_else(
            || {
                std::env::home_dir()
                    .expect("there is a home folder")
                    .join("Library/Application Support/com.rodya-mirov.chinese-practice/language")
            },
            Into::into,
        );
    let started = std::time::Instant::now();
    let splitter = LanguageData::new(folder)
        .splitter()
        .expect("the app has downloaded the language data");
    eprintln!("loaded in {:?}", started.elapsed());

    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let mut after_word = false;
    for piece in splitter.split(&text) {
        let word = piece.kind == PieceKind::Word;
        if word && after_word {
            print!("|");
        }
        print!("{}", piece.text);
        after_word = word;
    }
    println!();
}
