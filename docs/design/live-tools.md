# Live in-game tools and the tool kit

A live tool is a panel over the running game: the visual preset editor today
(`engine/nvforever/src/preset_editor/`, #5831), Photo Mode and the other panels later
(#6016). These are NVForever's additions, not the original game's [design].

## What a live tool is

- **The screen hold** (`engine/nvf-play/src/live_tool.rs`, `LiveTool`): while a tool is
  open it holds the play controls, frees the pointer and stops the look; Esc opens no
  pause menu; a text field of the tool keeps typed keys from the console and the radio
  [observed: the code; the `preset-editor` smoke scenario].
- **The tool panel** (`engine/nvforever/src/tool_panel.rs`): bevy_egui, registered only
  with `--play`. No camera carries an egui context until a tool opens, and the close frees
  what egui left behind (its view link and its textures) [observed: the code; the
  `tool-panel` smoke scenario].
- **The tool kit** (`engine/nvf-play/src/tool_kit/`, slice 1 of #6016): one egui toolkit
  and one look for every tool. A tool asks for a `ToolWindow` and fills it with rows; the
  kit draws them and egui does the interaction [design].

## The look

Photo Mode's panel (`engine/nvf-play/src/photo_mode.rs`) is the model; its sizes are the
kit's tokens (`tool_kit/look.rs`, each with where it comes from) [observed: photo_mode.rs].

| What | How |
|---|---|
| Sheet | four stepped blurred dark rectangles behind the content (the top menus' 0.93 where they all lie), a soft edge about 160 units wide as Photo Mode's smoothstep, no frame [design] |
| Values and buttons | slider values with two decimals as the editor showed them before; buttons as text with no frames, brighter under the pointer [design] |
| Brightness | 255 title, chosen tab, hovered or focused row; 170 rows at rest; 120 dim lines, inactive tabs, rail, rules; 70 what cannot be used, all in the HUD colour [observed: Photo Mode's rows] |
| Rows | a `>` marker and a faint bar under the row the pointer is on; choices as `< value >`; sliders as a 2-unit rail, a 4-unit filled part and a 6 x 18 tick [observed: photo_mode.rs] |
| Tabs | spread by their widths with gaps of at least 16 units, the chosen one underlined, a rule under the strip; the panel widens for long translations [observed: photo_mode.rs] |
| Type | the HUD's bundled Roboto Condensed only: rows at the menus' 31-unit em, small print at 24, the title at 36 in the menus' bold weight [documented: vector_font.rs; design: the title's size] |

- **The HUD colour, always** [design]: every colour is the live HUD colour at a
  brightness or under an alpha, or black (`tool_kit/theme.rs`); egui's greys and blues are
  replaced, so tooltips and popups follow it too. A change of the HUD colour on the
  settings page shows at the next frame.
- **The menu scale** [design]: one egui point is one interface unit. The kit sets egui's
  pixels per point to the view's height over 960 times the menu scale, the scale Photo
  Mode draws at, so a tool takes the same share of the screen at every resolution as the
  interface does.
- **The desktop scale does not enlarge it** [design]: egui draws at a zoom over the
  operating system's scale, which bevy_egui hands it from the camera and which may arrive
  only after the panel's first pass or change with the monitor [documented: bevy_egui
  0.43.1 `input.rs`, egui 0.36.2 `Context::set_pixels_per_point`]. The kit asks for its
  pixels per point on every pass, so the zoom is worked out again whenever that scale
  changes, and a pass drawn at another scale is laid out again at the right one within the
  frame (egui's `request_discard`); the interface, laid out in parts of the view's height,
  ignores that scale too. The test `keep_applies_once_per_change` covers a 150 % scale
  arriving late and a move to a 100 % monitor, each drawn right in the frame it comes; whether it holds on a real high-DPI desktop is [hypothesis] until
  pictured.
- **The style on a change only** [design]: the style is set when the panel opens (before
  anything is drawn) and again only when the HUD colour changes; any change of the HUD
  colour, the menu scale or the view's height is logged as `tool kit: look for HUD colour
  <r>,<g>,<b> at <ppu> px per unit`.
- Whether egui's colours on an HDR picture match Bevy UI's exactly is [hypothesis]: to be
  checked in pictures with the HUD in frame.

## The shell and the rows

- **The window** (`tool_kit/window.rs`): anchored at the view's top right as Photo Mode's
  panel (70 units from the right, 210 from the top unless the tool asks for another),
  not movable; the title, an optional subtitle, tabs, bodies of rows, notice lines and help
  lines. A body taller than the view scrolls, and the window keeps the height of its
  tallest body while open so switching tabs does not make it jump (forgotten when it
  opens again). Dialogs (`modal`) are centred, over a darkened screen, on the same sheet
  [design].
- **The rows** (`tool_kit/rows.rs`): heading, line, rule, choice, slider, toggle ("On"
  and "Off", already in the language files), button, a bar of buttons, a list and a text
  field, in two densities (Photo Mode's roomy rows, or compact rows with the label, track and value on
  one line). A slider is egui's slider for the input under the kit's drawing, and its
  value egui's drag-or-type box, so dragging, clicking the rail and typing a value work as
  before [design].
- **No text of its own** [design]: the kit draws the words the tool gives it, as written.

## The focus model

Every row registers in order with its kind, label, rectangle, click targets and whether
it can be used (`Nav`, `RowInfo`), kept in egui's memory under the window's id; a row is
drawn highlighted when the pointer is on it or the focus names it [design]. Slice 1 is
mouse only and never sets the focus. Slice 2 moves the focus with the keys and the pad
(up and down between focusable rows, left and right to step a choice or a slider, the
confirm key to press) and builds the help lines from the row kinds and the device; the
row methods already return what a press will return, so no tool is rewritten [design].

## Still to come

Slice 2: keys and pad, help lines. Slice 3: the tool panel (the bevy_egui plugin, the
camera) moves into the kit. Slice 4: Photo Mode on the kit. Slice 5: how to write a tool.

## Known limits for Photo Mode (slice 4)

Not built in slice 1 [design]: slider rows take egui's automatic number format and
egui's own steps, so Photo Mode's values (degrees, f-stops, named steps) need a custom
format and step per row, and its read-only value rows need a row kind of their own. A
window not drawn for one egui pass counts as opened again and forgets its kept sizes
(`Nav`), so hiding the panel for a single frame (a screenshot) would reset them; Photo
Mode will need a hide that keeps the window's state.
