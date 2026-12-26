//! What the examples have in common.

use std::path::PathBuf;
use std::sync::Arc;

use chinese_practice_core::{
    Context, KeyStore, KeychainKeyStore, MemoryKeyStore, OpenRouterProvider, SpendingLog,
};

/// The app's identifier, from `tauri.conf.json`.
const APP: &str = "com.rodya-mirov.chinese-practice";

/// Uses the app's saved API key, and adds what is spent to the app's record as test usage.
/// `CHINESE_PRACTICE_SPENDING` names another file to record it in, as it does for the app.
pub fn provider() -> OpenRouterProvider {
    // Read once, because macOS may ask for permission each time.
    let key = KeychainKeyStore::new(APP)
        .load()
        .expect("the Keychain can be read")
        .expect("a key is saved in the app");
    let keys = Arc::new(MemoryKeyStore::default());
    keys.save(&key).unwrap();

    let spending = std::env::var_os("CHINESE_PRACTICE_SPENDING").map_or_else(
        || {
            std::env::home_dir()
                .expect("there is a home folder")
                .join("Library/Application Support")
                .join(APP)
                .join("spending.sqlite")
        },
        PathBuf::from,
    );
    let spending = Arc::new(SpendingLog::new(spending));
    // Now, because a failure to record a request is only logged.
    spending.expenses().expect("the spending record works");
    OpenRouterProvider::new(keys, spending, Context::TestUsage)
}
