//! Where the two secrets live: the Google refresh token and the backup passphrase.
//!
//! They go in the operating system's credential store: Windows Credential Manager, or the Secret
//! Service on Linux (`KWallet`, GNOME Keyring and others provide it). Wishtory never falls back to a
//! plain file: if the system has no credential store, cloud backup says so and stays off.

use crate::error::AppError;
use zeroize::Zeroizing;

pub const SERVICE: &str = "app.wishtory.desktop";
pub const REFRESH_TOKEN: &str = "google-refresh-token";
pub const PASSPHRASE: &str = "backup-passphrase";

pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<Zeroizing<String>>, AppError>;
    fn set(&self, name: &str, value: &str) -> Result<(), AppError>;
    /// Deleting something that is not there is fine.
    fn delete(&self, name: &str) -> Result<(), AppError>;
}

/// The real thing.
pub struct OsKeyring;

fn unavailable(e: &keyring::Error) -> AppError {
    AppError::Message(format!(
        "Wishtory keeps your Google sign-in in your system's password storage (Windows Credential \
         Manager, or a Secret Service keyring such as KWallet or GNOME Keyring), and it is not \
         available: {e}"
    ))
}

fn entry(name: &str) -> Result<keyring::Entry, AppError> {
    keyring::Entry::new(SERVICE, name).map_err(|e| unavailable(&e))
}

impl SecretStore for OsKeyring {
    fn get(&self, name: &str) -> Result<Option<Zeroizing<String>>, AppError> {
        match entry(name)?.get_password() {
            Ok(value) => Ok(Some(Zeroizing::new(value))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(unavailable(&e)),
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), AppError> {
        entry(name)?
            .set_password(value)
            .map_err(|e| unavailable(&e))
    }

    fn delete(&self, name: &str) -> Result<(), AppError> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(unavailable(&e)),
        }
    }
}

#[cfg(test)]
pub use memory::MemoryStore;

#[cfg(test)]
mod memory {
    use super::*;
    use std::{
        collections::HashMap,
        sync::{
            Mutex,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    };

    /// An in-memory stand-in for tests. `fail_reads` makes every read fail, like a locked or missing
    /// system credential store; `answer_after` makes every call slow, like one that asks the person first.
    #[derive(Default)]
    pub struct MemoryStore {
        values: Mutex<HashMap<String, String>>,
        failing: AtomicBool,
        delay: Mutex<Duration>,
    }

    impl MemoryStore {
        fn values(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
            std::thread::sleep(*self.delay.lock().unwrap());
            self.values.lock().unwrap()
        }
    }

    impl SecretStore for MemoryStore {
        fn get(&self, name: &str) -> Result<Option<Zeroizing<String>>, AppError> {
            if self.failing.load(Ordering::SeqCst) {
                return Err(AppError::Message(
                    "the credential store is unavailable".into(),
                ));
            }
            Ok(self.values().get(name).cloned().map(Zeroizing::new))
        }
        fn set(&self, name: &str, value: &str) -> Result<(), AppError> {
            self.values().insert(name.into(), value.into());
            Ok(())
        }
        fn delete(&self, name: &str) -> Result<(), AppError> {
            self.values().remove(name);
            Ok(())
        }
    }

    impl MemoryStore {
        pub fn fail_reads(&self, fail: bool) {
            self.failing.store(fail, Ordering::SeqCst);
        }
        pub fn answer_after(&self, delay: Duration) {
            *self.delay.lock().unwrap() = delay;
        }
        pub fn is_empty(&self) -> bool {
            self.values().is_empty()
        }
    }
}
