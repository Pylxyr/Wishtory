//! On which clock the times of a file are. Many tools write UTC+8 for every account, with the times of the server.

use super::{files::row, *};

/// An account on the American server, five hours behind UTC and thirteen behind Asia.
const UID: &str = "600000009";

/// A file that says its times are on the clock of Asia.
fn on_asias_clock(rows: &[Value]) -> String {
    super::files::file_of("other", UID, &json!(rows))
}

fn saved(db: &Db) -> (Option<i32>, Vec<String>) {
    let pulls = db.pulls_for("hk4e", UID).unwrap();
    (
        db.timezone_of(Game::Hk4e, UID).unwrap(),
        pulls.into_iter().map(|p| p.time).collect(),
    )
}

/// The one thing a file says about its clock.
fn about_the_clock(summary: &ImportSummary) -> Vec<&str> {
    let warnings = summary.warnings.iter().map(String::as_str);
    warnings.filter(|w| w.contains("UTC")).collect()
}

/// The wish of the Raiden Shogun opened at 18:00 on every server that day, and closed on 30 January at 14:59.
const FIRST_EVENING: &str = "2024-01-09 19:00:00";

#[test]
fn a_five_star_shows_on_which_clock_its_banner_was_open() {
    for (tag, made, clock, times) in [
        // On Asia's clock this was the morning before, when nobody could pull her.
        ("servers", FIRST_EVENING, -5, FIRST_EVENING),
        // On the clock of the server her wish was over by then.
        ("asias", "2024-01-31 03:00:00", 8, "2024-01-31 03:00:00"),
    ] {
        let db = temp_db(&format!("clock-of-a-banner-{tag}"));
        // The ids are numbers of the tool.
        let summary = import(&db, &on_asias_clock(&[row("1", "Raiden Shogun", 5, made)])).unwrap();
        assert_eq!(saved(&db), (Some(clock), vec![times.into()]), "{tag}");
        let said = about_the_clock(&summary);
        if clock == 8 {
            assert!(said.is_empty(), "{said:?}");
        } else {
            assert!(said[0].contains("show that they are in UTC-5"), "{said:?}");
        }
    }
}

#[test]
fn a_five_star_every_wish_can_give_shows_no_clock() {
    // Keqing had a wish of her own that opened on 17 February 2021 at 18:00, and is in the pool of a lost 5★ since.
    let db = temp_db("clock-of-a-lost-one");
    let evening = "2021-02-17 19:00:00";
    let summary = import(&db, &on_asias_clock(&[row("1", "Keqing", 5, evening)])).unwrap();
    assert_eq!(saved(&db).0, Some(8));
    assert!(about_the_clock(&summary)[0].contains("nothing in the file shows which"));
}

#[test]
fn an_agent_a_lost_search_can_give_shows_no_clock() {
    // Since 28 July 2026 a lost search of Zenless can give limited agents too. Norma's channel was open the whole day, but
    // on Asia's clock it was the 27th still, when only her channel gave her.
    let uid = "1000000009";
    let file = json!({
        "info": {"export_timestamp": 1, "export_app": "other", "export_app_version": "1", "version": "v4.0"},
        "nap": [{"uid": uid, "timezone": 8, "lang": "en-us", "list": [
            {"id": "1", "gacha_type": "2", "gacha_id": "0", "item_id": "1571", "name": "Norma", "rank_type": "4",
             "time": "2026-07-28 12:00:00", "item_type": "", "count": "1"}
        ]}]
    });
    let summary = import(&temp_db("clock-of-a-search"), &file.to_string()).unwrap();
    assert!(about_the_clock(&summary)[0].contains("nothing in the file shows which"));
}

#[test]
fn what_nothing_shows_about_a_clock_is_said() {
    // A sword of every day, and a time that both clocks can have. Neither the number of a tool nor the item says more.
    let db = temp_db("clock-nobody-knows");
    let file = on_asias_clock(&[
        row("1", "Cool Steel", 3, FIRST_EVENING),
        row("2", "Raiden Shogun", 5, "2024-01-20 12:00:00"),
    ]);
    let summary = import(&db, &file).unwrap();
    assert_eq!(saved(&db).0, Some(8));
    let said = about_the_clock(&summary);
    assert!(
        said.len() == 1
            && said[0].contains("UTC+8, but the server of UID 600000009 is in UTC-5")
            && said[0].contains("13 hours"),
        "{said:?}"
    );
    // A European account whose file is on the clock of its server has nothing to say.
    let europe = file
        .replace(UID, "700000009")
        .replace("\"timezone\":8", "\"timezone\":1");
    let summary = import(&db, &europe).unwrap();
    assert!(
        about_the_clock(&summary).is_empty(),
        "{:?}",
        summary.warnings
    );
}

#[test]
fn a_later_file_with_a_five_star_puts_a_wrong_clock_right() {
    let db = temp_db("clock-put-right");
    let sword = row("1", "Cool Steel", 3, "2024-01-05 03:04:05");
    import(&db, &on_asias_clock(std::slice::from_ref(&sword))).unwrap();
    assert_eq!(saved(&db).0, Some(8));
    // The same tool, a few days later.
    let raiden = row("2", "Raiden Shogun", 5, FIRST_EVENING);
    import(&db, &on_asias_clock(&[sword, raiden])).unwrap();
    let times = ["2024-01-05 03:04:05", FIRST_EVENING].map(str::to_owned);
    assert_eq!(saved(&db), (Some(-5), times.to_vec()));
}

#[test]
fn a_banner_that_was_open_on_the_saved_clock_too_leaves_that_one() {
    // Saved on Asia's clock, and rightly so: her wish was over on the server's by then. A Paimon.moe file made from the
    // same list has the same times.
    let db = temp_db("clock-stays");
    let night = "2024-01-31 03:00:00";
    import(&db, &on_asias_clock(&[row("1", "Raiden Shogun", 5, night)])).unwrap();
    let paimon = json!({"wish-uid": UID, "wish-counter-character-event": {"pulls": [
        {"type": "character", "code": "301", "id": "raiden_shogun", "time": night, "pity": 1},
    ]}});
    for file in [
        paimon.to_string(),
        on_asias_clock(&[row("1", "Raiden Shogun", 5, night)])
            .replace("\"timezone\":8", "\"timezone\":-5"),
    ] {
        assert_eq!(import(&db, &file).unwrap().added, 0);
        assert_eq!(saved(&db), (Some(8), vec![night.into()]));
    }
}

#[test]
fn a_new_item_shows_the_clock_by_its_second_whatever_a_source_calls_it() {
    // Nobody pulls in the same second of another half day. The catalog does not know the hero under either name.
    let db = temp_db("clock-of-a-new-hero");
    let time = "2024-01-05 03:04:05";
    import(&db, &on_asias_clock(&[row("1", "新英雄", 5, time)])).unwrap();
    assert_eq!(saved(&db), (Some(8), vec![time.into()]));
    let paimon = json!({"wish-uid": UID, "wish-counter-character-event": {"pulls": [
        {"type": "character", "code": "301", "id": "brand_new_hero", "time": time, "pity": 1},
    ]}});
    import(&db, &paimon.to_string()).unwrap();
    let (clock, times) = saved(&db);
    assert_eq!(clock, Some(-5));
    assert!(times.iter().all(|at| at == time), "{times:?}");
}

#[test]
fn a_five_star_shows_the_clock_of_every_pull_on_its_banner() {
    // Version 4.5 of Star Rail opened everywhere at once, on 25 August 2026 at 22:00 in America. The first pull was made
    // in that hour, and only the 5★ days later shows whose banner has this number.
    let row = |id: &str, item: &str, name: &str, rank: &str, banner: &str, time: &str| {
        json!({"id": id, "gacha_type": "11", "gacha_id": banner, "item_id": item, "name": name,
            "rank_type": rank, "time": time, "item_type": ""})
    };
    let file = |banner: &str| {
        json!({
            "info": {"export_timestamp": 1, "export_app": "other", "export_app_version": "1", "version": "v4.0"},
            "hkrpg": [{"uid": UID, "timezone": 8, "lang": "en-us", "list": [
                row("1", "20000", "Arrows", "3", banner, "2026-08-25 22:30:00"),
                row("2", "1512", "Robin • Summeretto", "5", "2105", "2026-08-30 12:00:00"),
            ]}]
        })
        .to_string()
    };
    for (tag, banner, clock) in [("same", "2105", -5), ("other", "2106", 8), ("none", "0", 8)] {
        let db = temp_db(&format!("clock-of-a-number-{tag}"));
        import(&db, &file(banner)).unwrap();
        assert_eq!(
            db.timezone_of(Game::Hkrpg, UID).unwrap(),
            Some(clock),
            "{tag}"
        );
    }
}
