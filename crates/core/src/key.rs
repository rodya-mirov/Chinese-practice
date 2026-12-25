//! The OpenRouter API key, and where it is kept.

use std::fmt;
use std::sync::Mutex;

/// Can't be printed by accident: `Debug` hides the key, and there is no `Display`.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Accepts what the user typed or pasted. Spaces and line breaks around it are dropped.
    pub fn parse(input: &str) -> Result<Self, KeyError> {
        let key = input.trim();
        if key.is_empty() {
            return Err(KeyError::Blank);
        }
        // Anything else is a bad paste, and couldn't be sent as a header anyway.
        if !key.chars().all(|c| c.is_ascii_graphic()) {
            return Err(KeyError::Malformed);
        }
        Ok(Self(key.into()))
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(hidden)")
    }
}

/// The messages are shown to the user as they are.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error("Enter a key first.")]
    Blank,
    #[error("That doesn’t look like an API key. Copy it again, without any spaces inside.")]
    Malformed,
    #[error("The Keychain didn’t allow it: {0}")]
    Keychain(String),
}

/// Calls can block, since macOS may stop to ask the user for permission.
pub trait KeyStore: Send + Sync {
    fn load(&self) -> Result<Option<ApiKey>, KeyError>;
    fn save(&self, key: &ApiKey) -> Result<(), KeyError>;
    /// Does nothing if there is no key.
    fn remove(&self) -> Result<(), KeyError>;
}

/// Forgets the key when dropped. For tests, and for platforms without a Keychain.
#[derive(Default)]
pub struct MemoryKeyStore(Mutex<Option<ApiKey>>);

impl KeyStore for MemoryKeyStore {
    fn load(&self) -> Result<Option<ApiKey>, KeyError> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn save(&self, key: &ApiKey) -> Result<(), KeyError> {
        *self.0.lock().unwrap() = Some(key.clone());
        Ok(())
    }

    fn remove(&self) -> Result<(), KeyError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[cfg(target_vendor = "apple")]
pub use keychain::KeychainKeyStore;

#[cfg(target_vendor = "apple")]
mod keychain {
    use security_framework::base::Error;
    use security_framework::passwords::{
        PasswordOptions, delete_generic_password, generic_password, set_generic_password,
    };

    use super::{ApiKey, KeyError, KeyStore};

    const ACCOUNT: &str = "openrouter-api-key";
    const ITEM_NOT_FOUND: i32 = -25300;

    /// One entry in the user's login keychain, visible in Keychain Access under `service`.
    pub struct KeychainKeyStore {
        service: String,
    }

    impl KeychainKeyStore {
        pub fn new(service: impl Into<String>) -> Self {
            Self {
                service: service.into(),
            }
        }
    }

    fn failed(error: Error) -> KeyError {
        KeyError::Keychain(error.to_string())
    }

    impl KeyStore for KeychainKeyStore {
        fn load(&self) -> Result<Option<ApiKey>, KeyError> {
            let options = PasswordOptions::new_generic_password(&self.service, ACCOUNT);
            match generic_password(options) {
                Ok(bytes) => {
                    let text = String::from_utf8(bytes).map_err(|_| KeyError::Malformed)?;
                    ApiKey::parse(&text).map(Some)
                }
                Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
                Err(error) => Err(failed(error)),
            }
        }

        fn save(&self, key: &ApiKey) -> Result<(), KeyError> {
            set_generic_password(&self.service, ACCOUNT, key.expose().as_bytes()).map_err(failed)
        }

        fn remove(&self) -> Result<(), KeyError> {
            match delete_generic_password(&self.service, ACCOUNT) {
                Err(error) if error.code() != ITEM_NOT_FOUND => Err(failed(error)),
                _ => Ok(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(store: &dyn KeyStore) {
        assert_eq!(store.load(), Ok(None));
        assert_eq!(store.remove(), Ok(()));
        for text in ["sk-or-first", "sk-or-second"] {
            let key = ApiKey::parse(text).unwrap();
            store.save(&key).unwrap();
            assert_eq!(store.load(), Ok(Some(key)));
        }
        store.remove().unwrap();
        assert_eq!(store.load(), Ok(None));
    }

    #[test]
    fn memory_store_saves_replaces_and_removes() {
        round_trip(&MemoryKeyStore::default());
    }

    #[cfg(target_vendor = "apple")]
    #[test]
    #[ignore = "touches the real Keychain; run with --ignored"]
    fn keychain_saves_replaces_and_removes() {
        round_trip(&KeychainKeyStore::new("chinese-practice-test"));
    }

    #[test]
    fn parsing_trims_and_rejects_bad_pastes() {
        assert_eq!(ApiKey::parse(" sk-or-1\n").unwrap().expose(), "sk-or-1");
        assert_eq!(ApiKey::parse(" \n"), Err(KeyError::Blank));
        assert_eq!(ApiKey::parse("sk or"), Err(KeyError::Malformed));
        assert_eq!(ApiKey::parse("钥匙"), Err(KeyError::Malformed));
    }

    #[test]
    fn debug_output_hides_the_key() {
        let key = ApiKey::parse("sk-or-secret").unwrap();
        assert!(!format!("{key:?}").contains("secret"));
    }
}
