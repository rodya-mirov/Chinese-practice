use std::num::NonZeroU32;

use chinese_practice_core::{MockProvider, Session, Story};
use tauri::{AppHandle, State};

#[tauri::command]
async fn get_story(session: State<'_, Session>) -> Result<Story, String> {
    session.get_story().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn send_message(session: State<'_, Session>, text: String) -> Result<String, String> {
    session.send_message(text).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // For trying out error handling: every nth request fails.
    let fail_every = std::env::var("CHINESE_PRACTICE_MOCK_FAIL_EVERY")
        .ok()
        .and_then(|value| value.parse::<NonZeroU32>().ok());
    let provider = MockProvider::new(MockProvider::DEFAULT_DELAY, fail_every);

    tauri::Builder::default()
        .manage(Session::new(Box::new(provider)))
        .invoke_handler(tauri::generate_handler![get_story, send_message, quit])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
