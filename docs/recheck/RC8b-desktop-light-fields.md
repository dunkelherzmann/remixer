# RC8b desktop light-mode fields

I took the picture tour of 3565bd6 on all three systems, at 1040 × 660 and 760 × 520, light and dark, each run with a fresh HRX_PICTURES folder: 42 pictures per size on the Mac (locally), Linux (under xvfb-run) and Windows (through Master Control). The Designer judged all 252 in round 3 and passed them.

| Line | Verdict | Proof |
| --- | --- | --- |
| Light editable fields show a boundary | met | `manual-light`, `release-hints-light`, `settings-light` and `settings-network-light` on each system and size: every editable text field has a 1 pt outline in `palette(false).separator`, measured #E6E6E6 (Mac) and #DBDBDC (Linux) on white. `theme::tests::light_text_fields_show_a_boundary_and_buttons_keep_none` failed with `ctx.add_widget_theme(Fields)` removed |
| Field text sits level with its middle | met | `a_tall_fields_text_sits_level_with_its_middle` failed with the align2 line removed; level by eye in `manual-light` and `release-hints-light` |
| Buttons, read-only values and dark mode unchanged | met | `manual-light` (Update, Cancel, Apply, the read-only start time), `tags-light`, `manual-dark`, `settings-dark` |
| Matches Herb's DM | met | HDM's `widgets::field_in` already outlines its fields in the separator colour, so HDM needed no change |

Limits: hover, focus and pressed field states were not pictured. Number values (egui DragValue, in Settings Audio and Matching) keep the button look. In dark mode a field and a button share one grey. The outline is about 1.25:1 against white, the same as HDM, and faint at 1x. These are proposed as a follow-up piece. The Inter licence row in About on Linux and Windows is RC8c.

E62 and E112: the light-field part, which RC8's draft gave as the only unmet part, is met here. Their boxes are left to RC8's landing, because RC8's own fix (the Queue first row, 6349509) is not on main yet. Their Linux and Windows boxes also wait on RC8c.
