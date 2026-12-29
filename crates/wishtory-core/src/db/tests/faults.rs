//! A mistake in the code while a file is read, a copy brought back or an export written: a sentence for the person, the
//! history as it was, and an app that goes on without a restart.

use super::{foreign::everything, safety_copies::save, *};
use crate::{
    db::safety,
    uigf::{self, ExportFormat, tests::import},
};
use rusqlite::backup::Backup;

const FILE: &str = r#"{"info":{"version":"v4.0"},"hk4e":[{"uid":"800000002","timezone":8,"list":[
    {"uigf_gacha_type":"301","gacha_type":"301","item_id":"10000003","time":"2024-01-01 00:00:00","id":"9"}]}]}"#;

/// Its name, and what the work does.
type Fault = (&'static str, fn(&Db));

/// Where the code fails, with everything held that the real work holds there.
const FAULTS: [Fault; 5] = [
    ("nothing begun", |_| panic!("on purpose")),
    ("half saved", |db| {
        let mut conn = db.conn();
        let tx = conn.transaction().unwrap();
        tx.execute_batch(
            "DELETE FROM pulls; INSERT INTO accounts (game, uid) VALUES ('nap', '7');",
        )
        .unwrap();
        safety::create_before_commit(&db.path, SafetyReason::Import).unwrap();
        panic!("on purpose");
    }),
    ("half brought back", |db| {
        let empty = Connection::open_in_memory().unwrap();
        empty
            .execute_batch("PRAGMA user_version = 6; CREATE TABLE a (b); CREATE TABLE c (d);")
            .unwrap();
        let mut conn = db.conn();
        let step = Backup::new(&empty, &mut conn).unwrap();
        assert_eq!(step.step(1).unwrap(), rusqlite::backup::StepResult::More);
        panic!("on purpose");
    }),
    ("half read", |db| {
        let conn = db.reader();
        let mut query = conn.prepare("SELECT id FROM pulls").unwrap();
        let mut rows = query.query([]).unwrap();
        assert!(rows.next().unwrap().is_some());
        panic!("on purpose");
    }),
    ("with the names and the removed", |db| {
        let _names = db.names.write();
        let _removed = db.removed();
        panic!("on purpose");
    }),
];

#[tokio::test]
async fn a_fault_changes_nothing_and_the_next_import_works() {
    for (name, fault) in FAULTS {
        let folder = Folder::new("faults");
        let db = folder.open();
        save(&db, 0, 3);
        let before = everything(&db);
        let failed = db.run_whole(move |db| {
            fault(db);
            Ok(())
        });
        let error = failed.await.unwrap_err().to_string();
        assert!(
            error.contains("Your saved history is as it was before."),
            "{error}"
        );
        assert!(error.contains("last-crash.txt"), "{error}");
        for word in ["task", "panic", "on purpose"] {
            assert!(!error.contains(word), "{error}");
        }
        assert_eq!(everything(&db), before, "{name}");

        // The same app goes on.
        let imported = db.run_whole(|db| import(db, FILE)).await.unwrap();
        assert_eq!(imported.added, 1, "{name}");
        let exported = |db: &Db| uigf::export(db, ExportFormat::Uigf4, None, None);
        assert_eq!(db.run_whole(exported).await.unwrap().1.pulls, 4, "{name}");
        let undo = imported.safety_copy_id.unwrap();
        db.run_whole(move |db| db.undo_import(&undo)).await.unwrap();
        assert_eq!(ids(&db, "hk4e", "1").len(), 3, "{name}");
        assert_eq!(db.list_accounts().unwrap().len(), 1, "{name}");
    }
}
