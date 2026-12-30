//! The pictures of items, kept on the disk so that a page does not load them again on every start.
//!
//! SAFETY: only pictures from one folder each of a few public hosts are fetched, by addresses made of plain characters,
//! without following a redirect. A request carries nothing but the address: no cookie, no account, no referrer. What arrives is only
//! kept and handed on when its first bytes say that it is a picture.

use crate::{
    fsutil::write_replaceable,
    logging::Level,
    net::{Backoff, Cause, Http, Limits, NetError, http},
};
use ring::digest::{SHA256, digest};
use std::{
    collections::HashMap,
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant, SystemTime},
};
use tokio::{sync::Semaphore, task::spawn_blocking};

/// The hosts pictures come from, and the one folder of each that holds them. The second host serves the files of
/// anybody, so the folder counts as much as the host. The last two are those of `HoYoverse`'s wiki.
const SOURCES: [(&str, &str); 4] = [
    ("enka.network", "ui/"),
    (
        "raw.githubusercontent.com",
        "MadeBaruna/paimon-moe/main/static/images/",
    ),
    (
        "act-webstatic.hoyoverse.com",
        "event-static-hoyowiki-admin/",
    ),
    ("act-upload.hoyoverse.com", "event-ugc-hoyowiki/"),
];
/// The only two things that may stand after a `?`, and only at the wiki's hosts: their words for a copy of at most
/// 1024 dots a side (some files there are 5500 wide), and for the first frame of a moving picture as a still one.
/// Each is the same for every picture, so it tells a host nothing.
const SMALLER: &str = "?x-oss-process=image/resize,w_1024";
const STILL: &str = "?x-oss-process=image/format,png";
const MAX_ADDRESS: usize = 300;
/// Downloads from one host at the same time. A page of history shows hundreds of faces.
const DOWNLOADS: usize = 6;
/// How long a host that could not be reached is left alone.
const HOST_RESTS: Duration = Duration::from_secs(30);
/// How long a picture that is not there is not asked for again. New ones appear with a new version of a game.
const PICTURE_RESTS: Duration = Duration::from_hours(1);

/// What the cache may take.
#[derive(Clone, Copy)]
struct Room {
    picture: usize,
    all: u64,
    /// Reading a picture counts as using it once in this time, so that scrolling does not write to the disk.
    touch: Duration,
}

const ROOM: Room = Room {
    picture: 8 * 1024 * 1024,
    all: 300 * 1024 * 1024,
    touch: Duration::from_hours(1),
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtError {
    /// Not the address of a picture this app shows.
    Refused,
    /// The host has no such picture.
    Missing,
    /// The answer is no picture, or a kind that is not shown.
    NotAPicture,
    Net(NetError),
}

pub struct ArtCache {
    inner: Arc<Inner>,
}

struct Inner {
    http: Http,
    hosts: HashMap<&'static str, Host>,
    dir: PathBuf,
    room: Room,
    backoff: Backoff,
    /// What just failed, by host or by file name, with the time from which it may be tried again.
    failed: Mutex<HashMap<String, (Instant, ArtError)>>,
    /// One lock per picture that is being fetched, so that two places asking for it cause one download.
    fetching: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// Bytes on the disk, once counted.
    used: Mutex<Option<u64>>,
}

struct Host {
    /// Where it is reached. Tests put a server on this machine in the place of all.
    origin: String,
    /// Its own turns, so that one that does not answer does not hold up the others.
    downloads: Semaphore,
}

/// `enka.network/ui/UI_AvatarIcon_Ayaka.png` as host and path, or `None` when it is not a picture of the sources.
/// There is no way to write "..", an escape or a query of one's own, so what is asked for is what is written.
fn parse(address: &str) -> Option<(&'static str, &str)> {
    let (host, path) = address.split_once('/')?;
    let (host, _) = SOURCES
        .into_iter()
        .find(|(known, folder)| *known == host && path.starts_with(folder))?;
    let wiki = host.ends_with(".hoyoverse.com");
    let (file, endings): (&str, &[&str]) = match path.strip_suffix(STILL) {
        Some(file) if wiki => (file, &["gif"]),
        _ => (
            path.strip_suffix(SMALLER).filter(|_| wiki).unwrap_or(path),
            &["png", "webp", "jpg"],
        ),
    };
    let plain = address.len() <= MAX_ADDRESS
        && file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
        && file
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'));
    let ending = file.rsplit_once('.')?.1;
    (plain && endings.contains(&ending)).then_some((host, path))
}

/// The kind of picture, by its first bytes. What a server or a file name calls it is not asked.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

fn picture(bytes: Vec<u8>) -> Option<Picture> {
    let mime = kind(&bytes)?;
    Some(Picture { bytes, mime })
}

impl ArtCache {
    /// Nothing is created before the first picture is kept.
    pub fn open(dir: &Path) -> Self {
        Self::with(
            http().clone(),
            |host| format!("https://{host}"),
            dir,
            ROOM,
            Backoff::PICTURE,
        )
    }

    fn with(
        http: Http,
        origin: impl Fn(&str) -> String,
        dir: &Path,
        room: Room,
        backoff: Backoff,
    ) -> Self {
        let hosts = SOURCES.map(|(host, _)| {
            let reached = Host {
                origin: origin(host),
                downloads: Semaphore::new(DOWNLOADS),
            };
            (host, reached)
        });
        Self {
            inner: Arc::new(Inner {
                http,
                hosts: HashMap::from(hosts),
                dir: dir.to_path_buf(),
                room,
                backoff,
                failed: Mutex::default(),
                fetching: Mutex::default(),
                used: Mutex::default(),
            }),
        }
    }

    /// The picture at `address` (`<host>/<path>`), from the disk or else from its host.
    pub async fn get(&self, address: &str) -> Result<Picture, ArtError> {
        let (host, path) = parse(address).ok_or(ArtError::Refused)?;
        let file = file_name(address);
        if let Some(kept) = self.inner.kept(&file).await {
            return Ok(kept);
        }
        let lock = self.inner.fetching(&file);
        let result = {
            let _only_one = lock.lock().await;
            // Whoever had the lock before may just have fetched it.
            match self.inner.kept(&file).await {
                Some(kept) => Ok(kept),
                None => self.inner.fetch(host, path, &file).await,
            }
        };
        drop(lock);
        self.inner.fetched(&file);
        result
    }
}

/// The hash of the address: plain characters and one length, whatever the address looks like.
fn file_name(address: &str) -> String {
    let hash = digest(&SHA256, address.as_bytes());
    hash.as_ref().iter().fold(String::new(), |mut name, byte| {
        let _ = write!(name, "{byte:02x}");
        name
    })
}

impl Inner {
    fn fetching(&self, file: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut fetching = self.fetching.lock().unwrap_or_else(PoisonError::into_inner);
        fetching.entry(file.into()).or_default().clone()
    }

    /// Forgets the lock unless somebody else still waits for it.
    fn fetched(&self, file: &str) {
        let mut fetching = self.fetching.lock().unwrap_or_else(PoisonError::into_inner);
        if fetching
            .get(file)
            .is_some_and(|lock| Arc::strong_count(lock) == 1)
        {
            fetching.remove(file);
        }
    }

    /// The picture from the disk.
    async fn kept(self: &Arc<Self>, file: &str) -> Option<Picture> {
        let (path, room) = (self.dir.join(file), self.room);
        spawn_blocking(move || {
            let found = fs::metadata(&path).ok()?;
            if found.len() > room.picture as u64 {
                return None;
            }
            let kept = picture(fs::read(&path).ok()?)?;
            let used = found.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            if used.elapsed().unwrap_or(Duration::MAX) >= room.touch {
                // The time of the last change is the time of the last use: nothing else changes these files, and
                // many systems do not note when a file was read.
                let _ = fs::File::options()
                    .write(true)
                    .open(&path)
                    .and_then(|file| file.set_modified(SystemTime::now()));
            }
            Some(kept)
        })
        .await
        .ok()?
    }

    async fn fetch(
        self: &Arc<Self>,
        host: &str,
        path: &str,
        file: &str,
    ) -> Result<Picture, ArtError> {
        let found = {
            self.not_resting(file)?;
            let source = self.hosts.get(host).ok_or(ArtError::Refused)?;
            let _turn = source.downloads.acquire().await;
            // Looked at only now: the host may have stopped answering while this one waited for its turn.
            self.not_resting(host)?;
            let limits = Limits::new(self.room.picture, Duration::from_mins(1));
            let address = format!("{}/{path}", source.origin);
            match self.http.download(&address, limits, self.backoff).await {
                Ok(bytes) => picture(bytes).ok_or(ArtError::NotAPicture),
                Err(e) if e.cause == Cause::Status(404) => Err(ArtError::Missing),
                Err(e) => Err(ArtError::Net(e)),
            }
        };
        let picture = found.inspect_err(|e| self.rest(host, file, e))?;
        let (inner, name, bytes) = (self.clone(), file.to_string(), picture.bytes.clone());
        // A full disk costs the next start a download and nothing else.
        let kept = spawn_blocking(move || inner.keep(&name, &bytes)).await;
        if let Ok(Err(e)) = kept {
            wlog!(Level::Warn, "a picture could not be kept: {e}");
        }
        Ok(picture)
    }

    /// The error of the last time when a host or picture is not to be asked again yet.
    fn not_resting(&self, name: &str) -> Result<(), ArtError> {
        let failed = self.failed.lock().unwrap_or_else(PoisonError::into_inner);
        match failed.get(name) {
            Some((until, error)) if Instant::now() < *until => Err(error.clone()),
            _ => Ok(()),
        }
    }

    /// Remembers a failure, of the host when it was the connection and of the picture otherwise. Without this a page
    /// that shows a hundred faces would wait for a host that is away a hundred times.
    fn rest(&self, host: &str, file: &str, error: &ArtError) {
        let (name, time) = match error {
            ArtError::Net(e) => match e.cause {
                Cause::NoSuchHost
                | Cause::Connect
                | Cause::Certificate
                | Cause::Timeout
                | Cause::Dropped
                | Cause::Status(429) => (host, HOST_RESTS),
                _ => (file, HOST_RESTS),
            },
            _ => (file, PICTURE_RESTS),
        };
        let now = Instant::now();
        let mut failed = self.failed.lock().unwrap_or_else(PoisonError::into_inner);
        failed.retain(|_, (until, _)| now < *until);
        failed.insert(name.into(), (now + time, error.clone()));
    }

    fn keep(&self, file: &str, bytes: &[u8]) -> io::Result<()> {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        fs::create_dir_all(&self.dir)?;
        let before = match *used {
            Some(known) => known,
            None => self.files().iter().map(|(_, size, _)| size).sum(),
        };
        write_replaceable(&self.dir.join(file), bytes)?;
        let mut total = before + bytes.len() as u64;
        if total > self.room.all {
            total = self.make_room();
        }
        *used = Some(total);
        Ok(())
    }

    /// Deletes the pictures that were not used for longest until a tenth is free again. Returns the bytes left.
    fn make_room(&self) -> u64 {
        let mut files = self.files();
        files.sort();
        let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
        let goal = self.room.all / 10 * 9;
        for (_, size, path) in files {
            if total <= goal {
                break;
            }
            if fs::remove_file(path).is_ok() {
                total -= size;
            }
        }
        total
    }

    /// Last use, size and path of everything in the folder.
    fn files(&self) -> Vec<(SystemTime, u64, PathBuf)> {
        fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let found = entry.metadata().ok().filter(fs::Metadata::is_file)?;
                Some((found.modified().ok()?, found.len(), entry.path()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fsutil::testkit::Scratch,
        net::testserver::{Answer, TestServer},
    };

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n and the rest of a picture";

    fn cache(server: &TestServer, dir: &Path, room: Room) -> ArtCache {
        // Each host is a folder of the test server, so that a mix-up would show.
        let origin = |host: &str| format!("{}/{host}", server.url);
        let backoff = Backoff {
            tries: 2,
            first: Duration::from_millis(1),
            longest: Duration::from_millis(5),
        };
        ArtCache::with(Http::for_tests(), origin, dir, room, backoff)
    }

    async fn pictures() -> TestServer {
        TestServer::start(|_, _| Answer::ok(PNG)).await
    }

    #[test]
    fn only_plain_addresses_of_pictures_the_app_shows_are_accepted() {
        const PAIMON: &str = "raw.githubusercontent.com/MadeBaruna/paimon-moe/main/static/images";
        const WIKI: &str = "act-webstatic.hoyoverse.com/event-static-hoyowiki-admin/2026/12/03/a_1";
        const UGC: &str = "act-upload.hoyoverse.com/event-ugc-hoyowiki/2026/11/24/19629685/a_1";
        const SMALLER: &str = "?x-oss-process=image/resize,w_1024";
        const STILL: &str = "?x-oss-process=image/format,png";
        for good in [
            &format!("{UGC}.gif{STILL}"),
            &format!("{WIKI}.png"),
            &format!("{UGC}.png{SMALLER}"),
            "enka.network/ui/UI_AvatarIcon_Ayaka.png",
            "enka.network/ui/hsr/SpriteOutput/AvatarRoundIcon/1001.png",
            "enka.network/ui/x.webp",
            "enka.network/ui/x.y-2.jpg",
            &format!("{PAIMON}/weapons/a_b.png"),
        ] {
            assert!(parse(good).is_some(), "{good}");
        }
        let long = format!("enka.network/ui/{}.png", "x".repeat(300));
        for bad in [
            "",
            "enka.network",
            "enka.network/",
            "enka.network/ui/",
            "enka.network/ui/.png",
            "example.com/ui/a.png",
            "enka.network.example.com/ui/a.png",
            "ENKA.NETWORK/ui/a.png",
            "enka.network:8080/ui/a.png",
            "me@enka.network/ui/a.png",
            "https://enka.network/ui/a.png",
            "enka.network//ui/a.png",
            "enka.network/ui//a.png",
            "enka.network/ui/../a.png",
            "enka.network/ui/../../a.png",
            "enka.network/ui/%2e%2e/a.png",
            "enka.network/ui/a b.png",
            "enka.network/ui/a.png?x=1",
            "enka.network/ui/a?b.png",
            "enka.network/ui/a#b.png",
            "enka.network/ui/a\\b.png",
            "enka.network/ui/a.svg",
            "enka.network/ui/a.html",
            "enka.network/ui/a.PNG",
            "enka.network/ui/png",
            "enka.network/ui/ü.png",
            // Other places on the same hosts. Anybody can put files on the second one, and a script that got into the
            // page could name what it saw in the address.
            "enka.network/api/uid/100000001.png",
            "enka.network/uix/a.png",
            // The wiki's two hosts serve much else, each has one folder of its pictures, and only one thing may be asked.
            "act-webstatic.hoyoverse.com/event-ugc-hoyowiki/a.png",
            "act-upload.hoyoverse.com/event-static-hoyowiki-admin/a.png",
            "act-webstatic.hoyoverse.com/event-static-hoyowiki-adminx/a.png",
            "act-upload.hoyoverse.com/hk4e/a.png",
            "act-static.hoyoverse.com/event-static-hoyowiki-admin/a.png",
            "upload-static.hoyoverse.com/event-ugc-hoyowiki/a.png",
            &format!("{WIKI}.png?x-oss-process=image/resize,w_10240"),
            &format!("{WIKI}.png?x-oss-process=image/format,gif"),
            &format!("{WIKI}.png{SMALLER}&uid=100000001"),
            &format!("{WIKI}.png?uid=100000001{SMALLER}"),
            &format!("{WIKI}{SMALLER}"),
            // A moving picture is only ever asked for as a still one.
            &format!("{UGC}.gif"),
            &format!("{UGC}.gif{SMALLER}"),
            &format!("{WIKI}.png{STILL}"),
            &format!("enka.network/ui/a.gif{STILL}"),
            &format!("enka.network/ui/a.png{SMALLER}"),
            &format!("{PAIMON}/weapons/a.png{SMALLER}"),
            "raw.githubusercontent.com/somebody/else/main/history-of-100000001.png",
            "raw.githubusercontent.com/MadeBaruna/paimon-moe/other/static/images/a.png",
            "raw.githubusercontent.com/MadeBaruna/paimon-moe/main/static/a.png",
            &format!("{PAIMON}/../../a.png"),
            long.as_str(),
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }

    #[tokio::test]
    async fn a_picture_is_downloaded_once_and_then_comes_from_the_disk() {
        let server = pictures().await;
        let dir = Scratch::new("art");
        let art = cache(&server, &dir, ROOM);
        let first = art.get("enka.network/ui/a.png").await.unwrap();
        assert_eq!((first.bytes.as_slice(), first.mime), (PNG, "image/png"));
        assert_eq!(server.seen()[0].path(), "/enka.network/ui/a.png");
        assert_eq!(server.seen()[0].header("referer"), None);
        // Also after a restart, and without a connection.
        let again = cache(&server, &dir, ROOM);
        assert_eq!(again.get("enka.network/ui/a.png").await, Ok(first));
        assert_eq!(server.count(), 1);
        again
            .get("raw.githubusercontent.com/MadeBaruna/paimon-moe/main/static/images/a.png")
            .await
            .unwrap();
        assert_eq!(server.count(), 2, "the same name at the other host");
        // What asks the wiki for a smaller copy goes with the request.
        const SMALL: &str =
            "act-upload.hoyoverse.com/event-ugc-hoyowiki/a.png?x-oss-process=image/resize,w_1024";
        again.get(SMALL).await.unwrap();
        assert_eq!(server.seen()[2].target, format!("/{SMALL}"));
    }

    #[tokio::test]
    async fn a_refused_address_never_reaches_the_network_or_the_disk() {
        let server = pictures().await;
        let dir = Scratch::new("art-refused");
        let art = cache(&server, &dir, ROOM);
        for address in ["example.com/a.png", "enka.network/a.svg"] {
            assert_eq!(art.get(address).await, Err(ArtError::Refused));
        }
        assert_eq!(server.count(), 0);
        assert!(dir.names().is_empty());
    }

    #[tokio::test]
    async fn two_places_that_show_one_picture_cause_one_download() {
        let server =
            TestServer::start(|_, _| Answer::ok(PNG).after(Duration::from_millis(50))).await;
        let dir = Scratch::new("art-twice");
        let art = cache(&server, &dir, ROOM);
        let get = || art.get("enka.network/ui/a.png");
        let (a, b, c) = tokio::join!(get(), get(), get());
        assert!(a.is_ok() && a == b && b == c);
        assert_eq!(server.count(), 1);
        assert!(art.inner.fetching.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn what_is_not_a_picture_is_neither_shown_nor_kept() {
        let server = TestServer::start(|seen, _| match seen.path() {
            // The host's own claims about the contents do not count.
            "/enka.network/ui/page.png" => {
                Answer::ok("<html><script>").header("content-type", "image/png")
            }
            "/enka.network/ui/drawing.png" => Answer::ok("<svg onload='x()'/>"),
            "/enka.network/ui/animation.png" => Answer::ok("GIF89a...."),
            "/enka.network/ui/empty.png" => Answer::ok(""),
            "/enka.network/ui/gone.png" => Answer::new(404, PNG),
            "/enka.network/ui/moved.png" => {
                Answer::new(302, "").header("location", "/enka.network/ui/a.png")
            }
            "/enka.network/ui/busy.png" => Answer::new(503, ""),
            "/enka.network/ui/large.png" => Answer::ok([PNG, &[0; 100]].concat()),
            "/enka.network/ui/photo.png" => Answer::ok(b"\xff\xd8\xff\xe0 jpeg".to_vec()),
            "/enka.network/ui/small.png" => Answer::ok(b"RIFF\x10\0\0\0WEBPVP8 ".to_vec()),
            other => panic!("nobody asked for {other}"),
        })
        .await;
        let dir = Scratch::new("art-kinds");
        let room = Room {
            picture: 100,
            ..ROOM
        };
        let art = cache(&server, &dir, room);
        let get = async |name: &str| art.get(&format!("enka.network/ui/{name}.png")).await;
        for name in ["page", "drawing", "animation", "empty"] {
            assert_eq!(get(name).await, Err(ArtError::NotAPicture), "{name}");
        }
        assert_eq!(get("gone").await, Err(ArtError::Missing));
        for (name, cause) in [
            ("moved", Cause::Status(302)),
            ("busy", Cause::Status(503)),
            ("large", Cause::TooLarge),
        ] {
            let Err(ArtError::Net(e)) = get(name).await else {
                panic!("{name} was accepted");
            };
            assert_eq!(e.cause, cause, "{name}");
        }
        assert!(dir.names().is_empty());
        assert_eq!(get("photo").await.unwrap().mime, "image/jpeg");
        assert_eq!(get("small").await.unwrap().mime, "image/webp");
        assert_eq!(dir.names().len(), 2);
    }

    #[tokio::test]
    async fn the_picture_used_longest_ago_goes_first() {
        let server = TestServer::start(|_, _| Answer::ok([PNG, &[0; 100][..]].concat())).await;
        let one = PNG.len() as u64 + 100;
        let dir = Scratch::new("art-room");
        let room = Room {
            all: one * 10,
            touch: Duration::ZERO,
            ..ROOM
        };
        let art = cache(&server, &dir, room);
        let get = async |n: u32| {
            // Two uses in one tick of the file system's clock could not be told apart.
            tokio::time::sleep(Duration::from_millis(15)).await;
            art.get(&format!("enka.network/ui/{n}.png")).await.unwrap();
            server.count()
        };
        for n in 0..10 {
            get(n).await;
        }
        assert_eq!(dir.names().len(), 10, "exactly full");
        get(0).await; // used again, so it is not the oldest any more
        let downloads = get(10).await;
        assert_eq!(downloads, 11);
        let left: u64 = fs::read_dir(&*dir)
            .unwrap()
            .map(|e| e.unwrap().metadata().unwrap().len())
            .sum();
        assert!(left <= room.all / 10 * 9, "{left}");
        assert_eq!(get(0).await, 11, "still there");
        assert_eq!(get(10).await, 11, "the new one is there");
        assert_eq!(get(1).await, 12, "the oldest was deleted");
    }

    #[tokio::test]
    async fn a_damaged_file_is_downloaded_again_and_a_full_disk_costs_nothing() {
        let server = pictures().await;
        let dir = Scratch::new("art-damaged");
        let art = cache(&server, &dir, ROOM);
        art.get("enka.network/ui/a.png").await.unwrap();
        fs::write(dir.join(&dir.names()[0]), b"cut short").unwrap();
        assert_eq!(art.get("enka.network/ui/a.png").await.unwrap().bytes, PNG);
        assert_eq!(server.count(), 2);
        assert_eq!(art.get("enka.network/ui/a.png").await.unwrap().bytes, PNG);
        assert_eq!(server.count(), 2);
        // Nothing can be written where a file is in the way.
        let blocked = cache(&server, &dir.file("not-a-folder", ""), ROOM);
        assert!(blocked.get("enka.network/ui/a.png").await.is_ok());
    }

    const OTHER: &str =
        "raw.githubusercontent.com/MadeBaruna/paimon-moe/main/static/images/other.png";

    #[tokio::test]
    async fn a_host_that_does_not_answer_does_not_hold_up_the_other() {
        let server = TestServer::start(|seen, _| {
            let hangs = seen.path().starts_with("/enka.network");
            Answer::ok(PNG).after(Duration::from_secs(if hangs { 600 } else { 0 }))
        })
        .await;
        let dir = Scratch::new("art-hangs");
        let art = Arc::new(cache(&server, &dir, ROOM));
        for n in 0..100 {
            let art = art.clone();
            tokio::spawn(async move { art.get(&format!("enka.network/ui/{n}.png")).await });
        }
        while server.count() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let other = tokio::time::timeout(Duration::from_secs(5), art.get(OTHER)).await;
        assert!(other.expect("it had to wait").is_ok());
    }

    #[tokio::test]
    async fn what_failed_is_not_asked_for_again_at_once() {
        let server = TestServer::start(|seen, _| {
            if seen.path().ends_with("gone.png") {
                Answer::new(404, "")
            } else if seen.path().starts_with("/enka.network") {
                Answer::ok(PNG).cut_after(3)
            } else {
                Answer::ok(PNG)
            }
        })
        .await;
        let dir = Scratch::new("art-failed");
        let art = cache(&server, &dir, ROOM);
        for _ in 0..5 {
            assert_eq!(
                art.get("enka.network/ui/gone.png").await,
                Err(ArtError::Missing)
            );
        }
        assert_eq!(server.count(), 1, "a picture the host does not have");
        // The connection breaks: the host is left alone for a while, whichever picture is next.
        for n in 0..20 {
            let address = format!("enka.network/ui/{n}.png");
            assert!(matches!(art.get(&address).await, Err(ArtError::Net(_))));
        }
        assert_eq!(server.count(), 1 + 2, "one picture, tried twice");
        assert!(art.get(OTHER).await.is_ok(), "the other host works");
    }
}
