//! Clean-room INI loader for Reactive Ragdolls v1.8 (Nexus Mods #81591,
//! <https://www.nexusmods.com/newvegas/mods/81591>) settings consumed by NVForever:
//! - `Data\Config\Ragdolls\RagdollSettings.ini`
//!
//! File path and `[Settings]` key names (`fProjectileForce`, `bExtraDeathForce`,
//! `fExtraDeathForceAmount`, `fLandFriction`) are `[documented: Reactive Ragdolls v1.8
//! (Nexus Mods #81591), Config\Ragdolls\RagdollSettings.ini read directly as plain text;
//! no mod DLL or scripts consulted]` (`docs/design/extender-compat.md`,
//! `docs/spec-notes/ext-reactive-ragdolls.md`). The shipped `RagdollSettings.ini` contains
//! no comments explaining any of the four keys, and zero shipped values are quoted or
//! copied here; all four runtime formulas are tagged `[hypothesis]` / `[design]`.
//!
//! Only keys with live engine consumers are parsed; unconsumed keys and
//! `RagdollReactionSettings.ini` are ignored. When `RagdollSettings.ini` is absent from
//! the active data roots, [`ReactiveRagdollsConfig::active`] remains `false` and all
//! accessors return vanilla-neutral defaults (`1.0` / `None`) so unmodded gameplay is
//! completely unchanged.

use std::path::{Path, PathBuf};

/// Data-relative path to the Reactive Ragdolls settings INI.
pub const SETTINGS_INI_PATH: &str = "Config\\Ragdolls\\RagdollSettings.ini";

/// Consumed `[Settings]` keys from `Config\Ragdolls\RagdollSettings.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct RagdollSettings {
    pub projectile_force: f32,
    pub extra_death_force: bool,
    pub extra_death_force_amount: f32,
    pub land_friction: Option<f32>,
}

impl Default for RagdollSettings {
    fn default() -> Self {
        Self {
            projectile_force: 1.0,
            extra_death_force: false,
            extra_death_force_amount: 0.0,
            land_friction: None,
        }
    }
}

/// Reactive Ragdolls runtime configuration loaded from `Data\Config\Ragdolls\RagdollSettings.ini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReactiveRagdollsConfig {
    /// True when `RagdollSettings.ini` was found and parsed.
    pub active: bool,
    pub settings: RagdollSettings,
}

impl ReactiveRagdollsConfig {
    /// Whether Reactive Ragdolls INI overrides are active.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Multiplier for projectile ragdoll shoves (`1.0` when inactive)
    /// `[hypothesis, docs/spec-notes/ext-reactive-ragdolls.md]`.
    pub fn projectile_force_mult(&self) -> f32 {
        if self.active && self.settings.projectile_force.is_finite() {
            self.settings.projectile_force.max(0.0)
        } else {
            1.0
        }
    }

    /// Multiplier for killing-blow extra death force (`1.0` when inactive or disabled),
    /// scaled as `(1.0 + fExtraDeathForceAmount).max(0.0)`
    /// `[hypothesis, docs/spec-notes/ext-reactive-ragdolls.md]`.
    pub fn extra_death_force_mult(&self) -> f32 {
        if self.active && self.settings.extra_death_force && self.settings.extra_death_force_amount.is_finite() {
            (1.0 + self.settings.extra_death_force_amount).max(0.0)
        } else {
            1.0
        }
    }

    /// Optional ragdoll land friction override (`None` when inactive, unset, or negative)
    /// `[design, docs/spec-notes/ext-reactive-ragdolls.md]`.
    pub fn land_friction(&self) -> Option<f32> {
        self.active.then_some(self.settings.land_friction).flatten().filter(|v| v.is_finite() && *v >= 0.0)
    }

    /// Parse consumed `[Settings]` keys from `RagdollSettings.ini` text into `self.settings`.
    pub fn parse_settings_ini(&mut self, text: &str) {
        let mut section = String::new();
        for line in strip_bom(text).lines() {
            let trimmed = strip_comment(line);
            if trimmed.is_empty() {
                continue;
            }
            if let Some(sec) = parse_section(trimmed) {
                section = sec;
                continue;
            }
            if !section.is_empty() && section != "settings" {
                continue;
            }
            let Some((raw_k, raw_v)) = trimmed.split_once('=') else { continue };
            let key = raw_k.trim().to_ascii_lowercase();
            let val = raw_v.trim();
            match key.as_str() {
                "fprojectileforce" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.projectile_force = f;
                    }
                }
                "bextradeathforce" => {
                    if let Some(b) = parse_bool(val) {
                        self.settings.extra_death_force = b;
                    }
                }
                "fextradeathforceamount" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.extra_death_force_amount = f;
                    }
                }
                "flandfriction" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.land_friction = Some(f);
                    }
                }
                _ => {}
            }
        }
        self.active = true;
    }
}

/// Load `RagdollSettings.ini` from the active `mod_files` read roots (loose disk + host VFS).
/// Returns an inactive default config when absent.
pub fn load_from_data() -> ReactiveRagdollsConfig {
    let mut cfg = ReactiveRagdollsConfig::default();
    if let Some(bytes) = crate::mod_files::read_data_file(SETTINGS_INI_PATH) {
        cfg.parse_settings_ini(&String::from_utf8_lossy(&bytes));
    }
    cfg
}

/// Load `RagdollSettings.ini` from explicit data roots (first root containing the file wins,
/// matching `mod_files` precedence). Returns an inactive default config when absent.
pub fn load_from_roots(roots: &[PathBuf]) -> ReactiveRagdollsConfig {
    let mut cfg = ReactiveRagdollsConfig::default();
    if let Some(text) = read_first_from_roots(roots, SETTINGS_INI_PATH) {
        cfg.parse_settings_ini(&text);
    }
    cfg
}

fn read_first_from_roots(roots: &[PathBuf], rel: &str) -> Option<String> {
    for root in roots {
        if let Some(path) = find_file_ci(root, rel) {
            if let Ok(bytes) = std::fs::read(path) {
                return Some(String::from_utf8_lossy(&bytes).into_owned());
            }
        }
    }
    None
}

fn find_file_ci(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut cur = base.to_path_buf();
    let parts: Vec<&str> = rel.split(['\\', '/']).filter(|s| !s.is_empty()).collect();
    for (idx, part) in parts.iter().enumerate() {
        let is_last = idx + 1 == parts.len();
        let direct = cur.join(part);
        if (is_last && direct.is_file()) || (!is_last && direct.is_dir()) {
            cur = direct;
            continue;
        }
        let found = std::fs::read_dir(&cur)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                ((is_last && p.is_file()) || (!is_last && p.is_dir()))
                    && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(part))
            })?;
        cur = found;
    }
    Some(cur)
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}')
        .or_else(|| text.strip_prefix("\u{ef}\u{bb}\u{bf}"))
        .unwrap_or(text)
}

fn strip_comment(raw: &str) -> &str {
    let mut in_quotes = false;
    for (idx, ch) in raw.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ';' | '#' if !in_quotes => return raw[..idx].trim(),
            _ => {}
        }
    }
    raw.trim()
}

fn parse_section(line: &str) -> Option<String> {
    let rest = line.strip_prefix('[')?;
    let end = rest.find(']')?;
    let name = rest[..end].trim();
    (!name.is_empty()).then(|| name.to_ascii_lowercase())
}

fn parse_bool(raw: &str) -> Option<bool> {
    let s = raw.trim().trim_matches('"').trim();
    match s.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => s.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v != 0.0),
    }
}

fn parse_f32(raw: &str) -> Option<f32> {
    let s = raw.trim().trim_matches('"').trim();
    s.parse::<f32>().ok().filter(|v| v.is_finite())
}
