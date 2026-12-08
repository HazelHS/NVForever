# Launcher themes

Status: built (#6749, #6752). Everything here is [design]: no value or behaviour is read from
the games.

## Why

The launcher should feel like part of the game when a player opens it. Today it has one
look (the site's gold on dark blue, `crates/nvf-launcher/src/theme.rs`). Two more looks,
picked from a small dropdown, bring the feel of the game's own menus: a warm amber one
(Fallout: New Vegas, the main one) and a green phosphor one (Fallout 3).

## Goals

- Three themes: **Classic** (today's look, the default), **Mojave amber**, **Phosphor green**.
- A dropdown in the top bar's upper left, under the "NVForever" title, that switches the
  theme live (no restart), with a **Scanlines** choice (Off, Subtle, Strong) in the same dropdown.
- Each theme carries its author and, where it has one, the game it is inspired by, shown in
  the entry's tooltip: "Inspired by Fallout: New Vegas. Theme by Original None (Discord)".
  Later themes get their own credit the same way.
- The choice is remembered in `NVForever.ini` `[Launcher]`.
- Every theme stays readable: the same contrast rules Classic already follows.

## Non-goals

- Background art or textures (needs artists; its own issue). Player-picked pictures are planned in
  #6949 (`launcher-custom-themes.md`, phases 2 and 3).
- The Android launcher: its colour table (`theme::android()`) stays Classic.
- In-game menus: the game's UI colour is its own setting (`ui_colour.rs` presets).
- User-made theme files. Themes are code for now; adding one is a small pull request. Player-made
  themes (colours) are built in #6950 (`launcher-custom-themes.md`, #6949).

## Anti-goals

- Anything taken from the games: no logos, art, screenshots, fonts or text read from game
  files (CLAUDE.md charter, LEGAL.md). The looks borrow colour moods only and are drawn by
  our own code.
- Trademarks as theme names. The game is named only in the tooltip, as a description.
- A theme that hurts readability, or scanlines that can't be turned off.

## Approaches

1. **A palette chosen at run time, switched live (picked).** `theme.rs` gets a `Palette`
   struct and a table of themes; a global holds the chosen one; every colour use
   (about 230 in `app.rs`: `WEAK` 90, `GOLD` 45, `BAD` 30, …) reads `theme::p()`.
2. Recolour only egui's `Visuals`: rejected. The ~200 hand-painted colours would stay
   Classic, so the launcher would look half-themed, defeating the why.
3. Pick at start-up, restart to switch: rejected. Same amount of code change, and the live
   preview is lost for nothing (egui redraws every frame anyway).

Look depth (owner's pick): **colours plus terminal touches** (below), with a scanlines
switch. Colours only felt like a recolour; background art waits for artists.

## Design

### Palette and table (`theme.rs`)

- `pub struct Palette` holds today's named colours as fields (`gold`, `on_gold`, `bg`,
  `panel`, `card`, `button`, `text`, `weak`, `gold_hover`, `gold_dim`, `gold_text`,
  `button_hover`, `button_active`, `selected`, `selection`, `line`, `bad`, `good`, `winner`,
  `loser`, `separator`) plus the look switches:
  - `corner: u8`: widget corner radius (Classic 4, terminal themes 0);
  - `upper_headings: bool`: section headings in capitals;
  - `glow: bool`: a soft glow on headings and the selected item;
  - `scanlines: bool`: whether the theme offers scanlines at all (Classic: no).
- `pub struct Theme { id: &'static str, name: &'static str, inspired_by: Option<&'static str>,
  author: &'static str, palette: Palette }` and `pub const THEMES: &[Theme]`.
  - `classic`: "Classic", no inspired_by, author "NVForever".
  - `mojave`: "Mojave amber", "Fallout: New Vegas", "Original None (Discord)".
  - `phosphor`: "Phosphor green", "Fallout 3", "Original None (Discord)".
- The chosen theme: a `static CURRENT: AtomicUsize` index into `THEMES`; `pub fn p() ->
  &'static Palette`. No lock: palettes are constant data.
- The Classic palette keeps exactly today's values. `android()` keeps reading them, so the
  Android build doesn't change.
- `apply(ctx)` sets egui's `Visuals` from `p()` (as it does from the constants today) and is
  called again whenever the theme changes.

### Starting colours [design] (the builder tunes them to pass the contrast test)

The accents are the engine's own in-game UI colour presets, so the launcher matches the
game's HUD colour choice (`engine/nvf-play/src/interface.rs` `AMBER_RGB`, the
`ui_colour.rs` "Green" preset).

| Field | Mojave amber | Phosphor green |
|---|---|---|
| gold (accent) | `#FFB642` | `#1AFF80` |
| bg | `#0B0A07` | `#050A07` |
| panel | `#14110B` | `#0A120D` |
| card | `#1C170F` | `#0F1A13` |
| button | `#251E13` | `#142219` |
| text | `#F5D7A1` | `#B8F5C8` |
| weak | `#B89A6A` | `#6FAE84` |
| gold_dim | a dim accent, 3:1 or more on every background | same |
| line | a dim border (decorative: no floor; none of the three reaches 3:1, see #6949) | same |
| bad | a red that reads on the theme (around `#E8664A`) | around `#FF7A5A` |
| good / winner | distinct from the accent (around `#A8C56A`) | not the accent green (a cyan such as `#7FE0D0`) |

### Terminal touches

- **Square corners** (`corner: 0`) on widgets, cards and the countdown pill.
- **Capital headings:** the places that draw section headings (`RichText::heading`, the
  small `GOLD_TEXT` headings, page titles) uppercase their text when `upper_headings` is
  set.
- **Glow:** egui has no blur, so the glow is drawn as two or three widening strokes of the
  accent at falling alpha around the selected nav item and the open tab, and a faint copy
  of heading text behind it. Kept subtle; off in Classic.
- **Scanlines:** a painter on a foreground layer draws a 1 px dark horizontal line every
  3 px over the whole window, at low alpha (start near 8%), every frame. It only paints, so
  it never takes clicks. Drawn only when the theme offers scanlines and the switch is on.

### The dropdown

- In `top_bar`, the small "Launcher" label under the title becomes a row: "Launcher" and a
  small `ComboBox` showing the theme's name.
- Each entry's tooltip: "Inspired by <game>. Theme by <author>", or "Theme by NVForever"
  for Classic.
- Under the entries, a separator and a **Scanlines** choice (Off, Subtle, Strong). It's greyed in Classic, with
  a tooltip saying why.
- Picking an entry sets `CURRENT`, calls `apply`, and writes the INI.

### Remembering the choice

- `NVForever.ini` `[Launcher] Theme=<id>` (`classic`, `mojave`, `phosphor`) and
  `[Launcher] Scanlines=0|1|2` (Off, Subtle, Strong; default 2, Strong). Read with the other `[Launcher]` keys (`IniForm`),
  written through `App::write_ini`.
- An unknown or missing id means Classic. The launcher never writes into the game folder;
  the INI is in NVForever's home as today.

### Tests

- Contrast, for every theme: `text` and `weak` on `bg`, `panel` and `card` at 4.5:1 or
  more; `on_gold` on `gold` 4.5:1 or more; `gold_dim` 3:1 or more on every
  background; `good`, `bad` and the accent told apart.
- `THEMES` ids unique; Classic first and equal to today's constants; every theme has an
  author.
- INI round-trip for `Theme` and `Scanlines`; an unknown id reads as Classic.
- `android()` output unchanged.

### Docs

- `docs/design/launcher-themes.md` (this file), and a short "Adding a theme" note at the top
  of `theme.rs`: add a `Theme` to `THEMES` with your name as author, run the contrast test.

## Left to the builder

- Exact colour values within the contrast rules, and the glow's widths and alphas.
- Which headings count as section headings beyond the ones named.
- Whether `p()` reads go through a short local (`let p = theme::p();`) in long functions.
