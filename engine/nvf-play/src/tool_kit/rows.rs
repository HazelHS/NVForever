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
use bevy_egui::egui::{self, Align, Align2, Button, Color32, DragValue, FontId, Label, Layout, Pos2, Rect, Response, RichText, Sense, Shape, Slider, SliderClamping, Stroke, TextEdit, TextStyle, Ui, UiBuilder};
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
    /// The egui pass the window was last drawn in (none yet): none or a gap means it has
    /// just opened.
    seen: Option<u64>,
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
        let opened = self.seen.is_none_or(|seen| pass != seen.wrapping_add(1));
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
        self.seen = Some(pass);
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

/// A row's place: its index, rectangle, whether the pointer or the focus is on it, and the
/// two shapes its highlight is drawn into once the row knows it is lit ([`Rows::light`]).
struct Placed {
    i: usize,
    rect: Rect,
    lit: bool,
    bar: egui::layers::ShapeIdx,
    mark: egui::layers::ShapeIdx,
}

/// What a tool lays its rows out with, top to bottom.
pub struct Rows<'a> {
    ui: &'a mut Ui,
    nav: &'a mut Nav,
    density: Density,
    width: f32,
    rgb: [u8; 3],
    /// The styles of a slider's track (by its width) and value box (by its colour), made
    /// once per body rather than once per row.
    track_style: Option<(f32, std::sync::Arc<egui::Style>)>,
    value_styles: Vec<(Color32, std::sync::Arc<egui::Style>)>,
}

impl<'a> Rows<'a> {
    /// Rows in `ui`, which they stack with no gap of egui's: each row carries its own air.
    pub(super) fn new(ui: &'a mut Ui, nav: &'a mut Nav, density: Density, width: f32, rgb: [u8; 3]) -> Self {
        ui.spacing_mut().item_spacing.y = 0.0;
        Rows { ui, nav, density, width, rgb, track_style: None, value_styles: Vec::new() }
    }
}

impl Rows<'_> {
    fn color(&self, b: f32) -> Color32 {
        shade(self.rgb, b)
    }

    fn row_color(&self, lit: bool) -> Color32 {
        self.color(if lit { BRIGHT } else { NORMAL })
    }

    /// Takes a full-width row `h` high and registers it; its highlight is drawn behind its
    /// parts when the row is done ([`Rows::light`]), so a drag that left the row or a field
    /// with the keys still lights it.
    fn place(&mut self, kind: RowKind, label: &str, h: f32) -> Placed {
        let enabled = self.ui.is_enabled();
        let (i, focused) = self.nav.begin(kind, label, enabled);
        let (rect, _) = self.ui.allocate_exact_size(egui::vec2(self.width, h), Sense::hover());
        let lit = enabled && (focused || self.ui.rect_contains_pointer(rect));
        let bar = self.ui.painter().add(Shape::Noop);
        let mark = self.ui.painter().add(Shape::Noop);
        Placed { i, rect, lit, bar, mark }
    }

    /// Draws a row's highlight when `lit`: the faint bar and the `>` marker.
    fn light(&self, row: &Placed, lit: bool) {
        if !lit {
            return;
        }
        let p = self.ui.painter();
        p.set(row.bar, Shape::rect_filled(row.rect, 0.0, faint(self.rgb, HOVER_ALPHA)));
        let c = self.color(BRIGHT);
        let g = p.layout_no_wrap(">".to_string(), FontId::proportional(ENTRY_EM), c);
        p.set(row.mark, Shape::galley(egui::pos2(row.rect.left(), row.rect.center().y - g.size().y / 2.0), g, c));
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
        let n = options.len();
        let mut parts = Vec::new();
        let mut right = self.inside(row.rect, Layout::right_to_left(Align::Center));
        // `< value >` spaced as Photo Mode's (a space's width between the arrows and the
        // value) [observed: photo_mode.rs, its choices drawn as "< value >"].
        right.spacing_mut().item_spacing.x = GAP;
        right.visuals_mut().override_text_color = Some(c);
        let step = |ui: &mut Ui, s: &str| ui.add(Button::new(RichText::new(s)).frame(false));
        let gt = step(&mut right, ">");
        // The value: at most its share of the row so the label keeps room (a duplicated
        // preset's name may be 80 characters), cut short with the whole of it on hover; with
        // no option chosen (a name that is gone) an empty value, still a fair target.
        let shown = options.get(chosen).copied().unwrap_or("");
        let cap = ((self.width - MARKER_W) * CHOICE_VALUE_SHARE).max(VALUE_W);
        let value = right
            .allocate_ui(egui::vec2(cap, row.rect.height()), |ui| {
                if shown.is_empty() {
                    ui.add(Button::new("").frame(false).min_size(egui::vec2(VALUE_W, 0.0)))
                } else {
                    ui.add(Button::new(RichText::new(shown)).frame(false).truncate())
                }
            })
            .inner;
        let full_w = right.painter().layout_no_wrap(shown.to_string(), FontId::proportional(ENTRY_EM), c).size().x;
        let value = if full_w > value.rect.width() + 0.5 { value.on_hover_text(shown) } else { value };
        let lt = step(&mut right, "<");
        // The label in what is left, cut short when long (egui shows all of it on hover).
        let label_rect = Rect::from_min_max(egui::pos2(row.rect.left() + MARKER_W, row.rect.top()), egui::pos2((lt.rect.left() - GAP).max(row.rect.left() + MARKER_W), row.rect.bottom()));
        self.inside(label_rect, Layout::left_to_right(Align::Center)).add(Label::new(RichText::new(label).color(c)).truncate());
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
        self.light(&row, row.lit);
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
                let column_of = |w: f32| (MARKER_W + w + GAP).clamp(self.width * LABEL_SHARE, self.width * LABEL_MAX_SHARE);
                if column_of(label_w) > column_of(self.nav.label_w) + 0.5 {
                    // A wider label than the rows above were laid out for (a tab with longer
                    // labels): lay the pass out again, so no frame shows two columns.
                    self.ui.ctx().request_discard("a wider slider label widened the label column");
                }
                self.nav.label_w = self.nav.label_w.max(label_w);
                let column = column_of(self.nav.label_w);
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
        let track_w = track_rect.width();
        if self.track_style.as_ref().is_none_or(|(w, _)| (w - track_w).abs() > 1e-3) {
            let mut s = (**self.ui.style()).clone();
            s.spacing.slider_width = track_w;
            s.spacing.interact_size.y = TICK.y + 4.0;
            s.text_styles.insert(TextStyle::Body, FontId::proportional(TICK.y));
            for w in [&mut s.visuals.widgets.inactive, &mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active] {
                (w.bg_fill, w.fg_stroke) = (Color32::TRANSPARENT, Stroke::NONE);
            }
            self.track_style = Some((track_w, std::sync::Arc::new(s)));
        }
        let style = self.track_style.as_ref().map(|(_, s)| s.clone()).expect("made above");
        let mut track = self.ui.new_child(UiBuilder::new().max_rect(track_rect).layout(Layout::left_to_right(Align::Center)).style(style));
        let before = *v;
        let slid = track.add(Slider::new(v, range.clone()).show_value(false).clamping(SliderClamping::Always));
        // egui marks a press on a widget without asking whether it is switched off, and its
        // slider follows such a press (a switched-off window in a dialog's first frame,
        // hit-tested on the pass before): a row that cannot be used changes nothing. Put back
        // at once, so the value box below neither shows nor starts from the pointer's value,
        // and again after it for what the box changes on its own.
        let usable = track.is_enabled();
        if !usable {
            *v = before;
        }

        // The value box, made before the colours are chosen so its keys count: egui's
        // drag-or-type box with no frame, at the speed egui's slider gives its own (value
        // per point along the rail). Its id is the one its Ui hands out next.
        let mut value = self.ui.new_child(UiBuilder::new().max_rect(value_rect).layout(Layout::right_to_left(Align::Center)));
        let typed_id = value.next_auto_id();
        // Focus counts only on a box that can be used, as egui's own widgets do.
        let typing = value.is_enabled() && value.ctx().memory(|m| m.has_focus(typed_id));
        let lit = row.lit || slid.dragged() || slid.has_focus() || typing;
        let c = self.row_color(lit);
        let style = match self.value_styles.iter().find(|(k, _)| *k == c) {
            Some((_, s)) => s.clone(),
            None => {
                let mut s = (**self.ui.style()).clone();
                s.visuals.button_frame = false;
                s.visuals.override_text_color = Some(c);
                let s = std::sync::Arc::new(s);
                self.value_styles.push((c, s.clone()));
                s
            }
        };
        value.set_style(style);
        let rr = slid.rect;
        // egui's slider keeps the handle's half width off each end of the rail.
        let half = rr.height() / 2.5 * (TICK.x / TICK.y);
        let speed = (hi - lo) / (rr.width() - 2.0 * half).max(1.0);
        // At least two decimals shown, as the editor showed them before the kit [observed:
        // upstream main's editor, before-tone.png], and up to four when the value has them
        // (a preset's 0.018 or 0.002 stays as it is) [design]. Only the shown text: fixed
        // decimals would also round the value when the box takes and leaves focus (egui
        // parses the shown text back), and round its arrow-key steps on a narrow range back
        // to nothing [documented: egui 0.36.2 `drag_value.rs`].
        let typed = value.add(DragValue::new(v).range(range).clamp_existing_to_range(true).speed(speed).custom_formatter(|n, _| shown_value(n)));
        // The box's id is the one read above [documented: egui 0.36.2 `drag_value.rs`, its
        // first id is `next_auto_id`]; a later egui that changes this would leave the row
        // unlit while typing, silently, so check it in debug builds.
        debug_assert_eq!(typed.id, typed_id, "the value box's id is the one its Ui handed out next");
        if !usable {
            *v = before;
        }

        // The track, drawn by the kit at the value as it now is.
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

        self.light(&row, lit);
        self.nav.end(row.i, r, vec![rr, typed.rect], lit);
        usable && (slid.changed() || typed.changed())
    }

    /// A row that does something when clicked: its label in the text column.
    pub fn button(&mut self, label: &str, enabled: bool) -> bool {
        self.enabled(enabled, None, |rows| {
            let row = rows.place(RowKind::Button, label, ROW_COMPACT);
            let resp = rows.ui.interact(row.rect, rows.ui.id().with(("nvf-button", row.i)), Sense::click());
            rows.label_at(row.rect, label, rows.row_color(row.lit));
            rows.light(&row, row.lit);
            rows.nav.end(row.i, row.rect, vec![row.rect], row.lit);
            resp.clicked()
        })
    }

    /// A bar of text buttons, wrapped onto more lines when it must; each usable or not. The
    /// button clicked. No frames: as Photo Mode's rows, a button shows by its brightness
    /// (brighter under the pointer and pressed, faded when it cannot be used) [design].
    pub fn buttons(&mut self, items: &[(&str, bool)]) -> Option<usize> {
        let label = items.iter().map(|(l, _)| *l).collect::<Vec<_>>().join(" ");
        let (i, focused) = self.nav.begin(RowKind::Buttons(items.len().min(255) as u8), &label, self.ui.is_enabled());
        self.ui.add_space(GAP / 2.0);
        let mut out = None;
        let mut parts = Vec::with_capacity(items.len());
        let bar = self.ui.horizontal_wrapped(|ui| {
            // In the text column, with room between the words of a bar.
            ui.add_space(MARKER_W);
            ui.spacing_mut().item_spacing.x = 3.0 * GAP;
            for (k, (text, on)) in items.iter().enumerate() {
                let b = ui.add_enabled(*on, Button::new(RichText::new(*text)).frame(false));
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
        // The label takes at most its share of the row (a long translation is cut short,
        // all of it on hover); the field the rest, never less than a value's width.
        let measured = self.ui.painter().layout_no_wrap(label.to_string(), font, Color32::PLACEHOLDER).size().x;
        let label_w = measured.min((self.width - MARKER_W) * TEXT_LABEL_SHARE);
        let left = (row.rect.left() + MARKER_W + label_w + 2.0 * GAP).min(row.rect.right() - VALUE_W);
        let field = Rect::from_min_max(egui::pos2(left, row.rect.top()), row.rect.max);
        let mut at = self.inside(field, Layout::left_to_right(Align::Center));
        let resp = at.add(TextEdit::singleline(text).desired_width(field.width()).font(TextStyle::Body));
        let lit = row.lit || resp.has_focus();
        let label_rect = Rect::from_min_max(egui::pos2(row.rect.left() + MARKER_W, row.rect.top()), egui::pos2(left - GAP, row.rect.bottom()));
        let c = self.row_color(lit);
        self.inside(label_rect, Layout::left_to_right(Align::Center)).add(Label::new(RichText::new(label).color(c)).truncate());
        self.light(&row, lit);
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

/// A slider's value as its box shows it: at least two decimals, up to four, no trailing
/// zeros past the second (1.10, 0.018, 0.0025) [design].
fn shown_value(n: f64) -> String {
    let mut s = format!("{n:.4}");
    let keep = s.find('.').map_or(s.len(), |dot| dot + 3);
    while s.len() > keep && s.ends_with('0') {
        s.pop();
    }
    if s == "-0.00" {
        s.remove(0);
    }
    s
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
    fn a_longer_label_coming_in_never_shows_two_columns() {
        // Open on a tab of short labels, then switch to one with a long label below a short
        // one: the first frame of the switch has one column already.
        let h = Headless::new();
        let mut v = 0.0;
        let draw = |ctx: &egui::Context, v: &mut f32, long: bool| {
            ToolWindow::new("switch", "Tool").density(Density::Compact).width(500.0).show(ctx, |s| {
                s.rows(|r| {
                    r.slider("Short", v, 0.0..=1.0);
                    if long {
                        r.slider("Highlight Roll-off", v, 0.0..=1.0);
                    }
                })
            })
        };
        h.settle(|ctx| draw(ctx, &mut v, false));
        let first = h.pass(Vec::new(), |ctx| draw(ctx, &mut v, true));
        assert_eq!(first.rows[0].parts[0].left(), first.rows[1].parts[0].left(), "one column in the first frame");
    }

    #[test]
    fn long_values_and_labels_keep_inside_their_row() {
        let h = Headless::new();
        let name = "A duplicated look whose name runs to the full eighty characters allowed in it";
        assert!(name.chars().count() <= 80);
        let label = "A field label translated into something very long indeed";
        let mut text = String::from("x");
        let shown = h.settle(|ctx| {
            ToolWindow::new("long", "Tool").density(Density::Compact).width(500.0).show(ctx, |s| {
                s.rows(|r| {
                    r.choice("Presets", &[name, "Default"], 0);
                    r.text_field(label, &mut text);
                })
            })
        });
        let (choice, field) = (&shown.rows[0], &shown.rows[1]);
        let inner = 456.0 - MARKER_W;
        assert!(choice.parts[1].width() <= inner * CHOICE_VALUE_SHARE + 0.5, "the value is capped: {:?}", choice.parts[1]);
        assert!(choice.parts[0].left() >= choice.rect.left() + MARKER_W + inner * (1.0 - CHOICE_VALUE_SHARE) - 70.0, "the label keeps room left of < value >: {:?}", choice.parts);
        assert!(choice.parts[2].right() <= choice.rect.right() + 0.5);
        let f = field.parts[0];
        assert!(f.is_positive() && f.left() >= field.rect.left() + MARKER_W && f.right() <= field.rect.right() + 8.5, "the field stays in its row: {f:?} in {:?}", field.rect);
        assert!(f.width() >= VALUE_W - 0.5, "and keeps a usable width: {f:?}");
    }

    #[test]
    fn values_show_two_decimals() {
        let h = Headless::new();
        let mut v = [0.6_f32, 1.1, 0.3, 1.0, 0.0];
        let mut draw = |ctx: &egui::Context| {
            ToolWindow::new("decimals", "Tool").density(Density::Compact).show(ctx, |s| {
                s.rows(|r| {
                    for (k, x) in v.iter_mut().enumerate() {
                        r.slider(&format!("Row {k}"), x, -1.0..=2.0);
                    }
                })
            });
        };
        h.settle(&mut draw);
        let texts = h.texts(&mut draw);
        for want in ["0.60", "1.10", "0.30", "1.00", "0.00"] {
            assert!(texts.iter().any(|t| t == want), "no {want:?} among {texts:?}");
        }
        assert!(!texts.iter().any(|t| t == "1.100" || t == "0.300" || t == "0.000"), "no third decimal: {texts:?}");
    }

    #[test]
    fn a_value_keeps_its_own_decimals_up_to_four() {
        assert_eq!(shown_value(0.018), "0.018");
        assert_eq!(shown_value(0.002), "0.002");
        assert_eq!(shown_value(-0.006), "-0.006");
        assert_eq!(shown_value(0.123_456), "0.1235");
        assert_eq!(shown_value(1.1), "1.10");
        assert_eq!(shown_value(-0.00001), "0.00");
        assert_eq!(shown_value(f64::from(0.018_f32)), "0.018", "an f32 preset value widened");
    }

    #[test]
    fn focusing_a_value_box_changes_nothing() {
        // A preset's three-decimal value: taking and leaving the box's focus keeps it.
        let h = Headless::new();
        let mut v = 0.018_f32;
        let mut changed = false;
        let mut draw = |ctx: &egui::Context| {
            ToolWindow::new("focus", "Tool").density(Density::Compact).show(ctx, |s| {
                s.rows(|r| {
                    changed |= r.slider("Temperature", &mut v, -1.0..=1.0);
                })
            });
        };
        h.settle(&mut draw);
        let texts = h.texts(&mut draw);
        assert!(texts.iter().any(|t| t == "0.018"), "shown as it is: {texts:?}");
        // Tab to the slider, to the box (its text is the shown value), and on (the box lets go).
        let mut focused = Vec::new();
        for key in [egui::Key::Tab, egui::Key::Tab, egui::Key::Tab] {
            h.pass(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }], &mut draw);
            h.settle(&mut draw);
            focused.push(h.ctx.memory(|m| m.focused()));
        }
        // The second Tab put the box in focus and the third took it away again.
        assert!(focused[1].is_some() && focused[1] != focused[0], "the box had the focus: {focused:?}");
        assert_ne!(focused[2], focused[1], "and lost it: {focused:?}");
        assert_eq!(v, 0.018, "the value is untouched");
        assert!(!changed, "and no change is reported");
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
