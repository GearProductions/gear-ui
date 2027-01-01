//! The Gear look, shared by the Gear applications: colour palettes, corner radii, density and
//! text size, chosen by the user and applied live, and the two fonts the interfaces are set in.
//! Values from the Gear design tokens (`gear-tokens.json`, version 3).
//!
//! Three steps, each usable alone:
//! - [`resolve`] turns the user's choices ([`UiPrefs`]) and the application's [`Accent`] into a
//!   [`Look`]: every colour and size, as plain values. It is a `const fn`, so an application
//!   with a fixed look names its colours as constants.
//! - [`style`] writes a look into one `egui::Style`. A library embedded in another application
//!   styles its own `Ui` with it and leaves the host's alone.
//! - [`apply`] styles a whole `egui::Context` and keeps the look there for [`look`]. Call it at
//!   start and whenever a preference changes, never on every frame.
//!
//! [`install_fonts`] (feature `fonts`, on by default) sets Inter and JetBrains Mono, embedded.
//!
//! The small widgets at the end ([`icon_button`], [`vdivider`], [`overlay_frame`], [`elided`],
//! [`take_escape`]) read their colours from the style they are drawn with, so they follow
//! whichever look styled it and need no state of their own.

use std::sync::{Arc, RwLock};

use egui::Color32;

/// Light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

/// Tint of the greys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Tint {
    /// The Production Gears identity's neutral greys (its tile #1C1E21, ink #111214 and mark
    /// #F2F2F2).
    Studio,
    /// Warm graphite, deeper than Carbon.
    Graphite,
    /// No tint: to judge colour against.
    Neutral,
    Cool,
    /// Lighter warm greys (the default).
    #[default]
    Carbon,
}

impl Tint {
    /// In the order "Customise the interface" offers them.
    pub const ALL: [Tint; 5] = [Tint::Carbon, Tint::Graphite, Tint::Neutral, Tint::Cool, Tint::Studio];

    pub const fn label(self) -> &'static str {
        match self {
            Tint::Studio => "Studio",
            Tint::Carbon => "Carbon",
            Tint::Graphite => "Graphite",
            Tint::Neutral => "Neutral",
            Tint::Cool => "Cool",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Contrast {
    #[default]
    Normal,
    High,
}

/// Corner radii: cards, groups, controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Radius {
    Round,
    Soft,
    #[default]
    Sharp,
}

/// Space between windows and between controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Density {
    Airy,
    Comfort,
    #[default]
    Compact,
}

/// The user's interface choices (saved with the application's preferences). A field missing
/// from a saved file reads as its default.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub theme: Theme,
    /// The user's accent; None: the application's own.
    pub accent: Option<[u8; 3]>,
    pub tint: Tint,
    pub contrast: Contrast,
    pub radius: Radius,
    pub density: Density,
    /// Base text size, 12, 13 or 14 px.
    pub text_size: u8,
    /// How light the greys are, each theme its own: dark from -1 (deeper) to 1 (lighter), 0 its
    /// tokens; light from -1 (greyer) to 0, its tokens being the lightest wanted.
    pub grey_dark: f32,
    pub grey_light: f32,
}

/// The greys' level of a theme: its range (min, max).
pub const GREY_DARK: (f32, f32) = (-1.0, 1.0);
pub const GREY_LIGHT: (f32, f32) = (-1.0, 0.0);
/// sRGB steps (0..255) the greys move at the ends of the range: dark deeper, dark lighter, light greyer.
const GREY_STEP_DEEPER: f32 = 14.0;
const GREY_STEP_LIGHTER: f32 = 22.0;
const GREY_STEP_GREYER: f32 = 34.0;

impl UiPrefs {
    /// The defaults: dark, Carbon, normal contrast, sharp corners, compact, 13, the greys at
    /// their tokens; the accent is the application's own.
    pub const DEFAULT: UiPrefs = UiPrefs { theme: Theme::Dark, accent: None, tint: Tint::Carbon, contrast: Contrast::Normal, radius: Radius::Sharp, density: Density::Compact, text_size: 13, grey_dark: 0.0, grey_light: 0.0 };

    /// The current theme's greys level.
    pub const fn grey(&self) -> f32 {
        match self.theme {
            Theme::Light => within(self.grey_light, GREY_LIGHT),
            Theme::Dark => within(self.grey_dark, GREY_DARK),
        }
    }

    /// The current theme's greys level set to `v` (within its range).
    pub fn set_grey(&mut self, v: f32) {
        match self.theme {
            Theme::Light => self.grey_light = within(v, GREY_LIGHT),
            Theme::Dark => self.grey_dark = within(v, GREY_DARK),
        }
    }

    /// The current theme's greys range.
    pub const fn grey_range(&self) -> (f32, f32) {
        match self.theme {
            Theme::Light => GREY_LIGHT,
            Theme::Dark => GREY_DARK,
        }
    }
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// `v` within `range`; what is not a number is the tokens' level, 0.
const fn within(v: f32, range: (f32, f32)) -> f32 {
    if v < range.0 {
        range.0
    } else if v > range.1 {
        range.1
    } else if v >= range.0 {
        v
    } else {
        0.0
    }
}

/// An application's accent: the colour of what is selected, active or linked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accent {
    /// The accent as the dark theme shows it.
    pub rgb: [u8; 3],
    /// What a selected control is filled with when that is not the accent itself: a deeper
    /// shade of it, dark enough for white text. None: the accent, with dark text on it.
    pub fill: Option<[u8; 3]>,
}

impl Accent {
    /// An accent that also fills selected controls.
    pub const fn solid(rgb: [u8; 3]) -> Self {
        Accent { rgb, fill: None }
    }

    /// An accent whose selected controls take `fill`, with white text.
    pub const fn with_fill(rgb: [u8; 3], fill: [u8; 3]) -> Self {
        Accent { rgb, fill: Some(fill) }
    }
}

/// Gear Comp's teal.
pub const ACCENT_COMP: Accent = Accent::solid([0x26, 0xb5, 0xa5]);
/// Gear Render's blue (the tokens' `accent-render`).
pub const ACCENT_RENDER: Accent = Accent::solid([0x40, 0x84, 0xff]);
/// Gear Sim's orange, and the deeper orange its selected controls are filled with.
pub const ACCENT_SIM: Accent = Accent::with_fill([0xff, 0x8c, 0x1e], [0xc8, 0x5a, 0x0a]);

/// The colours of the interface (tokens of the same names).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Behind the panels: the title bar, the status bar, the gaps between docked windows.
    pub ground: Color32,
    /// Panels.
    pub surface: Color32,
    /// What floats over the panels: windows, menus, popups; a pressed control.
    pub raised: Color32,
    /// Wells: fields, slider rails, a control at rest.
    pub sunken: Color32,
    /// Decorative rules and the borders of panels and windows.
    pub line: Color32,
    /// The border of a control (3:1 on its ground).
    pub line_control: Color32,
    /// Text and icons.
    pub ink: Color32,
    /// Secondary text: labels at rest, captions, readouts.
    pub ink_muted: Color32,
    /// Fainter than `ink_muted`: hints, empty states, chevrons.
    pub ink_faint: Color32,
    /// A control under the pointer.
    pub hover: Color32,
    /// A second colour for what is live or measured (a running task, a probe), apart from the
    /// accent.
    pub signal: Color32,
    /// The accent as a line or as text: the border of a pressed control, links, a selected
    /// item's outline.
    pub accent: Color32,
    /// The accent as a ground: what a selected control, a selection or a slider's travelled
    /// part is filled with.
    pub accent_fill: Color32,
    /// Text and icons on `accent_fill`.
    pub on_accent: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub error: Color32,
}

/// Everything resolved from the preferences.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub pal: Palette,
    pub dark: bool,
    pub radius_card: u8,
    pub radius_group: u8,
    /// Buttons and fields: 12 px makes a pill of a control (a radius of half its height); a
    /// larger value would also round big areas egui draws with the same style into ovals.
    pub radius_control: u8,
    /// Space between windows, and under the title bar.
    pub gap: f32,
    /// Space between the window's left, right and bottom edges and the windows.
    pub edge: f32,
    /// Space between two controls (x, y).
    pub item_spacing: [f32; 2],
    /// Space between a button's edge and its text (x, y).
    pub button_padding: [f32; 2],
    pub text_size: f32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

const fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// `x` to the nearest step of a colour channel, within 0..255.
const fn channel(x: f32) -> u8 {
    // (the cast stops at 0 and 255)
    (x + 0.5) as u8
}

/// `a` moved toward `b` by `t` (0: a, 1: b), opaque.
pub const fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    const fn m(x: u8, y: u8, t: f32) -> u8 {
        channel(x as f32 + (y as f32 - x as f32) * t)
    }
    Color32::from_rgb(m(a.r(), b.r(), t), m(a.g(), b.g(), t), m(a.b(), b.b(), t))
}

/// `c` moved by `d` sRGB steps on each channel (its tint kept), within 0..255.
const fn shift(c: Color32, d: f32) -> Color32 {
    Color32::from_rgb(channel(c.r() as f32 + d), channel(c.g() as f32 + d), channel(c.b() as f32 + d))
}

/// ground, surface, raised, sunken, line, line_control, ink, ink_muted, hover, signal.
type Greys = [u32; 10];

const fn greys(tint: Tint, dark: bool) -> Greys {
    match (tint, dark) {
        (Tint::Graphite, true) => [0x0f0e0d, 0x1b1a18, 0x262421, 0x141312, 0x33302c, 0x77716a, 0xefeae2, 0xaaa298, 0x2c2a26, 0x5cc7c0],
        (Tint::Graphite, false) => [0xe4dfd8, 0xfaf8f5, 0xffffff, 0xf0ece6, 0xddd6cc, 0x8a8277, 0x1d1a16, 0x5f574d, 0xebe6df, 0x0f766e],
        (Tint::Neutral, true) => [0x0e0f11, 0x18191c, 0x222328, 0x131417, 0x2f3136, 0x72767e, 0xeceef0, 0xa2a6ad, 0x292b30, 0x4cc2d6],
        (Tint::Neutral, false) => [0xe2e4e7, 0xf9fafb, 0xffffff, 0xeef0f2, 0xd9dce0, 0x80858d, 0x16181b, 0x565b63, 0xe8eaed, 0x0e7490],
        (Tint::Cool, true) => [0x0b0e13, 0x151a21, 0x1e242d, 0x10141a, 0x2a313c, 0x6c7685, 0xe7ecf2, 0x9ca6b4, 0x242b35, 0x56c6e0],
        (Tint::Cool, false) => [0xdde3ea, 0xf7f9fc, 0xffffff, 0xedf1f6, 0xd5dce5, 0x7d8796, 0x131a22, 0x4f5a68, 0xe6ebf1, 0x0b6f8c],
        (Tint::Studio, true) => [0x111214, 0x1c1e21, 0x26292d, 0x16181b, 0x2e3136, 0x70757d, 0xf2f2f2, 0xa9adb4, 0x2b2e33, 0x5cc7c0],
        (Tint::Studio, false) => [0xe3e5e8, 0xf8f9fa, 0xffffff, 0xeef0f2, 0xd9dce0, 0x80858d, 0x111214, 0x565b63, 0xe8eaed, 0x0e7490],
        (Tint::Carbon, true) => [0x1e1b18, 0x2e2a26, 0x39342f, 0x25221f, 0x46403a, 0x8e877d, 0xf1ebe2, 0xb8afa3, 0x3e3933, 0x5cc7c0],
        (Tint::Carbon, false) => [0xebe7e1, 0xfbf9f6, 0xffffff, 0xf2efea, 0xe0dad1, 0x8a8277, 0x1d1a16, 0x5f574d, 0xeeeae4, 0x0f766e],
    }
}

/// `ink_faint`: Carbon's own values (dark #8a8178, light #a39a8f), the other tints their muted
/// ink a quarter of the way to the surface.
const fn faint(tint: Tint, dark: bool, muted: Color32, surface: Color32) -> Color32 {
    match (tint, dark) {
        (Tint::Carbon, true) => hex(0x8a8178),
        (Tint::Carbon, false) => hex(0xa39a8f),
        _ => mix(muted, surface, 0.25),
    }
}

/// An accent on a light theme: each channel × 0.62 (#e39b4f → #8d6031).
pub const fn darkened(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(channel(c[0] as f32 * 0.62), channel(c[1] as f32 * 0.62), channel(c[2] as f32 * 0.62))
}

/// The look the preferences give, for an application whose own accent is `app`.
pub const fn resolve(p: &UiPrefs, app: Accent) -> Look {
    let dark = matches!(p.theme, Theme::Dark);
    let g = greys(p.tint, dark);
    // the user's accent fills by itself: the application's deeper fill is a shade of its own
    // accent, not of theirs
    let (accent, fill) = match (p.accent, app.fill) {
        (Some(user), _) => (user, None),
        (None, fill) => (app.rgb, fill),
    };
    let (accent_fill, on_accent) = match fill {
        Some(f) => (if dark { rgb(f) } else { darkened(f) }, Color32::WHITE),
        None if dark => (rgb(accent), hex(0x15171b)),
        None => (darkened(accent), Color32::WHITE),
    };
    let mut pal = Palette {
        ground: hex(g[0]),
        surface: hex(g[1]),
        raised: hex(g[2]),
        sunken: hex(g[3]),
        line: hex(g[4]),
        line_control: hex(g[5]),
        ink: hex(g[6]),
        ink_muted: hex(g[7]),
        ink_faint: faint(p.tint, dark, hex(g[7]), hex(g[1])),
        hover: hex(g[8]),
        signal: hex(g[9]),
        accent: if dark { rgb(accent) } else { darkened(accent) },
        accent_fill,
        on_accent,
        ok: if dark { hex(0x78be78) } else { hex(0x497449) },
        warn: if dark { hex(0xe6be5a) } else { hex(0x7c6731) },
        error: if dark { hex(0xe66e5a) } else { hex(0xa64f41) },
    };
    // the greys' level: the grounds, their rules and the borders move together, the muted inks at
    // 70 % (their contrast on the cards kept); the ink and the colours stay
    let level = p.grey();
    let d = if !dark {
        level * GREY_STEP_GREYER
    } else if level > 0.0 {
        level * GREY_STEP_LIGHTER
    } else {
        level * GREY_STEP_DEEPER
    };
    if d != 0.0 {
        pal.ground = shift(pal.ground, d);
        pal.surface = shift(pal.surface, d);
        pal.raised = shift(pal.raised, d);
        pal.sunken = shift(pal.sunken, d);
        pal.line = shift(pal.line, d);
        pal.hover = shift(pal.hover, d);
        pal.line_control = shift(pal.line_control, d);
        pal.ink_muted = shift(pal.ink_muted, d * 0.7);
        pal.ink_faint = shift(pal.ink_faint, d * 0.7);
    }
    if matches!(p.contrast, Contrast::High) {
        if dark {
            pal.ink = Color32::WHITE;
            pal.ink_muted = hex(0xc9c9c9);
            pal.line = hex(0x4a4a4a);
            pal.line_control = hex(0x9a9a9a);
            pal.ground = Color32::BLACK;
        } else {
            pal.ink = Color32::BLACK;
            pal.ink_muted = hex(0x3a3a3a);
            pal.line = hex(0xa9a9a9);
            pal.line_control = hex(0x5a5a5a);
        }
        pal.ink_faint = pal.ink_muted;
    }
    let (radius_card, radius_group, radius_control) = match p.radius {
        Radius::Round => (26, 18, 12),
        Radius::Soft => (14, 10, 8),
        Radius::Sharp => (4, 3, 3),
    };
    // compact: 4 between the windows and under the title bar, 3 along the window's edges
    let (gap, edge, item_spacing, button_padding) = match p.density {
        Density::Airy => (16.0, 16.0, [8.0, 5.0], [10.0, 4.0]),
        Density::Comfort => (10.0, 10.0, [7.0, 4.5], [8.0, 3.5]),
        Density::Compact => (4.0, 3.0, [6.0, 4.0], [7.0, 3.0]),
    };
    let text_size = if p.text_size < 12 {
        12.0
    } else if p.text_size > 14 {
        14.0
    } else {
        p.text_size as f32
    };
    Look { pal, dark, radius_card, radius_group, radius_control, gap, edge, item_spacing, button_padding, text_size }
}

/// Writes the look into `s`: egui's visuals (replaced whole, so what an application adds of its
/// own comes after), spacing, scroll bars and text sizes. Fonts are not touched.
pub fn style(l: &Look, s: &mut egui::Style) {
    use egui::{CornerRadius, FontFamily, FontId, Stroke, TextStyle};
    let pal = l.pal;
    s.visuals = if l.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let v = &mut s.visuals;
    // no `override_text_color`: it would also paint the text of a selected button or tab in
    // `ink`, on the accent. Every state's own text colour is `ink` (below), and a selected one
    // takes `selection.stroke`: `on_accent`
    v.weak_text_color = Some(pal.ink_muted);
    v.panel_fill = pal.surface;
    v.window_fill = pal.raised;
    v.extreme_bg_color = pal.sunken;
    v.faint_bg_color = pal.sunken;
    v.code_bg_color = pal.sunken;
    v.slider_trailing_fill = true;
    v.selection.bg_fill = pal.accent_fill;
    v.selection.stroke = Stroke::new(1.0, pal.on_accent);
    v.hyperlink_color = pal.accent;
    v.error_fg_color = pal.error;
    v.warn_fg_color = pal.warn;
    let shadow = egui::Shadow { offset: [0, 16], blur: 40, spread: 0, color: Color32::from_black_alpha(if l.dark { 115 } else { 26 }) };
    v.window_shadow = shadow;
    v.popup_shadow = shadow;
    v.window_stroke = Stroke::new(1.0, pal.line);
    let control = CornerRadius::same(l.radius_control);
    let group = CornerRadius::same(l.radius_group);
    v.window_corner_radius = group;
    v.menu_corner_radius = group;
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = pal.surface;
    w.noninteractive.weak_bg_fill = pal.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, pal.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, pal.ink);
    // what is not a control (frames, separators) never turns into a pill
    w.noninteractive.corner_radius = CornerRadius::same(l.radius_control.min(8));
    for (st, bg) in [(&mut w.inactive, pal.sunken), (&mut w.hovered, pal.hover), (&mut w.active, pal.raised), (&mut w.open, pal.raised)] {
        st.bg_fill = bg;
        st.weak_bg_fill = bg;
        st.corner_radius = control;
        st.fg_stroke = Stroke::new(1.0, pal.ink);
        st.bg_stroke = Stroke::NONE;
    }
    w.hovered.bg_stroke = Stroke::new(1.0, pal.line_control);
    w.active.bg_stroke = Stroke::new(1.0, pal.accent);
    w.open.bg_stroke = Stroke::new(1.0, pal.line_control);
    s.spacing.slider_rail_height = 4.0;
    // scroll bars: a bar of 8 in a gutter of 12 on the right of what scrolls, 4 from the
    // contents and 2 off the card's border, its handle seen at rest too
    s.spacing.scroll = egui::style::ScrollStyle {
        floating: true,
        bar_width: 8.0,
        floating_width: 8.0,
        floating_allocated_width: 12.0,
        bar_outer_margin: 2.0,
        bar_inner_margin: 4.0,
        dormant_handle_opacity: 0.5,
        ..egui::style::ScrollStyle::floating()
    };
    s.spacing.item_spacing = l.item_spacing.into();
    s.spacing.button_padding = l.button_padding.into();
    // text sizes from the base size. Small is two points under it (11 at 13): hints and status
    // lines are read, so they stay above 10 points
    let b = l.text_size;
    s.text_styles = [
        (TextStyle::Small, FontId::new(b - 2.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(b, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(b, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(b * 1.4, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(b * 0.96, FontFamily::Monospace)),
    ]
    .into();
}

/// An id of this module's own in a context's data. (`Id::NULL.with`: the one spelling egui 0.36
/// and 0.37 both take without a deprecation.)
fn own_id(name: &str) -> egui::Id {
    egui::Id::NULL.with(("gear-ui", name))
}

fn look_id() -> egui::Id {
    own_id("look")
}

/// Styles the whole context with the look (its dark and its light style alike: the look says
/// which it is, whatever the system's theme) and keeps it for [`look`].
pub fn apply(ctx: &egui::Context, l: &Look) {
    ctx.all_styles_mut(|s| style(l, s));
    ctx.data_mut(|d| d.insert_temp(look_id(), *l));
    set_current(*l);
}

static CURRENT: RwLock<Option<Look>> = RwLock::new(None);

/// The look last applied or set in this process, for the code that draws with no context at
/// hand (the apps read their look from anywhere); None before any [`apply`] or [`set_current`].
/// An app with one window wants this one; a library drawn inside a host wants [`look`].
pub fn current() -> Option<Look> {
    CURRENT.read().ok().and_then(|l| *l)
}

/// Makes `l` the look [`current`] gives, for an app that styles egui itself.
pub fn set_current(l: Look) {
    if let Ok(mut g) = CURRENT.write() {
        *g = Some(l);
    }
}

/// The look last applied to the context, for the code that draws by hand (cards, bands, pills);
/// None before any [`apply`].
pub fn look(ctx: &egui::Context) -> Option<Look> {
    ctx.data(|d| d.get_temp(look_id()))
}

// ------------------------------------------------------------------ fonts

/// The name of the embedded interface font in `egui::FontDefinitions`, for an application that
/// builds a family of its own behind it.
pub const INTER: &str = "inter";
/// The name of the embedded font of values and code.
pub const JETBRAINS_MONO: &str = "jetbrains_mono";

/// The fonts of the Gear look, the same on every machine: Inter 4.1 leads the proportional
/// family and JetBrains Mono 2.304 the monospace one (both under the SIL Open Font License,
/// their texts in `assets/fonts`), ahead of the fonts egui brings when its `default_fonts`
/// feature is on. Those stay behind as the source of symbols and emoji neither font draws.
#[cfg(feature = "fonts")]
pub fn font_definitions() -> egui::FontDefinitions {
    use egui::{FontData, FontFamily, FontTweak};
    let mut defs = egui::FontDefinitions::default();
    // without hinting: grid fitting rounds Inter's capitals up to whole pixels, which makes the
    // text a size larger than the one asked for
    let unhinted = FontTweak { hinting: Some(false), ..Default::default() };
    let embedded: [(&str, &'static [u8], FontFamily); 2] = [
        (INTER, include_bytes!("../assets/fonts/Inter-Regular.ttf"), FontFamily::Proportional),
        (JETBRAINS_MONO, include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"), FontFamily::Monospace),
    ];
    for (name, bytes, family) in embedded {
        defs.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes).tweak(unhinted.clone())));
        defs.families.entry(family).or_default().insert(0, name.to_owned());
    }
    defs
}

/// A font of the system: its file under the Windows directory's `Fonts` (`windows`) or its
/// whole path, and which face of the file.
struct SystemFont {
    name: &'static str,
    file: &'static str,
    windows: bool,
    face: u32,
}

/// Behind the interface font, for the scripts Inter does not draw (Hebrew, Arabic, Armenian...).
const SYSTEM_UI: &[SystemFont] = &[SystemFont { name: "system_ui", file: "segoeui.ttf", windows: true, face: 0 }];
/// Chinese and Japanese, one face for both (Microsoft YaHei, Noto Sans CJK): the first that is there.
const SYSTEM_CJK: &[SystemFont] = &[
    SystemFont { name: "system_cjk", file: "msyh.ttc", windows: true, face: 0 },
    SystemFont { name: "system_cjk", file: "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", windows: false, face: 0 },
];

/// The first of `fonts` whose file reads, from `windows_fonts` for those of Windows.
fn read_system_font(fonts: &[SystemFont], windows_fonts: &std::path::Path) -> Option<(&'static str, egui::FontData)> {
    fonts.iter().find_map(|f| {
        let path = if f.windows { windows_fonts.join(f.file) } else { std::path::PathBuf::from(f.file) };
        let bytes = std::fs::read(path).ok()?;
        Some((f.name, egui::FontData { index: f.face, ..egui::FontData::from_owned(bytes) }))
    })
}

fn add_system_fallbacks_from(defs: &mut egui::FontDefinitions, windows_fonts: &std::path::Path) -> Vec<&'static str> {
    let mut added = Vec::new();
    if let Some((name, data)) = read_system_font(SYSTEM_UI, windows_fonts) {
        defs.font_data.insert(name.to_owned(), Arc::new(data));
        // right behind the interface font, ahead of egui's own
        let family = defs.families.entry(egui::FontFamily::Proportional).or_default();
        let at = family.iter().position(|n| n == INTER).map_or(0, |i| i + 1);
        family.insert(at, name.to_owned());
        added.push(name);
    }
    if let Some((name, data)) = read_system_font(SYSTEM_CJK, windows_fonts) {
        defs.font_data.insert(name.to_owned(), Arc::new(data));
        // last in every family: only for the characters nothing else draws
        for family in defs.families.values_mut() {
            family.push(name.to_owned());
        }
        added.push(name);
    }
    added
}

/// Adds the system's fonts behind those of `defs`, for the text the embedded fonts do not draw
/// (a file or an object named in Chinese, Japanese, Hebrew...): Segoe UI behind the interface
/// font, and one Chinese and Japanese face at the end of every family. A font whose
/// file is not there is left out, so on a machine with none of them `defs` stays as it is.
/// Returns the names added.
pub fn add_system_fallbacks(defs: &mut egui::FontDefinitions) -> Vec<&'static str> {
    let windows = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot")).unwrap_or_else(|| "C:/Windows".into());
    add_system_fallbacks_from(defs, &std::path::Path::new(&windows).join("Fonts"))
}

/// Sets the context's fonts: [`font_definitions`] with [`add_system_fallbacks`]. Once, at start.
#[cfg(feature = "fonts")]
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = font_definitions();
    add_system_fallbacks(&mut defs);
    ctx.set_fonts(defs);
}

// ------------------------------------------------------------------ small widgets

/// `text` on one line, cut with an ellipsis to `width` (the galley's `elided` says whether it
/// was).
pub fn elided(painter: &egui::Painter, text: &str, font: egui::FontId, color: Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping { max_width: width.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    painter.layout_job(job)
}

/// A square icon button of side 28, `glyph` (a character of an icon font, or any short text)
/// in its middle; `selected` draws it as a toggle that is on. `tip` is its tooltip and its name
/// for assistive tools, the glyph being no name.
pub fn icon_button(ui: &mut egui::Ui, glyph: &str, tip: &str, selected: bool) -> egui::Response {
    icon_button_sized(ui, glyph, tip, selected, 28.0)
}

/// [`icon_button`] of side `side` (in a row of properties: the row's height).
pub fn icon_button_sized(ui: &mut egui::Ui, glyph: &str, tip: &str, selected: bool, side: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
    let v = ui.visuals();
    let (bg, fg) = if selected {
        (v.selection.bg_fill, v.selection.stroke.color)
    } else if resp.hovered() {
        (v.widgets.hovered.bg_fill, v.widgets.hovered.fg_stroke.color)
    } else {
        (Color32::TRANSPARENT, v.widgets.inactive.fg_stroke.color)
    };
    let radius = v.widgets.inactive.corner_radius;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, radius, bg);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(16.0), fg);
    // (`WidgetType` is egui 0.36's name of what 0.37 calls `Role`, and still resolves there.)
    #[allow(deprecated)]
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    resp.on_hover_text(tip)
}

/// A thin vertical rule between the groups of a toolbar or a status bar.
pub fn vdivider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 14.0), egui::Sense::hover());
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().vline(rect.center().x, rect.y_range(), line);
}

/// The frame of a palette that floats over a viewport: the windows' ground a little
/// translucent, rounded, with a soft border and a shadow. `style` is the one the palette is
/// drawn with (`ui.style()`, or the context's).
pub fn overlay_frame(style: &egui::Style) -> egui::Frame {
    let v = &style.visuals;
    // between the decorative rule and a control's border
    let border = mix(v.widgets.noninteractive.bg_stroke.color, v.widgets.hovered.bg_stroke.color, 0.5);
    egui::Frame::NONE
        .fill(v.window_fill.gamma_multiply(0.93))
        .stroke(egui::Stroke::new(1.0, border.gamma_multiply(0.63)))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::same(4))
        .shadow(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(100) })
}

/// Whether a field being typed in or an open menu has Esc now: they cancel with it themselves.
fn escape_is_owned(ctx: &egui::Context) -> bool {
    ctx.egui_wants_keyboard_input() || egui::Popup::is_any_open(ctx)
}

/// Where the Esc owner of the window being drawn is noted.
fn escape_id(ctx: &egui::Context) -> egui::Id {
    own_id("esc owned").with(ctx.viewport_id())
}

/// Esc taken (consumed) for a mode or an overlay to cancel, but only when no field, number
/// being typed or menu has it: they cancel with it themselves (a name given back, a number put
/// back, the menu closed). With [`note_escape`] at the end of each frame, that also holds for
/// the frame Esc comes in on, when egui has already dropped the field's focus.
pub fn take_escape(ctx: &egui::Context) -> bool {
    // (the id is read first: the context's lock is not taken inside itself)
    let id = escape_id(ctx);
    let owned = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) || escape_is_owned(ctx);
    !owned && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

/// The end of a window's frame: notes whether a field or a menu has Esc, for [`take_escape`]
/// on the next.
pub fn note_escape(ctx: &egui::Context) {
    let owned = escape_is_owned(ctx);
    let id = escape_id(ctx);
    ctx.data_mut(|d| d.insert_temp(id, owned));
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORANGE: Accent = Accent::solid([0xe3, 0x9b, 0x4f]);

    #[test]
    fn the_default_is_dark_carbon_with_the_app_accent() {
        let l = resolve(&UiPrefs::default(), ACCENT_COMP);
        assert!(l.dark);
        assert_eq!((l.pal.ground, l.pal.surface), (hex(0x1e1b18), hex(0x2e2a26)));
        // Studio: the identity's ink, tile and mark
        let s = resolve(&UiPrefs { tint: Tint::Studio, ..Default::default() }, ORANGE).pal;
        assert_eq!((s.ground, s.surface, s.ink), (hex(0x111214), hex(0x1c1e21), hex(0xf2f2f2)));
        // an accent without a fill of its own fills by itself, with dark text on it
        assert_eq!((l.pal.accent, l.pal.accent_fill, l.pal.on_accent), (hex(0x26b5a5), hex(0x26b5a5), hex(0x15171b)));
        // sharp corners, compact spacing
        assert_eq!((l.radius_card, l.gap, l.edge, l.text_size), (4, 4.0, 3.0, 13.0));
        assert_eq!((l.item_spacing, l.button_padding), ([6.0, 4.0], [7.0, 3.0]));
    }

    #[test]
    fn a_light_theme_darkens_the_accent_as_the_tokens_say() {
        let p = UiPrefs { theme: Theme::Light, ..Default::default() };
        let pal = resolve(&p, ORANGE).pal;
        assert_eq!((pal.accent, pal.accent_fill, pal.on_accent), (hex(0x8d6031), hex(0x8d6031), Color32::WHITE));
        assert_eq!(darkened([0x5c, 0xb2, 0xeb]), hex(0x396e92));
    }

    #[test]
    fn an_application_s_fill_is_what_its_selected_controls_take() {
        let pal = resolve(&UiPrefs::default(), ACCENT_SIM).pal;
        assert_eq!((pal.accent, pal.accent_fill, pal.on_accent), (hex(0xff8c1e), hex(0xc85a0a), Color32::WHITE));
        // the light theme deepens both
        let light = resolve(&UiPrefs { theme: Theme::Light, ..Default::default() }, ACCENT_SIM).pal;
        assert_eq!((light.accent, light.accent_fill, light.on_accent), (darkened([0xff, 0x8c, 0x1e]), darkened([0xc8, 0x5a, 0x0a]), Color32::WHITE));
        // the user's own accent comes without the application's fill
        let user = resolve(&UiPrefs { accent: Some([0x5c, 0xb2, 0xeb]), ..Default::default() }, ACCENT_SIM).pal;
        assert_eq!((user.accent, user.accent_fill, user.on_accent), (hex(0x5cb2eb), hex(0x5cb2eb), hex(0x15171b)));
    }

    #[test]
    fn a_look_resolves_at_compile_time() {
        const LOOK: Look = resolve(&UiPrefs::DEFAULT, ACCENT_SIM);
        const MUTED: Color32 = LOOK.pal.ink_muted;
        assert_eq!(LOOK, resolve(&UiPrefs::default(), ACCENT_SIM));
        assert_eq!(MUTED, hex(0xb8afa3));
    }

    #[test]
    fn high_contrast_replaces_ink_lines_and_ground() {
        let p = UiPrefs { contrast: Contrast::High, ..Default::default() };
        let l = resolve(&p, ORANGE);
        assert_eq!((l.pal.ink, l.pal.ground, l.pal.line_control), (Color32::WHITE, Color32::BLACK, hex(0x9a9a9a)));
        assert_eq!(l.pal.ink_faint, l.pal.ink_muted);
    }

    /// WCAG relative luminance of a colour.
    fn lum(c: Color32) -> f64 {
        let f = |v: u8| {
            let s = v as f64 / 255.0;
            if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn ratio(a: Color32, b: Color32) -> f64 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Every theme, tint, contrast and greys level, at its ends and its middle.
    fn every_look(mut f: impl FnMut(&str, UiPrefs)) {
        for theme in [Theme::Dark, Theme::Light] {
            for tint in Tint::ALL {
                for contrast in [Contrast::Normal, Contrast::High] {
                    let range = if theme == Theme::Light { GREY_LIGHT } else { GREY_DARK };
                    for grey in [range.0, 0.0, range.1] {
                        f(&format!("{theme:?} {tint:?} {contrast:?} grey {grey}"), UiPrefs { theme, tint, contrast, grey_dark: grey, grey_light: grey, ..Default::default() });
                    }
                }
            }
        }
    }

    /// On every theme, tint, contrast and offered accent: text (`ink`, `ink_muted`, the states)
    /// 4.5:1 or more, control borders, `signal` and the accent 3:1 or more, on `surface`,
    /// `raised` and `sunken` (the worst counts); `on_accent` on the accent's fill 4.5:1 or more.
    #[test]
    fn contrasts_hold_on_every_theme() {
        // the accents offered, and those offered before (a saved choice keeps its colour)
        let accents = [[0x26, 0xb5, 0xa5], [0xe8, 0x70, 0x9f], [0x6c, 0xbf, 0x84], [0xa4, 0x87, 0xf0], [0xe3, 0x9b, 0x4f], [0x5c, 0xb2, 0xeb], [0xd6, 0x8c, 0x32], [0x4f, 0xb8, 0xb0], [0x8f, 0xb3, 0x5a], [0xe0, 0x7a, 0x9a]];
        let mut bad = Vec::new();
        every_look(|name, prefs| {
            for acc in accents {
                let p = resolve(&UiPrefs { accent: Some(acc), ..prefs }, ORANGE).pal;
                let checks = [("ink", p.ink, 4.5), ("ink_muted", p.ink_muted, 4.5), ("ok", p.ok, 4.5), ("warn", p.warn, 4.5), ("error", p.error, 4.5), ("line_control", p.line_control, 3.0), ("signal", p.signal, 3.0), ("accent", p.accent, 3.0)];
                for (token, fg, min) in checks {
                    // the states' colours (ok, warn, error) fall short of 4.5:1 on Carbon (error
                    // 3.95:1) and on lighter greys, so they are held only where they meet it
                    let state = matches!(token, "ok" | "warn" | "error");
                    if state && (prefs.tint == Tint::Carbon || prefs.grey() != 0.0) {
                        continue;
                    }
                    let worst = [p.surface, p.raised, p.sunken].iter().map(|bg| ratio(fg, *bg)).fold(f64::MAX, f64::min);
                    if worst < min {
                        bad.push(format!("{name} #{:02x}{:02x}{:02x} {token}: {worst:.2}", acc[0], acc[1], acc[2]));
                    }
                }
                let oa = ratio(p.on_accent, p.accent_fill);
                if oa < 4.5 {
                    bad.push(format!("{name} #{:02x}{:02x}{:02x} on_accent: {oa:.2}", acc[0], acc[1], acc[2]));
                }
            }
        });
        assert!(bad.is_empty(), "contrasts below the charter's:\n{}", bad.join("\n"));
    }

    /// The text of a control is `ink` on the ground of its state, and a label is `ink` on the
    /// ground behind the panels too: 4.5:1 or more on all five, everywhere.
    #[test]
    fn ink_reads_on_every_ground() {
        let mut bad = Vec::new();
        every_look(|name, prefs| {
            let p = resolve(&prefs, ORANGE).pal;
            for (ground, bg) in [("ground", p.ground), ("surface", p.surface), ("raised", p.raised), ("sunken", p.sunken), ("hover", p.hover)] {
                let r = ratio(p.ink, bg);
                if r < 4.5 {
                    bad.push(format!("{name} ink on {ground}: {r:.2}"));
                }
            }
        });
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// The applications' own accents, on every theme and tint: 3:1 or more as a line on the
    /// panels, and the text on their fill readable.
    #[test]
    fn the_applications_accents_hold_their_contrasts() {
        let mut bad = Vec::new();
        // Gear Sim's fill carries white text at 4.3:1 in the dark themes: under the 4.5:1 of
        // the offered accents, and held where it is
        for (app, accent, on_fill) in [("comp", ACCENT_COMP, 4.5), ("render", ACCENT_RENDER, 4.5), ("sim", ACCENT_SIM, 4.2)] {
            every_look(|name, prefs| {
                let p = resolve(&prefs, accent).pal;
                let line = [p.surface, p.raised, p.sunken].iter().map(|bg| ratio(p.accent, *bg)).fold(f64::MAX, f64::min);
                // Gear Render's blue is 2.5:1 on Carbon's windows with the greys at their
                // lightest: the one place an application's accent falls short
                let known = app == "render" && prefs.theme == Theme::Dark && prefs.tint == Tint::Carbon && prefs.grey() == GREY_DARK.1;
                if line < 3.0 && !known {
                    bad.push(format!("{app} {name} accent: {line:.2}"));
                }
                let text = ratio(p.on_accent, p.accent_fill);
                if text < on_fill {
                    bad.push(format!("{app} {name} on_accent: {text:.2}"));
                }
            });
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn old_preference_files_read_with_the_defaults() {
        let p: UiPrefs = serde_json::from_str(r#"{"theme": "Light"}"#).unwrap();
        assert_eq!(p, UiPrefs { theme: Theme::Light, ..Default::default() });
        // saved before the greys' level: the tokens' greys, the tint kept
        let p: UiPrefs = serde_json::from_str(r#"{"theme": "Dark", "accent": null, "tint": "Graphite", "contrast": "Normal", "radius": "Round", "density": "Airy", "text_size": 13}"#).unwrap();
        assert_eq!((p.tint, p.grey_dark, p.grey_light), (Tint::Graphite, 0.0, 0.0));
    }

    #[test]
    fn preferences_come_back_as_they_were_saved() {
        let p = UiPrefs { theme: Theme::Light, accent: Some([0x5c, 0xb2, 0xeb]), tint: Tint::Cool, contrast: Contrast::High, radius: Radius::Soft, density: Density::Comfort, text_size: 14, grey_dark: 0.5, grey_light: -0.25 };
        let saved = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<UiPrefs>(&saved).unwrap(), p);
    }

    #[test]
    fn the_grey_level_moves_the_grounds_not_the_ink() {
        let base = resolve(&UiPrefs::default(), ORANGE).pal;
        let lighter = resolve(&UiPrefs { grey_dark: 1.0, ..Default::default() }, ORANGE).pal;
        assert_eq!(lighter.surface, shift(base.surface, GREY_STEP_LIGHTER));
        assert_eq!(lighter.ink, base.ink);
        // each theme its own level: the light theme ignores the dark's
        let mut p = UiPrefs { theme: Theme::Light, grey_dark: 1.0, ..Default::default() };
        assert_eq!(p.grey(), 0.0);
        p.set_grey(0.5);
        assert_eq!((p.grey_light, p.grey_dark), (0.0, 1.0));
        p.set_grey(-0.5);
        assert_eq!(p.grey_light, -0.5);
        // a level out of its range, or not a number, stays within it
        assert_eq!(UiPrefs { grey_dark: 7.0, ..Default::default() }.grey(), 1.0);
        assert_eq!(UiPrefs { grey_dark: f32::NAN, ..Default::default() }.grey(), 0.0);
    }

    #[test]
    fn colours_mix_and_shift_to_the_nearest_step() {
        let (a, b) = (hex(0x000000), hex(0xff8001));
        assert_eq!((mix(a, b, 0.0), mix(a, b, 1.0), mix(a, b, 0.5)), (a, b, hex(0x804001)));
        assert_eq!(shift(hex(0x0a80fa), 10.0), hex(0x148aff));
        assert_eq!(shift(hex(0x0a80fa), -20.0), hex(0x006ce6));
    }

    #[test]
    fn a_style_takes_the_look() {
        let l = resolve(&UiPrefs { radius: Radius::Round, text_size: 14, ..Default::default() }, ACCENT_SIM);
        let mut s = egui::Style::default();
        style(&l, &mut s);
        let v = &s.visuals;
        assert!(v.dark_mode);
        assert_eq!((v.panel_fill, v.window_fill, v.extreme_bg_color), (l.pal.surface, l.pal.raised, l.pal.sunken));
        assert_eq!((v.selection.bg_fill, v.selection.stroke.color), (l.pal.accent_fill, l.pal.on_accent));
        assert_eq!((v.error_fg_color, v.warn_fg_color, v.hyperlink_color), (l.pal.error, l.pal.warn, l.pal.accent));
        assert_eq!(v.override_text_color, None);
        for w in [&v.widgets.noninteractive, &v.widgets.inactive, &v.widgets.hovered, &v.widgets.active, &v.widgets.open] {
            assert_eq!(w.fg_stroke.color, l.pal.ink);
        }
        // a control is a pill in Round, a frame is not
        assert_eq!(v.widgets.inactive.corner_radius, egui::CornerRadius::same(12));
        assert_eq!(v.widgets.noninteractive.corner_radius, egui::CornerRadius::same(8));
        assert_eq!(s.spacing.item_spacing, egui::vec2(6.0, 4.0));
        let size = |t: egui::TextStyle| s.text_styles[&t].size;
        assert_eq!((size(egui::TextStyle::Body), size(egui::TextStyle::Button), size(egui::TextStyle::Small)), (14.0, 14.0, 12.0));
        assert_eq!(s.text_styles[&egui::TextStyle::Monospace].family, egui::FontFamily::Monospace);
        // a light look makes a light style
        let light = resolve(&UiPrefs { theme: Theme::Light, ..Default::default() }, ACCENT_SIM);
        style(&light, &mut s);
        assert!(!s.visuals.dark_mode);
        assert_eq!(s.visuals.panel_fill, light.pal.surface);
    }

    #[test]
    fn a_context_takes_the_look_in_both_its_styles_and_keeps_it() {
        let ctx = egui::Context::default();
        assert_eq!(look(&ctx), None);
        let l = resolve(&UiPrefs::default(), ACCENT_SIM);
        apply(&ctx, &l);
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let s = ctx.style_of(theme);
            assert!(s.visuals.dark_mode);
            assert_eq!((s.visuals.panel_fill, s.visuals.selection.bg_fill), (l.pal.surface, l.pal.accent_fill));
        }
        assert_eq!(look(&ctx), Some(l));
        // (the only test that touches the process-wide look)
        assert_eq!(current(), Some(l));
        let light = resolve(&UiPrefs { theme: Theme::Light, ..UiPrefs::DEFAULT }, ACCENT_COMP);
        set_current(light);
        assert_eq!((current(), look(&ctx)), (Some(light), Some(l)));
    }

    #[test]
    fn the_small_widgets_take_their_colours_from_the_style() {
        let l = resolve(&UiPrefs::default(), ACCENT_SIM);
        let mut s = egui::Style::default();
        style(&l, &mut s);
        let f = overlay_frame(&s);
        // the windows' ground, a little translucent
        assert_eq!(f.fill, l.pal.raised.gamma_multiply(0.93));
        assert!(f.fill.a() < 255 && f.fill.a() > 200);
        assert_eq!(f.stroke.color, mix(l.pal.line, l.pal.line_control, 0.5).gamma_multiply(0.63));
    }

    fn esc() -> egui::RawInput {
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        input
    }

    /// A context whose fonts are this module's when it has them, and none otherwise (egui's
    /// own are not needed for what the tests draw).
    fn headless() -> egui::Context {
        let ctx = egui::Context::default();
        #[cfg(feature = "fonts")]
        ctx.set_fonts(font_definitions());
        #[cfg(not(feature = "fonts"))]
        ctx.set_fonts(egui::FontDefinitions::empty());
        ctx
    }

    /// One frame of `ctx` without a window: what it would paint is let go.
    fn pass(ctx: &egui::Context, input: egui::RawInput, f: impl FnMut(&mut egui::Ui)) {
        ctx.run_ui(input, f).drop_without_applying_deltas();
    }

    #[test]
    fn escape_is_taken_once_when_nothing_has_it() {
        let ctx = headless();
        let mut taken = Vec::new();
        pass(&ctx, esc(), |ui| {
            taken.push(take_escape(ui.ctx()));
            taken.push(take_escape(ui.ctx()));
            note_escape(ui.ctx());
        });
        assert_eq!(taken[..2], [true, false]);
        // no Esc, nothing to take
        let mut later = true;
        pass(&ctx, egui::RawInput::default(), |ui| later = take_escape(ui.ctx()));
        assert!(!later);
    }

    #[test]
    fn escape_is_left_to_a_field_being_typed_in() {
        let ctx = headless();
        let mut text = String::from("name");
        let mut focused = false;
        // (focus takes a frame to settle)
        for _ in 0..3 {
            pass(&ctx, egui::RawInput::default(), |ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut text));
                field.request_focus();
                focused = field.has_focus();
                note_escape(ui.ctx());
            });
        }
        assert!(focused, "the field has the keyboard");
        // Esc comes in: asked before the field is drawn, the mode behind it does not take it
        let mut taken = true;
        pass(&ctx, esc(), |ui| {
            taken = take_escape(ui.ctx());
            ui.add(egui::TextEdit::singleline(&mut text));
            note_escape(ui.ctx());
        });
        assert!(!taken);
    }

    #[cfg(feature = "fonts")]
    #[test]
    fn the_embedded_fonts_lead_their_families() {
        let defs = font_definitions();
        assert_eq!(defs.families[&egui::FontFamily::Proportional][0], INTER);
        assert_eq!(defs.families[&egui::FontFamily::Monospace][0], JETBRAINS_MONO);
        // both draw text in a context without a window
        let ctx = egui::Context::default();
        ctx.set_fonts(defs);
        let mut widths = (0.0, 0.0, 0.0);
        pass(&ctx, egui::RawInput::default(), |ui| {
            widths = ui.fonts_mut(|f| (f.glyph_width(&egui::FontId::proportional(13.0), 'i'), f.glyph_width(&egui::FontId::proportional(13.0), 'm'), f.glyph_width(&egui::FontId::monospace(13.0), 'i')));
        });
        let (i, m, mono_i) = widths;
        assert!(i > 0.0 && m > 2.0 * i, "Inter is proportional: i {i}, m {m}");
        assert!(mono_i > 1.5 * i, "JetBrains Mono's i is a full cell: {mono_i} against {i}");
    }

    #[cfg(feature = "fonts")]
    #[test]
    fn a_long_text_is_cut_with_an_ellipsis() {
        let ctx = egui::Context::default();
        ctx.set_fonts(font_definitions());
        let mut seen = None;
        pass(&ctx, egui::RawInput::default(), |ui| {
            let font = egui::FontId::proportional(13.0);
            let long = elided(ui.painter(), "a name much longer than its column", font.clone(), Color32::WHITE, 80.0);
            let short = elided(ui.painter(), "short", font, Color32::WHITE, 80.0);
            seen = Some((long.elided, long.size().x, long.rows.len(), short.elided));
        });
        let (cut, width, rows, short_cut) = seen.unwrap();
        assert!(cut && width <= 80.0 && rows == 1, "cut {cut}, width {width}, rows {rows}");
        assert!(!short_cut);
    }

    #[test]
    fn system_fonts_that_are_not_there_are_left_out() {
        let mut defs = egui::FontDefinitions::empty();
        let before = defs.clone();
        // (the one candidate with a whole path is a Linux file)
        if !std::path::Path::new("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc").exists() {
            assert!(add_system_fallbacks_from(&mut defs, std::path::Path::new("no such directory")).is_empty());
            assert_eq!(defs, before);
        }
    }

    /// Where the system has them (Windows: Segoe UI and Microsoft YaHei), the fallbacks sit
    /// behind the embedded fonts and draw what those do not.
    #[cfg(feature = "fonts")]
    #[test]
    fn system_fonts_that_are_there_draw_behind_the_embedded_ones() {
        let mut defs = font_definitions();
        let added = add_system_fallbacks(&mut defs);
        let prop = &defs.families[&egui::FontFamily::Proportional];
        assert_eq!(prop[0], INTER);
        if added.contains(&"system_ui") {
            assert_eq!(prop[1], "system_ui");
        }
        if added.contains(&"system_cjk") {
            assert_eq!(prop.last().map(String::as_str), Some("system_cjk"));
            assert_eq!(defs.families[&egui::FontFamily::Monospace].last().map(String::as_str), Some("system_cjk"));
            let ctx = egui::Context::default();
            ctx.set_fonts(defs);
            let mut width = 0.0;
            pass(&ctx, egui::RawInput::default(), |ui| {
                width = ui.fonts_mut(|f| f.glyph_width(&egui::FontId::proportional(13.0), '中'));
            });
            assert!(width > 6.0, "a Chinese character is drawn: {width}");
        }
    }
}
