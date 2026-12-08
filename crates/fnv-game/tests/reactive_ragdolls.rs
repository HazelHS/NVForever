//! Clean-room unit and root-loading tests for consumed Reactive Ragdolls INI keys
//! (`Data\Config\Ragdolls\RagdollSettings.ini`). All fixture values are synthetic.

use fnv_game::reactive_ragdolls::{load_from_roots, ReactiveRagdollsConfig};
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nvf_reactive_ragdolls_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn absent_ini_leaves_vanilla_defaults_inactive() {
    let root = temp_dir("vanilla");
    let cfg = load_from_roots(std::slice::from_ref(&root));
    let _ = std::fs::remove_dir_all(&root);

    assert!(!cfg.is_active());
    assert_eq!(cfg.projectile_force_mult(), 1.0);
    assert_eq!(cfg.extra_death_force_mult(), 1.0);
    assert_eq!(cfg.land_friction(), None);
}

#[test]
fn parses_consumed_ragdoll_settings_keys_from_data_roots() {
    let root = temp_dir("synthetic");
    let dir = root.join("Config").join("Ragdolls");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("RagdollSettings.ini"),
        "\u{feff}[Settings]\n\
         ; synthetic values for consumed keys only\n\
         fProjectileForce=2.0\n\
         bExtraDeathForce=1\n\
         fExtraDeathForceAmount=0.5\n\
         fLandFriction=3.0\n\
         bIgnoredUnconsumedKey=1\n",
    )
    .unwrap();

    let cfg = load_from_roots(std::slice::from_ref(&root));
    let _ = std::fs::remove_dir_all(&root);

    assert!(cfg.is_active());
    assert!((cfg.projectile_force_mult() - 2.0).abs() < 1e-6);
    assert!((cfg.extra_death_force_mult() - 1.5).abs() < 1e-6);
    assert!((cfg.land_friction().unwrap() - 3.0).abs() < 1e-6);
}

#[test]
fn earlier_root_takes_precedence_and_negative_values_clamp() {
    let hi = temp_dir("hi");
    let lo = temp_dir("lo");
    for (root, force) in [(&hi, "0.5"), (&lo, "2.0")] {
        let dir = root.join("config").join("ragdolls");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ragdollsettings.ini"), format!("[Settings]\nfProjectileForce={force}\n")).unwrap();
    }
    let cfg = load_from_roots(&[hi.clone(), lo.clone()]);
    let _ = std::fs::remove_dir_all(&hi);
    let _ = std::fs::remove_dir_all(&lo);
    assert!(cfg.is_active());
    assert!((cfg.projectile_force_mult() - 0.5).abs() < 1e-6);

    let mut clamped = ReactiveRagdollsConfig::default();
    clamped.parse_settings_ini(
        "[Settings]\n\
         fProjectileForce=-2.0\n\
         bExtraDeathForce=0\n\
         fExtraDeathForceAmount=3.0\n\
         fLandFriction=-1.0\n",
    );
    assert_eq!(clamped.projectile_force_mult(), 0.0);
    assert_eq!(clamped.extra_death_force_mult(), 1.0);
    assert_eq!(clamped.land_friction(), None);
}
