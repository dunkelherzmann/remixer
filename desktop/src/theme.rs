//! Platform colours and type shared with Herb's Download Manager.
use super::*;
use egui::theme::{DefaultStyle, StyleProvider};
use egui::widget_style::{StyleArgs, TextEditStyle};
use egui::{pos2, vec2, Color32, Stroke};

// Keep the installed sans faces and egui's symbols as fallbacks for track names.
pub(super) fn configure(ctx: &egui::Context) {
    use fontique::{
        Attributes, Collection, FontWeight, GenericFamily, QueryFamily, QueryStatus, SourceCache,
    };
    let mut fonts = egui::FontDefinitions::default();
    let body = egui::FontFamily::Proportional;
    fonts
        .families
        .insert(emphasis(), fonts.families[&body].clone());
    let mut collection = Collection::new(Default::default());
    let mut cache = SourceCache::new(Default::default());
    let mut query = collection.query(&mut cache);
    query.set_families([
        QueryFamily::Named("Segoe UI"),
        QueryFamily::Named("Helvetica Neue"),
        QueryFamily::Named("Liberation Sans"),
        QueryFamily::Named("DejaVu Sans"),
        QueryFamily::Generic(GenericFamily::SansSerif),
    ]);
    for (name, family, weight) in [
        ("Body", body, FontWeight::NORMAL),
        ("Heading", emphasis(), FontWeight::BOLD),
    ] {
        query.set_attributes(Attributes {
            weight,
            ..Default::default()
        });
        query.matches_with(|face| {
            let data = egui::FontData::from_blob(Arc::new(face.blob.clone()), face.index);
            fonts.font_data.insert(name.into(), Arc::new(data));
            fonts
                .families
                .entry(family.clone())
                .or_default()
                .insert(0, name.into());
            QueryStatus::Stop
        });
    }

    // Music symbols can appear in filenames even when the primary face lacks them.
    query.set_families([
        QueryFamily::Named("Apple Symbols"),
        QueryFamily::Named("Segoe UI Symbol"),
        QueryFamily::Named("DejaVu Sans"),
    ]);
    query.set_attributes(Attributes::default());
    query.matches_with(|face| {
        let data = egui::FontData::from_blob(Arc::new(face.blob.clone()), face.index);
        fonts.font_data.insert("Symbols".into(), data.into());
        for family in [egui::FontFamily::Proportional, emphasis()] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("Symbols".into());
        }
        QueryStatus::Stop
    });

    #[cfg(target_os = "macos")]
    let primary = std::fs::read("/System/Library/Fonts/SFNS.ttf")
        .ok()
        .map(egui::FontData::from_owned);
    #[cfg(not(target_os = "macos"))]
    let primary = Some(egui::FontData::from_static(include_bytes!(
        "../assets/Inter-Variable.ttf"
    )));
    if let Some(data) = primary {
        fonts.font_data.insert("Primary".into(), data.into());
        for family in [egui::FontFamily::Proportional, emphasis()] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, "Primary".into());
        }
    }
    ctx.set_fonts(fonts);
    styles(ctx);
}

fn styles(ctx: &egui::Context) {
    ctx.all_styles_mut(apply);
    ctx.add_widget_theme(Fields);
}

/// Text fields get the outline; buttons keep their borderless capsules, though egui draws both
/// frames from the same widget visuals.
struct Fields;

impl StyleProvider<TextEditStyle> for Fields {
    fn style(&mut self, args: &StyleArgs<'_>) -> TextEditStyle {
        if args.has_class(&egui::TextEdit::CLASS_READ_ONLY) {
            return DefaultStyle.style(args);
        }
        let mut style = args.style.clone();
        if !style.visuals.dark_mode {
            let w = &mut style.visuals.widgets;
            for state in [&mut w.inactive, &mut w.hovered] {
                // The separator, as Herb's Download Manager outlines its fields (widgets::field_in).
                state.bg_stroke = Stroke::new(1., palette(false).separator);
            }
        }
        let mut field: TextEditStyle = DefaultStyle.style(&StyleArgs {
            style: &style,
            ..*args
        });
        // A field taller than its line keeps the text level with the labels beside it.
        field.atom_layout.align2 = Some(egui::Align2::LEFT_CENTER);
        field
    }
}

struct Palette {
    content: Color32,
    sidebar: Color32,
    bar: Color32,
    button: Color32,
    hover: Color32,
    muted: Color32,
    separator: Color32,
    danger: Color32,
    ink: Color32,
    sheet: Color32,
    field: Color32,
    stripe: Color32,
    link: Color32,
    primary: Color32,
    selected: Color32,
}

fn palette(dark: bool) -> Palette {
    let pair = |light: u32, night: u32| {
        let [_, r, g, b] = if dark { night } else { light }.to_be_bytes();
        Color32::from_rgb(r, g, b)
    };
    #[cfg(target_os = "linux")]
    let colors = Palette {
        content: pair(0xffffff, 0x1d1d20),
        sidebar: pair(0xebebed, 0x2e2e32),
        bar: pair(0xf7f7f7, 0x262629),
        button: pair(0xececec, 0x333336),
        hover: pair(0xdfdfdf, 0x4c4c52),
        muted: pair(0x6a6a6e, 0x9f9fa1),
        separator: pair(0xdbdbdc, 0x48484c),
        danger: pair(0xc01c28, 0xffa09a),
        ink: pair(0x2f2f34, 0xffffff),
        sheet: pair(0xffffff, 0x36363a),
        field: pair(0xffffff, 0x2a2a2d),
        stripe: pair(0xf7f7f7, 0x222225),
        link: pair(0x0062c4, 0x78aeed),
        primary: pair(0x0062c4, 0x0062c4),
        selected: pair(0xcde3fa, 0x304866),
    };
    #[cfg(windows)]
    let colors = Palette {
        content: pair(0xffffff, 0x191919),
        sidebar: pair(0xf9f9f9, 0x191919),
        bar: pair(0xf7f7f7, 0x1c1c1c),
        button: pair(0xf0f0f0, 0x2d2d2d),
        hover: pair(0xe5e5e5, 0x383838),
        muted: pair(0x707070, 0x9d9d9d),
        separator: pair(0xe5e5e5, 0x2b2b2b),
        danger: pair(0xc42b1c, 0xff99a4),
        ink: pair(0x1a1a1a, 0xffffff),
        sheet: pair(0xf9f9f9, 0x202020),
        field: pair(0xffffff, 0x2d2d2d),
        stripe: pair(0xfafafa, 0x1d1d1d),
        link: pair(0x003e92, 0x99ebff),
        primary: pair(0x0067c0, 0x005fb8),
        selected: pair(0xd4e8fa, 0x233d57),
    };
    #[cfg(not(any(windows, target_os = "linux")))]
    let colors = Palette {
        content: pair(0xffffff, 0x1e1e1e),
        sidebar: pair(0xf3f3f3, 0x1b1b1b),
        bar: pair(0xf9f9f9, 0x262626),
        button: pair(0xececec, 0x383838),
        hover: pair(0xdcdcdc, 0x4c4c4c),
        muted: pair(0x6e6e6e, 0x9a9a9a),
        separator: pair(0xe6e6e6, 0x393939),
        danger: pair(0xd70015, 0xff7577),
        ink: pair(0x262626, 0xdddddd),
        sheet: pair(0xf6f6f6, 0x2a2a2a),
        field: pair(0xffffff, 0x303030),
        stripe: pair(0xf4f5f5, 0x292929),
        link: pair(0x0068da, 0x419cff),
        primary: pair(0x0064e1, 0x0059d1),
        selected: pair(0xd6e6fb, 0x344964),
    };
    colors
}

pub(super) fn bar(dark: bool) -> Color32 {
    palette(dark).bar
}
pub(super) fn sidebar(dark: bool) -> Color32 {
    palette(dark).sidebar
}
/// The label of the chosen section in a list of sections, on the selection fill.
/// The sidebar's selected destination uses the same strong ink: the link blue fell under 4.5:1 on the Mac (both
/// themes) and on Linux (dark).
pub(super) fn selected_section(visuals: &egui::Visuals) -> Color32 {
    visuals.strong_text_color()
}
pub(super) fn primary_color(dark: bool) -> Color32 {
    palette(dark).primary
}

fn apply(style: &mut egui::Style) {
    use egui::{FontId, TextStyle};
    for (key, size) in [
        (TextStyle::Button, 13.5),
        (TextStyle::Body, 13.5),
        (TextStyle::Small, 11.),
        (TextStyle::Heading, 19.),
    ] {
        style.text_styles.insert(key, FontId::proportional(size));
    }
    style.spacing.interact_size.y = 26.;
    style.spacing.item_spacing = vec2(8., 6.);
    style.spacing.button_padding = vec2(10., 4.);
    style.spacing.tooltip_width = 300.;
    style.spacing.scroll.floating_width = 4.;
    style.spacing.scroll.floating_allocated_width = 8.;
    style.spacing.scroll.dormant_handle_opacity = 0.35;
    let v = &mut style.visuals;
    let p = palette(v.dark_mode);
    v.disabled_alpha = if v.dark_mode { 0.55 } else { 0.70 };
    v.panel_fill = p.content;
    v.window_fill = p.sheet;
    v.window_stroke = Stroke::new(1., p.separator);
    v.window_corner_radius = 12.into();
    v.menu_corner_radius = 8.into();
    v.extreme_bg_color = p.content;
    v.text_edit_bg_color = Some(p.field);
    v.faint_bg_color = p.stripe;
    v.weak_text_color = Some(p.muted);
    v.hyperlink_color = p.link;
    v.error_fg_color = p.danger;
    v.warn_fg_color = if v.dark_mode {
        Color32::from_rgb(255, 190, 97)
    } else {
        Color32::from_rgb(134, 69, 0)
    };
    v.selection.bg_fill = p.selected;
    // egui uses the selection stroke as the text colour inside selected rows.
    v.selection.stroke = Stroke::new(1.5, p.ink);
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = v.window_stroke;
    w.noninteractive.fg_stroke = Stroke::new(1., p.ink);
    w.noninteractive.bg_fill = p.sheet;
    for (state, fill) in [
        (&mut w.inactive, p.button),
        (&mut w.hovered, p.hover),
        (&mut w.active, p.hover),
        (&mut w.open, p.hover),
    ] {
        state.bg_fill = Color32::from_gray(if v.dark_mode { 0x5c } else { 0xc8 });
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke.color = p.ink;
        state.corner_radius = 6.into();
        state.expansion = 0.;
    }
    w.active.bg_stroke = v.selection.stroke;
}

pub(super) fn destination(
    ui: &mut Ui,
    page: Page,
    label: &str,
    count: usize,
    selected: bool,
) -> egui::Response {
    let label_text = egui::RichText::new(label)
        .size(14.)
        .variation("wght", if selected { 680. } else { 400. });
    let title = egui::WidgetText::from(label_text).into_galley(
        ui,
        None,
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    let badge = count.to_string();
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), egui::Sense::click());
    let name = if count > 0 {
        format!("{label}, {count} waiting for review")
    } else {
        label.to_owned()
    };
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, r.enabled(), selected, &name));
    let v = ui.visuals();
    let p = ui.painter();
    let ink = if selected {
        v.strong_text_color()
    } else {
        v.text_color()
    };
    if selected || r.hovered() || r.has_focus() {
        p.rect_filled(
            rect,
            6.,
            if selected {
                v.selection.bg_fill
            } else {
                v.widgets.hovered.weak_bg_fill
            },
        );
    }
    if r.has_focus() || (selected && r.hovered()) {
        p.rect_stroke(rect, 6., v.selection.stroke, egui::StrokeKind::Inside);
    }
    let c = pos2(rect.left() + 21., rect.center().y);
    let pen = Stroke::new(1.65, ink);
    let line = |x, y, u, t| {
        p.line_segment([c + vec2(x, y), c + vec2(u, t)], pen);
    };
    match page {
        Page::Import => {
            line(0., -7., 0., 3.);
            line(-4., -1., 0., 3.);
            line(4., -1., 0., 3.);
            line(-7., 3., -7., 7.);
            line(-7., 7., 7., 7.);
            line(7., 7., 7., 3.);
        }
        Page::Queue => {
            for y in [-5., 0., 5.] {
                p.circle_filled(c + vec2(-6., y), 1.25, ink);
                line(-2., y, 7., y);
            }
        }
        _ => unreachable!("sidebar destination"),
    }
    p.galley(c + vec2(16., -title.size().y * 0.5), title, ink);
    if count > 0 {
        p.text(
            pos2(rect.right() - 12., c.y),
            egui::Align2::RIGHT_CENTER,
            badge,
            egui::FontId::proportional(13.),
            ink,
        );
    }
    r.on_hover_text(match page {
        Page::Import => "Choose recordings or songs",
        Page::Queue => "Review jobs and resume editing",
        _ => unreachable!("sidebar destination"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let lin = |v: u8| {
            let v = f32::from(v) / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
        a.max(b) / a.min(b)
    }

    /// The frames painted exactly on `rect`.
    fn frames(out: &egui::FullOutput, rect: egui::Rect) -> Vec<egui::epaint::RectShape> {
        fn flat(shape: &egui::Shape, rects: &mut Vec<egui::epaint::RectShape>) {
            match shape {
                egui::Shape::Rect(r) => rects.push(r.clone()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| flat(s, rects)),
                _ => {}
            }
        }
        let mut rects = vec![];
        out.shapes.iter().for_each(|s| flat(&s.shape, &mut rects));
        let near =
            |a: egui::Rect| (a.min - rect.min).length() < 0.6 && (a.max - rect.max).length() < 0.6;
        rects.into_iter().filter(|r| near(r.rect)).collect()
    }

    #[test]
    fn light_text_fields_show_a_boundary_and_buttons_keep_none() {
        let ctx = egui::Context::default();
        styles(&ctx);
        ctx.set_theme(egui::Theme::Light);
        let p = palette(false);
        let (mut text, mut field, mut button) = (String::new(), None, None);
        let out = crate::ui_test::frame(&ctx, vec![], &mut |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                field = Some(ui.add(egui::TextEdit::singleline(&mut text)).rect);
                button = Some(ui.button("Save").rect);
            });
        });
        let on = frames(&out, field.unwrap());
        let filled = on
            .iter()
            .find(|r| r.fill != Color32::TRANSPARENT)
            .expect("the field's frame");
        // What separates the empty field from the white content: its fill or its outline.
        let mut seen = vec![filled.fill];
        seen.extend(
            on.iter()
                .filter(|r| r.stroke.width > 0.)
                .map(|r| r.stroke.color),
        );
        let best = seen
            .iter()
            .map(|&c| contrast(c, p.content))
            .fold(1., f32::max);
        assert!(
            best >= 1.15,
            "an empty light field is lost on the content: best contrast {best:.2} from {seen:?}"
        );

        let on = frames(&out, button.unwrap());
        let capsule = on
            .iter()
            .find(|r| r.fill == p.button)
            .expect("the button's capsule");
        assert!(
            capsule.stroke.width == 0. || capsule.stroke.color == Color32::TRANSPARENT,
            "buttons stay borderless: {:?}",
            capsule.stroke
        );
    }

    #[test]
    fn a_tall_fields_text_sits_level_with_its_middle() {
        let ctx = egui::Context::default();
        styles(&ctx);
        let (mut text, mut field) = ("Fleetwood Mac".to_owned(), None);
        let out = crate::ui_test::frame(&ctx, vec![], &mut |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                field = Some(
                    ui.add_sized([160., 40.], egui::TextEdit::singleline(&mut text))
                        .rect,
                );
            });
        });
        let middle = crate::ui_test::find(&out, "Fleetwood Mac")
            .expect("the field's text")
            .y;
        let field = field.unwrap();
        assert!(
            (middle - field.center().y).abs() <= 1.5,
            "text middle at {middle}, field {field:?}"
        );
    }

    #[test]
    fn a_selected_settings_section_is_readable_in_both_themes() {
        for dark in [false, true] {
            let mut style = egui::Style::default();
            style.visuals = if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            apply(&mut style);
            let v = &style.visuals;
            let ratio = contrast(selected_section(v), v.selection.bg_fill);
            assert!(ratio >= 4.5, "dark {dark}: {ratio:.2}:1");
        }
    }
}
