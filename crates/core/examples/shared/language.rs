//! The language data that the app has downloaded.

use chinese_practice_core::LanguageData;

/// `CHINESE_PRACTICE_LANGUAGE_DATA` names another folder to use, as it does for the app.
pub fn data() -> LanguageData {
    let named = std::env::var_os("CHINESE_PRACTICE_LANGUAGE_DATA").filter(|path| !path.is_empty());
    LanguageData::new(named.map_or_else(
        || {
            std::env::home_dir()
                .expect("there is a home folder")
                .join("Library/Application Support/com.rodya-mirov.chinese-practice/language")
        },
        Into::into,
    ))
}
