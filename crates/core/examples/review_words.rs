//! Compares how well models work words to practise into a story, with 5 words and with 10. Uses the
//! app's saved API key. What it spends is added to the app's spending record, as test usage.
//!
//! `cargo run -p chinese-practice-core --example review_words`
//!
//! Every model gets the same premises and words. Parts of models' names, a dialect and a number of
//! stories for each model and number of words can be given: `-- sonnet sol dongbei 4`. With `mock`
//! it uses canned stories, to try out the comparison itself without a key or any cost.
//!
//! The stories go to `data/review-words` in the repo, which isn't in git, without saying who wrote them. That is
//! in a file beside them.

#[cfg(target_vendor = "apple")]
mod shared;

/// Beginners' words, ten for each premise. The first five are used for the shorter request.
#[cfg(target_vendor = "apple")]
const WORDS: [[&str; 10]; 4] = [
    [
        "已经", "帮助", "机场", "生病", "便宜", "眼睛", "准备", "颜色", "虽然", "游泳",
    ],
    [
        "手表", "希望", "旁边", "开始", "鸡蛋", "介绍", "晴", "可能", "妻子", "快乐",
    ],
    [
        "问题",
        "咖啡",
        "离",
        "懂",
        "雪",
        "公共汽车",
        "唱歌",
        "羊肉",
        "知道",
        "姓",
    ],
    [
        "药", "觉得", "跑步", "贵", "第一", "西瓜", "房间", "送", "丈夫", "意思",
    ],
];

#[cfg(target_vendor = "apple")]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use std::fmt::Write;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use chinese_practice_core::prompts;
    use chinese_practice_core::{
        Action, Context, Dialect, MockProvider, Model, Provider, SpendingLog, StoryOptions,
        StoryRequest,
    };
    use chrono::Utc;
    use tokio::task::JoinSet;

    let mut stories = WORDS.len();
    let mut dialect = Dialect::Standard;
    let mut mock = false;
    let mut models = Vec::new();
    for arg in std::env::args().skip(1) {
        if let Ok(number) = arg.parse::<usize>() {
            assert!((1..=WORDS.len()).contains(&number), "from 1 to 4 stories");
            stories = number;
        } else if let Some(named) = Dialect::find(&arg) {
            dialect = named;
        } else if arg == "mock" {
            mock = true;
        } else {
            let named = Model::ALL.iter().find(|model| model.id.contains(&arg));
            models.push(*named.expect("the argument is a number, a dialect, a model or “mock”"));
        }
    }
    if models.is_empty() {
        models.extend(Model::ALL);
    }

    let (provider, spending): (Arc<dyn Provider>, Option<Arc<SpendingLog>>) = if mock {
        let provider = MockProvider::new(Duration::from_millis(50), None);
        (Arc::new(provider), None)
    } else {
        (Arc::new(shared::provider()), Some(shared::spending()))
    };

    let premises: Vec<_> = (0..stories).map(|_| prompts::Premise::original()).collect();
    let mut table = String::from(
        "| Model | Words | Stories | Words used twice | Stories with all of them | Time | Cost |\n\
         |---|---|---|---|---|---|---|\n",
    );
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/review-words");
    let folder = std::path::Path::new(folder);
    std::fs::create_dir_all(folder).unwrap();
    let name = Utc::now().format("%Y-%m-%dT%H-%M-%SZ");
    let stories_file = folder.join(format!("{name} stories.md"));
    let who = folder.join(format!("{name} who wrote them.md"));
    let mut written = Vec::new();
    // One number after the other, because the spending record can't tell them apart.
    for count in [5, 10] {
        let started = Utc::now();
        let mut requests = JoinSet::new();
        for &model in &models {
            for (premise, words) in premises.iter().zip(&WORDS) {
                let provider = provider.clone();
                let request = StoryRequest {
                    options: StoryOptions {
                        dialect,
                        review_words: count,
                        ..StoryOptions::default()
                    },
                    words: words[..count].iter().map(ToString::to_string).collect(),
                    construction: None,
                    about: premise.clone().into(),
                };
                requests.spawn(async move {
                    let start = Instant::now();
                    let story = provider.story(model, &request).await;
                    (model, request.words, story, start.elapsed())
                });
            }
        }
        let mut finished = Vec::new();
        while let Some(result) = requests.join_next().await {
            let (model, words, story, took) = result.unwrap();
            match story {
                Ok(story) => {
                    // Also inside a longer word, such as 雪 in 下雪, because it gets a card then too.
                    let uses = words.into_iter().map(|word| {
                        let uses = story.text.matches(&word).count();
                        (word, uses)
                    });
                    finished.push((model, uses.collect::<Vec<_>>(), story, took));
                }
                Err(error) => eprintln!("{} failed: {error}", model.name),
            }
        }

        let expenses = spending.as_ref().map(|log| log.expenses().unwrap());
        for model in &models {
            let of_model: Vec<_> = finished.iter().filter(|(m, ..)| m.id == model.id).collect();
            let done = of_model.len();
            let twice = |uses: &[(String, usize)]| uses.iter().filter(|(_, n)| *n >= 2).count();
            let used: usize = of_model.iter().map(|(_, uses, ..)| twice(uses)).sum();
            let all = of_model.iter().filter(|(_, uses, ..)| twice(uses) == count);
            let all = all.count();
            let time: Duration = of_model.iter().map(|(.., took)| *took).sum();
            // Leaves out what the app itself spends meanwhile.
            let costs: Option<Vec<_>> = expenses.as_ref().map(|expenses| {
                let mine = expenses.iter().filter(|expense| {
                    expense.at >= started
                        && expense.model == model.id
                        && expense.context == Context::TestUsage.name()
                        && expense.action == Action::InitialStory.name()
                });
                mine.map(|expense| expense.cost).collect()
            });
            writeln!(
                table,
                "| {} | {count} | {done} of {stories} | {used} of {} | {all} | {:.1} s | {} |",
                model.name,
                done * count,
                time.as_secs_f32() / done.max(1) as f32,
                // Of every request, because one that failed costs money too.
                costs.map_or("none".into(), |costs| {
                    let known: f64 = costs.iter().flatten().sum();
                    let unknown = costs.iter().filter(|cost| cost.is_none()).count();
                    let cost = format!("${:.4}", known / stories as f64);
                    match unknown {
                        0 => cost,
                        _ => format!("{cost}, without {unknown} of unknown cost"),
                    }
                }),
            )
            .unwrap();
        }
        written.extend(finished);

        // After each number, so that stopping early keeps what was paid for.
        fastrand::shuffle(&mut written);
        let mut texts = String::new();
        let mut key = String::from("| Story | Model | Uses of each word |\n|---|---|---|\n");
        for (number, (model, uses, story, _)) in (1..).zip(&written) {
            writeln!(texts, "## {number}. {}\n\n{}\n", story.title, story.text).unwrap();
            let uses: Vec<_> = uses
                .iter()
                .map(|(word, n)| format!("{word} {n}×"))
                .collect();
            writeln!(key, "| {number} | {} | {} |", model.name, uses.join(", ")).unwrap();
        }
        std::fs::write(&stories_file, texts).unwrap();
        std::fs::write(&who, format!("{table}\n{key}")).unwrap();
    }

    println!("{table}");
    println!(
        "To read them without knowing who wrote them: {}",
        stories_file.display()
    );
    println!("Afterwards: {}", who.display());
}

#[cfg(not(target_vendor = "apple"))]
fn main() {
    eprintln!("This reads the API key from the macOS Keychain, so it only runs on a Mac.");
}
