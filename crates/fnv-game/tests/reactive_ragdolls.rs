//! Clean-room unit & root-loading tests for Reactive Ragdolls INI overrides
//! (`Data\Config\Ragdolls\RagdollSettings.ini` and `RagdollReactionSettings.ini`).

use fnv_game::reactive_ragdolls::{load_from_roots, ReactiveRagdollsConfig};
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nvf_reactive_ragdolls_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn absent_inis_leave_vanilla_defaults_inactive() {
    let root = temp_dir("vanilla");
    let cfg = load_from_roots(std::slice::from_ref(&root));
    let _ = std::fs::remove_dir_all(&root);

    assert!(!cfg.is_active());
    assert_eq!(cfg.files_loaded, 0);
    assert_eq!(cfg.projectile_force_mult(), 1.0);
    assert_eq!(cfg.extra_death_force_mult(), 1.0);
    assert_eq!(cfg.explosion_force_linear_mult(), 1.0);
    assert_eq!(cfg.explosion_force_angular_mult(), 1.0);
    assert_eq!(cfg.land_friction(), None);
    assert_eq!(cfg.body_buoyancy(), None);
    assert_eq!(cfg.limb_buoyancy(), None);
    assert_eq!(cfg.grab_strength(), None);
}

#[test]
fn parses_ragdoll_settings_and_reaction_settings_inis_from_data_roots() {
    let root = temp_dir("full");
    let dir = root.join("Config").join("Ragdolls");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("RagdollSettings.ini"),
        "\u{feff}[Settings]\n\
         bRagdollMomentum=1\n\
         bCorpseToucher=1\n\
         bRagdollFeedback=0\n\
         iDeathReaction=3\n\
         fDeathReactionChance=30\n\
         fProjectileForce=0.5\n\
         bExtraDeathForce=1\n\
         fExtraDeathForceAmount=0.4\n\
         fMeleeUnarmedForceAmount=80\n\
         fLandFriction=4.9\n\
         fExplosionForceLinear=0.5\n\
         fExplosionForceAngular=0.7\n\
         fBodyBuoyancy=1\n\
         fLimbBuoyancy=-0.6\n\
         fWaterPhysicsLOD=512\n\
         fGrabStrength=145\n\
         iDeathReactions=1\n\
         iDeathReaction=1\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("RagdollReactionSettings.ini"),
        "[HitReaction]\n\
         ; comment\n\
         bStanding=1\n\
         iStandingChance=100\n\
         bNoStandingShotgun=1\n\
         bNoStandingMelee=1\n\
         iHealthDamageStandingThreshold=80\n\
         iHealthDamageGrabThreshold=60\n\
         iHeadGrabChance=50\n\
         bStiffness=1\n\
         fGrabMult=.4\n\
         fShakeAmount=100\n\
         [FireReaction]\n\
         fFlailMult=30\n\
         fFlailTimer=0.3\n\
         [ExplosionReaction]\n\
         fFlailMult=25\n\
         fFlailTimer=0.4\n\
         fHealthDamageFlailThreshold=400\n\
         [ElectrocutionReaction]\n\
         fShakeAmount=40\n\
         [SimpleDeathReaction]\n\
         fSimpleAngularVelocity=15\n",
    )
    .unwrap();

    let cfg = load_from_roots(std::slice::from_ref(&root));
    let _ = std::fs::remove_dir_all(&root);

    assert!(cfg.is_active());
    assert_eq!(cfg.files_loaded, 2);
    assert!(cfg.settings.ragdoll_momentum);
    assert!(cfg.settings.corpse_toucher);
    assert!(!cfg.settings.ragdoll_feedback);
    assert_eq!(cfg.settings.death_reaction, 1);
    assert!(cfg.settings.death_reactions_enabled);
    assert!((cfg.settings.death_reaction_chance - 30.0).abs() < 1e-6);
    assert!((cfg.projectile_force_mult() - 0.5).abs() < 1e-6);
    assert!((cfg.extra_death_force_mult() - 1.4).abs() < 1e-6);
    assert!((cfg.settings.melee_unarmed_force_amount - 80.0).abs() < 1e-6);
    assert!((cfg.land_friction().unwrap() - 4.9).abs() < 1e-6);
    assert!((cfg.explosion_force_linear_mult() - 0.5).abs() < 1e-6);
    assert!((cfg.explosion_force_angular_mult() - 0.7).abs() < 1e-6);
    assert!((cfg.body_buoyancy().unwrap() - 1.0).abs() < 1e-6);
    assert!((cfg.limb_buoyancy().unwrap() - (-0.6)).abs() < 1e-6);
    assert!((cfg.settings.water_physics_lod.unwrap() - 512.0).abs() < 1e-6);
    assert!((cfg.grab_strength().unwrap() - 145.0).abs() < 1e-6);

    assert!(cfg.reactions.hit.standing);
    assert_eq!(cfg.reactions.hit.standing_chance, 100);
    assert!(cfg.reactions.hit.no_standing_shotgun);
    assert!(cfg.reactions.hit.no_standing_melee);
    assert_eq!(cfg.reactions.hit.health_damage_standing_threshold, 80);
    assert_eq!(cfg.reactions.hit.health_damage_grab_threshold, 60);
    assert_eq!(cfg.reactions.hit.head_grab_chance, 50);
    assert!(cfg.reactions.hit.stiffness);
    assert!((cfg.reactions.hit.grab_mult - 0.4).abs() < 1e-6);
    assert!((cfg.reactions.hit.shake_amount - 100.0).abs() < 1e-6);
    assert!((cfg.reactions.fire.flail_mult - 30.0).abs() < 1e-6);
    assert!((cfg.reactions.fire.flail_timer - 0.3).abs() < 1e-6);
    assert!((cfg.reactions.explosion.flail_mult - 25.0).abs() < 1e-6);
    assert!((cfg.reactions.explosion.flail_timer - 0.4).abs() < 1e-6);
    assert!((cfg.reactions.explosion.health_damage_flail_threshold - 400.0).abs() < 1e-6);
    assert!((cfg.reactions.electrocution.shake_amount - 40.0).abs() < 1e-6);
    assert!((cfg.reactions.simple_death.simple_angular_velocity - 15.0).abs() < 1e-6);
}

#[test]
fn earlier_root_takes_precedence_and_negative_force_clamps_non_negative() {
    let hi = temp_dir("hi");
    let lo = temp_dir("lo");
    for (root, force) in [(&hi, "0.25"), (&lo, "0.9")] {
        let dir = root.join("config").join("ragdolls");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ragdollsettings.ini"), format!("[Settings]\nfProjectileForce={force}\n")).unwrap();
    }
    let cfg = load_from_roots(&[hi.clone(), lo.clone()]);
    let _ = std::fs::remove_dir_all(&hi);
    let _ = std::fs::remove_dir_all(&lo);
    assert!(cfg.is_active());
    assert!((cfg.projectile_force_mult() - 0.25).abs() < 1e-6);

    let mut clamped = ReactiveRagdollsConfig::default();
    clamped.parse_settings_ini("[Settings]\nfProjectileForce=-2.0\nbExtraDeathForce=0\nfExtraDeathForceAmount=5.0\n");
    assert_eq!(clamped.projectile_force_mult(), 0.0);
    assert_eq!(clamped.extra_death_force_mult(), 1.0);
}
