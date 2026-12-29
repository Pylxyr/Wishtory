use super::*;
use crate::{catalog::BannerSet, rules::RuleSet};

fn event(id: &str, game: &str, pool: &str, window: (&str, &str), featured: &[&str]) -> BannerEntry {
    BannerEntry {
        id: id.into(),
        game: game.into(),
        pool: pool.into(),
        name: id.into(),
        gacha_ids: vec![],
        start: window.0.into(),
        end: window.1.into(),
        featured_5: featured.iter().map(ToString::to_string).collect(),
        featured_4: vec![],
    }
}

fn moment<'a>(pool: Pool, time: &str, item_id: &'a str) -> Moment<'a> {
    Moment {
        pool,
        at: clock::parse(time),
        gacha_id: "",
        item_id,
    }
}

fn id_of(found: Option<&BannerEntry>) -> Option<&str> {
    found.map(|b| b.id.as_str())
}

#[test]
fn overlapping_and_long_windows_are_found_by_the_index() {
    // A long window that started early and still runs, with shorter ones inside and after it.
    let list = [
        event(
            "long",
            "hk4e",
            "character",
            ("2024-01-01 00:00:00", "2024-12-31 23:59:59"),
            &["a"],
        ),
        event(
            "early",
            "hk4e",
            "character",
            ("2024-01-05 00:00:00", "2024-01-10 23:59:59"),
            &["b"],
        ),
        event(
            "later",
            "hk4e",
            "character",
            ("2024-03-01 00:00:00", "2024-03-20 23:59:59"),
            &["c"],
        ),
        event(
            "other",
            "hk4e",
            "weapon",
            ("2024-01-01 00:00:00", "2024-12-31 23:59:59"),
            &["w"],
        ),
    ];
    let index = BannerIndex::new(&list, Game::Hk4e, 8);
    let id = |time: &str, item: &str| id_of(index.place(moment(Pool::Character, time, item)));
    // Only the long window runs in February, so it is the one banner.
    assert_eq!(id("2024-02-10 12:00:00", "z"), Some("long"));
    // Two windows run in early January; the featured 5★ tells them apart, anything else cannot.
    assert_eq!(id("2024-01-07 12:00:00", "b"), Some("early"));
    assert_eq!(id("2024-01-07 12:00:00", "z"), None);
    // The long window is still found after the later ones have started and ended.
    assert_eq!(id("2024-06-01 00:00:00", "z"), Some("long"));
    assert_eq!(id("2025-01-01 00:00:00", "z"), None);
    assert_eq!(id("2023-12-31 23:59:59", "z"), None);
}

#[test]
fn a_banner_is_found_by_the_servers_clock() {
    let list = [
        event(
            "a",
            "hk4e",
            "character",
            ("2026-01-01 18:00:00", "2026-01-21 17:59:59"),
            &["1"],
        ),
        event(
            "b",
            "hk4e",
            "character",
            ("2026-01-21 18:00:00", "2026-02-10 17:59:59"),
            &["2"],
        ),
        event(
            "w",
            "hk4e",
            "weapon",
            ("2026-01-01 18:00:00", "2026-02-10 17:59:59"),
            &["3"],
        ),
    ];
    for zone in [8, 1, -5] {
        let index = BannerIndex::new(&list, Game::Hk4e, zone);
        let id = |pool, time: &str| id_of(index.place(moment(pool, time, "x")));
        assert_eq!(id(Pool::Character, "2026-01-21 17:59:59"), Some("a"));
        assert_eq!(id(Pool::Character, "2026-01-21 18:00:00"), Some("b"));
        assert_eq!(id(Pool::Character, "2025-12-31 23:59:59"), None);
        assert_eq!(id(Pool::Character, "2026-02-10 18:00:00"), None);
        // The weapon banner is a separate pool, and standard / chronicled pulls have no event.
        assert_eq!(id(Pool::Weapon, "2026-01-05 12:00:00"), Some("w"));
        assert_eq!(id(Pool::Standard, "2026-01-05 12:00:00"), None);
        assert_eq!(id(Pool::Chronicled, "2026-01-05 12:00:00"), None);
        assert_eq!(id(Pool::Character, "not a time"), None);
    }
}

#[test]
fn a_star_rail_version_opens_everywhere_at_the_same_moment() {
    // 11:00 in Asia is 22:00 the evening before in America, and 04:00 in Europe. The second banner of a version
    // opens at the same hour of every server.
    let list = [
        event(
            "first",
            "hkrpg",
            "character",
            ("2030-01-10 11:00:00", "2030-01-30 11:59:59"),
            &["1003"],
        ),
        event(
            "second",
            "hkrpg",
            "character",
            ("2030-01-30 12:00:00", "2030-02-19 10:59:59"),
            &["1101"],
        ),
    ];
    for (zone, before, opens, ends) in [
        (
            8,
            "2030-01-10 10:59:59",
            "2030-01-10 11:00:00",
            "2030-02-19 10:59:59",
        ),
        (
            1,
            "2030-01-10 03:59:59",
            "2030-01-10 04:00:00",
            "2030-02-19 03:59:59",
        ),
        (
            -5,
            "2030-01-09 21:59:59",
            "2030-01-09 22:00:00",
            "2030-02-18 21:59:59",
        ),
    ] {
        let index = BannerIndex::new(&list, Game::Hkrpg, zone);
        let id = |time: &str| id_of(index.place(moment(Pool::Character, time, "x")));
        assert_eq!(id(before), None, "{zone}");
        assert_eq!(id(opens), Some("first"), "{zone}");
        assert_eq!(id("2030-01-30 11:59:59"), Some("first"), "{zone}");
        assert_eq!(id("2030-01-30 12:00:00"), Some("second"), "{zone}");
        assert_eq!(id(ends), Some("second"), "{zone}");
        // And it is over everywhere one second later.
        let after = clock::format(clock::parse(ends).unwrap() + 1);
        assert_eq!(id(&after), None, "{zone}");
        let rules = RuleSet::bundled();
        let judge = Judge::new(rules.game(Game::Hkrpg), &index, zone);
        // Himeko is in the permanent pool, but she is what this banner is about.
        let himeko = moment(Pool::Character, opens, "1003");
        assert_eq!(
            judge
                .verdict(himeko, "Himeko", index.place(himeko), None)
                .is_lost(),
            Some(false),
            "{zone}"
        );
        let earlier = moment(Pool::Character, before, "1003");
        assert_eq!(
            judge
                .verdict(earlier, "Himeko", index.place(earlier), None)
                .is_lost(),
            Some(true),
            "{zone}"
        );
    }
}

#[test]
fn a_banner_is_over_in_america_when_the_next_version_opens_there() {
    // Phase II of 4.5 ends at 03:59:59 on 28 September of every server's own clock. Version 4.6 opens at 11:00 of that
    // day in Asia, which is 22:00 the evening before in America and 04:00 in Europe.
    let set = BannerSet::bundled();
    let end = |zone: i32, id: &str| {
        let list = crate::contract::BannerList::new(&set, Game::Hkrpg, zone).banners;
        let found = list.into_iter().find(|b| b.id == id).unwrap();
        found.end
    };
    let old = "hkrpg-character-version-4-5-phase-ii";
    for (zone, expected) in [
        (8, "2026-09-27T19:59:59Z"),
        (1, "2026-09-28T02:59:59Z"),
        (-5, "2026-09-28T02:59:59Z"),
    ] {
        assert_eq!(end(zone, old).as_deref(), Some(expected), "{zone}");
    }
    let index = BannerIndex::new(&set.banners, Game::Hkrpg, -5);
    let ids = |time: &str| -> Vec<&str> {
        let live = index.live(Pool::Character, clock::parse(time));
        live.iter().map(|b| b.id.as_str()).collect()
    };
    assert_eq!(ids("2026-09-27 21:59:59"), [old]);
    assert!(!ids("2026-09-27 22:00:00").contains(&old));
    assert_eq!(ids("2026-09-27 22:00:00").len(), 2);
    // The collaborations go on through every version.
    assert_eq!(end(-5, "hkrpg-collab-version-4-4"), None);
    let collabs = index.live(Pool::Collab, clock::parse("2026-10-10 12:00:00"));
    assert_eq!(collabs.len(), 2);
}

#[test]
fn a_banner_that_comes_with_a_version_is_shown_from_the_moment_the_version_opens() {
    let set = BannerSet::bundled();
    // Everywhere at 11:00 in UTC+8. The list has 15:00 of the day before, where the last phase ends.
    for (game, id, opens) in [
        (
            Game::Hk4e,
            "hk4e-character-2026-12-16",
            "2026-12-16T03:00:00Z",
        ),
        (
            Game::Nap,
            "nap-character-2026-12-02",
            "2026-12-02T03:00:00Z",
        ),
    ] {
        for zone in [8, 1, -5] {
            let list = crate::contract::BannerList::new(&set, game, zone).banners;
            let found = list.into_iter().find(|b| b.id == id).unwrap();
            assert_eq!(found.start, opens, "{id} {zone}");
        }
    }
    // The second phase begins on every server's own clock.
    let list = crate::contract::BannerList::new(&set, Game::Hk4e, 8).banners;
    let second = list.iter().find(|b| b.id == "hk4e-character-2026-04-28");
    assert_eq!(second.unwrap().start, "2026-04-28T10:00:00Z");
    // No pull is looked up in another way for it, and no clock is chosen in another way.
    let index = BannerIndex::new(&set.banners, Game::Hk4e, 8);
    let rules = RuleSet::bundled();
    let judge = Judge::new(rules.game(Game::Hk4e), &index, 8);
    let banner = set
        .banners
        .iter()
        .find(|b| b.id == "hk4e-character-2026-12-16");
    let limited = &banner.unwrap().featured_5[0];
    let pull = moment(Pool::Character, "2026-12-15 15:00:00", limited);
    assert_eq!(index.place(pull).map(|b| &b.id), banner.map(|b| &b.id));
    assert_eq!(judge.in_their_time([(pull, "")].into_iter()), 1);
}

/// Zenless 3.4 runs three Exclusive Channels at once from 2027-01-01 (Sunbringer and Robin until
/// 01-12, Alice until 01-12, Kafka until 01-21), the same for the W-Engine channels. The real list
/// must tell them apart by featured 5-star, and leave the rest alone while they overlap.
#[test]
fn zenless_3_4_overlapping_channels_resolve_in_the_bundled_list() {
    let list = BannerSet::bundled().banners;
    let index = BannerIndex::new(&list, Game::Nap, 8);
    let id = |pool, item: &str, time: &str| {
        index
            .place(moment(pool, time, item))
            .map_or_default(|b| b.id.clone())
    };
    let during = "2027-01-05 12:00:00";
    for (pool, item, time, expected) in [
        (Pool::Character, "1601", during, "nap-character-2026-12-02"),
        (Pool::Character, "1651", during, "nap-character-2027-01-01"),
        (
            Pool::Character,
            "1401",
            during,
            "nap-character-2027-01-01-alice",
        ),
        (Pool::Weapon, "14165", during, "nap-weapon-2027-01-01"),
        (
            Pool::Weapon,
            "14140",
            during,
            "nap-weapon-2027-01-01-practiced-perfection",
        ),
        // A pull of anything else cannot be told apart while three channels are open.
        (Pool::Character, "x", during, ""),
        (Pool::Weapon, "x", during, ""),
        // Before Kafka's channel opens, and after the others close, only one is open.
        (
            Pool::Character,
            "x",
            "2026-12-20 12:00:00",
            "nap-character-2026-12-02",
        ),
        (
            Pool::Character,
            "x",
            "2027-01-15 12:00:00",
            "nap-character-2027-01-01",
        ),
        (
            Pool::Weapon,
            "x",
            "2027-01-15 12:00:00",
            "nap-weapon-2027-01-01",
        ),
        // The windows end where the game says: 14:59 server time on 01-12 and 01-21.
        (
            Pool::Character,
            "1401",
            "2027-01-12 14:59:59",
            "nap-character-2027-01-01-alice",
        ),
        // One second later only Kafka's channel is left open, so a pull belongs to it.
        (
            Pool::Character,
            "1401",
            "2027-01-12 15:00:00",
            "nap-character-2027-01-01",
        ),
        (
            Pool::Character,
            "1651",
            "2027-01-21 14:59:59",
            "nap-character-2027-01-01",
        ),
        (Pool::Character, "1651", "2027-01-21 15:00:00", ""),
    ] {
        assert_eq!(id(pool, item, time), expected, "{item} {time}");
    }
}

#[test]
fn the_collaborations_of_star_rail_go_on_side_by_side() {
    let list = BannerSet::bundled().banners;
    let index = BannerIndex::new(&list, Game::Hkrpg, 8);
    let id = |item: &str, time: &str| id_of(index.place(moment(Pool::Collab, time, item)));
    let (first, second) = ("hkrpg-collab-version-3-4", "hkrpg-collab-version-4-4");
    assert_eq!(id("1014", "2025-07-11 11:59:59"), None);
    // Whatever is pulled while only the first one runs is from it.
    assert_eq!(id("x", "2025-07-11 12:00:00"), Some(first));
    assert_eq!(id("x", "2026-07-24 11:59:59"), Some(first));
    for time in ["2026-08-01 12:00:00", "2027-08-01 12:00:00"] {
        assert_eq!(id("1015", time), Some(first));
        assert_eq!(id("1508", time), Some(second));
        assert_eq!(id("x", time), None);
        assert!(featured(Game::Hkrpg, 8, Pool::Collab, "1014", time));
        assert!(lost(Game::Hkrpg, 8, Pool::Collab, "1003", time));
    }
}

fn two_at_once() -> [BannerEntry; 2] {
    let window = ("2026-01-01 12:00:00", "2026-01-21 11:59:59");
    [
        event("one", "nap", "character", window, &["10"]),
        event("two", "nap", "character", window, &["20"]),
    ]
}

fn with_gacha_id<'a>(item_id: &'a str, gacha_id: &'a str) -> Moment<'a> {
    Moment {
        gacha_id,
        ..moment(Pool::Character, "2026-01-05 12:00:00", item_id)
    }
}

#[test]
fn concurrent_banners_need_a_gacha_id_or_a_featured_five_star() {
    let mut list = two_at_once();
    list[0].gacha_ids = vec!["2001".into()];
    list[1].gacha_ids = vec!["2002".into()];
    let index = BannerIndex::new(&list, Game::Nap, 8);
    let id = |item: &str, gacha_id: &str| {
        index
            .place(with_gacha_id(item, gacha_id))
            .map(|b| b.id.clone())
    };
    // The pull's own gacha_id decides, even when no featured item is involved.
    assert_eq!(id("x", "2002").as_deref(), Some("two"));
    // Without a gacha_id the two windows overlap: only a featured 5-star can tell them apart.
    assert_eq!(id("x", ""), None);
    assert_eq!(id("10", "").as_deref(), Some("one"));
    assert_eq!(id("20", "").as_deref(), Some("two"));
    // A gacha_id that no listed banner knows falls back to the time window.
    assert_eq!(id("20", "9999").as_deref(), Some("two"));
}

#[test]
fn a_known_five_star_places_every_pull_sharing_its_gacha_id() {
    let list = two_at_once();
    let index = BannerIndex::new(&list, Game::Nap, 8);
    let ids = |pulls: &[(&str, &str)]| -> Vec<Option<String>> {
        index
            .place_all(pulls.iter().map(|(item, id)| Some(with_gacha_id(item, id))))
            .iter()
            .map(|b| b.map(|b| b.id.clone()))
            .collect()
    };
    let found = ids(&[
        ("x", "2001"),
        ("x", "2002"),
        ("x", "3000"),
        ("10", "2001"),
        ("20", "2002"),
    ]);
    let expected = [Some("one"), Some("two"), None, Some("one"), Some("two")];
    assert_eq!(found, expected.map(|e| e.map(String::from)));
    // One gacha_id claimed by two different banners teaches nothing.
    assert_eq!(
        ids(&[("10", "2001"), ("20", "2001"), ("x", "2001")])[2],
        None
    );
    // Zenless records carry "0", which is not an id at all.
    assert_eq!(
        ids(&[("x", "0"), ("10", "0"), ("x", "0")]),
        [None, Some("one".into()), None]
    );
}

#[test]
fn rerun_channel_pulls_find_their_own_banner_entries() {
    let window = ("2026-08-19 12:00:00", "2026-09-08 14:59:59");
    let list = [
        event("nap-character-a", "nap", "character", window, &["1591"]),
        event(
            "nap-character-2026-08-19-rescreening",
            "nap",
            "character",
            window,
            &["1481"],
        ),
        event(
            "nap-weapon-2026-08-19-reverberation",
            "nap",
            "weapon",
            window,
            &["14148"],
        ),
    ];
    let index = BannerIndex::new(&list, Game::Nap, 8);
    let id = |pool| id_of(index.place(moment(pool, "2026-08-20 12:00:00", "x")));
    // Two character entries are live, yet each channel finds exactly its own.
    assert_eq!(id(Pool::Character), Some("nap-character-a"));
    assert_eq!(
        id(Pool::Rescreening),
        Some("nap-character-2026-08-19-rescreening")
    );
    assert_eq!(
        id(Pool::Reverberation),
        Some("nap-weapon-2026-08-19-reverberation")
    );
    // The ordinary W-Engine channel has no entry of its own here and must not take the
    // Reverberation one.
    assert_eq!(id(Pool::Weapon), None);
}

/// `cargo test -p wishtory-core --release -- --ignored placing_twenty`: 20,000 pulls against 300 rows.
#[test]
#[ignore = "timing check, run by hand"]
fn placing_twenty_thousand_pulls_is_fast() {
    let list: Vec<BannerEntry> = (0..300)
        .map(|i| {
            let day = format!(
                "{}-{:02}-{:02}",
                2020 + i / 336,
                i / 28 % 12 + 1,
                i % 28 + 1
            );
            let window = (format!("{day} 00:00:00"), format!("{day} 23:59:59"));
            event(
                &format!("e{i}"),
                "hk4e",
                "character",
                (&window.0, &window.1),
                &["x"],
            )
        })
        .collect();
    let pulls: Vec<Option<Moment<'_>>> = (0..20_000)
        .map(|i| {
            let time = format!(
                "{}-{:02}-{:02} 12:00:00",
                2020 + i % 3,
                i % 12 + 1,
                i % 28 + 1
            );
            Some(moment(Pool::Character, &time, "n"))
        })
        .collect();
    let started = std::time::Instant::now();
    let placed = BannerIndex::new(&list, Game::Hk4e, 8).place_all(pulls.iter().copied());
    let took = started.elapsed();
    println!(
        "placed {} of {} in {took:?}",
        placed.iter().flatten().count(),
        pulls.len()
    );
    assert!(took < std::time::Duration::from_millis(250), "{took:?}");
}

// ---- Lost or not ----

impl Verdict {
    fn is_lost(self) -> Option<bool> {
        match self {
            Self::Lost | Self::LooksLost => Some(true),
            Self::Featured => Some(false),
            Self::Either | Self::Unknown => None,
        }
    }
}

/// What the bundled rules and banner list say of this 5★.
fn judged(game: Game, zone: i32, pool: Pool, item_id: &str, time: &str) -> Verdict {
    let list = BannerSet::bundled().banners;
    let rules = RuleSet::bundled();
    let index = BannerIndex::new(&list, game, zone);
    let pull = moment(pool, time, item_id);
    Judge::new(rules.game(game), &index, zone).verdict(pull, "", index.place(pull), None)
}

/// Whether they call it a loss.
fn verdict(game: Game, zone: i32, pool: Pool, item_id: &str, time: &str) -> Option<bool> {
    judged(game, zone, pool, item_id, time).is_lost()
}

fn lost(game: Game, zone: i32, pool: Pool, item_id: &str, time: &str) -> bool {
    verdict(game, zone, pool, item_id, time) == Some(true)
}

fn featured(game: Game, zone: i32, pool: Pool, item_id: &str, time: &str) -> bool {
    verdict(game, zone, pool, item_id, time) == Some(false)
}

#[test]
fn items_that_joined_the_permanent_pool_later_are_losses_from_then_on() {
    // Seele, Blade and Fu Xuan joined Star Rail's pool in 2025, Yunli, Argenti and Silver Wolf in 2026.
    for item in ["1102", "1205", "1208", "1221", "1302", "1006"] {
        assert!(
            lost(Game::Hkrpg, 8, Pool::Character, item, "2026-12-05 12:00:00"),
            "{item}"
        );
        assert!(
            featured(Game::Hkrpg, 8, Pool::Character, item, "2025-04-01 12:00:00"),
            "{item} was limited"
        );
    }
    assert!(lost(
        Game::Hkrpg,
        8,
        Pool::Character,
        "1102",
        "2025-06-01 12:00:00"
    ));
    assert!(featured(
        Game::Hkrpg,
        8,
        Pool::Character,
        "1221",
        "2025-06-01 12:00:00"
    ));
}

#[test]
fn a_light_cone_that_may_have_joined_the_permanent_pool_is_left_open() {
    // Seele and two others joined in version 3.2, Yunli and two others in 4.2. Nobody says whether their Light Cones
    // did too, so one of them can be a loss. The list knows one Light Cone phase before version 4.7, that of July 2025.
    let of = |zone, item, time| verdict(Game::Hkrpg, zone, Pool::Weapon, item, time);
    for item in ["23001", "23009", "23011"] {
        assert_eq!(of(8, item, "2025-04-08 12:00:00"), Some(false), "{item}");
        assert_eq!(of(8, item, "2025-04-09 12:00:00"), None, "{item}");
    }
    for item in ["23030", "23018", "23007"] {
        assert_eq!(of(8, item, "2026-04-21 12:00:00"), Some(false), "{item}");
        assert_eq!(of(8, item, "2026-04-22 12:00:00"), None, "{item}");
    }
    // The version opened at 22:00 the evening before in America.
    assert_eq!(of(-5, "23001", "2025-04-08 21:59:59"), Some(false));
    assert_eq!(of(-5, "23001", "2025-04-08 22:00:00"), None);
    // Every other limited one was the featured one, and a banner that features one of these says so.
    assert_eq!(of(8, "23024", "2026-05-01 12:00:00"), Some(false));
    let window = ("2026-05-01 12:00:00", "2026-05-20 11:59:59");
    let list = [event("w", "hkrpg", "weapon", window, &["23001"])];
    let index = BannerIndex::new(&list, Game::Hkrpg, 8);
    let pull = moment(Pool::Weapon, "2026-05-02 12:00:00", "23001");
    let rules = RuleSet::bundled();
    let judge = Judge::new(rules.game(Game::Hkrpg), &index, 8);
    assert_eq!(
        judge.verdict(pull, "", index.place(pull), None).is_lost(),
        Some(false)
    );
}

#[test]
fn blade_can_be_won_or_lost_while_his_warp_is_open_beside_two_others() {
    // From 23 July to 12 August 2025 the server had a warp for each of Firefly, Jingliu and Blade, and one for each of
    // their Light Cones. Blade was in the permanent pool since April, so theirs could give him too. Right before and after
    // it the list has no warp.
    let of = |pool, item, time: &str| judged(Game::Hkrpg, 8, pool, item, &format!("2025-{time}"));
    let character = |item, time| of(Pool::Character, item, time);
    let cone = |item, time| of(Pool::Weapon, item, time);
    for item in ["1310", "1212"] {
        assert_eq!(character(item, "07-25 12:00:00"), Verdict::Featured);
    }
    assert_eq!(character("1003", "07-25 12:00:00"), Verdict::Lost);
    assert_eq!(character("1205", "07-23 11:59:59"), Verdict::LooksLost);
    assert_eq!(character("1205", "07-23 12:00:00"), Verdict::Either);
    assert_eq!(character("1205", "08-12 15:00:00"), Verdict::Either);
    assert_eq!(character("1205", "08-12 15:00:01"), Verdict::LooksLost);
    // Nobody says whether his Light Cone joined as well.
    for item in ["23014", "23025"] {
        assert_eq!(cone(item, "07-25 12:00:00"), Verdict::Featured);
    }
    assert_eq!(cone("23009", "07-23 11:59:59"), Verdict::Unknown);
    assert_eq!(cone("23009", "07-25 12:00:00"), Verdict::Either);
}

#[test]
fn permanent_items_pulled_while_featured_are_not_losses() {
    // Skyward Atlas (14501) was a rate-up weapon in version 1.2 (2020-12-23 to 2021-01-12).
    assert!(featured(
        Game::Hk4e,
        8,
        Pool::Weapon,
        "14501",
        "2021-01-05 12:00:00"
    ));
    assert!(lost(
        Game::Hk4e,
        8,
        Pool::Weapon,
        "14501",
        "2024-01-05 12:00:00"
    ));
    // Tighnari (10000069) headlined the 3.0 banner (2022-08-24 to 2022-09-09), before he
    // joined the permanent pool.
    assert!(featured(
        Game::Hk4e,
        8,
        Pool::Character,
        "10000069",
        "2022-09-01 12:00:00"
    ));
    assert!(lost(
        Game::Hk4e,
        8,
        Pool::Character,
        "10000069",
        "2024-01-01 12:00:00"
    ));
}

#[test]
fn a_banner_that_opens_with_a_version_is_open_the_evening_before_in_america() {
    // Version 3.0 opened at 11:00 in Asia on 2022-08-24. The rules only name the day, so without a banner list
    // the hour has to come from the server's time zone.
    let rules = RuleSet::bundled();
    let tighnari = |zone, time: &str| {
        let index = BannerIndex::new(&[], Game::Hk4e, zone);
        Judge::new(rules.game(Game::Hk4e), &index, zone)
            .verdict(moment(Pool::Character, time, "10000069"), "", None, None)
            .is_lost()
    };
    assert_eq!(tighnari(-5, "2022-08-23 22:30:00"), Some(false));
    assert_eq!(tighnari(-5, "2022-08-23 21:30:00"), Some(true));
    assert_eq!(tighnari(8, "2022-08-23 22:30:00"), Some(true));
    assert_eq!(tighnari(8, "2022-08-24 11:00:00"), Some(false));
    // The published list, which knows the hours, says the same about that evening.
    assert!(featured(
        Game::Hk4e,
        -5,
        Pool::Character,
        "10000069",
        "2022-08-23 22:30:00"
    ));
}

#[test]
fn the_hour_a_banner_closed_counts_not_only_the_day() {
    // Primordial Jade Winged-Spear was featured until 2022-01-25 17:59:59.
    let spear = |time: &str| verdict(Game::Hk4e, 8, Pool::Weapon, "13505", time);
    assert_eq!(spear("2022-01-25 17:00:00"), Some(false));
    assert_eq!(spear("2022-01-25 20:00:00"), Some(true));
}

#[test]
fn a_rescreening_agent_is_not_featured_on_the_exclusive_channel() {
    // An agent that Custom Search offers and no live Exclusive Channel features is a lost 50/50. The agents of the
    // Rescreening channel running at the same time are no exception. Of any other agent nobody knows how that can be.
    let window = ("2026-08-19 12:00:00", "2026-09-08 14:59:59");
    let list = [
        event("nap-character-a", "nap", "character", window, &["1591"]),
        event(
            "nap-character-2026-08-19-rescreening",
            "nap",
            "character",
            window,
            &["1241", "1411"],
        ),
    ];
    let rules = RuleSet::bundled();
    let index = BannerIndex::new(&list, Game::Nap, 8);
    let judge = Judge::new(rules.game(Game::Nap), &index, 8);
    let is_lost = |item: &str| {
        let pull = moment(Pool::Character, "2026-08-20 12:00:00", item);
        judge.verdict(pull, "", index.place(pull), None).is_lost()
    };
    assert_eq!(is_lost("1241"), Some(true));
    assert_eq!(is_lost("1591"), Some(false));
    assert_eq!(is_lost("1411"), None);
}

#[test]
fn a_five_star_that_fits_neither_its_banner_nor_the_loss_pool_is_left_open() {
    let window = ("2026-08-19 12:00:00", "2026-09-08 14:59:59");
    let list = [
        event("a", "hk4e", "character", window, &["10000022"]),
        event("b", "nap", "weapon", window, &["14148"]),
    ];
    let rules = RuleSet::bundled();
    let found = |game: Game, pool, item: &str, name: &str, time: &str| {
        let index = BannerIndex::new(&list, game, 8);
        let pull = moment(pool, time, item);
        Judge::new(rules.game(game), &index, 8)
            .verdict(pull, name, index.place(pull), None)
            .is_lost()
    };
    let (during, before) = ("2026-08-20 12:00:00", "2026-08-01 12:00:00");
    let of_genshin = |item, name, time| found(Game::Hk4e, Pool::Character, item, name, time);
    // The banner is Venti's. Diluc is a loss there, and Hu Tao cannot come from it.
    assert_eq!(of_genshin("10000022", "Venti", during), Some(false));
    assert_eq!(of_genshin("10000016", "Diluc", during), Some(true));
    assert_eq!(of_genshin("10000046", "Hu Tao", during), None);
    // Without a banner in the list she can only be the featured one, because no lost wish gives her.
    assert_eq!(of_genshin("10000046", "Hu Tao", before), Some(false));
    // Someone the catalog does not know may be anything.
    assert_eq!(of_genshin("", "Somebody New", during), None);
    assert_eq!(of_genshin("", "Somebody New", before), None);
    // With Custom Search a limited agent can be a loss, so it takes the agent banner to tell.
    let of_zenless = |pool, item, time| found(Game::Nap, pool, item, "", time);
    assert_eq!(of_zenless(Pool::Character, "1191", during), None);
    assert_eq!(
        of_zenless(Pool::Character, "1191", "2026-07-01 12:00:00"),
        Some(false)
    );
    assert_eq!(of_zenless(Pool::Weapon, "14124", during), None);
    assert_eq!(of_zenless(Pool::Weapon, "14148", during), Some(false));
    assert_eq!(of_zenless(Pool::Weapon, "14119", during), None);
}

#[test]
fn the_first_banners_are_open_from_the_first_minute_of_the_game() {
    // The list starts them in the evening, but people pulled as soon as the servers were up. In America that was
    // still the evening of the day before.
    let list = BannerSet::bundled().banners;
    for (game, zone, time, item, expected) in [
        (
            Game::Hk4e,
            8,
            "2020-09-28 12:00:00",
            "10000022",
            "Ballad in Goblets",
        ),
        (
            Game::Hk4e,
            1,
            "2020-09-28 04:30:00",
            "10000022",
            "Ballad in Goblets",
        ),
        (
            Game::Hk4e,
            -5,
            "2020-09-27 22:30:00",
            "10000022",
            "Ballad in Goblets",
        ),
        (
            Game::Nap,
            8,
            "2024-07-04 10:30:00",
            "1191",
            "Mellow Waveride",
        ),
        (
            Game::Nap,
            -5,
            "2024-07-03 22:30:00",
            "1191",
            "Mellow Waveride",
        ),
    ] {
        let index = BannerIndex::new(&list, game, zone);
        let found = index.place(moment(Pool::Character, time, item));
        assert_eq!(
            found.map(|b| b.name.as_str()),
            Some(expected),
            "{game:?} {zone}"
        );
        // A 3★ of that hour belongs to it as well.
        assert!(index.place(moment(Pool::Character, time, "x")).is_some());
        assert!(
            index
                .place(moment(Pool::Character, "2020-09-26 12:00:00", "x"))
                .is_none()
        );
    }
    // Every later banner opens when the list says.
    let index = BannerIndex::new(&list, Game::Hk4e, 8);
    let second = |time| id_of(index.place(moment(Pool::Character, time, "x")));
    assert_eq!(second("2020-10-20 17:59:59"), second("2020-09-28 12:00:00"));
    assert_ne!(second("2020-10-20 18:00:00"), second("2020-09-28 12:00:00"));
}
