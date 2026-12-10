# SPDX-License-Identifier: MIT OR Apache-2.0
# Batch FBX -> glTF (separate .bin) for animation clips, keeping the root bone's motion.
# Usage: blender -b --factory-startup -P fbx2gltf.py -- <fbx dir> <gltf dir> [name filter] [--skip-existing]
#
# Unreal's glTF exporter drops the root bone's motion (its keys come out as
# identity); its FBX exporter keeps it. This converts such FBX clips to glTF
# with Blender (tried with 4.5): each clip is imported, its meshes are dropped
# (motion-bake reads only the skeleton and its motion), and it is written as
# <gltf dir>/<name>/<name>.gltf with its .bin. The root bone comes out as the
# top node, carrying the centimetre-to-metre scale and the root motion.
import bpy, sys, os, time, traceback

args = sys.argv[sys.argv.index("--") + 1:]
src, dst = args[0], args[1]
flt = args[2] if len(args) > 2 and not args[2].startswith("--") else ""
skip = "--skip-existing" in args
os.makedirs(dst, exist_ok=True)
files = sorted(f for f in os.listdir(src) if f.lower().endswith(".fbx") and flt.lower() in f.lower())
print(f"fbx2gltf: {len(files)} files")
ok = fail = skipped = 0
t0 = time.time()
for n, f in enumerate(files):
    name = os.path.splitext(f)[0]
    out_dir = os.path.join(dst, name)
    out = os.path.join(out_dir, name + ".gltf")
    if skip and os.path.exists(out):
        skipped += 1
        continue
    try:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.fbx(
            filepath=os.path.join(src, f),
            use_anim=True,
            ignore_leaf_bones=False,
            automatic_bone_orientation=False,
            use_custom_props=False,
        )
        # Animation only: drop meshes (the skeleton and its motion are what is kept).
        for ob in list(bpy.data.objects):
            if ob.type != "ARMATURE":
                bpy.data.objects.remove(ob, do_unlink=True)
        arms = [ob for ob in bpy.data.objects if ob.type == "ARMATURE"]
        if len(arms) != 1:
            raise RuntimeError(f"{len(arms)} armatures")
        arm = arms[0]
        act = arm.animation_data.action if arm.animation_data else None
        if act is None:
            raise RuntimeError("no action")
        sc = bpy.context.scene
        a, b = act.frame_range
        sc.frame_start, sc.frame_end = int(round(a)), int(round(b))
        os.makedirs(out_dir, exist_ok=True)
        bpy.ops.export_scene.gltf(
            filepath=out,
            export_format="GLTF_SEPARATE",
            export_animations=True,
            export_animation_mode="ACTIVE_ACTIONS",
            export_force_sampling=True,
            export_frame_range=True,
            export_def_bones=False,
            export_skins=True,
            export_yup=True,
            export_apply=False,
            export_materials="NONE",
        )
        ok += 1
    except Exception as e:
        fail += 1
        print(f"fbx2gltf: FAILED {f}: {e}")
        traceback.print_exc()
    if (n + 1) % 50 == 0:
        print(f"fbx2gltf: {n+1}/{len(files)} ok {ok} failed {fail} skipped {skipped} ({time.time()-t0:.0f} s)", flush=True)
print(f"fbx2gltf: done: ok {ok} failed {fail} skipped {skipped} in {time.time()-t0:.0f} s")
