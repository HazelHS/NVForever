# Quick patch: kNVSE `SoundPath:` animation keys (2026-12-07)

**Status: a quick, local patch** on branch `soundpath-quick-patch` (on top of
`baked-room-reverb`), made so the owner's modded game has its reload sounds. Not pushed,
no issue or pull request (release freeze). It needs proper work before it is merged; see
"To do properly" below.

## The problem

With Mod Organizer 2, reloads were silent; without it they played [observed 2026-12-07,
the owner's game]. The reload animation mods (New Vegas Animation Overhaul, its
"rockvisions" pack, WAP) replace the reload clips through kNVSE's `AnimGroupOverride`
folders, which NVForever already plays. Their clips name their sounds with a text key
NVForever did not know:

- `Sound: <SOUN editor ID>`: the stock key, played (docs/spec-notes/audio.md §10).
- `SoundPath:<file under sound\>`: names a sound **file**, not a record, e.g.
  `SoundPath:fx\Rock\Pistol_Magin.wav` [observed: text keys of the mods' `.kf` files;
  each named file is in the mod's own `sound\` folder, e.g. `sound\fx\Rock\`].

Counted in the reload clips [observed 2026-12-07]: New Vegas Animation Overhaul Guns,
260 reload clips, 741 `SoundPath:` and 587 `Sound:` keys, 79 clips with only
`SoundPath:` (silent before this patch); WAP Year One, 48 clips, 81 and 168. The
"NVAO - rockvisions" pack's 9mm pistol reload (`Rock_9mmPistol\_1stPerson\1hpReloadL.kf`)
has ten keys, all `SoundPath:`.

Sources: the mods' files only. kNVSE's source was not read (CLAUDE.md, extender
compatibility rules); its documentation was not consulted for this patch either, so what
kNVSE itself does with the key beyond "plays this file" (2D or 3D, its distances, its
volume) is not known [hypothesis: everything below about how the sound is played].

## What the patch does

- `fnv_actor::anim_sounds::parse` reads `SoundPath:<path>` (any case, the rest of the key
  trimmed, spaces kept) as `KeySound::Path`.
- `engine/nvforever/src/anim_sounds.rs`: the first time a file is heard, a stand-in SOUN is
  made for it (FormIds from `0xFFF00000`, in the created-forms range) and given to the
  sound system before it plays that frame (`register_path_sounds`, at the end of the
  animation sounds' chain, before `SfxSet`). The key then plays exactly as a `Sound:` key:
  the player's at the ear, another actor's at the actor, counted as a reload key or another.
- The stand-in copies a stock reload sound's values [observed: `WPNPistol9mmRReload1`,
  305 to 900 units, 6.61 dB down, Mute When Submerged] and the default attenuation curve
  and reverb send; the file is looked up under `sound\` through the VFS (mods included),
  as a SOUN's own file is.
- Log: `anim sounds: SoundPath key plays sound\<path>` once per file;
  the `anim sounds summary` line counts `N by SoundPath, M files`.

## To do properly

- Document the key in `docs/spec-notes/` (ext-knvse.md, audio.md §10) from kNVSE's
  public documentation, tagged, and check how kNVSE plays it (2D or 3D, distances,
  volume, a folder instead of a file, a missing file).
- Decide the stand-in's values from that, not from one stock reload record.
- A smoke scenario with a fixture `.kf` carrying a `SoundPath:` key (our own clip and our
  own sound file; no mod content in the repository).
- An issue and a pull request once the release freeze is over.
