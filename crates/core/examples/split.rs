//! Splits text from standard input into words with the language data the app has downloaded:
//! `pbpaste | cargo run -p chinese-practice-core --example split`

#[path = "shared/language.rs"]
mod language;

use std::io::Read;

use chinese_practice_core::PieceKind;

fn main() {
    let started = std::time::Instant::now();
    let splitter = language::data()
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
