//! Clean-room INI loader for Reactive Ragdolls configuration files:
//! - `Data\Config\Ragdolls\RagdollSettings.ini`
//! - `Data\Config\Ragdolls\RagdollReactionSettings.ini`
//!
//! [design, #6767: clean-room INI parser + physics consumer active strictly when
//! `Data/Config/Ragdolls/*.ini` is present; vanilla defaults `1.0`/`None` unchanged
//! when absent; no third-party DLL or source consulted].
//!
//! When neither INI file is present in the active data roots,
//! [`ReactiveRagdollsConfig::active`] remains `false` and all multiplier/override
//! accessors return vanilla-neutral defaults so unmodded gameplay is completely
//! unchanged.

use std::path::{Path, PathBuf};

/// Data-relative path to the main Reactive Ragdolls settings INI.
pub const SETTINGS_INI_PATH: &str = "Config\\Ragdolls\\RagdollSettings.ini";

/// Data-relative path to the Reactive Ragdolls reaction tuning INI.
pub const REACTION_SETTINGS_INI_PATH: &str = "Config\\Ragdolls\\RagdollReactionSettings.ini";

/// `[Settings]` from `Config\Ragdolls\RagdollSettings.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct RagdollSettings {
    pub ragdoll_momentum: bool,
    pub corpse_toucher: bool,
    pub ragdoll_feedback: bool,
    pub death_reaction: i32,
    pub death_reactions_enabled: bool,
    pub death_reaction_chance: f32,
    pub projectile_force: f32,
    pub extra_death_force: bool,
    pub extra_death_force_amount: f32,
    pub melee_unarmed_force_amount: f32,
    pub land_friction: Option<f32>,
    pub explosion_force_linear: f32,
    pub explosion_force_angular: f32,
    pub body_buoyancy: Option<f32>,
    pub limb_buoyancy: Option<f32>,
    pub water_physics_lod: Option<f32>,
    pub grab_strength: Option<f32>,
}

impl Default for RagdollSettings {
    fn default() -> Self {
        Self {
            ragdoll_momentum: false,
            corpse_toucher: false,
            ragdoll_feedback: false,
            death_reaction: 0,
            death_reactions_enabled: false,
            death_reaction_chance: 0.0,
            projectile_force: 1.0,
            extra_death_force: false,
            extra_death_force_amount: 0.0,
            melee_unarmed_force_amount: 0.0,
            land_friction: None,
            explosion_force_linear: 1.0,
            explosion_force_angular: 1.0,
            body_buoyancy: None,
            limb_buoyancy: None,
            water_physics_lod: None,
            grab_strength: None,
        }
    }
}

/// `[HitReaction]` from `Config\Ragdolls\RagdollReactionSettings.ini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HitReactionSettings {
    pub standing: bool,
    pub standing_chance: i32,
    pub no_standing_shotgun: bool,
    pub no_standing_melee: bool,
    pub health_damage_standing_threshold: i32,
    pub health_damage_grab_threshold: i32,
    pub head_grab_chance: i32,
    pub stiffness: bool,
    pub grab_mult: f32,
    pub shake_amount: f32,
}

/// `[FireReaction]` from `Config\Ragdolls\RagdollReactionSettings.ini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FireReactionSettings {
    pub flail_mult: f32,
    pub flail_timer: f32,
}

/// `[ExplosionReaction]` from `Config\Ragdolls\RagdollReactionSettings.ini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExplosionReactionSettings {
    pub flail_mult: f32,
    pub flail_timer: f32,
    pub health_damage_flail_threshold: f32,
}

/// `[ElectrocutionReaction]` from `Config\Ragdolls\RagdollReactionSettings.ini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ElectrocutionReactionSettings {
    pub shake_amount: f32,
}

/// `[SimpleDeathReaction]` from `Config\Ragdolls\RagdollReactionSettings.ini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SimpleDeathReactionSettings {
    pub simple_angular_velocity: f32,
}

/// All reaction sections from `Config\Ragdolls\RagdollReactionSettings.ini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RagdollReactionSettings {
    pub hit: HitReactionSettings,
    pub fire: FireReactionSettings,
    pub explosion: ExplosionReactionSettings,
    pub electrocution: ElectrocutionReactionSettings,
    pub simple_death: SimpleDeathReactionSettings,
}

/// Combined Reactive Ragdolls runtime configuration loaded from `Data\Config\Ragdolls\`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReactiveRagdollsConfig {
    /// True when at least one Reactive Ragdolls INI file was found and parsed.
    pub active: bool,
    /// Number of INI files loaded (`0`, `1`, or `2`).
    pub files_loaded: usize,
    pub settings: RagdollSettings,
    pub reactions: RagdollReactionSettings,
}

impl ReactiveRagdollsConfig {
    /// Whether any Reactive Ragdolls INI override is active.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Multiplier for projectile ragdoll shoves (`1.0` when inactive).
    pub fn projectile_force_mult(&self) -> f32 {
        if self.active && self.settings.projectile_force.is_finite() {
            self.settings.projectile_force.max(0.0)
        } else {
            1.0
        }
    }

    /// Multiplier for killing-blow extra death force (`1.0` when inactive or disabled).
    pub fn extra_death_force_mult(&self) -> f32 {
        if self.active && self.settings.extra_death_force && self.settings.extra_death_force_amount.is_finite() {
            (1.0 + self.settings.extra_death_force_amount).max(0.0)
        } else {
            1.0
        }
    }

    /// Multiplier for linear explosion impulses on ragdolls (`1.0` when inactive).
    pub fn explosion_force_linear_mult(&self) -> f32 {
        if self.active && self.settings.explosion_force_linear.is_finite() {
            self.settings.explosion_force_linear.max(0.0)
        } else {
            1.0
        }
    }

    /// Multiplier for angular explosion impulses on ragdolls (`1.0` when inactive).
    pub fn explosion_force_angular_mult(&self) -> f32 {
        if self.active && self.settings.explosion_force_angular.is_finite() {
            self.settings.explosion_force_angular.max(0.0)
        } else {
            1.0
        }
    }

    /// Optional ragdoll land friction override (`None` when inactive or unset).
    pub fn land_friction(&self) -> Option<f32> {
        self.active.then_some(self.settings.land_friction).flatten().filter(|v| v.is_finite() && *v >= 0.0)
    }

    /// Optional body buoyancy override (`None` when inactive or unset).
    pub fn body_buoyancy(&self) -> Option<f32> {
        self.active.then_some(self.settings.body_buoyancy).flatten().filter(|v| v.is_finite())
    }

    /// Optional limb buoyancy override (`None` when inactive or unset).
    pub fn limb_buoyancy(&self) -> Option<f32> {
        self.active.then_some(self.settings.limb_buoyancy).flatten().filter(|v| v.is_finite())
    }

    /// Optional corpse grab strength override (`None` when inactive or unset).
    pub fn grab_strength(&self) -> Option<f32> {
        self.active.then_some(self.settings.grab_strength).flatten().filter(|v| v.is_finite() && *v >= 0.0)
    }

    /// Parse `RagdollSettings.ini` text into `self.settings`.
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
                "bragdollmomentum" => {
                    if let Some(b) = parse_bool(val) {
                        self.settings.ragdoll_momentum = b;
                    }
                }
                "bcorpsetoucher" => {
                    if let Some(b) = parse_bool(val) {
                        self.settings.corpse_toucher = b;
                    }
                }
                "bragdollfeedback" => {
                    if let Some(b) = parse_bool(val) {
                        self.settings.ragdoll_feedback = b;
                    }
                }
                "ideathreaction" => {
                    if let Some(i) = parse_i32(val) {
                        self.settings.death_reaction = i;
                    }
                }
                "ideathreactions" => {
                    if let Some(b) = parse_bool(val) {
                        self.settings.death_reactions_enabled = b;
                    }
                }
                "fdeathreactionchance" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.death_reaction_chance = f;
                    }
                }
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
                "fmeleeunarmedforceamount" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.melee_unarmed_force_amount = f;
                    }
                }
                "flandfriction" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.land_friction = Some(f);
                    }
                }
                "fexplosionforcelinear" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.explosion_force_linear = f;
                    }
                }
                "fexplosionforceangular" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.explosion_force_angular = f;
                    }
                }
                "fbodybuoyancy" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.body_buoyancy = Some(f);
                    }
                }
                "flimbbuoyancy" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.limb_buoyancy = Some(f);
                    }
                }
                "fwaterphysicslod" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.water_physics_lod = Some(f);
                    }
                }
                "fgrabstrength" => {
                    if let Some(f) = parse_f32(val) {
                        self.settings.grab_strength = Some(f);
                    }
                }
                _ => {}
            }
        }
        self.active = true;
    }

    /// Parse `RagdollReactionSettings.ini` text into `self.reactions`.
    pub fn parse_reaction_settings_ini(&mut self, text: &str) {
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
            let Some((raw_k, raw_v)) = trimmed.split_once('=') else { continue };
            let key = raw_k.trim().to_ascii_lowercase();
            let val = raw_v.trim();
            match (section.as_str(), key.as_str()) {
                ("hitreaction", "bstanding") => {
                    if let Some(b) = parse_bool(val) {
                        self.reactions.hit.standing = b;
                    }
                }
                ("hitreaction", "istandingchance") => {
                    if let Some(i) = parse_i32(val) {
                        self.reactions.hit.standing_chance = i;
                    }
                }
                ("hitreaction", "bnostandingshotgun") => {
                    if let Some(b) = parse_bool(val) {
                        self.reactions.hit.no_standing_shotgun = b;
                    }
                }
                ("hitreaction", "bnostandingmelee") => {
                    if let Some(b) = parse_bool(val) {
                        self.reactions.hit.no_standing_melee = b;
                    }
                }
                ("hitreaction", "ihealthdamagestandingthreshold") => {
                    if let Some(i) = parse_i32(val) {
                        self.reactions.hit.health_damage_standing_threshold = i;
                    }
                }
                ("hitreaction", "ihealthdamagegrabthreshold") => {
                    if let Some(i) = parse_i32(val) {
                        self.reactions.hit.health_damage_grab_threshold = i;
                    }
                }
                ("hitreaction", "iheadgrabchance") => {
                    if let Some(i) = parse_i32(val) {
                        self.reactions.hit.head_grab_chance = i;
                    }
                }
                ("hitreaction", "bstiffness") => {
                    if let Some(b) = parse_bool(val) {
                        self.reactions.hit.stiffness = b;
                    }
                }
                ("hitreaction", "fgrabmult") => {
                    if let Some(f) = parse_f32(val) {
                        self.reactions.hit.grab_mult = f;
                    }
                }
                ("hitreaction", "fshakeamount") => {
                    if let Some(f) = parse_f32(val) {
                        self.reactions.hit.shake_amount = f;
                    }
                }
                ("firereaction", "fflailmult") => {
                    if let Some(f) = parse_f32(val) {
                        self.reactions.fire.flail_mult = f;
                    }
                }
                ("firereaction", "fflailtimer") => {
                    if let Some(f) = parse_f32(val) {
                        self.reactions.fire.flail_timer = f;
                    }
                }
                ("explosionreaction", "fflailmult") => {
                    if let Some(f) = parse_f32(val) {
                        self.reactions.explosion.flail_mult = f;
                    }
                }
                ("explosionreaction", "fflailtimer") => {
                    if let Some(f) = parse_f32(val) {
                        self.reactions.explosion.flail_timer = f;
                    }
                }
                ("explosionreaction", "fhealthdamageflailthreshold") => {
                    if let Some(f) = parse_f32(val) {
                        self.reactions.explosion.health_damage_flail_threshold = f;
                    }
                }
                ("electrocutionreaction", "fshakeamount") => {
                    if let Some(f) = parse_f32(val) {
                        self.reactions.electrocution.shake_amount = f;
                    }
                }
                ("simpledeathreaction", "fsimpleangularvelocity") => {
                    if let Some(f) = parse_f32(val) {
                        self.reactions.simple_death.simple_angular_velocity = f;
                    }
                }
                _ => {}
            }
        }
        self.active = true;
    }
}

/// Load Reactive Ragdolls INIs from the active `mod_files` read roots (loose disk + host VFS).
/// Returns an inactive default config when neither INI exists.
pub fn load_from_data() -> ReactiveRagdollsConfig {
    let mut cfg = ReactiveRagdollsConfig::default();
    if let Some(bytes) = crate::mod_files::read_data_file(SETTINGS_INI_PATH) {
        cfg.parse_settings_ini(&String::from_utf8_lossy(&bytes));
        cfg.files_loaded += 1;
    }
    if let Some(bytes) = crate::mod_files::read_data_file(REACTION_SETTINGS_INI_PATH) {
        cfg.parse_reaction_settings_ini(&String::from_utf8_lossy(&bytes));
        cfg.files_loaded += 1;
    }
    cfg
}

/// Load Reactive Ragdolls INIs from explicit data roots (first root containing each file wins,
/// matching `mod_files` precedence). Returns an inactive default config when absent.
pub fn load_from_roots(roots: &[PathBuf]) -> ReactiveRagdollsConfig {
    let mut cfg = ReactiveRagdollsConfig::default();
    if let Some(text) = read_first_from_roots(roots, SETTINGS_INI_PATH) {
        cfg.parse_settings_ini(&text);
        cfg.files_loaded += 1;
    }
    if let Some(text) = read_first_from_roots(roots, REACTION_SETTINGS_INI_PATH) {
        cfg.parse_reaction_settings_ini(&text);
        cfg.files_loaded += 1;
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

fn parse_i32(raw: &str) -> Option<i32> {
    let s = raw.trim().trim_matches('"').trim();
    if let Ok(i) = s.parse::<i32>() {
        return Some(i);
    }
    s.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.trunc() as i32)
}

fn parse_f32(raw: &str) -> Option<f32> {
    let s = raw.trim().trim_matches('"').trim();
    s.parse::<f32>().ok().filter(|v| v.is_finite())
}
