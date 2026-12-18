//! The app's data (R15): settings, the queue, History, the Trash, backups and crash reports survive restarts,
//! killed writes, corrupt files and older backups (spec §8, §11, §12).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use hrx_core::model::{Done, Hints, HistoryEntry, Job, JobKind, JobState, Settings, TrashedBy};
use hrx_core::store::{HistoryRecord, Store, StoreError};
use hrx_core::tags::OldTags;

/// A fresh, empty folder for one test, removed again by [`Dir`]'s drop.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("hrx-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn job(id: u64, title: &str) -> Job {
    Job {
        id,
        kind: JobKind::TagTracks,
        title: title.into(),
        subtitle: "The Beatles · 6 tracks".into(),
        files: vec![],
        hints: Hints::default(),
        state: JobState::Waiting,
        paused: false,
        split_points: vec![],
        end_ms: None,
        cue_titles: None,
        manual: None,
        album_timings: false,
        hand_points: false,
        release_id: None,
        tracklist_only: false,
        added_ms: id.saturating_add(1_000),
    }
}

fn record(
    id: u64,
    title: &str,
    written: Vec<String>,
    old: Vec<(String, OldTags)>,
) -> HistoryRecord {
    HistoryRecord {
        entry: HistoryEntry {
            id,
            title: title.into(),
            artist: "Joni Mitchell".into(),
            what: Done::TaggedInPlace { tracks: 1 },
            when_ms: 5_000 + id,
            folder: "Music/Joni Mitchell/Blue (1971)/".into(),
            undone_ms: None,
        },
        written,
        in_place: old,
        cue: None,
    }
}

fn old_tags() -> OldTags {
    OldTags::Around {
        head: vec![b'I', b'D', b'3', 0, 255],
        tail: vec![1, 2, 3],
        audio_len: 1234,
        audio_sum: 99,
    }
}

#[test]
fn a_fresh_store_starts_with_the_default_settings_and_nothing_else() {
    let dir = Dir::new("fresh");
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.settings(), &Settings::default());
    assert!(store.queue().is_empty());
    assert!(store.history().is_empty());
    assert!(store.trash().is_empty());
    assert!(store.crash_reports().is_empty());
}

#[test]
fn everything_saved_is_there_after_a_restart() {
    let dir = Dir::new("restart");
    let mut store = Store::open(dir.path()).unwrap();
    let settings = Settings {
        padding_ms: 800,
        wifi_only: true,
        ..Settings::default()
    };
    store.set_settings(settings.clone()).unwrap();
    let a = store.new_id().unwrap();
    let b = store.new_id().unwrap();
    store
        .save_queue(vec![job(a, "Rumours"), job(b, "Abbey Road")])
        .unwrap();
    let h = store.new_id().unwrap();
    store
        .add_history(record(
            h,
            "Blue",
            vec![],
            vec![("/music/a.mp3".into(), old_tags())],
        ))
        .unwrap();
    drop(store);

    let mut store = Store::open(dir.path()).unwrap();
    assert_eq!(store.settings(), &settings);
    assert_eq!(
        store
            .queue()
            .iter()
            .map(|j| j.title.as_str())
            .collect::<Vec<_>>(),
        ["Rumours", "Abbey Road"]
    );
    assert_eq!(store.history().len(), 1);
    let kept = store.history_record(h).unwrap();
    assert_eq!(
        kept.in_place,
        vec![("/music/a.mp3".to_string(), old_tags())]
    );
    // Ids are never reused, across restarts too.
    assert!(store.new_id().unwrap() > h);
}

#[test]
fn settings_out_of_range_are_refused_and_not_saved() {
    let dir = Dir::new("bad-setting");
    let mut store = Store::open(dir.path()).unwrap();
    let err = store
        .set_settings(Settings {
            best_match_level: 10,
            ..Settings::default()
        })
        .unwrap_err();
    assert!(err.to_string().contains("Best match level"), "{err}");
    assert_eq!(
        Store::open(dir.path()).unwrap().settings(),
        &Settings::default()
    );
}

#[test]
fn history_is_newest_first_and_undo_is_remembered() {
    let dir = Dir::new("history");
    let mut store = Store::open(dir.path()).unwrap();
    store
        .add_history(record(1, "Blue", vec![], vec![]))
        .unwrap();
    store
        .add_history(record(2, "Court and Spark", vec![], vec![]))
        .unwrap();
    assert_eq!(
        store.history().iter().map(|e| e.id).collect::<Vec<_>>(),
        [2, 1]
    );
    store.mark_undone(1, 9_999).unwrap();
    let store = Store::open(dir.path()).unwrap();
    let blue = store.history().into_iter().find(|e| e.id == 1).unwrap();
    assert_eq!(blue.undone_ms, Some(9_999));
    assert!(!blue.can_undo());
    assert!(matches!(
        store.history_record(7),
        Err(StoreError::NotFound(7))
    ));
}

#[test]
fn the_trash_restores_deletes_forever_and_empties() {
    let dir = Dir::new("trash");
    let music = dir.path().join("Music/Blue");
    fs::create_dir_all(&music).unwrap();
    let a = music.join("01 All I Want.mp3");
    let b = music.join("02 My Old Man.mp3");
    fs::write(&a, b"aaaa").unwrap();
    fs::write(&b, b"bbbbbb").unwrap();
    let mut store = Store::open(dir.path().join("app")).unwrap();

    let t = store
        .move_to_trash(
            "Blue",
            TrashedBy::Undo { history_id: 3 },
            &[a.clone(), b.clone()],
            77,
        )
        .unwrap();
    assert!(!a.exists() && !b.exists());
    let item = &store.trash()[0];
    assert_eq!(
        (item.id, item.files, item.bytes, item.when_ms),
        (t, 2, 10, 77)
    );
    assert_eq!(item.folder, music.to_string_lossy());

    // The Trash survives a restart, and Restore puts the files back as they were.
    let mut store = Store::open(dir.path().join("app")).unwrap();
    store.restore(&[t]).unwrap();
    assert_eq!(fs::read(&a).unwrap(), b"aaaa");
    assert_eq!(fs::read(&b).unwrap(), b"bbbbbb");
    assert!(store.trash().is_empty());

    // Restore refuses, changing nothing, when another file now has that name.
    let t = store
        .move_to_trash("Blue", TrashedBy::Deleted, std::slice::from_ref(&a), 78)
        .unwrap();
    fs::write(&a, b"new").unwrap();
    assert!(matches!(store.restore(&[t]), Err(StoreError::InTheWay(_))));
    assert_eq!(fs::read(&a).unwrap(), b"new");
    assert_eq!(store.trash().len(), 1);

    store.delete_forever(&[t]).unwrap();
    assert!(store.trash().is_empty());
    let t1 = store
        .move_to_trash("A", TrashedBy::Deleted, std::slice::from_ref(&a), 79)
        .unwrap();
    let t2 = store
        .move_to_trash("B", TrashedBy::Deleted, std::slice::from_ref(&b), 80)
        .unwrap();
    assert_ne!(t1, t2);
    store.empty_trash().unwrap();
    assert!(store.trash().is_empty());
    assert_eq!(
        fs::read_dir(dir.path().join("app/trash")).unwrap().count(),
        1,
        "only trash.json is left"
    );
}

#[test]
fn a_corrupt_data_file_is_an_error_naming_it_never_an_empty_app() {
    let dir = Dir::new("corrupt");
    let mut store = Store::open(dir.path()).unwrap();
    store.save_queue(vec![job(1, "Rumours")]).unwrap();
    drop(store);
    let queue = dir.path().join("data/queue.json");
    let mut bytes = fs::read(&queue).unwrap();
    bytes.truncate(bytes.len() / 2);
    fs::write(&queue, bytes).unwrap();

    let err = Store::open(dir.path()).unwrap_err();
    assert!(matches!(err, StoreError::Unreadable { .. }), "{err:?}");
    let message = err.to_string();
    assert!(
        message.contains("queue") && message.contains("queue.json"),
        "{message}"
    );
    // The broken file is left as it was, for the user or a restore to deal with.
    assert!(fs::metadata(&queue).unwrap().len() > 0);
}

#[test]
fn a_file_from_a_newer_app_is_refused_by_name() {
    let dir = Dir::new("newer");
    fs::create_dir_all(dir.path().join("data")).unwrap();
    fs::write(
        dir.path().join("data/settings.json"),
        r#"{"format":99,"data":{}}"#,
    )
    .unwrap();
    let err = Store::open(dir.path()).unwrap_err();
    assert!(matches!(err, StoreError::Newer { .. }), "{err:?}");
    assert!(err.to_string().contains("settings.json"), "{err}");
}

#[test]
fn a_write_cut_short_leaves_the_last_good_file() {
    let dir = Dir::new("cut-short");
    let mut store = Store::open(dir.path()).unwrap();
    store.save_queue(vec![job(1, "Rumours")]).unwrap();
    drop(store);
    // What a write killed before its rename leaves behind: a half-written temporary file.
    fs::write(
        dir.path().join("data/queue.json.tmp"),
        br#"{"format":1,"data":[{"id":2,"#,
    )
    .unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.queue()[0].title, "Rumours");
    assert!(!dir.path().join("data/queue.json.tmp").exists());
}

/// Not a test of its own: the child process [`a_killed_write_never_loses_data`] starts and kills. It saves the queue
/// over and over, each time with one more job, until it is killed.
#[test]
#[ignore]
fn keeps_writing_until_killed() {
    let Ok(dir) = std::env::var("HRX_STORE_CHILD_DIR") else {
        return;
    };
    let mut store = Store::open(&dir).unwrap();
    let mut jobs = store.queue().to_vec();
    loop {
        let id = store.new_id().unwrap();
        // Big jobs, so a write takes long enough to be killed in the middle.
        let mut j = job(id, &"x".repeat(20_000));
        j.subtitle = format!("job {id}");
        jobs.push(j);
        store.save_queue(jobs.clone()).unwrap();
    }
}

#[test]
fn a_killed_write_never_loses_data() {
    let dir = Dir::new("killed");
    let exe = std::env::current_exe().unwrap();
    let mut last = 0;
    for round in 0..24 {
        let mut child = Command::new(&exe)
            .args([
                "--exact",
                "keeps_writing_until_killed",
                "--ignored",
                "--nocapture",
            ])
            .env("HRX_STORE_CHILD_DIR", dir.path())
            .spawn()
            .unwrap();
        // Let it write for a while (a different time each round), then kill it mid-write.
        let until = Instant::now() + Duration::from_millis(120 + (round * 37) % 110);
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        child.kill().unwrap();
        child.wait().unwrap();

        let store = Store::open(dir.path()).expect("the data survives a killed write");
        let queue = store.queue();
        // Every job saved before is still there, in order, each one whole.
        assert!(
            queue.len() >= last,
            "round {round}: {} jobs, had {last}",
            queue.len()
        );
        for (i, j) in queue.iter().enumerate() {
            assert_eq!(j.title.len(), 20_000, "round {round}, job {i}");
            assert_eq!(j.subtitle, format!("job {}", j.id));
        }
        let mut ids: Vec<_> = queue.iter().map(|j| j.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), queue.len(), "no id used twice");
        last = queue.len();
    }
    assert!(last > 0, "the child wrote something");
}

#[test]
fn a_backup_restores_everything_and_ids_never_go_back() {
    let dir = Dir::new("backup");
    let mut store = Store::open(dir.path().join("app")).unwrap();
    store
        .set_settings(Settings {
            padding_ms: 1_000,
            ..Settings::default()
        })
        .unwrap();
    let a = store.new_id().unwrap();
    store.save_queue(vec![job(a, "Rumours")]).unwrap();
    let h = store.new_id().unwrap();
    store
        .add_history(record(
            h,
            "Blue",
            vec![],
            vec![("/m/a.mp3".into(), old_tags())],
        ))
        .unwrap();
    fs::create_dir_all(store.cache_dir()).unwrap();
    fs::write(store.cache_dir().join("answer"), b"cached answer").unwrap();
    let backup = dir.path().join("backup.hrxbackup");
    store.back_up_to(&backup).unwrap();

    // Later changes, then Restore from Backup brings the backup's data back.
    store.set_settings(Settings::default()).unwrap();
    store.save_queue(vec![]).unwrap();
    let h = store.new_id().unwrap();
    store
        .add_history(record(h, "Hejira", vec![], vec![]))
        .unwrap();
    fs::remove_dir_all(store.cache_dir()).unwrap();
    let before = store.new_id().unwrap();
    store.restore_backup_from(&backup).unwrap();

    for store in [&store, &Store::open(dir.path().join("app")).unwrap()] {
        assert_eq!(store.settings().padding_ms, 1_000);
        assert_eq!(store.queue()[0].title, "Rumours");
        assert_eq!(
            store
                .history()
                .iter()
                .map(|e| e.title.as_str())
                .collect::<Vec<_>>(),
            ["Blue"]
        );
        let id = store.history()[0].id;
        assert_eq!(store.history_record(id).unwrap().in_place[0].1, old_tags());
        assert_eq!(
            fs::read(store.cache_dir().join("answer")).unwrap(),
            b"cached answer"
        );
    }
    // An id handed out after the backup is never handed out again.
    assert!(store.new_id().unwrap() > before);
}

#[test]
fn an_older_backup_restores_with_defaults_for_what_it_lacks() {
    let dir = Dir::new("older");
    // An app from before some settings existed saved only these.
    fs::create_dir_all(dir.path().join("old/data")).unwrap();
    fs::write(
        dir.path().join("old/data/settings.json"),
        r#"{"format":1,"data":{"padding_ms":700}}"#,
    )
    .unwrap();
    let old = Store::open(dir.path().join("old")).unwrap();
    let backup = dir.path().join("old.hrxbackup");
    old.back_up_to(&backup).unwrap();

    let mut store = Store::open(dir.path().join("app")).unwrap();
    let a = store.new_id().unwrap();
    store.save_queue(vec![job(a, "Rumours")]).unwrap();
    store.restore_backup_from(&backup).unwrap();
    assert_eq!(
        store.settings(),
        &Settings {
            padding_ms: 700,
            ..Settings::default()
        }
    );
    assert!(store.queue().is_empty());
}

#[test]
fn a_damaged_backup_is_refused_and_changes_nothing() {
    let dir = Dir::new("bad-backup");
    let mut store = Store::open(dir.path().join("app")).unwrap();
    store.save_queue(vec![job(1, "Rumours")]).unwrap();
    let backup = dir.path().join("b.hrxbackup");
    store.back_up_to(&backup).unwrap();

    let whole = fs::read(&backup).unwrap();
    let mut flipped = whole.clone();
    let mid = flipped.len() / 2;
    flipped[mid] ^= 0x20;
    for (name, bytes) in [
        ("cut short", whole[..whole.len() - 3].to_vec()),
        ("one byte changed", flipped),
        ("not a backup", b"hello".to_vec()),
    ] {
        fs::write(&backup, &bytes).unwrap();
        let err = store.restore_backup_from(&backup).unwrap_err();
        assert!(matches!(err, StoreError::BadBackup(_)), "{name}: {err:?}");
        assert_eq!(store.queue()[0].title, "Rumours", "{name}");
        assert_eq!(
            Store::open(dir.path().join("app")).unwrap().queue()[0].title,
            "Rumours",
            "{name}"
        );
    }
}

#[test]
fn a_restore_killed_midway_finishes_or_rolls_back_at_the_next_start() {
    let dir = Dir::new("restore-killed");
    let root = dir.path();
    let mut store = Store::open(root).unwrap();
    store.save_queue(vec![job(1, "Rumours")]).unwrap();
    drop(store);
    // Killed after moving the old data aside, before the new data took its place: the old comes back.
    fs::rename(root.join("data"), root.join("data.old")).unwrap();
    fs::create_dir_all(root.join("data.new")).unwrap();
    fs::write(root.join("data.new/queue.json"), b"{half").unwrap();
    assert_eq!(Store::open(root).unwrap().queue()[0].title, "Rumours");
    assert!(!root.join("data.new").exists() && !root.join("data.old").exists());
}

#[test]
fn crash_reports_are_kept_and_offered_until_dismissed() {
    let dir = Dir::new("crash");
    Store::record_crash(dir.path(), "panicked at core/src/split/mod.rs:10").unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let reports = store.crash_reports();
    assert_eq!(reports.len(), 1);
    assert!(reports[0].text.contains("split/mod.rs"));
    let shown = store.crash_reports();
    store.dismiss_crash_reports(&shown).unwrap();
    assert!(Store::open(dir.path()).unwrap().crash_reports().is_empty());
}

/// A backup made by hand in the container's format (core/src/store/backup.rs's doc), for crafted contents.
fn hand_made_backup(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"HRXBACKUP\n".to_vec();
    out.extend(1u32.to_le_bytes());
    for (path, bytes) in files {
        out.push(1);
        out.extend((path.len() as u32).to_le_bytes());
        out.extend(path.as_bytes());
        out.extend((bytes.len() as u64).to_le_bytes());
        out.extend(*bytes);
    }
    out.push(0);
    let sum = out.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    out.extend(sum.to_le_bytes());
    out
}

#[test]
fn a_backup_with_the_last_possible_id_is_refused_not_a_crash() {
    let dir = Dir::new("max-id");
    let mut store = Store::open(dir.path()).unwrap();
    store.save_queue(vec![job(1, "Rumours")]).unwrap();
    let queue =
        serde_json::to_vec(&serde_json::json!({"format": 1, "data": [job(u64::MAX, "Huge")]}))
            .unwrap();
    let ids = br#"{"format":1,"data":{"next":18446744073709551615}}"#;
    for files in [
        vec![("queue.json", queue.as_slice())],
        vec![("ids.json", ids.as_slice())],
    ] {
        let err = store.restore_backup(&hand_made_backup(&files)).unwrap_err();
        assert!(matches!(err, StoreError::BadBackup(_)), "{err:?}");
        assert_eq!(store.queue()[0].title, "Rumours");
    }
    assert_eq!(store.new_id().unwrap(), 2);
}

#[test]
fn a_move_to_the_trash_that_fails_puts_back_what_it_moved() {
    let dir = Dir::new("trash-fails");
    let a = dir.path().join("a.mp3");
    fs::write(&a, b"aaaa").unwrap();
    let mut store = Store::open(dir.path().join("app")).unwrap();
    // The second file is the first again: it is gone by the time its turn comes.
    let err = store
        .move_to_trash("Blue", TrashedBy::Deleted, &[a.clone(), a.clone()], 1)
        .unwrap_err();
    assert!(matches!(err, StoreError::Io { .. }), "{err:?}");
    assert_eq!(fs::read(&a).unwrap(), b"aaaa");
    assert!(store.trash().is_empty());
    assert!(Store::open(dir.path().join("app"))
        .unwrap()
        .trash()
        .is_empty());
}

#[test]
fn a_missing_trash_list_never_deletes_the_kept_files() {
    let dir = Dir::new("trash-list-gone");
    let a = dir.path().join("a.mp3");
    fs::write(&a, b"aaaa").unwrap();
    let mut store = Store::open(dir.path().join("app")).unwrap();
    let t = store
        .move_to_trash("A", TrashedBy::Deleted, std::slice::from_ref(&a), 1)
        .unwrap();
    drop(store);
    fs::remove_file(dir.path().join("app/trash/trash.json")).unwrap();
    let _ = Store::open(dir.path().join("app"));
    assert_eq!(
        fs::read(dir.path().join(format!("app/trash/{t}/0"))).unwrap(),
        b"aaaa"
    );
}

#[test]
fn restore_takes_a_file_already_back_as_restored() {
    let dir = Dir::new("trash-both");
    let a = dir.path().join("a.mp3");
    fs::write(&a, b"aaaa").unwrap();
    let mut store = Store::open(dir.path().join("app")).unwrap();
    let t = store
        .move_to_trash("A", TrashedBy::Deleted, std::slice::from_ref(&a), 1)
        .unwrap();
    // A copy between file systems killed before the original was removed leaves the same file in both places.
    fs::write(&a, b"aaaa").unwrap();
    store.restore(&[t]).unwrap();
    assert_eq!(fs::read(&a).unwrap(), b"aaaa");
    assert!(store.trash().is_empty());
}

#[test]
fn a_backup_naming_the_restore_mark_is_refused() {
    let dir = Dir::new("complete-mark");
    let mut store = Store::open(dir.path()).unwrap();
    let err = store
        .restore_backup(&hand_made_backup(&[("COMPLETE", b"")]))
        .unwrap_err();
    assert!(matches!(err, StoreError::BadBackup(_)), "{err:?}");
}

#[test]
fn dismissing_crash_reports_keeps_one_that_came_after_the_list() {
    let dir = Dir::new("crash-late");
    Store::record_crash(dir.path(), "first").unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let shown = store.crash_reports();
    Store::record_crash(dir.path(), "second").unwrap();
    store.dismiss_crash_reports(&shown).unwrap();
    let left = store.crash_reports();
    assert_eq!(
        left.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        ["second"]
    );
}

#[test]
fn restoring_two_items_from_the_same_place_refuses_and_keeps_both() {
    let dir = Dir::new("trash-twice");
    let a = dir.path().join("x.mp3");
    let mut store = Store::open(dir.path().join("app")).unwrap();
    fs::write(&a, b"first").unwrap();
    let t1 = store
        .move_to_trash("A", TrashedBy::Deleted, std::slice::from_ref(&a), 1)
        .unwrap();
    fs::write(&a, b"second").unwrap();
    let t2 = store
        .move_to_trash("A", TrashedBy::Deleted, std::slice::from_ref(&a), 2)
        .unwrap();
    assert!(matches!(
        store.restore(&[t1, t2]),
        Err(StoreError::InTheWay(_))
    ));
    assert!(!a.exists());
    assert_eq!(store.trash().len(), 2);
    store.restore(&[t1]).unwrap();
    assert_eq!(fs::read(&a).unwrap(), b"first");
    assert!(matches!(store.restore(&[t2]), Err(StoreError::InTheWay(_))));
    assert_eq!(fs::read(&a).unwrap(), b"first");
}

#[test]
fn a_restore_killed_halfway_can_be_done_again() {
    let dir = Dir::new("trash-half");
    let (a, b) = (dir.path().join("a.mp3"), dir.path().join("b.mp3"));
    fs::write(&a, b"aaaa").unwrap();
    fs::write(&b, b"bbbb").unwrap();
    let mut store = Store::open(dir.path().join("app")).unwrap();
    let t = store
        .move_to_trash("AB", TrashedBy::Deleted, &[a.clone(), b.clone()], 1)
        .unwrap();
    // What a Restore killed after its first file leaves: that file back, the other still kept, the item listed.
    fs::rename(dir.path().join(format!("app/trash/{t}/0")), &a).unwrap();
    let mut store = Store::open(dir.path().join("app")).unwrap();
    store.restore(&[t]).unwrap();
    assert_eq!(fs::read(&a).unwrap(), b"aaaa");
    assert_eq!(fs::read(&b).unwrap(), b"bbbb");
    assert!(store.trash().is_empty());
}

#[test]
fn a_move_killed_midway_leaves_no_tmp_file_after_the_next_start() {
    let dir = Dir::new("tmp-left");
    let music = dir.path().join("Music/Blue");
    fs::create_dir_all(&music).unwrap();
    let a = music.join("01 All I Want.mp3");
    fs::write(&a, b"aaaa").unwrap();
    let mine = music.join("notes.tmp");
    fs::write(&mine, b"the user's own").unwrap();
    let mut store = Store::open(dir.path().join("app")).unwrap();
    let t = store
        .move_to_trash("Blue", TrashedBy::Deleted, std::slice::from_ref(&a), 1)
        .unwrap();
    drop(store);
    // A Restore between file systems killed while copying back, and a move into the Trash killed the same way.
    let half = music.join(".hrx-move-01 All I Want.mp3");
    fs::write(&half, b"aa").unwrap();
    let kept_dir = dir.path().join("app/trash").join(t.to_string());
    let kept = fs::read_dir(&kept_dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let kept_tmp = kept.with_file_name(format!(
        ".hrx-move-{}",
        kept.file_name().unwrap().to_string_lossy()
    ));
    fs::write(&kept_tmp, b"a").unwrap();

    let mut store = Store::open(dir.path().join("app")).unwrap();
    assert!(!half.exists(), "the half-copied file is gone");
    assert!(!Path::new(&kept_tmp).exists());
    assert!(mine.exists(), "a file the app didn't make stays");
    store.restore(&[t]).unwrap();
    assert_eq!(fs::read(&a).unwrap(), b"aaaa");
}

#[test]
fn a_stale_data_old_doesnt_block_a_restore() {
    let dir = Dir::new("stale-old");
    let mut store = Store::open(dir.path().join("app")).unwrap();
    let backup = store.back_up().unwrap();
    store.restore_backup(&backup).unwrap();
    // What a restore whose last clean-up failed leaves behind.
    let old = dir.path().join("app/data.old");
    fs::create_dir_all(old.join("history")).unwrap();
    fs::write(old.join("settings.json"), b"{}").unwrap();
    store.restore_backup(&backup).unwrap();
    store.restore_backup(&backup).unwrap();
}

#[test]
fn clear_history_only_removes_selected_entries_and_reserves_their_ids() {
    let dir = Dir::new("clear-selected");
    let mut store = Store::open(dir.path()).unwrap();
    for id in 1..=3 {
        store
            .add_history(record(id, "Blue", vec![], vec![]))
            .unwrap();
    }
    store.mark_undone(1, 200).unwrap();
    store.clear_history(&[1, 3, 3, 90]).unwrap();
    store.clear_history(&[]).unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    assert_eq!(
        store.history().iter().map(|h| h.id).collect::<Vec<_>>(),
        [2]
    );
    assert!(matches!(
        store.history_record(3),
        Err(StoreError::NotFound(3))
    ));
    store.clear_history(&[2]).unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    assert!(store.history().is_empty());
    assert!(store.new_id().unwrap() > 3);
}
