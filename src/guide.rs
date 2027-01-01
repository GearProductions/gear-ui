//! Showing the user where things are: a guide over the app's window, and clicks made for them.
//!
//! What the user can see and click is read from egui's accessibility tree (one frame old,
//! [`from_accesskit`]): every labelled button, menu entry, check box, field and tab, with where
//! it is and the panel it sits in, so no widget has to register itself; and the controls the app
//! tags by stable id ([`crate::controls`]), which hold egui's widgets inside them ([`targets`]).
//! Plain text (a caption, a log line) is never a target.
//!
//! A guide step names one (its id, its label, or a menu path such as "File > Open USD"): the
//! window darkens except the target, a ring pulses around it and a callout with an arrow
//! explains the step; clicking the target (or Next) moves on. A menu entry gets a step on its
//! menu first; an id not on screen shows the way to it (its tab, its section, what to select
//! first, the button that opens its panel); one scrolled out of view is scrolled to by the
//! scroll area holding it; one that cannot be (its panel too small) gets a ring on its panel's
//! edge saying where it is. A [`Click`] presses and releases on an element for the user (a path:
//! the menu, then its entry).
//!
//! The app gives what is its own: its [`Map`] (contexts, menus), the panels it drew, the
//! wording in its language ([`crate::words`]). From Gear Render's `guide.rs`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use egui::{Color32, Pos2, Rect, Stroke, Vec2};
use serde_json::{Value, json};

pub use crate::controls::{is_id, normalize};
use crate::controls::{Control, Map, short, slug};
use crate::words::{t, tf};

/// The panel of what no panel of the app drew: an open menu, a dropdown's list, a window.
pub const POPUP: &str = "Popup";

/// Something the user can see and click.
#[derive(Clone, Debug)]
pub struct Element {
    /// A tagged control's id ([`crate::controls`]); None: one of egui's widgets, known by its
    /// label.
    pub id: Option<String>,
    pub label: String,
    /// button, checkbox, option, dropdown, slider, number, field, colour, link, menu item, tab,
    /// or a tagged control's kind.
    pub kind: &'static str,
    /// Where it is (points).
    pub rect: Rect,
    /// The panel it sits in (one of the app's [`Panels`]), or [`POPUP`].
    pub panel: String,
    pub enabled: bool,
    /// Inside its panel's visible part (not scrolled away).
    pub visible: bool,
}

impl Element {
    pub fn json(&self) -> Value {
        json!({
            "id": self.id.clone().unwrap_or_else(|| format!("ui:{}", normalize(&self.label))),
            "label": self.label,
            "kind": self.kind,
            "panel": self.panel,
            "enabled": self.enabled,
            "visible": self.visible,
            "center": [self.rect.center().x.round(), self.rect.center().y.round()],
        })
    }
}

/// How well an element answers a query (0: not at all).
pub fn score(e: &Element, query: &str) -> u32 {
    // Its id, as it is: the best answer there is.
    if let Some(id) = &e.id
        && (id == query.trim() || id.split('~').next() == Some(query.trim()))
    {
        return 200;
    }
    if is_id(query) {
        return 0;
    }
    let nq = normalize(query);
    if nq.is_empty() {
        return 1;
    }
    let nl = normalize(&e.label);
    let mut s = if nl == nq {
        120
    } else if nl.starts_with(&nq) {
        80
    } else if nl.contains(&nq) {
        60
    } else {
        0
    };
    if s > 0 {
        // Controls before their captions, enabled before disabled, on screen before scrolled
        // away.
        if e.kind != "label" {
            s += 6;
        }
        if e.enabled {
            s += 4;
        }
        if e.visible {
            s += 4;
        }
    }
    s
}

/// The element that best answers `query` (`min`: the score it needs).
pub fn find<'a>(elements: &'a [Element], query: &str, min: u32) -> Option<&'a Element> {
    elements.iter().map(|e| (score(e, query), e)).filter(|(s, _)| *s >= min).max_by_key(|(s, _)| *s).map(|(_, e)| e)
}

/// A target as the menu to open first (if any) and the element itself: "File > Open USD" and
/// "Open USD" both give (Some("File"), "Open USD"); a menu itself, or anything else, (None, it).
pub fn split_target(target: &str, map: &Map) -> (Option<String>, String) {
    let parts: Vec<&str> = target.split('>').map(str::trim).filter(|s| !s.is_empty()).collect();
    match parts.as_slice() {
        [] => (None, String::new()),
        [one] => {
            let menu = map.menu_of(one).filter(|m| normalize(m) != normalize(one));
            (menu.map(str::to_string), one.to_string())
        }
        [.., menu, last] => (Some(menu.to_string()), last.to_string()),
    }
}

/// The panels a frame drew: each one's name, the id of its `Ui` (`ui.unique_id()`: its node in
/// the accessibility tree) and its visible part.
pub type Panels = Vec<(String, egui::Id, Rect)>;

/// The elements of egui's accessibility tree (a frame's `platform_output.accesskit_update`,
/// there while `ctx.enable_accesskit()` is on): every labelled, sized widget, in the panel (of
/// `panels`) whose `Ui` holds it, or [`POPUP`] (a menu, a window: over the panels, drawn by
/// none). Those in the panels named `quiet` are no targets (a chat whose lines name controls).
pub fn from_accesskit(update: &egui::accesskit::TreeUpdate, panels: &Panels, quiet: &[&str]) -> Vec<Element> {
    use egui::accesskit::{NodeId, Role};
    let parents: HashMap<NodeId, NodeId> = update.nodes.iter().flat_map(|(id, n)| n.children().iter().map(move |c| (*c, *id))).collect();
    let panel_of = |mut id: NodeId| -> Option<&(String, egui::Id, Rect)> {
        for _ in 0..256 {
            if let Some(p) = panels.iter().find(|(_, pid, _)| pid.accesskit_id() == id) {
                return Some(p);
            }
            id = *parents.get(&id)?;
        }
        None
    };
    let mut out = Vec::new();
    for (id, node) in &update.nodes {
        let Some(b) = node.bounds() else { continue };
        let rect = Rect::from_min_max(Pos2::new(b.x0 as f32, b.y0 as f32), Pos2::new(b.x1 as f32, b.y1 as f32));
        if !rect.is_positive() || !rect.is_finite() {
            continue;
        }
        let kind = match node.role() {
            Role::Button => "button",
            Role::CheckBox => "checkbox",
            Role::RadioButton => "option",
            Role::ComboBox => "dropdown",
            Role::Slider => "slider",
            Role::SpinButton => "number",
            Role::TextInput | Role::MultilineTextInput => "field",
            Role::ColorWell => "colour",
            Role::Link => "link",
            Role::MenuItem => "menu item",
            Role::Tab => "tab",
            // Plain text is no target (a caption, a log line holding the word).
            _ => continue,
        };
        // (Without its icon: a glyph is no name.)
        let label = node.label().unwrap_or_default();
        let label = label.chars().filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c)).collect::<String>().trim().to_string();
        if normalize(&label).is_empty() {
            continue;
        }
        let holder = panel_of(*id);
        if holder.is_some_and(|(n, _, _)| quiet.contains(&n.as_str())) {
            continue;
        }
        let (panel, visible) = match holder {
            // (Scrolled out of its panel: there, not visible.)
            Some((n, _, clip)) => (n.clone(), clip.contains(rect.center())),
            None => (POPUP.to_string(), true),
        };
        out.push(Element { id: None, label, kind, rect, panel, enabled: !node.is_disabled(), visible });
    }
    out
}

/// The frame's targets: the tagged controls, in the panel holding them (a menu's entries:
/// [`POPUP`]), and egui's widgets no tagged control holds (a property row's slider is its row).
pub fn targets(controls: &[Control], access: Vec<Element>, panels: &Panels) -> Vec<Element> {
    // (The innermost panel among the `Ui`s holding it.)
    let panel_of = |c: &Control| -> String { c.stack.iter().find_map(|id| panels.iter().find(|(_, pid, _)| pid == id)).map_or_else(|| POPUP.to_string(), |p| p.0.clone()) };
    let mut out: Vec<Element> = controls
        .iter()
        .map(|c| Element {
            id: Some(c.id.clone()),
            label: c.label.clone(),
            kind: c.kind,
            rect: c.rect,
            panel: if c.kind == "menu item" { POPUP.into() } else { panel_of(c) },
            enabled: c.enabled,
            visible: c.visible,
        })
        .collect();
    let held = |e: &Element| out.iter().any(|t| t.panel == e.panel && t.rect.expand(1.0).contains(e.rect.center()));
    let rest: Vec<Element> = access.into_iter().filter(|e| !held(e)).collect();
    out.extend(rest);
    out
}

/// The way to a control not on screen: what to open (or select) first.
#[derive(Clone, Debug)]
pub struct Detour {
    pub to: Option<Element>,
    pub text: String,
}

/// The way to the control `id` from what is on screen: a closed section or menu holding it, the
/// button that opens its panel, its tab, else what to select (`shown`: the tab of the app's
/// tabbed panel and the context shown now).
pub fn way(elements: &[Element], id: &str, shown: (&str, &str), map: &Map) -> Option<Detour> {
    let id = id.split('~').next().unwrap_or(id);
    let parts: Vec<&str> = id.split('.').collect();
    for k in (2..parts.len()).rev() {
        let prefix = parts[..k].join(".");
        let Some(e) = elements.iter().find(|e| e.id.as_deref() == Some(prefix.as_str())) else { continue };
        // (Open already, its rows shown but not this one: no use closing it.)
        let open = elements.iter().any(|o| o.id.as_deref().is_some_and(|i| i.starts_with(&format!("{prefix}."))));
        if !open {
            return Some(Detour { to: Some(e.clone()), text: tf!("First open « {} ».", t(&e.label)) });
        }
    }
    let w = map.context_of(id)?;
    // A panel a control opens (a curve editor, by a timeline's button): that control first
    // while none of the panel's is drawn; open, what to select for this one to show.
    if let Some(open) = map.opener_of(w.context) {
        let inside = format!("{}.", w.context);
        if !elements.iter().any(|e| e.id.as_deref().is_some_and(|i| i.starts_with(&inside))) {
            let to = elements.iter().find(|e| e.id.as_deref() == Some(open)).cloned();
            let text = match &to {
                Some(e) => tf!("First open « {} ».", t(short(&e.label))),
                None => tf!("First open « {open} » ({about}).", open = open, about = map.context_of(open).map_or("", |o| o.about)),
            };
            return Some(Detour { to, text });
        }
        return w.select.map(|s| Detour { to: None, text: tf!("First select {s}.", s = t(s)) });
    }
    let tab = w.tab?;
    if tab != shown.0 {
        let tid = format!("tab.{}", slug(tab));
        let to = elements.iter().find(|e| e.id.as_deref() == Some(tid.as_str())).cloned();
        return Some(Detour { to, text: tf!("First open the {tab} tab.", tab = t(tab)) });
    }
    match w.select {
        Some(s) if w.context != shown.1 => Some(Detour { to: None, text: tf!("First select {s}.", s = t(s)) }),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Step {
    /// An element's label or id, or a menu path.
    pub target: String,
    pub text: String,
    pub title: Option<String>,
    /// An inserted step (open a menu): it moves on by itself once this entry shows.
    pub until_visible: Option<String>,
    /// A dropdown's or a menu's entry (a path's last part): looked for in the open popup alone.
    pub popup: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    Finished,
    Dismissed,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Running => "running",
            Status::Finished => "finished",
            Status::Dismissed => "dismissed",
        }
    }
}

/// The guide's colours (Gear Render's by default).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The ring, the arrow, the callout's border and title, what to do first.
    pub accent: Color32,
    /// The callout's ground.
    pub fill: Color32,
    /// The step's text.
    pub text: Color32,
    /// Small text: the step's number, "Finding it…".
    pub quiet: Color32,
    /// Over the rest of the window, with `dim`.
    pub dim: Color32,
}

impl Default for Look {
    fn default() -> Self {
        Look { accent: Color32::from_rgb(255, 196, 80), fill: Color32::from_rgb(37, 34, 31), text: Color32::WHITE, quiet: Color32::from_rgb(152, 144, 134), dim: Color32::from_black_alpha(170) }
    }
}

#[derive(Clone, Debug)]
pub struct Guide {
    pub steps: Vec<Step>,
    pub current: usize,
    /// Darken everything but the target.
    pub dim: bool,
    pub status: Status,
    /// Its colours.
    pub look: Look,
    /// What takes Esc to close it ([`crate::theme::take_escape`]; an app with its own Esc owner
    /// gives its own).
    pub escape: fn(&egui::Context) -> bool,
    map: Map,
    step_started: Instant,
    /// The current target was looked for in its tab already.
    sought: bool,
    /// What is being brought on screen (the target, else the way to it: its id or label), since
    /// when, and whether it has shown since.
    reveal: Option<(String, Instant, bool)>,
    /// It could not be brought on screen (its panel too small, or scrolled away): a strip along
    /// its panel's edge on its side, and what to do.
    pub hint: Option<(Rect, String)>,
    /// What the current step found last frame.
    pub found: Option<Element>,
    /// Its target not on screen: the way to it.
    pub detour: Option<Detour>,
    /// The callout's size last frame (to place it).
    callout: Vec2,
}

impl Guide {
    /// A guide over these steps (`[{target, text, title?}]`) in the app `map`; a menu entry gets
    /// a step on its menu first (`label_of`: a control's label by its id).
    pub fn from_json(steps: &Value, dim: bool, map: &Map, label_of: impl Fn(&str) -> Option<String>) -> Result<Guide, String> {
        let a = steps.as_array().filter(|a| !a.is_empty()).ok_or("ui.guide: steps is a list of {target, text, title?}")?;
        let mut out = Vec::new();
        for s in a {
            let target = s["target"].as_str().filter(|t| !t.trim().is_empty()).ok_or("ui.guide: each step needs a target")?;
            let text = s["text"].as_str().unwrap_or_default().to_string();
            let title = s["title"].as_str().map(str::to_string);
            let (menu, entry) = split_target(target, map);
            let popup = menu.is_some();
            if let Some(m) = menu {
                let text = if is_id(&m) { tf!("Open « {} ».", t(&label_of(&m).unwrap_or_else(|| m.clone()))) } else { tf!("Open the {m} menu.", m = t(&m)) };
                out.push(Step { target: m.clone(), text, title: title.clone(), until_visible: Some(entry.clone()), popup: false });
            }
            out.push(Step { target: entry, text, title, until_visible: None, popup });
        }
        Ok(Guide {
            steps: out,
            current: 0,
            dim,
            status: Status::Running,
            look: Look::default(),
            escape: crate::theme::take_escape,
            map: *map,
            step_started: Instant::now(),
            sought: false,
            reveal: None,
            hint: None,
            found: None,
            detour: None,
            callout: Vec2::new(300.0, 90.0),
        })
    }

    pub fn step(&self) -> Option<&Step> {
        self.steps.get(self.current)
    }

    pub fn active(&self) -> bool {
        self.status == Status::Running
    }

    pub fn next(&mut self) {
        self.current += 1;
        self.restart();
        if self.current >= self.steps.len() {
            self.status = Status::Finished;
        }
    }

    pub fn back(&mut self) {
        // Inserted menu steps are skipped going back (they come again by themselves).
        while self.current > 0 {
            self.current -= 1;
            if self.steps[self.current].until_visible.is_none() {
                break;
            }
        }
        self.restart();
    }

    fn restart(&mut self) {
        self.step_started = Instant::now();
        self.sought = false;
        self.reveal = None;
        self.hint = None;
        self.found = None;
        self.detour = None;
    }

    /// What the user is being shown.
    pub fn report(&self) -> Value {
        let step = self.step();
        json!({
            "status": self.status.name(),
            "step": self.current.min(self.steps.len().saturating_sub(1)) + 1,
            "steps": self.steps.len(),
            "target": step.map(|s| s.target.clone()),
            "text": step.map(|s| s.text.clone()),
            "found": self.found.as_ref().map(Element::json),
            "detour": self.detour.as_ref().map(|d| d.text.clone()),
            "seconds_on_step": self.step_started.elapsed().as_secs(),
        })
    }

    /// The current step's target among `elements`; whether it was there before is remembered
    /// for the click that moves on. An inserted menu step moves on once its entry shows.
    /// `shown`: the tab of the app's tabbed panel and the context shown now; `panels`: where the
    /// panels are (for a target its panel does not show).
    pub fn update(&mut self, elements: &[Element], shown: (&str, &str), panels: &Panels) -> Reveal {
        let Some(step) = self.step().cloned() else { return Reveal::None };
        let popup: Vec<Element> = elements.iter().filter(|e| e.panel == POPUP).cloned().collect();
        if let Some(entry) = &step.until_visible
            && find(&popup, entry, 80).is_some()
        {
            self.next();
            return self.update(elements, shown, panels);
        }
        self.found = find(if step.popup { &popup } else { elements }, &step.target, 60).cloned();
        // An id not on screen: the way to it (its tab, its section) shown meanwhile.
        self.detour = if self.found.is_none() && is_id(&step.target) { way(elements, &step.target, shown, &self.map) } else { None };
        self.hint = None;
        // What should be on screen: the target, else the way to it. Scrolled to until it shows,
        // for a while (once shown, the user's scrolling is theirs).
        if let Some(e) = self.found.as_ref().or(self.detour.as_ref().and_then(|d| d.to.as_ref())) {
            let key = e.id.clone().unwrap_or_else(|| e.label.clone());
            if self.reveal.as_ref().is_none_or(|r| r.0 != key) {
                self.reveal = Some((key, Instant::now(), false));
            }
            let Some(r) = self.reveal.as_mut() else { return Reveal::None };
            r.2 |= e.visible;
            if e.visible {
                return Reveal::None;
            }
            if !r.2 && r.1.elapsed() < REVEAL_FOR {
                return Reveal::Scroll(e.rect, e.id.clone());
            }
            // Still away: where to look, along its panel's edge.
            self.hint = hint(e, panels);
            return Reveal::None;
        }
        if !self.sought && self.found.is_none() && self.detour.is_none() && !is_id(&step.target) {
            self.sought = true;
            return Reveal::Seek(step.target);
        }
        Reveal::None
    }

    /// Its target now shows (scrolled to, by the user or the guide).
    pub fn shown_once(&self) -> bool {
        self.reveal.as_ref().is_some_and(|r| r.2)
    }
}

/// How long a target scrolled away is scrolled to (the scroll animates) before the guide shows
/// where to look instead.
pub const REVEAL_FOR: Duration = Duration::from_millis(1500);

/// Where to look for `e`, which its panel does not show (scrolled away, or the panel too small
/// for it): a strip along that panel's edge on its side, and what to do there.
fn hint(e: &Element, panels: &Panels) -> Option<(Rect, String)> {
    let clip = panels.iter().rev().find(|p| p.0 == e.panel)?.2;
    let (c, w) = (e.rect.center(), 28.0f32.min(clip.height() * 0.5).min(clip.width() * 0.5));
    if !clip.is_positive() || w < 4.0 {
        return None;
    }
    let p = t(&e.panel);
    let (strip, text) = if c.y > clip.bottom() {
        (Rect::from_min_max(Pos2::new(clip.left(), clip.bottom() - w), clip.max), tf!("It is further down: scroll down in the {p} panel, or make it taller.", p = p))
    } else if c.y < clip.top() {
        (Rect::from_min_max(clip.min, Pos2::new(clip.right(), clip.top() + w)), tf!("It is further up: scroll up in the {p} panel.", p = p))
    } else if c.x > clip.right() {
        (Rect::from_min_max(Pos2::new(clip.right() - w, clip.top()), clip.max), tf!("It is past the {p} panel's edge: widen the panel (drag its edge).", p = p))
    } else if c.x < clip.left() {
        (Rect::from_min_max(clip.min, Pos2::new(clip.left() + w, clip.bottom())), tf!("It is past the {p} panel's edge: widen the panel (drag its edge).", p = p))
    } else {
        return None;
    };
    Some((strip, text))
}

/// What the app does to bring a target on screen.
#[derive(Debug)]
pub enum Reveal {
    None,
    /// Scroll to it, by the scroll area holding it ([`crate::controls::reveal`]): its rect last
    /// frame, and its id (a tagged control: asked again as it is drawn).
    Scroll(Rect, Option<String>),
    /// Not on screen: the app shows the tab it was last seen in, if any ([`Seen::tab_of`]).
    Seek(String),
}

/// What the user did with the callout this frame.
#[derive(Debug, Default)]
pub struct Input {
    pub next: bool,
    pub back: bool,
    pub close: bool,
}

/// The guide drawn over everything: a pulsing ring around the target (the rest of the window
/// darkened too when `dim`), and the callout with an arrow to it (at the top while it is not on
/// screen). `lit`: a panel at the window's right edge left undimmed (an assistant's, its answer
/// read meanwhile).
pub fn draw(ctx: &egui::Context, g: &mut Guide, lit: Option<Rect>) -> Input {
    let mut input = Input::default();
    let Some(step) = g.step().cloned() else { return input };
    let look = g.look;
    // (Not on screen: the ring on the way to it. Its panel does not show it: the ring on that
    // panel's edge, where to look.)
    let target = g.found.as_ref().or(g.detour.as_ref().and_then(|d| d.to.as_ref())).filter(|e| e.visible).map(|e| e.rect).or(g.hint.as_ref().map(|h| h.0));
    let screen = ctx.content_rect();
    let dimmed = match lit {
        Some(l) if l.right() >= screen.right() - 1.0 && !target.is_some_and(|t| l.contains(t.center())) => Rect::from_min_max(screen.min, Pos2::new(l.left(), screen.bottom())),
        _ => screen,
    };
    let time = ctx.input(|i| i.time) as f32;
    ctx.request_repaint_after(Duration::from_millis(16));
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::NULL.with("guide_dim")));
    if let Some(r) = target {
        let cut = r.expand(6.0).intersect(screen);
        if g.dim {
            let (s, c) = (dimmed, cut.intersect(dimmed));
            for d in [
                Rect::from_min_max(s.min, Pos2::new(s.max.x, c.min.y)),
                Rect::from_min_max(Pos2::new(s.min.x, c.max.y), s.max),
                Rect::from_min_max(Pos2::new(s.min.x, c.min.y), Pos2::new(c.min.x, c.max.y)),
                Rect::from_min_max(Pos2::new(c.max.x, c.min.y), Pos2::new(s.max.x, c.max.y)),
            ] {
                if d.is_positive() {
                    painter.rect_filled(d, 0.0, look.dim);
                }
            }
        }
        // A steady ring and a wave running out of it (pulsing while it is a menu to open
        // first).
        let ring = if step.until_visible.is_some() { look.accent.gamma_multiply(0.55 + 0.45 * (time * 4.0).sin().abs()) } else { look.accent };
        let top = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("guide_ring")));
        top.rect_filled(cut, 6.0, look.accent.gamma_multiply(0.12));
        top.rect_stroke(cut, 6.0, Stroke::new(2.5, ring), egui::StrokeKind::Outside);
        let phase = (time * 0.9).fract();
        top.rect_stroke(cut.expand(2.0 + 14.0 * phase), 8.0, Stroke::new(2.0, look.accent.gamma_multiply(1.0 - phase)), egui::StrokeKind::Outside);
    }

    // The callout: beside the target where there is room, else above / below; at the top while
    // the target is not on screen.
    let pos = callout_at(target, g.callout, screen);
    let shown: Vec<usize> = (0..g.steps.len()).filter(|&k| g.steps[k].until_visible.is_none()).collect();
    let step_no = shown.iter().filter(|&&k| k <= g.current).count().max(1);
    let area = egui::Area::new(egui::Id::NULL.with("guide_callout")).order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
        egui::Frame::new().fill(look.fill).stroke(Stroke::new(1.5, look.accent)).corner_radius(8).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_max_width(300.0);
            if let Some(title) = &step.title {
                ui.label(egui::RichText::new(title).strong().color(look.accent));
            }
            ui.label(egui::RichText::new(&step.text).color(look.text));
            if let Some((_, h)) = &g.hint {
                ui.label(egui::RichText::new(h).color(look.accent));
            } else if let Some(d) = g.detour.as_ref().filter(|_| g.found.is_none()) {
                ui.label(egui::RichText::new(&d.text).color(look.accent));
            } else if target.is_none() {
                let msg = if g.step_started.elapsed() > Duration::from_millis(600) { t("Not on screen right now.") } else { t("Finding it…") };
                ui.label(egui::RichText::new(msg).small().color(look.quiet));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if shown.len() > 1 {
                    ui.label(egui::RichText::new(format!("{step_no} / {}", shown.len())).small().color(look.quiet));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").on_hover_text(t("Close the guide (Esc)")).clicked() {
                        input.close = true;
                    }
                    let last = g.current + 1 >= g.steps.len();
                    if ui.button(if last { t("Done") } else { t("Next") }).clicked() {
                        input.next = true;
                    }
                    if step_no > 1 && ui.small_button(t("Back")).clicked() {
                        input.back = true;
                    }
                });
            });
        });
    });
    g.callout = area.response.rect.size();
    // The arrow from the callout to the target.
    if let Some(r) = target {
        let c = area.response.rect;
        let start = edge(c, c.center(), r.center());
        let end = edge(r.expand(8.0), r.center(), c.center());
        if start.distance(end) > 12.0 {
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("guide_arrow")));
            p.line_segment([start, end], Stroke::new(2.5, look.accent));
            let dir = (end - start).normalized();
            let side = Vec2::new(-dir.y, dir.x);
            p.add(egui::Shape::convex_polygon(vec![end, end - dir * 12.0 + side * 6.0, end - dir * 12.0 - side * 6.0], look.accent, Stroke::NONE));
        }
    }
    if (g.escape)(ctx) {
        input.close = true;
    }
    input
}

/// Where a callout of `size` goes: beside the target `r` where there is room, else below, else
/// above; at the top of `screen` while there is none.
fn callout_at(target: Option<Rect>, size: Vec2, screen: Rect) -> Pos2 {
    let gap = 26.0;
    match target {
        Some(r) => {
            let cy = (r.center().y - size.y * 0.5).clamp(screen.top() + 8.0, (screen.bottom() - size.y - 8.0).max(screen.top() + 8.0));
            let cx = (r.center().x - size.x * 0.5).clamp(screen.left() + 8.0, (screen.right() - size.x - 8.0).max(screen.left() + 8.0));
            if r.right() + gap + size.x < screen.right() - 8.0 {
                Pos2::new(r.right() + gap, cy)
            } else if r.left() - gap - size.x > screen.left() + 8.0 {
                Pos2::new(r.left() - gap - size.x, cy)
            } else if r.bottom() + gap + size.y < screen.bottom() - 8.0 {
                Pos2::new(cx, r.bottom() + gap)
            } else {
                Pos2::new(cx, (r.top() - gap - size.y).max(screen.top() + 8.0))
            }
        }
        None => Pos2::new(screen.center().x - size.x * 0.5, screen.top() + 60.0),
    }
}

/// Where the segment from `inside` (in `r`) towards `toward` leaves `r`.
fn edge(r: Rect, inside: Pos2, toward: Pos2) -> Pos2 {
    let d = toward - inside;
    if d.length() < 1e-3 {
        return inside;
    }
    let tx = if d.x > 0.0 { (r.right() - inside.x) / d.x } else if d.x < 0.0 { (r.left() - inside.x) / d.x } else { f32::INFINITY };
    let ty = if d.y > 0.0 { (r.bottom() - inside.y) / d.y } else if d.y < 0.0 { (r.top() - inside.y) / d.y } else { f32::INFINITY };
    inside + d * tx.min(ty).clamp(0.0, 1.0)
}

/// Where each label of the app's tabbed panel was last seen (its tab), so a guide's target in
/// another tab brings that tab back.
#[derive(Debug, Default)]
pub struct Seen {
    /// The start of the names of the panels that are tabs ("Right panel ▸ "): the rest is the
    /// tab's name. Empty: every panel is a tab of its own name.
    tabbed: String,
    seen: HashMap<String, (String, Instant)>,
}

impl Seen {
    /// The panels named `tabbed` and their tab ("Right panel ▸ Render": `"Right panel ▸ "`).
    pub fn new(tabbed: impl Into<String>) -> Seen {
        Seen { tabbed: tabbed.into(), seen: HashMap::new() }
    }

    pub fn note(&mut self, elements: &[Element]) {
        let now = Instant::now();
        for e in elements {
            if let Some(tab) = e.panel.strip_prefix(self.tabbed.as_str()) {
                self.seen.insert(normalize(&e.label), (tab.to_string(), now));
            }
        }
    }

    /// The tab `label` was last seen in.
    pub fn tab_of(&self, label: &str) -> Option<&str> {
        let n = normalize(label);
        self.seen.get(&n).or_else(|| self.seen.iter().find(|(k, _)| k.starts_with(&n)).map(|(_, v)| v)).map(|(t, _)| t.as_str())
    }
}

/// A click asked for: the path's elements clicked one after the other.
#[derive(Debug)]
pub struct Click {
    parts: Vec<String>,
    i: usize,
    /// Pressed last frame here: released this frame.
    pressed: Option<Pos2>,
    /// Frames to wait (a menu opening).
    wait: u32,
    tries: u32,
}

/// Frames to wait for an element to appear before giving up.
pub const CLICK_TRIES: u32 = 90;

impl Click {
    /// A click on the element `target` names ("File > Open USD": the menu, then its entry; a
    /// bare menu entry of `map`'s menus: its menu first).
    pub fn new(target: &str, map: &Map) -> Result<Click, String> {
        let (menu, entry) = split_target(target, map);
        if entry.is_empty() {
            return Err("ui.click: no target".into());
        }
        // A menu entry's id: its menu clicked first (`menu.file` for `menu.file.save`).
        let menu = menu.or_else(|| {
            let p: Vec<&str> = entry.split('.').collect();
            (is_id(&entry) && p.len() == 3 && p[0] == "menu").then(|| p[..2].join("."))
        });
        Ok(Click { parts: menu.into_iter().chain([entry]).collect(), i: 0, pressed: None, wait: 0, tries: 0 })
    }

    pub fn path(&self) -> String {
        self.parts.join(" > ")
    }

    /// Before a frame, with the elements of the last one: the pointer pressed on the next
    /// element, released the frame after. Some(outcome) once done.
    pub fn drive(&mut self, raw: &mut egui::RawInput, elements: &[Element]) -> Option<Result<Pos2, String>> {
        if self.wait > 0 {
            self.wait -= 1;
            return None;
        }
        let modifiers = egui::Modifiers::NONE;
        if let Some(pos) = self.pressed.take() {
            raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers });
            self.i += 1;
            self.tries = 0;
            self.wait = 6;
            return (self.i == self.parts.len()).then_some(Ok(pos));
        }
        // An element with that very name, enabled and on screen.
        let part = &self.parts[self.i];
        match find(elements, part, 80).filter(|e| e.visible) {
            Some(e) if !e.enabled => Some(Err(format!("not clicked: « {} » is disabled", e.label))),
            Some(e) => {
                let pos = e.rect.center();
                raw.events.push(egui::Event::PointerMoved(pos));
                raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers });
                self.pressed = Some(pos);
                None
            }
            None => {
                self.tries += 1;
                (self.tries > CLICK_TRIES).then(|| Err(format!("not clicked: « {part} » is not on screen (see ui.elements)")))
            }
        }
    }
}

/// A short ring of `color` where a click was just made for the user, `age` seconds ago.
pub fn paint_flash(ctx: &egui::Context, at: Pos2, age: f32, color: Color32) {
    if age >= 0.8 {
        return;
    }
    let k = (age / 0.8).clamp(0.0, 1.0);
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("guide_click")));
    p.circle_stroke(at, 8.0 + 22.0 * k, Stroke::new(3.0, color.gamma_multiply(1.0 - k)));
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::tests::MAP;

    fn el(label: &str, kind: &'static str, panel: &str) -> Element {
        Element { id: None, label: label.into(), kind, rect: Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(40.0, 20.0)), panel: panel.into(), enabled: true, visible: true }
    }

    fn tagged(id: &str, label: &str, kind: &'static str, panel: &str) -> Element {
        Element { id: Some(id.into()), ..el(label, kind, panel) }
    }

    fn guide(steps: Value) -> Guide {
        Guide::from_json(&steps, true, &MAP, |_| None).unwrap()
    }

    #[test]
    fn ids_are_exact_and_text_is_no_target() {
        let row = tagged("camera.lighting.lighting", "Lighting", "row", "Right panel ▸ Properties");
        let other = tagged("camera.lighting.name", "Name", "row", "Right panel ▸ Properties");
        assert_eq!(score(&row, "camera.lighting.lighting"), 200);
        // (An id answers itself alone: no near miss.)
        assert_eq!(score(&other, "camera.lighting.lighting"), 0);
        assert_eq!(score(&row, "camera.lighting.light"), 0);
        // Labels still find controls.
        assert!(score(&row, "Lighting") > 0);
        let both = [other, row];
        assert_eq!(find(&both, "camera.lighting.lighting", 60).and_then(|e| e.id.clone()).as_deref(), Some("camera.lighting.lighting"));
    }

    #[test]
    fn the_way_to_a_control_not_on_screen() {
        let tab = tagged("tab.render", "Render", "tab", "Right panel ▸ Properties");
        let section = tagged("render.caustics", "Caustics", "section", "Right panel ▸ Render");
        // Another tab: that tab first.
        let d = way(std::slice::from_ref(&tab), "render.caustics.caustic_photons", ("Properties", "light"), &MAP).unwrap();
        assert_eq!(d.to.and_then(|e| e.id).as_deref(), Some("tab.render"));
        assert_eq!(d.text, "First open the Render tab.");
        // Its tab, its section closed: the section.
        let d = way(&[tab.clone(), section.clone()], "render.caustics.caustic_photons", ("Render", "render"), &MAP).unwrap();
        assert_eq!(d.to.and_then(|e| e.id).as_deref(), Some("render.caustics"));
        assert_eq!(d.text, "First open « Caustics ».");
        // The section open (a row of it shown): not closed again, nothing to show.
        let row = tagged("render.caustics.start_radius", "Start radius", "row", "Right panel ▸ Render");
        assert!(way(&[tab.clone(), section, row], "render.caustics.caustic_photons", ("Render", "render"), &MAP).is_none());
        // Properties of something else: what to select.
        let d = way(&[tab], "camera.lighting.lighting", ("Properties", "light"), &MAP).unwrap();
        assert!(d.to.is_none() && d.text == "First select a camera (Outliner ▸ Cameras).", "{}", d.text);
        // A menu's entry: its menu.
        let file = tagged("menu.file", "File", "menu", "Menu bar");
        let d = way(&[file], "menu.file.save_as", ("Properties", "nothing"), &MAP).unwrap();
        assert_eq!(d.to.and_then(|e| e.id).as_deref(), Some("menu.file"));
        // A context the map does not know: no way.
        assert!(way(&[], "stage.thing", ("Properties", "nothing"), &MAP).is_none());
    }

    /// A target scrolled away (in any panel) is scrolled to, by its id, frame after frame until
    /// it shows; then left to the user. One that will not show (its panel too small, nothing to
    /// scroll) gets a ring on its panel's edge on its side, with what to do.
    #[test]
    fn a_target_scrolled_away_is_brought_on_screen_or_shown_where() {
        let panel = Rect::from_min_max(Pos2::new(1000.0, 100.0), Pos2::new(1300.0, 500.0));
        let panels: Panels = vec![("Properties".into(), egui::Id::NULL.with("p"), panel)];
        let mut away = tagged("render.caustics.caustic_photons", "Caustic photons", "row", "Properties");
        away.rect = Rect::from_min_size(Pos2::new(1010.0, 800.0), Vec2::new(200.0, 20.0));
        away.visible = false;
        let mut g = guide(json!([{"target": "render.caustics.caustic_photons", "text": "More photons."}]));
        for _ in 0..3 {
            assert!(matches!(g.update(std::slice::from_ref(&away), ("Render", "render"), &panels), Reveal::Scroll(_, Some(ref id)) if id == "render.caustics.caustic_photons"));
            assert!(g.hint.is_none());
        }
        // Shown: no more scrolling, even scrolled away again by the user.
        let mut shown = away.clone();
        (shown.visible, shown.rect) = (true, Rect::from_min_size(Pos2::new(1010.0, 300.0), Vec2::new(200.0, 20.0)));
        assert!(matches!(g.update(std::slice::from_ref(&shown), ("Render", "render"), &panels), Reveal::None));
        assert!(g.shown_once());
        assert!(matches!(g.update(std::slice::from_ref(&away), ("Render", "render"), &panels), Reveal::None));
        assert!(g.hint.as_ref().is_some_and(|(r, t)| r.max == panel.max && t.contains("scroll down in the Properties panel")), "{:?}", g.hint);
        // Never shown, past the time it is scrolled to: where to look instead.
        let mut g = guide(json!([{"target": "render.caustics.caustic_photons", "text": "More photons."}]));
        g.update(std::slice::from_ref(&away), ("Render", "render"), &panels);
        if let Some(r) = g.reveal.as_mut() {
            r.1 -= REVEAL_FOR;
        }
        assert!(matches!(g.update(std::slice::from_ref(&away), ("Render", "render"), &panels), Reveal::None));
        assert!(g.hint.is_some());
        // Past the panel's side (too narrow): widen it.
        let mut wide = away.clone();
        wide.rect = Rect::from_min_size(Pos2::new(1400.0, 300.0), Vec2::new(60.0, 20.0));
        g.update(std::slice::from_ref(&wide), ("Render", "render"), &panels);
        assert!(g.hint.as_ref().is_some_and(|(r, t)| r.right() == panel.right() && t.contains("widen")), "{:?}", g.hint);
        // A label not tagged scrolls by its rect alone.
        let mut g = guide(json!([{"target": "Caustic photons", "text": "More photons."}]));
        let mut plain = el("Caustic photons", "checkbox", "Properties");
        plain.visible = false;
        assert!(matches!(g.update(&[plain], ("Render", "render"), &panels), Reveal::Scroll(_, None)));
        // Not on screen at all, by its label: sought once (the tab it was last seen in).
        let mut g = guide(json!([{"target": "Caustic photons", "text": "More photons."}]));
        assert!(matches!(g.update(&[], ("Render", "render"), &panels), Reveal::Seek(ref s) if s == "Caustic photons"));
        assert!(matches!(g.update(&[], ("Render", "render"), &panels), Reveal::None));
    }

    #[test]
    fn a_guide_to_an_id_shows_the_way_then_the_control() {
        let mut g = guide(json!([{"target": "render.caustics.caustic_photons", "text": "More photons."}]));
        let tab = tagged("tab.render", "Render", "tab", "Right panel ▸ Properties");
        g.update(std::slice::from_ref(&tab), ("Properties", "light"), &Vec::new());
        assert!(g.found.is_none());
        assert_eq!(g.detour.as_ref().and_then(|d| d.to.as_ref()).and_then(|e| e.id.as_deref()), Some("tab.render"));
        let photons = tagged("render.caustics.caustic_photons", "Caustic photons", "row", "Right panel ▸ Render");
        g.update(&[tab, photons], ("Render", "render"), &Vec::new());
        assert_eq!(g.found.as_ref().and_then(|e| e.id.as_deref()), Some("render.caustics.caustic_photons"));
        assert!(g.detour.is_none());
        assert_eq!(g.report()["found"]["id"], "render.caustics.caustic_photons");
        // A dropdown's entry: the dropdown first (by its label), then the entry in its popup alone.
        let g = Guide::from_json(&json!([{"target": "camera.lighting.lighting > sunset", "text": "Pick sunset."}]), true, &MAP, |id| (id == "camera.lighting.lighting").then(|| "Lighting".to_string())).unwrap();
        assert_eq!(g.steps.len(), 2);
        assert_eq!(g.steps[0].text, "Open « Lighting ».");
        assert!(g.steps[1].popup);
    }

    /// A control of a panel a button opens (the curve editor): that button first; the panel
    /// open, what to select for the control to show.
    #[test]
    fn a_panel_a_button_opens_is_opened_first() {
        let button = tagged("timeline.curve_editor", "Curve editor: the selection's keys as curves over the frames", "button", "Timeline");
        let d = way(std::slice::from_ref(&button), "curves.flat_slopes", ("Properties", "camera"), &MAP).unwrap();
        assert_eq!(d.to.and_then(|e| e.id).as_deref(), Some("timeline.curve_editor"));
        assert_eq!(d.text, "First open « Curve editor ».");
        let plot = tagged("curves.curve_plot", "The curves", "row", "Curves");
        let d = way(&[button, plot], "curves.flat_slopes", ("Properties", "camera"), &MAP).unwrap();
        assert!(d.to.is_none() && d.text.starts_with("First select something keyed"), "{}", d.text);
        // (The timeline hidden: said where the button is.)
        assert!(way(&[], "curves.flat_slopes", ("Properties", "camera"), &MAP).is_some_and(|d| d.to.is_none() && d.text.contains("timeline.curve_editor")));
    }

    #[test]
    fn tagged_controls_hold_the_widgets_inside_them() {
        let panels: Panels = vec![("Right panel ▸ Render".into(), egui::Id::NULL.with("p"), Rect::from_min_size(Pos2::ZERO, Vec2::splat(500.0)))];
        let control = Control {
            id: "render.sampling.render_samples".into(),
            label: "Render samples".into(),
            kind: "row",
            rect: Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(300.0, 24.0)),
            enabled: true,
            visible: true,
            stack: vec![egui::Id::NULL.with("child"), egui::Id::NULL.with("p")],
        };
        // Its slider (inside the row) is the row; a button elsewhere stays.
        let slider = Element { rect: Rect::from_min_size(Pos2::new(150.0, 2.0), Vec2::new(100.0, 20.0)), ..el("512", "slider", "Right panel ▸ Render") };
        let button = Element { rect: Rect::from_min_size(Pos2::new(10.0, 100.0), Vec2::new(80.0, 20.0)), ..el("Reset", "button", "Right panel ▸ Render") };
        let t = targets(&[control], vec![slider, button], &panels);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].panel, "Right panel ▸ Render");
        assert_eq!(t[1].label, "Reset");
    }

    #[test]
    fn labels_match_without_icons_and_shortcuts() {
        assert_eq!(normalize("\u{e256}   Open USD…"), "open usd");
        assert_eq!(normalize("Save As…    Ctrl+Shift+S"), "save as");
        assert_eq!(normalize("ui:render settings"), "render settings");
        let e = el("\u{e256}   Save As…", "button", POPUP);
        assert!(score(&e, "Save As") > score(&e, "save"));
        assert_eq!(score(&e, "render"), 0);
    }

    #[test]
    fn menu_entries_go_through_their_menu() {
        assert_eq!(split_target("File > Open USD", &MAP), (Some("File".into()), "Open USD".into()));
        assert_eq!(split_target("Open USD…", &MAP), (Some("File".into()), "Open USD…".into()));
        assert_eq!(split_target("Render settings", &MAP), (Some("Render".into()), "Render settings".into()));
        // A menu itself, or something that is no menu's: as it is.
        assert_eq!(split_target("Create", &MAP), (None, "Create".into()));
        assert_eq!(split_target("Intensity", &MAP), (None, "Intensity".into()));
        let g = guide(json!([{"target": "Create > Sun & sky", "text": "Adds a sky."}]));
        assert_eq!(g.steps.len(), 2);
        assert_eq!(g.steps[0].target, "Create");
        assert_eq!(g.steps[0].text, "Open the Create menu.");
        assert_eq!(g.steps[0].until_visible.as_deref(), Some("Sun & sky"));
        assert!(Guide::from_json(&json!([]), true, &MAP, |_| None).is_err());
        assert!(Guide::from_json(&json!([{"text": "no target"}]), true, &MAP, |_| None).is_err());
    }

    #[test]
    fn a_menu_step_moves_on_when_its_entry_shows() {
        let mut g = guide(json!([{"target": "File > Save", "text": "Saves."}, {"target": "Intensity", "text": "Brighter."}]));
        let bar = vec![el("File", "button", "Menu bar")];
        g.update(&bar, ("Properties", "nothing"), &Vec::new());
        assert_eq!(g.current, 0);
        assert_eq!(g.found.as_ref().unwrap().label, "File");
        let open = vec![el("File", "button", "Menu bar"), el("\u{e248}   Save", "button", POPUP)];
        g.update(&open, ("Properties", "nothing"), &Vec::new());
        assert_eq!(g.current, 1);
        assert_eq!(g.found.as_ref().unwrap().panel, POPUP);
        g.next();
        assert_eq!(g.current, 2);
        // Back: past the menu's own step, to the first one the user was shown.
        g.back();
        assert_eq!(g.current, 1);
        g.back();
        assert_eq!(g.current, 0);
        g.next();
        g.next();
        g.next();
        assert_eq!(g.status, Status::Finished);
        assert_eq!(g.report()["status"], "finished");
    }

    #[test]
    fn a_click_presses_then_releases_each_part() {
        let mut c = Click::new("File > Save", &MAP).unwrap();
        assert_eq!(c.path(), "File > Save");
        let mut raw = egui::RawInput::default();
        let bar = vec![el("File", "button", "Menu bar")];
        assert!(c.drive(&mut raw, &bar).is_none());
        assert!(matches!(raw.events.last(), Some(egui::Event::PointerButton { pressed: true, .. })));
        assert!(c.drive(&mut raw, &bar).is_none(), "File released, Save to come");
        for _ in 0..6 {
            assert!(c.drive(&mut raw, &bar).is_none());
        }
        let open = vec![el("File", "button", "Menu bar"), el("Save", "button", POPUP)];
        assert!(c.drive(&mut raw, &open).is_none());
        assert!(matches!(c.drive(&mut raw, &open), Some(Ok(_))));
        let mut gone = Click::new("Nowhere", &MAP).unwrap();
        let r = (0..=CLICK_TRIES).find_map(|_| gone.drive(&mut raw, &bar));
        assert!(matches!(r, Some(Err(_))));
        // A menu entry's id: its menu first.
        assert_eq!(Click::new("menu.file.save", &MAP).unwrap().path(), "menu.file > menu.file.save");
        let mut off = Click::new("Save", &MAP).unwrap();
        let grey = vec![Element { enabled: false, ..el("File", "button", "Menu bar") }];
        assert!(matches!(off.drive(&mut raw, &grey), Some(Err(ref e)) if e.contains("disabled")));
    }

    #[test]
    fn a_label_is_found_again_in_the_tab_it_was_seen_in() {
        let mut seen = Seen::new("Right panel ▸ ");
        seen.note(&[el("Caustic photons", "row", "Right panel ▸ Render"), el("Intensity", "row", "Outliner")]);
        assert_eq!(seen.tab_of("caustic photons"), Some("Render"));
        assert_eq!(seen.tab_of("Caustic"), Some("Render"));
        assert_eq!(seen.tab_of("Intensity"), None);
        let mut every = Seen::default();
        every.note(&[el("Intensity", "row", "Outliner")]);
        assert_eq!(every.tab_of("Intensity"), Some("Outliner"));
    }

    /// The callout beside its target where there is room, else below or above; at the top with
    /// none.
    #[test]
    fn the_callout_goes_where_there_is_room() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));
        let size = Vec2::new(300.0, 90.0);
        let at = |r: Rect| callout_at(Some(r), size, screen);
        assert_eq!(at(Rect::from_min_size(Pos2::new(100.0, 300.0), Vec2::splat(40.0))).x, 166.0);
        assert_eq!(at(Rect::from_min_size(Pos2::new(1000.0, 300.0), Vec2::splat(40.0))).x, 1000.0 - 26.0 - 300.0);
        let wide = Rect::from_min_size(Pos2::new(50.0, 300.0), Vec2::new(1100.0, 40.0));
        assert_eq!(at(wide).y, 340.0 + 26.0);
        assert_eq!(callout_at(None, size, screen), Pos2::new(450.0, 60.0));
        assert_eq!(edge(Rect::from_min_size(Pos2::ZERO, Vec2::splat(10.0)), Pos2::new(5.0, 5.0), Pos2::new(105.0, 5.0)), Pos2::new(10.0, 5.0));
    }

    /// Drawn in a frame: the callout says the step, its number and Next; Esc closes it (taken
    /// by the guide's `escape`).
    #[test]
    fn the_callout_is_drawn_and_answers() {
        let ctx = egui::Context::default();
        let mut g = guide(json!([{"target": "Intensity", "text": "Brighter.", "title": "Light"}, {"target": "Save", "text": "Saves."}]));
        g.found = Some(Element { rect: Rect::from_min_size(Pos2::new(100.0, 300.0), Vec2::new(60.0, 20.0)), ..el("Intensity", "slider", "Properties") });
        let run = |ctx: &egui::Context, g: &mut Guide, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))), events, ..Default::default() };
            let mut got = Input::default();
            let mut out = ctx.run_ui(input, |ui| got = draw(ui.ctx(), g, None));
            out.textures_delta.clear();
            let texts: Vec<String> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect();
            (got, texts)
        };
        run(&ctx, &mut g, vec![]);
        let (_, texts) = run(&ctx, &mut g, vec![]);
        assert!(["Light", "Brighter.", "1 / 2", "Next"].iter().all(|t| texts.iter().any(|s| s == t)), "{texts:?}");
        let key = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let (got, _) = run(&ctx, &mut g, vec![key]);
        assert!(got.close && !got.next);
    }

    /// The accessibility tree egui builds: widgets in the panel holding them, plain text left
    /// out, and nothing of a quiet panel.
    #[test]
    fn widgets_are_read_from_the_accessibility_tree() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut panels: Panels = Vec::new();
        let mut on = true;
        let mut frame = |panels: &mut Panels| {
            panels.clear();
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 400.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |root| {
                egui::Panel::left("tools").show(root, |ui| {
                    panels.push(("Tools".into(), ui.unique_id(), ui.clip_rect()));
                    let _ = ui.button("\u{e256}  Render");
                    ui.checkbox(&mut on, "Caustics");
                    ui.label("Render samples are many");
                });
                egui::CentralPanel::default().show(root, |ui| {
                    panels.push(("Chat".into(), ui.unique_id(), ui.clip_rect()));
                    let _ = ui.button("Save");
                });
            });
            out.textures_delta.clear();
            out.platform_output.accesskit_update.take()
        };
        frame(&mut panels);
        let tree = frame(&mut panels).expect("a tree");
        let all = from_accesskit(&tree, &panels, &[]);
        let render = all.iter().find(|e| e.label == "Render").expect("the button");
        assert_eq!((render.kind, render.panel.as_str(), render.visible), ("button", "Tools", true));
        assert!(all.iter().any(|e| e.label == "Caustics" && e.kind == "checkbox"));
        assert!(!all.iter().any(|e| e.label.contains("samples")), "plain text is no target");
        assert!(all.iter().any(|e| e.label == "Save" && e.panel == "Chat"));
        assert!(!from_accesskit(&tree, &panels, &["Chat"]).iter().any(|e| e.label == "Save"));
    }
}
