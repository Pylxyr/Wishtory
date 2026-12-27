use super::{App, AppError, Arc, Folder, ImportProgress, Mutex};
use std::{
    fs,
    io::Write,
    time::{Duration, Instant},
};

const ROW: &str = r#"{"gacha_type":"301","time":"2025-01-01 00:00:00","name":"Jean"}"#;

#[tokio::test]
async fn stopping_the_second_account_keeps_the_first_out_and_the_previous_undo_alive() {
    let dir = Folder::new("stop-second");
    let app = Arc::new(App::open(&dir.0).unwrap());
    let path = dir.0.join("history.json");
    let file = || path.display().to_string();
    fs::write(
        &path,
        format!(r#"{{"info":{{"uid":"800000001","uigf_version":"v3.0"}},"list":[{ROW}]}}"#),
    )
    .unwrap();
    let undo = app
        .import_file(file())
        .await
        .unwrap()
        .safety_copy_id
        .unwrap();
    let before = app.db.stamps().unwrap();
    fs::write(&path, format!(r#"{{"info":{{"version":"v4.2"}},"hk4e":[{{"uid":"800000002","list":[{ROW}]}},{{"uid":"800000003","list":[{ROW}]}}]}}"#)).unwrap();
    let turn = app.begin_import().unwrap();
    assert!(app.begin_import().is_err());
    let page = app.clone();
    let stopped = Arc::new(Mutex::new(None));
    let request = stopped.clone();
    let result = turn
        .read(file(), move |event| {
            if let ImportProgress::Reading { id, rows: 2, .. } = event {
                *request.lock().unwrap() = Some((id, Instant::now()));
                assert!(page.cancel_import(id));
                assert!(page.begin_import().is_err());
            }
        })
        .await;
    assert!(matches!(result, Err(AppError::Cancelled)), "{result:?}");
    let (old, when) = stopped.lock().unwrap().unwrap();
    println!("Stopped second account in {:?}", when.elapsed());
    assert_eq!(app.db.stamps().unwrap(), before);
    assert!(app.db.list_safety_copies().is_empty());
    assert_eq!(app.db.last_import().unwrap().safety_copy_id, undo);
    let page = app.clone();
    let saved = app
        .begin_import()
        .unwrap()
        .read(file(), move |event| {
            assert!(!page.cancel_import(old));
            if let ImportProgress::Saving { id, rows } = event {
                assert_eq!(rows, 2);
                assert!(!page.cancel_import(id));
            }
        })
        .await
        .unwrap();
    assert_eq!(saved.added, 2);
    assert_eq!(app.db.list_safety_copies().len(), 1);
    app.undo_import(saved.safety_copy_id.unwrap())
        .await
        .unwrap();
    assert_eq!(app.db.last_import().unwrap().safety_copy_id, undo);
    app.undo_import(undo).await.unwrap();
    assert!(app.list_accounts().await.unwrap().is_empty());
}

#[tokio::test]
async fn every_reader_counts_rows_while_an_account_is_still_in_flight() {
    let dir = Folder::new("stop-row");
    let app = Arc::new(App::open(&dir.0).unwrap());
    let path = dir.0.join("history.json");
    let rows = vec![ROW; 20_000].join(",");
    for (format, text) in [
        (
            "UIGF v4",
            format!(
                r#"{{"info":{{"version":"v4.2"}},"hk4e":[{{"uid":"800000002","list":[{rows}]}}]}}"#
            ),
        ),
        (
            "UIGF v3",
            format!(r#"{{"info":{{"uid":"800000002","uigf_version":"v3.0"}},"list":[{rows}]}}"#),
        ),
        (
            "SRGF",
            format!(r#"{{"info":{{"uid":"800000002","srgf_version":"v1.0"}},"list":[{rows}]}}"#),
        ),
        (
            "Paimon",
            format!(r#"{{"wish-uid":"800000002","wish-counter-standard":{{"pulls":[{rows}]}}}}"#),
        ),
    ] {
        fs::write(&path, text).unwrap();
        let stopped = Arc::new(Mutex::new(None));
        let request = stopped.clone();
        let page = app.clone();
        let result = app
            .begin_import()
            .unwrap()
            .read(path.display().to_string(), move |event| {
                if let ImportProgress::Reading {
                    id,
                    bytes,
                    rows: 1..20_000,
                } = event
                {
                    assert!(bytes > 0);
                    *request.lock().unwrap() = Some(Instant::now());
                    assert!(page.cancel_import(id));
                }
            })
            .await;
        assert!(
            matches!(result, Err(AppError::Cancelled)),
            "{format}: {result:?}"
        );
        let delay = stopped.lock().unwrap().unwrap().elapsed();
        println!("Stopped {format} in {delay:?}");
        assert!(delay < Duration::from_secs(1));
        assert!(app.db.last_import().is_none());
        assert!(app.list_accounts().await.unwrap().is_empty());
    }
}

/// The page runs separately from the blocking reader. Stop while the index
/// is still being built, then during the processing of one full account.
#[tokio::test]
#[ignore = "writes a 129 MiB file and a 200,000-row file, run alone in release"]
async fn stop_large_import_from_the_page() {
    let dir = Folder::new("stop-large");
    let app = App::open(&dir.0).unwrap();
    let path = dir.0.join("large.json");
    for indexed in [true, false] {
        let mut file = std::io::BufWriter::new(fs::File::create(&path).unwrap());
        write!(
            file,
            r#"{{"info":{{"version":"v4.2"}},"hk4e":[{{"uid":"800000001","list":["#
        )
        .unwrap();
        if indexed {
            write!(file, "{ROW}").unwrap();
            let padding = vec![b' '; 1024 * 1024];
            for _ in 0..65 {
                file.write_all(&padding).unwrap();
            }
            write!(file, r#"]}},{{"uid":"800000002","list":[{ROW}"#).unwrap();
            for _ in 0..64 {
                file.write_all(&padding).unwrap();
            }
        } else {
            for n in 0..200_000 {
                if n != 0 {
                    file.write_all(b",").unwrap();
                }
                let time = crate::clock::format(1_650_000_000 + n);
                write!(
                    file,
                    r#"{{"gacha_type":"301","time":"{time}","name":"Jean"}}"#
                )
                .unwrap();
            }
        }
        file.write_all(b"]}]}").unwrap();
        file.flush().unwrap();
        drop(file);
        let (send, mut receive) = tokio::sync::mpsc::unbounded_channel();
        let read = app
            .begin_import()
            .unwrap()
            .read(path.display().to_string(), move |event| {
                let _ = send.send(event);
            });
        let cancel = async {
            while let Some(ImportProgress::Reading { id, bytes, rows }) = receive.recv().await {
                if (indexed && bytes > 0) || (!indexed && rows == 200_000) {
                    if indexed {
                        assert!(bytes < crate::uigf::MAX_IMPORT_BYTES);
                    } else {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                    let at = Instant::now();
                    assert!(app.cancel_import(id));
                    return (at, bytes, rows);
                }
            }
            panic!("no count while reading");
        };
        let (result, (at, bytes, rows)) = tokio::join!(read, cancel);
        assert!(matches!(result, Err(AppError::Cancelled)), "{result:?}");
        let delay = at.elapsed();
        println!("Stopped at {bytes} bytes, {rows} rows in {delay:?}");
        assert!(delay < Duration::from_secs(1));
        assert!(app.db.last_import().is_none());
        assert!(app.list_accounts().await.unwrap().is_empty());
    }
}
