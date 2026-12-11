//! The controls, each drawn at an exact place on a panel.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Id, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui,
};

use crate::theme;

/// Draw text and return the space it took.
pub fn text(ui: &Ui, at: Pos2, align: Align2, s: impl ToString, font: FontId, colour: Color32) -> Rect {
    ui.painter().text(at, align, s, font, colour)
}

/// A clickable area with a hand cursor.
pub fn hit(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug) -> Response {
    ui.interact(rect, Id::unique(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand)
}

/// A flat box with a thin outline.
pub fn card(ui: &Ui, rect: Rect) {
    ui.painter().rect(rect, theme::CORNER, theme::CARD, Stroke::new(1.0, theme::BORDER), StrokeKind::Inside);
}

/// A panel: dark box, green heading, and a "?" that explains it on hover.
pub fn panel(ui: &mut Ui, rect: Rect, title: &str, help: &str) -> Rect {
    card(ui, rect);
    let heading = text(ui, rect.min + vec2(40.0, 41.0), Align2::LEFT_CENTER, title, theme::heading(14.0), theme::ACCENT);
    let q = pos2(rect.right() - 17.0, rect.top() + 17.0);
    help_mark(ui, q, theme::TRACK, theme::TEXT, help);
    heading
}

pub fn help_mark(ui: &mut Ui, at: Pos2, fill: Color32, ink: Color32, tip: &str) {
    ui.painter().circle_filled(at, 7.5, fill);
    text(ui, at, Align2::CENTER_CENTER, "?", theme::medium(11.5), ink);
    let area = Rect::from_center_size(at, vec2(16.0, 16.0));
    ui.interact(area, Id::unique((tip, at.x as i32, at.y as i32)), Sense::hover()).on_hover_text(tip);
}

/// The pill switch, 32 × 18, with its left edge at `at`.
pub fn toggle(ui: &mut Ui, at: Pos2, on: &mut bool, id: &str) -> bool {
    let rect = Rect::from_min_size(at - vec2(0.0, 9.0), vec2(32.0, 18.0));
    let changed = hit(ui, rect, id).clicked();
    if changed {
        *on = !*on;
    }
    let p = ui.painter();
    if *on {
        p.rect_filled(rect, 9, theme::ACCENT);
        p.circle_filled(pos2(rect.right() - 9.0, at.y), 7.0, theme::INK);
    } else {
        p.rect(rect, 9, theme::BG, Stroke::new(1.0, theme::TRACK), StrokeKind::Inside);
        p.circle_filled(pos2(rect.left() + 9.0, at.y), 6.0, theme::MUTED);
    }
    changed
}

/// A tick box and its label, centred on `at`.
pub fn checkbox(ui: &mut Ui, at: Pos2, label: &str, on: &mut bool) -> bool {
    let square = Rect::from_min_size(at - vec2(0.0, 10.0), vec2(20.0, 20.0));
    let label_box = text(ui, at + vec2(31.0, 0.0), Align2::LEFT_CENTER, label, theme::regular(14.0), theme::TEXT);
    let changed = hit(ui, square.union(label_box), label).clicked();
    if changed {
        *on = !*on;
    }
    let p = ui.painter();
    if *on {
        p.rect_filled(square, theme::CORNER, theme::ACCENT);
        let at = |x: f32, y: f32| square.min + vec2(x, y);
        p.add(Shape::line(vec![at(4.0, 10.5), at(8.0, 14.5), at(16.0, 5.5)], Stroke::new(2.4, theme::INK)));
    } else {
        p.rect(square, theme::CORNER, theme::BG, Stroke::new(1.0, theme::FAINT), StrokeKind::Inside);
    }
    changed
}

/// A round choice and its label, centred on `at`.
pub fn radio(ui: &mut Ui, at: Pos2, label: &str, selected: bool) -> bool {
    let centre = at + vec2(10.0, 0.0);
    let label_box = text(ui, at + vec2(30.0, 0.0), Align2::LEFT_CENTER, label, theme::regular(14.0), theme::TEXT);
    let area = Rect::from_center_size(centre, vec2(22.0, 22.0)).union(label_box);
    let clicked = hit(ui, area, label).clicked();
    let ring = if selected { theme::ACCENT } else { theme::MUTED };
    ui.painter().circle_stroke(centre, 9.5, Stroke::new(1.2, ring));
    if selected {
        ui.painter().circle_filled(centre, 5.0, theme::ACCENT);
    }
    clicked
}

/// A thin slider from `left` to `right`, with a rectangular thumb and the value
/// riding above it. Moves in steps of `step`. A disabled one is grey.
#[allow(clippy::too_many_arguments)]
pub fn slider(ui: &mut Ui, left: Pos2, right: f32, value: &mut u16, min: u16, max: u16, step: u16, enabled: bool, id: impl std::hash::Hash + std::fmt::Debug) -> bool {
    let track = Rect::from_min_max(pos2(left.x, left.y - 1.5), pos2(right, left.y + 1.5));
    let area = track.expand2(vec2(6.0, 9.0));
    let sense = if enabled { Sense::click_and_drag() } else { Sense::hover() };
    let mut response = ui.interact(area, Id::unique(id), sense);
    if enabled {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    // The thumb stops half its width short of each end of the track.
    let (from, travel) = (track.left() + 4.0, track.width() - 8.0);
    let before = *value;
    if let Some(p) = response.interact_pointer_pos().filter(|_| enabled) {
        let part = ((p.x - from) / travel).clamp(0.0, 1.0);
        let raw = min as f32 + part * (max - min) as f32;
        *value = ((raw / step as f32).round() as u16 * step).clamp(min, max);
    }
    let part = (value.saturating_sub(min)) as f32 / (max - min) as f32;
    let knob = pos2(from + travel * part.min(1.0), left.y);
    let lit = if enabled { theme::ACCENT } else { theme::FAINT };
    let p = ui.painter();
    p.rect_filled(track, 1, theme::TRACK);
    p.rect_filled(Rect::from_min_max(track.min, pos2(knob.x, track.max.y)), 1, lit);
    p.rect_filled(Rect::from_center_size(knob, vec2(8.0, 16.0)), 1, lit);
    let words = p.layout_no_wrap(value.to_string(), theme::medium(11.5), theme::INK);
    let tag = Rect::from_center_size(knob - vec2(0.0, 22.0), vec2((words.size().x + 12.0).max(28.0), 17.0));
    p.rect_filled(tag, theme::CORNER, lit);
    p.galley(tag.center() - words.size() / 2.0, words, theme::INK);
    *value != before
}

/// Choices joined into one strip. Returns the one clicked.
pub fn segmented(ui: &mut Ui, rect: Rect, labels: &[&str], selected: Option<usize>) -> Option<usize> {
    let size = vec2(rect.width() / labels.len() as f32, rect.height());
    ui.painter().rect(rect, theme::CORNER, theme::BG, Stroke::new(1.0, theme::TRACK), StrokeKind::Inside);
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let part = Rect::from_min_size(rect.min + vec2(size.x * i as f32, 0.0), size);
        let response = hit(ui, part, label);
        let on = selected == Some(i);
        if on {
            ui.painter().rect_filled(part, theme::CORNER, theme::ACCENT);
        } else if response.hovered() {
            ui.painter().rect_filled(part.shrink(1.0), theme::CORNER, theme::HOVER);
        }
        if i > 0 && !on && selected != Some(i - 1) {
            ui.painter().vline(part.left(), part.y_range().shrink(1.0), Stroke::new(1.0, theme::TRACK));
        }
        let (font, ink) = if on { (theme::medium(14.0), theme::INK) } else { (theme::regular(14.0), theme::TEXT) };
        text(ui, part.center(), Align2::CENTER_CENTER, label, font, ink);
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A number in an input box. True when clicked, to start typing.
pub fn value_box(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, value: u16) -> bool {
    let response = hit(ui, rect, id).on_hover_cursor(CursorIcon::Text);
    let line = if response.hovered() { theme::ACCENT } else { theme::TRACK };
    ui.painter().rect(rect, theme::CORNER, theme::BG, Stroke::new(1.0, line), StrokeKind::Inside);
    text(ui, rect.center(), Align2::CENTER_CENTER, value, theme::regular(14.0), theme::TEXT);
    response.clicked()
}

/// The small downward triangle of a drop-down.
pub fn caret(ui: &Ui, tip: Pos2) {
    let points = vec![tip + vec2(-5.0, -2.5), tip + vec2(5.0, -2.5), tip + vec2(0.0, 3.0)];
    ui.painter().add(Shape::convex_polygon(points, theme::MUTED, Stroke::NONE));
}

/// A time of day, picked from a column of hours and one of minutes.
pub fn time_picker(ui: &mut Ui, rect: Rect, id: &str, minutes: &mut u16) -> bool {
    let open = hit(ui, rect, id);
    let line = if open.hovered() { theme::ACCENT } else { theme::TRACK };
    ui.painter().rect(rect, theme::CORNER, theme::BG, Stroke::new(1.0, line), StrokeKind::Inside);
    let shown = format!("{:02}:{:02}", *minutes / 60, *minutes % 60);
    text(ui, pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, shown, theme::regular(14.0), theme::TEXT);
    caret(ui, pos2(rect.right() - 13.0, rect.center().y));

    let before = *minutes;
    let just_opened = open.clicked();
    egui::Popup::menu(&open).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(120.0);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.horizontal_top(|ui| {
            for hours in [true, false] {
                ui.vertical(|ui| {
                    ui.set_width(60.0);
                    egui::ScrollArea::vertical().id_salt((id, hours)).max_height(208.0).show(ui, |ui| {
                        let (count, step) = if hours { (24, 1) } else { (12, 5) };
                        for value in (0..count).map(|i| i * step) {
                            let (h, m) = (*minutes / 60, *minutes % 60);
                            let selected = value == if hours { h } else { m };
                            let row = menu_row(ui, &format!("{value:02}"), selected, true);
                            if selected && just_opened {
                                row.scroll_to_me(Some(egui::Align::Center));
                            }
                            if row.clicked() {
                                *minutes = if hours { value * 60 + m } else { h * 60 + value };
                            }
                        }
                    });
                });
            }
        });
    });
    *minutes != before
}

/// A line of a drop-down menu.
pub fn menu_row(ui: &mut Ui, label: &str, selected: bool, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), sense);
    if enabled && response.hovered() {
        ui.painter().rect_filled(rect, 0, theme::HOVER);
    }
    let ink = match (enabled, selected) {
        (false, _) => theme::FAINT,
        (_, true) => theme::ACCENT,
        _ => theme::TEXT,
    };
    let clip = ui.painter().with_clip_rect(rect);
    clip.text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, label, theme::regular(14.0), ink);
    response
}

/// A small dialog button.
pub fn button(ui: &mut Ui, label: &str, primary: bool) -> bool {
    let (fill, ink) = if primary { (theme::ACCENT, theme::INK) } else { (theme::BG, theme::TEXT) };
    let button = egui::Button::new(egui::RichText::new(label).color(ink)).fill(fill).min_size(vec2(88.0, 30.0));
    ui.add(button).clicked()
}
