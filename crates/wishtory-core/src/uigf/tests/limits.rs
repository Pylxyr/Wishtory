//! Files made to fill the memory or to keep the app busy, and the largest honest one. Run by hand, in a release build and
//! with nothing else running. It takes about a minute:
//!
//! `cargo test --release --locked -p wishtory-core --lib -- --ignored --nocapture made_up_files`

use super::*;
use crate::{catalog::BannerStore, ops};
use std::{
    env,
    fmt::Write as _,
    fs::File,
    io::{BufWriter, Write},
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

/// Where [`read_one`] finds its file, and the history it is read into.
const FILE: &str = "WISHTORY_TEST_FILE";
const HISTORY: &str = "WISHTORY_TEST_HISTORY";
const ROUND_TRIP: &str = "WISHTORY_TEST_ACCOUNTS";

const UID: &str = "800000001";
/// Repeat the same cases at the earlier limit with `WISHTORY_TEST_64` set.
fn full() -> usize {
    let mib = if env::var_os("WISHTORY_TEST_64").is_some() {
        64
    } else {
        128
    };
    mib * 1024 * 1024
}
/// As many pulls as a file may list.
const MOST_PULLS: usize = 200_000;
const MOST_SECONDS: f64 = 10.0;
const MOST_MEMORY: u64 = 512 * 1024 * 1024;
/// So many files are read at the same time.
const AT_ONCE: usize = 3;
/// What takes longer than this is not waited for.
const PATIENCE: Duration = Duration::from_secs(40);

const V4: &str = r#"{"info":{"version":"v4.2"},"#;

/// Writes a file.
type Writer = Box<dyn Fn(&mut dyn Write) + Sync>;

/// Hold the same number of pulls while testing the cost of the entire file.
fn padded(write: Writer) -> Writer {
    padded_before(write, b"")
}

fn padded_before(write: Writer, ending: &'static [u8]) -> Writer {
    Box::new(move |file| {
        let mut rows = Vec::new();
        write(&mut rows);
        file.write_all(&rows).unwrap();
        let spaces = [b' '; 16 * 1024];
        let mut padding = full() - rows.len() - ending.len();
        while padding > 0 {
            let count = padding.min(spaces.len());
            file.write_all(&spaces[..count]).unwrap();
            padding -= count;
        }
        file.write_all(ending).unwrap();
    })
}

/// `start`, then as many parts with commas between them as fit, then `end`.
fn filled(start: &str, part: impl Fn(usize) -> String + Sync + 'static, end: &str) -> Writer {
    up_to(usize::MAX, start, part, end)
}

/// The same with no more than `most` parts.
fn up_to(
    most: usize,
    start: &str,
    part: impl Fn(usize) -> String + Sync + 'static,
    end: &str,
) -> Writer {
    let (start, end) = (start.to_owned(), end.to_owned());
    Box::new(move |file| {
        let limit = full();
        let mut size = start.len() + end.len();
        file.write_all(start.as_bytes()).unwrap();
        for n in 0..most {
            let mut part = part(n);
            if n > 0 {
                part.insert(0, ',');
            }
            size += part.len();
            if size > limit {
                break;
            }
            file.write_all(part.as_bytes()).unwrap();
        }
        file.write_all(end.as_bytes()).unwrap();
    })
}

/// A second in which nothing else was pulled.
fn second(n: usize) -> String {
    clock::format(1_601_300_000 + i64::try_from(n).unwrap() * 60)
}

/// A pull of Paimon.moe.
fn wish(n: usize, id: &str, pity: usize) -> String {
    let time = second(n);
    format!(r#"{{"id":"{id}","time":"{time}","pity":{pity}}}"#)
}

/// `count` pulls, ten in a second and two such seconds a day.
fn many_pulls(game: Game, count: usize) -> Vec<Pull> {
    let names = |n: usize| match (game, n) {
        (Game::Hk4e, n) if n % 73 == 72 => ("Jean", 5),
        (Game::Hk4e, n) if n % 9 == 8 => ("Amber", 4),
        (_, n) if n % 73 == 72 => ("Somebody with a rather long name", 5),
        (_, n) => (["Cool Steel", "Raven Bow", "Slingshot"][n % 3], 3),
    };
    (0..count)
        .map(|n| {
            let day = i64::try_from(n / 20).unwrap() * 86_400;
            let at = 1_601_300_000 + day % 180_000_000 + if n % 20 < 10 { 0 } else { 36_000 };
            let at = at + day / 180_000_000 * 60;
            let (name, rank_type) = names(n);
            Pull {
                id: format!("{at}{n:09}"),
                game: game.as_str().into(),
                gacha_type: if game == Game::Nap { "2" } else { "301" }.into(),
                gacha_id: "2001".into(),
                item_id: String::new(),
                name: name.into(),
                time: clock::format(at + 8 * 3_600),
                rank_type,
                ..pull("", "", 3)
            }
        })
        .collect()
}

const HONEST: usize = 50_000;

/// The export of three games as the app writes it, with every field a pull can have.
fn honest(file: &mut dyn Write) {
    let db = temp_db("honest");
    for game in Game::ALL {
        let rows: Vec<Value> = many_pulls(game, HONEST)
            .iter()
            .map(|p| {
                json!({ "gacha_type": p.gacha_type, "wishtory_gacha_type": p.gacha_type, "id": p.id, "time": p.time,
                    "gacha_id": p.gacha_id, "name": p.name, "item_type": "Weapon", "rank_type": p.rank_type.to_string(),
                    "wishtory_item_id": "a_key_of_another_tool", "wishtory_pull": "proven", "lang": "ja-jp" })
            })
            .collect();
        let text = json!({ "info": { "version": "v4.2", "export_app": "Wishtory" }, game.as_str(): [
            { "uid": UID, "timezone": 8, "lang": "en-us", "wishtory_coverage": {}, "list": rows }] });
        import(&db, &text.to_string()).unwrap();
    }
    let (text, summary) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    assert_eq!(summary.pulls, 3 * HONEST);
    println!(
        "{}",
        text.lines()
            .skip(18)
            .take(20)
            .collect::<Vec<_>>()
            .join("\n")
    );
    file.write_all(text.as_bytes()).unwrap();
}

enum Saved {
    Empty,
    Sample,
    SameFile,
}

struct Case {
    name: &'static str,
    saved: Saved,
    write: Writer,
    /// What the answer has to say.
    says: &'static str,
}

fn cases() -> Vec<Case> {
    let list = |start: &str| format!(r#"{V4}"hk4e":[{{"uid":"{UID}","list":[{start}"#);
    let case = |name, says, write: Writer| Case {
        name,
        saved: Saved::Empty,
        write,
        says,
    };
    let saved = |case: Case| Case {
        saved: Saved::Sample,
        ..case
    };
    let wishes = |name: &str| format!(r#"{{"wish-uid":"{UID}","wish-counter-{name}":{{"pulls":["#);
    vec![
        case("three games, 50,000 each", "150000 new", Box::new(honest)),
        case(
            "zeros nobody asked for",
            "no wish history",
            filled(&format!(r#"{V4}"x":["#), |_| "0".into(), "]}"),
        ),
        case(
            "lists in lists",
            "no wish history",
            filled(&format!(r#"{V4}"x":["#), |_| "[[]]".into(), "]}"),
        ),
        case(
            "pulls without anything",
            "",
            filled(&list(""), |_| "{}".into(), "]}]}"),
        ),
        case(
            "accounts without anything",
            "",
            filled(&format!(r#"{V4}"hk4e":["#), |_| "{}".into(), "]}"),
        ),
        case(
            "the smallest pulls that count",
            "",
            filled(
                &list(""),
                |n| format!(r#"{{"time":"{}","gacha_type":"301"}}"#, second(n)),
                "]}]}",
            ),
        ),
        case(
            "as many of them as may be",
            "200000 new",
            up_to(
                MOST_PULLS,
                &list(""),
                |n| format!(r#"{{"time":"{}","gacha_type":"301"}}"#, second(n)),
                "]}]}",
            ),
        ),
        case(
            "one pull with zeros in it",
            "1 new",
            filled(
                &list(&format!(
                    r#"{{"time":"{}","gacha_type":"301","name":"Jean","x":["#,
                    second(0)
                )),
                |_| "0".into(),
                "]}]}]}",
            ),
        ),
        saved(case(
            "Paimon.moe, one account a million times",
            "",
            Box::new(|file| {
                let start = format!(r#"{{"wish-uid":1,{}"#, wishes_of("a-", 1_000));
                filled(&format!(r#"{start},"accounts":""#), |_| "a".into(), "\"}")(file);
            }),
        )),
        saved(case(
            "Paimon.moe, many accounts with one UID",
            "",
            filled("{\"wish-uid\":1,", |n| wishes_of(&format!("a{n}-"), 1), &{
                let mut names = String::new();
                for n in 0..100_000 {
                    write!(names, "a{n},").unwrap();
                }
                format!(r#","accounts":"{names}"}}"#)
            }),
        )),
        case(
            "Paimon.moe, items nobody knows",
            "",
            padded(up_to(
                MOST_PULLS,
                &wishes("standard"),
                |n| wish(n, &format!("new_{n}"), 1),
                "]}}",
            )),
        ),
        case(
            "Paimon.moe, counters that reach back",
            "",
            padded(up_to(
                MOST_PULLS,
                &wishes("standard"),
                |n| {
                    wish(
                        n,
                        if n < MOST_PULLS / 2 {
                            "cool_steel"
                        } else {
                            "jean"
                        },
                        n,
                    )
                },
                "]}}",
            )),
        ),
        saved(case(
            "UIGF, one UID a million times",
            "",
            filled(
                &format!(r#"{V4}"hk4e":["#),
                |_| format!(r#"{{"uid":"{UID}"}}"#),
                "]}",
            ),
        )),
        saved(case(
            "UIGF, one UID many times, each with a pull",
            "",
            filled(
                &format!(r#"{V4}"hk4e":["#),
                |n| {
                    let time = second(n);
                    format!(
                        r#"{{"uid":"{UID}","timezone":{},"list":[{{"time":"{time}","gacha_type":"301","name":"Jean"}}]}}"#,
                        n % 12
                    )
                },
                "]}",
            ),
        )),
        case(
            "UIGF, a thousand accounts with a pull each",
            "1000 new",
            up_to(
                1_000,
                &format!(r#"{V4}"hk4e":["#),
                |n| {
                    let (uid, time) = (800_000_000 + n, second(n));
                    format!(
                        r#"{{"uid":"{uid}","list":[{{"time":"{time}","gacha_type":"301","name":"Jean"}}]}}"#
                    )
                },
                "]}",
            ),
        ),
        case(
            "one name as long as the file",
            "",
            filled(
                &list(&format!(
                    r#"{{"time":"{}","gacha_type":"301","name":""#,
                    second(0)
                )),
                |_| "long".into(),
                "\"}]}]}",
            ),
        ),
    ]
}

/// The keys of an account of Paimon.moe with this name in front of them.
fn wishes_of(name: &str, count: usize) -> String {
    let rows: Vec<String> = (0..count).map(|n| wish(n, "jean", 1)).collect();
    format!(
        r#""{name}wish-uid":"{UID}","{name}wish-counter-standard":{{"pulls":[{}]}}"#,
        rows.join(",")
    )
}

/// On Windows, compare the current private bytes before import with the
/// process peak afterwards. Opening the saved history has a peak of its own.
fn memory(peak: bool) -> u64 {
    let id = std::process::id();
    let said = if cfg!(windows) {
        let property = if peak {
            "PeakPagedMemorySize64"
        } else {
            "PrivateMemorySize64"
        };
        let ask = format!("(Get-Process -Id {id}).{property}");
        let answer = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ask])
            .output()
            .unwrap();
        String::from_utf8(answer.stdout).unwrap()
    } else {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let line = status.lines().find_map(|l| l.strip_prefix("VmHWM:"));
        format!("{}000", line.unwrap().trim().trim_end_matches(" kB"))
    };
    said.trim().parse().unwrap()
}

#[tokio::test]
#[ignore = "started by the test below, in a process of its own"]
async fn read_one() {
    let (Some(file), Some(history)) = (env::var_os(FILE), env::var_os(HISTORY)) else {
        return;
    };
    let db = Db::open_with(Path::new(&history), Arc::new(Catalog::bundled())).unwrap();
    let banners = BannerStore::open(Path::new(&history).parent().unwrap());
    let before = memory(false);
    let started = Instant::now();
    let path = file.into_string().unwrap();
    let read = ops::import_file(&db, &banners, path.clone()).await;
    let seconds = started.elapsed().as_secs_f64();
    let count: usize = env::var(ROUND_TRIP).unwrap().parse().unwrap();
    if let Ok(read) = &read
        && count > 0
    {
        let check = || {
            let accounts = db.list_accounts().unwrap();
            assert_eq!(accounts.len(), count);
            for (n, game) in Game::ALL.into_iter().cycle().take(count).enumerate() {
                let uid = format!("{}", 800_000_001 + n);
                let account = accounts
                    .iter()
                    .find(|a| a.game == game && a.uid == uid)
                    .unwrap();
                assert_eq!(account.pull_count, i64::try_from(HONEST).unwrap());
            }
        };
        assert_eq!(
            (read.accounts, read.added, read.skipped),
            (count, count * HONEST, 0)
        );
        check();
        let again = ops::import_file(&db, &banners, path).await.unwrap();
        assert_eq!((again.added, again.safety_copy_id), (0, None));
        check();
        db.undo_import(read.safety_copy_id.as_deref().unwrap())
            .unwrap();
        assert!(db.list_accounts().unwrap().is_empty());
    }
    let peak = memory(true);
    let more = peak - before;
    println!("MEMORY initial {before}, peak {peak}, increase {more} bytes");
    let said = match read {
        Ok(read) => format!(
            "{} new, {} skipped, {} remarks",
            read.added,
            read.skipped,
            read.warnings.len()
        ),
        Err(e) => e.to_string(),
    };
    println!("RESULT {seconds:.2} {more} {said}");
}

/// Reads one file in a process of its own. Returns the line for the table and whether all is well.
fn measure(folder: &Path, at: usize, case: &Case, round_trip: usize) -> (String, bool) {
    let folder = folder.join(at.to_string());
    std::fs::create_dir(&folder).unwrap();
    let (file, history) = (folder.join("file.json"), folder.join("wishtory.db"));
    let mut writer = BufWriter::new(File::create(&file).unwrap());
    (case.write)(&mut writer);
    writer.into_inner().unwrap();
    if matches!(case.saved, Saved::Sample) {
        let db = Db::open_with(&history, Arc::new(Catalog::bundled())).unwrap();
        db.merge("hk4e", UID, 8, &many_pulls(Game::Hk4e, HONEST))
            .unwrap();
    }
    let undo = if matches!(case.saved, Saved::SameFile) {
        let db = Db::open_with(&history, Arc::new(Catalog::bundled())).unwrap();
        let first = import(&db, &std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((first.added, first.skipped), (MOST_PULLS, 0));
        Some(first.safety_copy_id.unwrap())
    } else {
        None
    };
    let size = file.metadata().unwrap().len() / 1024 / 1024;
    let started = Instant::now();
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", "--ignored", "--nocapture"])
        .arg("uigf::tests::limits::read_one")
        .env(FILE, &file)
        .env(HISTORY, &history)
        .env(ROUND_TRIP, round_trip.to_string())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > PATIENCE {
            child.kill().unwrap();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let said = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    if undo.is_some()
        && let Some(line) = said.lines().find(|line| line.starts_with("MEMORY "))
    {
        println!("{line}");
    }
    let result = said.lines().find_map(|line| line.split_once("RESULT "));
    let Some((_, result)) = result else {
        return (format!("| {} | {size} MB | no answer |", case.name), false);
    };
    if let Some(undo) = undo {
        let db = Db::open_with(&history, Arc::new(Catalog::bundled())).unwrap();
        assert_eq!(db.list_accounts().unwrap()[0].pull_count, 200_000);
        db.undo_import(&undo).unwrap();
        assert!(db.list_accounts().unwrap().is_empty());
    }
    let mut parts = result.splitn(3, ' ');
    let seconds: f64 = parts.next().unwrap().parse().unwrap();
    let memory: u64 = parts.next().unwrap().parse().unwrap();
    let said = parts.next().unwrap();
    // The ten-second limit is for the adversarial fixtures. Large exports run twice plus undo.
    let is_well = (round_trip > 0 || seconds < MOST_SECONDS)
        && memory < MOST_MEMORY
        && said.contains(case.says);
    let line = format!(
        "| {} | {size} MB | {seconds:.2} s | {} MB | {said} |{}",
        case.name,
        memory / 1024 / 1024,
        if is_well { "" } else { " <--" }
    );
    (line, is_well)
}

#[test]
#[ignore = "timing and memory, run by hand"]
fn made_up_files_neither_fill_the_memory_nor_keep_the_app_busy() {
    let folder = env::temp_dir().join(format!("wishtory-limits-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let cases = cases();
    let next = Mutex::new(cases.iter().enumerate());
    let lines = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                loop {
                    let Some((at, case)) = next.lock().unwrap().next() else {
                        return;
                    };
                    let (line, is_well) = measure(&folder, at, case, 0);
                    println!("{line}");
                    lines.lock().unwrap().push(is_well);
                }
            });
        }
    });
    // Keep the exporter itself out of the measured process, and run these larger exports alone.
    for (count, name, says) in [
        (5, "five accounts", "250000 new"),
        (8, "over 128 MiB", "400000 new"),
    ] {
        let case = Case {
            name,
            says,
            saved: Saved::Empty,
            write: Box::new(move |file| {
                let db = temp_db("full-accounts");
                for (n, game) in Game::ALL.into_iter().cycle().take(count).enumerate() {
                    let uid = format!("{}", 800_000_001 + n);
                    let mut pulls = many_pulls(game, HONEST);
                    for pull in &mut pulls {
                        pull.uid.clone_from(&uid);
                    }
                    assert_eq!(db.merge(game.as_str(), &uid, 8, &pulls).unwrap(), HONEST);
                }
                let (text, summary) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
                assert_eq!(summary.pulls, count * HONEST);
                if count == 8 {
                    assert!(text.len() > 128 * 1024 * 1024);
                }
                file.write_all(text.as_bytes()).unwrap();
            }),
        };
        let (line, is_well) = measure(&folder, cases.len() + count, &case, count);
        println!("{line}");
        lines.lock().unwrap().push(is_well);
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        lines
            .into_inner()
            .unwrap()
            .into_iter()
            .all(|is_well| is_well)
    );
}

#[test]
#[ignore = "timing and memory, run by hand"]
fn made_up_files_with_unknown_rarities() {
    let folder = env::temp_dir().join(format!("wishtory-rarities-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let case = Case {
        name: "UIGF, distinct items without rarity",
        says: "200000 new, 0 skipped, 1 remarks",
        saved: Saved::Empty,
        write: padded(up_to(
            MOST_PULLS,
            &format!(r#"{V4}"hk4e":[{{"uid":"{UID}","list":["#),
            |n| {
                format!(
                    r#"{{"time":"{}","gacha_type":"301","name":"New {n}"}}"#,
                    second(n)
                )
            },
            "]}]}",
        )),
    };
    let (line, passed) = measure(&folder, 0, &case, 0);
    println!("{line}");
    let _ = std::fs::remove_dir_all(&folder);
    assert!(passed);
}

#[test]
#[ignore = "large single-account export and restore, run alone in release"]
fn a_large_account_returns_whole_or_the_export_stops() {
    let db = temp_db("largest-account");
    let mut pulls = many_pulls(Game::Hk4e, MOST_PULLS + 1);
    let extra = pulls.pop().unwrap();
    assert_eq!(db.merge("hk4e", UID, 8, &pulls).unwrap(), MOST_PULLS);
    drop(pulls);
    let (copy, summary) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    assert_eq!(summary.pulls, MOST_PULLS);
    println!("{} bytes for {} pulls", copy.len(), summary.pulls);
    let restored = temp_db("largest-restored");
    let first = import(&restored, &copy).unwrap();
    assert_eq!((first.added, first.skipped), (MOST_PULLS, 0));
    assert_eq!(import(&restored, &copy).unwrap().added, 0);
    assert_eq!(restored.list_accounts().unwrap()[0].pull_count, 200_000);
    assert_eq!(db.merge("hk4e", UID, 8, &[extra]).unwrap(), 1);
    assert!(export(&db, ExportFormat::Uigf4, None, None).is_err());
    assert!(export_backup(&db, &Catalog::bundled()).is_err());
    restore_all_pulls(&db, UID, MOST_PULLS + 1);
}

#[test]
#[ignore = "timing and memory, run alone in release"]
fn reimport_a_full_account_in_a_fresh_process() {
    let folder = env::temp_dir().join(format!("wishtory-reimport-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let suffix = "w".repeat(151);
    let start = clock::parse("2024-01-01 00:00:00").unwrap();
    let case = Case {
        name: "UIGF, distinct items already saved",
        says: "0 new, 0 skipped",
        saved: Saved::SameFile,
        write: padded_before(
            up_to(
                MOST_PULLS,
                &format!(r#"{V4}"hk4e":[{{"uid":"800012345","list":["#),
                move |n| {
                    format!(
                        r#"{{"gacha_type":"301","time":"{}","name":"{n:06}{suffix}"}}"#,
                        clock::format(start + i64::try_from(n).unwrap())
                    )
                },
                "]}]",
            ),
            b"}",
        ),
    };
    let (line, passed) = measure(&folder, 0, &case, 0);
    println!("{line}");
    let _ = std::fs::remove_dir_all(&folder);
    assert!(passed);
}
