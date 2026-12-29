//! Corrupt the same examples the format tests use. Each format gets its own history,
//! including earlier imports, so a failed attempt must preserve even the previous undo.

use super::*;
use crate::db::tests::{Random, earlier_history, everything, save};
use rusqlite::Connection;
use std::fs;

const SEED: u64 = 0xF2_2026;
type Cases = Vec<(String, Vec<u8>)>;

fn damage_bytes(original: &[u8], random: &mut Random, rounds: usize) -> Cases {
    let mut cases = Vec::new();
    for _ in 0..rounds {
        let end = random.below(original.len());
        cases.push((format!("cut at {end}"), original[..end].to_vec()));
        let mut changed = original.to_vec();
        let at = random.below(original.len());
        let bit = random.below(8);
        changed[at] ^= 1 << bit;
        cases.push((format!("byte {at} bit {bit}"), changed));
    }
    cases
}

/// Walk through accounts and individual pulls too. Write repeated keys directly:
/// parsing the result back to a Value would discard one of them.
fn damage_fields(root: &Value, here: &Value, path: &str, cases: &mut Cases) {
    match here {
        Value::Array(entries) => {
            for (at, entry) in entries.iter().enumerate() {
                damage_fields(root, entry, &format!("{path}/{at}"), cases);
            }
        }
        Value::Object(fields) => {
            for (key, value) in fields {
                let field = format!("{path}/{key}");
                let mut changed = root.clone();
                let object = changed.pointer_mut(path).unwrap().as_object_mut().unwrap();
                object.remove(key);
                cases.push((format!("missing {field}"), changed.to_string().into_bytes()));
                let wrong = if value.is_boolean() {
                    Value::Null
                } else {
                    Value::Bool(false)
                };
                changed.pointer_mut(path).unwrap()[key] = wrong;
                cases.push((format!("type {field}"), changed.to_string().into_bytes()));
                // Give this exact object a second key, even when several rows have the same field.
                changed.pointer_mut(path).unwrap()[key] = value.clone();
                changed.pointer_mut(path).unwrap()["extra key"] = value.clone();
                let repeated =
                    changed
                        .to_string()
                        .replacen(r#""extra key":"#, &format!(r#""{key}":"#), 1);
                cases.push((format!("repeat {field}"), repeated.into_bytes()));
                damage_fields(root, value, &field, cases);
            }
        }
        _ => {}
    }
}

/// The command boundary turns a worker panic into a fault. It must still fail this test.
fn refused<T>(db: &Db, before: &[String], case: &str, result: Result<T, AppError>) -> bool {
    let Err(error) = result else { return false };
    assert_eq!(everything(db), before, "seed {SEED} {case}: {error}");
    assert!(
        !matches!(error, AppError::Fault(_)),
        "seed {SEED} {case}: {error}"
    );
    true
}

async fn histories(google: &Arc<FakeGoogle>, random: &mut Random) {
    for (format, sample) in uigf::tests::samples() {
        let pc = Pc::signed_in(google);
        earlier_history(&pc.db);
        let mut cases = damage_bytes(sample.as_bytes(), random, 12);
        let root: Value = serde_json::from_str(&sample).unwrap();
        damage_fields(&root, &root, "", &mut cases);
        let mut errors = 0;
        for (change, bytes) in &cases {
            let path = pc.dir.file("incoming.json", bytes);
            let before = everything(&pc.db);
            let result =
                ops::import_file(&pc.db, &pc.banners, path.to_string_lossy().into_owned()).await;
            let case = format!("{format} {change}");
            errors += usize::from(refused(&pc.db, &before, &case, result));
        }
        println!("{format}: {errors} refused of {}", cases.len());
    }
}

fn safety_copies(google: &Arc<FakeGoogle>, random: &mut Random) {
    let pc = Pc::signed_in(google);
    let db = &pc.db;
    save(db, 0, 3);
    pc.save_pulls(1..4);
    let copy = db.create_safety_copy().unwrap();
    let path = pc.dir.join(format!("backups/{}.db", copy.id));
    let original = fs::read(&path).unwrap();
    earlier_history(db);
    let mut cases = Vec::new();
    // One of the two copies of this UID no longer agrees with the other (table vs index).
    let mut changed = original.clone();
    let uid = b"100000001";
    let at = changed
        .windows(uid.len())
        .rposition(|part| part == uid)
        .unwrap();
    changed[at + random.below(uid.len())] ^= 1;
    cases.push(("indexed UID".to_owned(), changed));
    for sql in [
        "DELETE FROM items",
        "DELETE FROM accounts",
        "UPDATE items SET game = 'nap'",
        "ALTER TABLE accounts DROP COLUMN nickname",
        "ALTER TABLE accounts RENAME COLUMN nickname TO nickname_copy;
         ALTER TABLE accounts ADD COLUMN nickname INTEGER NOT NULL DEFAULT 0",
    ] {
        fs::write(&path, &original).unwrap();
        Connection::open(&path)
            .unwrap()
            .execute_batch(&format!("PRAGMA foreign_keys=OFF; {sql}"))
            .unwrap();
        cases.push((sql.to_owned(), fs::read(&path).unwrap()));
    }
    let mut repeated = original.clone();
    repeated.splice(0..0, original[..16].iter().copied());
    cases.push(("repeated database signature".into(), repeated));
    let broken = cases.len();
    cases.extend(damage_bytes(&original, random, 12));
    let mut errors = 0;
    for (index, (change, bytes)) in cases.iter().enumerate() {
        fs::write(&path, bytes).unwrap();
        let before = everything(db);
        let result = db.restore_safety_copy(&copy.id);
        if refused(db, &before, change, result) {
            errors += 1;
        } else {
            assert!(
                index >= broken,
                "seed {SEED} accepted broken copy: {change}"
            );
            assert_eq!(pc.pulls(), 3, "seed {SEED} {change}");
            assert_eq!(
                db.pulls_for("hk4e", "1").unwrap().len(),
                3,
                "seed {SEED} {change}"
            );
        }
    }
    println!("Safety copy: {errors} refused of {}", cases.len());
}

async fn backups(google: &Arc<FakeGoogle>, random: &mut Random) {
    let pc = Pc::signed_in(google);
    earlier_history(&pc.db);
    let mut cases = damage_bytes(STORED_TWICE, random, 2);
    // The sealed format is binary. Change, omit or repeat its version byte.
    for (change, replacement) in [
        ("type", &[0xff][..]),
        ("missing", &[]),
        ("repeat", &[STORED_TWICE[4]; 2]),
    ] {
        let mut bytes = STORED_TWICE.to_vec();
        bytes.splice(4..5, replacement.iter().copied());
        cases.push((change.to_owned(), bytes));
    }
    for (change, bytes) in &cases {
        let file = google.state.lock().unwrap().store(
            "wishtory-backup-20261220T000000Z.wshb",
            bytes.clone(),
            Value::Null,
        );
        let before = everything(&pc.db);
        let result = pc.restore(&file.id, None).await;
        assert!(
            refused(&pc.db, &before, change, result),
            "seed {SEED} accepted broken backup: {change}"
        );
    }
    println!("Sealed: {} refused", cases.len());
}

#[tokio::test]
async fn damaged_files_leave_every_row_in_place_when_refused() {
    let start = Instant::now();
    let google = google().await;
    let mut random = Random::new(SEED);
    safety_copies(&google, &mut random);
    histories(&google, &mut random).await;
    backups(&google, &mut random).await;
    println!("Seed {SEED} in {:?}", start.elapsed());
}
