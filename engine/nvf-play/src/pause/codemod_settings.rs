//! The Settings rail's package-driven tab. Its rows belong to codemods.ini.
//!
//! Each mod is a row (on or off), then while it is on its settings in config.toml's
//! order: the ones with no `category` first, then each category under a heading the keys
//! can choose, open by default, that Enter or a click opens and closes and Left and Right
//! close and open, as the page's own tabs do (`crate::settings_view`). A setting shows its
//! `label`, or its key without one; the note names the key that codemods.ini stores
//! [design: config.toml labels and categories, 2026-12-12].

use super::*;
use crate::codemods::{self, config_value_text, Launch};
use fnv_codemod::{ConfigKey, ConfigValue};

pub(super) use crate::settings_view::CODE_MODS_TAB as TAB;
pub(super) const SCOPE: SettingsScope = SettingsScope::Tab(TAB);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Panel {
    selected: usize,
    first: usize,
    modal: Option<Modal>,
    status: Option<&'static str>,
    /// The headings closed, by mod and category; every heading starts open.
    closed: std::collections::BTreeSet<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Modal {
    Permission {
        id: String,
        permissions: String,
        confirm: bool,
    },
    Edit {
        id: String,
        key: String,
        title: String,
        value: String,
        confirm: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    id: String,
    key: Option<String>,
    label: String,
    detail: String,
    value: String,
    kind: Kind,
    available: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Package { enabled: bool },
    /// A category's heading: how many settings it holds, and whether they are listed.
    Heading { count: usize, open: bool },
    Bool,
    Text,
    /// A text setting with `options`: Enter and the left and right arrows cycle them.
    Choice,
    Int,
    Float,
}

fn row_kind(key: &ConfigKey) -> (Kind, &'static str) {
    if !key.options.is_empty() {
        return (Kind::Choice, "List");
    }
    match key.default {
        ConfigValue::Bool(_) => (Kind::Bool, "Boolean"),
        ConfigValue::Text(_) => (Kind::Text, "Text"),
        ConfigValue::Int(_) => (Kind::Int, "Integer"),
        ConfigValue::Float(_) => (Kind::Float, "Decimal"),
    }
}

/// A list row's next (`step` 1) or previous (-1) option, round from the last to the first.
fn cycle(launch: &Launch, row: &Row, step: isize, commands: &mut Commands) {
    let (Some(key), Some(schema)) = (row.key.as_ref(), launch.schema(&row.id)) else {
        return;
    };
    let Some(options) = schema.keys.get(key).map(|k| &k.options).filter(|o| !o.is_empty()) else {
        return;
    };
    let at = options.iter().position(|o| *o == row.value).unwrap_or(0) as isize;
    let next = &options[(at + step).rem_euclid(options.len() as isize) as usize];
    queue_config(commands, row.id.clone(), key.clone(), next.clone());
}

pub(super) fn rows(launch: &Launch, panel: &Panel) -> Vec<Row> {
    let mut rows = Vec::new();
    for (id, package) in launch.packages() {
        let enabled = launch.enabled(id);
        let permissions = codemods::permissions(package);
        let authors = package.manifest.authors.join(", ");
        let shown_permissions = if permissions.is_empty() {
            tr("None")
        } else {
            &permissions
        };
        let mut detail = fnv_util::words::trf(
            "Author: {author}. Permissions: {permissions}.",
            &[("author", &authors), ("permissions", &shown_permissions)],
        );
        if let Some(reason) = launch.disabled_reason(id) {
            detail.push_str(&format!(" {reason}"));
        }
        rows.push(Row {
            id: id.into(),
            key: None,
            label: format!("{id} {}", package.manifest.version),
            detail,
            value: tr(if enabled { "On" } else { "Off" }).into(),
            kind: Kind::Package { enabled },
            available: launch.can_toggle(id),
        });
        let Some(schema) = launch.schema(id).filter(|_| enabled) else {
            continue;
        };
        for (category, keys) in schema.groups() {
            if let Some(category) = category {
                let open = !panel.closed.contains(&(id.to_owned(), category.to_owned()));
                rows.push(Row {
                    id: id.into(),
                    key: None,
                    label: category.to_owned(),
                    detail: tr(HEADING_NOTE).to_owned(),
                    value: String::new(),
                    kind: Kind::Heading {
                        count: keys.len(),
                        open,
                    },
                    available: true,
                });
                if !open {
                    continue;
                }
            }
            for (key, setting) in keys {
                let (kind, name) = row_kind(setting);
                let mut detail = fnv_util::words::trf("Key: {key}.", &[("key", &key)]);
                detail.push(' ');
                detail.push_str(tr(name));
                if let Some(min) = &setting.min {
                    detail.push_str(&format!("  {} {}", tr("Minimum"), config_value_text(min)));
                }
                if let Some(max) = &setting.max {
                    detail.push_str(&format!("  {} {}", tr("Maximum"), config_value_text(max)));
                }
                if let Some(description) = &setting.description {
                    detail.push_str(" · ");
                    detail.push_str(description);
                }
                rows.push(Row {
                    id: id.into(),
                    key: Some(key.to_owned()),
                    label: setting.label.clone().unwrap_or_else(|| key.to_owned()),
                    detail,
                    value: launch.configurable_value(id, key, setting),
                    kind,
                    available: launch.can_configure(id),
                });
            }
        }
    }
    rows
}

impl Panel {
    pub(super) fn editing(&self) -> bool {
        matches!(self.modal, Some(Modal::Edit { .. }))
    }

    fn select(&mut self, index: usize, len: usize, lines: usize) {
        self.selected = index.min(len.saturating_sub(1));
        self.first = crate::menu::model::keep_in_view(self.first, self.selected, len, lines.max(1));
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn input(
        &mut self,
        launch: &Launch,
        focus: SettingsFocus,
        lines: usize,
        pressed: &Pressed,
        clicked: Option<PauseButton>,
        typed: &[SearchKey],
        wheel: i32,
        commands: &mut Commands,
    ) -> bool {
        if self.modal.is_some() {
            self.modal_input(pressed, clicked, typed, commands);
            return true;
        }
        if focus != SettingsFocus::Rows {
            return false;
        }
        if clicked.is_none() {
            let fold = if pressed.just(KeyCode::ArrowLeft) {
                Some(false)
            } else if pressed.just(KeyCode::ArrowRight) {
                Some(true)
            } else {
                None
            };
            if let Some(open) = fold {
                let rows = rows(launch, self);
                match rows.get(self.selected) {
                    Some(row) if matches!(row.kind, Kind::Heading { .. }) => {
                        self.fold(row, open);
                        return true;
                    }
                    Some(row) if row.kind == Kind::Choice && row.available => {
                        self.status = None;
                        cycle(launch, row, if open { 1 } else { -1 }, commands);
                        return true;
                    }
                    _ => {}
                }
            }
        }
        let step = match clicked {
            Some(PauseButton::CodeModsMove(step)) => step * lines as i32,
            _ if pressed.just(KeyCode::PageUp) => -(lines as i32),
            _ if pressed.just(KeyCode::PageDown) => lines as i32,
            _ if pressed.just(KeyCode::ArrowUp) => -1,
            _ if pressed.just(KeyCode::ArrowDown) => 1,
            _ => wheel,
        };
        let take = pressed.any([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]);
        let clicked_row = match clicked {
            Some(PauseButton::CodeModsRow(index)) => Some(index),
            _ => None,
        };
        if clicked_row.is_none() && step == 0 && (!take || clicked.is_some()) {
            return false;
        }
        let rows = rows(launch, self);
        let index =
            clicked_row.unwrap_or_else(|| self.selected.saturating_add_signed(step as isize));
        self.select(index, rows.len(), lines);
        if let Some(row) = rows
            .get(self.selected)
            .filter(|row| step == 0 && row.available)
        {
            self.status = None;
            self.activate(launch, row, commands);
        }
        true
    }

    fn fold(&mut self, row: &Row, open: bool) {
        let place = (row.id.clone(), row.label.clone());
        if open {
            self.closed.remove(&place);
        } else {
            self.closed.insert(place);
        }
    }

    fn activate(&mut self, launch: &Launch, row: &Row, commands: &mut Commands) {
        let id = row.id.clone();
        match row.kind {
            Kind::Heading { open, .. } => self.fold(row, !open),
            Kind::Package { enabled: false } => {
                let permissions = launch
                    .packages()
                    .find(|(name, _)| *name == id)
                    .map_or_else(String::new, |(_, package)| codemods::permissions(package));
                self.modal = Some(Modal::Permission {
                    id,
                    permissions,
                    confirm: false,
                });
            }
            Kind::Package { enabled: true } => queue_enable(commands, id, None),
            Kind::Bool => {
                queue_config(
                    commands,
                    id,
                    row.key.clone().unwrap(),
                    (row.value != "true").to_string(),
                );
            }
            Kind::Choice => cycle(launch, row, 1, commands),
            Kind::Text | Kind::Int | Kind::Float => {
                self.modal = Some(Modal::Edit {
                    id,
                    key: row.key.clone().unwrap(),
                    title: row.label.clone(),
                    value: row.value.clone(),
                    confirm: true,
                });
            }
        }
    }

    fn modal_input(
        &mut self,
        pressed: &Pressed,
        clicked: Option<PauseButton>,
        typed: &[SearchKey],
        commands: &mut Commands,
    ) {
        let Some(mut modal) = self.modal.take() else {
            return;
        };
        let confirm = match &mut modal {
            Modal::Permission { confirm, .. } => confirm,
            Modal::Edit { value, confirm, .. } => {
                for key in typed {
                    match key {
                        SearchKey::Text(text) if value.len() + text.len() <= 4096 => {
                            value.push_str(text)
                        }
                        SearchKey::Backspace => {
                            value.pop();
                        }
                        _ => {}
                    }
                }
                confirm
            }
        };
        let answer = match clicked {
            Some(PauseButton::CodeModsAnswer(answer)) => Some(answer),
            _ if pressed.just(KeyCode::Escape) => Some(false),
            _ if pressed.any([KeyCode::Enter, KeyCode::NumpadEnter]) => Some(*confirm),
            _ if pressed.any([KeyCode::Tab, KeyCode::ArrowLeft, KeyCode::ArrowRight]) => {
                *confirm = !*confirm;
                None
            }
            _ => None,
        };
        match (answer, modal) {
            (None, modal) => self.modal = Some(modal),
            (Some(false), _) => {}
            (
                Some(true),
                Modal::Permission {
                    id, permissions, ..
                },
            ) => queue_enable(commands, id, Some(permissions)),
            (Some(true), Modal::Edit { id, key, value, .. }) => {
                queue_config(commands, id, key, value)
            }
        }
    }
}

fn queue_enable(commands: &mut Commands, id: String, approved: Option<String>) {
    commands.queue(move |world: &mut World| {
        let result = world
            .resource_mut::<Launch>()
            .set_enabled(&id, approved.as_deref());
        let applied = result.is_ok() && codemods::sync_live_session(world);
        let message = if applied {
            "Code mod selection applied."
        } else {
            "Code mod selection applies on the next game load or new game."
        };
        report(world, result, message);
    });
}

fn queue_config(commands: &mut Commands, id: String, key: String, value: String) {
    commands.queue(move |world: &mut World| {
        let result = codemods::change_config(world, &id, &key, &value);
        report(world, result, "Code mod setting saved.");
    });
}

fn report(world: &mut World, result: std::io::Result<()>, success: &'static str) {
    let status = match result {
        Ok(()) => success,
        Err(error) => {
            warn!("codemod[settings]: {error}");
            "Could not save the code mod change. Check the setting's type and bounds."
        }
    };
    world.resource_mut::<PauseView>().code_mods.status = Some(status);
}

pub(super) fn draw(
    root: &mut ChildSpawnerCommands,
    d: &Drawn,
    look: &PauseLook,
    lb: ListBox,
    panel: &Panel,
    rows: &[Row],
) {
    let f = &look.faces;
    let lines = d.lines.max(1);
    let first = panel.first.min(rows.len().saturating_sub(lines));
    let mut note_top = OPTIONS_TOP;
    for (i, row) in rows.iter().enumerate().skip(first).take(lines) {
        let selected = d.focus == SettingsFocus::Rows && panel.selected == i;
        if let Kind::Heading { count, open } = row.kind {
            title_line(
                root,
                look,
                &row.label,
                count,
                open,
                Some((PauseButton::CodeModsRow(i), selected)),
                lb,
                note_top,
            );
            note_top += OPTION_ROW;
            continue;
        }
        let value = match row.kind {
            Kind::Bool => tr(if row.value == "true" { "On" } else { "Off" }),
            _ => &row.value,
        };
        let value_room = (lb.width * 0.36).max(1.0);
        let value = fit_text(|t| f.entry.font.width(t), value, value_room);
        let label = fit_text(
            |t| f.entry.font.width(t),
            &row.label,
            lb.width - value_room - 32.0,
        );
        let shade = color(if row.available {
            Shade::Bright
        } else {
            Shade::Dim
        });
        let node = boxed(
            from_middle(lb.left, note_top, lb.width, OPTION_ROW),
            selected,
        );
        root.spawn((Button, PauseButton::CodeModsRow(i), node))
            .with_children(|r| {
                sm_text(r, &f.entry, &label, 10.0, BASE, shade);
                sm_text(
                    r,
                    &f.entry,
                    &value,
                    lb.width - 10.0 - f.entry.font.width(&value),
                    BASE,
                    shade,
                );
            });
        note_top += OPTION_ROW;
    }
    if rows.len() > lines {
        for (label, step, x) in [
            ("<", -1, lb.left),
            (">", 1, lb.left + lb.width - OPTION_ROW),
        ] {
            root.spawn((
                Button,
                PauseButton::CodeModsMove(step),
                boxed(from_middle(x, note_top, OPTION_ROW, OPTION_ROW), false),
            ))
            .with_children(|r| sm_text(r, &f.entry, label, 16.0, BASE, color(Shade::Bright)));
        }
        note_top += OPTION_ROW;
    }
    let mut note = rows
        .get(panel.selected)
        .map_or_else(String::new, |row| row.detail.clone());
    if let Some(status) = panel.status {
        note.push('\n');
        note.push_str(tr(status));
    }
    note_lines(root, f, &note, lb, note_top + 10.0);
    if let Some(modal) = &panel.modal {
        draw_modal(root, f, lb, modal);
    }
}

fn draw_modal(root: &mut ChildSpawnerCommands, f: &Faces, lb: ListBox, modal: &Modal) {
    let (title, value, verb, confirm) = match modal {
        Modal::Permission {
            id,
            permissions,
            confirm,
        } => (
            fnv_util::words::trf("Allow permissions for {mod}?", &[("mod", id)]),
            if permissions.is_empty() {
                tr("None").to_owned()
            } else {
                permissions.clone()
            },
            tr("Enable code mod"),
            *confirm,
        ),
        Modal::Edit {
            title,
            value,
            confirm,
            ..
        } => (title.clone(), format!("{value}|"), tr("Save"), *confirm),
    };
    let width = lb.width.min(640.0);
    let left = lb.left + (lb.width - width) / 2.0;
    let height = 260.0;
    let top = (page_h() - height) / 2.0;
    let (border, _) = highlight_colors();
    root.spawn((
        crate::interface::over_spread_view(full(), crate::interface::MIDDLE, true),
        BackgroundColor(Color::BLACK.with_alpha(0.6)),
        Button,
        GlobalZIndex(112),
    ));
    root.spawn((
        Node {
            border: UiRect::all(u(LINE)),
            ..from_middle(left, top, width, height)
        },
        BorderColor::all(border),
        BackgroundColor(Color::BLACK),
        GlobalZIndex(113),
    ))
    .with_children(|b| {
        let title = fit_text(|t| f.entry.font.width(t), &title, width - 32.0);
        sm_text(b, &f.entry, &title, 16.0, 40.0, color(Shade::Bright));
        for (i, line) in note_wrapped(&f.small.font, &value, width - 32.0)
            .into_iter()
            .take(5)
            .enumerate()
        {
            crate::interface::set_line(
                b,
                &f.small,
                &line,
                16.0,
                78.0 + NOTE_STEP * i as f32,
                color(Shade::Bright),
            );
        }
        let bw = (width - 48.0) / 2.0;
        for (text, answer, x) in [(verb, true, 16.0), (tr("Cancel"), false, width - bw - 16.0)] {
            b.spawn((
                Button,
                PauseButton::CodeModsAnswer(answer),
                boxed(at(x, height - ITEM - 12.0, bw, ITEM), confirm == answer),
            ))
            .with_children(|r| {
                sm_text(
                    r,
                    &f.entry,
                    &fit_text(|t| f.entry.font.width(t), text, bw - 20.0),
                    10.0,
                    BASE,
                    color(Shade::Bright),
                )
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codemods::m3b_tests::{discover, installed};
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn code_mod_settings_permission_prompt_requires_acceptance_and_tracks_permission_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let home = fnv_install::EngineHome::new(tmp.path());
        let folder = installed(&home, "new-mod", &["ui"], &[]);
        let prefs = home.root.join("codemods.ini");
        let mut world = World::new();
        world.init_resource::<PauseView>();
        world.insert_resource(discover(&home));
        let click = |world: &mut World, button| {
            world
                .run_system_once(
                    move |mut view: ResMut<PauseView>,
                          launch: Res<Launch>,
                          mut commands: Commands| {
                        let keys = ButtonInput::default();
                        let pressed = Pressed {
                            keys: &keys,
                            extra: Vec::new(),
                        };
                        assert!(view.code_mods.input(
                            &launch,
                            SettingsFocus::Rows,
                            6,
                            &pressed,
                            Some(button),
                            &[],
                            0,
                            &mut commands
                        ));
                    },
                )
                .unwrap();
        };
        click(&mut world, PauseButton::CodeModsRow(0));
        assert!(matches!(&world.resource::<PauseView>().code_mods.modal,
            Some(Modal::Permission { id, permissions, confirm: false }) if id == "new-mod" && permissions == "ui"));
        assert!(!prefs.exists());
        assert!(!world.resource::<Launch>().enabled("new-mod"));
        click(&mut world, PauseButton::CodeModsAnswer(false));
        assert!(!prefs.exists());

        click(&mut world, PauseButton::CodeModsRow(0));
        click(&mut world, PauseButton::CodeModsAnswer(true));
        assert!(std::fs::read_to_string(&prefs)
            .unwrap()
            .contains("[CodeModPermissions]\nnew-mod=ui"));
        assert!(world.resource::<Launch>().enabled("new-mod"));
        assert!(discover(&home).enabled("new-mod"));

        let manifest = folder.join("codemod.toml");
        let text = std::fs::read_to_string(&manifest)
            .unwrap()
            .replace("[\"ui\"]", "[\"ui\", \"config\"]");
        std::fs::write(&manifest, text).unwrap();
        assert!(!discover(&home).enabled("new-mod"));

        click(&mut world, PauseButton::CodeModsRow(0));
        assert!(!world.resource::<Launch>().enabled("new-mod"));
    }

    #[test]
    fn a_mods_settings_show_their_labels_under_category_headings_that_fold() {
        let tmp = tempfile::tempdir().unwrap();
        let home = fnv_install::EngineHome::new(tmp.path());
        let folder = installed(&home, "grouped", &["config"], &[]);
        std::fs::write(
            folder.join("config.toml"),
            r#"
[zoom]
type = "float"
label = "Aiming zoom"
category = "Camera"
default = 50.0
min = 0.0
max = 50.0

[plain]
type = "bool"
default = true

[sling]
type = "bool"
label = "Sling at your side"
category = "Weapon sling"
default = true

[lag]
type = "float"
label = "Follow lag"
category = "Camera"
default = 0.1
"#,
        )
        .unwrap();
        discover(&home).set_enabled("grouped", Some("config")).unwrap();
        let launch = discover(&home);
        let shown = |panel: &Panel| {
            rows(&launch, panel)
                .into_iter()
                .map(|row| match row.kind {
                    Kind::Heading { count, open } => format!("[{}] {count} {open}", row.label),
                    _ => row.label,
                })
                .collect::<Vec<_>>()
        };
        let mut panel = Panel::default();
        assert_eq!(
            shown(&panel)[1..],
            ["plain", "[Camera] 2 true", "Aiming zoom", "Follow lag", "[Weapon sling] 1 true", "Sling at your side"]
        );
        let all = rows(&launch, &panel);
        assert!(all[3].detail.starts_with("Key: zoom."), "{}", all[3].detail);
        panel.fold(&all[2], false);
        assert_eq!(
            shown(&panel)[1..],
            ["plain", "[Camera] 2 false", "[Weapon sling] 1 true", "Sling at your side"]
        );
        let commands_world = World::new();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &commands_world);
        let closed = rows(&launch, &panel);
        panel.activate(&launch, &closed[2], &mut commands);
        assert_eq!(shown(&panel)[3], "Aiming zoom", "Enter opens it again");
    }

    #[test]
    fn no_code_mods_keeps_the_vanilla_settings_rail() {
        let mut layout = SettingsLayout::default();
        let layout = layout.refresh(&[]);
        let vanilla = crate::settings_view::rail(layout);
        assert_eq!(
            settings_rail(layout, false, SettingsScope::default()),
            vanilla
        );
        let with_mods = settings_rail(layout, true, SettingsScope::default());
        assert_eq!(with_mods.len(), vanilla.len() + 1);
        assert!(with_mods.contains(&RailItem::Tab(TAB)));
    }
}
