//! Exercise the real backend with no network or private application key.
use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

use hrx_core::model::{AddWay, JobState};
use hrx_ffi::api::Backend;
use hrx_ffi::real::{real_backend, NetworkKind, NetworkWatch};

struct Offline;
impl NetworkWatch for Offline {
    fn network(&self) -> NetworkKind {
        NetworkKind::None
    }
}

fn recording(seconds: u32) -> Vec<u8> {
    let rate = 11_025u32;
    let size = seconds * rate * 2;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // PCM
    wav.extend(1u16.to_le_bytes()); // mono
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    for i in 0..size / 2 {
        let phase = i as f32 * std::f32::consts::TAU * 440.0 / rate as f32;
        wav.extend(((phase.sin() * 16000.0) as i16).to_le_bytes());
    }
    wav
}

fn open(dir: &std::path::Path) -> Arc<dyn Backend> {
    real_backend(
        dir.join("data").display().to_string(),
        dir.join("out").display().to_string(),
        String::new(),
        Arc::new(Offline),
    )
    .unwrap()
}

fn ready(dir: &std::path::Path) -> (Arc<dyn Backend>, u64) {
    let audio = dir.join("Mix.wav");
    let cue = dir.join("Mix.cue");
    let original = recording(42);
    let sheet = r#"FILE "Mix.wav" WAVE
  TRACK 01 AUDIO
    TITLE "Opening"
    INDEX 01 00:00:00
  TRACK 02 AUDIO
    TITLE "Finale"
    INDEX 01 00:20:15
"#;
    fs::write(&audio, &original).unwrap();
    fs::write(&cue, sheet).unwrap();
    let app = open(dir);
    app.add(vec![cue.display().to_string()], AddWay::SplitLongFile)
        .unwrap();
    let [id] = app.start().unwrap()[..] else {
        panic!("expected one job")
    };
    app.set_tracklist_only(id, true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let state = app.job(id).unwrap().state;
        match state {
            JobState::ReadyToWrite => break,
            JobState::Failed { .. } => panic!("CUE lookup failed: {state:?}"),
            _ => assert!(Instant::now() < deadline, "stuck in {state:?}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(app.split(id).unwrap().points[0].at_ms, 20_200);
    (app, id)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn unwritten_pipes_cannot_block_import_waveform_or_write() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let explicit = dir.join("pipe.cue");
    assert!(std::process::Command::new("mkfifo")
        .arg(&explicit)
        .status()
        .unwrap()
        .success());
    let importer = open(dir);
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let rejected = importer
            .add(vec![explicit.display().to_string()], AddWay::SplitLongFile)
            .is_err();
        drop(importer);
        let _ = send.send(rejected);
    });
    assert!(receive.recv_timeout(Duration::from_secs(3)).unwrap());
    let (app, id) = ready(dir);
    let audio = dir.join("Mix.wav");
    let saved = dir.join("original.wav");
    fs::rename(&audio, &saved).unwrap();
    assert!(std::process::Command::new("mkfifo")
        .arg(&audio)
        .status()
        .unwrap()
        .success());
    let reader = app.clone();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(reader.waveform(id, 0, 1000, 10));
    });
    let error = receive
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap_err();
    assert!(
        format!("{error:?}").contains("regular audio file"),
        "{error:?}"
    );
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(app.write(id, false).is_err());
    });
    assert!(receive.recv_timeout(Duration::from_secs(3)).unwrap());
    assert!(!dir.join("out/Music/Mix tracklist.txt").exists());
}

#[test]
fn replacing_a_reviewed_recording_blocks_writing_even_after_restart() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let (app, id) = ready(dir);
    let path = dir.join("Mix.wav");
    fs::rename(&path, dir.join("reviewed.wav")).unwrap();
    let longer = recording(65);
    fs::write(&path, &longer).unwrap();
    assert!(app.write(id, false).is_err());
    drop(app);
    let reopened = open(dir);
    assert!(reopened.write(id, false).is_err());
    assert!(reopened.history().is_empty());
    assert!(!dir.join("out/Music/Mix tracklist.txt").exists());
    assert_eq!(fs::read(path).unwrap(), longer);
}

#[test]
fn restart_forgets_finished_job_and_keeps_tracklist_and_both_inputs() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let (app, id) = ready(dir);
    let audio = dir.join("Mix.wav");
    let cue = dir.join("Mix.cue");
    let original = fs::read(&audio).unwrap();
    let sheet = fs::read_to_string(&cue).unwrap();
    let result = app.write(id, false).unwrap();
    drop(app);
    let output = dir.join("out/Music/Mix tracklist.txt");
    assert_eq!(
        fs::read_to_string(&output).unwrap(),
        "00:00 Opening\n00:20 Finale\n"
    );
    let reopened = open(dir);
    assert!(reopened.history().is_empty());
    assert!(reopened.queue().groups.is_empty());
    assert!(reopened.undo(result.history_id).is_err());
    assert!(output.try_exists().unwrap());
    assert_eq!(fs::read(audio).unwrap(), original);
    assert_eq!(fs::read_to_string(cue).unwrap(), sheet);
}

#[test]
fn retry_after_moving_an_existing_tracklist() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let (app, id) = ready(dir);
    let output = dir.join("out/Music/Mix tracklist.txt");
    fs::create_dir_all(output.parent().unwrap()).unwrap();
    fs::write(&output, b"unrelated").unwrap();
    let reviewed = app.export_tracklist(id).unwrap();
    assert!(app.write(id, false).is_err());
    assert_eq!(fs::read(&output).unwrap(), b"unrelated");
    fs::rename(&output, dir.join("previous.txt")).unwrap();
    app.write(id, false).unwrap();
    assert_eq!(fs::read_to_string(output).unwrap(), reviewed);
}

#[test]
fn replacing_a_recording_rejects_an_open_manual_draft() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let path = dir.join("Mix.wav");
    fs::write(&path, recording(42)).unwrap();
    let app = open(dir);
    app.pause_all();
    app.add(vec![path.display().to_string()], AddWay::SplitLongFile)
        .unwrap();
    let id = app.start().unwrap()[0];
    let draft = app.split(id).unwrap();
    assert_eq!(draft.length_ms, 42000);
    let before = app.job(id).unwrap();
    fs::rename(&path, dir.join("old.wav")).unwrap();
    fs::write(&path, recording(20)).unwrap();
    assert!(app.set_manual_cuts(id, draft, vec![30000], vec![]).is_err());
    assert_eq!(app.job(id).unwrap(), before);
    assert!(!app.split(id).unwrap().can_undo);
}
