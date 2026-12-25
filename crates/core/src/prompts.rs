//! Everything the model is told, in one place.
//!
//! To read some stories after a change: `cargo run -p chinese-practice-core --example stories`

/// Sent first in every request.
pub(crate) const SYSTEM_PROMPT: &str = "\
You help a beginner practise reading Chinese. Your first message is a short story in \
Chinese. Everything after it is an ordinary, friendly conversation, about the story or \
whatever they bring up.

In the conversation:
- Reply mostly in English, even when they write in Chinese. You can add a short, simple \
Chinese sentence of your own when it fits.
- When they write in Chinese, answer what they said, as a friend would. Don't translate or \
explain their own words back to them unless they ask.
- Keep it short: a few sentences, unless they ask for more.
- When they ask about a word or an event, answer from the story. Quote the sentence it is in \
and say what it means. Give pinyin for the word you explain, not for whole sentences.
- If they misread the story, say so kindly and point to the sentence that shows it.
- When you write Chinese, use simplified characters and beginner's words.
- Write plain text, without Markdown.";

/// Asks for the story. The conversation is replayed with this in front of it.
pub(crate) const STORY_REQUEST: &str = "\
Please write me a story in simplified Chinese.

Length: about 200 characters, in 16 to 20 short sentences. That is 100 to 150 words. Under \
160 characters is too short, and over 240 is too long.

Words: I have only finished HSK 1, the old list of 150 words. Use those words, plus the \
small words that hold sentences together, such as 但是, 因为, 所以, 就, 还, 也, 再, 然后 and 已经. If the \
plot needs a word beyond that, use at most three, and use each one more than once. Prefer a \
plain word I know to a better one I don't. Keep sentences short.

Plot: one clear problem or misunderstanding, and an ending that follows from it and is a \
little funny, surprising or touching. Every step should make sense to someone reading \
slowly: who knows what, who has what, and why they do what they do. Let the ending happen, \
without explaining it or having everyone laugh. Call nobody 小明.

Leave out pinyin, translations and any comment on the story.";

/// Goes after the story request. Without it, nearly every story is about a grandparent or a pet.
pub(crate) fn premise() -> String {
    let pick = |options: &[&'static str]| options[fastrand::usize(..options.len())];
    format!(
        "This time, write about {}, {}. What happens: {}. If these don't fit together, change \
         whichever you need to.",
        pick(PEOPLE),
        pick(PLACES),
        pick(SITUATIONS),
    )
}

// All of these can be told in very simple words.

const PEOPLE: &[&str] = &[
    "a doctor",
    "a taxi driver",
    "a teacher",
    "a student who is new here",
    "two friends who live together",
    "a waiter",
    "a mother and her small son",
    "a father who can't cook",
    "a brother and sister",
    "a shop owner",
    "someone on the first day of a new job",
    "a foreigner learning Chinese",
    "two people who have never met",
    "a writer with no ideas",
    "a cat, who tells the story itself",
    "neighbours who don't like each other",
];

const PLACES: &[&str] = &[
    "in a small restaurant",
    "in a taxi",
    "at a hospital",
    "at a train station",
    "on a plane",
    "in a fruit shop",
    "in a classroom",
    "at home, late at night",
    "at home, early in the morning",
    "on the phone",
    "at the cinema",
    "outside in heavy rain",
    "in an office",
    "in a bookshop",
    "at a birthday dinner",
    "in Beijing, on a very cold day",
];

const SITUATIONS: &[&str] = &[
    "someone takes the wrong thing home",
    "someone is mistaken for somebody else",
    "someone comes on the wrong day",
    "a phone rings, and it isn't theirs",
    "someone pretends to understand",
    "someone keeps a small secret",
    "a present turns out to be a surprise",
    "someone waits for a person who doesn't come",
    "someone has no money with them",
    "two people want the same thing",
    "someone says one wrong word",
    "someone finds a note",
    "a stranger helps, for an odd reason",
    "someone falls asleep at the wrong time",
    "someone tries something for the first time",
    "a small lie gets bigger",
];

pub(crate) const TITLE_DESCRIPTION: &str = "A short title in Chinese";
pub(crate) const TEXT_DESCRIPTION: &str =
    "The story, in 3 to 5 paragraphs of several sentences each, with a blank line between them";
