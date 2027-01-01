//! An app's controls by stable id, for a guide that shows the user where things are
//! ([`crate::guide`]) and for clicks made for them.
//!
//! Every control the app's shared helpers draw (its sections, property rows, icon buttons, tabs,
//! menus and their entries) is tagged ([`tag`]) with an id made of where it sits: the panel's
//! context, the section, the row's label (`camera.lighting.lighting`,
//! `render.sampling.render_samples`, `tab.render`, `menu.file.open_usd`), the parts given by
//! [`root`] and [`scope`] as it is drawn. A control's ancestors are controls too (the section's
//! header, the tab), so a guide aimed at one not on screen shows the way there: the tab, then
//! the section, then the control. Only these and egui's own widgets (buttons, check boxes,
//! fields: never plain text) are targets, so no line of text that happens to hold a word (a log,
//! a tooltip, a caption) is pointed at.
//!
//! What is the app's own is given as data: its contexts, the controls drawn only in some states,
//! the panels a button opens and its menus ([`Map`]), and the ids of its panels not drawn this
//! session ([`Known`], read from a catalogue the app writes by showing every context: id, kind,
//! label, tab separated). From Gear Render's `ui_map.rs`.

use std::collections::BTreeMap;

use egui::{Context, Id, Rect, Response, Ui};

/// A tagged control drawn this frame.
#[derive(Clone, Debug)]
pub struct Control {
    pub id: String,
    pub label: String,
    /// button, checkbox, dropdown, row (a property row: its label and its editor), section,
    /// tab, menu, menu item.
    pub kind: &'static str,
    pub rect: Rect,
    pub enabled: bool,
    /// Inside the visible part of its `Ui` (not scrolled away).
    pub visible: bool,
    /// The `Ui`s holding it, innermost first (the panel it is in is one).
    pub stack: Vec<Id>,
}

/// Where a context's controls are: the tab that shows them (of the app's tabbed panel), and what
/// has to be selected first.
#[derive(Clone, Copy, Debug)]
pub struct Where {
    /// An id's first part.
    pub context: &'static str,
    pub tab: Option<&'static str>,
    /// In English (shown through [`crate::words`]).
    pub select: Option<&'static str>,
    pub about: &'static str,
}

/// What an app's interface is made of, for its ids and the guide's way to them.
#[derive(Clone, Copy, Debug)]
pub struct Map {
    /// The contexts, an id's first part.
    pub contexts: &'static [Where],
    /// Controls drawn only in some states of the machine (a button shown while a server does
    /// not answer): not in the catalogue, which would then depend on what else runs or is on
    /// disk; learned when they show.
    pub stateful: &'static [&'static str],
    /// Contexts a control shows (a panel its button opens): context, then that control's id. The
    /// guide's way to their controls while they are not drawn.
    pub opened_by: &'static [(&'static str, &'static str)],
    /// The menus of the menu bar and their entries (for entries not on screen until their menu
    /// is open), in English as their labels read.
    pub menus: &'static [(&'static str, &'static [&'static str])],
}

impl Map {
    /// The context of the control `id`.
    pub fn context_of(&self, id: &str) -> Option<&'static Where> {
        let first = id.split('.').next()?;
        self.contexts.iter().find(|w| w.context == first)
    }

    /// The control that shows context `context`'s panel, if a control does.
    pub fn opener_of(&self, context: &str) -> Option<&'static str> {
        self.opened_by.iter().find(|(c, _)| *c == context).map(|(_, o)| *o)
    }

    /// Whether `id` is drawn only in some states ([`Map::stateful`]).
    pub fn is_stateful(&self, id: &str) -> bool {
        self.stateful.contains(&id)
    }

    /// The menu holding an entry, if it is one of the menu bar's.
    pub fn menu_of(&self, entry: &str) -> Option<&'static str> {
        let n = normalize(entry);
        self.menus.iter().find(|(_, entries)| entries.iter().any(|e| normalize(e) == n)).map(|(m, _)| *m)
    }

    /// What is wrong with a catalogue for this map, one line each: an id whose context is not
    /// one of [`Map::contexts`], or that is no id. For an app's test of its catalogue.
    pub fn check(&self, known: &Known) -> Vec<String> {
        let mut wrong = Vec::new();
        for id in known.0.keys() {
            if self.context_of(id).is_none() {
                wrong.push(format!("{id}: its context is not in the map's contexts"));
            }
            if !is_id(id) {
                wrong.push(format!("{id}: not an id"));
            }
        }
        wrong
    }
}

/// Lower case, without icons (private-use glyphs), shortcut hints ("Save    Ctrl+S"), ellipses
/// and punctuation at the ends, so "save as" finds "  Save As…".
pub fn normalize(s: &str) -> String {
    let s = s.strip_prefix("ui:").unwrap_or(s);
    let s: String = s.chars().filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c)).collect();
    let mut t = s.trim().to_string();
    if let Some(i) = t.find("  ") {
        t.truncate(i);
    }
    let t = t.replace('…', "").replace("...", "");
    let t: String = t.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A target written as a control's id (`render.sampling.render_samples`), not a label.
pub fn is_id(t: &str) -> bool {
    let t = t.trim();
    t.contains('.') && t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '~'))
}

/// A name as an id's part: lower case, letters and digits, `_` between words ("Open USD…" →
/// open_usd, "Sun & sky" → sun_sky).
pub fn slug(s: &str) -> String {
    let n = normalize(s);
    let mut out = String::new();
    for w in n.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push('_');
        }
        out.push_str(w);
    }
    out
}

/// A tooltip as a control's name: up to its first stop, a few words ("Close the assistant",
/// "Frame the selection (F)" → Frame the selection).
pub fn short(tip: &str) -> &str {
    let end = tip.find(['(', ':', '.', ';', ',', '—', '\n']).unwrap_or(tip.len());
    let head = tip[..end].trim_end();
    match head.char_indices().filter(|(_, c)| *c == ' ').nth(4) {
        Some((i, _)) => &head[..i],
        None => head,
    }
}

fn scope_key() -> Id {
    Id::NULL.with("gear_ui::controls::scope")
}

fn frame_key() -> Id {
    Id::NULL.with("gear_ui::controls::frame")
}

/// What `add` draws is under `part` (a context, a section; `menu.file`: two parts).
pub fn scope<R>(ui: &mut Ui, part: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let part = part.split('.').map(slug).collect::<Vec<_>>().join(".");
    ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<String>>(scope_key()).push(part));
    let r = add(ui);
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<String>>(scope_key()).pop();
    });
    r
}

/// What is drawn from now on is under the context `context` alone (a panel's: each panel says
/// its own as it starts).
pub fn root(ui: &Ui, context: &str) {
    ui.ctx().data_mut(|d| *d.get_temp_mut_or_default::<Vec<String>>(scope_key()) = vec![slug(context)]);
}

/// The id a control named `name` gets where it is drawn.
pub fn id_here(ctx: &Context, name: &str) -> String {
    let mut parts: Vec<String> = ctx.data(|d| d.get_temp::<Vec<String>>(scope_key())).unwrap_or_default();
    parts.push(slug(name));
    parts.join(".")
}

/// `resp` tagged as the control `name` (its label `label`) where it is drawn.
pub fn tag(ui: &Ui, resp: &Response, name: &str, label: &str, kind: &'static str) {
    tag_rect(ui, resp.rect, resp.enabled(), name, label, kind);
}

/// `r` tagged where no `Ui` is at hand (its clipped part: whether it shows).
pub fn tag_response(r: &Response, name: &str, label: &str, kind: &'static str) {
    if !wanted(&r.ctx) || slug(name).is_empty() || !r.rect.is_positive() {
        return;
    }
    tag_response_as(r, id_here(&r.ctx, name), label, kind);
}

/// `r` tagged with the id `id` as it is, where no `Ui` is at hand.
pub fn tag_response_as(r: &Response, id: String, label: &str, kind: &'static str) {
    if !wanted(&r.ctx) || !r.rect.is_positive() {
        return;
    }
    let visible = r.interact_rect.is_positive();
    if !visible && revealing(&r.ctx, &id) {
        r.scroll_to_me(Some(egui::Align::Center));
    }
    let c = Control { id, label: label.trim().to_string(), kind, rect: r.rect, enabled: r.enabled(), visible, stack: Vec::new() };
    push(&r.ctx, c);
}

/// The rect `rect` tagged as the control `name` where it is drawn (a row: its label and its
/// editor).
pub fn tag_rect(ui: &Ui, rect: Rect, enabled: bool, name: &str, label: &str, kind: &'static str) {
    if !wanted(ui.ctx()) || slug(name).is_empty() {
        return;
    }
    tag_as(ui, rect, enabled, id_here(ui.ctx(), name), label, kind);
}

/// A control tagged with the id `id` as it is (not under the scope).
pub fn tag_as(ui: &Ui, rect: Rect, enabled: bool, id: String, label: &str, kind: &'static str) {
    if !wanted(ui.ctx()) || !rect.is_positive() {
        return;
    }
    let visible = ui.clip_rect().contains(rect.center());
    // The guide's target scrolled away: brought into view by the scroll area holding it
    // (whatever the panel, a window, a list inside a tab), asked as it is drawn.
    if !visible && revealing(ui.ctx(), &id) {
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
    }
    let c = Control { id, label: label.trim().to_string(), kind, rect, enabled, visible, stack: ui.stack().iter().map(stack_id).collect() };
    push(ui.ctx(), c);
}

/// A `Ui`'s unique id, as its stack holds it (`ui.unique_id()`; egui 0.37 renamed the field).
#[cfg(feature = "egui-0-37")]
fn stack_id(s: &egui::UiStack) -> Id {
    s.unique_id
}

#[cfg(not(feature = "egui-0-37"))]
fn stack_id(s: &egui::UiStack) -> Id {
    s.id
}

fn reveal_key() -> Id {
    Id::NULL.with("gear_ui::controls::reveal")
}

/// What the guide wants on screen, until said otherwise (None: nothing): its id (a tagged
/// control: none for egui's own widgets) and where it was last frame. While it is scrolled out of
/// view, the scroll area holding it brings it back ([`ScrollReveal`], and a tagged control as it
/// is drawn), whatever the panel, a window, a table scrolled sideways, a list inside a tab.
pub fn reveal(ctx: &Context, target: Option<(Option<String>, Rect)>) {
    ctx.data_mut(|d| d.insert_temp(reveal_key(), target));
}

fn revealed(ctx: &Context) -> Option<(Option<String>, Rect)> {
    ctx.data(|d| d.get_temp::<Option<(Option<String>, Rect)>>(reveal_key())).flatten()
}

fn revealing(ctx: &Context, id: &str) -> bool {
    revealed(ctx).is_some_and(|(r, _)| r.as_deref() == Some(id))
}

/// At the end of a scroll area's content: the guide's target, when it lies in that content and
/// out of its view, scrolled to (the innermost area first; one around it next).
pub fn reveal_here(ui: &Ui) {
    let Some((id, r)) = revealed(ui.ctx()) else { return };
    // (A tagged control: only an area it was drawn in. A pane stacked above or below, a
    // dropdown's list or a floating window, another viewport's coordinates, holds its last rect
    // too, and would scroll with it.)
    if let Some(id) = id
        && !drawn_inside(ui.ctx(), &id, ui.unique_id())
    {
        return;
    }
    if ui.min_rect().expand(1.0).contains_rect(r) && !ui.clip_rect().contains(r.center()) {
        ui.scroll_to_rect(r, Some(egui::Align::Center));
    }
}

/// Whether the control `id` was drawn this pass inside the `Ui` whose id is `area` (its content,
/// before this).
fn drawn_inside(ctx: &Context, id: &str, area: Id) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let f = d.get_temp_mut_or_default::<Frame>(frame_key());
        f.pass == pass && f.controls.iter().any(|c| c.id == id && c.stack.contains(&area))
    })
}

/// A scroll area that brings the guide's target into view ([`reveal_here`]).
pub trait ScrollReveal {
    fn show_revealing<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R>;
}

impl ScrollReveal for egui::ScrollArea {
    fn show_revealing<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
        self.show(ui, |ui| {
            let r = add(ui);
            reveal_here(ui);
            r
        })
    }
}

/// A control of this pass (a frame laid out again, egui's discard: the last pass's alone).
fn push(ctx: &Context, c: Control) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let f = d.get_temp_mut_or_default::<Frame>(frame_key());
        if f.pass != pass {
            (f.pass, f.controls) = (pass, Vec::new());
        }
        f.controls.push(c);
    });
}

#[derive(Clone, Default)]
struct Frame {
    on: bool,
    /// Every section drawn open (the catalogue's pass: their rows seen).
    all_open: bool,
    pass: u64,
    controls: Vec<Control>,
}

/// Before a frame: tag this frame's controls (or not: nothing asks); every section open
/// (`all_open`: the pass that writes the catalogue).
pub fn begin(ctx: &Context, on: bool, all_open: bool) {
    ctx.data_mut(|d| {
        *d.get_temp_mut_or_default::<Frame>(frame_key()) = Frame { on, all_open, pass: 0, controls: Vec::new() };
        d.get_temp_mut_or_default::<Vec<String>>(scope_key()).clear();
    });
}

/// Sections drawn open whatever their state (the app's section helper asks).
pub fn all_open(ctx: &Context) -> bool {
    flags(ctx).1
}

fn wanted(ctx: &Context) -> bool {
    flags(ctx).0
}

/// The frame's `on` and `all_open`, read in place: `get_temp` clones what it reads, and the
/// frame holds every control tagged so far (each tag cloned all those before it: 4 to 5 ms a
/// frame over Gear Render's light mixer).
fn flags(ctx: &Context) -> (bool, bool) {
    ctx.data_mut(|d| {
        let f = d.get_temp_mut_or_default::<Frame>(frame_key());
        (f.on, f.all_open)
    })
}

/// After a frame: the controls it tagged (a second one of an id, two rows of one label in a
/// section: `id~2`).
pub fn take(ctx: &Context) -> Vec<Control> {
    let mut controls = ctx.data_mut(|d| std::mem::take(&mut d.get_temp_mut_or_default::<Frame>(frame_key()).controls));
    let mut seen: std::collections::HashMap<String, u32> = Default::default();
    for c in &mut controls {
        let n = seen.entry(c.id.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            c.id = format!("{}~{n}", c.id);
        }
    }
    controls
}

/// Every id known: the catalogue's and those seen this session, each with its kind and label.
#[derive(Clone, Debug, Default)]
pub struct Known(pub BTreeMap<String, (String, String)>);

impl Known {
    /// None known.
    pub fn new() -> Known {
        Known::default()
    }

    /// The ids of a catalogue: a line each, `id`, kind and label tab separated; blank lines and
    /// those starting with `#` skipped.
    pub fn from_tsv(text: &str) -> Known {
        let mut k = Known::default();
        for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            let mut f = line.splitn(3, '\t');
            if let (Some(id), Some(kind), Some(label)) = (f.next(), f.next(), f.next()) {
                k.0.insert(id.to_string(), (kind.to_string(), label.to_string()));
            }
        }
        k
    }

    /// As a catalogue ([`Known::from_tsv`] reads it back): `header`'s lines first, each made a
    /// comment.
    pub fn to_tsv(&self, header: &str) -> String {
        let mut text: String = header.lines().map(|l| format!("# {l}\n")).collect();
        for (id, (kind, label)) in &self.0 {
            text.push_str(&format!("{id}\t{kind}\t{}\n", label.replace(['\t', '\n'], " ")));
        }
        text
    }

    pub fn has(&self, id: &str) -> bool {
        self.0.contains_key(id) || self.0.contains_key(id.split('~').next().unwrap_or(id))
    }

    pub fn label(&self, id: &str) -> Option<String> {
        self.0.get(id).map(|(_, l)| l.clone())
    }

    /// Known ids like `id`, a few: those sharing most of its leading parts (its section), then
    /// its last part.
    pub fn like(&self, id: &str) -> Vec<String> {
        let parts: Vec<&str> = id.split('.').collect();
        let last = parts.last().copied().unwrap_or(id);
        let score = |k: &str| {
            let kp: Vec<&str> = k.split('.').collect();
            let shared = parts.iter().zip(&kp).take_while(|(a, b)| a == b).count();
            let near = kp.last().is_some_and(|l| l.contains(last) || last.contains(l));
            shared * 2 + usize::from(near)
        };
        let mut all: Vec<(usize, &String)> = self.0.keys().map(|k| (score(k), k)).filter(|(s, _)| *s > 0).collect();
        all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
        all.into_iter().take(8).map(|(_, k)| k.clone()).collect()
    }

    /// The controls of a frame, known from now on.
    pub fn note(&mut self, controls: &[Control]) {
        for c in controls {
            self.0.entry(c.id.clone()).or_insert_with(|| (c.kind.to_string(), c.label.clone()));
        }
    }
}

/// The ids two catalogues differ by: gone from `was`, new in `now` (a check that the catalogue
/// is the interface's as it is now).
pub fn differ(was: &Known, now: &Known) -> (Vec<String>, Vec<String>) {
    let gone = was.0.keys().filter(|k| !now.0.contains_key(*k)).cloned().collect();
    let new = now.0.keys().filter(|k| !was.0.contains_key(*k)).cloned().collect();
    (gone, new)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use egui::{Pos2, vec2};

    pub(crate) const CONTEXTS: &[Where] = &[
        Where { context: "menu", tab: None, select: None, about: "the menu bar and its menus" },
        Where { context: "tab", tab: None, select: None, about: "the panels' tabs" },
        Where { context: "timeline", tab: None, select: None, about: "the timeline" },
        Where { context: "curves", tab: None, select: Some("something keyed"), about: "the curve editor over the timeline" },
        Where { context: "camera", tab: Some("Properties"), select: Some("a camera (Outliner ▸ Cameras)"), about: "a camera's properties" },
        Where { context: "light", tab: Some("Properties"), select: Some("a light"), about: "a light's properties" },
        Where { context: "render", tab: Some("Render"), select: None, about: "the render settings" },
    ];

    /// A map as an app gives it (Gear Render's, cut down).
    pub(crate) const MAP: Map = Map {
        contexts: CONTEXTS,
        stateful: &["render.start_server"],
        opened_by: &[("curves", "timeline.curve_editor")],
        menus: &[("File", &["New scene", "Open USD", "Save", "Save As"]), ("Create", &["Rect light", "Sun & sky"]), ("Render", &["Render", "Render settings"])],
    };

    const CATALOGUE: &str = "# The controls: id, kind, label.\n\ncamera.lighting\tsection\tLighting\ncamera.lighting.lighting\trow\tLighting\nmenu.file\tmenu\tFile\nmenu.file.save\tmenu item\tSave\ntab.render\ttab\tRender\nlight.light.intensity\trow\tIntensity\n";

    #[test]
    fn names_make_ids() {
        assert_eq!(slug("Open USD…"), "open_usd");
        assert_eq!(slug("Sun & sky"), "sun_sky");
        assert_eq!(slug("\u{e256}   Save As…    Ctrl+Shift+S"), "save_as");
        assert_eq!(short("Close the assistant"), "Close the assistant");
        assert_eq!(short("Frame the selection (F)"), "Frame the selection");
        assert_eq!(short("Render with the current render settings and more words"), "Render with the current render");
        assert!(is_id("camera.lighting.lighting") && is_id("tab.render") && is_id("light.light.intensity~2"));
        assert!(!is_id("Save As…") && !is_id("Open USD") && !is_id("f/2.8 lens"));
    }

    /// The catalogue read, checked against the map, written and read back the same; what is
    /// like an id not known.
    #[test]
    fn a_catalogue_knows_its_contexts() {
        let k = Known::from_tsv(CATALOGUE);
        assert_eq!(k.0.len(), 6);
        assert!(MAP.check(&k).is_empty(), "{:?}", MAP.check(&k));
        for id in ["camera.lighting.lighting", "menu.file.save", "tab.render", "light.light.intensity~2"] {
            assert!(k.has(id), "{id} not in the catalogue");
        }
        assert!(!k.has("render.caustics"));
        assert_eq!(k.label("menu.file.save").as_deref(), Some("Save"));
        assert!(k.like("camera.lighting.light").contains(&"camera.lighting.lighting".to_string()));
        let back = Known::from_tsv(&k.to_tsv("The controls.\nMade by a pass."));
        assert_eq!(back.0, k.0);
        let mut wrong = k.clone();
        wrong.0.insert("stage.thing".into(), ("row".into(), "Thing".into()));
        wrong.0.insert("Not An Id".into(), ("row".into(), "x".into()));
        assert_eq!(MAP.check(&wrong).len(), 3, "{:?}", MAP.check(&wrong));
        assert_eq!(differ(&k, &wrong), (vec![], vec!["Not An Id".to_string(), "stage.thing".to_string()]));
        assert_eq!(MAP.opener_of("curves"), Some("timeline.curve_editor"));
        assert_eq!(MAP.context_of("camera.lens.focal").map(|w| w.tab), Some(Some("Properties")));
        assert!(MAP.is_stateful("render.start_server") && !MAP.is_stateful("tab.render"));
        assert_eq!(MAP.menu_of("Open USD…"), Some("File"));
    }

    /// A frame of a context, `draw` drawn in a panel.
    fn frame(ctx: &Context, on: bool, draw: impl FnMut(&mut Ui)) -> Vec<Control> {
        let mut draw = draw;
        begin(ctx, on, false);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), ..Default::default() };
        ctx.run_ui(input, |root| {
            egui::CentralPanel::default().show(root, |ui| draw(ui));
        })
        .drop_without_applying_deltas();
        take(ctx)
    }

    /// Controls tagged where they are drawn: their ids from the scope's parts, a second of one
    /// id numbered, none while nothing asks; one in a scroll area scrolled away not visible.
    #[test]
    fn tags_name_controls_by_where_they_are() {
        let ctx = Context::default();
        let draw = |ui: &mut Ui| {
            root(ui, "Camera");
            scope(ui, "Lighting", |ui| {
                let r = ui.button("Lighting");
                tag(ui, &r, "Lighting", "Lighting", "row");
                tag(ui, &r, "Lighting", "Lighting", "row");
                assert_eq!(id_here(ui.ctx(), "Open USD…"), "camera.lighting.open_usd");
            });
            let r = ui.button("Save");
            tag_response(&r, "menu.file.Save As…", "Save As…", "menu item");
            egui::ScrollArea::vertical().max_height(40.0).show_revealing(ui, |ui| {
                for k in 0..20 {
                    let r = ui.button(format!("Row {k}"));
                    tag(ui, &r, &format!("Row {k}"), &format!("Row {k}"), "button");
                }
            });
        };
        let got = frame(&ctx, true, draw);
        let ids: Vec<&str> = got.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(&ids[..3], ["camera.lighting.lighting", "camera.lighting.lighting~2", "camera.menu_file_save_as"]);
        assert!(got.iter().find(|c| c.id == "camera.row_0").is_some_and(|c| c.visible && !c.stack.is_empty()));
        assert!(got.iter().find(|c| c.id == "camera.row_19").is_some_and(|c| !c.visible));
        assert!(frame(&ctx, false, draw).is_empty());
    }

    /// The guide's target scrolled away is scrolled to by the area holding it: a tagged one as
    /// it is drawn, one of egui's widgets (no id) by its rect, at the end of the area.
    #[test]
    fn a_target_scrolled_away_is_brought_into_view() {
        let list = |ui: &mut Ui| {
            root(ui, "List");
            egui::ScrollArea::vertical().max_height(60.0).show_revealing(ui, |ui| {
                for k in 0..40 {
                    let r = ui.button(format!("Row {k}"));
                    tag(ui, &r, &format!("Row {k}"), &format!("Row {k}"), "button");
                }
            });
        };
        let row = |controls: &[Control]| controls.iter().find(|c| c.id == "list.row_30").cloned().unwrap();
        for by_rect in [false, true] {
            let ctx = Context::default();
            frame(&ctx, true, list);
            let mut at = row(&frame(&ctx, true, list));
            assert!(!at.visible);
            // (As a guide asks: each frame, where it was the frame before.)
            for _ in 0..30 {
                reveal(&ctx, Some((if by_rect { None } else { Some(at.id.clone()) }, at.rect)));
                at = row(&frame(&ctx, true, list));
            }
            assert!(at.visible, "by its rect: {by_rect}");
            // Said no more: left where it is.
            reveal(&ctx, None);
            assert!(row(&frame(&ctx, true, list)).visible);
        }
    }
}
