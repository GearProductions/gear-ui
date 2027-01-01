# Changes

## 0.3.0

- `shapes`: the shapes of a graph's nodes, out of Gear Render's graph (`graph_nodes.rs`, its designer's drawings, the
  same points): the pill, the light's bulb, the camera, and a new one, the axis. As lines and triangles to fill,
  outline, go round when selected (`Geo::contour`) and meet with a wire from any side (`Geo::edge_toward`). The colours
  are the app's; the ends Gear Render makes buttons of are there (`Geo::ends`, `Geo::fill_band`).

## 0.2.3, 0.2.2

- Wording of `NOTICE` only.

## 0.2.1

- The crate is under the Apache License 2.0 (`LICENSE`, `NOTICE`). The code is unchanged.
- The README pins a release tag, not `main`.

## 0.2.0

- `canvas`: `Wire::curve_down` (with `curve_reach`, `CURVE_REACH`, `CURVE_TOLERANCE`), Gear Render's wire down: one
  cubic leaving straight down and arriving straight from above, flattened by Wang's bound to 0.2 px. Its points are
  Gear Render's `wire_down`'s, bit for bit. `Wire::down` is unchanged.
- `controls`: the control map out of Gear Render's `ui_map.rs` (ids, tags, scopes, reveal and scroll-to, the
  catalogue). An app's contexts, its controls drawn only in some states, the panels a button opens and its menus are a
  `Map` it gives; its catalogue is read with `Known::from_tsv`.
- `guide`: the guide out of Gear Render's `guide.rs` (targets from egui's accessibility tree and the tagged controls,
  the way to a control not on screen, the steps drawn, clicks for the user). Its colours are a `Look` (Gear Render's by
  default) and what takes Esc is the guide's `escape` (`theme::take_escape` by default).
- `defaults`: double-click to put back the default, out of Gear Render's `defaults.rs` (sliders, numbers, colours,
  ticks, a row's name, the tooltip's line), with what it needs of Gear Render's `narrow.rs` (`defaults::narrow`) and an
  `audit` for an app's list of controls without a default.
- `words`: the app's translation of what this crate writes (`set_translation`); without one, English.
- `serde_json` is a dependency (it was a dev-dependency): a guide's steps come and its report goes as JSON.

## 0.1.0

- A repository of its own. It started as `crates/gear-ui` in Gear Sim, its first user.
- The egui line is a feature: `egui-0-37` (the default) or `egui-0-36`, exactly one. One requirement spanning both
  lines gave an app on 0.36 a second egui, 0.37, for this crate alone on a fresh resolve or a `cargo update`.
- `theme`: the Gear look out of Gear Comp's `gear_theme.rs` (the copy Gear Render and Gear Photo carry):
  `UiPrefs` (same field and variant names, so saved preferences read as they did), `resolve` (a `const fn`: preferences
  and the app's `Accent` to a `Look` and its `Palette`), `style` (one `egui::Style`, for a library drawn inside a host)
  and `apply` (a context), `look(ctx)` and the process-wide `current()` / `set_current`; small text is the base size
  less 2 (11 at 13), as Gear Photo and Gear Render have it; Inter and JetBrains Mono embedded behind the `fonts` feature
  (`install_fonts`, `font_definitions`, system fallbacks that are skipped when missing); `elided`, `icon_button`,
  `vdivider`, `overlay_frame`, `take_escape`.
- `canvas`: `View` (pan, wheel and pinch zoom about the pointer at Gear Comp's and Gear Render's rate (`WHEEL`), `fit`,
  `frame`, `center` and `zoom_to` that move there over a few frames, `pan_by_hand` that glides on when let go, `nudge`),
  `edge_push` and `glide_step`, `grid_lines` and `grid_dots`, `map` (the corner map of a graph larger than the canvas, click or drag to go there),
  `Wire` (`across`, `down`, `cubic`; `distance`, `crosses`, `middle`), `detail` (title and small text dropped when too
  small to read). From Gear Render's `canvas_view.rs`, Gear Materials' `wires.rs` and Gear Sim's node graph.
- `layout`: `layered` (layers from the sinks back, each ordered by the input it feeds so wires into a layer do not
  cross, tall layers wrapped into columns), `stem` and `pattern` (a name without its numbers), `families`, `columns`.
