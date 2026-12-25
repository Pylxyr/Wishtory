//! What an import says about things that nothing in a file can put right, and only when they are there.

use super::{
    files::{UID, file_of, row},
    *,
};
use crate::db::{AccountPulls, Download, SyncMarks};

/// Pulls of the character wish an hour apart, with a 4★ in every ten; `five` is the one that is a 5★.
fn an_hour_apart(count: usize, five: Option<usize>) -> Vec<Value> {
    let start = clock::parse("2024-01-10 03:00:00").unwrap();
    let pull = |at: usize| {
        let (name, rank) = match at {
            _ if five == Some(at) => ("Jean", 5),
            _ if at % 10 == 9 => ("Diona", 4),
            _ => ("Cool Steel", 3),
        };
        let time = clock::format(start + i64::try_from(at).unwrap() * 3_600);
        row("", name, rank, &time)
    };
    (0..count).map(pull).collect()
}

fn missing(summary: &ImportSummary) -> Vec<&str> {
    let warnings = summary.warnings.iter().map(String::as_str);
    warnings.filter(|w| w.contains("in a row")).collect()
}

#[test]
fn a_file_without_a_five_star_in_ninety_pulls_lacks_some_and_that_is_said() {
    let give = |db: &Db, rows: &[Value]| import(db, &file_of("other", UID, &json!(rows))).unwrap();
    // The 90th is one at the latest.
    let db = temp_db("ninety");
    let all = an_hour_apart(90, None);
    assert!(missing(&give(&db, &all[..89])).is_empty());
    let said = give(&db, &all);
    let said = missing(&said);
    assert!(
        said.len() == 1
            && said[0].contains(&format!("UID {UID} has 90 pulls"))
            && said[0].contains("without a 5★")
            && said[0].contains("2024-01-13 20:00:00"),
        "{said:?}"
    );
    // Whoever has been told once is not told with every other file.
    let later = give(&db, &[row("", "Cool Steel", 3, "2024-02-10 03:00:00")]);
    assert_eq!((later.added, missing(&later).len()), (1, 0));
    // Somebody else has the pull that was missing.
    let there = temp_db("ninety-there");
    give(&there, &all[..60]);
    let mut missed = row("", "Jean", 5, "2024-01-12 10:30:00");
    missed["item_type"] = "Character".into();
    give(&there, &[missed]);
    let summary = give(&there, &all);
    assert!(missing(&summary).is_empty(), "{:?}", summary.warnings);
    // It is there.
    let whole = give(&temp_db("ninety-whole"), &an_hour_apart(90, Some(89)));
    assert!(missing(&whole).is_empty());
    // A 4★ comes in ten.
    let swords = vec![row("", "Cool Steel", 3, "2024-01-10 03:00:00"); 10];
    let summary = give(&temp_db("ten-swords"), &swords);
    let said = missing(&summary);
    assert!(said.len() == 1 && said[0].contains("10 pulls"), "{said:?}");
    assert!(said[0].contains("without a 4★"));
}

/// Yuzuha on the channel 2 of a Zenless file. In August 2026 she was only on the Rescreening channel. And an engine of the
/// Stable Channel, which is new in every file.
fn of_zenless(app: &str, times: [&str; 2]) -> String {
    let row = |channel: &str, id: &str, rank: &str, time: &str| {
        json!({"id": "", "gacha_type": channel, "gacha_id": "0", "item_id": id, "name": "", "rank_type": rank,
            "time": time, "item_type": "", "count": "1"})
    };
    let list = [
        row("2", "1411", "4", times[0]),
        row("1", "12001", "2", times[1]),
    ];
    json!({
        "info": {"export_timestamp": 1, "export_app": app, "export_app_version": "1", "version": "v4.0"},
        "nap": [{"uid": "1300000009", "timezone": 8, "lang": "en-us", "list": list}]
    })
    .to_string()
}

#[test]
fn pulls_that_may_be_of_a_rerun_channel_are_said() {
    let about = |summary: &ImportSummary| -> Vec<String> {
        let is_it = |w: &&String| w.contains("Rescreening");
        summary.warnings.iter().filter(is_it).cloned().collect()
    };
    let then = "2026-08-25 12:00:00";
    let db = temp_db("rerun-channel");
    let said = about(&import(&db, &of_zenless("other", [then, "2026-08-25 13:00:00"])).unwrap());
    assert!(
        said.len() == 1 && said[0].starts_with("1 pull "),
        "{said:?}"
    );
    // No such channel was open then.
    let before = of_zenless("other", ["2026-08-10 12:00:00", then]);
    assert!(about(&import(&temp_db("rerun-before"), &before).unwrap()).is_empty());
    let again = import(&db, &of_zenless("other", [then, "2026-08-25 13:30:00"])).unwrap();
    assert_eq!((again.added, about(&again)), (1, Vec::new()));
    // The game says which channel it was, and the file is about the same pull.
    let pull = Pull {
        id: "1787630400000000109".into(),
        game: "nap".into(),
        uid: "1300000009".into(),
        gacha_type: "102".into(),
        item_id: "1411".into(),
        name: "Yuzuha".into(),
        item_type: "Agents".into(),
        rank_type: 5,
        time: then.into(),
        ..pull("", "102", 5)
    };
    let download = |db: &Db, pull: Pull| {
        let account = AccountPulls {
            game: Game::Nap,
            uid: pull.uid.clone(),
            tz: 8,
            pulls: vec![pull.clone()],
        };
        let marks = SyncMarks::from([(pull.gacha_type, pull.id)]);
        db.save_download(&Download::of(db, account, &marks))
            .unwrap();
    };
    download(&db, pull.clone());
    let summary = import(&db, &of_zenless("other", [then, "2026-08-25 14:00:00"])).unwrap();
    assert_eq!((summary.added, about(&summary)), (1, Vec::new()));
    // A pull that the game has put on the ordinary channel, in our own file.
    let mut ordinary = pull;
    ordinary.gacha_type = "2".into();
    let db = temp_db("rerun-ours");
    download(&db, ordinary);
    let (ours, _) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    let summary = import(&temp_db("rerun-ours-there"), &ours).unwrap();
    assert_eq!((summary.added, about(&summary)), (1, Vec::new()));
}
