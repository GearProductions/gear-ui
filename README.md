# Gear UI

What the Gear apps' interfaces share, pure Rust, on egui alone: no eframe, no winit, no renderer, so an app that drives
winit and its own renderer takes it as it is. It builds on egui 0.37 (the default) and 0.36: the app says which line it
is on.

- `theme`: the Gear look. Preferences (`UiPrefs`: dark or light, five tints, contrast, corner radius, density, text
  size) and the app's `Accent` resolve to a `Look` and its `Palette` (`resolve`, a `const fn`); `apply` styles a context,
  `style` one `egui::Style` (a library drawn inside a host). The look is read back with `look(ctx)`, or `current()` where
  no context is at hand. Inter and JetBrains Mono are embedded behind the `fonts` feature (`install_fonts`, or
  `font_definitions` to build on). Small pieces: `elided`, `icon_button`, `vdivider`, `overlay_frame`, `take_escape`.
- `canvas`: a node canvas. `View` (pan, wheel and pinch zoom about the pointer, `fit`, `frame`, `center` and `zoom_to`
  that move there over a few frames, a pan by hand that glides on when let go, `nudge` and `edge_push` for a drag at the
  canvas's edge), `grid_lines` and `grid_dots`, `map` (the corner map of a graph larger than the canvas; click or drag
  to go there), `Wire` (`across`, `down`, `curve_down`, `cubic`; `distance`, `crosses`, `middle` for hit tests and
  cutting), `detail` (what to draw at which zoom).
- `shapes`: nodes drawn as what they are. `geo` gives the pill, the light's bulb, the camera or the axis as lines, in
  canvas units; `draw` fills and outlines one in the app's colours, `Geo::contour` goes round it when it is selected,
  `Geo::edge_toward` is where a wire from any side meets it. Keep them for the few nodes that are not a step on the
  way of the data: a shape is found at a glance because it is rare.
- `layout`: where the nodes of a graph go. `layered` (layers from the sinks back, each ordered so the wires into it do
  not cross, tall layers wrapped into columns), and the grouping of items by name: `stem`, `pattern`, `families`,
  `columns`.
- `controls`: the app's controls by stable id, made of where they sit (`render.sampling.render_samples`, `tab.render`,
  `menu.file.open_usd`). The app's helpers tag what they draw (`root`, `scope`, `tag`); `begin` and `take` frame a
  pass; `reveal` and `ScrollReveal` scroll the guide's target into view. What is the app's own is data: its `Map`
  (contexts, controls drawn only in some states, panels a button opens, menus) and its catalogue of every id (`Known`,
  a TSV the app writes by showing every context; `Map::check` and `differ` for its test).
- `guide`: showing the user where things are. Targets are read from egui's accessibility tree (`from_accesskit`; egui
  always has it, the app turns it on with `ctx.enable_accesskit()`) and the tagged controls (`targets`); a `Guide` of
  steps (darken, a pulsing ring, a callout and its arrow, the way to a control not on screen: its section, its tab,
  what to select, the button that opens its panel); `Click` presses for the user; `Seen` brings back the tab a label
  was last seen in.
- `defaults`: double-click to put back the default. `Slider` and `DragValue` (egui's, with their default),
  `color_button`, `asked` for the app's own swatch, `checkbox` and `by_name` for what a row's name puts back
  (`named`, `name_label`), the tooltip's last line saying the default, `narrow` (a property row in a narrow panel),
  and `audit`, for the app's test that every control without a default is listed with its reason.
- `words`: what this crate writes on screen is English, in the app's language through the translation it registers
  (`set_translation`). The texts are Gear Render's, so its tables translate them as they are.

An app takes it by git at a release tag (`CHANGES.md` says what each one changed), on its own egui line:

```toml
# egui 0.37
gear-ui = { git = "https://github.com/GearProductions/gear-ui", tag = "v0.3.0" }
# egui 0.36
gear-ui = { git = "https://github.com/GearProductions/gear-ui", tag = "v0.3.0", default-features = false, features = ["fonts", "egui-0-36"] }
```

A release is a version in `Cargo.toml`, its heading in `CHANGES.md`, and the tag `v<version>` on main.

(`fonts` embeds Inter and JetBrains Mono, about 0.7 MB: leave it out to keep the app's own fonts.)

and, while working on both at once, points at a local checkout:

```toml
[patch."https://github.com/GearProductions/gear-ui"]
gear-ui = { path = "../gear-ui" }
```

The Gear look in an app, with its own accent:

```rust
use gear_ui::theme::{self, Accent, UiPrefs};

theme::install_fonts(&ctx);
let look = theme::resolve(&UiPrefs::DEFAULT, Accent::solid([0x26, 0xb5, 0xa5]));
theme::apply(&ctx, &look);
// anywhere after: theme::current() gives the look, for what is drawn by hand
```

An app that has its own copy of the Gear look (`gear_theme.rs`: Gear Comp, Gear Render) keeps that file as a few
lines over this crate: the types re-exported, `resolve` with `Accent::solid(its accent)`, `look()` as `current()` with
its default, `apply_style` as `resolve` then `apply` (or `set_look` as `set_current`). Every preference resolves to the
same look as that code did, and saved preferences read as they did. One difference: small text is the base size less 2,
where Gear Comp had three quarters of it.

Used by Gear Sim. No app's own types in its interface: what only one app needs stays in that app.

To contribute: it depends on egui alone, and both egui lines must build, pass and stay clean (`cargo test` and
`cargo clippy --release --all-targets`, then each with `--no-default-features --features fonts,egui-0-36`). The code is
not formatted with rustfmt, and a change an app would notice gets a line in `CHANGES.md`.

The crate is under the Apache License 2.0 (`LICENSE`); `NOTICE` keeps the Gear names and marks.
The fonts are under the SIL Open Font License (`assets/fonts/*-OFL.txt`): an app that embeds them ships those two files.
