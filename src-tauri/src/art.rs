//! `art://`, the address of item pictures inside the window. The page asks for `<host>/<path>` and gets the picture
//! from the disk, or else from its host; it never reaches a remote server itself. See [`wishtory_core::art`] for what
//! is accepted.

use std::sync::Arc;
use tauri::{
    Runtime, UriSchemeContext, UriSchemeResponder, async_runtime,
    http::{Method, Request, Response, StatusCode, Uri, header},
};
use wishtory_core::art::{ArtCache, ArtError, Picture};

/// A picture never changes under its address.
const FOR_A_YEAR: &str = "public, max-age=31536000, immutable";

/// Answers the page through `cache`.
pub fn scheme<R: Runtime>(
    cache: ArtCache,
) -> impl Fn(UriSchemeContext<'_, R>, Request<Vec<u8>>, UriSchemeResponder) + Send + Sync + 'static
{
    let cache = Arc::new(cache);
    move |_, request, responder| {
        let cache = cache.clone();
        async_runtime::spawn(async move {
            let found = match address(request.method(), request.uri()) {
                Some(address) => cache.get(address).await,
                None => Err(ArtError::Refused),
            };
            responder.respond(answer(found));
        });
    }
}

/// `art://localhost/<host>/<path>` on Linux and `http://art.localhost/<host>/<path>` on Windows. A query is part of
/// the address, and the cache says which may be there.
fn address<'a>(method: &Method, uri: &'a Uri) -> Option<&'a str> {
    (method == Method::GET)
        .then(|| uri.path_and_query())
        .flatten()?
        .as_str()
        .strip_prefix('/')
}

fn answer(found: Result<Picture, ArtError>) -> Response<Vec<u8>> {
    let (status, mime, keep, body) = match found {
        Ok(picture) => (StatusCode::OK, picture.mime, FOR_A_YEAR, picture.bytes),
        Err(e) => {
            let status = match e {
                ArtError::Refused => StatusCode::FORBIDDEN,
                ArtError::Missing => StatusCode::NOT_FOUND,
                ArtError::NotAPicture | ArtError::Net(_) => StatusCode::BAD_GATEWAY,
            };
            // The next time may go better.
            (status, "text/plain", "no-store", Vec::new())
        }
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, mime),
        (header::CACHE_CONTROL, keep),
        // The page measures pictures, which a browser only allows with the host's consent. Nothing but this window
        // can ask here, and what it gets is public.
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        headers.insert(name, header::HeaderValue::from_static(value));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_is_the_same_on_both_systems() {
        for page in ["art://localhost", "http://art.localhost"] {
            let uri = |rest: &str| format!("{page}/{rest}").parse::<Uri>().unwrap();
            assert_eq!(
                address(&Method::GET, &uri("enka.network/ui/a.png")),
                Some("enka.network/ui/a.png")
            );
            // A query is part of what is asked for, and the cache says which may be there.
            const SMALL: &str = "act-upload.hoyoverse.com/event-ugc-hoyowiki/a.png?x-oss-process=image/resize,w_1024";
            assert_eq!(address(&Method::GET, &uri(SMALL)), Some(SMALL));
            assert_eq!(address(&Method::POST, &uri("enka.network/a.png")), None);
        }
    }

    #[test]
    fn a_picture_is_kept_for_a_year_and_a_failure_is_not() {
        let picture = Picture {
            bytes: b"picture".to_vec(),
            mime: "image/webp",
        };
        let good = answer(Ok(picture));
        assert_eq!(good.status(), 200);
        assert_eq!(good.headers()["content-type"], "image/webp");
        assert_eq!(good.headers()["cache-control"], FOR_A_YEAR);
        assert_eq!(good.headers()["access-control-allow-origin"], "*");
        assert_eq!(good.body(), b"picture");
        for (error, status) in [
            (ArtError::Refused, 403),
            (ArtError::Missing, 404),
            (ArtError::NotAPicture, 502),
        ] {
            let bad = answer(Err(error));
            assert_eq!(bad.status(), status);
            assert_eq!(bad.headers()["cache-control"], "no-store");
            assert!(bad.body().is_empty());
        }
    }
}
