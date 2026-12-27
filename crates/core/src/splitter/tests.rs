use super::*;

/// Each word with its frequency in jieba's dictionary, or `None` if it has none. All of them count
/// as CC-CEDICT's.
const WORDS: &[(&str, Option<usize>)] = &[
    ("一", Some(217830)),
    ("一个", Some(142747)),
    ("两", Some(33129)),
    ("十", Some(24709)),
    ("二十", Some(2932)),
    ("第", Some(17000)),
    ("第一", Some(27514)),
    ("几", Some(17000)),
    ("几个", Some(6000)),
    ("个", Some(108000)),
    ("个人", Some(12744)),
    ("人", Some(162000)),
    ("年", Some(120000)),
    ("年前", Some(460)),
    ("前", Some(41000)),
    ("分", Some(12000)),
    ("十分", Some(12000)),
    ("分钟", Some(1500)),
    ("钟", Some(3000)),
    ("高兴", Some(2500)),
    ("我", Some(328000)),
    ("喜欢", Some(4000)),
    ("小猫", None),
    ("睡觉", Some(1200)),
    ("他", Some(230000)),
    ("长", Some(9000)),
    ("AA制", None),
    ("万一", Some(900)),
    ("多数", Some(1500)),
    ("家", Some(5000)),
    ("家人", Some(908)),
];

fn splitter() -> Splitter {
    let mut cedict = String::from("# CC-CEDICT\n");
    // jieba lists words that CC-CEDICT doesn't, which must not be used.
    let mut jieba = String::from("他长 5 n\n喜欢小猫 90000 n\n");
    for (word, frequency) in WORDS {
        cedict += &format!("{word} {word} [pin1 yin1] /meaning/\n");
        if let Some(frequency) = frequency {
            jieba += &format!("{word} {frequency} n\n");
        }
    }
    Splitter::new(&cedict, &jieba)
}

/// The pieces with `|` between them, after checking that they add up to the text.
fn split(text: &str) -> String {
    let splitter = splitter();
    let pieces: Vec<_> = splitter.split(text).iter().map(|p| p.text).collect();
    assert_eq!(pieces.concat(), text);
    pieces.join("|")
}

#[test]
fn splits_into_the_dictionarys_words() {
    assert_eq!(split("我喜欢小猫"), "我|喜欢|小猫");
    assert_eq!(split("他长高兴"), "他|长|高兴");
    assert_eq!(split(""), "");
}

#[test]
fn splits_numbers_from_what_they_count() {
    for (text, expected) in [
        ("两个人", "两|个|人"),
        ("一个人", "一个|人"),
        ("几个人", "几个|人"),
        ("十年前", "十|年|前"),
        ("10年前", "10|年|前"),
        ("10 年前", "10 |年|前"),
        ("第一个", "第一|个"),
        ("第一个人", "第一|个|人"),
        ("第一家人", "第一|家|人"),
        ("第十个", "第|十|个"),
        ("十分钟", "十|分钟"),
        ("二十分钟", "二十|分钟"),
        ("我十分钟", "我|十|分钟"),
    ] {
        assert_eq!(split(text), expected);
    }
}

#[test]
fn leaves_those_words_whole_without_a_number() {
    assert_eq!(split("我个人喜欢"), "我|个人|喜欢");
    assert_eq!(split("个人"), "个人");
    // A number on the line before has nothing to do with it.
    assert_eq!(split("我3\n个人"), "我|3\n|个人");
    // Made of numerals, but not numbers.
    assert_eq!(split("万一家人高兴"), "万一|家人|高兴");
    assert_eq!(split("多数个人"), "多数|个人");
    assert_eq!(split("我十分高兴"), "我|十分|高兴");
}

#[test]
fn tells_words_from_everything_else() {
    use PieceKind::{Other, Word};
    let splitter = splitter();
    let kinds = |text| -> Vec<_> {
        let pieces = splitter.split(text);
        pieces.iter().map(|p| (p.text, p.kind)).collect()
    };
    assert_eq!(
        kinds("The word 睡觉 means “sleep”.\n\n我喜欢，AA制！ 3个"),
        [
            ("The word ", Other),
            ("睡觉", Word),
            (" means “sleep”.\n\n", Other),
            ("我", Word),
            ("喜欢", Word),
            ("，", Other),
            ("AA制", Word),
            ("！ 3", Other),
            ("个", Word),
        ]
    );
    // Not in the dictionary, and one that takes four bytes.
    assert_eq!(kinds("鑫𰻝。"), [("鑫", Word), ("𰻝", Word), ("。", Other)]);
}

#[test]
fn gives_back_any_text_exactly() {
    for text in [
        "  两个人\r\n\t十年前…… 第",
        "第第一个个人年前10",
        "👩‍👩‍👧 café é ＡＢ １２年前",
        "钟十分钟钟",
    ] {
        split(text);
    }
}

#[test]
fn an_added_word_is_preferred_to_its_parts_however_common_they_are() {
    let mut splitter = splitter();
    let split = |splitter: &Splitter| -> Vec<String> {
        let pieces = splitter.split("一个人喜欢小猫").into_iter();
        pieces.map(|piece| piece.text.into()).collect()
    };
    assert!(!split(&splitter).contains(&"喜欢小猫".into()));
    splitter.add_word("喜欢小猫");
    assert!(split(&splitter).contains(&"喜欢小猫".into()));

    // Both parts are among the commonest words.
    let parts: Vec<_> = splitter.split("他个").iter().map(|p| p.text).collect();
    assert_eq!(parts, ["他", "个"]);
    splitter.add_word("他个");
    let parts: Vec<_> = splitter.split("他个").iter().map(|p| p.text).collect();
    assert_eq!(parts, ["他个"]);
}
