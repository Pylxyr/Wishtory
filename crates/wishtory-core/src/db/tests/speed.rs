//! How long the steps of a large account take. Run by hand, in a release build and with nothing else running:
//!
//! `cargo test --release --locked -p wishtory-core --lib -- --ignored --nocapture how_long`

use super::*;
use crate::{
    app::App,
    catalog::BannerSet,
    impact::{self, Data},
    rules::RuleSet,
    uigf,
};
use std::time::{Duration, Instant};

const UID: &str = "800000009";
const PULLS: usize = 50_000;
const RUNS: usize = 7;

/// `count` pulls of a Genshin account, ten in a second and two such seconds a day, from number `first` on.
fn pulls(first: usize, count: usize) -> Vec<Pull> {
    (first..first + count)
        .map(|n| {
            let day = i64::try_from(n / 20).unwrap() * 86_400;
            let at = 1_601_300_000 + day + if n % 20 < 10 { 0 } else { 36_000 };
            let (name, rank) = match n {
                n if n % 73 == 72 => ("Jean", 5),
                n if n % 9 == 8 => ("Amber", 4),
                n => (["Cool Steel", "Raven Bow", "Slingshot"][n % 3], 3),
            };
            let mut pull = stamped(&format!("{at}{n:09}"), name, &clock::format(at + 8 * 3_600));
            (pull.uid, pull.rank_type) = (UID.into(), rank);
            pull.gacha_type = ["301", "302", "200"][n / 100 % 3].into();
            pull
        })
        .collect()
}

#[derive(Default)]
struct Times(Vec<(&'static str, Vec<Duration>)>);

impl Times {
    fn add(&mut self, step: &'static str, took: Duration) {
        match self.0.iter_mut().find(|(name, _)| *name == step) {
            Some((_, times)) => times.push(took),
            None => self.0.push((step, vec![took])),
        }
    }

    fn of<T>(&mut self, step: &'static str, work: impl FnOnce() -> T) -> T {
        let started = Instant::now();
        let result = work();
        self.add(step, started.elapsed());
        result
    }
}

impl Drop for Times {
    fn drop(&mut self) {
        println!("{PULLS} pulls, {RUNS} runs: middle (fastest to slowest)");
        for (step, times) in &mut self.0 {
            times.sort();
            let ms = |at: usize| times[at].as_secs_f64() * 1_000.0;
            let last = times.len() - 1;
            println!(
                "| {step} | {:.1} ms ({:.1} to {:.1}) |",
                ms(times.len() / 2),
                ms(0),
                ms(last)
            );
        }
    }
}

#[tokio::test]
#[ignore = "timing, run by hand"]
async fn how_long_the_steps_of_a_large_account_take() {
    let mut times = Times::default();
    let all = pulls(0, PULLS);
    let uid = || UID.to_owned();
    let save = |db: &Db, pulls: &[Pull]| db.merge("hk4e", UID, 8, pulls).unwrap();
    for run in 0..RUNS {
        let old = Folder::new("speed-old");
        old_file(&old, 5, &all);
        times.of("Upgrade of an old file, once", || old.open());

        let folder = Folder::new("speed");
        let db = folder.open();
        times.of("Save all of them", || save(&db, &all));
        let app = App::open(&folder.0).unwrap();
        let started = Instant::now();
        let table = app.history(Game::Hk4e, uid()).await.unwrap();
        times.add("`get_history`, first after opening", started.elapsed());
        times.of("`get_history`, turning it into JSON", || {
            serde_json::to_string(&table).unwrap()
        });
        let started = Instant::now();
        app.history(Game::Hk4e, uid()).await.unwrap();
        times.add("`get_history`, later", started.elapsed());
        let started = Instant::now();
        app.insights(Game::Hk4e, uid()).await.unwrap();
        times.add("`get_insights`", started.elapsed());

        for (step, first) in [
            ("Merge 20 new pulls, the first time", PULLS),
            ("Merge 20 new pulls, later", PULLS + 20),
        ] {
            let new = pulls(first, 20);
            times.of(step, || save(&db, &new));
        }
        let known = &all[PULLS - 20..];
        times.of("Merge 20 known pulls", || save(&db, known));
        for step in ["`get_pity`, first after a change", "`get_pity`, later"] {
            let started = Instant::now();
            app.pity(Game::Hk4e, uid()).await.unwrap();
            times.add(step, started.elapsed());
        }
        times.of("Save all of them again", || save(&db, &all));

        let (text, _) = times.of("Export UIGF", || {
            uigf::export(&db, uigf::ExportFormat::Uigf4, None, None).unwrap()
        });
        times.of("Import that file where everything is saved", || {
            uigf::tests::import(&db, &text).unwrap()
        });
        let names = db.names();
        let (banners, rules) = (BannerSet::bundled(), RuleSet::bundled());
        let data = |version| Data {
            version,
            names: &names,
            banners: &banners,
            rules: &rules,
        };
        times.of("What a catalog release would change", || {
            impact::compute(&db, data(1), data(2), &[], 1_000).unwrap()
        });
        let there = Folder::new("speed-empty");
        let empty = there.open();
        times.of("Import the file into an empty app", || {
            uigf::tests::import(&empty, &text).unwrap()
        });
        if run == 0 {
            let database = std::fs::metadata(there.file()).unwrap().len();
            let wal = std::fs::metadata(there.0.join("wishtory.db-wal")).map_or(0, |f| f.len());
            println!(
                "history as JSON: {} kB, database: {} kB and {} kB beside it",
                serde_json::to_string(&table).unwrap().len() / 1_000,
                database / 1_000,
                wal / 1_000
            );
        }
    }
}
