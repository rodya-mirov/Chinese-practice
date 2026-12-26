//! Gets a story and a reply from every model the app offers, to check that each one works. Uses
//! the app's saved API key. What it spends isn't added to the app's spending record.
//!
//! `cargo run -p chinese-practice-core --example models`
//!
//! To try only some, name them. Repeating one tries it several times: `-- deepseek deepseek`

#[cfg(target_vendor = "apple")]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use std::sync::Arc;
    use std::time::Instant;

    use chinese_practice_core::{
        KeyStore, KeychainKeyStore, MemoryKeyStore, Model, OpenRouterProvider, Session,
    };
    use tokio::task::JoinSet;

    /// The app's identifier, from `tauri.conf.json`.
    const SERVICE: &str = "com.rodya-mirov.chinese-practice";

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

    // Read once, because macOS may ask for permission each time.
    let key = KeychainKeyStore::new(SERVICE)
        .load()
        .expect("the Keychain can be read")
        .expect("a key is saved in the app");
    let keys = Arc::new(MemoryKeyStore::default());
    keys.save(&key).unwrap();

    let mut checks = JoinSet::new();
    for model in models {
        let keys = keys.clone();
        checks.spawn(async move {
            let start = Instant::now();
            let session = Session::new(Box::new(OpenRouterProvider::new(keys, None)));
            session.choose_model(model.id).unwrap();
            let result = async {
                let story = session.get_story().await?;
                let question = "What does the title mean?";
                let reply = session.send_message(question.into()).await?;
                Ok::<_, chinese_practice_core::SessionError>((story, reply))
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
