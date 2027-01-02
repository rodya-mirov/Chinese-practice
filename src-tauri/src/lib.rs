use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;

use chinese_practice_core::prompts::About;
use chinese_practice_core::{
    ApiKey, Backup, BackupReason, CardId, Choices, Context, Credits, DataState, Day, Dialect,
    Drill, EDITIONS, Edition, Explanation, Given, Grade, GrammarLevel, Group, History, KeyStore,
    LanguageData, ListPreview, ListedConstruction, MockProvider, Model, OpenChat,
    OpenRouterProvider, Origin, OtherWord, Outlook, Packs, Part, Period, Practice, Provider,
    ReviewOrder, SavedIdeas, SavedOptions, SavedPractice, ScheduledWord, Session, SpendingLog,
    Split, StoryOptions, StoryRequest, Study, Summary, UpForReview, Vocabulary, WordLevel,
    WordList, credits, made_up_expenses, summarize,
};
use chrono::{DateTime, Local, Utc};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

type Keys = Arc<dyn KeyStore>;

#[tauri::command]
async fn get_story(
    app: AppHandle,
    session: State<'_, Session>,
    vocabulary: State<'_, Arc<Vocabulary>>,
    ideas: State<'_, SavedIdeas>,
    options: Choices,
    custom: Option<String>,
) -> Result<OpenChat, String> {
    let vocabulary = vocabulary.inner().clone();
    let Choices { story, pack } = options;
    let about = match custom {
        Some(custom) if custom.trim().is_empty() => {
            return Err("There is nothing in the custom prompt.".into());
        }
        Some(custom) => About::Custom(custom.trim().into()),
        None => ideas.load_or_original().draw(&pack).into(),
    };
    let count = story.review_words;
    let practise = tauri::async_runtime::spawn_blocking(move || {
        let now = Local::now();
        let construction = vocabulary.construction_for_story(&now);
        (vocabulary.for_story(count, &now), construction)
    });
    let (words, construction) = practise.await.unwrap_or_default();
    let request = StoryRequest {
        construction,
        ..StoryRequest::new(story, words.clone(), about)
    };
    let chat = session
        .get_story(request)
        .await
        .map_err(|e| e.to_string())?;
    let text = chat.story.text.clone();
    // On its own, because it may have to wait for the language data.
    tauri::async_runtime::spawn(async move {
        app.state::<Study>().log_uses(&words, &text).await;
    });
    Ok(chat)
}

#[derive(Serialize)]
struct Choice {
    id: &'static str,
    name: &'static str,
}

/// A level of difficulty.
#[derive(Serialize)]
struct LevelChoice {
    id: &'static str,
    name: &'static str,
    summary: &'static str,
}

#[derive(Serialize)]
struct PackChoice {
    id: String,
    name: String,
    /// Whether it has enough ideas for a story.
    usable: bool,
}

#[derive(Serialize)]
struct StoryChoices {
    dialects: Vec<Choice>,
    /// The easiest first, as for the grammar.
    vocabulary: Vec<LevelChoice>,
    grammar: Vec<LevelChoice>,
    most_review_words: usize,
    packs: Vec<PackChoice>,
    /// What was chosen last. Its pack may be one that can't be used, or that is gone.
    chosen: Choices,
}

#[tauri::command]
fn get_story_options(saved: State<'_, SavedOptions>, ideas: State<'_, SavedIdeas>) -> StoryChoices {
    let packs = ideas.load_or_original();
    let packs = packs.0.into_iter().map(|pack| PackChoice {
        usable: pack.usable(),
        id: pack.id,
        name: pack.name,
    });
    let dialects = Dialect::ALL.iter().map(|dialect| Choice {
        id: dialect.id(),
        name: dialect.name(),
    });
    let vocabulary = WordLevel::ALL.iter().map(|level| LevelChoice {
        id: level.id(),
        name: level.name(),
        summary: level.summary(),
    });
    let grammar = GrammarLevel::ALL.iter().map(|level| LevelChoice {
        id: level.id(),
        name: level.name(),
        summary: level.summary(),
    });
    StoryChoices {
        dialects: dialects.collect(),
        vocabulary: vocabulary.collect(),
        grammar: grammar.collect(),
        most_review_words: StoryOptions::MOST_REVIEW_WORDS,
        packs: packs.collect(),
        chosen: saved.load(),
    }
}

/// Not async, so that two quick changes are saved in the order they were made.
#[tauri::command]
fn save_story_options(saved: State<'_, SavedOptions>, options: Choices) -> Result<(), String> {
    saved.save(&options).map_err(|e| e.to_string())
}

// These aren't async either, for the same reason.

#[tauri::command]
fn get_ideas(saved: State<'_, SavedIdeas>) -> Result<Packs, String> {
    saved.load().map_err(|e| e.to_string())
}

/// The packs as they come with the app.
#[tauri::command]
fn get_original_ideas() -> Packs {
    Packs::original()
}

/// Replaces all of them. Returns them as they were saved.
#[tauri::command]
fn save_ideas(saved: State<'_, SavedIdeas>, packs: Packs) -> Result<Packs, String> {
    saved.save(packs).map_err(|e| e.to_string())
}

/// Adds an empty pack at the end.
#[tauri::command]
fn create_pack(saved: State<'_, SavedIdeas>, name: String) -> Result<Packs, String> {
    saved.create_pack(name).map_err(|e| e.to_string())
}

/// Adds what is missing from a pack that came with the app, or all of it.
#[tauri::command]
fn add_original_ideas(saved: State<'_, SavedIdeas>, pack: String) -> Result<Packs, String> {
    saved.add_originals(&pack).map_err(|e| e.to_string())
}

/// Puts a file of ideas that can't be read aside.
#[tauri::command]
fn start_ideas_over(saved: State<'_, SavedIdeas>) -> Result<Packs, String> {
    saved.start_over().map_err(|e| e.to_string())
}

/// What the model could be told to write about, with the ideas that are given. None if the pack
/// doesn't have enough ideas.
#[tauri::command]
fn get_idea_example(saved: State<'_, SavedIdeas>, pack: String, given: Given) -> Option<String> {
    saved.load_or_original().example(&pack, given)
}

#[tauri::command(async)]
fn list_chats(session: State<'_, Session>) -> Result<Vec<Day>, String> {
    session.chats(&Local).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn open_chat(session: State<'_, Session>, id: Uuid) -> Result<OpenChat, String> {
    session.open(id).map_err(|e| e.to_string())
}

/// What the story of a chat was made from.
#[tauri::command(async)]
fn get_origin(session: State<'_, Session>, chat: Uuid) -> Result<Origin, String> {
    session.origin(chat).map_err(|e| e.to_string())
}

#[tauri::command]
async fn send_message(
    session: State<'_, Session>,
    chat: Uuid,
    text: String,
) -> Result<String, String> {
    let reply = session.send_message(chat, text).await;
    reply.map_err(|e| e.to_string())
}

/// Asks again for the reply to a message that got none.
#[tauri::command]
async fn retry(session: State<'_, Session>, chat: Uuid) -> Result<String, String> {
    session.retry(chat).await.map_err(|e| e.to_string())
}

/// Removes a message that got no reply.
#[tauri::command(async)]
fn take_back(session: State<'_, Session>, chat: Uuid) -> Result<(), String> {
    session.take_back(chat).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Models {
    all: &'static [Model],
    /// The id of the one in use.
    chosen: &'static str,
}

#[tauri::command]
fn get_models(session: State<'_, Session>) -> Models {
    Models {
        all: Model::ALL,
        chosen: session.model().id,
    }
}

#[tauri::command]
fn choose_model(session: State<'_, Session>, id: String) -> Result<(), String> {
    session.choose_model(&id).map_err(|e| e.to_string())
}

// The key commands are marked async to run off the main thread: the Keychain can stop to ask
// the user for permission, which would freeze the window.

/// Says only whether there is a key. The key itself is never sent to the interface.
#[tauri::command(async)]
fn has_api_key(keys: State<'_, Keys>) -> Result<bool, String> {
    let key = keys.load().map_err(|e| e.to_string())?;
    Ok(key.is_some())
}

#[tauri::command(async)]
fn save_api_key(keys: State<'_, Keys>, key: String) -> Result<(), String> {
    ApiKey::parse(&key)
        .and_then(|key| keys.save(&key))
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn remove_api_key(keys: State<'_, Keys>) -> Result<(), String> {
    keys.remove().map_err(|e| e.to_string())
}

/// Where the spending page gets its numbers.
enum Spending {
    Recorded(Arc<SpendingLog>),
    MadeUp,
}

#[derive(Serialize)]
struct SpendingPage {
    #[serde(flatten)]
    summary: Summary,
    made_up: bool,
}

#[tauri::command(async)]
fn get_spending(
    spending: State<'_, Spending>,
    period: Period,
    split: Split,
    context: Option<String>,
) -> Result<SpendingPage, String> {
    let (expenses, made_up) = match spending.inner() {
        Spending::Recorded(log) => (log.expenses().map_err(|e| e.to_string())?, false),
        Spending::MadeUp => (made_up_expenses(Utc::now()), true),
    };
    Ok(SpendingPage {
        summary: summarize(&expenses, &Local::now(), period, split, context.as_deref()),
        made_up,
    })
}

#[tauri::command]
fn get_language_data(data: State<'_, Arc<LanguageData>>) -> DataState {
    data.state()
}

/// Answers once the data is there or couldn't be downloaded. Joins a download already running.
#[tauri::command]
async fn download_language_data(data: State<'_, Arc<LanguageData>>) -> Result<DataState, ()> {
    Ok(data.download().await)
}

/// Answers once words can be looked up, which may take a download the first time.
#[tauri::command]
async fn prepare_study(study: State<'_, Study>) -> Result<(), String> {
    study.prepare().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn split_text(study: State<'_, Study>, text: String) -> Result<Vec<Part>, String> {
    study.split(&text).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn look_up(study: State<'_, Study>, word: String) -> Result<Explanation, String> {
    study.explain(&word).await.map_err(|e| e.to_string())
}

/// Records that a word was looked up. `message` is its place after the story, or null for the story.
#[tauri::command(async)]
fn log_lookup(
    session: State<'_, Session>,
    vocabulary: State<'_, Arc<Vocabulary>>,
    word: String,
    chat: Uuid,
    message: Option<usize>,
) {
    vocabulary.log_lookup(word, session.message_id(chat, message));
}

/// The words of a chat that could be added to the vocabulary before practising.
#[tauri::command]
async fn get_new_words(
    session: State<'_, Session>,
    study: State<'_, Study>,
    chat: Uuid,
) -> Result<Vec<OtherWord>, String> {
    let texts = session.texts(chat).map_err(|e| e.to_string())?;
    study.new_words(&texts).await.map_err(|e| e.to_string())
}

/// Finds the flashcards of a chat, and settles them. If that was interrupted before, it goes on from
/// there.
#[tauri::command]
async fn start_practice(
    session: State<'_, Session>,
    study: State<'_, Study>,
    chat: Uuid,
) -> Result<Practice, String> {
    let texts = session.texts(chat).map_err(|e| e.to_string())?;
    let asked = session.words(chat).map_err(|e| e.to_string())?;
    let construction = session.construction(chat).map_err(|e| e.to_string())?;
    let messages = session.message_ids(chat).map_err(|e| e.to_string())?;
    let started = session.practice(chat).map_err(|e| e.to_string())?;
    let now = Local::now();
    let practice = study.practice(
        &texts,
        &asked,
        construction.as_deref(),
        &messages,
        started.as_ref(),
        now,
    );
    let practice = practice.await.map_err(|e| e.to_string())?;
    if started.is_none() {
        let saved = session.start_practice(chat, practice.to_save(now.to_utc()));
        saved.map_err(|e| e.to_string())?;
    }
    Ok(practice)
}

#[tauri::command(async)]
fn finish_practice(session: State<'_, Session>, chat: Uuid) -> Result<(), String> {
    session.finish_practice(chat).map_err(|e| e.to_string())
}

/// Adds a word from the dictionary to the vocabulary, as a new one.
#[tauri::command]
async fn add_word(study: State<'_, Study>, word: String) -> Result<(), String> {
    study.add(&word).await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Lists {
    #[serde(flatten)]
    edition: &'static Edition,
    /// How many words the list of each level has, the lowest first.
    sizes: Vec<usize>,
}

/// The lists of words that can be added at once.
#[tauri::command]
fn get_word_lists() -> Vec<Lists> {
    let lists = EDITIONS.iter().map(|edition| Lists {
        edition,
        sizes: edition.sizes(),
    });
    lists.collect()
}

fn word_list(edition: &str, level: usize) -> Result<WordList, String> {
    WordList::find(edition, level).ok_or_else(|| "There is no such list.".into())
}

#[tauri::command]
async fn preview_word_list(
    study: State<'_, Study>,
    edition: String,
    level: usize,
) -> Result<ListPreview, String> {
    let preview = study.preview(word_list(&edition, level)?).await;
    preview.map_err(|e| e.to_string())
}

/// Returns how many words were new.
#[tauri::command]
async fn add_word_list(
    study: State<'_, Study>,
    edition: String,
    level: usize,
) -> Result<usize, String> {
    let added = study
        .add_list(word_list(&edition, level)?, Utc::now())
        .await;
    added.map_err(|e| e.to_string())
}

/// What a grade did.
#[derive(Serialize)]
struct Graded {
    /// The id of the review, for undoing it.
    review: Uuid,
    drill: Drill,
}

/// Grades a flashcard of a chat.
#[tauri::command(async)]
fn grade_card(
    session: State<'_, Session>,
    vocabulary: State<'_, Arc<Vocabulary>>,
    chat: Uuid,
    card: CardId,
    grade: Grade,
    took_ms: u32,
) -> Result<Graded, String> {
    let practice = started_practice(&session, chat)?;
    let graded = vocabulary.grade(&card, grade, took_ms, &Local::now());
    let review = graded.map_err(|e| e.to_string())?;
    let drill = vocabulary.drill(&practice, &Local::now()).map_err(|e| {
        // The interface will ask for the grade again, and it shouldn't count twice.
        if let Err(error) = vocabulary.undo(review) {
            eprintln!("A grade may count twice. {error}");
        }
        e.to_string()
    })?;
    Ok(Graded { review, drill })
}

/// Takes back a grade of a chat's flashcard.
#[tauri::command(async)]
fn undo_grade(
    session: State<'_, Session>,
    vocabulary: State<'_, Arc<Vocabulary>>,
    chat: Uuid,
    review: Uuid,
) -> Result<Drill, String> {
    let practice = started_practice(&session, chat)?;
    vocabulary.undo(review).map_err(|e| e.to_string())?;
    vocabulary
        .drill(&practice, &Local::now())
        .map_err(|e| e.to_string())
}

fn started_practice(session: &Session, chat: Uuid) -> Result<SavedPractice, String> {
    let practice = session.practice(chat).map_err(|e| e.to_string())?;
    practice.ok_or_else(|| "The practice hasn’t started.".into())
}

/// Blank for every word. Without a group, words of every kind are found.
/// Without an order they are as the search found them.
#[tauri::command(async)]
fn search_words(
    vocabulary: State<'_, Arc<Vocabulary>>,
    query: String,
    group: Option<Group>,
    order: Option<ReviewOrder>,
) -> Result<Vec<ScheduledWord>, String> {
    let words = vocabulary.search(&query, group, order, &Local::now());
    words.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn get_outlook(vocabulary: State<'_, Arc<Vocabulary>>) -> Result<Outlook, String> {
    let outlook = vocabulary.outlook(&Local::now());
    outlook.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn get_up_for_review(vocabulary: State<'_, Arc<Vocabulary>>) -> Result<UpForReview, String> {
    let words = vocabulary.up_for_review(&Local::now());
    words.map_err(|e| e.to_string())
}

/// Returns the words that this changed.
#[tauri::command(async)]
fn ignore_words(
    vocabulary: State<'_, Arc<Vocabulary>>,
    words: Vec<String>,
    ignored: bool,
) -> Result<Vec<String>, String> {
    let changed = vocabulary.set_ignored(&words, ignored);
    changed.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn get_lookups(
    vocabulary: State<'_, Arc<Vocabulary>>,
    word: String,
) -> Result<Vec<DateTime<Utc>>, String> {
    vocabulary.lookups(&word).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn search_constructions(
    vocabulary: State<'_, Arc<Vocabulary>>,
    query: String,
    group: Option<Group>,
    order: Option<ReviewOrder>,
) -> Result<Vec<ListedConstruction>, String> {
    let found = vocabulary.search_constructions(&query, group, order, &Local::now());
    found.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn get_construction_outlook(vocabulary: State<'_, Arc<Vocabulary>>) -> Result<Outlook, String> {
    let outlook = vocabulary.construction_outlook(&Local::now());
    outlook.map_err(|e| e.to_string())
}

/// Returns the ids of those that this changed.
#[tauri::command(async)]
fn ignore_constructions(
    vocabulary: State<'_, Arc<Vocabulary>>,
    ids: Vec<String>,
    ignored: bool,
) -> Result<Vec<String>, String> {
    let changed = vocabulary.ignore_constructions(&ids, ignored);
    changed.map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Backups {
    /// How many words there are now. `None` if they can't be read, when a backup is needed most.
    words: Option<usize>,
    backups: Vec<Backup>,
}

#[tauri::command(async)]
fn get_backups(vocabulary: State<'_, Arc<Vocabulary>>) -> Result<Backups, String> {
    let words = vocabulary.count_if_readable().map_err(|e| e.to_string())?;
    let backups = vocabulary.backups().map_err(|e| e.to_string())?;
    Ok(Backups { words, backups })
}

#[tauri::command(async)]
fn back_up(vocabulary: State<'_, Arc<Vocabulary>>) -> Result<(), String> {
    let done = vocabulary.back_up(BackupReason::Asked, Utc::now());
    done.map_err(|e| e.to_string())
}

/// Replaces the vocabulary with one of the backups. `name` is the backup's.
#[tauri::command(async)]
fn restore_backup(vocabulary: State<'_, Arc<Vocabulary>>, name: String) -> Result<(), String> {
    vocabulary
        .restore(&name, Utc::now())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_credits() -> Credits {
    credits()
}

/// Opens one of the links in the credits in the browser.
#[tauri::command]
fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    if !credits().link_to(&url) {
        return Err("That link isn’t one of the app’s own.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("Couldn’t open the link: {e}"))
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

#[cfg(target_vendor = "apple")]
fn key_store(service: &str) -> Keys {
    Arc::new(chinese_practice_core::KeychainKeyStore::new(service))
}

/// Lets the app compile on Linux, where CI runs. A key is forgotten on quitting.
#[cfg(not(target_vendor = "apple"))]
fn key_store(_service: &str) -> Keys {
    Arc::new(chinese_practice_core::MemoryKeyStore::default())
}

/// Actual usage, unless `CHINESE_PRACTICE_CONTEXT=test` says that the app is being tested.
fn context() -> Context {
    match std::env::var("CHINESE_PRACTICE_CONTEXT").as_deref() {
        Ok("test") => Context::TestUsage,
        Ok("actual") | Err(_) => Context::ActualUsage,
        Ok(other) => panic!("CHINESE_PRACTICE_CONTEXT is {other:?}, not \"actual\" or \"test\""),
    }
}

/// OpenRouter, unless `CHINESE_PRACTICE_BACKEND=mock` asks for canned text and made-up spending.
fn backend(keys: Keys, spending: Arc<SpendingLog>) -> (Box<dyn Provider>, Spending) {
    match std::env::var("CHINESE_PRACTICE_BACKEND").as_deref() {
        Ok("mock") => {
            // For trying out error handling: every nth request fails.
            let fail_every = std::env::var("CHINESE_PRACTICE_MOCK_FAIL_EVERY")
                .ok()
                .and_then(|value| value.parse::<NonZeroU32>().ok());
            let mock = MockProvider::new(MockProvider::DEFAULT_DELAY, fail_every);
            (Box::new(mock), Spending::MadeUp)
        }
        Ok("openrouter") | Err(_) => {
            let provider = OpenRouterProvider::new(keys, spending.clone(), context());
            (Box::new(provider), Spending::Recorded(spending))
        }
        Ok(other) => {
            panic!("CHINESE_PRACTICE_BACKEND is {other:?}, not \"mock\" or \"openrouter\"")
        }
    }
}

/// What the user's own files are called in the app's data folder.
struct FileNames {
    history: &'static str,
    options: &'static str,
    ideas: &'static str,
    vocabulary: &'static str,
}

/// What comes from canned text or from testing is kept too, but apart from the real files.
fn file_names(spending: &Spending) -> FileNames {
    match (spending, context()) {
        (Spending::Recorded(_), Context::ActualUsage) => FileNames {
            history: "history",
            options: "story-options.json",
            ideas: "story-ideas.json",
            vocabulary: "vocabulary.sqlite",
        },
        _ => FileNames {
            history: "history-test",
            options: "story-options-test.json",
            ideas: "story-ideas-test.json",
            vocabulary: "vocabulary-test.sqlite",
        },
    }
}

/// The path in an environment variable. An empty one counts as not set.
fn path_from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Only this app's own messages by default, so that libraries can't log a request.
    let filter = env_logger::Env::default().default_filter_or("off,chinese_practice_core=info");
    env_logger::Builder::from_env(filter).init();

    let context = tauri::generate_context!();
    let keys = key_store(&context.config().identifier);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let folder = app.path().app_data_dir()?;
            // SQLite would accept an empty path, and then keep nothing.
            let path = path_from_env("CHINESE_PRACTICE_SPENDING")
                .unwrap_or_else(|| folder.join("spending.sqlite"));
            let spending = Arc::new(SpendingLog::new(path));
            let (provider, spending) = backend(keys.clone(), spending);
            let names = file_names(&spending);
            app.manage(SavedOptions::new(folder.join(names.options)));
            app.manage(SavedIdeas::new(folder.join(names.ideas)));
            let history = path_from_env("CHINESE_PRACTICE_HISTORY")
                .unwrap_or_else(|| folder.join(names.history));
            app.manage(Session::new(provider, History::new(history)));
            let vocabulary = path_from_env("CHINESE_PRACTICE_VOCABULARY")
                .unwrap_or_else(|| folder.join(names.vocabulary));
            let vocabulary = Arc::new(Vocabulary::new(vocabulary));
            app.manage(vocabulary.clone());
            app.manage(spending);
            app.manage(keys);

            let data = Arc::new(LanguageData::new(
                path_from_env("CHINESE_PRACTICE_LANGUAGE_DATA")
                    .unwrap_or_else(|| folder.join("language")),
            ));
            app.manage(data.clone());
            app.manage(Study::new(data, vocabulary.clone()));
            // Off the main thread, because the file could be locked for a moment.
            tauri::async_runtime::spawn_blocking(move || vocabulary.prepare());
            // In the background, because everything else works without it. By the time there is a
            // story to read, study mode is usually ready.
            let app = app.handle().clone();
            // A failure is logged by core, and turning study mode on tries again.
            tauri::async_runtime::spawn(async move { app.state::<Study>().prepare().await });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_story,
            get_story_options,
            save_story_options,
            get_ideas,
            get_original_ideas,
            save_ideas,
            create_pack,
            add_original_ideas,
            start_ideas_over,
            get_idea_example,
            list_chats,
            open_chat,
            get_origin,
            send_message,
            retry,
            take_back,
            get_models,
            choose_model,
            has_api_key,
            save_api_key,
            remove_api_key,
            get_spending,
            get_language_data,
            download_language_data,
            prepare_study,
            split_text,
            look_up,
            log_lookup,
            get_new_words,
            start_practice,
            finish_practice,
            grade_card,
            undo_grade,
            add_word,
            get_word_lists,
            preview_word_list,
            add_word_list,
            search_words,
            get_outlook,
            get_up_for_review,
            ignore_words,
            get_lookups,
            search_constructions,
            get_construction_outlook,
            ignore_constructions,
            get_backups,
            back_up,
            restore_backup,
            get_credits,
            open_link,
            quit
        ])
        .run(context)
        .expect("error while running tauri application");
}
