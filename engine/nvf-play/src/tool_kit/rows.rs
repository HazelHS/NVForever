//! A tool's rows ([`Rows`]) and the focus model under them ([`Nav`]).
//!
//! - **The kit draws, egui interacts** [design]: a slider row is egui's `Slider` with its
//!   own drawing switched off (dragging, a click on the rail and egui's arrow keys on a
//!   focused slider work as egui's do) under the kit's rail, filled part and tick, and its
//!   value is a frameless egui `DragValue` at the speed egui's slider gives its own value
//!   box, so a drag changes it and a click types into it as before. Buttons, text fields
//!   and popups are egui's, styled by the theme.
//! - **Highlight** [design]: the row under the pointer, or the focused one, is drawn bright
//!   with Photo Mode's `>` in the marker column and a faint bar behind it; at rest a row is
//!   at the normal brightness, and inside a part that cannot be used egui fades it to the
//!   disabled one.
//! - **The focus model** [design]: every row registers in order with its kind, label,
//!   rectangle, click targets and whether it can be used ([`RowInfo`]) in the window's
//!   [`Nav`], kept in egui's memory under the window's id; a row is focused when
//!   [`Nav::focused`] names it. Slice 1 never sets the focus (the highlight follows the
//!   pointer); slice 2 moves it with the keys and the pad, and the row methods already
//!   return what a press will return.

use super::look::*;
use super::theme::bold;
use super::window::Density;
use bevy_egui::egui::{self, Align, Align2, Button, Color32, DragValue, FontId, Label, Layout, Pos2, Rect, Response, RichText, Sense, Slider, SliderClamping, Stroke, TextEdit, TextStyle, Ui, UiBuilder};
use fnv_util::words::tr;
use std::collections::HashMap;
use std::ops::RangeInclusive;

/// What a row is, for the focus model and the help lines of slice 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Heading,
    Line,
    /// The window's tab strip (switched by its own keys in slice 2, not focused).
    Tabs,
    Choice,
    Slider,
    Toggle,
    Button,
    /// A bar of this many buttons.
    Buttons(u8),
    List,
    TextField,
}

impl RowKind {
    /// Whether the focus may stop on it.
    pub fn focusable(self) -> bool {
        !matches!(self, RowKind::Heading | RowKind::Line | RowKind::Tabs)
    }
}

/// A row as registered this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct RowInfo {
    pub kind: RowKind,
    pub label: String,
    pub rect: Rect,
    /// Whether it can be used (not inside a part that is switched off).
    pub enabled: bool,
    /// Its click targets, left to right or top to bottom: a choice's `<`, value and `>`
    /// (then, while its list is open, one per option), a bar's buttons, one per list item,
    /// the tabs. A list item scrolled out of view is `Rect::NOTHING`, which is no target
    /// and whose centre is NaN: callers skip parts that are not `is_positive()` (slice 2's
    /// focus will), or use [`RowInfo::target`].
    pub parts: Vec<Rect>,
    /// Drawn highlighted: under the pointer or focused.
    pub lit: bool,
}

impl RowInfo {
    /// Part `k` when it is a target now (in view), else none.
    pub fn target(&self, k: usize) -> Option<Rect> {
        self.parts.get(k).copied().filter(|r| r.is_positive())
    }
}

/// A window's rows of this frame and its focus, kept in egui's memory under the window's id.
#[derive(Clone, Debug, Default)]
pub struct Nav {
    /// The focused row's index in [`Nav::rows`]. Slice 1 never sets it.
    pub focused: Option<usize>,
    rows: Vec<RowInfo>,
    /// The slider labels measured since the window opened, and the widest of them: the
    /// compact label column. Forgotten when the window opens again, so a language changed
    /// in between is measured afresh [design].
    label_ws: HashMap<String, f32>,
    label_w: f32,
    /// The egui pass the window was last drawn in: a gap means it was closed in between.
    seen: u64,
    /// The window's sizes kept while it is open (`super::window`): the width its widest
    /// tab strip wanted last pass and the widest so far this pass, the width its content
    /// ran to last pass when wider than the window, each body's tallest height and what
    /// came after each body last frame.
    pub(super) wanted_w: f32,
    pub(super) wanted_now: f32,
    pub(super) overflow_w: f32,
    pub(super) tallest: Vec<f32>,
    pub(super) after: Vec<f32>,
}

impl Nav {
    pub fn rows(&self) -> &[RowInfo] {
        &self.rows
    }

    /// Starts the window's frame in egui pass `pass`: the rows cleared, the focus kept, the
    /// measures and kept sizes forgotten when the window was not drawn in the pass before
    /// (it has opened again).
    ///
    /// Whether it had opened again.
    pub(super) fn start(&mut self, pass: u64) -> bool {
        self.rows.clear();
        let opened = pass != self.seen.wrapping_add(1);
        // Last pass's widest tab strip is this pass's; this pass measures afresh.
        self.wanted_w = std::mem::take(&mut self.wanted_now);
        if opened {
            self.label_ws.clear();
            self.label_w = 0.0;
            self.wanted_w = 0.0;
            self.overflow_w = 0.0;
            self.tallest.clear();
            self.after.clear();
        }
        self.seen = pass;
        opened
    }

    /// A slider label's width, measured once while the window is open.
    fn label_width(&mut self, painter: &egui::Painter, label: &str) -> f32 {
        if let Some(w) = self.label_ws.get(label) {
            return *w;
        }
        let w = painter.layout_no_wrap(label.to_string(), FontId::proportional(ENTRY_EM), Color32::PLACEHOLDER).size().x;
        self.label_ws.insert(label.to_string(), w);
        w
    }

    /// Registers the next row; its index and whether it is focused.
    pub(super) fn begin(&mut self, kind: RowKind, label: &str, enabled: bool) -> (usize, bool) {
        let i = self.rows.len();
        self.rows.push(RowInfo { kind, label: label.to_string(), rect: Rect::NOTHING, enabled, parts: Vec::new(), lit: false });
        (i, self.focused == Some(i))
    }

    pub(super) fn end(&mut self, i: usize, rect: Rect, parts: Vec<Rect>, lit: bool) {
        if let Some(r) = self.rows.get_mut(i) {
            (r.rect, r.parts, r.lit) = (rect, parts, lit);
        }
    }
}

/// A row's place: its index, rectangle and highlight.
struct Placed {
    i: usize,
    rect: Rect,
    lit: bool,
}

/// What a tool lays its rows out with, top to bottom.
pub struct Rows<'a> {
    ui: &'a mut Ui,
    nav: &'a mut Nav,
    density: Density,
    width: f32,
    rgb: [u8; 3],
}

impl<'a> Rows<'a> {
    /// Rows in `ui`, which they stack with no gap of egui's: each row carries its own air.
    pub(super) fn new(ui: &'a mut Ui, nav: &'a mut Nav, density: Density, width: f32, rgb: [u8; 3]) -> Self {
        ui.spacing_mut().item_spacing.y = 0.0;
        Rows { ui, nav, density, width, rgb }
    }
}

impl Rows<'_> {
    fn color(&self, b: f32) -> Color32 {
        shade(self.rgb, b)
    }

    fn row_color(&self, lit: bool) -> Color32 {
        self.color(if lit { BRIGHT } else { NORMAL })
    }

    /// Takes a full-width row `h` high, registers it and draws its highlight.
    fn place(&mut self, kind: RowKind, label: &str, h: f32) -> Placed {
        let enabled = self.ui.is_enabled();
        let (i, focused) = self.nav.begin(kind, label, enabled);
        let (rect, _) = self.ui.allocate_exact_size(egui::vec2(self.width, h), Sense::hover());
        let lit = enabled && (focused || self.ui.rect_contains_pointer(rect));
        if lit {
            self.ui.painter().rect_filled(rect, 0.0, faint(self.rgb, HOVER_ALPHA));
            self.ui.painter().text(egui::pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, ">", FontId::proportional(ENTRY_EM), self.color(BRIGHT));
        }
        Placed { i, rect, lit }
    }

    /// A Ui inside `rect` that leaves this one's cursor alone.
    fn inside(&mut self, rect: Rect, layout: Layout) -> Ui {
        self.ui.new_child(UiBuilder::new().max_rect(rect).layout(layout))
    }

    /// The text column of a row: right of the marker.
    fn label_at(&self, rect: Rect, text: &str, c: Color32) {
        self.ui.painter().text(egui::pos2(rect.left() + MARKER_W, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(ENTRY_EM), c);
    }

    /// Lays `add` out in the text column (right of the marker), below the last row.
    fn indented<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let mut r = self.ui.available_rect_before_wrap();
        r.min.x += MARKER_W;
        r.max.x = r.min.x + (self.width - MARKER_W).max(0.0);
        self.ui.scope_builder(UiBuilder::new().max_rect(r).layout(Layout::top_down(Align::Min)), add)
    }

    /// A heading over a group of rows: the bold weight, a gap above.
    pub fn heading(&mut self, text: &str) {
        let (i, _) = self.nav.begin(RowKind::Heading, text, self.ui.is_enabled());
        self.ui.add_space(GAP);
        let c = self.color(NORMAL);
        let r = self.ui.add(Label::new(RichText::new(text).font(bold(ENTRY_EM)).color(c)).wrap());
        self.nav.end(i, r.rect, Vec::new(), false);
    }

    /// A line of text, wrapped, in the text column.
    pub fn line(&mut self, text: &str, tone: Tone) {
        let (i, _) = self.nav.begin(RowKind::Line, text, self.ui.is_enabled());
        let c = self.color(tone.brightness());
        let r = self.indented(|ui| ui.add(Label::new(RichText::new(text).color(c)).wrap())).inner;
        self.nav.end(i, r.rect, Vec::new(), false);
    }

    /// A thin dim rule across the rows.
    pub fn rule(&mut self) {
        let (r, _) = self.ui.allocate_exact_size(egui::vec2(self.width, RULE + 2.0 * GAP), Sense::hover());
        self.ui.painter().hline(r.x_range(), r.center().y, Stroke::new(RULE, self.color(DIM)));
    }

    /// A choice: the label, and `< value >` at the right. `<` and `>` step through the
    /// options with wrap-around (Photo Mode's left and right), the value opens a list of
    /// them. The option picked, when it is not `chosen`.
    pub fn choice(&mut self, label: &str, options: &[&str], chosen: usize) -> Option<usize> {
        self.choice_row(RowKind::Choice, label, options, chosen, true)
    }

    /// An on/off choice ("Off" and "On", already in the language files); a click anywhere
    /// on `< value >` flips it.
    pub fn toggle(&mut self, label: &str, on: &mut bool) -> bool {
        let picked = self.choice_row(RowKind::Toggle, label, &[tr("Off"), tr("On")], usize::from(*on), false);
        if let Some(i) = picked {
            *on = i == 1;
        }
        picked.is_some()
    }

    fn choice_row(&mut self, kind: RowKind, label: &str, options: &[&str], chosen: usize, popup: bool) -> Option<usize> {
        let row = self.place(kind, label, ROW_COMPACT);
        let c = self.row_color(row.lit);
        self.label_at(row.rect, label, c);
        let n = options.len();
        let mut parts = Vec::new();
        let mut right = self.inside(row.rect, Layout::right_to_left(Align::Center));
        right.spacing_mut().item_spacing.x = 0.0;
        right.spacing_mut().button_padding.x = GAP;
        right.visuals_mut().override_text_color = Some(c);
        let step = |ui: &mut Ui, s: &str| ui.add(Button::new(RichText::new(s)).frame(false));
        let gt = step(&mut right, ">");
        // No option chosen (a name that is gone): an empty value, still a fair target.
        let shown = options.get(chosen).copied().unwrap_or("");
        let value = if shown.is_empty() { right.add(Button::new("").frame(false).min_size(egui::vec2(VALUE_W, 0.0))) } else { step(&mut right, shown) };
        let lt = step(&mut right, "<");
        let at = (chosen < n).then_some(chosen);
        let mut out = None;
        if n > 0 {
            // From no choice, < goes to the last option and > to the first.
            let back = at.map_or(n - 1, |c| (c + n - 1) % n);
            let next = at.map_or(0, |c| (c + 1) % n);
            if lt.clicked() {
                out = Some(back);
            }
            if gt.clicked() || (!popup && value.clicked()) {
                out = Some(next);
            }
        }
        if popup {
            if right.is_enabled() {
                let rgb = self.rgb;
                egui::Popup::from_toggle_button_response(&value).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| {
                    // Room for the whole list, not egui's guess from the popup's last size.
                    ui.set_max_height(CHOICE_LIST_ITEMS * LIST_STEP);
                    let font = FontId::proportional(ENTRY_EM);
                    let widest = options.iter().map(|o| ui.painter().layout_no_wrap((*o).to_string(), font.clone(), Color32::PLACEHOLDER).size().x).fold(0.0, f32::max);
                    egui::ScrollArea::vertical().max_height(CHOICE_LIST_ITEMS * LIST_STEP).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (k, o) in options.iter().enumerate() {
                            let item = list_item(ui, rgb, o, k == chosen, widest + MARKER_W + GAP);
                            parts.push(if in_view(ui, item.rect) { item.rect } else { Rect::NOTHING });
                            if item.clicked() {
                                out = Some(k);
                            }
                        }
                    });
                });
            } else {
                // Switched off while its list was open (edits began some other way): the
                // list closes and none of its items answers.
                egui::Popup::close_id(right.ctx(), egui::Popup::default_response_id(&value));
            }
        }
        parts.splice(0..0, [lt.rect, value.rect, gt.rect]);
        self.nav.end(row.i, row.rect, parts, row.lit);
        out.filter(|&k| k != chosen)
    }

    /// A slider over `range`: label, track and value on one line (compact) or the label and
    /// value over the track (roomy). Whether `v` changed.
    pub fn slider(&mut self, label: &str, v: &mut f32, range: RangeInclusive<f32>) -> bool {
        let h = match self.density {
            Density::Compact => ROW_COMPACT,
            Density::Roomy => ROW_STEP,
        };
        let row = self.place(RowKind::Slider, label, h);
        let r = row.rect;
        let x0 = r.left() + MARKER_W;
        let (label_rect, track_rect, value_rect) = match self.density {
            Density::Compact => {
                let label_w = self.nav.label_width(self.ui.painter(), label);
                self.nav.label_w = self.nav.label_w.max(label_w);
                let column = (MARKER_W + self.nav.label_w + GAP).clamp(self.width * LABEL_SHARE, self.width * LABEL_MAX_SHARE);
                let lr = Rect::from_min_max(egui::pos2(x0, r.top()), egui::pos2(r.left() + column - GAP, r.bottom()));
                let vr = Rect::from_min_max(egui::pos2(r.right() - VALUE_W, r.top()), r.max);
                let tr = Rect::from_min_max(egui::pos2(lr.right() + GAP, r.top()), egui::pos2(vr.left() - GAP, r.bottom()));
                (lr, tr, vr)
            }
            Density::Roomy => {
                let line = r.top() + TRACK_DROP - TICK.y / 2.0 - 2.0;
                let lr = Rect::from_min_max(egui::pos2(x0, r.top()), egui::pos2(r.right() - VALUE_W - GAP, line));
                let vr = Rect::from_min_max(egui::pos2(r.right() - VALUE_W, r.top()), egui::pos2(r.right(), line));
                let tr = Rect::from_min_max(egui::pos2(x0, line), egui::pos2(r.right(), r.top() + TRACK_DROP + TICK.y / 2.0 + 2.0));
                (lr, tr, vr)
            }
        };
        let (lo, hi) = (*range.start(), *range.end());

        // The track: egui's slider for the input, drawn by the kit.
        let mut track = self.inside(track_rect, Layout::left_to_right(Align::Center));
        {
            let s = track.style_mut();
            s.spacing.slider_width = track_rect.width();
            s.spacing.interact_size.y = TICK.y + 4.0;
            s.text_styles.insert(TextStyle::Body, FontId::proportional(TICK.y));
            for w in [&mut s.visuals.widgets.inactive, &mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active] {
                (w.bg_fill, w.fg_stroke) = (Color32::TRANSPARENT, Stroke::NONE);
            }
        }
        let slid = track.add(Slider::new(v, range.clone()).show_value(false).clamping(SliderClamping::Always));
        let lit = row.lit || slid.dragged() || slid.has_focus();
        let c = self.row_color(lit);
        let rr = slid.rect;
        // egui's slider keeps the handle's half width off each end of the rail.
        let half = rr.height() / 2.5 * (TICK.x / TICK.y);
        let share = if hi > lo { ((*v - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
        let x = egui::lerp((rr.left() + half)..=(rr.right() - half), share);
        let cy = rr.center().y;
        let p = track.painter();
        p.rect_filled(Rect::from_min_max(egui::pos2(rr.left(), cy - RAIL / 2.0), egui::pos2(rr.right(), cy + RAIL / 2.0)), 0.0, self.color(DIM));
        p.rect_filled(Rect::from_min_max(egui::pos2(rr.left(), cy - FILL / 2.0), egui::pos2(x, cy + FILL / 2.0)), 0.0, c);
        p.rect_filled(Rect::from_center_size(egui::pos2(x, cy), TICK), 0.0, c);

        // The label, cut short when long (egui shows all of it on hover).
        let mut name = self.inside(label_rect, Layout::left_to_right(Align::Center));
        name.add(Label::new(RichText::new(label).color(c)).truncate());

        // The value: egui's drag-or-type box with no frame, at the speed egui's slider
        // gives its own (value per point along the rail).
        let mut value = self.inside(value_rect, Layout::right_to_left(Align::Center));
        value.visuals_mut().button_frame = false;
        value.visuals_mut().override_text_color = Some(c);
        let speed = (hi - lo) / (rr.width() - 2.0 * half).max(1.0);
        let typed = value.add(DragValue::new(v).range(range).clamp_existing_to_range(true).speed(speed));

        self.nav.end(row.i, r, vec![rr, typed.rect], lit);
        slid.changed() || typed.changed()
    }

    /// A row that does something when clicked: its label in the text column.
    pub fn button(&mut self, label: &str, enabled: bool) -> bool {
        self.enabled(enabled, None, |rows| {
            let row = rows.place(RowKind::Button, label, ROW_COMPACT);
            let resp = rows.ui.interact(row.rect, rows.ui.id().with(("nvf-button", row.i)), Sense::click());
            rows.label_at(row.rect, label, rows.row_color(row.lit));
            rows.nav.end(row.i, row.rect, vec![row.rect], row.lit);
            resp.clicked()
        })
    }

    /// A bar of outlined buttons, wrapped onto more lines when it must; each usable or not.
    /// The button clicked.
    pub fn buttons(&mut self, items: &[(&str, bool)]) -> Option<usize> {
        let label = items.iter().map(|(l, _)| *l).collect::<Vec<_>>().join(" ");
        let (i, focused) = self.nav.begin(RowKind::Buttons(items.len().min(255) as u8), &label, self.ui.is_enabled());
        self.ui.add_space(GAP / 2.0);
        let mut out = None;
        let mut parts = Vec::with_capacity(items.len());
        let bar = self.ui.horizontal_wrapped(|ui| {
            for (k, (text, on)) in items.iter().enumerate() {
                let b = ui.add_enabled(*on, Button::new(RichText::new(*text)));
                parts.push(b.rect);
                if b.clicked() {
                    out = Some(k);
                }
            }
        });
        self.nav.end(i, bar.response.rect, parts, focused);
        out
    }

    /// A list of `items` in a box `shown` items high that scrolls, the `chosen` one bright
    /// with the `>` marker. The item clicked (the tool decides what a click on the chosen
    /// one does).
    pub fn list<S: AsRef<str>>(&mut self, salt: &str, items: &[S], chosen: Option<usize>, shown: usize) -> Option<usize> {
        let (i, focused) = self.nav.begin(RowKind::List, salt, self.ui.is_enabled());
        let rgb = self.rgb;
        let mut out = None;
        let mut parts = Vec::with_capacity(items.len());
        let area = egui::ScrollArea::vertical().id_salt(("nvf-list", salt)).max_height(shown.max(1) as f32 * LIST_STEP).auto_shrink([false, true]).show(self.ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = ui.available_width();
            for (k, item) in items.iter().enumerate() {
                let r = list_item(ui, rgb, item.as_ref(), chosen == Some(k), w);
                parts.push(if in_view(ui, r.rect) { r.rect } else { Rect::NOTHING });
                if r.clicked() {
                    out = Some(k);
                }
            }
        });
        self.nav.end(i, area.inner_rect, parts, focused);
        out
    }

    /// A one-line text field: its label in the text column, the field filling the rest.
    pub fn text_field(&mut self, label: &str, text: &mut String) -> Response {
        let row = self.place(RowKind::TextField, label, ROW_COMPACT + 4.0);
        let font = FontId::proportional(ENTRY_EM);
        let label_w = self.ui.painter().layout_no_wrap(label.to_string(), font, Color32::PLACEHOLDER).size().x;
        let field = Rect::from_min_max(egui::pos2(row.rect.left() + MARKER_W + label_w + 2.0 * GAP, row.rect.top()), row.rect.max);
        let mut at = self.inside(field, Layout::left_to_right(Align::Center));
        let resp = at.add(TextEdit::singleline(text).desired_width(field.width()).font(TextStyle::Body));
        let lit = row.lit || resp.has_focus();
        self.label_at(row.rect, label, self.row_color(lit));
        self.nav.end(row.i, row.rect, vec![resp.rect], lit);
        resp
    }

    /// Rows that can be used only when `on`; switched off, egui fades them and, when given,
    /// shows `why_not` on hover.
    pub fn enabled<R>(&mut self, on: bool, why_not: Option<&str>, add: impl FnOnce(&mut Rows) -> R) -> R {
        let (density, width, rgb) = (self.density, self.width, self.rgb);
        let nav = &mut *self.nav;
        let shown = self.ui.add_enabled_ui(on, |ui| add(&mut Rows::new(ui, nav, density, width, rgb)));
        if let Some(why) = why_not {
            shown.response.on_disabled_hover_text(why);
        }
        shown.inner
    }
}

/// Whether a list item is wholly in view (not scrolled out): only those are click
/// targets in a row's parts; the others keep their place there as `Rect::NOTHING`, so
/// part `k` is still item `k`.
fn in_view(ui: &Ui, rect: Rect) -> bool {
    ui.clip_rect().expand(0.5).contains_rect(rect)
}

/// A list item `w` wide: bright with the `>` marker when chosen, a faint bar under the
/// pointer.
fn list_item(ui: &mut Ui, rgb: [u8; 3], text: &str, chosen: bool, w: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, LIST_STEP), Sense::click());
    let lit = resp.hovered();
    if lit {
        ui.painter().rect_filled(rect, 0.0, faint(rgb, HOVER_ALPHA));
    }
    let c = shade(rgb, if chosen || lit { BRIGHT } else { NORMAL });
    let font = FontId::proportional(ENTRY_EM);
    let mid = |x: f32| Pos2::new(x, rect.center().y);
    if chosen {
        ui.painter().text(mid(rect.left()), Align2::LEFT_CENTER, ">", font.clone(), c);
    }
    ui.painter().text(mid(rect.left() + MARKER_W), Align2::LEFT_CENTER, text, font, c);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tool_kit::headless::Headless;
    use crate::tool_kit::window::{Shown, ToolWindow};

    #[derive(Default, Debug, PartialEq)]
    struct Got {
        choice: Option<usize>,
        slid: bool,
        button: bool,
        bar: Option<usize>,
        list: Option<usize>,
    }

    /// One window with a row of each kind; `v` is the slider's value.
    fn tool(ctx: &egui::Context, v: &mut f32, text: &mut String, on: &mut bool) -> Shown<Got> {
        ToolWindow::new("rows-test", "Tool").density(Density::Compact).width(500.0).show(ctx, |s| {
            s.rows(|r| {
                let mut got = Got::default();
                r.heading("Group");
                r.line("A note.", Tone::Dim);
                got.choice = r.choice("Curve", &["One", "Two", "Three"], 0);
                got.slid = r.slider("Exposure", v, -1.0..=1.0);
                got.button = r.enabled(false, Some("Not now."), |r| r.button("Do it", true));
                got.bar = r.buttons(&[("Save", false), ("Close", true)]);
                got.list = r.list("names", &["Alpha", "Beta", "Gamma"], Some(0), 2);
                r.text_field("Name", text);
                r.toggle("Grain", on);
                got
            })
        })
    }

    struct State {
        v: f32,
        text: String,
        on: bool,
    }

    fn state() -> State {
        State { v: 0.0, text: "Look".into(), on: false }
    }

    fn row<'a>(shown: &'a Shown<Got>, label: &str) -> &'a RowInfo {
        shown.rows.iter().find(|r| r.label == label).unwrap_or_else(|| panic!("no row {label:?} in {:?}", shown.rows))
    }

    #[test]
    fn rows_register_in_order() {
        let h = Headless::new();
        let mut st = state();
        let shown = h.settle(|ctx| tool(ctx, &mut st.v, &mut st.text, &mut st.on));
        let got: Vec<(RowKind, &str, bool)> = shown.rows.iter().map(|r| (r.kind, r.label.as_str(), r.enabled)).collect();
        assert_eq!(
            got,
            vec![
                (RowKind::Heading, "Group", true),
                (RowKind::Line, "A note.", true),
                (RowKind::Choice, "Curve", true),
                (RowKind::Slider, "Exposure", true),
                (RowKind::Button, "Do it", false),
                (RowKind::Buttons(2), "Save Close", true),
                (RowKind::List, "names", true),
                (RowKind::TextField, "Name", true),
                (RowKind::Toggle, "Grain", true),
            ]
        );
        for r in &shown.rows {
            assert!(r.rect.is_positive(), "{r:?}");
            assert!(shown.rect.contains_rect(r.rect), "every row in view, none scrolled out: {r:?} in {:?}", shown.rect);
        }
        for w in shown.rows.windows(2) {
            assert!(w[1].rect.top() >= w[0].rect.bottom() - 0.5, "top to bottom: {w:?}");
        }
        assert_eq!(shown.rows.iter().filter(|r| r.kind.focusable()).count(), 7);
    }

    #[test]
    fn choice_arrows_step_and_wrap() {
        let h = Headless::new();
        let mut st = state();
        let mut draw = |ctx: &egui::Context| tool(ctx, &mut st.v, &mut st.text, &mut st.on);
        let parts = row(&h.settle(&mut draw), "Curve").parts.clone();
        assert_eq!(parts.len(), 3);
        assert!(parts[0].right() <= parts[1].left() + 0.5 && parts[1].right() <= parts[2].left() + 0.5, "< value >");
        assert_eq!(h.click(parts[0].center(), &mut draw).inner.choice, Some(2), "< from the first wraps to the last");
        h.settle(&mut draw);
        assert_eq!(h.click(parts[2].center(), &mut draw).inner.choice, Some(1));
    }

    #[test]
    fn toggle_flips_on_a_click_of_its_value() {
        let h = Headless::new();
        let mut st = state();
        let parts = row(&h.settle(|ctx| tool(ctx, &mut st.v, &mut st.text, &mut st.on)), "Grain").parts.clone();
        h.click(parts[1].center(), |ctx| tool(ctx, &mut st.v, &mut st.text, &mut st.on));
        assert!(st.on);
    }

    #[test]
    fn list_click_returns_the_index() {
        let h = Headless::new();
        let mut st = state();
        let mut draw = |ctx: &egui::Context| tool(ctx, &mut st.v, &mut st.text, &mut st.on);
        let parts = row(&h.settle(&mut draw), "names").parts.clone();
        assert_eq!(h.click(parts[1].center(), &mut draw).inner.list, Some(1));
    }

    #[test]
    fn a_scrolled_list_keeps_item_k_at_part_k() {
        let h = Headless::new();
        let mut st = state();
        let mut draw = |ctx: &egui::Context| tool(ctx, &mut st.v, &mut st.text, &mut st.on);
        let parts = row(&h.settle(&mut draw), "names").parts.clone();
        assert_eq!(parts.len(), 3, "one part per item");
        assert!(parts[0].is_positive() && parts[1].is_positive());
        assert_eq!(parts[2], Rect::NOTHING, "the third item is below the box: not a target");
        assert_eq!(row(&h.settle(&mut draw), "names").target(2), None);
        // Scroll the box to its end with the wheel over it.
        let over = parts[0].center();
        let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -400.0), phase: egui::TouchPhase::Move, modifiers: Default::default() };
        h.pass(vec![egui::Event::PointerMoved(over), wheel], &mut draw);
        for _ in 0..3 {
            h.settle(&mut draw);
        }
        let list = row(&h.settle(&mut draw), "names").clone();
        assert_eq!(list.parts.len(), 3);
        assert_eq!(list.target(0), None, "scrolled out at the top");
        let third = list.target(2).expect("scrolled in");
        assert_eq!(h.click(third.center(), &mut draw).inner.list, Some(2), "part 2 is still item 2");
    }

    #[test]
    fn disabled_button_returns_nothing() {
        let h = Headless::new();
        let mut st = state();
        let mut draw = |ctx: &egui::Context| tool(ctx, &mut st.v, &mut st.text, &mut st.on);
        let shown = h.settle(&mut draw);
        let (button, bar) = (row(&shown, "Do it").rect, row(&shown, "Save Close").parts.clone());
        assert!(!h.click(button.center(), &mut draw).inner.button);
        h.settle(&mut draw);
        assert_eq!(h.click(bar[0].center(), &mut draw).inner.bar, None, "Save is switched off");
        h.settle(&mut draw);
        assert_eq!(h.click(bar[1].center(), &mut draw).inner.bar, Some(1));
    }

    #[test]
    fn slider_click_on_track_changes_value_within_range() {
        let h = Headless::new();
        let mut st = state();
        let track = row(&h.settle(|ctx| tool(ctx, &mut st.v, &mut st.text, &mut st.on)), "Exposure").parts[0];
        let at = egui::pos2(track.left() + track.width() * 0.75, track.center().y);
        h.click(at, |ctx| tool(ctx, &mut st.v, &mut st.text, &mut st.on));
        assert!(st.v > 0.2 && st.v <= 1.0, "{}", st.v);
        let far = egui::pos2(track.right() + 400.0, track.center().y);
        let press = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() };
        h.pass(vec![egui::Event::PointerMoved(at), press], |ctx| tool(ctx, &mut st.v, &mut st.text, &mut st.on));
        h.pass(vec![egui::Event::PointerMoved(far)], |ctx| tool(ctx, &mut st.v, &mut st.text, &mut st.on));
        assert_eq!(st.v, 1.0, "dragged past the end: clamped");
    }

    #[test]
    fn nav_focus_survives_a_frame() {
        let h = Headless::new();
        let mut st = state();
        let mut draw = |ctx: &egui::Context| tool(ctx, &mut st.v, &mut st.text, &mut st.on);
        h.settle(&mut draw);
        h.ctx.data_mut(|d| d.get_temp_mut_or_default::<Nav>(egui::Id::new("rows-test")).focused = Some(2));
        let shown = h.pass(vec![], &mut draw);
        assert!(shown.rows[2].lit, "the focused row is drawn highlighted");
        assert!(!shown.rows[3].lit);
        let shown = h.pass(vec![], &mut draw);
        assert!(shown.rows[2].lit, "and stays so");
        assert_eq!(h.ctx.data(|d| d.get_temp::<Nav>(egui::Id::new("rows-test"))).and_then(|n| n.focused), Some(2));
    }

    #[test]
    fn choice_list_opens_and_picks() {
        let h = Headless::new();
        let mut st = state();
        let mut draw = |ctx: &egui::Context| tool(ctx, &mut st.v, &mut st.text, &mut st.on);
        let value = row(&h.settle(&mut draw), "Curve").parts[1];
        h.click(value.center(), &mut draw);
        let parts = row(&h.settle(&mut draw), "Curve").parts.clone();
        assert_eq!(parts.len(), 3 + 3, "the open list's items follow < value >");
        let last = row(&h.settle(&mut draw), "Curve").target(5).expect("the last option in view");
        assert_eq!(h.click(last.center(), &mut draw).inner.choice, Some(2));
        assert_eq!(row(&h.settle(&mut draw), "Curve").parts.len(), 3, "a click closes the list");
    }

    #[test]
    fn the_label_column_fits_the_longest_label() {
        let h = Headless::new();
        let mut v = 0.0;
        // The editor's longest English label (about 207 units), within the column's 55 % of
        // 456; and one longer than that, which is held at 55 %.
        let fits = "Highlight Roll-off";
        let draw = |ctx: &egui::Context, v: &mut f32, long: &str| {
            ToolWindow::new(("labels", long.len()), "Tool").density(Density::Compact).width(500.0).show(ctx, |s| {
                s.rows(|r| {
                    r.slider("Short", v, 0.0..=1.0);
                    r.slider(long, v, 0.0..=1.0);
                })
            })
        };
        let shown = h.settle(|ctx| draw(ctx, &mut v, fits));
        let want = h.ctx.fonts_mut(|f| f.layout_no_wrap(fits.to_string(), FontId::proportional(ENTRY_EM), Color32::WHITE).size().x);
        assert!(want > 456.0 * LABEL_SHARE - MARKER_W - GAP, "the test label is wider than the narrowest column: {want}");
        let (short, longer) = (&shown.rows[0], &shown.rows[1]);
        assert_eq!(short.parts[0].left(), longer.parts[0].left(), "one column for every row");
        assert!(longer.parts[0].left() - longer.rect.left() >= MARKER_W + want, "the long label is not cut short");
        let too_long = "A label much too long for any column";
        let shown = h.settle(|ctx| draw(ctx, &mut v, too_long));
        let r = &shown.rows[1];
        assert!((r.parts[0].left() - r.rect.left() - 456.0 * LABEL_MAX_SHARE).abs() < 0.5, "held at the widest column, the track keeps the rest");
    }

    #[test]
    fn hover_lights_the_row_under_the_pointer() {
        let h = Headless::new();
        let mut st = state();
        let mut draw = |ctx: &egui::Context| tool(ctx, &mut st.v, &mut st.text, &mut st.on);
        let rect = row(&h.settle(&mut draw), "Curve").rect;
        let shown = h.pass(vec![egui::Event::PointerMoved(rect.left_center() + egui::vec2(4.0, 0.0))], &mut draw);
        assert!(row(&shown, "Curve").lit && !row(&shown, "Exposure").lit);
    }
}
