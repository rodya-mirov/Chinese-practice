use std::collections::HashSet;

use super::*;
use crate::Construction;

fn options(dialect: Dialect) -> StoryOptions {
    StoryOptions {
        dialect,
        ..StoryOptions::default()
    }
}

fn all_options() -> impl Iterator<Item = StoryOptions> {
    Dialect::ALL.iter().flat_map(|&dialect| {
        WordLevel::ALL.iter().flat_map(move |&vocabulary| {
            GrammarLevel::ALL.iter().map(move |&grammar| StoryOptions {
                vocabulary,
                grammar,
                ..options(dialect)
            })
        })
    })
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
    for options in all_options() {
        let request = StoryRequest {
            construction: Some(Construction::all()[0].clone()),
            ..StoryRequest::new(
                options.clone(),
                vec!["猫".into()],
                crate::prompts::Premise::original(),
            )
        };
        let all = for_story(&request)
            .into_iter()
            .chain(for_reply(&options, &[]));
        for message in all {
            assert_finished(&message.content);
        }
    }
    assert_finished(&title_description());
    assert_finished(&text_description());
    assert_finished(&construction_description());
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
    let ideas = crate::Packs::original().0.remove(0).ideas;
    for list in [ideas.people, ideas.places, ideas.situations] {
        assert!(list.iter().any(|idea| premise.contains(idea)));
    }
}

#[test]
fn the_users_own_words_take_the_place_of_the_premise() {
    // Braces in them mean nothing.
    let custom = "Two sisters open a {{bakery}}.\n她们都不会做面包。";
    for options in all_options() {
        let words = vec!["猫".into()];
        let drawn = crate::prompts::Premise::original();
        let premise = premise(&drawn);
        let drawn = for_story(&StoryRequest::new(options.clone(), words.clone(), drawn));
        let about = About::Custom(custom.into());
        let written = for_story(&StoryRequest::new(options, words, about));
        assert_eq!(written[0], drawn[0]);
        let same = drawn[1].content.strip_suffix(&premise).unwrap();
        let rest = written[1].content.strip_prefix(same).unwrap();
        assert!(rest.ends_with(custom), "{rest}");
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
fn a_construction_comes_after_the_words() {
    for &dialect in Dialect::ALL {
        let construction = Construction::find("jiushi-ye").unwrap();
        let words = StoryRequest {
            words: vec!["猫".into()],
            ..options(dialect).into()
        };
        let both = StoryRequest {
            construction: Some(construction.clone()),
            ..words.clone()
        };
        let premise = match &words.about {
            About::Drawn(drawn) => premise(drawn),
            About::Custom(_) => unreachable!(),
        };
        let [words, both] = [words, both].map(|request| for_story(&request)[1].content.clone());
        let added = both.strip_prefix(words.strip_suffix(&premise).unwrap());
        let added = added.unwrap().strip_suffix(&premise).unwrap();
        for text in [
            &construction.pattern,
            &construction.meaning,
            &construction.example,
        ] {
            assert!(added.contains(text.as_str()), "{added}");
        }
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
    assert!(system.contains("asked for in the story.\n- Write plain text"));

    let [system, request] = opening_in(Dialect::Dongbei);
    assert!(request.starts_with("你是土生土长的东北人"));
    assert!(system.contains("they are learning it"));
}

/// Such as when one file is used for two levels.
#[test]
fn every_combination_of_options_has_its_own_request() {
    let requests: HashSet<_> = all_options()
        .map(|options| for_reply(&options, &[])[1].content.clone())
        .collect();
    assert_eq!(requests.len(), all_options().count());
}

#[test]
fn the_request_names_the_level() {
    for &dialect in Dialect::ALL {
        for (vocabulary, size) in [
            (WordLevel::Hsk1, "300"),
            (WordLevel::Hsk2, "500"),
            (WordLevel::Hsk3, "1000"),
        ] {
            let options = StoryOptions {
                vocabulary,
                ..options(dialect)
            };
            let request = &for_reply(&options, &[])[1].content;
            assert!(request.replace(',', "").contains(size), "{request}");
            assert!(request.contains("3.0"), "{request}");
        }
    }
}

/// The levels that have no number to look for. Each has wording that no other level has.
#[test]
fn each_level_has_the_wording_meant_for_it() {
    for options in all_options() {
        let request = &for_reply(&options, &[])[1].content;
        let [easiest, any_words, beginner, any_grammar] = match options.dialect {
            Dialect::Standard => [
                "the easier half",
                "Words: no limits",
                "Grammar: a beginner's",
                "Grammar: no limits",
            ],
            Dialect::Dongbei => ["简单的那一半", "用词：不限", "句子：要短", "句子：不限"],
        };
        for (wording, expected) in [
            (easiest, options.vocabulary == WordLevel::ExtremelyBasic),
            (any_words, options.vocabulary == WordLevel::Unrestricted),
            (beginner, options.grammar == GrammarLevel::Beginner),
            (any_grammar, options.grammar == GrammarLevel::Unrestricted),
        ] {
            assert_eq!(
                request.contains(wording),
                expected,
                "{options:?}: {wording}"
            );
        }
    }
}
