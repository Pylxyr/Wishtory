use super::*;

const UID: &str = "800000001";
const SECOND: &str = "2024-01-05 03:04:05";

#[test]
fn neither_reader_repairs_an_unsafe_uid_into_another_account() {
    let rows = json!([{"gacha_type":"301","time":SECOND,"name":"Jean"}]);
    let file = json!({
        "info":{"version":"v4.2","export_app":"Wishtory"},
        "hk4e":[
            {"uid":format!(" {UID}"),"list":rows},
            {"uid":format!("{UID}\n"),"list":rows},
            {"uid":"8000\u{200b}00001","list":rows},
            {"uid":"x".repeat(500),"list":rows},
            {"uid":"old-7","list":rows},
            {"uid":UID,"list":[{"gacha_type":"301","time":SECOND,"name":"Amber"}]}
        ]
    })
    .to_string();
    for indexed in [false, true] {
        let db = temp_db("unsafe-uid");
        let summary = if indexed {
            import_large(&db, &BannerSet::bundled(), std::io::Cursor::new(&file))
        } else {
            import(&db, &file)
        }
        .unwrap();
        assert_eq!(
            (summary.accounts, summary.added, summary.skipped),
            (2, 2, 4)
        );
        assert_eq!(files::names(&db, UID), ["Amber"]);
        assert_eq!(files::names(&db, "old-7"), ["Jean"]);
        assert!(!summary.warnings.join("").contains('\u{200b}'));
    }
}

#[test]
fn bad_fields_do_not_cost_a_pull_or_reach_an_export() {
    let db = temp_db("bad-fields");
    let invalid = json!({"time":SECOND,"gacha_type":"3\u{202e}01","uigf_gacha_type":"301",
        "id":"123\u{2066}","gacha_id":"a\u{0}b","item_id":"900\u{200b}00",
        "name":"Je\u{200d}an","item_type":"Sword\n","rank_type":"3"});
    let long = "刀".repeat(500);
    let long_row = json!({"time":"2024-01-05 03:04:06","gacha_type":"301","name":long,"item_type":long,
        "id":long,"gacha_id":long,"wishtory_item_id":long,"rank_type":3});
    let name = format!("{} می\u{200c}خواهم 👩\u{200d}🚀", "弓".repeat(160));
    let weapon = json!({"gacha_type":"301","time":SECOND,"name":name,"rank_type":3});
    let file = json!({"info":{"version":"v4.2"},"hk4e":[{"uid":UID,"lang":"ja-jp\u{202e}",
        "list":[invalid,long_row,weapon,weapon]}]})
    .to_string();
    let summary = import(&db, &file).unwrap();
    assert_eq!((summary.added, summary.skipped), (4, 0));
    let pulls = db.pulls_for("hk4e", UID).unwrap();
    assert_eq!(pulls.len(), 4);
    assert!(pulls.iter().all(|p| p.item_id.is_empty()
        && p.item_type.is_empty()
        && p.gacha_type == "301"
        && p.gacha_id.is_empty()
        && p.lang.is_empty()));
    assert_eq!(pulls.iter().filter(|p| p.name == name).count(), 2);
    assert_eq!(pulls.iter().filter(|p| p.name.is_empty()).count(), 2);
    let copy = exported(&db, ExportFormat::Uigf4, Game::Hk4e, UID);
    let out = &copy["hk4e"][0]["list"];
    assert_eq!(out.as_array().unwrap().len(), 4);
    assert!(!out.to_string().contains(&long));
    assert_eq!(import(&db, &file).unwrap().added, 0);
}

#[test]
fn only_a_version_number_can_reach_the_import_log() {
    let db = temp_db("bad-versions");
    let list = json!([{"gacha_type":"301","time":SECOND,"name":"Jean"}]);
    let bad = format!("v4.2\n\u{202e}{}", "secret".repeat(100));
    let v4 = json!({"info":{"version":bad},"hk4e":[{"uid":UID,"list":list}]}).to_string();
    let result = import_large(&db, &BannerSet::bundled(), std::io::Cursor::new(v4)).unwrap();
    assert_eq!(result.format, "UIGF v4");
    for (field, format) in [("uigf_version", "UIGF"), ("srgf_version", "SRGF")] {
        let file = json!({"info":{field:"v1.0 private","uid":UID},"list":list}).to_string();
        assert_eq!(import(&db, &file).unwrap().format, format);
    }
}

#[test]
fn paimon_names_only_three_unknowns_and_keeps_the_repeated_one() {
    let db = temp_db("three-unknowns");
    let mut rows: Vec<_> = (0..15)
        .map(|n| json!({"id":format!("new_{n}"),"time":format!("2024-01-05 03:04:{n:02}")}))
        .collect();
    // Nine different items and a second copy of the last one in a full ten-pull.
    for row in &mut rows[6..] {
        row["time"] = "2024-01-05 03:04:06".into();
    }
    rows.push(rows[14].clone());
    let file = json!({"wish-uid":UID,"wish-counter-standard":{"pulls":rows}});
    let result = import(&db, &file.to_string()).unwrap();
    assert_eq!((result.added, result.skipped), (16, 0));
    assert_eq!(
        files::names(&db, UID)
            .iter()
            .filter(|name| *name == "New 14")
            .count(),
        2
    );
    assert!(result.warnings[0].contains("New 0, New 1, New 2 and 12 more"));
}

#[test]
fn bad_paimon_keys_still_have_a_time_and_a_wish() {
    let db = temp_db("bad-keys");
    let file = json!({"wish-uid":UID,"wish-counter-standard":{"pulls":[
        {"id":"je\u{202e}an","type":"x\n","time":SECOND},
        {"id":"x".repeat(500),"time":"2024-01-05 03:04:06"}
    ]},"accounts":"main,a\u{202e}","a\u{202e}-wish-uid":format!("{UID}\t"),
        "a\u{202e}-wish-counter-standard":{"pulls":[{"id":"jean","time":SECOND}]}
    });
    let result = import(&db, &file.to_string()).unwrap();
    assert_eq!((result.added, result.skipped), (2, 1));
    assert_eq!(db.pulls_for("hk4e", UID).unwrap().len(), 2);
    assert!(
        result
            .warnings
            .iter()
            .all(|s| !s.contains('\u{202e}') && s.len() < 400)
    );
    assert!(
        db.pulls_for("hk4e", UID)
            .unwrap()
            .iter()
            .all(|p| p.item_id.is_empty() && p.name.is_empty() && p.item_type.is_empty())
    );
}
