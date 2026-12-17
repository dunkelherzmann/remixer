//! Headless frames for the views' tests: draw a view, find a label, click it.
use egui::{vec2, Context, Event, FullOutput, Pos2, RawInput, Rect, Ui};

pub fn frame(ctx: &Context, events: Vec<Event>, draw: &mut impl FnMut(&mut Ui)) -> FullOutput {
    let mut output = ctx.run_ui(
        RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1040., 660.))),
            ..Default::default()
        },
        |ui| draw(ui),
    );
    output.textures_delta.clear();
    output
}

/// Where the text `label` is drawn, if it is.
pub fn find(output: &FullOutput, label: &str) -> Option<Pos2> {
    output.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect().center()),
        _ => None,
    })
}

/// Draws one frame, then presses and releases the pointer on `label`. False if it isn't shown.
pub fn click(ctx: &Context, label: &str, mut draw: impl FnMut(&mut Ui)) -> bool {
    let Some(pos) = find(&frame(ctx, vec![], &mut draw), label) else {
        return false;
    };
    for pressed in [true, false] {
        let event = Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(ctx, vec![Event::PointerMoved(pos), event], &mut draw);
    }
    true
}
