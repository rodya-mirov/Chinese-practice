mod key;
mod mock;
mod openrouter;
mod prompts;
mod provider;
mod session;
mod spending;

#[cfg(target_vendor = "apple")]
pub use key::KeychainKeyStore;
pub use key::{ApiKey, KeyError, KeyStore, MemoryKeyStore};
pub use mock::MockProvider;
pub use openrouter::OpenRouterProvider;
pub use provider::{Message, Provider, ProviderError, Sender, Story};
pub use session::{Session, SessionError};
pub use spending::{Action, Expense, SpendingError, SpendingLog};
