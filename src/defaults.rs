//! Double-click: back to the default. A slider, a number and a colour made here with their
//! default ([`Slider`], [`DragValue`], [`color_button`], or the app's own swatch through
//! [`asked`]): a double-click on it (its track, its value box, its number) puts that back as a
//! hand edit would (the control `changed`, so the same undo step as any edit), and its tooltip's
//! last line says so. In a property row, a double-click on the row's name ([`named`],
//! [`name_label`]) puts back everything the row edits, its ticks and choices too ([`checkbox`],
//! [`by_name`]: never on the tick or the list themselves, which a click already changes).
//!
//! The default is what a new thing of that kind has: read from the `Default`, the constant or
//! the declaration that says it, never written again at the control. A number with none (a
//! place, a frame, a seed kept by hand) is made `without_default`, and the app's test lists it
//! ([`audit`] reads the app's sources and checks that list).
//!
//! A double-click is egui's: two clicks at the same place, none of them a drag. A property row
//! in a narrow panel tells its controls through [`narrow`]: a slider there with no room for its
//! track is its value alone. From Gear Render's `defaults.rs`.

use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::rc::Rc;

use egui::emath::Numeric;
use egui::response::Flags;
use egui::{Context, Response, SliderClamping, Ui, Widget};

use crate::words::{t, tf};

/// The row being drawn, as its name's double-click sees it.
struct Row {
    /// Its name was double-clicked: what it edits goes back to its default.
    reset: bool,
    /// The pointer is on its name: what its tooltip says is wanted.
    wanted: bool,
    /// Its controls' defaults, as they show them.
    shown: Vec<String>,
    /// The sentence its name's tooltip puts them in.
    line: Line,
    /// The line each control's tooltip ends with, added once the row is drawn (after what the
    /// control says of itself).
    lines: Vec<(Response, String)>,
}

thread_local! {
    static ROW: RefCell<Option<Row>> = const { RefCell::new(None) };
}

/// A tooltip's sentence for a default, as it reads.
type Line = fn(&str) -> String;

/// The tooltip's line of a control whose default reads `shown`.
pub fn line(shown: &str) -> String {
    tf!("Double-click: back to the default ({})", shown)
}

/// `r` double-clicked (a third click of the same run counts too: it would open the number's
/// text again).
fn twice(r: &Response) -> bool {
    r.enabled() && (r.double_clicked() || r.triple_clicked())
}

/// What `add` draws is named by `name` (a row's label, sensing clicks: [`name_label`]): a
/// double-click on it puts back the defaults of the controls in it, and its tooltip says which
/// they are.
pub fn named<R>(ui: &mut Ui, name: &Response, add: impl FnOnce(&mut Ui) -> R) -> R {
    row(ui, Some(name), add)
}

/// A window's frame (`add` draws it): the tooltips of what is not in a row end with their
/// default too, after what the controls say of themselves.
pub fn window<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    row(ui, None, add)
}

fn row<R>(ui: &mut Ui, name: Option<&Response>, add: impl FnOnce(&mut Ui) -> R) -> R {
    /// The row this one is drawn in, given back even if `add` unwinds.
    struct Outer(Option<Row>);
    impl Drop for Outer {
        fn drop(&mut self) {
            ROW.set(self.0.take());
        }
    }
    let row = Row { reset: name.is_some_and(twice), wanted: name.is_some_and(Response::contains_pointer), shown: Vec::new(), line, lines: Vec::new() };
    let outer = Outer(ROW.replace(Some(row)));
    let out = add(ui);
    let row = ROW.take();
    drop(outer);
    if let Some(row) = row {
        for (r, line) in row.lines {
            r.on_hover_text(line);
        }
        if let Some(name) = name.filter(|_| !row.shown.is_empty()) {
            // (The same for each, three zeros: said once.)
            let mut shown = row.shown;
            if shown.iter().all(|s| *s == shown[0]) {
                shown.truncate(1);
            }
            name.clone().on_hover_text((row.line)(&shown.join(", ")));
        }
    }
    out
}

/// A row's name drawn as plain text, for [`named`]: it senses clicks, and is neither
/// selectable (a double-click would select it) nor a stop of the Tab key.
pub fn name_label(text: impl Into<egui::WidgetText>) -> egui::Label {
    egui::Label::new(text).selectable(false).sense(egui::Sense::CLICK)
}

/// Whether the row being drawn had its name double-clicked.
fn row_reset(ui: &Ui) -> bool {
    ui.is_enabled() && ROW.with_borrow(|r| r.as_ref().is_some_and(|r| r.reset))
}

/// `shown`, a default as its control shows it, for the tooltip of the row's name, and of the
/// control itself (`r`), in the sentences `lines` make (the name's, the control's).
fn say(ui: &Ui, r: Option<&Response>, (of_name, line): (Line, Line), shown: impl FnOnce() -> String) {
    let on_name = ROW.with_borrow(|r| r.as_ref().is_some_and(|r| r.wanted));
    let on_control = r.filter(|r| r.enabled() && r.contains_pointer());
    if !ui.is_enabled() || (!on_name && on_control.is_none()) {
        return;
    }
    let shown = shown();
    let alone = ROW.with_borrow_mut(|row| match row {
        Some(row) => {
            if let Some(r) = on_control {
                row.lines.push((r.clone(), line(&shown)));
            }
            if on_name {
                row.shown.push(shown.clone());
                row.line = of_name;
            }
            false
        }
        None => true,
    });
    if alone && let Some(r) = on_control {
        r.clone().on_hover_text(line(&shown));
    }
}

/// Where a control put back keeps the frame it was.
fn put_back_id(id: egui::Id) -> egui::Id {
    id.with("put back")
}

/// Control `r` (a number whose default the caller puts back itself: a node's parameter left
/// unset; a swatch) is to go back to its default, which it shows as `shown`: double-clicked, or
/// its row's name was. Its text field is closed, what was typed in it dropped.
pub fn asked(ui: &Ui, r: &Response, shown: impl FnOnce() -> String) -> bool {
    asked_as(ui, r, (line, line), shown)
}

/// [`asked`] of a number that cannot go back alone (one of a transform's), its tooltip says so:
/// it takes its row (`shown`) back, or with `both`, its turn and its size, whichever it is of
/// (its row's name too then).
pub fn asked_together(ui: &Ui, r: &Response, both: bool, shown: impl FnOnce() -> String) -> bool {
    let three: Line = |shown| tf!("Double-click: the three back to ({}); one alone cannot go back exactly here", shown);
    let turn_and_size: Line = |shown| tf!("Double-click: turn and size back together ({}); one of them alone cannot go back exactly here", shown);
    asked_as(ui, r, if both { (turn_and_size, turn_and_size) } else { (line, three) }, shown)
}

fn asked_as(ui: &Ui, r: &Response, lines: (Line, Line), shown: impl FnOnce() -> String) -> bool {
    say(ui, Some(r), lines, shown);
    let hit = (ui.is_enabled() && twice(r)) || row_reset(ui);
    if hit {
        close(ui, r);
    }
    hit
}

/// The number's text field closed: the first click of a double-click opened it.
fn close(ui: &Ui, r: &Response) {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.memory_mut(|m| m.surrender_focus(r.id));
    ui.data_mut(|d| {
        d.insert_temp(put_back_id(r.id), frame);
        d.remove::<Click>(click_id());
    });
}

/// Whether `r` was put back just now (a control whose edit does more than its reset should).
pub fn was_put_back(ui: &Ui, r: &Response) -> bool {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.data(|d| d.get_temp::<u64>(put_back_id(r.id))) == Some(frame)
}

/// Whether `r`, put back a frame or two ago, only now says its text field lost the keyboard:
/// egui then reads the text it had again, which must not be written over the default.
fn stale(ui: &Ui, r: &Response) -> bool {
    let frame = ui.ctx().cumulative_frame_nr();
    r.lost_focus() && ui.data(|d| d.get_temp::<u64>(put_back_id(r.id))).is_some_and(|at| frame.saturating_sub(at) <= 2)
}

/// Whether the row being drawn is to go back to its default, its name double-clicked; `shown`:
/// how that reads (what [`asked`] is for a control with a double-click of its own).
pub fn asked_by_name(ui: &Ui, shown: impl FnOnce() -> String) -> bool {
    say(ui, None, (line, line), shown);
    row_reset(ui)
}

/// A setting with no double-click of its own (a choice in a list, a tick) put back to `default`
/// when its row's name is double-clicked; `shown`: how it reads. Whether that changed it.
pub fn by_name<T: PartialEq>(ui: &Ui, v: &mut T, default: T, shown: impl FnOnce(&T) -> String) -> bool {
    if asked_by_name(ui, || shown(&default)) && *v != default {
        *v = default;
        return true;
    }
    false
}

/// A row's tick, put back by its name ([`by_name`]).
pub fn checkbox(ui: &mut Ui, v: &mut bool, default: bool) -> Response {
    checkbox_as(ui, v, "", default)
}

/// [`checkbox`], a word beside the tick.
pub fn checkbox_as(ui: &mut Ui, v: &mut bool, text: &str, default: bool) -> Response {
    let mut r = ui.checkbox(v, text);
    if by_name(ui, v, default, |on| on_off(*on)) {
        r.mark_changed();
    }
    r
}

/// How a tick's default reads.
pub fn on_off(on: bool) -> String {
    t(if on { "on" } else { "off" }).to_string()
}

/// egui's own colour button (its own picker), with its default (linear RGB).
pub fn color_button(ui: &mut Ui, rgb: &mut [f32; 3], default: [f32; 3]) -> Response {
    let mut r = ui.color_edit_button_rgb(rgb);
    if asked(ui, &r, || hsv_text(default)) && *rgb != default {
        *rgb = default;
        r.mark_changed();
    }
    r
}

/// A linear colour as a picker's sliders read it (hue, saturation and value of the colour as
/// displayed): how a colour's default reads.
pub fn hsv_text(rgb: [f32; 3]) -> String {
    let (h, s, v) = egui::ecolor::hsv_from_rgb(rgb.map(|c| egui::ecolor::gamma_from_linear(c.clamp(0.0, 1.0))));
    format!("H {:.0}° S {:.0}% V {:.0}%", h * 360.0, s * 100.0, v * 100.0)
}

// ------------------------------------------------- a click that may be two

/// A click on a slider's track, which moved it: the first of a double-click, perhaps.
#[derive(Clone, Copy)]
struct Click {
    /// Where, by that window's clock and by the computer's (a floating panel's window has a
    /// clock of its own).
    window: egui::ViewportId,
    time: f64,
    at: std::time::Instant,
    pos: egui::Pos2,
}

fn click_id() -> egui::Id {
    egui::Id::NULL.with("gear_ui::defaults::click")
}

/// Whether a slider's track was clicked so little ago that a second click may still put its
/// default back: the edit is not done yet, so the two clicks are one undo step (and undo gives
/// the value before them, not where the first one put it). Over as soon as another place, or a
/// key, is pressed.
pub fn may_double(ctx: &Context) -> bool {
    let Some(c) = ctx.data(|d| d.get_temp::<Click>(click_id())) else { return false };
    let (delay, dist) = ctx.options(|o| (o.input_options.max_double_click_delay, o.input_options.max_click_dist));
    let (time, pressed, key) = ctx.input(|i| (i.time, i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten(), i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))));
    let since = if c.window == ctx.viewport_id() { time - c.time } else { c.at.elapsed().as_secs_f64() };
    let left = delay - since;
    if left <= 0.0 || key || pressed.is_some_and(|p| p.distance(c.pos) > dist) {
        ctx.data_mut(|d| d.remove::<Click>(click_id()));
        return false;
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.001)));
    true
}

/// Whether the edit under way is done: no button held, no second click to come. What waits for
/// it (an undo step, a cook) waits no longer.
pub fn let_go(ctx: &Context) -> bool {
    let held = ctx.input(|i| i.pointer.any_down());
    !held && !may_double(ctx)
}

/// Whether an edit made now is the pointer's, its end ([`let_go`]) to be waited for: a button
/// held, or let go at this frame (a slider clicked says its value then too).
pub fn by_pointer(ctx: &Context) -> bool {
    ctx.input(|i| i.pointer.any_down() || i.pointer.any_released())
}

// ------------------------------------------------------------- the numbers

/// A value read and written by a control and by its reset.
type Value<'a> = Rc<RefCell<dyn FnMut(Option<f64>) -> f64 + 'a>>;

fn value<'a, Num: Numeric>(v: &'a mut Num) -> Value<'a> {
    Rc::new(RefCell::new(move |x: Option<f64>| {
        if let Some(x) = x {
            *v = Num::from_f64(x);
        }
        v.to_f64()
    }))
}

/// How a number is written, given to egui's and kept for its default.
type Formatter<'a> = Rc<dyn Fn(f64, RangeInclusive<usize>) -> String + 'a>;

/// What a slider and a number have in common.
struct Common<'a> {
    value: Value<'a>,
    default: Option<f64>,
    prefix: String,
    suffix: String,
    min_decimals: usize,
    max_decimals: Option<usize>,
    formatter: Option<Formatter<'a>>,
    /// Its range, when a value outside it is brought back in.
    clamp: Option<RangeInclusive<f64>>,
    /// A slider that brings it back in rounds it too, each frame, to the decimals it shows: its
    /// default is put back so rounded.
    rounds: bool,
}

impl<'a> Common<'a> {
    fn new<Num: Numeric>(v: &'a mut Num, default: Option<Num>) -> Self {
        Common {
            value: value(v),
            default: default.map(Numeric::to_f64),
            prefix: String::new(),
            suffix: String::new(),
            min_decimals: 0,
            max_decimals: Num::INTEGRAL.then_some(0),
            formatter: None,
            clamp: None,
            rounds: false,
        }
    }

    fn now(&self) -> f64 {
        (self.value.borrow_mut())(None)
    }

    fn set(&self, x: f64) {
        (self.value.borrow_mut())(Some(x));
    }

    /// `x` as the control writes it.
    fn text(&self, ui: &Ui, x: f64) -> String {
        // (Not given: as many as it needs, as the control shows them.)
        let decimals = self.min_decimals..=self.max_decimals.unwrap_or(6).max(self.min_decimals);
        let x = match &self.formatter {
            Some(f) => f(x, decimals),
            None => ui.style().number_formatter.format(x, decimals),
        };
        format!("{}{x}{}", self.prefix, self.suffix)
    }

    /// What the number box says now, dragged at `speed`: with the decimals egui gives it by
    /// that speed.
    fn boxed(&self, ui: &Ui, speed: f64) -> String {
        let aim = f64::from(ui.input(|i| i.aim_radius()));
        let auto = (aim / speed.abs()).log10().ceil().clamp(0.0, 15.0) as usize;
        let max = self.max_decimals.unwrap_or(auto + 2).max(self.min_decimals);
        let decimals = auto.clamp(self.min_decimals, max)..=max;
        let x = match &self.formatter {
            Some(f) => f(self.now(), decimals),
            None => ui.style().number_formatter.format(self.now(), decimals),
        };
        format!("{}{x}{}", self.prefix, self.suffix)
    }

    /// `draw`n, then put back when asked.
    fn show(self, ui: &mut Ui, draw: impl FnOnce(&mut Ui) -> Response) -> Response {
        let before = self.now();
        let mut r = draw(ui);
        if stale(ui, &r) && self.now() != before {
            self.set(before);
            r.flags.remove(Flags::CHANGED);
        }
        let Some(mut default) = self.default else { return r };
        if let Some(c) = &self.clamp {
            default = default.max(*c.start()).min(*c.end());
        }
        if self.rounds
            && let Some(n) = self.max_decimals
        {
            default = egui::emath::round_to_decimals(default, n);
        }
        if asked(ui, &r, || self.text(ui, default)) {
            self.set(default);
            r.flags.set(Flags::CHANGED, self.now() != before);
        }
        r
    }
}

/// egui's slider, with its default (double-click, on its track, its value box or its text).
#[must_use]
pub struct Slider<'a> {
    inner: egui::Slider<'a>,
    common: Common<'a>,
    range: RangeInclusive<f64>,
    /// What its value alone, in a narrow row, needs of it.
    logarithmic: bool,
    step: Option<f64>,
    clamping: SliderClamping,
    parser: Option<Parser<'a>>,
    named: bool,
}

/// How a number typed is read.
type Parser<'a> = Rc<dyn Fn(&str) -> Option<f64> + 'a>;

impl<'a> Slider<'a> {
    /// `default` None: known only when it is drawn, and there is none.
    pub fn new<Num: Numeric>(v: &'a mut Num, range: RangeInclusive<Num>, default: impl Into<Option<Num>>) -> Self {
        let common = Common::new(v, default.into());
        let range = range.start().to_f64()..=range.end().to_f64();
        let shared = common.value.clone();
        let inner = egui::Slider::from_get_set(range.clone(), move |x| (shared.borrow_mut())(x));
        let inner = if Num::INTEGRAL { inner.integer() } else { inner };
        // (egui's sliders clamp unless told otherwise.)
        Slider { inner, common: Common { clamp: Some(range.clone()), rounds: true, ..common }, range, logarithmic: false, step: None, clamping: SliderClamping::Always, parser: None, named: false }
    }

    /// One with no default: the app's list says why ([`audit`]).
    pub fn without_default<Num: Numeric>(v: &'a mut Num, range: RangeInclusive<Num>) -> Self {
        Self::new(v, range, None::<Num>)
    }

    pub fn show_value(self, on: bool) -> Self {
        Slider { inner: self.inner.show_value(on), ..self }
    }

    pub fn logarithmic(self, on: bool) -> Self {
        Slider { inner: self.inner.logarithmic(on), logarithmic: on, ..self }
    }

    /// A logarithmic one from 0: its track's first value above 0.
    pub fn smallest_positive(self, x: f64) -> Self {
        Slider { inner: self.inner.smallest_positive(x), ..self }
    }

    pub fn step_by(self, step: f64) -> Self {
        Slider { inner: self.inner.step_by(step), step: Some(step), ..self }
    }

    pub fn custom_parser(self, f: impl Fn(&str) -> Option<f64> + 'a) -> Self {
        let f: Parser<'a> = Rc::new(f);
        let own = f.clone();
        Slider { inner: self.inner.custom_parser(move |s| own(s)), parser: Some(f), ..self }
    }

    /// Its name, beside it (a double-click on it too).
    pub fn text(self, text: impl Into<egui::WidgetText>) -> Self {
        Slider { inner: self.inner.text(text), named: true, ..self }
    }

    pub fn prefix(mut self, text: impl ToString) -> Self {
        self.common.prefix = text.to_string();
        Slider { inner: self.inner.prefix(self.common.prefix.clone()), ..self }
    }

    pub fn suffix(mut self, text: impl ToString) -> Self {
        self.common.suffix = text.to_string();
        Slider { inner: self.inner.suffix(self.common.suffix.clone()), ..self }
    }

    pub fn clamping(mut self, clamping: SliderClamping) -> Self {
        self.common.rounds = clamping == SliderClamping::Always;
        self.common.clamp = self.common.rounds.then(|| self.range.clone());
        Slider { inner: self.inner.clamping(clamping), clamping, ..self }
    }

    pub fn max_decimals(mut self, n: usize) -> Self {
        self.common.max_decimals = Some(n);
        Slider { inner: self.inner.max_decimals(n), ..self }
    }

    pub fn fixed_decimals(mut self, n: usize) -> Self {
        (self.common.min_decimals, self.common.max_decimals) = (n, Some(n));
        Slider { inner: self.inner.fixed_decimals(n), ..self }
    }

    pub fn custom_formatter(mut self, f: impl Fn(f64, RangeInclusive<usize>) -> String + 'a) -> Self {
        let f: Formatter<'a> = Rc::new(f);
        self.common.formatter = Some(f.clone());
        Slider { inner: self.inner.custom_formatter(move |x, d| f(x, d)), ..self }
    }
}

impl Slider<'_> {
    /// Its value alone, to drag and to type, as its box beside the track: a row too narrow for
    /// a track.
    fn value_only(self, ui: &mut Ui) -> Response {
        let Slider { common, range, logarithmic, step, clamping, parser, .. } = self;
        let now = common.now();
        let span = (range.end() - range.start()).abs();
        let speed = match (logarithmic, step) {
            (true, _) => (now.abs() * 0.01).max(span * 1e-6),
            (false, Some(s)) if s > 0.0 => s.max(span / 100.0),
            _ => span / 100.0,
        };
        let shared = common.value.clone();
        let mut d = egui::DragValue::from_get_set(move |x| (shared.borrow_mut())(x)).speed(speed).prefix(common.prefix.clone()).suffix(common.suffix.clone()).min_decimals(common.min_decimals).max_decimals_opt(common.max_decimals);
        d = match clamping {
            SliderClamping::Never => d,
            c => d.range(range).clamp_existing_to_range(c == SliderClamping::Always),
        };
        if let Some(f) = common.formatter.clone() {
            d = d.custom_formatter(move |x, n| f(x, n));
        }
        if let Some(p) = parser {
            d = d.custom_parser(move |s| p(s));
        }
        let text = common.boxed(ui, speed);
        narrow::number(ui, &text, |ui| common.show(ui, |ui| ui.add(d)))
    }
}

impl Widget for Slider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        if narrow::no_track() && !self.named {
            return self.value_only(ui);
        }
        let Slider { inner, common, .. } = self;
        let r = common.show(ui, |ui| {
            let mut r = ui.add(inner);
            // (egui's track senses drags alone: a click anywhere on the slider, its text too, is
            // one on it.)
            if r.contains_pointer() && ui.input(|i| i.pointer.primary_clicked()) {
                r.flags.insert(Flags::CLICKED);
            }
            r
        });
        // (Clicked once: see `may_double`.)
        if r.clicked()
            && !twice(&r)
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            let (window, time) = (ui.ctx().viewport_id(), ui.input(|i| i.time));
            ui.data_mut(|d| d.insert_temp(click_id(), Click { window, time, at: std::time::Instant::now(), pos }));
        }
        r
    }
}

/// egui's number to drag or type, with its default (double-click).
#[must_use]
pub struct DragValue<'a> {
    inner: egui::DragValue<'a>,
    common: Common<'a>,
    speed: f64,
}

impl<'a> DragValue<'a> {
    /// `default` None: known only when it is drawn, and there is none.
    pub fn new<Num: Numeric>(v: &'a mut Num, default: impl Into<Option<Num>>) -> Self {
        let common = Common::new(v, default.into());
        let shared = common.value.clone();
        let mut inner = egui::DragValue::from_get_set(move |x| (shared.borrow_mut())(x));
        if Num::INTEGRAL {
            // (As egui's own does.)
            inner = inner.max_decimals(0).range(Num::MIN..=Num::MAX).speed(0.25);
        }
        DragValue { inner, common, speed: if Num::INTEGRAL { 0.25 } else { 1.0 } }
    }

    /// One with no default: the app's list says why ([`audit`]).
    pub fn without_default<Num: Numeric>(v: &'a mut Num) -> Self {
        Self::new(v, None::<Num>)
    }

    pub fn speed(self, speed: impl Into<f64>) -> Self {
        let speed = speed.into();
        DragValue { inner: self.inner.speed(speed), speed, ..self }
    }

    pub fn range<Num: Numeric>(mut self, range: RangeInclusive<Num>) -> Self {
        self.common.clamp = Some(range.start().to_f64()..=range.end().to_f64());
        DragValue { inner: self.inner.range(range), ..self }
    }

    pub fn prefix(mut self, text: impl ToString) -> Self {
        self.common.prefix = text.to_string();
        DragValue { inner: self.inner.prefix(self.common.prefix.clone()), ..self }
    }

    pub fn suffix(mut self, text: impl ToString) -> Self {
        self.common.suffix = text.to_string();
        DragValue { inner: self.inner.suffix(self.common.suffix.clone()), ..self }
    }

    pub fn max_decimals(mut self, n: usize) -> Self {
        self.common.max_decimals = Some(n);
        DragValue { inner: self.inner.max_decimals(n), ..self }
    }

    pub fn update_while_editing(self, on: bool) -> Self {
        DragValue { inner: self.inner.update_while_editing(on), ..self }
    }

    pub fn custom_formatter(mut self, f: impl Fn(f64, RangeInclusive<usize>) -> String + 'a) -> Self {
        let f: Formatter<'a> = Rc::new(f);
        self.common.formatter = Some(f.clone());
        DragValue { inner: self.inner.custom_formatter(move |x, d| f(x, d)), ..self }
    }

    pub fn custom_parser(self, f: impl Fn(&str) -> Option<f64> + 'a) -> Self {
        DragValue { inner: self.inner.custom_parser(f), ..self }
    }
}

impl Widget for DragValue<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let DragValue { inner, common, speed } = self;
        if narrow::in_row() {
            let text = common.boxed(ui, speed);
            return narrow::number(ui, &text, |ui| common.show(ui, |ui| ui.add(inner)));
        }
        common.show(ui, |ui| ui.add(inner))
    }
}

pub mod narrow {
    //! A property row in a narrow panel, as its controls see it: whether a slider has room for
    //! its track (none: its value alone, dragged and typed), and the editor's width; a number
    //! made to fit its place there. The app's row says so while it draws its editor
    //! ([`Row::enter`]); at a panel's usual widths it says nothing and a row is drawn as always.
    //! From Gear Render's `narrow.rs`.

    use std::cell::Cell;

    use egui::{TextStyle, Ui};

    thread_local! {
        /// The row being drawn is a narrow one: whether its sliders have a track, its editor's
        /// width.
        static ROW: Cell<Option<(bool, f32)>> = const { Cell::new(None) };
    }

    /// A narrow row's editor being drawn, while alive (`None`: a usual one's).
    #[must_use]
    pub struct Row(Option<(bool, f32)>);

    impl Row {
        /// `track_and_width`: whether a slider has room for its track, and the editor's width.
        pub fn enter(track_and_width: Option<(bool, f32)>) -> Row {
            Row(ROW.replace(track_and_width))
        }
    }

    impl Drop for Row {
        fn drop(&mut self) {
            ROW.set(self.0);
        }
    }

    /// The narrow row being drawn: whether its sliders have a track, its editor's width.
    pub fn current() -> Option<(bool, f32)> {
        ROW.get()
    }

    /// In a narrow row.
    pub fn in_row() -> bool {
        ROW.get().is_some()
    }

    /// In a narrow row with no room for a slider's track: its value alone.
    pub fn no_track() -> bool {
        ROW.get().is_some_and(|(track, _)| !track)
    }

    /// `width`, or what a narrow row has of it.
    pub fn at_most(width: f32) -> f32 {
        ROW.get().map_or(width, |(_, w)| width.min(w))
    }

    /// Numbers drawn while this lives fit their places (three on a line), in a row of any
    /// width.
    pub fn fitted() -> Row {
        Row(ROW.replace(Some(ROW.get().unwrap_or((true, f32::INFINITY)))))
    }

    /// A number written `text` made to fit its place in a narrow row: the margins beside it
    /// first, then its size.
    pub fn fit_number(ui: &mut Ui, text: &str) {
        const LEAST: f32 = 2.0;
        let room = ui.available_width();
        ui.spacing_mut().interact_size.x = ui.spacing().interact_size.x.min(room);
        let style = ui.style().drag_value_text_style.clone();
        let font = style.resolve(ui.style());
        let wide = ui.painter().layout_no_wrap(text.to_string(), font, egui::Color32::WHITE).size().x + 2.0;
        let pad = ui.spacing().button_padding.x;
        if wide + 2.0 * pad <= room {
            return;
        }
        ui.spacing_mut().button_padding.x = ((room - wide) * 0.5).clamp(LEAST, pad);
        let k = ((room - 2.0 * LEAST) / wide).min(1.0);
        if let Some(f) = ui.style_mut().text_styles.get_mut(&style) {
            f.size = (f.size * k).max(7.0);
        }
    }

    /// `add` draws a number written `text`, fitted ([`fit_number`]) in a style of its own: the
    /// row's other texts keep theirs.
    pub fn number<R>(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
        ui.scope(|ui| {
            let style = TextStyle::Name("narrow number".into());
            let font = ui.style().drag_value_text_style.clone().resolve(ui.style());
            ui.style_mut().text_styles.insert(style.clone(), font);
            ui.style_mut().drag_value_text_style = style;
            fit_number(ui, text);
            add(ui)
        })
        .inner
    }
}

pub mod audit {
    //! For an app's test: every control made without a default, and every list or tick of a row
    //! its name does not put back, is in a list that says why. The app's sources are read (each
    //! file up to its test module), the places a mark is written found ([`sites`]), and checked
    //! against the app's list ([`counted`], [`listed`]): one added elsewhere, or another of
    //! those listed, fails the test; give it its default, or say in the list why it has none.
    //!
    //! ```no_run
    //! use gear_ui::defaults::audit;
    //! // (In the app's test: the file, what follows the mark, how many, why.)
    //! const NONE: &[(&str, &str, usize, &str)] = &[("timeline.rs", "&mut f)", 1, "the frame shown")];
    //! let src = audit::read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &["defaults.rs"]);
    //! let mut wrong = audit::raw(&src);
    //! wrong.extend(audit::counted(&audit::sites(&src, "without_default("), NONE));
    //! assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    //! ```

    use std::path::Path;

    /// A source file: its path under the folder read (`/` between parts), and its text up to
    /// its test module.
    #[derive(Clone, Debug)]
    pub struct Source {
        pub name: String,
        pub text: String,
    }

    impl Source {
        /// The line of the byte `k`, from 1.
        pub fn line_of(&self, k: usize) -> usize {
            self.text[..k].matches('\n').count() + 1
        }
    }

    /// The `.rs` files under `dir`, in order, but those named in `skip` (paths under `dir`),
    /// each up to its test module (`#[cfg(test)]` then `mod`).
    pub fn read(dir: &Path, skip: &[&str]) -> Vec<Source> {
        fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        walk(dir, &mut files);
        files.sort();
        let mut out = Vec::new();
        for p in files {
            let name = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if skip.contains(&name.as_str()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            let text = text.replace("\r\n", "\n");
            let text = text.split("\n#[cfg(test)]\nmod ").next().unwrap_or_default().to_string();
            out.push(Source { name, text });
        }
        out
    }

    /// A place a mark is written: its file, its line, and the text after the mark.
    #[derive(Clone, Debug)]
    pub struct Site {
        pub file: String,
        pub line: usize,
        pub rest: String,
    }

    impl Site {
        fn first_line(&self) -> &str {
            self.rest.lines().next().unwrap_or("")
        }
    }

    /// Every place `mark` is written in `sources`, but where it is defined (`fn ` before it).
    pub fn sites(sources: &[Source], mark: &str) -> Vec<Site> {
        let mut out = Vec::new();
        for s in sources {
            for (k, m) in s.text.match_indices(mark) {
                if s.text[..k].ends_with("fn ") {
                    continue;
                }
                out.push(Site { file: s.name.clone(), line: s.line_of(k), rest: s.text[k + m.len()..].to_string() });
            }
        }
        out
    }

    /// egui's own slider and number made directly, which have no default: one line each.
    pub fn raw(sources: &[Source]) -> Vec<String> {
        let mut wrong = Vec::new();
        for raw in ["egui::Slider::", "egui::DragValue::", "widgets::Slider", "widgets::DragValue"] {
            for s in sites(sources, raw) {
                wrong.push(format!("{}:{}: {raw}: use gear_ui::defaults', with its default", s.file, s.line));
            }
        }
        wrong
    }

    /// `sites` against `list` (file, what follows the mark, how many, why): one line each for a
    /// site the list does not have, and for an entry that does not have as many as it says.
    pub fn counted(sites: &[Site], list: &[(&str, &str, usize, &str)]) -> Vec<String> {
        let mut wrong = Vec::new();
        let mut found = vec![0usize; list.len()];
        for s in sites {
            match list.iter().position(|(f, what, ..)| *f == s.file && s.rest.starts_with(what)) {
                Some(k) => found[k] += 1,
                None => wrong.push(format!("{}:{}: not in the list: {}", s.file, s.line, s.first_line())),
            }
        }
        for ((f, what, n, _), got) in list.iter().zip(found) {
            if got != *n {
                wrong.push(format!("{f}: {got} made of `{what}`, {n} in the list"));
            }
        }
        wrong
    }

    /// `sites` against `list` (file, what follows the mark, why), each entry there at least
    /// once: one line each for a site the list does not have, and an entry that is not there.
    pub fn listed(sites: &[Site], list: &[(&str, &str, &str)]) -> Vec<String> {
        let mut wrong = Vec::new();
        let mut seen = vec![false; list.len()];
        for s in sites {
            match list.iter().position(|(f, what, _)| *f == s.file && s.rest.starts_with(what)) {
                Some(k) => seen[k] = true,
                None => wrong.push(format!("{}:{}: not in the list: {}", s.file, s.line, s.first_line())),
            }
        }
        for ((f, what, _), seen) in list.iter().zip(seen) {
            if !seen {
                wrong.push(format!("{f}: {what} is in the list and is not there"));
            }
        }
        wrong
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, PointerButton, Pos2, Rect, pos2, vec2};

    use super::*;

    /// A window of one panel, driven by hand: its clock, what is drawn in it.
    struct Window {
        ctx: Context,
        time: f64,
        texts: Vec<String>,
    }

    impl Window {
        fn new() -> Self {
            let ctx = Context::default();
            #[cfg(feature = "fonts")]
            crate::theme::install_fonts(&ctx);
            crate::theme::apply(&ctx, &crate::theme::resolve(&crate::theme::UiPrefs::DEFAULT, crate::theme::Accent::solid([0x26, 0xb5, 0xa5])));
            Window { ctx, time: 10.0, texts: Vec::new() }
        }

        /// A frame, `dt` seconds after the last.
        fn frame<R>(&mut self, dt: f64, events: Vec<Event>, mut draw: impl FnMut(&mut Ui) -> R) -> R {
            self.time += dt;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 300.0))), time: Some(self.time), events, ..Default::default() };
            let mut got = None;
            let mut out = self.ctx.run_ui(input, |root| {
                egui::CentralPanel::default().show(root, |ui| got = Some(draw(ui)));
            });
            out.textures_delta.clear();
            self.texts = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect();
            got.unwrap()
        }

        /// The widgets that can be dragged, left to right (a slider's track, its value box, a
        /// number).
        fn handles(&self) -> Vec<Rect> {
            let mut w: Vec<Rect> = self.ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).filter(|w| w.sense.senses_drag() && w.sense.is_focusable() && w.rect.height() < 60.0).map(|w| w.rect).collect());
            w.sort_by(|a, b| a.left().total_cmp(&b.left()));
            w
        }
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    /// `n` clicks at `at`, a frame for each press and release, then frames for what the fields
    /// do once left: each frame's answer.
    fn clicks<R>(w: &mut Window, at: Pos2, n: usize, mut draw: impl FnMut(&mut Ui) -> R) -> Vec<R> {
        let mut got = vec![w.frame(0.02, vec![Event::PointerMoved(at)], &mut draw)];
        for _ in 0..n {
            got.push(w.frame(0.03, vec![button(at, true)], &mut draw));
            got.push(w.frame(0.03, vec![button(at, false)], &mut draw));
        }
        for _ in 0..4 {
            got.push(w.frame(0.03, vec![], &mut draw));
        }
        got
    }

    /// A property row as an app draws one: its name, then its editor named by it; whether the
    /// editor changed, and the name's rect.
    fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> bool) -> (bool, Rect) {
        let name = ui.add(name_label(label));
        let changed = ui.horizontal(|ui| named(ui, &name, add)).inner;
        ui.end_row();
        (changed, name.rect)
    }

    /// Three numbers, each with its default (a transform's row).
    fn three(ui: &mut Ui, v: &mut [f32; 3], d: [f32; 3]) -> bool {
        let mut c = false;
        for (x, d) in v.iter_mut().zip(d) {
            c |= ui.add(DragValue::new(x, d).speed(0.1)).changed();
        }
        c
    }

    /// A slider double-clicked on its track: its default, `changed` said at that frame alone,
    /// and nothing after.
    #[test]
    fn a_sliders_track() {
        let mut w = Window::new();
        let (mut v, d) = (2.0f32, 5.0f32);
        w.frame(0.02, vec![], |ui| ui.add(Slider::new(&mut v, 0.0..=10.0, d)));
        let rail = w.handles()[0];
        let got = clicks(&mut w, pos2(rail.left() + rail.width() * 0.8, rail.center().y), 2, |ui| {
            let r = ui.add(Slider::new(&mut v, 0.0..=10.0, d));
            (r.changed(), v)
        });
        // (The first click moves it there, the second puts it back.)
        assert!(got[1].0 && got[1].1 > 7.0, "{got:?}");
        assert_eq!(got[4], (true, d), "{got:?}");
        assert!(got[5..].iter().all(|g| *g == (false, d)), "{got:?}");
    }

    /// One that rounds its value each frame: its default so rounded, once. Its text clicked
    /// twice too.
    #[test]
    fn a_slider_that_rounds_and_its_text() {
        let mut w = Window::new();
        let mut v = 2.0f32;
        let mut draw = |ui: &mut Ui| {
            let r = ui.add(Slider::new(&mut v, 0.0..=10.0, 0.551f32).max_decimals(2).text("Diffusion"));
            (r.changed(), v, r.rect)
        };
        w.frame(0.02, vec![], &mut draw);
        let (.., whole) = w.frame(0.02, vec![], &mut draw);
        let got = clicks(&mut w, pos2(whole.right() - 8.0, whole.center().y), 2, &mut draw);
        assert_eq!((got[4].0, got[4].1), (true, 0.55), "{got:?}");
        assert!(got[..4].iter().chain(&got[5..]).all(|g| !g.0), "{got:?}");
    }

    /// On its value box: the first click opens the box's text, the second lands in it: the
    /// default, the text closed, what it had never written.
    #[test]
    fn a_sliders_value_box() {
        let mut w = Window::new();
        // (More decimals than it shows: its text read back would round it.)
        let (mut v, d) = (2.0f32, 0.123_456_7f32);
        w.frame(0.02, vec![], |ui| ui.add(Slider::new(&mut v, 0.0..=10.0, d).clamping(SliderClamping::Edits).max_decimals(2)));
        let at = w.handles()[1].center();
        let mut draw = |ui: &mut Ui| {
            let r = ui.add(Slider::new(&mut v, 0.0..=10.0, d).clamping(SliderClamping::Edits).max_decimals(2));
            (r.changed(), v)
        };
        let got = clicks(&mut w, at, 1, &mut draw);
        assert!(w.ctx.memory(|m| m.focused()).is_some(), "a click opens the text");
        assert!(got.iter().all(|g| *g == (false, 2.0)), "{got:?}");
        // (Typed into, then double-clicked: what was typed is dropped.)
        w.frame(1.0, vec![Event::Text("7".into())], &mut draw);
        let got = clicks(&mut w, at, 2, &mut draw);
        assert_eq!(got[4], (true, d), "{got:?}");
        assert!(got[5..].iter().all(|g| *g == (false, d)), "{got:?}");
        assert!(w.ctx.memory(|m| m.focused()).is_none(), "its text is closed");
        // Already there: nothing changes, not by a decimal.
        w.frame(1.0, vec![], &mut draw);
        let got = clicks(&mut w, at, 2, &mut draw);
        assert!(got.iter().all(|g| *g == (false, d)), "{got:?}");
        assert!(w.ctx.memory(|m| m.focused()).is_none(), "its text is closed");
    }

    /// A number: as a value box; a third click of the run does not open its text again; a
    /// whole number and one brought back into its range too.
    #[test]
    fn a_number() {
        for n in [2, 3] {
            let mut w = Window::new();
            let mut v = 40u32;
            let mut draw = |ui: &mut Ui| {
                let r = ui.add(DragValue::new(&mut v, 2000u32).range(1..=512));
                (r.changed(), v)
            };
            w.frame(0.02, vec![], &mut draw);
            let at = w.handles()[0].center();
            let got = clicks(&mut w, at, n, &mut draw);
            assert_eq!(got[4], (true, 512), "{got:?}");
            assert!(got[5..].iter().all(|g| *g == (false, 512)), "{got:?}");
            assert!(w.ctx.memory(|m| m.focused()).is_none(), "{n} clicks: its text is closed");
        }
    }

    /// In a narrow row with no room for a track, a slider is its value alone: double-clicked,
    /// its default all the same.
    #[test]
    fn a_slider_in_a_narrow_row() {
        let mut w = Window::new();
        let (mut v, d) = (2.0f32, 5.0f32);
        let mut draw = |ui: &mut Ui| {
            let _narrow = narrow::Row::enter(Some((false, 60.0)));
            assert!(narrow::in_row() && narrow::no_track() && narrow::at_most(100.0) == 60.0);
            let r = ui.add(Slider::new(&mut v, 0.0..=10.0, d).suffix(" m"));
            (r.changed(), v)
        };
        w.frame(0.02, vec![], &mut draw);
        assert!(!narrow::in_row(), "the row's state given back");
        let handles = w.handles();
        assert_eq!(handles.len(), 1, "no track: {handles:?}");
        let got = clicks(&mut w, handles[0].center(), 2, &mut draw);
        assert_eq!(got[4], (true, d), "{got:?}");
        assert!(w.ctx.memory(|m| m.focused()).is_none());
        let _f = narrow::fitted();
        assert!(narrow::in_row() && !narrow::no_track());
    }

    /// Dragged, let go, dragged again at once: never a double-click; nor a click then a drag,
    /// two slow clicks, a click on each of two numbers.
    #[test]
    fn drags_and_slow_clicks_put_nothing_back() {
        let mut w = Window::new();
        let mut v = (2.0f32, 3.0f32);
        let mut draw = |ui: &mut Ui| {
            ui.horizontal(|ui| {
                ui.add(Slider::new(&mut v.0, 0.0..=10.0, 5.0f32).show_value(false));
                ui.add(DragValue::new(&mut v.1, 9.0f32));
            });
            v
        };
        w.frame(0.02, vec![], &mut draw);
        let (rail, number) = (w.handles()[0], w.handles()[1].center());
        let at = |t: f32| pos2(rail.left() + rail.width() * t, rail.center().y);
        for _ in 0..2 {
            w.frame(0.02, vec![Event::PointerMoved(at(0.2)), button(at(0.2), true)], &mut draw);
            w.frame(0.02, vec![Event::PointerMoved(at(0.8))], &mut draw);
            w.frame(0.02, vec![Event::PointerMoved(at(0.2))], &mut draw);
            let got = w.frame(0.02, vec![button(at(0.2), false)], &mut draw);
            assert!(got.0 < 4.0, "a drag: {got:?}");
        }
        w.frame(1.0, vec![], &mut draw);
        w.frame(0.02, vec![button(at(0.2), true)], &mut draw);
        w.frame(0.02, vec![button(at(0.2), false)], &mut draw);
        w.frame(0.02, vec![button(at(0.2), true)], &mut draw);
        w.frame(0.02, vec![Event::PointerMoved(at(0.9))], &mut draw);
        let got = w.frame(0.02, vec![button(at(0.9), false)], &mut draw);
        assert!(got.0 > 8.0, "a click, then a drag: {got:?}");
        for _ in 0..2 {
            w.frame(1.0, vec![Event::PointerMoved(at(0.2)), button(at(0.2), true)], &mut draw);
            let got = w.frame(0.02, vec![button(at(0.2), false)], &mut draw);
            assert!(got.0 < 4.0, "two slow clicks: {got:?}");
        }
        w.frame(1.0, vec![], &mut draw);
        let a = clicks(&mut w, at(0.2), 1, &mut draw);
        let b = clicks(&mut w, number, 1, &mut draw);
        assert!(a.iter().chain(&b).all(|g| g.0 < 4.0 && g.1 == 3.0), "a click each: {a:?} {b:?}");
    }

    /// A slider clicked once may still be the first of two: the edit is not let go until the
    /// double-click's time is past.
    #[test]
    fn a_click_on_a_track_waits_for_a_second() {
        let mut w = Window::new();
        let mut v = 2.0f32;
        let mut draw = |ui: &mut Ui| {
            ui.add(Slider::new(&mut v, 0.0..=10.0, 5.0f32));
            (may_double(ui.ctx()), let_go(ui.ctx()))
        };
        w.frame(0.02, vec![], &mut draw);
        let rail = w.handles()[0];
        let at = pos2(rail.left() + rail.width() * 0.3, rail.center().y);
        w.frame(0.02, vec![Event::PointerMoved(at), button(at, true)], &mut draw);
        w.frame(0.02, vec![button(at, false)], &mut draw);
        assert_eq!(w.frame(0.05, vec![], &mut draw), (true, false));
        assert_eq!(w.frame(0.5, vec![], &mut draw), (false, true));
    }

    /// A row's name double-clicked: everything the row edits goes back (three numbers, a tick,
    /// a choice, a colour), said changed once; a tick double-clicked itself is two ticks; a row
    /// greyed keeps what it has. A number double-clicked: that one alone.
    #[test]
    fn a_rows_name() {
        #[derive(Clone, Debug, PartialEq)]
        struct Set {
            v: [f32; 3],
            on: bool,
            choice: u8,
            rgb: [f32; 3],
        }
        // (A grey: egui's own colour button writes its colour back through HSV each frame, which
        // keeps a grey as it is; see `a_swatch`.)
        let usual = Set { v: [1.0; 3], on: true, choice: 2, rgb: [0.5; 3] };
        let other = Set { v: [3.0, 4.0, 5.0], on: false, choice: 0, rgb: [0.0; 3] };
        for enabled in [true, false] {
            let mut w = Window::new();
            let mut s = other.clone();
            let u = usual.clone();
            let mut draw = |ui: &mut Ui| {
                let mut names = Vec::new();
                let mut changed = 0;
                let mut tick = Rect::NOTHING;
                ui.add_enabled_ui(enabled, |ui| {
                    egui::Grid::new("g").show(ui, |ui| {
                        let (c, name) = row(ui, "Scale", |ui| three(ui, &mut s.v, u.v));
                        (changed, names) = (changed + u32::from(c), vec![name]);
                        let (c, name) = row(ui, "Grid", |ui| {
                            let r = checkbox(ui, &mut s.on, u.on);
                            tick = r.rect;
                            let mut c = r.changed();
                            c |= by_name(ui, &mut s.choice, u.choice, |k| k.to_string());
                            c | color_button(ui, &mut s.rgb, u.rgb).changed()
                        });
                        changed += u32::from(c);
                        names.push(name);
                    });
                });
                (changed, s.clone(), names, tick)
            };
            w.frame(0.02, vec![], &mut draw);
            let (_, _, names, tick) = w.frame(0.02, vec![], &mut draw);
            let got = clicks(&mut w, names[0].center(), 2, &mut draw);
            if !enabled {
                assert!(got.iter().all(|g| g.0 == 0 && g.1 == other), "{got:?}");
                continue;
            }
            assert_eq!(got.iter().map(|g| g.0).sum::<u32>(), 1, "{got:?}");
            assert_eq!(got.last().unwrap().1, Set { v: usual.v, ..other.clone() });
            w.frame(1.0, vec![], &mut draw);
            let got = clicks(&mut w, names[1].center(), 2, &mut draw);
            assert_eq!(got.iter().map(|g| g.0).sum::<u32>(), 1, "{got:?}");
            assert_eq!(got.last().unwrap().1, usual);
            // (Again: nothing left to change.)
            w.frame(1.0, vec![], &mut draw);
            assert!(clicks(&mut w, names[1].center(), 2, &mut draw).iter().all(|g| g.0 == 0));
            // The tick itself.
            w.frame(1.0, vec![], &mut draw);
            let got = clicks(&mut w, tick.center(), 2, &mut draw);
            assert_eq!((got.iter().map(|g| g.0).sum::<u32>(), got.last().unwrap().1.on), (2, true), "{got:?}");
        }
        let mut w = Window::new();
        let mut v = [3.0f32, 4.0, 5.0];
        let mut draw = |ui: &mut Ui| egui::Grid::new("g").show(ui, |ui| row(ui, "Scale", |ui| three(ui, &mut v, [1.0; 3]))).inner;
        w.frame(0.02, vec![], &mut draw);
        w.frame(0.02, vec![], &mut draw);
        let at = w.handles()[1].center();
        clicks(&mut w, at, 2, &mut draw);
        assert_eq!(v, [3.0, 1.0, 5.0]);
    }

    /// egui's colour button double-clicked: its default, its picker not left open.
    #[test]
    fn a_swatch() {
        let mut w = Window::new();
        let mut rgb = [0.0f32; 3];
        let mut draw = |ui: &mut Ui| {
            let r = color_button(ui, &mut rgb, [1.0, 0.5, 0.2]);
            (r.changed(), rgb, r.rect.center())
        };
        let (_, _, at) = w.frame(0.02, vec![], &mut draw);
        let got = clicks(&mut w, at, 2, &mut draw);
        assert_eq!(got.iter().filter(|g| g.0).count(), 1, "{got:?}");
        // (egui's own button writes its colour back through HSV each frame, unasked: 0.2 comes
        // back as 0.19999999. Gear Render's is the same.)
        assert!(got.last().unwrap().1.iter().zip([1.0, 0.5, 0.2]).all(|(a, b)| (a - b).abs() < 1e-6), "{got:?}");
        assert!(!egui::Popup::is_any_open(&w.ctx));
        assert_eq!(hsv_text([1.0, 0.5, 0.2]), "H 29° S 52% V 100%");
    }

    /// What the tooltips say: the control's own text, then its default as it shows it; on the
    /// row's name too. One with no default says nothing more; a number that goes back with its
    /// row says so.
    #[test]
    fn the_tooltips_last_line() {
        let mut w = Window::new();
        w.ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
        let mut v = (2.0f32, 3.0f32, 4.0f32);
        let mut draw = |ui: &mut Ui| {
            window(ui, |ui| {
                egui::Grid::new("g").show(ui, |ui| {
                    row(ui, "Width", |ui| ui.add(Slider::new(&mut v.0, 0.0..=10.0, 0.15f32).suffix(" m")).on_hover_text("How wide").changed());
                });
                ui.add(DragValue::without_default(&mut v.1)).on_hover_text("A frame");
                let r = ui.add(egui::DragValue::new(&mut v.2));
                asked_together(ui, &r, false, || "1, 1, 1".into());
            })
        };
        let said = "Double-click: back to the default (0.15 m)".to_string();
        w.frame(0.02, vec![], &mut draw);
        w.frame(0.02, vec![], &mut draw);
        let mut h = w.handles();
        h.sort_by(|a, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
        let (rail, number, together) = (h[0], h[h.len() - 2], h[h.len() - 1]);
        let mut hover = |w: &mut Window, at: Pos2| {
            for k in 0..4 {
                w.frame(0.6, if k == 0 { vec![Event::PointerMoved(at)] } else { vec![] }, &mut draw);
            }
            w.texts.clone()
        };
        let t = hover(&mut w, rail.center());
        let (a, b) = (t.iter().position(|s| s == "How wide"), t.iter().position(|s| *s == said));
        assert!(a.is_some() && a < b, "{t:?}");
        let t = hover(&mut w, pos2(rail.left() - 18.0, rail.center().y));
        assert!(t.contains(&said) && !t.contains(&"How wide".to_string()), "{t:?}");
        let t = hover(&mut w, number.center());
        assert!(t.contains(&"A frame".to_string()) && !t.iter().any(|s| s.starts_with("Double-click")), "{t:?}");
        let t = hover(&mut w, together.center());
        assert!(t.contains(&"Double-click: the three back to (1, 1, 1); one alone cannot go back exactly here".to_string()), "{t:?}");
    }

    /// The audit of an app's sources: a control without a default not in the list, a listed one
    /// gone, a raw egui slider, a list not put back by its name; the test module not read.
    #[test]
    fn an_app_s_list_of_controls_without_a_default() {
        let dir = std::env::temp_dir().join(format!("gear-ui-audit-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("timeline.rs"), "fn f(ui: &mut Ui) {\n    ui.add(DragValue::without_default(&mut f));\n    ui.add(DragValue::without_default(&mut a));\n}\n#[cfg(test)]\nmod tests {\n    ui.add(DragValue::without_default(&mut z));\n}\n").unwrap();
        std::fs::write(dir.join("app/ui.rs"), "fn without_default(x: u8) {}\nfn g(ui: &mut Ui) {\n    ui.add(egui::Slider::new(&mut x, 0..=1));\n    combo(\"vpstyle\");\n    combo(\"aov\");\n}\n").unwrap();
        let src = audit::read(&dir, &[]);
        assert_eq!(src.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["app/ui.rs", "timeline.rs"]);
        let none = audit::sites(&src, "without_default(");
        assert_eq!(none.len(), 2, "{none:?}");
        assert_eq!((none[1].file.as_str(), none[1].line), ("timeline.rs", 3));
        assert!(audit::counted(&none, &[("timeline.rs", "&mut f)", 1, "the frame shown"), ("timeline.rs", "&mut a)", 1, "the first frame")]).is_empty());
        let wrong = audit::counted(&none, &[("timeline.rs", "&mut f)", 2, "the frame shown")]);
        assert_eq!(wrong, ["timeline.rs:3: not in the list: &mut a));", "timeline.rs: 1 made of `&mut f)`, 2 in the list"]);
        assert_eq!(audit::raw(&src), ["app/ui.rs:3: egui::Slider::: use gear_ui::defaults', with its default"]);
        let lists = audit::sites(&src, "combo(");
        assert!(audit::listed(&lists, &[("app/ui.rs", "\"vpstyle\"", "a toolbar's"), ("app/ui.rs", "\"aov\"", "what is shown")]).is_empty());
        assert_eq!(audit::listed(&lists, &[("app/ui.rs", "\"vpstyle\"", "a toolbar's"), ("app/ui.rs", "\"gone\"", "")]), ["app/ui.rs:5: not in the list: \"aov\");", "app/ui.rs: \"gone\" is in the list and is not there"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
