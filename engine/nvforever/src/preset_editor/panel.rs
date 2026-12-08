//! The editor's panel, drawn with the tool kit (`nvf_play::tool_kit`, docs/design/live-tools.md)
//! on the tool panel (`crate::tool_panel`): the presets, the tabs' sliders, the buttons and
//! the two dialogs. It changes nothing itself: every press and slider is an [`Intent`] for
//! `apply_intents` [design].
//!
//! Photo Mode's look in the HUD colour, anchored at the view's top right as Photo Mode's
//! panel, 60 units from the top (its Grading tab is tall) [design]. The window and the
//! dialogs have fixed ids, so a translated title does not move them.

use super::{draft, rows, Intent, Modal, PresetEditor, Tab, TABS};
use crate::tone_presets::{PresetCurve, TonePreset, TonePresets};
use crate::tool_panel::ToolPanel;
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use fnv_util::words::tr;
use nvf_play::tool_kit::{modal, Density, RowInfo, Tone, ToolWindow};

const CURVES: [PresetCurve; 4] = [PresetCurve::Default, PresetCurve::TonyMcMapface, PresetCurve::AgX, PresetCurve::BlenderFilmic];

/// The window's width in units: about the egui window's 380 pixels at 720p it replaces.
const WIDTH: f32 = 500.0;
/// The window's distance from the view's top in units [design: the Grading tab is tall].
const TOP: f32 = 60.0;

/// A curve as the list shows it: the mode's own (`Default`) in the player's language, the
/// others by their proper names.
fn curve_name(c: PresetCurve) -> &'static str {
    match c {
        PresetCurve::Default => tr("Default"),
        PresetCurve::TonyMcMapface => "Tony McMapface",
        PresetCurve::AgX => "AgX",
        PresetCurve::BlenderFilmic => "Blender Filmic",
    }
}

pub(super) fn draw(mut contexts: EguiContexts, tool: Res<ToolPanel>, mut editor: ResMut<PresetEditor>, presets: Option<Res<TonePresets>>) -> Result {
    let Some(presets) = presets else { return Ok(()) };
    if !tool.ready() {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    ui(ctx, &mut editor, &presets, crate::lights::linear_tonemap_active());
    Ok(())
}

/// Draws the panel (and the dialog up, if any) and pushes what was pressed onto
/// `e.intents`. The rows drawn, the window's then the dialog's (for the tests).
fn ui(ctx: &egui::Context, e: &mut PresetEditor, presets: &TonePresets, linear: bool) -> Vec<RowInfo> {
    let mut out = Vec::new();
    let dirty = presets.is_dirty();
    let active = presets.active_preset_ref();
    let savable = !TonePreset::is_builtin_name(&presets.active);
    let names = presets.names();
    let chosen = names.iter().position(|n| n.eq_ignore_ascii_case(&presets.active));
    let tabs: Vec<&str> = TABS.iter().map(|t| t.label()).collect();
    let tab = TABS.iter().position(|t| *t == e.tab).unwrap_or(0);
    let shown = ToolWindow::new("nvf-preset-editor", tr("Visual Preset Editor")).width(WIDTH).top(TOP).density(Density::Compact).show(ctx, |s| {
        s.rows(|r| {
            r.heading(tr("Presets"));
            let clicked = r.enabled(!dirty, Some(tr("Save or revert first.")), |r| r.list("presets", &names, chosen, 4));
            if let Some(k) = clicked.filter(|k| Some(*k) != chosen) {
                out.push(Intent::Pick(names[k].clone()));
            }
            r.rule();
        });
        if let Some(t) = s.tabs(&tabs, tab) {
            out.push(Intent::Tab(TABS[t]));
        }
        let mut edit = active.clone();
        s.rows(|r| {
            if e.tab == Tab::Tone {
                let curves = CURVES.map(curve_name);
                let at = CURVES.iter().position(|c| *c == edit.curve).unwrap_or(0);
                if let Some(k) = r.choice(tr("Curve"), &curves, at) {
                    edit.curve = CURVES[k];
                }
                if edit.curve.held_by_display_mode(linear) {
                    r.line(tr("Applies under Physical lighting."), Tone::Dim);
                }
            }
            for row in rows(e.tab) {
                if let Some(h) = row.heading {
                    r.heading(h);
                }
                if let Some((v, (lo, hi))) = draft::field_mut(&mut edit, row.key) {
                    r.slider(row.label, v, lo..=hi);
                }
            }
        });
        if edit != *active {
            out.push(Intent::Edit(Box::new(edit)));
        }
        s.rows(|r| match r.buttons(&[(tr("Save"), dirty && savable), (tr("Duplicate"), true), (tr("Revert"), presets.draft.is_some()), (tr("Close"), true)]) {
            Some(0) => out.push(Intent::Save),
            Some(1) => out.push(Intent::AskName),
            Some(2) => out.push(Intent::Revert),
            Some(3) => out.push(Intent::Close),
            _ => {}
        });
        if presets.bypassed {
            s.status(tr("Showing Default"), Tone::Dim);
        }
        if dirty {
            s.status(tr("Unsaved changes"), Tone::Normal);
        }
        if let Some(line) = &e.status {
            s.status(line, Tone::Bright);
        }
    });
    let mut drawn = shown.rows;
    match e.modal {
        Modal::None => {}
        Modal::Name => {
            let asked = modal(ctx, "nvf-preset-editor-name", |r| {
                r.text_field(tr("Name"), &mut e.name);
                if let Some(line) = &e.status {
                    r.line(line, Tone::Bright);
                }
                match r.buttons(&[(tr("Save"), true), (tr("Cancel"), true)]) {
                    Some(0) => out.push(Intent::Duplicate(e.name.clone())),
                    Some(1) => out.push(Intent::Back),
                    _ => {}
                }
            });
            drawn.extend(asked.rows);
        }
        Modal::CloseAsk => {
            let asked = modal(ctx, "nvf-preset-editor-close", |r| {
                r.line(tr("Unsaved changes"), Tone::Normal);
                match r.buttons(&[(tr("Save"), savable), (tr("Discard"), true), (tr("Back"), true)]) {
                    Some(0) => out.push(Intent::SaveAndClose),
                    Some(1) => out.push(Intent::Discard),
                    Some(2) => out.push(Intent::Back),
                    _ => {}
                }
            });
            drawn.extend(asked.rows);
        }
    }
    e.intents.extend(out);
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tone_presets::MOJAVE_FILMIC_NAME;
    use nvf_play::tool_kit::headless::Headless;
    use nvf_play::tool_kit::RowKind;

    /// The panel on a headless egui context, with the presets it shows and every intent it
    /// sent; an edit is laid as the draft at once, as `apply_intents` would between frames.
    struct Bench {
        h: Headless,
        e: PresetEditor,
        p: TonePresets,
        sent: Vec<Intent>,
    }

    impl Bench {
        fn new() -> Self {
            let mut p = TonePresets::default();
            assert!(p.pick(MOJAVE_FILMIC_NAME));
            Bench { h: Headless::new(), e: PresetEditor { open: true, ..Default::default() }, p, sent: Vec::new() }
        }

        fn take(&mut self) {
            for i in std::mem::take(&mut self.e.intents) {
                if let Intent::Edit(p) = &i {
                    self.p.draft = (**p != *self.p.base_preset_ref()).then(|| (**p).clone());
                }
                self.sent.push(i);
            }
        }

        fn pass(&mut self, events: Vec<egui::Event>) -> Vec<RowInfo> {
            let (e, p) = (&mut self.e, &self.p);
            let rows = self.h.pass(events, |ctx| ui(ctx, e, p, false));
            self.take();
            rows
        }

        /// A few quiet frames; the rows of the last. Nothing sent so far is kept.
        fn settle(&mut self) -> Vec<RowInfo> {
            for _ in 0..4 {
                self.pass(Vec::new());
            }
            let rows = self.pass(Vec::new());
            self.sent.clear();
            rows
        }

        fn click(&mut self, at: egui::Pos2) -> Vec<Intent> {
            let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.pass(vec![egui::Event::PointerMoved(at), press(true)]);
            self.pass(vec![press(false)]);
            std::mem::take(&mut self.sent)
        }
    }

    fn find<'a>(rows: &'a [RowInfo], label: &str) -> &'a RowInfo {
        rows.iter().find(|r| r.label == label).unwrap_or_else(|| panic!("no row {label:?} in {rows:?}"))
    }

    fn bar(rows: &[RowInfo]) -> &RowInfo {
        rows.iter().rev().find(|r| matches!(r.kind, RowKind::Buttons(_))).expect("a button bar")
    }

    #[test]
    fn clean_preset_click_save_does_nothing() {
        let mut b = Bench::new();
        let rows = b.settle();
        let save = bar(&rows).parts[0];
        assert!(b.click(save.center()).is_empty(), "Save is off while nothing changed");
        // Close is always on.
        let close = bar(&b.settle()).parts[3];
        assert_eq!(b.click(close.center()), vec![Intent::Close]);
    }

    #[test]
    fn a_slider_drag_emits_one_edit() {
        let mut b = Bench::new();
        let before = b.p.active_preset_ref().exposure;
        let track = find(&b.settle(), tr("Exposure")).parts[0];
        let sent = b.click(egui::pos2(track.left() + track.width() * 0.8, track.center().y));
        assert_eq!(sent.len(), 1, "{sent:?}");
        let Intent::Edit(p) = &sent[0] else { panic!("{sent:?}") };
        assert!(p.exposure > before, "{} after {before}", p.exposure);
        assert_eq!(p.contrast, b.p.base_preset_ref().contrast, "only the dragged value moves");
    }

    #[test]
    fn dirty_list_is_disabled() {
        let mut b = Bench::new();
        let rows = b.settle();
        let list = find(&rows, "presets");
        assert!(list.enabled);
        let names = b.p.names();
        let other = (0..names.len().min(4)).find(|k| !names[*k].eq_ignore_ascii_case(MOJAVE_FILMIC_NAME)).expect("another preset in view");
        let at = list.parts[other].center();
        assert_eq!(b.click(at), vec![Intent::Pick(names[other].clone())], "clean: the click picks");
        b.p.draft = Some(TonePreset { exposure: b.p.base_preset_ref().exposure + 0.5, ..b.p.base_preset_ref().clone() });
        let rows = b.settle();
        assert!(!find(&rows, "presets").enabled);
        assert!(b.click(at).is_empty(), "dirty: the list waits");
    }

    #[test]
    fn tab_click_emits_tab() {
        let mut b = Bench::new();
        let rows = b.settle();
        let tabs = rows.iter().find(|r| r.kind == RowKind::Tabs).expect("tabs");
        assert_eq!(tabs.parts.len(), TABS.len());
        assert_eq!(b.click(tabs.parts[1].center()), vec![Intent::Tab(Tab::Grading)]);
        b.settle();
        assert!(b.click(tabs.parts[0].center()).is_empty(), "the tab shown");
    }

    #[test]
    fn curve_choice_emits_edit_with_curve() {
        let mut b = Bench::new();
        let curve = b.p.active_preset_ref().curve;
        let next = CURVES[(CURVES.iter().position(|c| *c == curve).unwrap() + 1) % CURVES.len()];
        let step = find(&b.settle(), tr("Curve")).parts[2];
        let sent = b.click(step.center());
        assert_eq!(sent.len(), 1, "{sent:?}");
        let Intent::Edit(p) = &sent[0] else { panic!("{sent:?}") };
        assert_eq!(p.curve, next);
        assert_eq!(p.exposure, b.p.base_preset_ref().exposure);
    }

    #[test]
    fn close_ask_buttons_map_to_intents() {
        let mut b = Bench::new();
        b.e.modal = Modal::CloseAsk;
        let rows = b.settle();
        let ask = bar(&rows);
        assert_eq!(ask.kind, RowKind::Buttons(3));
        let parts = ask.parts.clone();
        assert!(b.click(parts[0].center()).is_empty(), "a built-in preset: Save is off");
        b.settle();
        assert_eq!(b.click(parts[1].center()), vec![Intent::Discard]);
        b.settle();
        assert_eq!(b.click(parts[2].center()), vec![Intent::Back]);
    }

    #[test]
    fn name_dialog_save_sends_the_typed_name() {
        let mut b = Bench::new();
        b.e.modal = Modal::Name;
        let rows = b.settle();
        let field = find(&rows, tr("Name")).parts[0];
        let save = bar(&rows).parts[0];
        assert!(b.click(field.center()).is_empty());
        b.pass(vec![egui::Event::Text("My Look".into())]);
        assert_eq!(b.e.name, "My Look");
        assert_eq!(b.click(save.center()), vec![Intent::Duplicate("My Look".into())]);
    }
}
