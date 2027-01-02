//! Has models write stories that each use a construction to practise, to judge whether it is used
//! naturally. Uses the app's saved API key. What it spends is added to the app's spending record,
//! as test usage.
//!
//! `cargo run -p chinese-practice-core --example constructions`
//!
//! That is 10 stories by the default model, with constructions from all over the list. A number,
//! a dialect, parts of models' names, `words=hsk-3`, `grammar=unrestricted` and the ids of
//! constructions can be given: `-- 4 sonnet haiku dongbei`. With `mock` it uses canned stories.
//!
//! The stories are printed, and counted below: how often the quoted sentence is really in the
//! story, and how often it has every part of the pattern.

#[cfg(target_vendor = "apple")]
mod shared;

#[cfg(target_vendor = "apple")]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use std::sync::Arc;
    use std::time::Duration;

    use chinese_practice_core::{
        Construction, Dialect, GrammarLevel, MockProvider, Model, Provider, StoryOptions,
        StoryRequest, WordLevel,
    };
    use tokio::task::JoinSet;

    let mut count = 10;
    let mut options = StoryOptions::default();
    let mut mock = false;
    let mut models = Vec::new();
    let mut constructions = Vec::new();
    for arg in std::env::args().skip(1) {
        if let Ok(number) = arg.parse::<usize>() {
            count = number;
        } else if let Some(dialect) = Dialect::find(&arg) {
            options.dialect = dialect;
        } else if let Some(id) = arg.strip_prefix("words=") {
            options.vocabulary = WordLevel::find(id).expect("there is such a word level");
        } else if let Some(id) = arg.strip_prefix("grammar=") {
            options.grammar = GrammarLevel::find(id).expect("there is such a grammar level");
        } else if let Some(construction) = Construction::find(&arg) {
            constructions.push(construction);
        } else if arg == "mock" {
            mock = true;
        } else {
            let named = Model::ALL.iter().find(|model| model.id.contains(&arg));
            models.push(*named.expect("the argument is one of those listed in the example"));
        }
    }
    if models.is_empty() {
        models.push(Model::DEFAULT);
    }
    if constructions.is_empty() {
        let all = Construction::all();
        let count = count.clamp(1, all.len());
        constructions.extend((0..count).map(|n| &all[n * all.len() / count]));
    }

    let provider: Arc<dyn Provider> = if mock {
        Arc::new(MockProvider::new(Duration::from_millis(50), None))
    } else {
        Arc::new(shared::provider())
    };
    let mut requests = JoinSet::new();
    for &model in &models {
        for &construction in &constructions {
            let provider = provider.clone();
            let request = StoryRequest {
                construction: Some(construction.clone()),
                ..options.clone().into()
            };
            requests.spawn(async move {
                let story = provider.story(model, &request).await;
                (model, construction, story)
            });
        }
    }

    let [mut written, mut found, mut whole] = [0; 3];
    while let Some(result) = requests.join_next().await {
        let (model, construction, story) = result.unwrap();
        println!("\n## {} ({})", construction.pattern, model.name);
        let story = match story {
            Ok(story) => story,
            Err(error) => {
                println!("failed: {error}");
                continue;
            }
        };
        let sentence = story.construction_sentence.unwrap_or_default();
        let is_found = !sentence.is_empty() && story.text.contains(sentence.trim());
        let mut parts = construction.pattern.split(['…', '，']);
        let mut rest = sentence.as_str();
        let is_whole = parts.all(|part| match rest.split_once(part) {
            Some((_, after)) => {
                rest = after;
                true
            }
            None => false,
        });
        written += 1;
        found += usize::from(is_found);
        whole += usize::from(is_found && is_whole);
        println!("{}\n\n{}\n", story.title, story.text);
        println!("quoted: {sentence} (in the story: {is_found}, whole pattern: {is_whole})");
    }
    println!(
        "\n{written} of {} written. The quote is in the story in {found}, and has the whole \
         pattern in {whole}.",
        models.len() * constructions.len()
    );
}

#[cfg(not(target_vendor = "apple"))]
fn main() {
    eprintln!("This reads the API key from the macOS Keychain, so it only runs on a Mac.");
}
