//! What the Gear applications' interfaces share.
//!
//! - [`canvas`]: the view on a node canvas (pan, zoom about the pointer, framing that moves
//!   there), its grid, the map in the corner of a graph larger than the canvas, wires and
//!   their hit tests, what to draw at which zoom.
//! - [`shapes`]: the shapes of the nodes that are drawn as what they are (a camera, a light, an
//!   axis), as lines: filled, outlined, gone round, met by a wire.
//! - [`layout`]: where the nodes of a graph go (layers from the sinks back, ordered so wires do
//!   not cross, tall layers wrapped), and the families of items that share a name ("Debris 1",
//!   "Debris 2", ...).
//! - [`theme`]: the Gear look.
//! - [`controls`]: the app's controls by stable id (`render.sampling.render_samples`), tagged
//!   as they are drawn, and the catalogue of those not on screen.
//! - [`guide`]: showing the user where things are (a ring, a callout, the way to a control not
//!   on screen), from egui's accessibility tree and the tagged controls; clicks made for them.
//! - [`defaults`]: double-click a slider, a number, a colour or a row's name to put back its
//!   default; the tooltip says what that is.
//! - [`words`]: what this crate writes on screen, in the app's language.
//!
//! No application's own types in its interface: a graph is sizes and index pairs, a colour is
//! passed in, an app's contexts and menus are data it gives. It depends on egui alone (no
//! eframe, no renderer), so an application on winit and its own renderer takes it as it is. The
//! egui is the one of the application's line: the feature `egui-0-37` (the default) or
//! `egui-0-36`.

#[cfg(all(feature = "egui-0-36", feature = "egui-0-37"))]
compile_error!("gear-ui: two egui lines are on. An app on egui 0.36 takes `default-features = false, features = [\"fonts\", \"egui-0-36\"]`.");
#[cfg(not(any(feature = "egui-0-36", feature = "egui-0-37")))]
compile_error!("gear-ui: no egui line is on. Turn on the feature of the app's egui: `egui-0-36` or `egui-0-37`.");

// The egui of the app's line, under its own name for the rest of the crate.
#[cfg(all(feature = "egui-0-36", not(feature = "egui-0-37")))]
extern crate egui_036 as egui;
#[cfg(feature = "egui-0-37")]
extern crate egui_037 as egui;

pub mod canvas;
pub mod controls;
pub mod defaults;
pub mod guide;
pub mod layout;
pub mod shapes;
pub mod theme;
pub mod words;
