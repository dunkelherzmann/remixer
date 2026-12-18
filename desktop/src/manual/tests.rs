use super::*;
use crate::job::JobView;
use crate::ui_test::{click, find, frame};
use hrx_core::model::Step;

/// The fake backend's first job of songs (not a recording).
fn songs_job(b: &dyn Backend) -> u64 {
    (1..=9)
        .find(|id| {
            b.job(*id)
                .is_ok_and(|j| j.kind == hrx_core::model::JobKind::TagTracks)
        })
        .expect("a job of songs")
}

fn job_view(step: Step) -> JobView {
    JobView {
        step: Some(step),
        ..Default::default()
    }
}

#[test]
fn edit_tags_opens_from_find_album_and_apply_keeps_the_draft_for_review() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let mut view = job_view(Step::Release);
    let ctx = egui::Context::default();
    assert!(click(&ctx, "Edit Tags…", |ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    }));
    let editor = view.edit_tags.as_mut().expect("Edit Tags… opens");
    assert!(!editor.values.songs.is_empty());
    editor.draft.shared.album = FieldEdit::Set("Tidewater Songs".into());
    let output = frame(&ctx, vec![], &mut |ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    });
    assert!(find(&output, "▾  Album details").is_some());
    let n = backend.manual_values(id).unwrap().songs.len();
    assert!(find(&output, &format!("Sets {}", model::songs(n))).is_some());
    // Each change is kept with the job as it is made.
    assert_eq!(
        backend.job(id).unwrap().manual.unwrap().shared.album,
        FieldEdit::Set("Tidewater Songs".into())
    );
    assert!(click(&ctx, "Apply", |ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    }));
    assert!(view.edit_tags.is_none());
    assert_eq!(view.step, Some(Step::Tags));
    let output = frame(&ctx, vec![], &mut |ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    });
    assert!(
        find(&output, "Choose an album before writing tags.").is_none(),
        "a job tagged by hand needs no album"
    );
    assert!(find(&output, "Write Tags").is_some());
}

#[test]
fn cancel_puts_back_the_draft_as_it_was_when_edit_tags_opened() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let mut first = ManualDraft::default();
    first.shared.genre = FieldEdit::Remove;
    backend.start_manual(id, vec![]).unwrap();
    backend.set_manual(id, first.clone()).unwrap();
    let mut view = job_view(Step::Release);
    view.edit_tags = Some(Editor::open(backend.as_ref(), id).unwrap());
    let ctx = egui::Context::default();
    view.edit_tags.as_mut().unwrap().draft.shared.album = FieldEdit::Set("Typo".into());
    frame(&ctx, vec![], &mut |ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    });
    assert_eq!(
        backend.job(id).unwrap().manual.unwrap().shared.album,
        FieldEdit::Set("Typo".into())
    );
    assert!(click(&ctx, "Cancel", |ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    }));
    assert!(view.edit_tags.is_none());
    assert_eq!(backend.job(id).unwrap().manual.unwrap(), first);
}

#[test]
fn a_job_tagged_by_hand_opens_in_edit_tags_and_can_go_back_to_finding_its_album() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    backend.start_manual(id, vec![]).unwrap();
    let mut view = JobView::default();
    let ctx = egui::Context::default();
    frame(&ctx, vec![], &mut |ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    });
    assert!(
        view.edit_tags.is_some(),
        "the draft opens where it was left"
    );
    assert!(click(&ctx, "Job", |ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    }));
    assert!(click(&ctx, "Find album automatically", |ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    }));
    assert!(backend.job(id).unwrap().manual.is_none());
    assert!(view.edit_tags.is_none());
    assert_eq!(view.step, Some(Step::Release));
}

#[test]
fn a_picked_picture_becomes_the_cover_and_a_bad_one_leaves_it() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let mut editor = Editor::open(backend.as_ref(), id).unwrap();
    let dir = std::env::temp_dir().join(format!("hrx-edit-tags-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let missing = dir.join("missing.png");
    editor.pick(backend.as_ref(), &missing);
    assert_eq!(editor.draft.cover, CoverEdit::Keep);
    assert!(editor
        .message
        .as_deref()
        .unwrap()
        .ends_with("The cover is kept as it was."));
    let png = dir.join("cover.png");
    image::RgbaImage::new(4, 4).save(&png).unwrap();
    editor.pick(backend.as_ref(), &png);
    assert_eq!(editor.draft.cover, CoverEdit::Picked);
    assert_eq!(
        backend.job(id).unwrap().manual.unwrap().cover,
        CoverEdit::Picked
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn album_details_fold_to_their_heading_and_unfold_again() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let mut view = job_view(Step::Release);
    view.edit_tags = Some(Editor::open(backend.as_ref(), id).unwrap());
    let ctx = egui::Context::default();
    let mut draw = |ui: &mut Ui| {
        view.show(ui, backend.as_ref(), None, id).unwrap();
    };
    let output = frame(&ctx, vec![], &mut draw);
    assert!(
        find(&output, "Album artist").is_some(),
        "unfolded where there is room"
    );
    assert!(click(&ctx, "▾  Album details", &mut draw));
    let output = frame(&ctx, vec![], &mut draw);
    assert!(find(&output, "Album artist").is_none());
    assert!(find(&output, "Title").is_some(), "the songs stay");
    assert!(click(&ctx, "▸  Album details", &mut draw));
    let output = frame(&ctx, vec![], &mut draw);
    assert!(find(&output, "Album artist").is_some());
}

#[test]
fn the_open_form_and_the_footer_stay_inside_a_narrow_window() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    for width in [1000., 760., 560.] {
        let mut editor = Editor::open(backend.as_ref(), id).unwrap();
        editor.album_open = Some(true);
        let ctx = egui::Context::default();
        let output = frame(&ctx, vec![], &mut |ui| {
            ui.allocate_ui(egui::vec2(width, 640.), |ui| {
                editor.show(ui, backend.as_ref()).unwrap();
            });
        });
        let mut names: Vec<&str> = model::Shared::ALL.iter().map(|f| f.label()).collect();
        names.extend(["Apply", "Cancel", "Length", "Choose Picture…"]);
        for name in names {
            let right = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == name => {
                        Some(t.visual_bounding_rect().max.x)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{name} is drawn at {width}"));
            assert!(right <= width + 0.5, "{name} ends at {right}, past {width}");
        }
    }
}
