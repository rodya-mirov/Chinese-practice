use super::*;

fn chat() -> Chat {
    let story = Story {
        title: "小猫".into(),
        text: "我有一只小猫。".into(),
        construction_sentence: None,
    };
    let mut chat = Chat::new(story, StoryOptions::default().into(), Model::DEFAULT);
    chat.story.at = "2026-12-26T14:40:17.250Z".parse().unwrap();
    chat
}

#[test]
fn names_say_when_the_chat_started() {
    let folder = tempfile::tempdir().unwrap();
    let mut chat = chat();
    let history = History::new(folder.path().join("not made yet"));
    history.save(&chat).unwrap();
    chat.add_user_message("你好".into());
    history.save(&chat).unwrap();

    let month = folder.path().join("not made yet").join("2026-12");
    let names: Vec<_> = std::fs::read_dir(&month)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    let name = format!("2026-12-26T14-40-17Z_{}.json", chat.id);
    assert_eq!(names, [name.as_str()]);
    let json = std::fs::read_to_string(month.join(name)).unwrap();
    assert_eq!(serde_json::from_str::<Chat>(&json).unwrap(), chat);
}

// The samples are never changed. See `saved/README.md`.
const FIRST: &str = include_str!("../../saved/chat/format-1.json");
const SECOND: &str = include_str!("../../saved/chat/format-2.json");
const THIRD: &str = include_str!("../../saved/chat/format-3.json");
const FOURTH_AT_FIRST: &str = include_str!("../../saved/chat/format-4-first.json");
const FOURTH_FINISHED: &str = include_str!("../../saved/chat/format-4-finished.json");
const FOURTH_INTERRUPTED: &str = include_str!("../../saved/chat/format-4-interrupted.json");
const FIFTH_FINISHED: &str = include_str!("../../saved/chat/format-5-finished.json");
const FIFTH_INTERRUPTED: &str = include_str!("../../saved/chat/format-5-interrupted.json");
const FIFTH_EXTREMELY_BASIC: &str = include_str!("../../saved/chat/format-5-extremely-basic.json");
const FIFTH_HSK_2: &str = include_str!("../../saved/chat/format-5-hsk-2.json");
const FIFTH_UNRESTRICTED: &str = include_str!("../../saved/chat/format-5-unrestricted.json");
const SIXTH_FINISHED: &str = include_str!("../../saved/chat/format-6-finished.json");
const SEVENTH_FINISHED: &str = include_str!("../../saved/chat/format-7-finished.json");
const EIGHTH_FINISHED: &str = include_str!("../../saved/chat/format-8-finished.json");
const NINTH_FINISHED: &str = include_str!("../../saved/chat/format-9-finished.json");
const FINISHED: &str = include_str!("../../saved/chat/format-10-finished.json");
const SIXTH_INTERRUPTED: &str = include_str!("../../saved/chat/format-6-interrupted.json");
const SEVENTH_INTERRUPTED: &str = include_str!("../../saved/chat/format-7-interrupted.json");
const EIGHTH_INTERRUPTED: &str = include_str!("../../saved/chat/format-8-interrupted.json");
const NINTH_INTERRUPTED: &str = include_str!("../../saved/chat/format-9-interrupted.json");
const INTERRUPTED: &str = include_str!("../../saved/chat/format-10-interrupted.json");
const SIXTH_EXTREMELY_BASIC: &str = include_str!("../../saved/chat/format-6-extremely-basic.json");
const SEVENTH_EXTREMELY_BASIC: &str =
    include_str!("../../saved/chat/format-7-extremely-basic.json");
const EIGHTH_EXTREMELY_BASIC: &str = include_str!("../../saved/chat/format-8-extremely-basic.json");
const NINTH_EXTREMELY_BASIC: &str = include_str!("../../saved/chat/format-9-extremely-basic.json");
const EXTREMELY_BASIC: &str = include_str!("../../saved/chat/format-10-extremely-basic.json");
const SIXTH_HSK_2: &str = include_str!("../../saved/chat/format-6-hsk-2.json");
const SEVENTH_HSK_2: &str = include_str!("../../saved/chat/format-7-hsk-2.json");
const EIGHTH_HSK_2: &str = include_str!("../../saved/chat/format-8-hsk-2.json");
const NINTH_HSK_2: &str = include_str!("../../saved/chat/format-9-hsk-2.json");
const HSK_2: &str = include_str!("../../saved/chat/format-10-hsk-2.json");
const SIXTH_UNRESTRICTED: &str = include_str!("../../saved/chat/format-6-unrestricted.json");
const SEVENTH_UNRESTRICTED: &str = include_str!("../../saved/chat/format-7-unrestricted.json");
const EIGHTH_UNRESTRICTED: &str = include_str!("../../saved/chat/format-8-unrestricted.json");
const NINTH_UNRESTRICTED: &str = include_str!("../../saved/chat/format-9-unrestricted.json");
const UNRESTRICTED: &str = include_str!("../../saved/chat/format-10-unrestricted.json");

fn read(json: &str) -> Chat {
    serde_json::from_str(json).unwrap()
}

/// Loads it from a file, checks that this left the file alone, and saves it again. Returns the
/// chat, and what is in the file afterwards.
fn load_and_save(json: &str) -> (Chat, Value) {
    let folder = tempfile::tempdir().unwrap();
    let history = History::new(folder.path());
    let path = history.path(&read(json));
    files::save(&path, json).unwrap();
    let chat = history.load(id(1)).unwrap().unwrap();
    assert_eq!(history.all().unwrap(), std::slice::from_ref(&chat));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), json);

    history.save(&chat).unwrap();
    // The same after it was saved again.
    assert_eq!(history.load(id(1)).unwrap().unwrap(), chat);
    let saved = std::fs::read_to_string(&path).unwrap();
    (chat, serde_json::from_str(&saved).unwrap())
}

fn id(number: u128) -> Uuid {
    Uuid::from_u128(0x00000000_0000_4000_8000_000000000000 + number)
}

fn sample_story() -> SavedStory {
    SavedStory {
        id: id(2),
        at: "2026-12-26T14:40:17.250Z".parse().unwrap(),
        model: "maker/model".into(),
        title: "小猫".into(),
        text: "我有一只小猫。".into(),
        unknown: Unknown::new(),
    }
}

fn sample_messages() -> Vec<SavedMessage> {
    vec![
        SavedMessage {
            id: id(3),
            at: "2026-12-26T14:41:00Z".parse().unwrap(),
            sender: Sender::User,
            model: None,
            text: "你好".into(),
            unknown: Unknown::new(),
        },
        SavedMessage {
            id: id(4),
            at: "2026-12-26T14:41:02Z".parse().unwrap(),
            sender: Sender::App,
            model: Some("maker/model".into()),
            text: "Hello!".into(),
            unknown: Unknown::new(),
        },
    ]
}

/// Those of chats from before there were levels.
fn options(dialect: Dialect, review_words: usize) -> ChatOptions {
    with_levels(
        dialect,
        review_words,
        WordLevel::Hsk1,
        GrammarLevel::Beginner,
    )
}

fn with_levels(
    dialect: Dialect,
    review_words: usize,
    vocabulary: WordLevel,
    grammar: GrammarLevel,
) -> ChatOptions {
    let options = StoryOptions {
        dialect,
        review_words,
        vocabulary,
        grammar,
    };
    options.into()
}

/// It has neither options nor words.
#[test]
fn reads_the_first_format() {
    let expected = Chat {
        format: 1,
        id: id(1),
        options: options(Dialect::Standard, 0),
        words: Vec::new(),
        construction: None,
        premise: None,
        custom_premise: None,
        prompt: None,
        practice: None,
        practised: None,
        story: sample_story(),
        messages: sample_messages(),
        unknown: Unknown::new(),
    };
    assert_eq!(read(FIRST), expected);
}

/// It has options, but not how many words to practise.
#[test]
fn reads_the_second_format() {
    let expected = Chat {
        format: 2,
        id: id(1),
        options: options(Dialect::Dongbei, 0),
        words: Vec::new(),
        construction: None,
        premise: None,
        custom_premise: None,
        prompt: None,
        practice: None,
        practised: None,
        story: sample_story(),
        messages: Vec::new(),
        unknown: Unknown::new(),
    };
    assert_eq!(read(SECOND), expected);
}

/// It has words to practise, but not whether they were practised.
#[test]
fn reads_the_third_format() {
    let expected = Chat {
        format: 3,
        id: id(1),
        options: options(Dialect::Standard, 5),
        words: vec!["猫".into()],
        construction: None,
        premise: None,
        custom_premise: None,
        prompt: None,
        practice: None,
        practised: None,
        story: sample_story(),
        messages: Vec::new(),
        unknown: Unknown::new(),
    };
    assert_eq!(read(THIRD), expected);
}

/// It has everything but the levels.
#[test]
fn reads_the_fourth_format() {
    let interrupted = Chat {
        format: 4,
        id: id(1),
        options: options(Dialect::Standard, 0),
        words: Vec::new(),
        construction: None,
        premise: None,
        custom_premise: None,
        prompt: None,
        practice: Some(practice()),
        practised: None,
        story: sample_story(),
        messages: Vec::new(),
        unknown: Unknown::new(),
    };
    assert_eq!(read(FOURTH_INTERRUPTED), interrupted);
    let finished = Chat {
        options: options(Dialect::Dongbei, 5),
        words: vec!["猫".into(), "狗".into()],
        practice: Some(finished_practice()),
        messages: sample_messages(),
        ..interrupted
    };
    assert_eq!(read(FOURTH_FINISHED), finished);
}

/// It has the levels, but not what the story was made from.
#[test]
fn reads_the_fifth_format() {
    let samples = [
        FIFTH_FINISHED,
        FIFTH_INTERRUPTED,
        FIFTH_EXTREMELY_BASIC,
        FIFTH_HSK_2,
        FIFTH_UNRESTRICTED,
    ];
    for (sample, (_, mut chat)) in samples.into_iter().zip(newest()) {
        without_construction(&mut chat);
        let expected = Chat {
            format: 5,
            construction: None,
            premise: None,
            custom_premise: None,
            prompt: None,
            ..chat
        };
        assert_eq!(read(sample), expected);
    }
}

/// It has the premise, but not which pack that is from.
#[test]
fn reads_the_sixth_format() {
    let samples = [
        SIXTH_FINISHED,
        SIXTH_INTERRUPTED,
        SIXTH_EXTREMELY_BASIC,
        SIXTH_HSK_2,
        SIXTH_UNRESTRICTED,
    ];
    for (sample, (_, mut chat)) in samples.into_iter().zip(newest()) {
        chat.format = 6;
        without_construction(&mut chat);
        chat.custom_premise = None;
        if let Some(premise) = &mut chat.premise {
            premise.pack = None;
        }
        assert_eq!(read(sample), chat);
    }
}

/// Every story in it was drawn from a pack, or is from before that was kept.
#[test]
fn reads_the_seventh_format() {
    let samples = [
        SEVENTH_FINISHED,
        SEVENTH_INTERRUPTED,
        SEVENTH_EXTREMELY_BASIC,
        SEVENTH_HSK_2,
        SEVENTH_UNRESTRICTED,
    ];
    for (sample, (_, mut chat)) in samples.into_iter().zip(newest()) {
        chat.format = 7;
        without_construction(&mut chat);
        chat.custom_premise = None;
        assert_eq!(read(sample), chat);
    }
}

/// It has everything but the construction to practise.
#[test]
fn reads_the_eighth_format() {
    let samples = [
        EIGHTH_FINISHED,
        EIGHTH_INTERRUPTED,
        EIGHTH_EXTREMELY_BASIC,
        EIGHTH_HSK_2,
        EIGHTH_UNRESTRICTED,
    ];
    for (sample, (_, mut chat)) in samples.into_iter().zip(newest()) {
        chat.format = 8;
        without_construction(&mut chat);
        assert_eq!(read(sample), chat);
    }
}

/// It has the construction, but not its flashcard.
#[test]
fn reads_the_ninth_format() {
    let samples = [
        NINTH_FINISHED,
        NINTH_INTERRUPTED,
        NINTH_EXTREMELY_BASIC,
        NINTH_HSK_2,
        NINTH_UNRESTRICTED,
    ];
    for (sample, (_, mut chat)) in samples.into_iter().zip(newest()) {
        chat.format = 9;
        if let Some(practice) = &mut chat.practice {
            practice.construction = None;
        }
        assert_eq!(read(sample), chat);
    }
}

fn without_construction(chat: &mut Chat) {
    chat.construction = None;
    if let Some(practice) = &mut chat.practice {
        practice.construction = None;
    }
    if let Some(prompt) = &mut chat.prompt {
        prompt.construction_description = None;
    }
}

fn premise() -> SavedPremise {
    SavedPremise {
        person: "a taxi driver".into(),
        place: "at a hospital".into(),
        situation: "someone finds a note".into(),
        pack: Some("Travel".into()),
        unknown: Unknown::new(),
    }
}

fn prompt() -> SavedPrompt {
    let message = |role: &str, content: &str| SavedPromptMessage {
        role: role.into(),
        content: content.into(),
        unknown: Unknown::new(),
    };
    SavedPrompt {
        messages: vec![
            message("system", "You talk about stories."),
            message(
                "user",
                "Please write a story.\n\nThis time, write about a taxi driver.",
            ),
        ],
        title_description: "A short title".into(),
        text_description: "The story".into(),
        construction_description: Some("The sentence".into()),
        unknown: Unknown::new(),
    }
}

/// It was only used for a short time, and said when a chat was practised but not with which words.
#[test]
fn reads_the_first_version_of_the_fourth_format() {
    let at = "2026-12-26T15:00:00Z".parse().unwrap();
    let expected = Chat {
        format: FORMAT,
        practice: Some(SavedPractice {
            started: at,
            finished: Some(at),
            ..SavedPractice::default()
        }),
        ..read(FOURTH_FINISHED)
    };
    let (chat, _) = load_and_save(FOURTH_AT_FIRST);
    assert!(chat.practised());
    assert_eq!(chat, expected);

    // It looked unpractised for a while, so it can have been practised again.
    let mut both: Value = serde_json::from_str(FOURTH_FINISHED).unwrap();
    both["practised"] = "2026-12-26T15:00:00Z".into();
    let (chat, _) = load_and_save(&both.to_string());
    assert_eq!(
        (chat.practice, chat.practised),
        (Some(finished_practice()), Some(at))
    );
}

fn practice() -> SavedPractice {
    SavedPractice {
        started: "2026-12-26T15:00:00Z".parse().unwrap(),
        cards: vec!["猫".into(), "有".into()],
        construction: None,
        finished: None,
        unknown: Unknown::new(),
    }
}

fn finished_practice() -> SavedPractice {
    SavedPractice {
        finished: Some("2026-12-26T15:05:00.500Z".parse().unwrap()),
        ..practice()
    }
}

/// Everything that is in `old` is still in `new`, which can have more.
fn assert_kept(old: &Value, new: &Value) {
    match (old, new) {
        (Value::Object(old), Value::Object(new)) => {
            for (name, value) in old {
                assert_kept(value, new.get(name).unwrap_or(&Value::Null));
            }
        }
        (Value::Array(old), Value::Array(new)) => {
            assert_eq!(old.len(), new.len());
            old.iter()
                .zip(new)
                .for_each(|(old, new)| assert_kept(old, new));
        }
        _ => assert_eq!(old, new),
    }
}

#[test]
fn an_older_chat_is_saved_in_the_newest_format() {
    for sample in [
        FIRST,
        SECOND,
        THIRD,
        FOURTH_AT_FIRST,
        FOURTH_FINISHED,
        FOURTH_INTERRUPTED,
        FIFTH_FINISHED,
        FIFTH_INTERRUPTED,
        FIFTH_EXTREMELY_BASIC,
        FIFTH_HSK_2,
        FIFTH_UNRESTRICTED,
        SIXTH_FINISHED,
        SIXTH_INTERRUPTED,
        SIXTH_EXTREMELY_BASIC,
        SIXTH_HSK_2,
        SIXTH_UNRESTRICTED,
        SEVENTH_FINISHED,
        SEVENTH_INTERRUPTED,
        SEVENTH_EXTREMELY_BASIC,
        SEVENTH_HSK_2,
        SEVENTH_UNRESTRICTED,
        EIGHTH_FINISHED,
        EIGHTH_INTERRUPTED,
        EIGHTH_EXTREMELY_BASIC,
        EIGHTH_HSK_2,
        EIGHTH_UNRESTRICTED,
        NINTH_FINISHED,
        NINTH_INTERRUPTED,
        NINTH_EXTREMELY_BASIC,
        NINTH_HSK_2,
        NINTH_UNRESTRICTED,
    ] {
        let (chat, saved) = load_and_save(sample);
        assert_eq!(chat.format, FORMAT);
        assert_eq!(saved["format"], FORMAT);

        let mut old: Value = serde_json::from_str(sample).unwrap();
        let fields = old.as_object_mut().unwrap();
        fields.remove("format");
        // The only field that was replaced.
        if let Some(at) = fields.remove("practised") {
            assert_eq!(saved["practice"]["finished"], at);
        }
        assert_kept(&old, &saved);
    }
}

/// Until 2026-12-29, a chat kept its old number when it was saved with newer fields.
#[test]
fn reads_newer_fields_under_an_older_number() {
    let [(sample, finished), ..] = newest();
    for number in 1..FORMAT {
        let mut json: Value = serde_json::from_str(sample).unwrap();
        json["format"] = number.into();
        let (chat, saved) = load_and_save(&json.to_string());
        assert_eq!(chat, finished);
        assert_eq!(saved, serde_json::from_str::<Value>(sample).unwrap());
    }
}

/// The chats in the samples of the newest format.
fn newest() -> [(&'static str, Chat); 5] {
    let plain = |vocabulary, grammar| Chat {
        format: 10,
        id: id(1),
        options: with_levels(Dialect::Standard, 0, vocabulary, grammar),
        words: Vec::new(),
        construction: None,
        premise: None,
        custom_premise: None,
        prompt: None,
        practice: None,
        practised: None,
        story: sample_story(),
        messages: Vec::new(),
        unknown: Unknown::new(),
    };
    let finished = Chat {
        options: with_levels(
            Dialect::Dongbei,
            5,
            WordLevel::Hsk3,
            GrammarLevel::Unrestricted,
        ),
        words: vec!["猫".into(), "狗".into()],
        construction: Some(SavedConstruction {
            id: "yibian-yibian".into(),
            pattern: "一边…一边…".into(),
            sentence: Some("我有一只小猫。".into()),
            unknown: Unknown::new(),
        }),
        premise: Some(premise()),
        prompt: Some(prompt()),
        practice: Some(SavedPractice {
            construction: Some("yibian-yibian".into()),
            ..finished_practice()
        }),
        messages: sample_messages(),
        ..plain(WordLevel::Hsk3, GrammarLevel::Unrestricted)
    };
    let interrupted = Chat {
        construction: Some(SavedConstruction {
            id: "jiushi-ye".into(),
            pattern: "就是…也…".into(),
            sentence: None,
            unknown: Unknown::new(),
        }),
        custom_premise: Some("Two sisters open a bakery.\n她们都不会做面包。".into()),
        practice: Some(practice()),
        ..plain(WordLevel::Hsk1, GrammarLevel::Beginner)
    };
    [
        (FINISHED, finished),
        (INTERRUPTED, interrupted),
        (
            EXTREMELY_BASIC,
            plain(WordLevel::ExtremelyBasic, GrammarLevel::Beginner),
        ),
        (HSK_2, plain(WordLevel::Hsk2, GrammarLevel::Beginner)),
        (
            UNRESTRICTED,
            plain(WordLevel::Unrestricted, GrammarLevel::Unrestricted),
        ),
    ]
}

#[test]
fn reads_and_writes_the_newest_format() {
    for (sample, chat) in newest() {
        assert_eq!(chat.format, FORMAT, "a new format needs its own samples");
        assert_eq!(read(sample), chat);
        let folder = tempfile::tempdir().unwrap();
        let history = History::new(folder.path());
        history.save(&chat).unwrap();
        let saved = std::fs::read_to_string(history.path(&chat)).unwrap();
        assert_eq!(saved, sample);
    }
}

/// Such as those of a field that was renamed by mistake.
#[test]
fn keeps_fields_it_does_not_know() {
    let mut json: Value = serde_json::from_str(FINISHED).unwrap();
    json["mood"] = "calm".into();
    for part in [
        "options",
        "construction",
        "premise",
        "prompt",
        "practice",
        "story",
    ] {
        json[part]["mood"] = part.into();
    }
    json["prompt"]["messages"][1]["mood"] = "polite".into();
    json["messages"][0]["mood"] = serde_json::json!({ "level": [1, 2] });
    let mut chat = read(&json.to_string());
    let names = ["mood"; 9];
    assert_eq!(chat.unknown_fields(), names);

    let folder = tempfile::tempdir().unwrap();
    let history = History::new(folder.path());
    chat.add_user_message("再见".into());
    history.save(&chat).unwrap();
    let saved = std::fs::read_to_string(history.path(&chat)).unwrap();
    let mut saved: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(
        saved["messages"].as_array_mut().unwrap().pop().unwrap()["text"],
        "再见"
    );
    assert_eq!(saved, json);
}

#[test]
fn every_choice_is_in_a_sample() {
    let sampled = newest().map(|(_, chat)| chat.options.story);
    for dialect in Dialect::ALL {
        assert!(sampled.iter().any(|options| options.dialect == *dialect));
    }
    for level in WordLevel::ALL {
        assert!(sampled.iter().any(|options| options.vocabulary == *level));
    }
    for level in GrammarLevel::ALL {
        assert!(sampled.iter().any(|options| options.grammar == *level));
    }
}

#[test]
fn a_chat_keeps_the_sentence_with_the_construction_if_the_story_has_it() {
    let text = "他说：“就是下雨，我也去。”\n\n她笑了。";
    for (quoted, kept) in [
        (Some("就是下雨，我也去。"), Some("就是下雨，我也去。")),
        // Quotation marks around it aren't always copied in the same way.
        (Some(" “就是下雨，我也去。”\n"), Some("就是下雨，我也去。")),
        (Some("就是下雪，我也去。"), None),
        (Some(""), None),
        (Some("“”"), None),
        (None, None),
    ] {
        let story = Story {
            title: "雨".into(),
            text: text.into(),
            construction_sentence: quoted.map(Into::into),
        };
        let request = StoryRequest {
            construction: Construction::find("jiushi-ye").cloned(),
            ..StoryOptions::default().into()
        };
        let chat = Chat::new(story, request, Model::DEFAULT);
        let construction = chat.construction.unwrap();
        assert_eq!(construction.pattern, "就是…也…");
        assert_eq!(construction.sentence.as_deref(), kept, "{quoted:?}");
        assert!(chat.prompt.unwrap().construction_description.is_some());
    }
}
