use crate::files::read_bounded_handle;
use anyhow::{ensure, Context, Result};
use fnv_vfs::anchored::AnchoredDir;
use std::{collections::BTreeMap, ffi::OsStr, io::ErrorKind, path::Path};

pub const MAX_CONFIG_BYTES: usize = 64 * 1024;
pub const MAX_INI_BYTES: usize = 256 * 1024;
pub const MAX_CONFIG_KEYS: usize = 128;
pub const MAX_CONFIG_KEY_BYTES: usize = 64;
pub const MAX_CONFIG_TEXT_BYTES: usize = 4096;
/// A setting's shown name and its category heading.
pub const MAX_CONFIG_LABEL_BYTES: usize = 128;

#[derive(Clone, Debug, PartialEq)]
pub enum ConfigValue {
    Float(f64),
    Int(i64),
    Bool(bool),
    Text(String),
}

#[derive(Clone, Debug)]
pub struct ConfigKey {
    pub default: ConfigValue,
    pub min: Option<ConfigValue>,
    pub max: Option<ConfigValue>,
    pub description: Option<String>,
    /// The name the settings page shows; the key when absent.
    pub label: Option<String>,
    /// The heading the settings page groups the setting under; none puts it first.
    pub category: Option<String>,
    /// A text setting's choices, in the order the settings page cycles them; empty for free
    /// text (and for every other type).
    pub options: Vec<String>,
}

/// The most choices a text setting's `options` may list.
pub const MAX_CONFIG_OPTIONS: usize = 32;

#[derive(Clone, Debug, Default)]
pub struct ConfigSchema {
    pub keys: BTreeMap<String, ConfigKey>,
    /// The keys in the order config.toml writes them.
    pub order: Vec<String>,
}

/// One heading of a mod's settings and its keys, in config.toml order.
pub type ConfigGroup<'a> = (Option<&'a str>, Vec<(&'a str, &'a ConfigKey)>);

fn valid_value(value: &ConfigValue) -> bool {
    match value {
        ConfigValue::Float(v) => v.is_finite(),
        ConfigValue::Text(s) => s.len() <= MAX_CONFIG_TEXT_BYTES,
        _ => true,
    }
}

fn at_least(value: &ConfigValue, min: &ConfigValue) -> bool {
    match (value, min) {
        (ConfigValue::Float(v), ConfigValue::Float(m)) => v >= m,
        (ConfigValue::Int(v), ConfigValue::Int(m)) => v >= m,
        _ => false,
    }
}

impl ConfigKey {
    fn contains(&self, value: &ConfigValue) -> bool {
        valid_value(value)
            && (self.options.is_empty()
                || matches!(value, ConfigValue::Text(s) if self.options.contains(s)))
            && self.min.as_ref().is_none_or(|min| at_least(value, min))
            && self.max.as_ref().is_none_or(|max| at_least(max, value))
    }

    fn parse_ini(&self, text: &str) -> Option<ConfigValue> {
        let value = match self.default {
            ConfigValue::Float(_) => ConfigValue::Float(text.parse().ok()?),
            ConfigValue::Int(_) => ConfigValue::Int(text.parse().ok()?),
            ConfigValue::Bool(_) => ConfigValue::Bool(match text {
                "true" | "1" => true,
                "false" | "0" => false,
                _ => return None,
            }),
            ConfigValue::Text(_) => ConfigValue::Text(text.to_owned()),
        };
        self.contains(&value).then_some(value)
    }
}

impl ConfigSchema {
    /// Each top-level table is a setting with type, default and optional metadata.
    pub fn parse(text: &str) -> Result<Self> {
        ensure!(
            text.len() <= MAX_CONFIG_BYTES,
            "config.toml exceeds its byte limit"
        );
        let raw: BTreeMap<String, toml::Spanned<toml::Value>> = toml::from_str(text)?;
        ensure!(raw.len() <= MAX_CONFIG_KEYS, "too many settings");
        let mut order: Vec<(usize, String)> = raw
            .iter()
            .map(|(key, row)| (row.span().start, key.clone()))
            .collect();
        order.sort();
        let mut keys = BTreeMap::new();
        for (key, row) in raw {
            let row = row.into_inner();
            ensure!(
                !key.is_empty()
                    && key.len() <= MAX_CONFIG_KEY_BYTES
                    && key
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c)),
                "invalid config key {key:?}"
            );
            let row = row
                .as_table()
                .with_context(|| format!("{key}: expected a table"))?;
            let kind = row
                .get("type")
                .and_then(toml::Value::as_str)
                .context("missing config type")?;
            let typed = |value: &toml::Value| {
                let value = match kind {
                    "float" => ConfigValue::Float(
                        value
                            .as_float()
                            .or_else(|| value.as_integer().map(|i| i as f64))?,
                    ),
                    "int" => ConfigValue::Int(value.as_integer()?),
                    "bool" => ConfigValue::Bool(value.as_bool()?),
                    "text" => ConfigValue::Text(value.as_str()?.to_owned()),
                    _ => return None,
                };
                valid_value(&value).then_some(value)
            };
            let field = |name: &str| {
                row.get(name)
                    .map(|value| typed(value).with_context(|| format!("{key}: invalid {name}")))
                    .transpose()
            };
            let words = |name: &str, most: usize| {
                row.get(name)
                    .map(|v| {
                        v.as_str()
                            .filter(|s| s.len() <= most && !s.trim().is_empty())
                            .map(|s| s.trim().to_owned())
                            .with_context(|| format!("{key}: invalid {name}"))
                    })
                    .transpose()
            };
            let description = words("description", MAX_CONFIG_TEXT_BYTES)?;
            let label = words("label", MAX_CONFIG_LABEL_BYTES)?;
            let category = words("category", MAX_CONFIG_LABEL_BYTES)?;
            let options = match row.get("options") {
                None => Vec::new(),
                Some(list) => {
                    let list = list
                        .as_array()
                        .filter(|l| kind == "text" && !l.is_empty() && l.len() <= MAX_CONFIG_OPTIONS)
                        .with_context(|| format!("{key}: invalid options (a text setting's list of 1 to {MAX_CONFIG_OPTIONS} choices)"))?;
                    let mut out: Vec<String> = Vec::with_capacity(list.len());
                    for v in list {
                        let s = v
                            .as_str()
                            .filter(|s| !s.trim().is_empty() && s.len() <= MAX_CONFIG_LABEL_BYTES)
                            .with_context(|| format!("{key}: invalid option {v:?}"))?;
                        ensure!(!out.iter().any(|o| o == s), "{key}: option {s:?} twice");
                        out.push(s.to_owned());
                    }
                    out
                }
            };
            let setting = ConfigKey {
                default: field("default")?.with_context(|| format!("{key}: missing default"))?,
                min: field("min")?,
                max: field("max")?,
                description,
                label,
                category,
                options,
            };
            ensure!(
                setting.contains(&setting.default),
                "{key}: default violates bounds"
            );
            keys.insert(key, setting);
        }
        Ok(Self {
            keys,
            order: order.into_iter().map(|(_, key)| key).collect(),
        })
    }

    /// The settings grouped by category for the settings page: the uncategorised
    /// first, then each category where its first key stands, keys in file order.
    pub fn groups(&self) -> Vec<ConfigGroup<'_>> {
        let mut groups: Vec<ConfigGroup<'_>> = Vec::new();
        let ordered = self
            .order
            .iter()
            .filter_map(|key| self.keys.get_key_value(key))
            .chain(self.keys.iter().filter(|(key, _)| !self.order.contains(key)));
        for (key, setting) in ordered {
            let category = setting.category.as_deref();
            let at = match groups.iter().position(|(c, _)| *c == category) {
                Some(at) => at,
                None if category.is_none() => {
                    groups.insert(0, (None, Vec::new()));
                    0
                }
                None => {
                    groups.push((category, Vec::new()));
                    groups.len() - 1
                }
            };
            groups[at].1.push((key, setting));
        }
        groups
    }

    pub(crate) fn read(anchor: &AnchoredDir) -> Result<Self> {
        let (file, meta) = match anchor.open_file(OsStr::new("config.toml"), true) {
            Ok(handle) => handle,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        Self::parse(std::str::from_utf8(&read_bounded_handle(
            file,
            meta,
            MAX_CONFIG_BYTES,
        )?)?)
    }

    pub(crate) fn values(&self, id: &str, ini: &str) -> BTreeMap<String, ConfigValue> {
        let mut values: BTreeMap<_, _> = self
            .keys
            .iter()
            .map(|(key, setting)| (key.clone(), setting.default.clone()))
            .collect();
        if ini.len() > MAX_INI_BYTES {
            return values;
        }
        let mut inside = false;
        for line in ini.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if line.starts_with('[') {
                inside = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) == Some(id);
            } else if inside && !line.starts_with([';', '#']) {
                if let Some((key, text)) = line.split_once('=') {
                    let key = key.trim();
                    if let Some(setting) = self.keys.get(key) {
                        values.insert(
                            key.to_owned(),
                            setting
                                .parse_ini(text.trim())
                                .unwrap_or_else(|| setting.default.clone()),
                        );
                    }
                }
            }
        }
        values
    }
}

pub(crate) fn overrides(home: &Path) -> String {
    let bytes = AnchoredDir::open(home)
        .and_then(|dir| dir.open_file(OsStr::new("codemods.ini"), true))
        .and_then(|(file, meta)| read_bounded_handle(file, meta, MAX_INI_BYTES));
    let mut ini = match bytes {
        Ok(bytes) => String::from_utf8(bytes).unwrap_or_default(),
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => {
            tracing::warn!("code-mod settings unavailable: {e}");
            String::new()
        }
    };
    if let Ok(test) = std::env::var(TEST_INI) {
        ini.push_str(&test_ini(&test));
    }
    ini
}

/// A test aid: settings laid over `codemods.ini` for one run, so a smoke
/// scenario sets a mod's settings without writing the player's file (the
/// home is the player's). `|` stands for a line break:
/// `[motion-overhaul]|npc_count = 20`. Later lines win.
pub(crate) const TEST_INI: &str = "NVF_PLAY_TEST_CODEMOD_INI";

fn test_ini(text: &str) -> String {
    let lines = text.replace('|', "\n");
    tracing::info!("code-mod settings: the test aid lays {lines:?} over codemods.ini");
    format!("\n{lines}\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_text_settings_options_hold_its_value_to_them() {
        let schema = ConfigSchema::parse(
            r#"
[button]
type = "text"
default = "D-pad left"
options = ["D-pad left", "D-pad right"]
"#,
        )
        .unwrap();
        let key = &schema.keys["button"];
        assert_eq!(key.options, ["D-pad left", "D-pad right"]);
        assert_eq!(key.parse_ini("D-pad right"), Some(ConfigValue::Text("D-pad right".into())));
        assert_eq!(key.parse_ini("Y"), None, "a value not among the options is the default's");
        for bad in [
            r#"x = { type = "text", default = "c", options = ["a", "b"] }"#,
            r#"x = { type = "int", default = 1, options = ["1"] }"#,
            r#"x = { type = "text", default = "a", options = [] }"#,
            r#"x = { type = "text", default = "a", options = ["a", "a"] }"#,
            r#"x = { type = "text", default = "a", options = ["a", 2] }"#,
        ] {
            assert!(ConfigSchema::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn labels_and_categories_group_settings_in_the_order_config_toml_writes_them() {
        let schema = ConfigSchema::parse(
            r#"
beta = { type = "text", default = "x", label = " Beta ", category = "Look" }

[zeta]
type = "bool"
default = true
label = "Zeta on"
category = "Look"

[alpha]
type = "float"
default = 0.5
min = 0
max = 1

[mid]
type = "int"
default = 3
category = "Camera"
"#,
        )
        .unwrap();
        assert_eq!(schema.order, ["beta", "zeta", "alpha", "mid"]);
        assert_eq!(schema.keys["beta"].label.as_deref(), Some("Beta"));
        assert_eq!(schema.keys["alpha"].label, None);
        let groups: Vec<(Option<&str>, Vec<&str>)> = schema
            .groups()
            .into_iter()
            .map(|(c, keys)| (c, keys.into_iter().map(|(k, _)| k).collect()))
            .collect();
        assert_eq!(
            groups,
            [
                (None, vec!["alpha"]),
                (Some("Look"), vec!["beta", "zeta"]),
                (Some("Camera"), vec!["mid"]),
            ]
        );
        for bad in [
            "[a]\ntype = \"bool\"\ndefault = true\nlabel = 3\n",
            "[a]\ntype = \"bool\"\ndefault = true\ncategory = \"  \"\n",
        ] {
            assert!(ConfigSchema::parse(bad).is_err(), "{bad}");
        }
        let long = format!(
            "[a]\ntype = \"bool\"\ndefault = true\nlabel = \"{}\"\n",
            "x".repeat(MAX_CONFIG_LABEL_BYTES + 1)
        );
        assert!(ConfigSchema::parse(&long).is_err());
    }

    #[test]
    fn the_test_aid_s_settings_win_over_the_file_s() {
        let config = ConfigSchema::parse(
            "[npc_count]\ntype = \"float\"\ndefault = 6.0\nmin = 0.0\nmax = 20.0\n",
        )
        .unwrap();
        let ini = format!("[m]\nnpc_count = 4\n{}", test_ini("[m]|npc_count = 20"));
        assert_eq!(config.values("m", &ini)["npc_count"], ConfigValue::Float(20.0));
    }

    #[test]
    fn overrides_reject_linked_paths_and_enforce_the_handle_limit() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        fs::create_dir(&home).unwrap();
        let file = home.join("codemods.ini");
        assert!(overrides(&home).is_empty());

        let config = "[bounty]\ncap_threshold=4\n";
        fs::write(&file, config).unwrap();
        assert_eq!(overrides(&home), config);
        let linked_home = temp.path().join("linked-home");
        crate::files::link_dir(&home, &linked_home);
        assert!(overrides(&linked_home).is_empty());

        let outside = temp.path().join("outside.ini");
        fs::rename(&file, &outside).unwrap();
        fs::hard_link(&outside, &file).unwrap();
        assert!(overrides(&home).is_empty());
        fs::remove_file(&file).unwrap();

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, &file).unwrap();
            assert!(overrides(&home).is_empty());
            fs::remove_file(&file).unwrap();
        }

        fs::write(&file, vec![b'x'; MAX_INI_BYTES]).unwrap();
        assert_eq!(overrides(&home).len(), MAX_INI_BYTES);
        fs::write(&file, vec![b'x'; MAX_INI_BYTES + 1]).unwrap();
        assert!(overrides(&home).is_empty());
    }
}
