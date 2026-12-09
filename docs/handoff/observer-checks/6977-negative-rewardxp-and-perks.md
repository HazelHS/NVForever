# Does a negative RewardXP go through the perks' XP multiplier, and can XP go below 0?

Priority: P3
Needs: any save at level 1 or 2 and one at level 3 or higher; the console; unattended (read `player.GetAV XP` after each step).
Spec: #6977; docs/spec-notes/experience.md

NVForever now: `experience::award` puts only gains above 0 through the Adjust Experience Points entry point; a loss (`RewardXP` with a negative number) is applied unchanged, and XP can go below 0 [hypothesis]. Practice Makes Perfect v2.09 (Nexus 45604) measures the player's XP multiplier on every load with `RewardXP -1000`, reads how much XP went, then gives it back with `RewardXP 1000`. That only nets 0 if the loss is scaled as the gain is [observed: the mod's `aaaPMP2ManageAllScript` source]. In NVForever, with Skilled (×0.9), each load takes 1000 and gives back 900, and a player report reached XP -498 of 200 at level 1 [observed: player report R-Y7HKH2DA].

In the original:

1. Without any XP perk or trait: note `player.GetAV XP`, run `RewardXP -1000`, read XP again. Run `RewardXP 1000` and read it again.
2. The same with Skilled (`player.AddPerk NVDLC03TraitSkilled`, Old World Blues), then with Swift Learner rank 1 (`player.AddPerk SwiftLearner`). Does -1000 take 1000, 900 (Skilled) or 1100 (Swift Learner)?
3. On a save where XP is under 1000 (level 1, a few XP): does `RewardXP -1000` take XP below 0, stop at 0, or stop at the current level's total? Is the level lowered?

Report XP before and after each step, the level shown, and any message on the screen.
