use super::*;
use crate::{catalog::Catalog, models::Pull};
use std::{path::PathBuf, sync::Arc};

/// Removed when it is dropped.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch(tag: &str) -> Folder {
    let dir = std::env::temp_dir().join(format!("wishtory-impact-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Folder(dir)
}

fn pull(id: u32, gacha_type: &str, rank: u8, item: &str, time: &str) -> Pull {
    Pull {
        id: id.to_string(),
        game: "hk4e".into(),
        uid: "1".into(),
        gacha_type: gacha_type.into(),
        gacha_id: String::new(),
        item_id: item.into(),
        name: format!("name-{item}"),
        item_type: "Character".into(),
        rank_type: rank,
        time: time.into(),
        lang: "en".into(),
        count: 1,
    }
}

fn banner_set(version: u64, json: &str) -> BannerSet {
    let text = format!(
        r#"{{"schema_version":1,"banners_version":{version},"generated_at":"2026-01-01T00:00:00Z","banners":[{json}]}}"#
    );
    BannerSet::parse_and_validate(text.as_bytes()).unwrap()
}

fn event(id: &str, start: &str, end: &str, featured: &str) -> String {
    format!(
        r#"{{"id":"{id}","game":"hk4e","pool":"character","name":"Event {id}","start":"{start}","end":"{end}","featured_5":["{featured}"]}}"#
    )
}

struct Rig {
    db: Db,
    /// Behind the database, so that it goes when nothing in it is open any more.
    _dir: Folder,
    names: Names,
    rules: RuleSet,
}

impl Rig {
    #[allow(
        clippy::needless_pass_by_value,
        reason = "a test helper that callers build values for"
    )]
    fn new(tag: &str, pulls: Vec<Pull>) -> Rig {
        let dir = scratch(tag);
        let db = Db::open(&dir.0.join("wishtory.db")).unwrap();
        db.merge("hk4e", "1", 8, &pulls).unwrap();
        Rig {
            db,
            _dir: dir,
            names: Names::new(Arc::new(Catalog::bundled())),
            rules: RuleSet::bundled(),
        }
    }

    fn data<'a>(&'a self, version: u64, banners: &'a BannerSet) -> Data<'a> {
        Data {
            version,
            names: &self.names,
            banners,
            rules: &self.rules,
        }
    }

    fn impact(&self, now: &BannerSet, next: &BannerSet) -> Impact {
        self.impact_with(self.data(1, now), self.data(2, next), MAX_LISTED)
    }

    fn impact_with(&self, now: Data<'_>, next: Data<'_>, cap: usize) -> Impact {
        compute(&self.db, now, next, &[], cap).unwrap()
    }

    fn dump(&self) -> Vec<Pull> {
        self.db.pulls_for("hk4e", "1").unwrap()
    }
}

// Diluc (10000016) and Jean (10000003) are permanent-pool 5★ in the bundled rules.
const DILUC: &str = "10000016";

#[test]
fn a_moved_window_re_places_exactly_the_pulls_it_covers() {
    let pulls = vec![
        pull(1, "301", 3, "x", "2026-01-05 12:00:00"),
        pull(2, "301", 3, "x", "2026-01-21 12:00:00"),
        pull(3, "301", 3, "x", "2026-02-10 12:00:00"),
    ];
    let rig = Rig::new("window", pulls);
    let now = banner_set(
        1,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-20 17:59:59",
            "10000022",
        ),
    );
    let next = banner_set(
        2,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-31 17:59:59",
            "10000022",
        ),
    );
    let impact = rig.impact(&now, &next);
    assert_eq!(impact.total_affected, 1);
    let affected = &impact.pulls[0];
    assert_eq!(affected.pull_id, "2");
    assert_eq!(affected.banner_before, None);
    assert_eq!(affected.banner_after.as_deref(), Some("Event e1"));
    assert!(affected.reasons[0].text.contains("now places this pull"));
    assert_eq!(impact.accounts[0].affected, 1);
    assert_eq!(impact.accounts[0].pulls, 3);
}

#[test]
fn a_featured_change_flips_a_lost_result() {
    // Diluc is a permanent-pool 5★: a loss, unless the banner list features him there.
    let rig = Rig::new(
        "featured",
        vec![pull(1, "301", 5, DILUC, "2026-01-05 12:00:00")],
    );
    let now = banner_set(
        1,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-20 17:59:59",
            "10000022",
        ),
    );
    let next = banner_set(
        2,
        &event("e1", "2026-01-01 18:00:00", "2026-01-20 17:59:59", DILUC),
    );
    let impact = rig.impact(&now, &next);
    assert_eq!(impact.total_affected, 1);
    let affected = &impact.pulls[0];
    assert_eq!(affected.result_before.as_ref(), Some(&Outcome::Loss));
    assert_eq!(affected.result_after, None);
    assert_eq!(affected.banner_before, affected.banner_after);
    assert!(
        affected
            .reasons
            .iter()
            .any(|r| r.text.contains("lost to not tracked"))
    );
}

#[test]
fn a_rules_change_flips_a_result_but_never_a_pity_number() {
    let rig = Rig::new(
        "rules",
        vec![pull(1, "301", 5, DILUC, "2026-01-05 12:00:00")],
    );
    let banners = banner_set(
        1,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-20 17:59:59",
            "10000022",
        ),
    );
    let mut changed = rig.rules.clone();
    {
        let pool = &mut changed.game_mut(Game::Hk4e).standard.character;
        pool.ids
            .retain(|id| !id.eq_ignore_ascii_case(DILUC) && id != "diluc");
        pool.names.retain(|n| n != "Diluc");
    }
    let impact = rig.impact_with(
        rig.data(1, &banners),
        Data {
            rules: &changed,
            ..rig.data(2, &banners)
        },
        MAX_LISTED,
    );
    assert_eq!(impact.total_affected, 1);
    let affected = &impact.pulls[0];
    assert_eq!(affected.result_before.as_ref(), Some(&Outcome::Loss));
    assert_ne!(affected.result_after.as_ref(), Some(&Outcome::Loss));
    // Pity numbers come from the order of the pulls and their pool, which no feed changes.
    assert_eq!(affected.pity_before, affected.pity_after);
}

#[test]
fn a_name_fix_changes_what_is_shown_but_no_release_changes_the_rank_of_a_saved_pull() {
    let rig = Rig::new(
        "shown",
        vec![
            pull(1, "301", 4, DILUC, "2026-01-05 12:00:00"),
            pull(2, "301", 3, "someone-else", "2026-01-05 12:01:00"),
        ],
    );
    let banners = banner_set(
        1,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-20 17:59:59",
            "10000022",
        ),
    );
    let mut next_catalog = Catalog::bundled();
    let item = next_catalog
        .items
        .iter_mut()
        .find(|i| i.game == "hk4e" && i.id == DILUC)
        .unwrap();
    item.rarity = 4;
    item.name = "Diluc Ragnvindr".into();
    let next_names = Names::new(Arc::new(next_catalog));
    let impact = rig.impact_with(
        rig.data(1, &banners),
        Data {
            names: &next_names,
            ..rig.data(2, &banners)
        },
        MAX_LISTED,
    );
    assert_eq!(impact.total_affected, 1);
    let affected = &impact.pulls[0];
    assert_eq!(affected.pull_id, "1");
    // The game said 4 when the pull was saved, whatever the catalog said before or says now.
    assert_eq!(affected.shown_before.rarity, 4);
    assert_eq!(affected.shown_after.rarity, 4);
    assert_eq!(affected.shown_after.name, "Diluc Ragnvindr");
    assert!(affected.reasons[0].text.contains("shown as"));
}

#[test]
fn an_unchanged_history_reports_nothing_and_pulls_stay_as_they_were() {
    let rig = Rig::new(
        "same",
        vec![
            pull(1, "301", 5, DILUC, "2026-01-05 12:00:00"),
            pull(2, "301", 3, "x", "2026-01-06 12:00:00"),
        ],
    );
    let now = banner_set(
        1,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-20 17:59:59",
            "10000022",
        ),
    );
    // A new banner far from every saved pull is an addition that touches none of them.
    let next = banner_set(
        2,
        &format!(
            "{},{}",
            event(
                "e1",
                "2026-01-01 18:00:00",
                "2026-01-20 17:59:59",
                "10000022"
            ),
            event(
                "e9",
                "2030-01-01 18:00:00",
                "2030-01-20 17:59:59",
                "10000022"
            )
        ),
    );
    let before = rig.dump();
    let impact = rig.impact(&now, &next);
    assert_eq!(impact.total_affected, 0);
    assert!(impact.pulls.is_empty());
    assert_eq!(impact.not_listed, 0);
    assert_eq!(rig.dump().len(), before.len());
    assert!(
        rig.dump()
            .iter()
            .zip(&before)
            .all(|(a, b)| a.id == b.id && a.time == b.time && a.name == b.name)
    );
}

#[test]
fn the_list_is_capped_but_the_count_is_real() {
    let pulls: Vec<Pull> = (1..=6)
        .map(|i| pull(i, "301", 3, "x", &format!("2026-01-{:02} 12:00:00", i + 1)))
        .collect();
    let rig = Rig::new("cap", pulls);
    let now = banner_set(
        1,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-01 19:00:00",
            "10000022",
        ),
    );
    let next = banner_set(
        2,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-31 17:59:59",
            "10000022",
        ),
    );
    let impact = rig.impact_with(rig.data(1, &now), rig.data(2, &next), 2);
    assert_eq!(impact.total_affected, 6);
    assert_eq!(impact.pulls.len(), 2);
    assert_eq!(impact.not_listed, 4);
    assert_eq!(impact.accounts[0].listed, 2);
    assert_eq!(impact.page(Game::Hk4e, "1", 1, 10).len(), 1);
    assert_eq!(impact.page(Game::Hk4e, "1", 0, 10)[0].pull_id, "1");
    assert!(impact.page(Game::Nap, "1", 0, 10).is_empty());
}

#[test]
fn the_cap_is_shared_out_evenly_and_nothing_is_wasted() {
    assert_eq!(fair_shares(10, &[100, 100]), vec![5, 5]);
    assert_eq!(fair_shares(10, &[1, 100]), vec![1, 9]);
    assert_eq!(fair_shares(10, &[100, 1]), vec![9, 1]);
    assert_eq!(fair_shares(10, &[0, 0]), vec![0, 0]);
    assert_eq!(fair_shares(5, &[100, 100, 100]), vec![1, 2, 2]);
    assert_eq!(fair_shares(0, &[3]), vec![0]);
    assert_eq!(fair_shares(10, &[]), Vec::<usize>::new());
    for (cap, wants) in [
        (7usize, vec![3u64, 9, 0, 4]),
        (5_000, vec![20_000, 10, 4_000]),
        (1, vec![5, 5, 5]),
    ] {
        let shares = fair_shares(cap, &wants);
        assert!(shares.iter().sum::<usize>() <= cap, "{cap} {wants:?}");
        assert!(
            shares.iter().zip(&wants).all(|(s, w)| *s as u64 <= *w),
            "{cap} {wants:?}"
        );
        // Nothing is left unused while somebody still has more to list.
        let unused = cap - shares.iter().sum::<usize>();
        let hungry = shares.iter().zip(&wants).any(|(s, w)| (*s as u64) < *w);
        assert!(unused == 0 || !hungry, "{cap} {wants:?} {shares:?}");
    }
}

fn other_account(rig: &Rig, uid: &str, times: &[&str]) {
    let pulls: Vec<Pull> = times
        .iter()
        .zip(101u32..)
        .map(|(time, id)| {
            let mut p = pull(id, "301", 3, "x", time);
            p.uid = uid.into();
            p
        })
        .collect();
    rig.db.merge("hk4e", uid, 8, &pulls).unwrap();
}

/// The window of the only banner grows from one hour to a month: every pull in January moves onto it.
fn growing_window() -> (BannerSet, BannerSet) {
    let id = "10000022";
    (
        banner_set(
            1,
            &event("e1", "2026-01-01 18:00:00", "2026-01-01 19:00:00", id),
        ),
        banner_set(
            2,
            &event("e1", "2026-01-01 18:00:00", "2026-01-31 17:59:59", id),
        ),
    )
}

fn listed_for(impact: &Impact, uid: &str) -> usize {
    impact.pulls.iter().filter(|p| p.uid == uid).count()
}

#[test]
fn the_first_account_cannot_use_up_the_listing_cap() {
    let january: Vec<&str> = vec![
        "2026-01-02 12:00:00",
        "2026-01-03 12:00:00",
        "2026-01-04 12:00:00",
        "2026-01-05 12:00:00",
        "2026-01-06 12:00:00",
        "2026-01-07 12:00:00",
    ];
    let rig = Rig::new(
        "fair",
        january
            .iter()
            .zip(1u32..)
            .map(|(time, id)| pull(id, "301", 3, "x", time))
            .collect(),
    );
    other_account(&rig, "2", &january);
    let (now, next) = growing_window();
    let impact = rig.impact_with(rig.data(1, &now), rig.data(2, &next), 4);
    assert_eq!(impact.total_affected, 12);
    assert_eq!(impact.not_listed, 8);
    // Account "1" comes first, and used to take all four places.
    assert_eq!(listed_for(&impact, "1"), 2);
    assert_eq!(listed_for(&impact, "2"), 2);
    assert!(
        impact
            .accounts
            .iter()
            .all(|a| a.affected == 6 && a.listed == 2)
    );
    assert_eq!(impact.page(Game::Hk4e, "2", 0, 10).len(), 2);
}

#[test]
fn room_an_account_does_not_need_goes_to_the_one_that_does() {
    let rig = Rig::new(
        "fair-spare",
        (1..=6)
            .map(|i| pull(i, "301", 3, "x", &format!("2026-01-{:02} 12:00:00", i + 1)))
            .collect(),
    );
    // One pull inside the window that grows, five long after it (placed on no banner under either).
    other_account(
        &rig,
        "2",
        &[
            "2026-01-10 12:00:00",
            "2026-03-01 12:00:00",
            "2026-03-02 12:00:00",
            "2026-03-03 12:00:00",
            "2026-03-04 12:00:00",
            "2026-03-05 12:00:00",
        ],
    );
    let (now, next) = growing_window();
    let impact = rig.impact_with(rig.data(1, &now), rig.data(2, &next), 4);
    assert_eq!(impact.total_affected, 7);
    assert_eq!(listed_for(&impact, "2"), 1);
    // An equal share would be 2; the one pull account "2" does not need goes to account "1".
    assert_eq!(listed_for(&impact, "1"), 3);
    assert_eq!(impact.not_listed, 3);
    let first = &impact.accounts[0];
    assert_eq!(
        (first.uid.as_str(), first.affected, first.listed),
        ("1", 6, 3)
    );
    // Still oldest first within the account.
    let ids: Vec<&str> = impact
        .pulls
        .iter()
        .filter(|p| p.uid == "1")
        .map(|p| p.pull_id.as_str())
        .collect();
    assert_eq!(ids, ["1", "2", "3"]);
}

#[test]
fn the_fingerprint_follows_the_saved_pulls_and_the_releases() {
    let rig = Rig::new("print", vec![pull(1, "301", 3, "x", "2026-01-05 12:00:00")]);
    let a = fingerprint(&rig.db, 1, 2).unwrap();
    assert_eq!(a, fingerprint(&rig.db, 1, 2).unwrap());
    assert_ne!(a, fingerprint(&rig.db, 1, 3).unwrap());
    rig.db
        .merge(
            "hk4e",
            "1",
            8,
            &[pull(2, "301", 3, "x", "2026-01-06 12:00:00")],
        )
        .unwrap();
    assert_ne!(a, fingerprint(&rig.db, 1, 2).unwrap());
}

#[test]
fn the_fingerprint_notices_a_row_that_was_filled_in_without_adding_a_pull() {
    let mut sparse = pull(1, "301", 3, "x", "2026-01-05 12:00:00");
    sparse.name = String::new();
    let rig = Rig::new("print-fill", vec![sparse]);
    let before = fingerprint(&rig.db, 1, 2).unwrap();
    // A later fetch completes the sparse row: same pull count, same newest pull.
    rig.db
        .merge(
            "hk4e",
            "1",
            8,
            &[pull(1, "301", 3, "x", "2026-01-05 12:00:00")],
        )
        .unwrap();
    assert_ne!(before, fingerprint(&rig.db, 1, 2).unwrap());
}

#[test]
fn explanations_name_the_change_entries_behind_a_difference() {
    use crate::catalog::{ChangeEntry, ChangeScope, Severity};
    let rig = Rig::new("link", vec![pull(1, "301", 3, "x", "2026-01-21 12:00:00")]);
    let now = banner_set(
        1,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-20 17:59:59",
            "10000022",
        ),
    );
    let next = banner_set(
        2,
        &event(
            "e1",
            "2026-01-01 18:00:00",
            "2026-01-31 17:59:59",
            "10000022",
        ),
    );
    let changes = vec![
        ChangeEntry {
            id: "banners:window:hk4e:e1".into(),
            scope: ChangeScope::Banners,
            game: "hk4e".into(),
            ids: vec!["e1".into()],
            summary: "The dates changed.".into(),
            severity: Severity::Major,
            note: None,
        },
        ChangeEntry {
            id: "banners:window:hk4e:other".into(),
            scope: ChangeScope::Banners,
            game: "hk4e".into(),
            ids: vec!["other".into()],
            summary: "Another banner.".into(),
            severity: Severity::Major,
            note: None,
        },
    ];
    let impact = compute(
        &rig.db,
        rig.data(1, &now),
        rig.data(2, &next),
        &changes,
        MAX_LISTED,
    )
    .unwrap();
    assert_eq!(
        impact.pulls[0].reasons[0].change_ids,
        vec!["banners:window:hk4e:e1".to_string()]
    );
}
