# What does player.SetLevel do to the player's XP?

Priority: P3
Needs: a save at level 5 or higher; the console; unattended (read `player.GetAV XP` and `player.GetLevel` after each step).
Spec: #6977; docs/spec-notes/experience.md

NVForever now: the player's `SetLevel` changes only the level; XP stays as it was (`functions::actor::set_level`) [hypothesis]. Practice Makes Perfect v2.09 (Nexus 45604) checks `if PMPcount != player.GetActorValue XP` right after `player.SetLevel`, and on its level-3-and-up path it runs `SetLevel 1`, sets `iXPBase` to a computed value, `SetLevel <old level>`, then takes XP back down 1 at a time until it is no higher than before. So it expects SetLevel to rewrite XP to a level's total [observed: the mod's `aaaPMP2ManageAllScript` source]. Its formula suggests the total one level below the one set, possibly the mod's own off-by-one [hypothesis]. In NVForever the XP is never rewritten, so that path loses the full 1000 XP on each load.

In the original (FalloutNV.esm: `iXPBumpBase` 150, `iXPBase` 200 unless the load order sets it):

1. Note `player.GetLevel` and `player.GetAV XP`. Run `player.SetLevel 3` and read both. Then `player.SetLevel 6`, `player.SetLevel 10`, and read both after each.
2. Is the XP after `SetLevel N` the total for level N ((N − 1)((N − 2)/2 · 150 + 200): 350 at 3, 1750 at 6), for level N − 1, unchanged, or something else?
3. Run `SetNumericGameSetting iXPBase 1000` (xNVSE) and `player.SetLevel 6` again: does the XP follow the new base? Set `iXPBase` back to 200 afterwards.
4. Does a level-up menu open after `SetLevel`, and do health and skill points change?

Report the level and XP after each step.
