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

    OpenRouterProvider::new(keys, spending(), Context::TestUsage)
}

/// Where [`provider`] records what is spent.
pub fn spending() -> Arc<SpendingLog> {
    // SQLite would accept an empty path, and then keep nothing.
    let named = std::env::var_os("CHINESE_PRACTICE_SPENDING").filter(|path| !path.is_empty());
    let spending = named.map_or_else(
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
    spending
}
