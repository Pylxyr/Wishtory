use serde::Serialize;

/// Every error is shown to the user as-is, so messages are written to be friendly.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(
        "{0} wasn't found. Launch the game at least once so it creates its log file, then try again."
    )]
    GameNotFound(&'static str),
    #[error(
        "No history page found in the game's cache yet. In the game, open the Wish / Warp / Signal Search history page, wait until it loads, then come back and click Refresh."
    )]
    HistoryPageNotOpened,
    #[error(
        "This history link has expired. In the game, open the Wish / Warp / Signal Search history page again, wait until the list loads, then click Refresh."
    )]
    AuthExpired,
    #[error(
        "That doesn't look like a valid HoYoverse history link for this game. Use Refresh instead, or paste the full link: it starts with https:// and contains authkey=."
    )]
    InvalidUrl,
    #[error("The server asked us to slow down. Please wait a minute and try again.")]
    RateLimited,
    #[error("The server returned an error: {0}")]
    Api(String),
    #[error(
        "Network problem: {0}. Check your internet connection, and any VPN or proxy you use, then try again."
    )]
    Network(String),
    /// The message is already written for the person.
    #[error("{0}")]
    Db(String),
    #[error("File error: {0}")]
    Io(String),
    #[error("Unsupported or invalid file: {0}")]
    Format(String),
    /// A complete explanation of why the history file could not be read.
    #[error("{0}")]
    HistoryFile(&'static str),
    /// A mistake in the code of the app, which `last-crash.txt` tells about. What the code said is not for the person, and
    /// may hold parts of a file. The text says what became of the history, where that is known; see
    /// [`AppError::HISTORY_IS_WHOLE`].
    #[error(
        "Wishtory ran into a fault of its own and could not finish this.{0} Try again. If it happens again, the file last-crash.txt in Wishtory's data folder says what went wrong."
    )]
    Fault(&'static str),
    /// The person stopped it. The interface is told with an event of its own.
    #[error("Cancelled.")]
    Cancelled,
    /// A failure whose message is already written for the user (update checks, the signed
    /// catalog / banner / rule feeds, links that may not be opened).
    #[error("{0}")]
    Message(String),
}

impl AppError {
    pub const DAMAGED_HISTORY: Self = Self::HistoryFile(
        "This file is damaged or was cut off. Nothing was changed. Export it again from the other app.",
    );
    pub const UNSUPPORTED_HISTORY: Self = Self::HistoryFile(
        "This is not a UIGF, SRGF or Paimon.moe file. Nothing was changed. In the other app, choose Export and select UIGF, SRGF or a Paimon.moe backup.",
    );
    pub const NO_HISTORY: Self = Self::HistoryFile(
        "This file contains no wish history. Nothing was changed. In the other app, choose Export and include your pulls.",
    );

    /// For a [`AppError::Fault`] in work that changes the history in one step or not at all.
    pub const HISTORY_IS_WHOLE: &str = " Your saved history is as it was before.";
}

/// What went wrong, as a code the interface can act on, so it never has to read the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ErrorCode {
    GameNotFound,
    HistoryPageNotOpened,
    AuthExpired,
    InvalidUrl,
    RateLimited,
    Api,
    Network,
    Database,
    File,
    Format,
    Other,
}

/// Returned to the interface by every call that can fail. `message` is already written for the person.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
}

impl From<AppError> for ApiError {
    fn from(e: AppError) -> Self {
        let code = match &e {
            AppError::GameNotFound(_) => ErrorCode::GameNotFound,
            AppError::HistoryPageNotOpened => ErrorCode::HistoryPageNotOpened,
            AppError::AuthExpired => ErrorCode::AuthExpired,
            AppError::InvalidUrl => ErrorCode::InvalidUrl,
            AppError::RateLimited => ErrorCode::RateLimited,
            AppError::Api(_) => ErrorCode::Api,
            AppError::Network(_) => ErrorCode::Network,
            AppError::Db(_) => ErrorCode::Database,
            AppError::Io(_) => ErrorCode::File,
            AppError::Format(_) | AppError::HistoryFile(_) => ErrorCode::Format,
            AppError::Fault(_) | AppError::Cancelled | AppError::Message(_) => ErrorCode::Other,
        };
        Self {
            code,
            message: e.to_string(),
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode as Sql;
        let advice = match e.sqlite_error_code() {
            Some(Sql::DatabaseCorrupt | Sql::NotADatabase) => {
                "The file of your saved history is damaged. Bring back a safety copy in Settings; the damaged file is kept beside the copies. If there is none that helps, a file you exported or a cloud backup brings your pulls back: close Wishtory, move the damaged file somewhere else, and import them."
            }
            Some(Sql::DiskFull) => {
                "The disk is full, so nothing was changed. Free some space, then try again."
            }
            Some(Sql::DatabaseBusy | Sql::DatabaseLocked) => {
                "Another program is using the file of your saved history, so nothing was changed. Close it, then try again."
            }
            Some(Sql::ReadOnly | Sql::PermissionDenied | Sql::CannotOpen) => {
                "Wishtory may not write to the file of your saved history, so nothing was changed. Check the permissions of its data folder, then try again."
            }
            _ => {
                "Your saved history could not be read or changed. Try again; if it keeps happening, restart Wishtory."
            }
        };
        Self::Db(format!("{advice} ({e})"))
    }
}
impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        // Through `NetError`, which names the cause and leaves the address out: for history requests it
        // contains the account's authkey.
        crate::net::NetError::from(e).into()
    }
}
impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}
impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        Self::Format(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    /// Made up.
    const KEY: &str = "secretkey123";

    async fn error_of(address: &str) -> reqwest::Error {
        let http = crate::net::Http::for_tests();
        let link = format!("{address}/log?authkey={KEY}&game_biz=hk4e_global");
        http.get(&link).unwrap().send().await.unwrap_err()
    }

    #[tokio::test]
    async fn no_network_error_shows_the_key_of_the_login() {
        // A server that hangs up on everybody, and an address nobody can ask.
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        let hangs_up = async {
            loop {
                drop(server.accept().await);
            }
        };
        let hung_up = tokio::select! {
            error = error_of(&address) => error,
            () = hangs_up => unreachable!(),
        };
        for error in [hung_up, error_of("ftp://gs.hoyoverse.com").await] {
            assert!(error.to_string().contains(KEY), "as reqwest says it");
            let error = AppError::from(error);
            assert!(!format!("{error} {error:?}").contains(KEY));
            let shown = ApiError::from(error);
            assert_eq!(shown.code, ErrorCode::Network);
            assert!(!format!("{shown:?}").contains(KEY));
        }
    }
}
