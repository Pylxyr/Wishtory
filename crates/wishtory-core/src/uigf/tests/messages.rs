//! What an import says about things that nothing in a file can put right, and only when they are there.

use super::{
    files::{UID, file_of, row},
    *,
};
use crate::{
    analysis::{Analysis, GameData, Outcome},
    catalog::BannerEntry,
    db::{AccountPulls, Download, SavedAccount, Source, SyncMarks},
    models::Pool,
};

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

#[test]
fn a_file_with_two_lost_ones_in_a_row_lacks_some_and_that_is_said() {
    let mut rows = an_hour_apart(30, Some(5));
    (rows[20]["name"], rows[20]["rank_type"]) = (json!("Qiqi"), json!("5"));
    let file = file_of("other", UID, &json!(rows));
    let summary = import(&temp_db("lost-twice"), &file).unwrap();
    let said = missing(&summary);
    assert!(
        said.len() == 1
            && said[0].contains(&format!("UID {UID} lost two 5★"))
            && said[0].contains("2024-01-10 23:00:00"),
        "{said:?}"
    );
}

/// The list with Zhu Yuan, whom Custom Search offers, on the Rescreening channel of August 2026 in place of Yuzuha. In the
/// real one no such agent has been on a rerun channel yet.
fn with_a_rerun_of_zhu_yuan() -> BannerSet {
    let mut set = BannerSet::bundled();
    let is_it = |banner: &&mut BannerEntry| banner.id == "nap-character-2026-08-19-rescreening";
    let rerun = set.banners.iter_mut().find(is_it).unwrap();
    let yuzuha = rerun.featured_5.iter_mut().find(|id| *id == "1411");
    *yuzuha.unwrap() = "1241".into();
    set
}

/// Zhu Yuan on the channel 2 of a Zenless file, and an engine of the Stable Channel, which is new in every file.
fn of_zenless(app: &str, times: [&str; 2]) -> String {
    let row = |channel: &str, id: &str, rank: &str, time: &str| {
        json!({"id": "", "gacha_type": channel, "gacha_id": "0", "item_id": id, "name": "", "rank_type": rank,
            "time": time, "item_type": "", "count": "1"})
    };
    let list = [
        row("2", "1241", "4", times[0]),
        row("1", "12001", "2", times[1]),
    ];
    json!({
        "info": {"export_timestamp": 1, "export_app": app, "export_app_version": "1", "version": "v4.0"},
        "nap": [{"uid": "1300000009", "timezone": 8, "lang": "en-us", "list": list}]
    })
    .to_string()
}

/// What the first agent on the Exclusive Channel was, and whether the next one is certain.
fn shown(db: &Db) -> (Option<Outcome>, Option<bool>) {
    let account = db.load(Game::Nap, "1300000009").unwrap().unwrap();
    let data = GameData {
        names: &db.names(),
        banners: &with_a_rerun_of_zhu_yuan(),
        rules: &crate::rules::RuleSet::bundled(),
    };
    let analysis = Analysis::new(account, data);
    let run = analysis.run(Pool::Character).unwrap();
    (run.fives[0].outcome, run.guaranteed)
}

/// The same pull of Zhu Yuan as the game lists it, on this channel.
fn from_the_game(db: &Db, channel: &str) {
    let pull = Pull {
        id: "1787630400000000109".into(),
        game: "nap".into(),
        uid: "1300000009".into(),
        gacha_type: channel.into(),
        item_id: "1241".into(),
        name: "Zhu Yuan".into(),
        item_type: "Agents".into(),
        rank_type: 5,
        time: "2026-08-25 12:00:00".into(),
        ..pull("", channel, 5)
    };
    let marks = SyncMarks::from([(pull.gacha_type.clone(), pull.id.clone())]);
    let account = AccountPulls {
        game: Game::Nap,
        uid: pull.uid.clone(),
        tz: 8,
        pulls: vec![pull],
    };
    db.save_download(&Download::of(db, account, &marks))
        .unwrap();
}

#[test]
fn an_agent_of_a_rerun_channel_decides_nothing_on_the_ordinary_one() {
    // On 25 August 2026 only the Rescreening channel has Zhu Yuan here. As an agent of the Exclusive Channel she would be
    // a lost one, and the next one would be certain.
    let db = temp_db("rerun-decides-nothing");
    let file = of_zenless("other", ["2026-08-25 12:00:00", "2026-08-25 13:00:00"]);
    import(&db, &file).unwrap();
    assert_eq!(shown(&db), (None, None));
    // Another agent that no lost search gave before Custom Search, and that a rerun channel does not feature: Ellen in
    // July 2024 was the one of her channel, whoever says so.
    let db = temp_db("rerun-is-not-open");
    let ellen = file
        .replace("1241", "1191")
        .replace("2026-08-25", "2024-07-10");
    import(&db, &ellen).unwrap();
    assert_eq!(shown(&db).1, Some(false));
}

#[test]
fn only_the_games_own_list_tells_a_channel_from_its_rerun() {
    // Zhu Yuan and the engine Metanukimorphosis are on the two rerun channels that day.
    let guaranteed = |channel: &str, pool: Pool, item: &str, is_known: bool| {
        let names = Names::new(std::sync::Arc::new(crate::catalog::Catalog::bundled()));
        let mut pull = crate::analysis::tests::pull(Game::Nap, channel, 0, 5, item);
        pull.time = "2026-08-25 12:00:00".into();
        let mut account = SavedAccount::of(&names, Game::Nap, 8, &[pull]);
        account.pulls[0].channel_is_known = is_known;
        let data = GameData {
            names: &names,
            banners: &with_a_rerun_of_zhu_yuan(),
            rules: &crate::rules::RuleSet::bundled(),
        };
        Analysis::new(account, data).run(pool).unwrap().guaranteed
    };
    for (channel, pool, item, known) in [
        ("2", Pool::Character, "1241", Some(true)),
        ("3", Pool::Weapon, "14141", Some(false)),
    ] {
        assert_eq!(guaranteed(channel, pool, item, true), known);
        assert_eq!(guaranteed(channel, pool, item, false), None);
    }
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
    from_the_game(&db, "102");
    let summary = import(&db, &of_zenless("other", [then, "2026-08-25 14:00:00"])).unwrap();
    assert_eq!((summary.added, about(&summary)), (1, Vec::new()));
    // A pull that the game has put on the ordinary channel, in our own file.
    let db = temp_db("rerun-ours");
    from_the_game(&db, "2");
    let (ours, _) = export(&db, ExportFormat::Uigf4, None, None).unwrap();
    let summary = import(&temp_db("rerun-ours-there"), &ours).unwrap();
    assert_eq!((summary.added, about(&summary)), (1, Vec::new()));
}

#[test]
fn a_file_that_claims_a_rerun_cannot_overrule_the_game() {
    let file = of_zenless("Wishtory", ["2026-08-25 12:00:00", "2026-08-25 13:00:00"]);
    let mut file: Value = serde_json::from_str(&file).unwrap();
    file["nap"][0]["wishtory_coverage"] = json!({});
    file["nap"][0]["list"][0]["wishtory_gacha_type"] = "102".into();
    let file = file.to_string();
    for first in [true, false] {
        let db = temp_db("claimed-channel");
        if first {
            import(&db, &file).unwrap();
        }
        from_the_game(&db, "2");
        if !first {
            import(&db, &file).unwrap();
        }
        assert_eq!(wish_types(&db, "nap", "1300000009"), ["2", "1"]);
        assert_eq!(shown(&db), (Some(Outcome::Loss), Some(true)));
    }
}

#[test]
fn a_channel_the_game_has_named_stays_named_on_another_pc() {
    let named = (Some(Outcome::Loss), Some(true));
    let db = temp_db("channel-named");
    from_the_game(&db, "2");
    assert_eq!(shown(&db), named);
    let ours = export_backup(&db, &crate::catalog::Catalog::bundled()).unwrap();
    // It proves nothing else about the pull.
    let there = temp_db("channel-there");
    import(&there, &ours).unwrap();
    assert_eq!(shown(&there), named);
    let of_it = |db: &Db| db.load(Game::Nap, "1300000009").unwrap().unwrap().pulls[0].clone();
    assert_eq!(of_it(&there).source, Source::File);
    // Nothing takes it away: no file that cannot tell the channels apart, no safety copy, no second file.
    let then = ["2026-08-25 12:00:00", "2026-08-25 13:00:00"];
    import(&there, &of_zenless("other", then)).unwrap();
    assert_eq!(shown(&there), named);
    there.clear_all_history().unwrap();
    let copy = there.list_safety_copies().remove(0);
    there.restore_safety_copy(&copy.id).unwrap();
    assert_eq!(shown(&there), named);
    let (again, _) = export(&there, ExportFormat::Uigf4, None, None).unwrap();
    let third = temp_db("channel-third");
    import(&third, &again).unwrap();
    assert_eq!(shown(&third), named);
    // A pull that is already there from such a file learns it.
    let other = temp_db("channel-other");
    import(&other, &of_zenless("other", then)).unwrap();
    assert_eq!(shown(&other), (None, None));
    assert_eq!(import(&other, &ours).unwrap().added, 0);
    assert_eq!(shown(&other), named);
    // Only our own files are believed, and one from before this field is read as it was.
    let field = "wishtory_gacha_type";
    assert_eq!(ours.matches(field).count(), 1);
    let not_said = [
        ours.replace("\"Wishtory\"", "\"Another\""),
        ours.replace(field, "x"),
    ];
    for (at, file) in not_said.iter().enumerate() {
        let db = temp_db(&format!("channel-not-said-{at}"));
        import(&db, file).unwrap();
        assert_eq!(shown(&db), (None, None), "{at}");
    }
}

#[test]
fn a_history_container_must_be_unambiguous_and_complete() {
    let db = temp_db("bad-lists");
    let saved = import(&db, &file_of("other", UID, &json!(an_hour_apart(1, None)))).unwrap();
    let banners = BannerSet::bundled();
    let first = r#"{"uid":"800000001","list":[{"time":"2024-01-01 01:00:00","gacha_type":"301"}]}"#;
    for sections in [
        format!(
            r#""hk4e":[{first}],"hk4e":[{}]"#,
            first.replace("800000001", "800000002")
        ),
        format!(r#""hk4e":[{first}],"nap":false"#),
        format!(r#""hk4e":[{first}],"nap":[{{"uid":"800000002","list":false}}]"#),
        format!(r#""hk4e":[{first}],"nap":[{{"uid":"800000002"}}]"#),
        format!(r#""hk4e":[{first}],"nap":[{{"uid":"800000002","list":[],"list":[]}}]"#),
        format!(r#""hk4e":[{first}],"info":{{"version":"v4.2"}}"#),
    ] {
        let file = format!(r#"{{"info":{{"version":"v4.2"}},{sections}}}"#);
        for result in [
            import(&db, &file),
            import_large(&db, &banners, std::io::Cursor::new(file.as_bytes())),
        ] {
            let message = result.unwrap_err().to_string();
            assert!(message.contains("Nothing was changed"), "{message}");
            assert_eq!(db.list_accounts().unwrap().len(), 1);
        }
    }
    db.undo_import(saved.safety_copy_id.as_deref().unwrap())
        .unwrap();
    assert!(db.list_accounts().unwrap().is_empty());
}

#[test]
fn other_formats_do_not_hide_unreadable_lists() {
    let db = temp_db("older-lists");
    for file in [
        r#"{"info":{"uigf_version":"v3.0","uid":"800000001"},"list":[],"list":[]}"#,
        r#"{"info":{"srgf_version":"v1.0","uid":"800000001"},"list":false}"#,
        r#"{"wish-uid":"800000001","wish-counter-standard":{"pulls":null}}"#,
        r#"{"wish-uid":"800000001","wish-counter-standard":{"pulls":[],"pulls":[]}}"#,
        r#"{"wish-uid":"800000001","wish-counter-standard":{},"wish-counter-standard":{"pulls":[]}}"#,
    ] {
        assert!(import(&db, file).is_err(), "{file}");
    }
}

#[test]
fn damaged_and_unsupported_files_explain_how_to_try_again() {
    let db = temp_db("file-guidance");
    let cut = r#"{"info":"#;
    for result in [
        import(&db, cut),
        import_large(&db, &BannerSet::bundled(), std::io::Cursor::new(cut)),
    ] {
        assert_eq!(
            result.unwrap_err().to_string(),
            "This file is damaged or was cut off. Nothing was changed. Export it again from the other app."
        );
    }
    for text in ["{}", r#"{"info":{"version":"unknown"}}"#] {
        let message = import(&db, text).unwrap_err().to_string();
        assert!(
            message.contains("UIGF, SRGF or Paimon.moe")
                && message.contains("Nothing was changed")
                && message.contains("Export"),
            "{message}"
        );
    }
}

#[test]
fn an_empty_history_is_distinct_from_one_already_saved() {
    let db = temp_db("empty-or-saved");
    let empty = import(&db, &file_of("other", UID, &json!([]))).unwrap();
    assert_eq!((empty.accounts, empty.added, empty.skipped), (0, 0, 0));
    assert!(empty.warnings.iter().any(|s| s.contains("no pulls")));
    let file = file_of("other", UID, &json!(an_hour_apart(1, None)));
    assert_eq!(import(&db, &file).unwrap().added, 1);
    let again = import(&db, &file).unwrap();
    assert_eq!((again.accounts, again.added, again.skipped), (1, 0, 0));
    assert!(again.warnings.is_empty() && again.safety_copy_id.is_none());
}

#[test]
fn a_repeated_paimon_list_has_a_count_and_a_reason() {
    let db = temp_db("repeated-wishes");
    let file = r#"{"accounts":"main,a","wish-uid":"800000001","a-wish-uid":"800000001",
        "wish-counter-standard":{"pulls":[{"time":"2024-01-01 01:00:00","id":"jean"}]},
        "a-wish-counter-standard":{"pulls":[{"time":"2024-01-01 01:00:00","id":"jean"}]}}"#;
    let result = import(&db, file).unwrap();
    assert_eq!((result.added, result.skipped), (1, 1));
    assert!(
        result
            .warnings
            .iter()
            .any(|message| message.contains("1 pull") && message.contains("repeats"))
    );
}

#[test]
fn a_damaged_list_is_not_an_empty_account() {
    let db = temp_db("list-type");
    let file = r#"{"info":{"version":"v4.2"},"hk4e":[{"uid":"800000001","list":false}]}"#;
    assert!(import(&db, file).is_err());
    assert!(import_large(&db, &BannerSet::bundled(), std::io::Cursor::new(file)).is_err());
}

#[test]
fn an_oversized_indexed_section_explains_the_limit() {
    let db = temp_db("index-limit");
    let file = format!(
        r#"{{"info":{{"version":"v4.2"}},"hk4e":[{}]}}"#,
        vec![r#"{"uid":"800000001","list":[]}"#; 1001].join(",")
    );
    let message = import_large(&db, &BannerSet::bundled(), std::io::Cursor::new(file))
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("1,000 accounts") && message.contains("Nothing was changed"),
        "{message}"
    );
}
