use super::*;
use crate::{
    analysis::{Analysis, GameData},
    catalog::{BannerSet, Catalog, testkit::*},
    models::Pull,
    rules::RuleSet,
};

const UID: &str = "800000001";

fn pull(id: u32, time: &str) -> Pull {
    Pull {
        id: id.to_string(),
        game: "hk4e".into(),
        uid: UID.into(),
        gacha_type: "301".into(),
        gacha_id: String::new(),
        item_id: String::new(),
        name: "Item".into(),
        item_type: "Character".into(),
        rank_type: 3,
        time: time.into(),
        lang: "en-us".into(),
        count: 1,
    }
}

fn banners(version: u64, end: &str) -> BannerSet {
    let text = format!(
        r#"{{"schema_version":1,"banners_version":{version},"generated_at":"2026-01-01T00:00:00Z","banners":[{{"id":"e1","game":"hk4e","pool":"character","name":"Event","start":"2026-01-01 18:00:00","end":"{end}","featured_5":["10000022"]}}]}}"#
    );
    BannerSet::parse_and_validate(text.as_bytes()).unwrap()
}

struct World {
    ctx: CatalogCtx,
    dir: std::path::PathBuf,
    source: Fake,
}

impl World {
    fn new(tag: &str, auto_apply: bool) -> World {
        let dir = scratch(&format!("ops-{tag}"));
        let feeds = open_with_banners(&dir, banners(1, "2026-01-20 17:59:59"));
        let db = Db::open_with(&dir.join("wishtory.db"), feeds.catalog.current()).unwrap();
        db.merge(
            "hk4e",
            UID,
            8,
            &[
                pull(1, "2026-01-05 12:00:00"),
                pull(2, "2026-01-25 12:00:00"),
            ],
        )
        .unwrap();
        let ctx = CatalogCtx {
            db,
            release: Arc::new(feeds.release),
            catalog: Arc::new(feeds.catalog),
            banners: Arc::new(feeds.banners),
            rules: Arc::new(feeds.rules),
            auto_apply,
        };
        World {
            ctx,
            dir,
            source: Fake::default(),
        }
    }

    /// Release 2 with a banner list ending at `end` (pull 2, on 25 January, is inside only
    /// when the window was stretched).
    fn publish(&self, end: &str) {
        self.publish_catalog(end, |_| {});
    }

    fn publish_catalog(&self, end: &str, change: impl FnOnce(&mut Catalog)) {
        let mut c = Catalog::bundled();
        c.catalog_version = 5;
        change(&mut c);
        let mut r = RuleSet::bundled();
        r.rules_version = 3;
        self.source.publish(&envelopes_of(2, c, banners(6, end), r));
    }

    fn check(&self, force: bool) -> CatalogCheck {
        run(check_with(&self.ctx, &self.source, force)).unwrap()
    }

    /// Applies the waiting release after looking at its review, as the page does.
    fn apply_reviewed(&self) -> Result<ApplyResult, AppError> {
        let review = run(review(&self.ctx)).unwrap().unwrap();
        run(apply(&self.ctx, review.version, &review.fingerprint))
    }

    fn versions(&self) -> (u64, u64, u64, u64) {
        (
            self.ctx.release.current().manifest_version,
            self.ctx.catalog.current().catalog_version,
            self.ctx.banners.current().banners_version,
            self.ctx.rules.current().rules_version,
        )
    }

    fn pulls(&self) -> Vec<String> {
        self.ctx
            .db
            .pulls_for("hk4e", UID)
            .unwrap()
            .iter()
            .map(|p| format!("{p:?}"))
            .collect()
    }

    /// The banner each saved pull is shown on.
    fn placed(&self) -> Vec<Option<String>> {
        let names = self.ctx.db.names();
        let data = GameData {
            names: &names,
            banners: &self.ctx.banners.current(),
            rules: &self.ctx.rules.current(),
        };
        let account = self.ctx.db.load(Game::Hk4e, UID).unwrap().unwrap();
        let analysis = Analysis::new(account, data);
        analysis
            .pulls
            .iter()
            .map(|p| p.banner.map(|at| analysis.banners[at].id.clone()))
            .collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_release_that_changes_no_pull_is_applied_by_itself_and_recorded() {
    let w = World::new("auto", true);
    let before = w.pulls();
    w.publish("2026-01-20 17:59:59"); // same dates, new versions
    assert_eq!(w.check(true).status, CheckStatus::Applied);
    assert_eq!(w.versions(), (2, 5, 6, 3));
    assert!(w.ctx.release.staged().is_none());
    let history = history(&w.ctx);
    assert_eq!(history.len(), 1);
    assert!(history[0].automatic);
    assert_eq!((history[0].version, history[0].affected_pulls), (2, 0));
    assert_eq!(w.pulls(), before, "saved pulls are never rewritten");
    assert_eq!(w.placed(), [Some("e1".into()), None]);
    let status = run(status(&w.ctx)).unwrap();
    assert_eq!((status.version, status.waiting.is_none()), (2, true));
}

#[test]
fn a_major_change_to_the_pity_rules_waits_even_when_no_pull_is_affected() {
    let rule_change = |severity| crate::catalog::ChangeEntry {
        id: "rules:hard-pity:hk4e:character".into(),
        scope: ChangeScope::Rules,
        game: "hk4e".into(),
        ids: vec!["character".into()],
        summary: "Hard pity changed.".into(),
        severity,
        note: None,
    };
    // A minor tweak of the rules (no pull differs) is still applied by itself, a major one is not.
    for (tag, severity, expected, versions) in [
        (
            "rules-minor",
            Severity::Minor,
            CheckStatus::Applied,
            (2, 5, 6, 3),
        ),
        (
            "rules-major",
            Severity::Major,
            CheckStatus::NeedsReview,
            (1, 1, 1, 1),
        ),
    ] {
        let w = World::new(tag, true);
        let mut c = Catalog::bundled();
        c.catalog_version = 5;
        let mut r = RuleSet::bundled();
        r.rules_version = 3;
        w.source.publish(&envelopes_with_changes(
            2,
            c,
            banners(6, "2026-01-20 17:59:59"),
            r,
            vec![rule_change(severity)],
        ));
        assert_eq!(w.check(true).status, expected);
        assert_eq!(w.versions(), versions);
        if expected == CheckStatus::NeedsReview {
            let review = run(review(&w.ctx)).unwrap().unwrap();
            assert_eq!((review.total_affected, review.changes.len()), (0, 1));
        }
    }
}

#[test]
fn the_setting_can_turn_automatic_updates_off() {
    let w = World::new("manual", false);
    w.publish("2026-01-20 17:59:59");
    assert_eq!(w.check(true).status, CheckStatus::NeedsReview);
    assert_eq!(w.versions(), (1, 1, 1, 1));
    let waiting = run(status(&w.ctx)).unwrap().waiting.unwrap();
    assert_eq!((waiting.version, waiting.affected_pulls), (2, 0));
    assert!(w.apply_reviewed().unwrap().applied);
    assert_eq!(w.versions(), (2, 5, 6, 3));
}

#[test]
fn a_release_that_would_change_a_pull_waits_and_nothing_is_applied_silently() {
    let w = World::new("review", true);
    let before = w.pulls();
    w.publish("2026-01-31 17:59:59"); // stretches the banner over pull 2
    assert_eq!(w.check(true).status, CheckStatus::NeedsReview);
    assert_eq!(w.versions(), (1, 1, 1, 1));
    // Even the next, unforced check (the gate holds) never applies it.
    assert_eq!(w.check(false).status, CheckStatus::NeedsReview);
    assert_eq!(w.versions(), (1, 1, 1, 1));
    let seen = run(review(&w.ctx)).unwrap().unwrap();
    assert_eq!((seen.version, seen.current_version), (2, 1));
    assert_eq!(seen.total_affected, 1);
    assert_eq!(seen.accounts[0].affected, 1);
    let page = run(impact_page(&w.ctx, Game::Hk4e, UID, 0, 50)).unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].pull_id, "2");
    assert_eq!(page[0].banner_before, None);
    assert_eq!(page[0].banner_after.as_deref(), Some("Event"));
    assert_eq!(w.pulls(), before);
    // "Not now" keeps it waiting.
    dismiss(&w.ctx);
    assert!(run(status(&w.ctx)).unwrap().waiting.unwrap().dismissed);
    assert_eq!(w.versions(), (1, 1, 1, 1));
    // Apply with the review the person saw.
    let result = run(apply(&w.ctx, seen.version, &seen.fingerprint)).unwrap();
    assert!(result.applied && !result.stale);
    assert_eq!(w.versions(), (2, 5, 6, 3));
    assert_eq!(w.placed()[1].as_deref(), Some("e1"));
    assert_eq!(w.pulls(), before);
    let history = history(&w.ctx);
    assert!(!history[0].automatic);
    assert_eq!(history[0].affected_pulls, 1);
}

#[test]
fn if_the_pulls_changed_after_the_review_the_impact_is_recomputed_first() {
    let w = World::new("stale", true);
    w.publish("2026-01-31 17:59:59");
    w.check(true);
    let seen = run(review(&w.ctx)).unwrap().unwrap();
    // A sync adds a pull the review did not include.
    w.ctx
        .db
        .merge("hk4e", UID, 8, &[pull(3, "2026-01-26 12:00:00")])
        .unwrap();
    let result = run(apply(&w.ctx, seen.version, &seen.fingerprint)).unwrap();
    assert!(result.stale && !result.applied);
    assert_eq!(w.versions(), (1, 1, 1, 1));
    let fresh = run(review(&w.ctx)).unwrap().unwrap();
    assert_eq!(fresh.total_affected, 2);
    assert_ne!(fresh.fingerprint, seen.fingerprint);
    assert!(
        run(apply(&w.ctx, fresh.version, &fresh.fingerprint))
            .unwrap()
            .applied
    );
}

#[test]
fn a_pull_that_was_only_filled_in_makes_a_review_stale() {
    // No pull came or went, but one now says which item it is.
    let w = World::new("stale-item", true);
    w.publish("2026-01-31 17:59:59");
    w.check(true);
    let seen = run(review(&w.ctx)).unwrap().unwrap();
    let mut described = pull(2, "2026-01-25 12:00:00");
    described.item_id = "19999999".into();
    let block = crate::db::AccountPulls {
        game: Game::Hk4e,
        uid: UID.into(),
        tz: 8,
        pulls: vec![described],
    };
    assert_eq!(w.ctx.db.merge_many(&[block]).unwrap(), 0);
    let result = run(apply(&w.ctx, seen.version, &seen.fingerprint)).unwrap();
    assert!(result.stale && !result.applied);
    // The check after the impact was worked out, just before anything is installed, notices it too.
    let staged = w.ctx.release.staged().unwrap();
    let impact = run(impact_for(&w.ctx, &staged)).unwrap();
    w.ctx
        .db
        .merge("hk4e", UID, 8, &[pull(9, "2026-01-26 12:00:00")])
        .unwrap();
    assert!(!run(apply_staged(&w.ctx, &staged, &impact, true)).unwrap());
    assert_eq!(w.versions(), (1, 1, 1, 1));
}

#[test]
fn a_failed_apply_leaves_the_previous_release_in_use() {
    let w = World::new("fail", true);
    w.publish("2026-01-31 17:59:59");
    w.check(true);
    // Keeping the banner list on disk fails (its cache folder is a file).
    std::fs::write(w.dir.join("banners-cache"), b"in the way").unwrap();
    assert!(w.apply_reviewed().is_err());
    assert_eq!(w.versions(), (1, 1, 1, 1));
    assert_eq!(w.placed(), [Some("e1".into()), None]);
    assert_eq!(w.ctx.db.names().catalog().catalog_version, 1);
    assert!(
        w.ctx.release.staged().is_some(),
        "still waiting, nothing lost"
    );
    assert_eq!(w.pulls().len(), 2);
    assert_eq!(history(&w.ctx).len(), 0);
    // After the obstacle goes away the same release applies.
    std::fs::remove_file(w.dir.join("banners-cache")).unwrap();
    assert!(w.apply_reviewed().unwrap().applied);
}

#[test]
fn a_release_that_learns_an_item_identifies_the_saved_pulls_of_it() {
    let w = World::new("learns", true);
    w.publish_catalog("2026-01-20 17:59:59", |catalog| {
        let mut item = catalog.items[0].clone();
        (item.game, item.id, item.name) = ("hk4e".into(), "19999999".into(), "Item".into());
        (item.aliases, item.paimon_key) = (Vec::new(), None);
        catalog.items.push(item);
    });
    assert_eq!(
        w.check(true).status,
        CheckStatus::Applied,
        "what is shown stays the same"
    );
    let rows = w.ctx.db.pulls_for("hk4e", UID).unwrap();
    assert!(rows.iter().all(|p| p.item_id == "19999999"));
}

#[test]
fn a_staged_release_left_by_a_crash_is_picked_up_without_a_download() {
    let w = World::new("resume", true);
    w.publish("2026-01-20 17:59:59");
    // Stage only (as if the app stopped right after downloading).
    run(w.ctx.release.check(&w.source, true)).unwrap();
    assert_eq!(w.versions(), (1, 1, 1, 1));
    w.source
        .offline
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let check = w.check(false); // gate says not due; nothing is downloaded
    assert_eq!(check.status, CheckStatus::Applied);
    assert_eq!(w.versions(), (2, 5, 6, 3));
}

#[test]
fn a_change_this_version_cannot_read_is_not_applied_without_asking() {
    let w = World::new("unknown-change", true);
    let mut c = Catalog::bundled();
    c.catalog_version = 5;
    let mut r = RuleSet::bundled();
    r.rules_version = 3;
    // Nothing else about this release would need a person.
    let release = envelopes_of(2, c, banners(6, "2026-01-20 17:59:59"), r);
    w.source.publish(&with_an_unknown_change(&release));
    assert_eq!(w.check(true).status, CheckStatus::NeedsReview);
    assert_eq!(w.versions(), (1, 1, 1, 1));
}
