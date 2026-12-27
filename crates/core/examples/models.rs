//! Gets a story and a reply from every model the app offers, to check that each one works. Uses
//! the app's saved API key. What it spends is added to the app's spending record, as test
//! usage.
//!
//! `cargo run -p chinese-practice-core --example models`
//!
//! To try only some, name them. Repeating one tries it several times: `-- qwen qwen`

#[cfg(target_vendor = "apple")]
mod shared;

#[cfg(target_vendor = "apple")]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use std::sync::Arc;
    use std::time::Instant;

    use chinese_practice_core::{Message, Model, Provider, ProviderError, Sender, StoryOptions};
    use tokio::task::JoinSet;

    let filter = env_logger::Env::default().default_filter_or("off,chinese_practice_core=info");
    env_logger::Builder::from_env(filter).init();

    let names: Vec<String> = std::env::args().skip(1).collect();
    let mut models: Vec<Model> = Vec::new();
    for name in &names {
        models.extend(
            Model::ALL
                .iter()
                .filter(|model| model.id.contains(name.as_str())),
        );
    }
    if names.is_empty() {
        models.extend(Model::ALL);
    }
    let count = models.len();
    assert!(count > 0, "no model has a name like that");

    let provider = Arc::new(shared::provider());
    let mut checks = JoinSet::new();
    for model in models {
        let provider = provider.clone();
        checks.spawn(async move {
            let start = Instant::now();
            let options = StoryOptions::default();
            let result = async {
                let story = provider.story(model, &options.clone().into()).await?;
                let message = |sender, text| Message { sender, text };
                let history = [
                    message(Sender::App, format!("{}\n\n{}", story.title, story.text)),
                    message(Sender::User, "What does the title mean?".into()),
                ];
                let reply = provider.reply(model, &options, &history).await?;
                Ok::<_, ProviderError>((story, reply))
            };
            (model, result.await, start.elapsed().as_secs_f32())
        });
    }
    let mut failures = 0;
    while let Some(finished) = checks.join_next().await {
        let (model, result, seconds) = finished.unwrap();
        println!("## {} ({}, {seconds:.1}s)\n", model.name, model.id);
        match result {
            Ok((story, reply)) => println!("{}\n\n{}\n\n> {reply}\n", story.title, story.text),
            Err(error) => {
                failures += 1;
                println!("Failed: {error}\n");
            }
        }
    }
    if failures > 0 {
        eprintln!("{failures} of {count} models failed.");
        std::process::exit(1);
    }
}

#[cfg(not(target_vendor = "apple"))]
fn main() {
    eprintln!("This reads the API key from the macOS Keychain, so it only runs on a Mac.");
}
