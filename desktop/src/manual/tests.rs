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
        crate::theme::configure(&ctx);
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

#[test]
fn rows_lengths_and_apply_end_at_the_headers_right_edge() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    // At 400 points high the rows scroll, so the scroll bar takes its width.
    for (width, height, open) in [
        (1000., 640., true),
        (1000., 400., true),
        (1000., 640., false),
        (720., 400., false),
    ] {
        let mut editor = Editor::open(backend.as_ref(), id).unwrap();
        editor.album_open = Some(open);
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let mut draw = |ui: &mut Ui| {
            ui.allocate_ui(egui::vec2(width, height), |ui| {
                editor.show(ui, backend.as_ref()).unwrap();
            });
        };
        frame(&ctx, vec![], &mut draw);
        let output = frame(&ctx, vec![], &mut draw);
        let right = |pred: &dyn Fn(&str) -> bool| {
            output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) if pred(t.galley.text()) => {
                        Some(t.visual_bounding_rect().max.x)
                    }
                    _ => None,
                })
                .fold(f32::MIN, f32::max)
        };
        // Number from…'s text ends 8 points inside its button; a digit's glyph may overhang its cell by a point.
        let edge = right(&|t| t == "Number from…") + 8.;
        let length = right(&|t| t == "Length");
        let values = right(&|t| t.len() <= 5 && t.contains(':'));
        // Apply's text is centred in a button 125 points wide.
        let apply = find(&output, "Apply").map_or(0., |c| c.x + 62.5);
        assert!(values > 0. && apply > 0., "drawn at {width}");
        for (name, x) in [("Length", length), ("lengths", values), ("Apply", apply)] {
            assert!(
                x <= width + 1.5 && (x - edge).abs() <= 9.,
                "{name} ends at {x}, Number from… at {edge} ({width}, open {open})"
            );
        }
    }
}

#[test]
fn the_details_fold_or_shrink_where_three_whole_rows_would_not_fit() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let rows_under = |width: f32, height: f32, opened: Option<bool>| {
        let mut editor = Editor::open(backend.as_ref(), id).unwrap();
        editor.album_open = opened;
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        for _ in 0..4 {
            frame(&ctx, vec![], &mut |ui| {
                ui.allocate_ui(egui::vec2(width, height), |ui| {
                    editor.show(ui, backend.as_ref()).unwrap();
                });
            });
        }
        let output = frame(&ctx, vec![], &mut |ui| {
            ui.allocate_ui(egui::vec2(width, height), |ui| {
                editor.show(ui, backend.as_ref()).unwrap();
            });
        });
        let apply = find(&output, "Apply").expect("Apply is drawn");
        assert!(
            apply.y + 14. <= height + 0.5,
            "Apply at {} in {height}",
            apply.y
        );
        let open = editor.album_open.unwrap_or(!editor.fit.too_short);
        let row = editor.fit.row;
        (open, editor.fit.cap, row)
    };
    let (open, cap, row) = rows_under(1000., 640., None);
    assert!(
        open && cap.is_none() && row > 20.,
        "room for the form and three rows"
    );
    // The first view and opening by hand take the same test: whole rows of fields above three song rows. (At 1000
    // wide the cover's buttons sit beside the first row's end, so the first view there opens whole or folded.)
    for opened in [None, Some(true)] {
        let (open, cap, _) = rows_under(728., 480., opened);
        assert!(
            open && cap.is_some(),
            "{opened:?}: they scroll in less height"
        );
    }
    let (open, _, _) = rows_under(1000., 300., None);
    assert!(
        !open,
        "too short for one row of fields: the details open folded"
    );
}

#[test]
fn the_heading_keeps_queue_title_and_job_on_one_row_with_edit_tags_open() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    for open in [false, true] {
        let mut view = job_view(Step::Release);
        if open {
            view.edit_tags = Some(Editor::open(backend.as_ref(), id).unwrap());
        }
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let mut draw = |ui: &mut Ui| {
            ui.allocate_ui(egui::vec2(800., 600.), |ui| {
                view.show(ui, backend.as_ref(), None, id).unwrap();
            });
        };
        frame(&ctx, vec![], &mut draw);
        let output = frame(&ctx, vec![], &mut draw);
        let queue = find(&output, "‹  Queue").expect("Queue is drawn");
        let job = find(&output, "Job").expect("Job is drawn");
        assert!(
            (queue.y - job.y).abs() < 4.,
            "Edit Tags open {open}: Queue at {queue:?}, Job at {job:?}"
        );
    }
}

#[test]
fn details_opened_by_hand_stay_open_ending_on_a_whole_row_of_fields_or_below_the_cover() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let (mut capped, mut short) = (0, 0);
    // 728 x 280-320 is the editor in the compact 760 x 520 window: not one row of fields fits above three songs.
    for (width, height) in [
        (1000., 560.),
        (1000., 470.),
        (1000., 430.),
        (1000., 400.),
        (720., 470.),
        (560., 300.),
        (728., 280.),
        (728., 300.),
        (728., 320.),
    ] {
        let mut editor = Editor::open(backend.as_ref(), id).unwrap();
        editor.album_open = Some(true);
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let draw = |editor: &mut Editor| {
            frame(&ctx, vec![], &mut |ui| {
                ui.allocate_ui(egui::vec2(width, height), |ui| {
                    editor.show(ui, backend.as_ref()).unwrap();
                });
            })
        };
        for _ in 0..6 {
            draw(&mut editor);
        }
        let before = editor.fit.cap;
        let output = draw(&mut editor);
        let apply = find(&output, "Apply").expect("Apply is drawn");
        assert!(
            apply.y + 14. <= height + 0.5,
            "{width}x{height}: Apply at {}",
            apply.y
        );
        assert_eq!(before, editor.fit.cap, "{width}x{height}: still measuring");
        let fit = &editor.fit;
        assert_eq!(
            editor.album_open,
            Some(true),
            "{width}x{height}: a click opened them"
        );
        if let Some(cap) = fit.cap {
            if fit.stops.iter().any(|s| (s - cap).abs() < 0.5) {
                capped += 1;
            } else {
                short += 1;
                assert!(
                    fit.cover > 0.
                        && fit.heading > 20.
                        && cap + 0.5 >= fit.heading
                        && cut(cap, &fit.controls).is_none(),
                    "{width}x{height}: cap {cap} cuts a control, cover ends at {}, rows {:?}",
                    fit.cover,
                    fit.stops
                );
            }
        }
    }
    assert!(capped > 0, "some size caps the details at a row");
    assert!(short > 0, "the compact window shows them down to the cover");
}

#[test]
fn the_least_list_is_what_the_list_takes_at_any_pitch() {
    // A zoomed interface changes the pitch: the least list the opened details leave (with the spacing under it) is
    // the list the songs take in that room, at any pitch.
    for pitch in [24., 25.6, 26., 26.3, 30., 31.7, 32., 40.] {
        let least = super::least_rows(pitch, 6.);
        assert_eq!(
            super::rows_in(least + 6., pitch, 6.),
            least,
            "pitch {pitch}"
        );
        assert!(super::rows_in(0., pitch, 6.) + 6. <= 72f32.max(pitch) + 0.5);
    }
    assert_eq!(super::least_rows(26., 6.), 46.);
}

#[test]
fn the_song_list_ends_on_a_whole_row_with_the_details_opened_by_hand() {
    // The compact window's editor, details opened by a click: the third song's frame must not show as a line
    // under the second, and the first song's frame shows whole.
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    for (width, height, selected) in [
        (728., 280., 2),
        (728., 300., 2),
        (728., 320., 2),
        (728., 280., 0),
        (820., 320., 0),
    ] {
        let size = egui::vec2(width, height);
        let mut editor = Editor::open(backend.as_ref(), id).unwrap();
        editor.album_open = Some(true);
        editor.selected = Some(selected);
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let mut draw = |ui: &mut Ui| {
            editor.show(ui, backend.as_ref()).unwrap();
        };
        for _ in 0..6 {
            whole_and_shown(&ctx, size, &mut draw);
        }
        let texts = whole_and_shown(&ctx, size, &mut draw);
        // Everything from the song list's header down: the details above may scroll in part (ruling A).
        let header = texts
            .iter()
            .find(|t| t.0 == "No.")
            .expect("the song list's header is drawn")
            .1
            .top();
        for (t, all, shown) in texts.iter().filter(|t| t.1.top() >= header - 0.5) {
            assert!(
                shown.height() < 0.5 || (all.height() - shown.height()).abs() < 0.5,
                "“{t}” shows only in part at {size:?}: {all:?} shows {shown:?}"
            );
            // Nor cut at the side: a row's text, the Length at its right end too, stays inside the list.
            assert!(
                shown.width() < 0.5
                    || shown.height() < 0.5
                    || (all.width() - shown.width()).abs() < 0.5,
                "“{t}” is cut at the side at {size:?}: {all:?} shows {shown:?}"
            );
        }
        whole(&texts, "Apply", size);
    }
}

#[test]
fn no_control_in_the_details_is_cut_at_any_height_or_text_size() {
    // A cap at a whole row of fields, or one opened by hand down to the cover, can end inside a cover button or a
    // row of fields (Windows' taller lines put Choose Picture… 1.5 points past the cover square at 760 × 520; at
    // 728 × 360 the cap measured before the scroll bar showed cut it in half). Wherever the cap ends, each button
    // and field box above the song list shows whole or not at all, the list ends on a whole row and Apply shows.
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let mut tucked = 0;
    for scale in [1.0f32, 1.05, 1.1, 1.2, 1.3] {
        for width in [728f32, 820.] {
            for opened in [Some(true), None] {
                // One context per text size: its fonts take most of the time.
                let ctx = egui::Context::default();
                crate::theme::configure(&ctx);
                ctx.all_styles_mut(|s| {
                    for font in s.text_styles.values_mut() {
                        font.size *= scale;
                    }
                });
                for height in (28..=50).map(|h| h as f32 * 10.) {
                    let size = egui::vec2(width, height);
                    let mut editor = Editor::open(backend.as_ref(), id).unwrap();
                    editor.album_open = opened;
                    let mut draw = |ui: &mut Ui| {
                        editor.show(ui, backend.as_ref()).unwrap();
                    };
                    for _ in 0..6 {
                        whole_and_shown(&ctx, size, &mut draw);
                    }
                    let texts = whole_and_shown(&ctx, size, &mut draw);
                    let header = texts
                        .iter()
                        .find(|t| t.0 == "No.")
                        .expect("the song list's header is drawn")
                        .1
                        .top();
                    let at = format!("{size:?} ×{scale} {opened:?}");
                    for (t, all, shown) in &texts {
                        // Buttons and boxes, not the cover square (ruling A lets it scroll in part) or the
                        // details' own background.
                        let control = t == "▭" && all.height() > 12. && all.height() < 60.;
                        if control && all.bottom() < header - 0.5 && shown.height() > 0.5 {
                            assert!(
                                (all.height() - shown.height()).abs() < 0.5,
                                "a control is cut at {at}: {all:?} shows {shown:?}"
                            );
                        }
                    }
                    for (t, all, shown) in texts.iter().filter(|t| t.1.top() >= header - 0.5) {
                        assert!(
                            shown.height() < 0.5 || (all.height() - shown.height()).abs() < 0.5,
                            "“{t}” shows only in part at {at}: {all:?} shows {shown:?}"
                        );
                    }
                    whole(&texts, "Apply", size);
                    // Settled: one more frame draws the same (scroll bars aside, which fade).
                    let settled = |texts: Vec<(String, egui::Rect, egui::Rect)>| {
                        texts
                            .into_iter()
                            .filter(|t| t.0 != "▭" || t.1.width() > 12.)
                            .collect::<Vec<_>>()
                    };
                    let rows = texts
                        .iter()
                        .filter(|t| t.0.ends_with(".mp3") && t.2.height() > 0.5)
                        .count();
                    assert!(
                        settled(whole_and_shown(&ctx, size, &mut draw)) == settled(texts),
                        "the layout still moves at {at}"
                    );
                    // The list keeps its least rows (two at the shipped text size) whatever the cap; a few points
                    // short (Windows' taller lines), the space above the divider gives them.
                    let least = (72. / editor.fit.row).floor().max(1.) as usize;
                    assert!(rows >= least, "the list shows {rows} rows at {at}");
                    if editor.fit.tuck > 0. {
                        tucked += 1;
                    }
                }
            }
        }
    }
    assert!(tucked > 0, "no size took its few points from the gap");
}

#[test]
fn file_names_show_whole_in_a_full_or_compact_window() {
    // 728 is the editor's width in the compact window (760 wide, no sidebar).
    for width in [820., 728.] {
        file_names_show_whole_at(width);
    }
}

#[test]
fn a_shortfall_is_taken_from_artist_first_then_title_and_file_alike() {
    let (t, a, f) = share(500., 200., 100., 150.);
    assert!((t + a + f - 500.).abs() < 0.01 && t >= 200. && a >= 100. && f >= 150.);
    let (t, a, f) = share(480., 202., 120., 200.);
    assert_eq!((t, f), (202., 200.));
    assert!((a - 78.).abs() < 0.01);
    let (t, a, f) = share(400., 202., 120., 200.);
    assert!((a - 56.).abs() < 0.01 && (t / f - 202. / 200.).abs() < 0.001);
}

fn file_names_show_whole_at(width: f32) {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let mut editor = Editor::open(backend.as_ref(), id).unwrap();
    editor.album_open = Some(false);
    let ctx = egui::Context::default();
    crate::theme::configure(&ctx);
    let mut output = None;
    for _ in 0..3 {
        output = Some(frame(&ctx, vec![], &mut |ui| {
            ui.allocate_ui(egui::vec2(width, 640.), |ui| {
                editor.show(ui, backend.as_ref()).unwrap();
            });
        }));
    }
    let output = output.unwrap();
    let mut seen = 0;
    for song in &editor.values.songs {
        let Some(galley) = output.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == song.file_name => Some(t.galley.clone()),
            _ => None,
        }) else {
            continue;
        };
        seen += 1;
        assert!(!galley.elided, "{} is cut short at {width}", song.file_name);
    }
    assert!(seen >= 3, "file names drawn");
}

#[test]
fn a_file_name_shows_its_hover_text() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let mut editor = Editor::open(backend.as_ref(), id).unwrap();
    editor.album_open = Some(false);
    let name = editor.values.songs[editor.order[2]].file_name.clone();
    let ctx = egui::Context::default();
    crate::theme::configure(&ctx);
    ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.);
    let mut draw = |ui: &mut Ui| {
        ui.allocate_ui(egui::vec2(820., 640.), |ui| {
            editor.show(ui, backend.as_ref()).unwrap();
        });
    };
    let at = find(&frame(&ctx, vec![], &mut draw), &name).expect("the file name is drawn");
    let mut drawn = 0;
    for _ in 0..4 {
        let output = frame(&ctx, vec![egui::Event::PointerMoved(at)], &mut draw);
        drawn = output
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == name))
            .count();
    }
    assert_eq!(drawn, 2, "{name} and its hover text");
}

#[test]
fn the_details_measure_again_when_a_message_line_goes() {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let mut changed = 0;
    for height in [380., 400., 420., 440., 460.] {
        let mut editor = Editor::open(backend.as_ref(), id).unwrap();
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx);
        let settle = |editor: &mut Editor| {
            for _ in 0..6 {
                frame(&ctx, vec![], &mut |ui| {
                    ui.allocate_ui(egui::vec2(1000., height), |ui| {
                        editor.show(ui, backend.as_ref()).unwrap();
                    });
                });
            }
            (editor.fit.cap, editor.fit.too_short)
        };
        let before = settle(&mut editor);
        editor.message = Some("The picture is over 20 MB.".into());
        let with_message = settle(&mut editor);
        editor.message = None;
        assert_eq!(
            settle(&mut editor),
            before,
            "{height}: with a message {with_message:?}"
        );
        changed += usize::from(with_message != before);
    }
    assert!(changed > 0, "a message line takes room at some height");
}

/// Whether any text drawn starts with `prefix`.
fn shows(output: &egui::FullOutput, prefix: &str) -> bool {
    output.shapes.iter().any(|s| match &s.shape {
        egui::Shape::Text(t) => t.galley.text().starts_with(prefix),
        _ => false,
    })
}

/// Draws frames until `prefix` shows (a worker thread's answer is in), for up to 5 s.
fn wait_for(ctx: &egui::Context, prefix: &str, draw: &mut impl FnMut(&mut Ui)) {
    for _ in 0..500 {
        if shows(&frame(ctx, vec![], draw), prefix) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let texts: Vec<String> = frame(ctx, vec![], draw)
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    panic!("“{prefix}” never showed: {texts:?}");
}

/// A job of songs in Edit Tags… with the album typed, and its window shared with the search threads.
fn searchable() -> (std::sync::Arc<dyn Backend>, u64, JobView) {
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    backend.start_manual(id, vec![]).unwrap();
    let mut draft = backend.job(id).unwrap().manual.unwrap();
    draft.shared.album = FieldEdit::Set("Rumours".into());
    draft.shared.album_artist = FieldEdit::Set("Fleetwood Mac".into());
    backend.set_manual(id, draft).unwrap();
    let mut view = job_view(Step::Release);
    view.backend = Some(backend.clone());
    (backend, id, view)
}

#[test]
fn search_musicbrainz_fills_the_draft_from_the_chosen_edition_and_leaves_the_files_alone() {
    let (backend, id, mut view) = searchable();
    let ctx = egui::Context::default();
    let b = backend.clone();
    let mut draw = |ui: &mut Ui| {
        view.show(ui, b.as_ref(), None, id).unwrap();
    };
    assert!(click(&ctx, "Search MusicBrainz…", &mut draw));
    // The terms come filled from the draft; only Search sends them.
    assert!(click(&ctx, "Search", &mut draw));
    wait_for(&ctx, "MusicBrainz answered · ", &mut draw);
    assert!(click(&ctx, "Open Edition", &mut draw));
    wait_for(&ctx, "Tracks and your songs · ", &mut draw);
    assert!(click(&ctx, "Apply", &mut draw));
    drop(draw);
    let editor = view.edit_tags.as_ref().expect("back in Edit Tags…");
    assert_eq!(editor.searching(), None);
    let draft = backend.job(id).unwrap().manual.unwrap();
    assert!(
        draft
            .rows
            .iter()
            .any(|r| matches!(r.title, FieldEdit::Set(_))),
        "the edition's titles are in the draft"
    );
    assert_eq!(
        view.step,
        Some(Step::Release),
        "Write Tags stays in Review & save"
    );
}

#[test]
fn cancel_in_either_search_view_returns_with_the_draft_exactly_as_it_was() {
    let (backend, id, mut view) = searchable();
    let before = backend.job(id).unwrap().manual.unwrap();
    let ctx = egui::Context::default();
    let b = backend.clone();
    let mut draw = |ui: &mut Ui| {
        view.show(ui, b.as_ref(), None, id).unwrap();
    };
    assert!(click(&ctx, "Search MusicBrainz…", &mut draw));
    assert!(click(&ctx, "Search", &mut draw));
    wait_for(&ctx, "MusicBrainz answered · ", &mut draw);
    assert!(click(&ctx, "Open Edition", &mut draw));
    wait_for(&ctx, "Tracks and your songs · ", &mut draw);
    assert!(click(&ctx, "Cancel", &mut draw));
    drop(draw);
    assert_eq!(view.edit_tags.as_ref().unwrap().searching(), None);
    assert_eq!(backend.job(id).unwrap().manual.unwrap(), before);
}

#[test]
fn search_cover_takes_the_picked_front_cover_and_a_failure_keeps_the_old_one() {
    let (backend, id, mut view) = searchable();
    let ctx = egui::Context::default();
    let b = backend.clone();
    let mut draw = |ui: &mut Ui| {
        view.show(ui, b.as_ref(), None, id).unwrap();
    };
    assert!(click(&ctx, "Edit Tags…", &mut draw));
    assert!(click(&ctx, "Search Cover…", &mut draw));
    wait_for(&ctx, "Thumbnails · 2 of 2 loaded", &mut draw);
    // Use Cover with the current cover picked keeps it.
    assert!(click(&ctx, "Use Cover", &mut draw));
    drop(draw);
    assert_eq!(
        view.edit_tags.as_ref().unwrap().draft.cover,
        CoverEdit::Keep
    );
    for front in [false, true] {
        let editor = view.edit_tags.as_mut().unwrap();
        editor.open_cover(&ctx);
        let Some(Sub::Cover(c)) = editor.sub.as_mut() else {
            panic!("Search Cover… opens")
        };
        c.pick_for_test(&ctx, front);
        use_cover(&ctx, &mut view, &b, id);
        let editor = view.edit_tags.as_ref().unwrap();
        if !front {
            assert_eq!(editor.draft.cover, CoverEdit::Keep);
            assert!(editor
                .message
                .as_deref()
                .unwrap()
                .starts_with("Download failed"));
        }
    }
    assert_eq!(
        view.edit_tags.as_ref().unwrap().draft.cover,
        CoverEdit::Picked
    );
    assert_eq!(
        backend.job(id).unwrap().manual.unwrap().cover,
        CoverEdit::Picked
    );
}

/// Use Cover, then frames until Search Cover… has closed.
fn use_cover(ctx: &egui::Context, view: &mut JobView, b: &std::sync::Arc<dyn Backend>, id: u64) {
    assert!(click(ctx, "Use Cover", |ui| {
        view.show(ui, b.as_ref(), None, id).unwrap();
    }));
    for _ in 0..500 {
        frame(ctx, vec![], &mut |ui: &mut Ui| {
            view.show(ui, b.as_ref(), None, id).unwrap();
        });
        if view.edit_tags.as_ref().unwrap().searching().is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn find_album_automatically_asks_before_dropping_typed_values() {
    let (backend, id, mut view) = searchable();
    view.step = None;
    let ctx = egui::Context::default();
    let b = backend.clone();
    let mut draw = |ui: &mut Ui| {
        view.show(ui, b.as_ref(), None, id).unwrap();
    };
    assert!(click(&ctx, "Job", &mut draw));
    assert!(click(&ctx, "Find album automatically", &mut draw));
    assert!(
        backend.job(id).unwrap().manual.is_some(),
        "nothing dropped before the answer"
    );
    assert!(click(&ctx, "Keep My Tags", &mut draw));
    assert_eq!(
        backend.job(id).unwrap().manual.unwrap().shared.album,
        FieldEdit::Set("Rumours".into())
    );
    assert!(click(&ctx, "Job", &mut draw));
    assert!(click(&ctx, "Find album automatically", &mut draw));
    assert!(click(&ctx, "Drop and Find Album", &mut draw));
    assert!(backend.job(id).unwrap().manual.is_none());
}

/// The editor's area in the compact window (760×520) and the full one (1040×660, the sidebar beside it), measured
/// from the tour's control bounds: "Search MusicBrainz…" to Cancel, and the steps row's edges.
const EDITOR_SIZES: [egui::Vec2; 2] = [egui::vec2(728., 422.), egui::vec2(798., 562.)];

/// One frame at `size`, then each text drawn with the part of it that shows (cut to its clip).
fn texts_at(
    ctx: &egui::Context,
    size: egui::Vec2,
    draw: &mut impl FnMut(&mut Ui),
) -> Vec<(String, egui::Rect)> {
    let mut output = egui::Context::run_ui(
        ctx,
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        },
        |ui| draw(ui),
    );
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((
                t.galley.text().to_string(),
                t.visual_bounding_rect().intersect(s.clip_rect),
            )),
            _ => None,
        })
        .filter(|(t, r)| !t.is_empty() && r.is_positive())
        .collect()
}

/// In a compact window and a full one, the steps row's buttons keep clear of the step labels, and view B's footer
/// keeps its height with nothing of the tracks or ticks over it.
#[test]
fn the_steps_row_and_view_b_footer_keep_clear_at_every_size() {
    steps_row_and_footer_with(crate::theme::configure);
}

/// The same in Inter, Linux's and Windows's type, which is wider than the Mac's.
#[test]
fn the_steps_row_and_view_b_footer_keep_clear_in_inter() {
    steps_row_and_footer_with(crate::theme::configure_inter);
}

fn steps_row_and_footer_with(fonts: fn(&egui::Context)) {
    let (backend, id, mut view) = searchable();
    let ctx = egui::Context::default();
    fonts(&ctx);
    let b = backend.clone();
    let mut draw = |ui: &mut Ui| {
        view.show(ui, b.as_ref(), None, id).unwrap();
    };
    assert!(click(&ctx, "Search MusicBrainz…", &mut draw));
    assert!(click(&ctx, "Search", &mut draw));
    wait_for(&ctx, "MusicBrainz answered · ", &mut draw);
    assert!(click(&ctx, "Open Edition", &mut draw));
    wait_for(&ctx, "Tracks and your songs · ", &mut draw);
    for size in EDITOR_SIZES {
        // The second frame draws with the ticks' height the first measured.
        texts_at(&ctx, size, &mut draw);
        let texts = texts_at(&ctx, size, &mut draw);
        let at = |label: &str| {
            texts
                .iter()
                .find(|(t, _)| t == label)
                .map(|(_, r)| *r)
                .unwrap_or_else(|| panic!("“{label}” at {size:?}"))
        };
        let steps = at("1   Find album").union(at("2   Review & save"));
        for button in [
            "Search MusicBrainz…",
            "Edit Tags…",
            "Other Releases…",
            "Edit Hints…",
        ] {
            assert!(
                !at(button).intersects(steps),
                "{button} covers the step labels at {size:?}"
            );
            // A row of its own would take its height from view B's tracks.
            assert!(
                at(button).y_range().intersects(steps.y_range()),
                "{button} drops below the steps at {size:?}"
            );
        }
        let apply = at("Apply");
        let cancel = at("Cancel");
        // Text clipped by a squashed footer shows only a sliver of itself.
        assert!(
            apply.height() >= 8. && cancel.height() >= 8.,
            "footer squashed at {size:?}"
        );
        assert!(
            apply.bottom() <= size.y,
            "Apply below the window at {size:?}"
        );
        let footer = apply.union(cancel).expand2(egui::vec2(size.x, 2.));
        for (t, r) in &texts {
            if t != "Apply" && t != "Cancel" && !t.starts_with("Tracklist loaded") {
                assert!(!r.intersects(footer), "“{t}” over the footer at {size:?}");
            }
        }
    }
}

/// Each text and each filled or framed box (named "▭") drawn in one frame at `size`: the whole of it, and the part
/// of it that shows. The boxes catch a sliver of a row or card whose text is clipped away entirely.
fn whole_and_shown(
    ctx: &egui::Context,
    size: egui::Vec2,
    draw: &mut impl FnMut(&mut Ui),
) -> Vec<(String, egui::Rect, egui::Rect)> {
    texts_at(ctx, size, draw);
    let mut output = egui::Context::run_ui(
        ctx,
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        },
        |ui| draw(ui),
    );
    // Larger text grows the font atlas: a delta left unapplied panics when the output drops.
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if !t.galley.text().is_empty() => {
                let whole = t.visual_bounding_rect();
                Some((
                    t.galley.text().to_string(),
                    whole,
                    whole.intersect(s.clip_rect),
                ))
            }
            egui::Shape::Rect(r) if r.fill.a() > 0 || r.stroke.width > 0. => {
                // The test's window has no margin: a frame's stroke past its edge is the panel's margin in the app.
                let whole = r
                    .visual_bounding_rect()
                    .intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
                Some(("▭".to_string(), whole, whole.intersect(s.clip_rect)))
            }
            _ => None,
        })
        .collect()
}

/// `label` shows whole inside the window at `size`.
fn whole(texts: &[(String, egui::Rect, egui::Rect)], label: &str, size: egui::Vec2) {
    let (_, all, shown) = texts
        .iter()
        .find(|(t, _, _)| t == label)
        .unwrap_or_else(|| {
            panic!(
                "“{label}” at {size:?} in {:?}",
                texts.iter().map(|t| (&t.0, t.1.top())).collect::<Vec<_>>()
            )
        });
    assert!(
        (all.width() - shown.width()).abs() < 0.5
            && (all.height() - shown.height()).abs() < 0.5
            && all.right() <= size.x,
        "“{label}” cut at {size:?}: {all:?} shows {shown:?}"
    );
}

/// No text shows only in part: each is drawn whole or not at all (no sliver of a row under a list's edge).
fn no_slivers(texts: &[(String, egui::Rect, egui::Rect)], size: egui::Vec2) {
    for (t, all, shown) in texts {
        let part = shown.height() > 0.5
            && shown.width() > 0.5
            && ((all.height() - shown.height()).abs() > 0.5
                || (all.width() - shown.width()).abs() > 0.5);
        assert!(
            !part,
            "“{t}” shows only in part at {size:?}: {all:?} shows {shown:?}"
        );
    }
}

/// No text is cut short with "…" but the names that end in one.
fn none_cut(texts: &[(String, egui::Rect, egui::Rect)], size: egui::Vec2) {
    // The app's own names that end in "…" (grep -o '"[A-Z][A-Za-z ]*…"' desktop/src).
    const NAMES: [&str; 38] = [
        "Asking MusicBrainz…",
        "Batch Files…",
        "Batch Folders…",
        "Cancel Job…",
        "Choose Folder…",
        "Choose Picture…",
        "Choose file…",
        "Clear cache…",
        "Delete selected…",
        "Detect Silence…",
        "Edit Hints…",
        "Edit Tags…",
        "Edit Terms…",
        "Export Cue Sheet…",
        "Export Tracklist…",
        "Files…",
        "Finding albums…",
        "Folders…",
        "Loading cover…",
        "Loading tracklist…",
        "Loading…",
        "Looking up releases…",
        "Manual timing…",
        "Number from…",
        "Opening recording…",
        "Other Releases…",
        "Playing preview…",
        "Reading recordings…",
        "Search Cover…",
        "Search MusicBrainz…",
        "Searching MusicBrainz…",
        "Split One Long File…",
        "Starting Edit Tags…",
        "Starting jobs…",
        "Tag Folder…",
        "Tag Tracks…",
        "Working…",
        "Writing files…",
    ];
    for (t, _, shown) in texts {
        if shown.height() > 0.5
            && t.ends_with('…')
            && !NAMES.iter().any(|n| t.ends_with(n))
            && !t.starts_with("https://")
        {
            panic!("“{t}” is cut short at {size:?}");
        }
    }
}

/// In a compact window and a full one, Search MusicBrainz…'s views and Search Cover… keep their right-hand controls,
/// view B's Import column and the cover cards' text whole.
#[test]
fn search_views_keep_their_edges_and_footers_whole_at_every_size() {
    search_views_whole_with(crate::theme::configure);
}

/// The same in Inter, Linux's and Windows's type.
#[test]
fn search_views_keep_their_edges_and_footers_whole_in_inter() {
    search_views_whole_with(crate::theme::configure_inter);
}

fn search_views_whole_with(fonts: fn(&egui::Context)) {
    let (backend, id, mut view) = searchable();
    // A typed year the edition replaces, so the Import column shows its Replaces line.
    let mut draft = backend.job(id).unwrap().manual.unwrap();
    draft.shared.date = FieldEdit::Set("1975".into());
    backend.set_manual(id, draft).unwrap();
    let ctx = egui::Context::default();
    fonts(&ctx);
    let b = backend.clone();
    let mut draw = |ui: &mut Ui| {
        view.show(ui, b.as_ref(), None, id).unwrap();
    };
    let sizes = EDITOR_SIZES;
    assert!(click(&ctx, "Search MusicBrainz…", &mut draw));
    assert!(click(&ctx, "Search", &mut draw));
    wait_for(&ctx, "MusicBrainz answered · ", &mut draw);
    for size in sizes {
        let texts = whole_and_shown(&ctx, size, &mut draw);
        for label in [
            "Search",
            "Barcode",
            "Next ›",
            "‹ Previous",
            "Discs · tracks",
            "Year",
            "Country",
            "Catalogue no.",
            "Barcode",
            "Open",
            "Open Edition",
            "Cancel",
        ] {
            whole(&texts, label, size);
        }
        // Years, countries and the disc counts are never cut; at the full size nothing is.
        for (t, _, _) in &texts {
            let digits = t.trim_end_matches('…');
            assert!(
                !(t.ends_with('…')
                    && digits.len() < 4
                    && digits.chars().all(|c| c.is_ascii_digit())),
                "a year is cut to “{t}” at {size:?}"
            );
        }
        // The list ends on a whole row, and no word is split.
        no_slivers(&texts, size);
        let line = texts.iter().find(|t| t.0 == "Year").unwrap().1.height();
        for (t, all, _) in &texts {
            assert!(
                t == "▭" || t.contains(char::is_whitespace) || all.height() < 1.5 * line,
                "“{t}” splits over two lines at {size:?}"
            );
        }
        if size.x > 1000. {
            none_cut(&texts, size);
        }
    }
    assert!(click(&ctx, "Open Edition", &mut draw));
    wait_for(&ctx, "Tracks and your songs · ", &mut draw);
    for size in sizes {
        let texts = whole_and_shown(&ctx, size, &mut draw);
        for label in [
            "Edit Terms…",
            "Import",
            "Front cover",
            "Apply",
            "Cancel",
            "Difference",
        ] {
            whole(&texts, label, size);
        }
        // At least three track rows show whole above the footer, counted by their numbers (A1, B2…): an unpaired
        // row has only one length.
        let rows = texts
            .iter()
            .filter(|(t, a, s)| {
                t.len() == 2
                    && t.starts_with(|c: char| c.is_ascii_uppercase())
                    && t.ends_with(|c: char| c.is_ascii_digit())
                    && (a.height() - s.height()).abs() < 0.5
            })
            .count();
        assert!(rows >= 3, "{rows} track rows show at {size:?}");
        no_slivers(&texts, size);
        none_cut(&texts, size);
        assert!(
            texts.iter().any(
                |(t, a, s)| t.starts_with("Replaces ") && (a.height() - s.height()).abs() < 0.5
            ),
            "what Apply replaces doesn't show whole at {size:?}"
        );
        whole(&texts, "Show", size);
    }
    assert!(click(&ctx, "Cancel", &mut draw));
    assert!(click(&ctx, "Search Cover…", &mut draw));
    wait_for(&ctx, "Current cover", &mut draw);
    for _ in 0..100 {
        frame(&ctx, vec![], &mut draw);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    for size in sizes {
        let texts = whole_and_shown(&ctx, size, &mut draw);
        for label in [
            "Use Cover",
            "Cancel",
            "Edit Terms…",
            "Current cover",
            "Embed at",
        ] {
            whole(&texts, label, size);
        }
        assert!(
            texts
                .iter()
                .any(|(t, a, s)| t == "Cover Art Archive" && (a.height() - s.height()).abs() < 0.5),
            "no card's source shows whole at {size:?}"
        );
        no_slivers(&texts, size);
    }
    // The last card's thumbnail failed: its row scrolls into view with Try Again whole (the tour shows each size
    // fresh, so the failure is set again for each).
    for size in sizes {
        match view.edit_tags.as_mut().and_then(|e| e.sub.as_mut()) {
            Some(super::Sub::Cover(c)) => c.picture(true, false, None),
            _ => panic!("Search Cover… is not open"),
        }
        let mut draw = |ui: &mut Ui| {
            view.show(ui, b.as_ref(), None, id).unwrap();
        };
        whole_and_shown(&ctx, size, &mut draw);
        let texts = whole_and_shown(&ctx, size, &mut draw);
        whole(&texts, "Try Again", size);
        no_slivers(&texts, size);
    }
}

#[test]
fn details_opened_by_hand_after_folding_for_room_settle() {
    // The compact window's editor: the first view folds the details, then a click opens them.
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let mut editor = Editor::open(backend.as_ref(), id).unwrap();
    let ctx = egui::Context::default();
    crate::theme::configure(&ctx);
    // Whether the frame asks for the next one at once (a measuring pass), from its own output.
    let draw = |editor: &mut Editor| {
        let output = frame(&ctx, vec![], &mut |ui| {
            ui.allocate_ui(egui::vec2(728., 300.), |ui| {
                editor.show(ui, backend.as_ref()).unwrap();
            });
        });
        output
            .viewport_output
            .values()
            .any(|v| v.repaint_delay.is_zero())
    };
    // egui asks for a dozen frames of its own at the start.
    for _ in 0..20 {
        draw(&mut editor);
    }
    assert!(editor.fit.too_short, "the first view folds them");
    assert!(!draw(&mut editor), "folded, the editor settles");
    editor.album_open = Some(true);
    for _ in 0..20 {
        draw(&mut editor);
    }
    assert!(editor.fit.cap.is_some(), "opened, they are capped");
    assert!(!draw(&mut editor), "opened by hand, the editor settles");
}

#[test]
fn opened_by_hand_in_a_short_window_the_list_keeps_two_rows() {
    // 728 × 320, the details opened by hand: keeping Choose Picture… whole would take more than the few points the
    // space above the divider gives, so the cap ends above it and the details scroll; the list keeps the spec's two
    // rows, never one.
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let size = egui::vec2(728., 320.);
    let mut editor = Editor::open(backend.as_ref(), id).unwrap();
    editor.album_open = Some(true);
    let ctx = egui::Context::default();
    crate::theme::configure(&ctx);
    let mut texts = vec![];
    for _ in 0..8 {
        texts = whole_and_shown(&ctx, size, &mut |ui: &mut Ui| {
            editor.show(ui, backend.as_ref()).unwrap();
        });
    }
    let rows = texts
        .iter()
        .filter(|t| t.0.ends_with(".mp3") && t.2.height() > 0.5)
        .count();
    assert_eq!(rows, 2, "the list shows {rows} rows");
    assert!(editor.fit.cap.is_some(), "the details stay open, capped");
}


#[test]
fn a_song_list_starting_on_half_a_point_shows_its_rows_whole() {
    // The few points taken from the space above the divider (Windows' taller lines) can leave the song list's top
    // on half a point; its rows are drawn from the next whole pixel, so the list's clip must reach that far, or the
    // last row loses its boxes' bottom edge (728 × 280 at text ×1.1 on Windows).
    let backend = hrx_ffi::api::fake_backend_without_matches();
    let id = songs_job(backend.as_ref());
    let ctx = egui::Context::default();
    crate::theme::configure(&ctx);
    for height in (28..=50).map(|h| h as f32 * 10.) {
        let size = egui::vec2(728., height);
        let mut editor = Editor::open(backend.as_ref(), id).unwrap();
        editor.album_open = Some(true);
        let mut draw = |ui: &mut Ui| {
            ui.add_space(0.5);
            editor.show(ui, backend.as_ref()).unwrap();
        };
        let mut texts = vec![];
        for _ in 0..7 {
            texts = whole_and_shown(&ctx, size, &mut draw);
        }
        let header = texts
            .iter()
            .find(|t| t.0 == "No.")
            .expect("the song list's header is drawn")
            .1
            .top();
        for (t, all, shown) in texts.iter().filter(|t| t.1.top() >= header - 0.5) {
            assert!(
                shown.height() < 0.5 || (all.height() - shown.height()).abs() < 0.5,
                "“{t}” shows only in part at {size:?}: {all:?} shows {shown:?}"
            );
        }
    }
}
