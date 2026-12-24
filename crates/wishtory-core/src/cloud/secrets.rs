//! Where the two secrets live: the Google refresh token and the backup passphrase.
//!
//! They go in the operating system's credential store: Windows Credential Manager, or the Secret
//! Service on Linux (`KWallet`, GNOME Keyring and others provide it). Wishtory never falls back to a
//! plain file: if the system has no credential store, cloud backup says so and stays off.

use crate::error::AppError;
use zeroize::Zeroizing;

pub const REFRESH_TOKEN: &str = "google-refresh-token";
pub const PASSPHRASE: &str = "backup-passphrase";

pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<Zeroizing<String>>, AppError>;
    fn set(&self, name: &str, value: &str) -> Result<(), AppError>;
    /// Deleting something that is not there is fine.
    fn delete(&self, name: &str) -> Result<(), AppError>;
}

/// The real thing.
pub struct OsKeyring {
    /// What the entries are filed under: see [`Place::id`](crate::place::Place::id).
    pub service: String,
}

fn unavailable(e: &keyring::Error) -> AppError {
    AppError::Message(format!(
        "Wishtory keeps your Google sign-in in your system's password storage (Windows Credential \
         Manager, or a Secret Service keyring such as KWallet or GNOME Keyring), and it is not \
         available: {e}"
    ))
}

impl OsKeyring {
    fn entry(&self, name: &str) -> Result<keyring::Entry, AppError> {
        keyring::Entry::new(&self.service, name).map_err(|e| unavailable(&e))
    }
}

impl SecretStore for OsKeyring {
    fn get(&self, name: &str) -> Result<Option<Zeroizing<String>>, AppError> {
        match self.entry(name)?.get_password() {
            Ok(value) => Ok(Some(Zeroizing::new(value))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(unavailable(&e)),
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), AppError> {
        self.entry(name)?
            .set_password(value)
            .map_err(|e| unavailable(&e))
    }

    fn delete(&self, name: &str) -> Result<(), AppError> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(unavailable(&e)),
        }
    }
}

/// On Windows, where one copy's sign-in could replace another's. Only names are looked at: nothing is read from the
/// Credential Manager or written to it.
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::{fsutil::testkit::Scratch, place::Place};

    fn stored_as(service: String, name: &str) -> String {
        let entry = OsKeyring { service }.entry(name).unwrap();
        let shown = format!("{:?}", entry.inner);
        let (_, rest) = shown.split_once("target_name: \"").expect(&shown);
        rest.split('"').next().unwrap().into()
    }

    #[test]
    fn a_folder_of_its_own_has_its_own_sign_in() {
        let own = Scratch::new("secrets-own");
        for name in [REFRESH_TOKEN, PASSPHRASE] {
            // What every release since the first has used: another name would sign everybody out.
            let installed = stored_as("app.wishtory.desktop".into(), name);
            assert_eq!(installed, format!("{name}.app.wishtory.desktop"));
            let separate = stored_as(Place::of(&own).id(), name);
            assert!(
                separate.starts_with(&format!("{installed}.x")),
                "{separate}"
            );
        }
    }
}

#[cfg(test)]
pub use memory::MemoryStore;

#[cfg(test)]
mod memory {
    use super::*;
    use crate::fsutil::testkit::Power;
    use std::{
        collections::HashMap,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, AtomicUsize, Ordering},
        },
        time::Duration,
    };

    /// An in-memory stand-in for tests. `fail_reads` makes every read fail, like a locked or missing
    /// system credential store. `answer_while` makes every call wait like one that asks the person first.
    #[derive(Default)]
    pub struct MemoryStore {
        values: Mutex<HashMap<String, String>>,
        failing: AtomicBool,
        others: Mutex<Option<Arc<AtomicUsize>>>,
        held_up: AtomicBool,
        pub power: Power,
    }

    impl MemoryStore {
        fn values(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
            let others = self.others.lock().unwrap().clone();
            if let Some(others) = others {
                let before = others.load(Ordering::SeqCst);
                let moved_on = (0..1000).any(|_| {
                    std::thread::sleep(Duration::from_millis(5));
                    others.load(Ordering::SeqCst) > before + 1
                });
                if !moved_on {
                    self.held_up.store(true, Ordering::SeqCst);
                }
            }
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
            self.power.save()?;
            self.values().insert(name.into(), value.into());
            Ok(())
        }
        fn delete(&self, name: &str) -> Result<(), AppError> {
            self.power.save()?;
            self.values().remove(name);
            Ok(())
        }
    }

    impl MemoryStore {
        pub fn fail_reads(&self, fail: bool) {
            self.failing.store(fail, Ordering::SeqCst);
        }
        /// Every call answers once `others` has counted on, or gives up after five seconds.
        pub fn answer_while(&self, others: Arc<AtomicUsize>) {
            *self.others.lock().unwrap() = Some(others);
        }
        /// Whether a call had to give up.
        pub fn held_up_others(&self) -> bool {
            self.held_up.load(Ordering::SeqCst)
        }
        pub fn is_empty(&self) -> bool {
            self.values().is_empty()
        }
    }
}
