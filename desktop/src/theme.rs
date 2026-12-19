//! Platform colours and type shared with Herb's Download Manager.
use super::*;
use egui::theme::{DefaultStyle, StyleProvider};
use egui::widget_style::{ButtonStyle, StyleArgs, TextEditStyle, WidgetState};
use egui::{pos2, vec2, Color32, Stroke};

// Keep the installed sans faces and egui's symbols as fallbacks for track names.
pub(super) fn configure(ctx: &egui::Context) {
    #[cfg(target_os = "macos")]
    let primary = std::fs::read("/System/Library/Fonts/SFNS.ttf")
        .ok()
        .map(egui::FontData::from_owned);
    #[cfg(not(target_os = "macos"))]
    let primary = Some(inter());
    configure_with(ctx, primary);
}

fn inter() -> egui::FontData {
    egui::FontData::from_static(include_bytes!("../assets/Inter-Variable.ttf"))
}

/// Linux's and Windows's type on any system, so a test sees the wider face.
#[cfg(test)]
pub(crate) fn configure_inter(ctx: &egui::Context) {
    configure_with(ctx, Some(inter()));
}

fn configure_with(ctx: &egui::Context, primary: Option<egui::FontData>) {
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
    ctx.add_widget_theme::<TextEditStyle>(Fields);
    ctx.add_widget_theme::<ButtonStyle>(Fields);
}

/// Text fields get the outline; buttons keep their borderless capsules, though egui draws both
/// frames from the same widget visuals. Number values (egui's DragValue, drawn as a button until
/// clicked) look like the text fields they turn into.
struct Fields;

impl Fields {
    /// The field's frame: the separator outline in light mode (none in dark, where the fill sets the
    /// field apart from buttons), and the accent, 2 pt, while it has the keyboard, as Herb's Download
    /// Manager draws a focused field. Dark mode takes the system's lighter accent (the link colour:
    /// WinUI's AccentLight2, GNOME's dark accent), so the ring keeps 3:1 against field and content.
    fn frame(style: &egui::Style, state: WidgetState, frame: &mut egui::Frame) {
        let p = palette(style.visuals.dark_mode);
        let stroke = if state == WidgetState::Active {
            Stroke::new(2., focus_ring(style.visuals.dark_mode))
        } else if style.visuals.dark_mode {
            Stroke::NONE
        } else {
            // The separator, as Herb's Download Manager outlines its fields (widgets::field_in).
            Stroke::new(1., p.separator)
        };
        // Keep the inner size whatever the stroke, so focusing a field doesn't move its text.
        frame.stroke = Stroke::NONE;
        frame.inner_margin = style.spacing.button_padding.into();
        *frame = frame.apply_stroke_and_expansion_without_layout_shift(stroke, 0.);
    }
}

impl StyleProvider<ButtonStyle> for Fields {
    fn style(&mut self, args: &StyleArgs<'_>) -> ButtonStyle {
        let mut button: ButtonStyle = DefaultStyle.style(args);
        if args.has_class(&egui::DragValue::CLASS) {
            let frame = &mut button.atom_layout.frame;
            frame.fill = args.style.visuals.text_edit_bg_color();
            frame.corner_radius = args.style.visuals.widgets.inactive.corner_radius;
            // A pressed number is being dragged, not typed in: no focus outline.
            let state = match args.state {
                WidgetState::Active => WidgetState::Hovered,
                s => s,
            };
            Self::frame(args.style, state, frame);
        }
        button
    }
}

impl StyleProvider<TextEditStyle> for Fields {
    fn style(&mut self, args: &StyleArgs<'_>) -> TextEditStyle {
        if args.has_class(&egui::TextEdit::CLASS_READ_ONLY) {
            return DefaultStyle.style(args);
        }
        let mut field: TextEditStyle = DefaultStyle.style(args);
        Self::frame(args.style, args.state, &mut field.atom_layout.frame);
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
        // Dark: WinUI's text box fill over the content (#0B white), a step below the buttons' grey.
        field: pair(0xffffff, 0x232323),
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
    // No edge fade: egui's 0.5 dims a table's edge row to about 4:1 in light mode, grey text further, and any fade
    // strong enough to see takes grey text under 4.5:1. The scroll bar already shows that a table scrolls, as native
    // lists do.
    style.spacing.scroll.fade.strength = 0.;
    let v = &mut style.visuals;
    let p = palette(v.dark_mode);
    // Greyed text keeps 4.5:1 on every fill it sits on (the Mac's dark buttons need the most).
    v.disabled_alpha = if v.dark_mode { 0.65 } else { 0.70 };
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

/// The outline of a field that has the keyboard.
fn focus_ring(dark: bool) -> Color32 {
    let p = palette(dark);
    if dark {
        p.link
    } else {
        p.primary
    }
}

/// Notes where a field is, so the pictures tour can hover or focus it.
pub(super) fn picture_field(ui: &Ui, key: &'static str, r: &egui::Response) {
    #[cfg(all(debug_assertions, feature = "pictures"))]
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(("picture-field", key)), (r.id, r.rect)));
    #[cfg(not(all(debug_assertions, feature = "pictures")))]
    let _ = (ui, key, r);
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

/// WCAG's contrast ratio of two colours.
pub(crate) fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
    a.max(b) / a.min(b)
}

/// The secondary ink on a fill: the muted grey, moved toward the body ink just enough to keep 4.5:1 (the selection
/// fill is darker than the content, so plain grey falls under it there).
pub(crate) fn muted_on(visuals: &egui::Visuals, fill: Color32) -> Color32 {
    let (muted, ink) = (
        visuals.weak_text_color(),
        visuals.widgets.noninteractive.fg_stroke.color,
    );
    let mix = |t: f32| {
        let m = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Color32::from_rgb(
            m(muted.r(), ink.r()),
            m(muted.g(), ink.g()),
            m(muted.b(), ink.b()),
        )
    };
    (0..=20)
        .map(|i| mix(i as f32 / 20.))
        .find(|c| contrast(*c, fill) >= 4.5)
        .unwrap_or(ink)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secondary_ink_keeps_4_5_to_1_on_the_selection() {
        for dark in [false, true] {
            let mut style = egui::Style::default();
            style.visuals = if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            apply(&mut style);
            let v = &style.visuals;
            let ink = muted_on(v, v.selection.bg_fill);
            assert!(contrast(ink, v.selection.bg_fill) >= 4.5, "dark {dark}");
            assert_ne!(
                ink, v.widgets.noninteractive.fg_stroke.color,
                "dark {dark}: still reads as secondary"
            );
            assert_eq!(
                muted_on(v, v.panel_fill),
                v.weak_text_color(),
                "dark {dark}: plain grey where it fits"
            );
        }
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
    fn dark_fields_are_filled_apart_from_buttons_and_the_content() {
        let p = palette(true);
        for (other, name) in [(p.button, "button"), (p.content, "content")] {
            let c = contrast(p.field, other);
            assert!(c >= 1.1, "dark field vs {name}: {c:.2}");
        }
    }

    #[test]
    fn number_values_look_like_text_fields_and_focus_shows_the_accent() {
        for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
            let ctx = egui::Context::default();
            styles(&ctx);
            ctx.set_theme(theme);
            let p = palette(dark);
            let (mut n, mut text, mut number, mut field) = (5, String::new(), None, None);
            let focused = egui::Id::unique("focused");
            ctx.memory_mut(|m| m.request_focus(focused));
            let mut out = None;
            for _ in 0..2 {
                out = Some(crate::ui_test::frame(&ctx, vec![], &mut |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        number = Some(ui.add(egui::DragValue::new(&mut n)).rect);
                        field = Some(
                            ui.add(egui::TextEdit::singleline(&mut text).id(focused))
                                .rect,
                        );
                    });
                }));
            }
            let out = out.unwrap();
            let frame = frames(&out, number.unwrap())
                .into_iter()
                .find(|r| r.fill != Color32::TRANSPARENT)
                .expect("the number's frame");
            assert_eq!(frame.fill, p.field, "a number is filled like a field");
            let outline = if dark { 0. } else { 1. };
            assert_eq!(frame.stroke.width, outline, "{frame:?}");
            if !dark {
                assert_eq!(frame.stroke.color, p.separator);
            }
            let ring = frames(&out, field.unwrap())
                .into_iter()
                .find(|r| r.stroke.width > 0.)
                .expect("the focused field's outline");
            assert_eq!(ring.stroke, Stroke::new(2., focus_ring(dark)));
            for (other, name) in [(p.field, "field"), (p.content, "content")] {
                let c = contrast(ring.stroke.color, other);
                assert!(c >= 3., "focus ring vs {name} ({theme:?}): {c:.2}");
            }
        }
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

    #[test]
    fn greyed_text_keeps_4_5_to_1_on_every_fill() {
        for dark in [false, true] {
            let p = palette(dark);
            let mut style = egui::Style::default();
            style.visuals = if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            apply(&mut style);
            let a = style.visuals.disabled_alpha;
            let ink = style.visuals.widgets.noninteractive.fg_stroke.color;
            for (name, bg) in [
                ("content", p.content),
                ("sheet", p.sheet),
                ("button", p.button),
                ("field", p.field),
                ("bar", p.bar),
            ] {
                let mix = |i: u8, b: u8| (f32::from(i) * a + f32::from(b) * (1. - a)).round() as u8;
                let greyed = Color32::from_rgb(
                    mix(ink.r(), bg.r()),
                    mix(ink.g(), bg.g()),
                    mix(ink.b(), bg.b()),
                );
                let ratio = contrast(greyed, bg);
                assert!(ratio >= 4.5, "dark {dark}, greyed on {name}: {ratio:.2}:1");
            }
        }
    }

    #[test]
    fn text_under_a_tables_edge_fade_keeps_4_5_to_1() {
        for dark in [false, true] {
            let mut style = egui::Style::default();
            style.visuals = if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            apply(&mut style);
            let v = &style.visuals;
            // egui lays the background colour over the edge at this opacity, blended in gamma space; text that
            // touches the edge gets all of it.
            let strength = style.spacing.scroll.fade.strength;
            let rows = [("content", v.panel_fill), ("stripe", v.faint_bg_color)];
            let texts = [
                ("body", v.widgets.noninteractive.fg_stroke.color),
                ("muted", v.weak_text_color()),
            ];
            for ((name, bg), (text, ink)) in rows.into_iter().flat_map(|r| texts.map(|t| (r, t))) {
                let faded = Color32::from_rgb(
                    (f32::from(ink.r()) + (f32::from(bg.r()) - f32::from(ink.r())) * strength)
                        .round() as u8,
                    (f32::from(ink.g()) + (f32::from(bg.g()) - f32::from(ink.g())) * strength)
                        .round() as u8,
                    (f32::from(ink.b()) + (f32::from(bg.b()) - f32::from(ink.b())) * strength)
                        .round() as u8,
                );
                let ratio = contrast(faded, bg);
                assert!(ratio >= 4.5, "dark {dark}, {text} on {name}: {ratio:.2}:1");
            }
        }
    }
}
