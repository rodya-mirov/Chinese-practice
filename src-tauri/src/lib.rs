#[tauri::command]
fn greeting() -> &'static str {
    chinese_practice_core::greeting()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![greeting])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
