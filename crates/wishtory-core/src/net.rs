//! The one place HTTP clients are configured. Wishtory uses rustls with the `ring` crypto provider
//! (the same library the signatures and the backup encryption use), which has to be installed once
//! per process before the first client is built.

use std::{sync::Once, time::Duration};

static TLS: Once = Once::new();

/// Installs the `ring` provider for rustls. Safe to call from anywhere, any number of times.
pub fn install_tls() {
    TLS.call_once(|| {
        // An error only means another provider was installed first, which is fine.
        // rustls 0.23.48 deprecated this constructor because `ring` has no post-quantum key exchange. The app uses
        // `ring` on purpose (one crypto library, no C build), so it stays until moving to aws-lc-rs is decided on its own.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// A client builder with Wishtory's user agent, HTTPS only. Callers add their own timeouts and
/// redirect policy.
pub fn client_builder() -> reqwest::ClientBuilder {
    install_tls();
    reqwest::Client::builder()
        .user_agent(concat!("Wishtory/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
}
