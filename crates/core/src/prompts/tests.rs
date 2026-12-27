use std::collections::HashSet;

use super::*;

fn options(dialect: Dialect) -> StoryOptions {
    StoryOptions {
        dialect,
        ..StoryOptions::default()
    }
}

/// The system prompt and the story request, without a premise.
fn opening_in(dialect: Dialect) -> [String; 2] {
    let messages = for_reply(&options(dialect), &[]);
    let texts: Vec<_> = messages.into_iter().map(|m| m.content).collect();
    texts.try_into().unwrap()
}

/// No braces are used in the wording itself, so any that are left are a mistyped placeholder.
fn assert_finished(text: &str) {
    assert!(!text.is_empty());
    assert!(!text.contains(['{', '}']), "unfilled: {text}");
    assert_eq!(text, text.trim());
}

#[test]
fn every_prompt_is_filled_in() {
    for &dialect in Dialect::ALL {
        let options = options(dialect);
        let request = StoryRequest::new(options.clone(), vec!["猫".into()]);
        let all = for_story(&request)
            .into_iter()
            .chain(for_reply(&options, &[]));
        for message in all {
            assert_finished(&message.content);
        }
    }
    assert_finished(&title_description());
    assert_finished(&text_description());
}

#[test]
fn a_story_request_ends_with_a_premise_from_the_lists() {
    let messages = for_story(&options(Dialect::Dongbei).into());
    let [first, asked] = opening_in(Dialect::Dongbei);
    let [system, request] = messages.as_slice() else {
        panic!("there are {} messages", messages.len());
    };
    assert_eq!((system.role, request.role), ("system", "user"));
    assert_eq!(system.content, first);
    let premise = request
        .content
        .strip_prefix(asked.as_str())
        .and_then(|rest| rest.strip_prefix("\n\n"))
        .unwrap();
    for list in [PEOPLE, PLACES, SITUATIONS] {
        assert!(list.lines().any(|option| premise.contains(option)));
    }
}

#[test]
fn words_to_practise_come_between_the_request_and_the_premise() {
    for &dialect in Dialect::ALL {
        let without = StoryRequest::from(options(dialect));
        let with = StoryRequest {
            words: vec!["猫".into(), "打电话".into()],
            ..without.clone()
        };
        let [without, with] = [without, with].map(|request| for_story(&request));
        assert_eq!(with[0], without[0]);
        let [_, asked] = opening_in(dialect);
        let premise = without[1].content.strip_prefix(asked.as_str()).unwrap();
        let words = with[1].content.strip_prefix(asked.as_str()).unwrap();
        let words = words.strip_suffix(premise).unwrap();
        assert!(words.contains("猫、打电话"), "{words}");
    }
}

#[test]
fn a_reply_replays_the_request_and_the_conversation() {
    let message = |sender, text: &str| crate::Message {
        sender,
        text: text.into(),
    };
    let history = [
        message(Sender::App, "猫\n\n我有猫。"),
        // What was written in a chat is never treated as a template.
        message(Sender::User, "what is {{this}}?"),
    ];
    let messages = for_reply(&options(Dialect::Dongbei), &history);
    let [system, asked] = opening_in(Dialect::Dongbei);
    let messages: Vec<_> = messages
        .iter()
        .map(|message| (message.role, message.content.as_str()))
        .collect();
    assert_eq!(
        messages,
        [
            ("system", system.as_str()),
            ("user", asked.as_str()),
            ("assistant", "猫\n\n我有猫。"),
            ("user", "what is {{this}}?"),
        ]
    );
}

#[test]
fn lists_have_one_choice_on_each_line() {
    for list in [PEOPLE, PLACES, SITUATIONS] {
        let mut seen = HashSet::new();
        for option in list.lines() {
            assert_finished(option);
            assert!(seen.insert(option), "listed twice: {option}");
        }
    }
}

#[test]
fn values_are_not_filled_in_themselves() {
    let values = [("a", "{{b}}"), ("b", "2")];
    assert_eq!(
        fill("{{a}} and {{b}}, {{a}}\n", &values),
        "{{b}} and 2, {{b}}"
    );
}

#[test]
#[should_panic(expected = "unknown placeholder: persn")]
fn a_misspelled_placeholder_is_caught() {
    fill("{{persn}}", &[("person", "a cat")]);
}

#[test]
#[should_panic(expected = "no placeholder: person")]
fn a_missing_placeholder_is_caught() {
    fill("someone", &[("person", "a cat")]);
}

#[test]
#[should_panic(expected = "has no end")]
fn an_unfinished_placeholder_is_caught() {
    fill("{{person", &[("person", "a cat")]);
}

#[test]
fn each_dialect_has_its_own_wording() {
    let [system, request] = opening_in(Dialect::Standard);
    assert!(request.starts_with("Please write me a story"));
    assert!(system.contains("beginner's words.\n- Write plain text"));

    let [system, request] = opening_in(Dialect::Dongbei);
    assert!(request.starts_with("你是土生土长的东北人"));
    assert!(system.contains("they are learning it"));
    assert!(!system.contains("and beginner's words."));
}
