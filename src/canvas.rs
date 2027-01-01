//! A node canvas's shared parts: the view on it (pan, zoom about the pointer, framing that
//! moves there over a few frames, gliding on when let go after a pan, pushed along by a drag
//! at its edge), the grid behind the nodes, the map in the corner of a graph larger than the
//! canvas, wires and their hit tests, and what to draw at which zoom.
//!
//! Two spaces: the *canvas* (where nodes have their positions) and the *screen*. `rect` is
//! always the screen rect the canvas is drawn in.

use egui::{Color32, Pos2, Rect, Stroke, Vec2};

/// The view: where the canvas's origin is drawn in its rect, and how large.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub pan: Vec2,
    pub zoom: f32,
    /// Where it is going (something framed): reached over a few frames.
    goal: Option<(Vec2, f32)>,
    /// How fast it was panned by hand (screen pixels a second), held this frame: let go, it
    /// glides on and slows down.
    glide: Vec2,
    held: bool,
    /// When it was last panned by hand (the input's time), and whether it is gliding: let go
    /// after holding still, it does not.
    panned_at: f64,
    gliding: bool,
}

impl Default for View {
    fn default() -> Self {
        Self { pan: Vec2::ZERO, zoom: 1.0, goal: None, glide: Vec2::ZERO, held: false, panned_at: 0.0, gliding: false }
    }
}

/// How much a wheel notch zooms (Gear Comp's and Gear Render's rate): the zoom is multiplied by
/// the exponential of the scroll times this.
pub const WHEEL: f32 = 0.0045;

/// A pan let go at speed `v` (pixels a second), `dt` later: how far it goes on and its speed
/// then (slowing down quickly; stopped under a crawl).
pub fn glide_step(v: Vec2, dt: f32) -> (Vec2, Vec2) {
    if v.length() < 30.0 {
        return (Vec2::ZERO, Vec2::ZERO);
    }
    (v * dt, v * (-dt * 7.0).exp())
}

/// How hard the view is pushed (each axis, -2..2) by a pointer at `p` near the edge of `rect`
/// (within `edge`, or past it) while something is dragged: the closer to the edge, the harder,
/// toward what is past it. The app pans by it times its own speed ([`View::nudge`]).
pub fn edge_push(p: Pos2, rect: Rect, edge: f32) -> Vec2 {
    let push = |v: f32, lo: f32, hi: f32| -> f32 {
        if v < lo + edge {
            ((lo + edge - v) / edge).min(2.0)
        } else if v > hi - edge {
            -((v - (hi - edge)) / edge).min(2.0)
        } else {
            0.0
        }
    };
    Vec2::new(push(p.x, rect.min.x, rect.max.x), push(p.y, rect.min.y, rect.max.y))
}

impl View {
    /// The canvas place of a screen place.
    pub fn to_canvas(&self, rect: Rect, screen: Pos2) -> Pos2 {
        ((screen - rect.min - self.pan) / self.zoom).to_pos2()
    }

    /// The screen place of a canvas place.
    pub fn to_screen(&self, rect: Rect, canvas: Pos2) -> Pos2 {
        rect.min + self.pan + canvas.to_vec2() * self.zoom
    }

    /// A canvas rect on the screen.
    pub fn rect_to_screen(&self, rect: Rect, canvas: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(rect, canvas.min), self.to_screen(rect, canvas.max))
    }

    /// The part of the canvas `rect` shows.
    pub fn shown(&self, rect: Rect) -> Rect {
        Rect::from_min_max(self.to_canvas(rect, rect.min), self.to_canvas(rect, rect.max))
    }

    /// The pan and zoom that show `bounds` (canvas) in the middle of `rect`, the zoom within
    /// `zooms`. A graph taller than the canvas even at the smallest zoom shows from its top.
    pub fn showing(rect: Rect, bounds: Rect, zooms: [f32; 2], margin: f32) -> (Vec2, f32) {
        let room = (rect.size() - Vec2::splat(2.0 * margin)).max(Vec2::splat(1.0));
        let z = (room.x / bounds.width().max(1.0)).min(room.y / bounds.height().max(1.0)).clamp(zooms[0], zooms[1]);
        let y = if bounds.height() * z > room.y { margin - bounds.top() * z } else { rect.height() * 0.5 - bounds.center().y * z };
        let x = if bounds.width() * z > room.x { margin - bounds.left() * z } else { rect.width() * 0.5 - bounds.center().x * z };
        (Vec2::new(x, y), z)
    }

    /// `bounds` fitted at once (a graph first shown).
    pub fn fit(&mut self, rect: Rect, bounds: Rect, zooms: [f32; 2], margin: f32) {
        (self.pan, self.zoom) = if bounds.is_positive() { Self::showing(rect, bounds, zooms, margin) } else { (Vec2::ZERO, 1.0) };
        self.goal = None;
    }

    /// `bounds` framed, the view moving there.
    pub fn frame(&mut self, rect: Rect, bounds: Rect, zooms: [f32; 2], margin: f32) {
        if bounds.is_positive() {
            self.goal = Some(Self::showing(rect, bounds, zooms, margin));
        }
    }

    /// Canvas place `p` brought to the middle, the zoom kept unless it is below `readable` (a
    /// node framed from a view of the whole graph is shown, not a dot).
    pub fn center(&mut self, rect: Rect, p: Pos2, readable: f32) {
        let z = self.zoom.max(readable);
        self.goal = Some((rect.size() * 0.5 - p.to_vec2() * z, z));
    }

    /// Whether the view is still moving to what was framed.
    pub fn moving(&self) -> bool {
        self.goal.is_some()
    }

    /// The view where it is going, at once (a test, a screenshot: no frames to move over).
    pub fn settle(&mut self) {
        if let Some((pan, zoom)) = self.goal.take() {
            (self.pan, self.zoom) = (pan, zoom);
        }
    }

    /// Panned by a drag on the screen. Stops a move under way.
    pub fn pan_by(&mut self, delta: Vec2) {
        if delta != Vec2::ZERO {
            self.pan += delta;
            self.goal = None;
            self.glide = Vec2::ZERO;
        }
    }

    /// Panned by hand by `delta` (screen) at time `now` (the input's): let go while moving, it
    /// glides on at the speed it was moved ([`View::update`] carries it). Stops a move under way.
    pub fn pan_by_hand(&mut self, delta: Vec2, now: f64) {
        self.pan += delta;
        self.goal = None;
        self.held = true;
        self.gliding = false;
        let dt = (now - self.panned_at) as f32;
        let v = if dt > 1e-4 && dt < 0.1 { delta / dt } else { Vec2::ZERO };
        self.glide = self.glide * 0.4 + v * 0.6;
        self.panned_at = now;
    }

    /// Panned by `delta` (screen), no glide after: the view pushed by a drag at its edge
    /// ([`edge_push`]). Stops a move under way.
    pub fn nudge(&mut self, delta: Vec2) {
        self.pan += delta;
        self.goal = None;
        self.glide = Vec2::ZERO;
    }

    /// Zoomed by `factor` about the screen place `about`. Stops a move under way.
    pub fn zoom_about(&mut self, rect: Rect, about: Pos2, factor: f32, zooms: [f32; 2]) {
        let z = (self.zoom * factor).clamp(zooms[0], zooms[1]);
        let local = about - rect.min;
        self.pan = local - (local - self.pan) * (z / self.zoom);
        self.zoom = z;
        self.goal = None;
        self.glide = Vec2::ZERO;
    }

    /// The view moving to zoom `z` about the screen place `about` (what is under it stays
    /// there): a button that sets 100 %.
    pub fn zoom_to(&mut self, rect: Rect, about: Pos2, z: f32) {
        let local = about - rect.min;
        self.goal = Some((local - (local - self.pan) * (z / self.zoom.max(1e-6)), z));
    }

    /// A frame of the view: on its way to its goal, gliding on after a pan by hand, and the
    /// wheel (or a pinch) zooming about the pointer when `over` (the pointer is on the canvas
    /// and nothing is over it). The wheel is taken: what is drawn after does not scroll with it.
    pub fn update(&mut self, ui: &egui::Ui, rect: Rect, over: bool, zooms: [f32; 2]) {
        let (dt, now, pressed) = ui.input(|i| (i.stable_dt.min(0.1), i.time, i.pointer.any_pressed()));
        // (let go after a pan: it glides on a little, until a press)
        if pressed {
            self.glide = Vec2::ZERO;
        }
        if !std::mem::take(&mut self.held) && self.glide != Vec2::ZERO {
            // (held still a moment before letting go: no glide)
            if !self.gliding && now - self.panned_at > 0.08 {
                self.glide = Vec2::ZERO;
            }
            self.gliding = true;
            let (d, v) = glide_step(self.glide, dt);
            self.pan += d;
            self.glide = v;
            if v != Vec2::ZERO {
                ui.ctx().request_repaint();
            }
        }
        if let Some((pan, zoom)) = self.goal {
            self.glide = Vec2::ZERO;
            let t = 1.0 - (-dt * 16.0).exp();
            self.pan += (pan - self.pan) * t;
            self.zoom *= (zoom / self.zoom).powf(t);
            if (self.pan - pan).length() < 0.5 && (self.zoom / zoom - 1.0).abs() < 0.002 {
                (self.pan, self.zoom) = (pan, zoom);
                self.goal = None;
            } else {
                ui.ctx().request_repaint();
            }
        }
        if over {
            // (a trackpad's pinch zooms too; egui's smooth scroll already spreads a wheel notch
            // over a few frames)
            let (d, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let factor = if d != 0.0 { (d * WHEEL).exp() } else { pinch };
            if factor != 1.0 {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                    self.zoom_about(rect, p, factor, zooms);
                }
                ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
            }
        }
    }
}

/// What a node shows at a zoom: text too small to read is not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Detail {
    /// A coloured box (its name on hover).
    Box,
    /// The box and its title.
    Title,
    /// Everything: second lines, port names, badges.
    Full,
}

/// The detail at `zoom` for text `title_size` high at zoom 1: the title while it is at least
/// 6.5 px on the screen, the rest while a line two sizes smaller is.
pub fn detail(zoom: f32, title_size: f32) -> Detail {
    if title_size * zoom < 6.5 {
        Detail::Box
    } else if (title_size - 2.5) * zoom < 6.5 {
        Detail::Title
    } else {
        Detail::Full
    }
}

/// The grid as lines: one every `cell`, a stronger one every fifth (the fine ones dropped when
/// zoomed out so far they would crowd, the strong ones then too).
pub fn grid_lines(painter: &egui::Painter, rect: Rect, view: &View, cell: f32, color: Color32) {
    let origin = rect.min + view.pan;
    for (alpha, step) in [(0.45, cell * view.zoom), (1.0, cell * 5.0 * view.zoom)] {
        if step < 7.0 {
            continue;
        }
        let stroke = Stroke::new(1.0, color.gamma_multiply(alpha));
        let mut x = rect.left() + (origin.x - rect.left()).rem_euclid(step);
        while x < rect.right() {
            painter.vline(x, rect.y_range(), stroke);
            x += step;
        }
        let mut y = rect.top() + (origin.y - rect.top()).rem_euclid(step);
        while y < rect.bottom() {
            painter.hline(rect.x_range(), y, stroke);
            y += step;
        }
    }
}

/// The grid as dots, one every `cell` (every fifth when zoomed out so far they would crowd).
pub fn grid_dots(painter: &egui::Painter, rect: Rect, view: &View, cell: f32, color: Color32) {
    let mut step = cell * view.zoom;
    if step < 9.0 {
        step *= 5.0;
    }
    if step < 9.0 {
        return;
    }
    let origin = rect.min + view.pan;
    let mut y = rect.top() + (origin.y - rect.top()).rem_euclid(step);
    while y < rect.bottom() {
        let mut x = rect.left() + (origin.x - rect.left()).rem_euclid(step);
        while x < rect.right() {
            painter.circle_filled(Pos2::new(x, y), 1.0, color);
            x += step;
        }
        y += step;
    }
}

/// The map's colours.
#[derive(Clone, Copy, Debug)]
pub struct MapLook {
    pub fill: Color32,
    pub border: Color32,
    /// The frame around what the canvas shows.
    pub frame: Color32,
}

impl Default for MapLook {
    fn default() -> Self {
        Self { fill: Color32::from_rgba_unmultiplied(26, 26, 28, 236), border: Color32::from_gray(70), frame: Color32::from_gray(235) }
    }
}

/// The map of a graph larger than the canvas shows, in the canvas's bottom right corner:
/// `marks` (each node's box on the canvas, in its colour) within `bounds`, and a frame around
/// what the canvas shows; a click or a drag on it brings that place to the canvas's middle.
/// Not drawn while the whole graph shows, or on a canvas too small to spare the corner. Its
/// rect when drawn (the pointer over it is not over the nodes under it).
pub fn map(ui: &mut egui::Ui, rect: Rect, view: &mut View, bounds: Rect, marks: &[(Rect, Color32)], id: egui::Id, look: &MapLook) -> Option<Rect> {
    let shown = view.shown(rect);
    if !bounds.is_positive() || shown.expand(1.0).contains_rect(bounds) || rect.width() < 260.0 || rect.height() < 200.0 {
        return None;
    }
    // (What is shown is on the map too: panned off the graph, the frame stays in sight.)
    let all = bounds.union(shown.intersect(bounds.expand(bounds.size().max_elem())));
    let room = Vec2::new((rect.width() * 0.28).clamp(90.0, 170.0), (rect.height() * 0.32).clamp(70.0, 150.0));
    let s = (room.x / all.width()).min(room.y / all.height());
    let size = (all.size() * s).max(Vec2::new(36.0, 36.0));
    let frame = Rect::from_min_size(rect.right_bottom() - size - Vec2::new(16.0, 16.0), size + Vec2::new(8.0, 8.0));
    let inner = frame.shrink(4.0);
    let to_map = |p: Pos2| inner.min + (p - all.min) * s;
    let r = ui.interact(frame, id, egui::Sense::click_and_drag());
    let pressed = r.dragged() || r.clicked() || r.is_pointer_button_down_on();
    if let Some(p) = r.interact_pointer_pos().filter(|_| pressed) {
        let c = all.min + (p - inner.min) / s;
        view.pan = rect.size() * 0.5 - c.to_vec2() * view.zoom;
        view.goal = None;
    }
    let painter = ui.painter_at(frame);
    painter.rect(frame, egui::CornerRadius::same(6), look.fill, Stroke::new(1.0, look.border), egui::StrokeKind::Inside);
    for (m, c) in marks {
        let m = Rect::from_min_max(to_map(m.min), to_map(m.max));
        painter.rect_filled(Rect::from_min_size(m.min, m.size().max(Vec2::new(2.0, 1.5))), egui::CornerRadius::ZERO, *c);
    }
    let v = Rect::from_min_max(to_map(shown.min), to_map(shown.max)).intersect(inner);
    let hot = r.hovered() || r.dragged();
    painter.rect(v, egui::CornerRadius::same(2), look.frame.gamma_multiply(if hot { 0.12 } else { 0.06 }), Stroke::new(1.0, look.frame.gamma_multiply(if hot { 0.9 } else { 0.6 })), egui::StrokeKind::Inside);
    Some(frame)
}

/// A wire's path on the screen, as the points of a polyline.
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub points: Vec<Pos2>,
}

/// Straight pieces a curved wire is drawn and tested as.
const SEGMENTS: usize = 24;

/// A [`Wire::curve_down`]'s tangents' least and greatest length (canvas units, times the zoom
/// on the screen).
pub const CURVE_REACH: [f32; 2] = [24.0, 240.0];
/// How far a [`Wire::curve_down`]'s points may stray from its curve (screen pixels).
pub const CURVE_TOLERANCE: f32 = 0.2;

/// How far a [`Wire::curve_down`]'s tangents reach, for a wire going `dx` across and `dy` down
/// (screen): half the height between its ends and a little of the width, within
/// [`CURVE_REACH`] times the zoom. A short wire bends gently; a long one, or one going up (its
/// input above its output), makes a soft S.
pub fn curve_reach(dx: f32, dy: f32, zoom: f32) -> f32 {
    (0.5 * dy.abs() + 0.15 * dx.abs()).clamp(CURVE_REACH[0] * zoom, CURVE_REACH[1] * zoom)
}

impl Wire {
    /// From an output on a node's right to an input on a node's left (a graph that flows left
    /// to right): a cubic curve leaving and arriving level. `reach` is how far the curve runs
    /// level at each end, as a fraction of the distance between the two (0.5 is the usual
    /// S), kept between `min` and `max` screen px so short and long wires both read.
    pub fn across(a: Pos2, b: Pos2, reach: f32, min: f32, max: f32) -> Wire {
        let d = ((b.x - a.x).abs() * reach).clamp(min, max.max(min));
        Wire::cubic([a, Pos2::new(a.x + d, a.y), Pos2::new(b.x - d, b.y), b])
    }

    /// A cubic curve through its four control points.
    pub fn cubic(p: [Pos2; 4]) -> Wire {
        let at = |t: f32| {
            let u = 1.0 - t;
            (p[0].to_vec2() * (u * u * u) + p[1].to_vec2() * (3.0 * u * u * t) + p[2].to_vec2() * (3.0 * u * t * t) + p[3].to_vec2() * (t * t * t)).to_pos2()
        };
        Wire { points: (0..=SEGMENTS).map(|i| at(i as f32 / SEGMENTS as f32)).collect() }
    }

    /// From an output under a node down to an input on top of another (a graph that flows top
    /// to bottom): down from `a`, across half way between the two, down into `b`, the corners
    /// rounded, so the wires of a node read by several share the way across. `b` not under
    /// `a`: a curve round to it.
    pub fn down(a: Pos2, b: Pos2, zoom: f32) -> Wire {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        if dx.abs() < 0.5 && dy >= 0.0 {
            return Wire { points: vec![a, b] };
        }
        if dy < 10.0 * zoom {
            let k = (dy.abs() * 0.5).max(30.0 * zoom);
            return Wire::cubic([a, a + Vec2::new(0.0, k), b - Vec2::new(0.0, k), b]);
        }
        let middle = a.y + dy * 0.5;
        let r = (9.0 * zoom).min(dx.abs() * 0.5).min(dy * 0.5);
        let s = dx.signum();
        let mut points = vec![a];
        let mut corner = |from: Pos2, at: Pos2, to: Pos2| {
            for k in 0..=4 {
                let t = k as f32 / 4.0;
                points.push((from.to_vec2() * (1.0 - t) * (1.0 - t) + at.to_vec2() * 2.0 * t * (1.0 - t) + to.to_vec2() * t * t).to_pos2());
            }
        };
        corner(Pos2::new(a.x, middle - r), Pos2::new(a.x, middle), Pos2::new(a.x + s * r, middle));
        corner(Pos2::new(b.x - s * r, middle), Pos2::new(b.x, middle), Pos2::new(b.x, middle + r));
        points.push(b);
        Wire { points }
    }

    /// From an output under a node down to an input on top of another (a graph that flows top
    /// to bottom), as one curve: a cubic that leaves `a` straight down and comes into `b`
    /// straight from above, its tangents [`curve_reach`] long. Flattened into as many points as
    /// its bend needs to stay within [`CURVE_TOLERANCE`] of the curve (Wang's bound): smooth
    /// zoomed in, a few points zoomed out. Straight under `a`: its two ends. Gear Render's wire.
    pub fn curve_down(a: Pos2, b: Pos2, zoom: f32) -> Wire {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        if dx.abs() < 0.5 && dy >= 0.0 {
            return Wire { points: vec![a, b] };
        }
        let k = curve_reach(dx, dy, zoom);
        let [p0, p1, p2, p3] = [a.to_vec2(), (a + Vec2::new(0.0, k)).to_vec2(), (b - Vec2::new(0.0, k)).to_vec2(), b.to_vec2()];
        // (Wang: n segments keep a cubic within 3/4 · m / n² of its chords, m the larger of its
        // control points' second differences.)
        let m = (p0 - p1 * 2.0 + p2).length().max((p1 - p2 * 2.0 + p3).length());
        let n = ((0.75 * m / CURVE_TOLERANCE).sqrt().ceil() as usize).clamp(1, 128);
        let points = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let u = 1.0 - t;
                (p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)).to_pos2()
            })
            .collect();
        Wire { points }
    }

    /// The box that holds the wire (to skip one that is off the canvas).
    pub fn bounds(&self) -> Rect {
        Rect::from_points(&self.points)
    }

    /// The wire's middle, along its length.
    pub fn middle(&self) -> Pos2 {
        let total: f32 = self.points.windows(2).map(|w| w[0].distance(w[1])).sum();
        let mut left = total * 0.5;
        for w in self.points.windows(2) {
            let d = w[0].distance(w[1]);
            if d >= left && d > 0.0 {
                return w[0] + (w[1] - w[0]) * (left / d);
            }
            left -= d;
        }
        self.points.last().copied().unwrap_or(Pos2::ZERO)
    }

    /// How far the screen place `p` is from the wire.
    pub fn distance(&self, p: Pos2) -> f32 {
        self.points.windows(2).map(|w| point_segment(p, w[0], w[1])).fold(f32::INFINITY, f32::min)
    }

    /// Whether the segment `a`–`b` (a cut dragged across the canvas) crosses the wire.
    pub fn crosses(&self, a: Pos2, b: Pos2) -> bool {
        self.points.windows(2).any(|w| segments_cross(w[0], w[1], a, b))
    }

    pub fn draw(&self, painter: &egui::Painter, stroke: Stroke) {
        painter.add(egui::Shape::line(self.points.clone(), stroke));
    }
}

/// Distance from `p` to the segment `a`–`b`.
pub fn point_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    let t = if len2 > 0.0 { ((p - a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (a + ab * t - p).length()
}

fn orient(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b - a).x * (c - a).y - (b - a).y * (c - a).x
}

/// Whether the segments `a`–`b` and `c`–`d` cross or touch (one ending on the other counts: a
/// cut through a wire's corner cuts it). Two on the same line do not.
pub fn segments_cross(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> bool {
    let (o1, o2, o3, o4) = (orient(a, b, c), orient(a, b, d), orient(c, d, a), orient(c, d, b));
    if o1 == 0.0 && o2 == 0.0 {
        return false;
    }
    o1 * o2 <= 0.0 && o3 * o4 <= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    fn canvas() -> Rect {
        Rect::from_min_size(pos2(100.0, 50.0), vec2(800.0, 400.0))
    }

    #[test]
    fn screen_and_canvas_places_agree() {
        let v = View { pan: vec2(30.0, -12.0), zoom: 0.6, ..View::default() };
        let p = pos2(321.0, 77.0);
        let back = v.to_canvas(canvas(), v.to_screen(canvas(), p));
        assert!((back - p).length() < 1e-3);
    }

    /// A graph fitted is wholly on the canvas, whatever its size: the smallest zoom allowed is
    /// what limits it, and then it shows from its top left.
    #[test]
    fn a_fitted_graph_is_on_the_canvas() {
        for size in [vec2(300.0, 200.0), vec2(4000.0, 900.0), vec2(600.0, 9000.0)] {
            let bounds = Rect::from_min_size(pos2(-500.0, 40.0), size);
            let mut v = View::default();
            v.fit(canvas(), bounds, [0.01, 1.0], 16.0);
            let shown = v.shown(canvas());
            assert!(shown.contains_rect(bounds), "{size:?} fitted shows {shown:?}");
            assert!(v.zoom <= 1.0);
        }
        // Too large for the smallest zoom: its top left corner is what shows.
        let bounds = Rect::from_min_size(pos2(0.0, 0.0), vec2(90000.0, 90000.0));
        let mut v = View::default();
        v.fit(canvas(), bounds, [0.2, 1.0], 16.0);
        assert!(v.shown(canvas()).contains(bounds.min + vec2(1.0, 1.0)));
    }

    #[test]
    fn zooming_keeps_the_place_under_the_pointer() {
        let mut v = View { pan: vec2(10.0, 20.0), zoom: 1.0, ..View::default() };
        let at = pos2(500.0, 300.0);
        let before = v.to_canvas(canvas(), at);
        v.zoom_about(canvas(), at, 0.5, [0.1, 2.0]);
        assert!((v.to_canvas(canvas(), at) - before).length() < 1e-2);
        assert!((v.zoom - 0.5).abs() < 1e-6);
        v.zoom_about(canvas(), at, 0.01, [0.1, 2.0]);
        assert!((v.zoom - 0.1).abs() < 1e-6, "the zoom stays within its limits");
    }

    /// Dragged near the canvas's edge, the view is pushed that way, harder the nearer; a pan let
    /// go glides on and slows to a stop (Gear Render's test).
    #[test]
    fn the_view_is_pushed_at_the_edge_and_a_glide_stops() {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
        assert_eq!(edge_push(pos2(200.0, 150.0), r, 28.0), Vec2::ZERO);
        let (a, b) = (edge_push(pos2(14.0, 150.0), r, 28.0), edge_push(pos2(2.0, 150.0), r, 28.0));
        assert!(a.x > 0.0 && b.x > a.x && a.y == 0.0, "{a:?} {b:?}");
        assert!(edge_push(pos2(200.0, 299.0), r, 28.0).y < 0.0);
        assert_eq!(edge_push(pos2(-500.0, 150.0), r, 28.0).x, 2.0, "past the edge: at most twice");
        let (mut v, mut gone) = (vec2(900.0, 0.0), 0.0);
        for _ in 0..120 {
            let (d, next) = glide_step(v, 1.0 / 60.0);
            gone += d.x;
            v = next;
        }
        assert!(v == Vec2::ZERO && gone > 60.0 && gone < 200.0, "{gone} {v:?}");
    }

    /// A frame of a headless context at time `t`, the view updated in it.
    fn frame_at(ctx: &egui::Context, view: &mut View, t: f64, press: bool) {
        let mut input = egui::RawInput { time: Some(t), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 500.0))), ..Default::default() };
        if press {
            input.events.push(egui::Event::PointerMoved(pos2(300.0, 200.0)));
            input.events.push(egui::Event::PointerButton { pos: pos2(300.0, 200.0), button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        }
        ctx.run_ui(input, |ui| view.update(ui, canvas(), false, [0.1, 2.0])).drop_without_applying_deltas();
    }

    #[test]
    fn a_pan_let_go_at_speed_glides_on_and_one_held_still_does_not() {
        let ctx = egui::Context::default();
        // dragged 10 px a frame at 60 frames a second, then let go: it goes on, slower, and stops
        let mut v = View::default();
        let mut t = 1.0;
        for _ in 0..8 {
            v.pan_by_hand(vec2(10.0, 0.0), t);
            frame_at(&ctx, &mut v, t, false);
            t += 1.0 / 60.0;
        }
        assert_eq!(v.pan.x, 80.0, "held: where the hand put it");
        let mut steps = Vec::new();
        for _ in 0..240 {
            let before = v.pan.x;
            frame_at(&ctx, &mut v, t, false);
            steps.push(v.pan.x - before);
            t += 1.0 / 60.0;
        }
        assert!(steps[0] > 2.0 && steps[0] < 12.0 && steps[10] < steps[0], "{:?}", &steps[..12]);
        assert!(v.pan.x > 100.0 && v.pan.x < 260.0 && *steps.last().unwrap() == 0.0, "{}", v.pan.x);
        // the same drag, held still a moment before letting go: it stays
        let mut v = View::default();
        for _ in 0..8 {
            v.pan_by_hand(vec2(10.0, 0.0), t);
            frame_at(&ctx, &mut v, t, false);
            t += 1.0 / 60.0;
        }
        t += 0.3;
        frame_at(&ctx, &mut v, t, false);
        assert_eq!(v.pan.x, 80.0);
        // a press stops a glide; a nudge and a plain pan leave none
        let mut v = View::default();
        for _ in 0..8 {
            v.pan_by_hand(vec2(10.0, 0.0), t);
            frame_at(&ctx, &mut v, t, false);
            t += 1.0 / 60.0;
        }
        frame_at(&ctx, &mut v, t, false);
        let gliding = v.pan.x;
        assert!(gliding > 80.0);
        frame_at(&ctx, &mut v, t + 1.0 / 60.0, true);
        frame_at(&ctx, &mut v, t + 2.0 / 60.0, false);
        assert_eq!(v.pan.x, gliding);
        v.pan_by_hand(vec2(10.0, 0.0), t + 3.0 / 60.0);
        v.nudge(vec2(5.0, 0.0));
        frame_at(&ctx, &mut v, t + 4.0 / 60.0, false);
        assert_eq!(v.pan.x, gliding + 15.0);
    }

    #[test]
    fn a_zoom_set_moves_there_about_its_place() {
        let (r, mut v) = (canvas(), View::default());
        v.fit(r, Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)), [0.1, 0.5], 20.0);
        let at = pos2(350.0, 200.0);
        let under = v.to_canvas(r, at);
        v.zoom_to(r, at, 1.0);
        assert!(v.moving());
        v.settle();
        assert_eq!(v.zoom, 1.0);
        assert!((v.to_canvas(r, at) - under).length() < 1e-3);
    }

    #[test]
    fn a_wire_is_found_near_its_curve_only() {
        let w = Wire::across(pos2(0.0, 0.0), pos2(200.0, 100.0), 0.5, 30.0, 120.0);
        assert_eq!(w.points.first(), Some(&pos2(0.0, 0.0)));
        assert_eq!(w.points.last(), Some(&pos2(200.0, 100.0)));
        assert!(w.distance(w.middle()) < 0.5);
        assert!(w.distance(pos2(100.0, 50.0)) < 2.0, "the S passes through the middle");
        assert!(w.distance(pos2(20.0, 90.0)) > 40.0);
        assert!(w.crosses(pos2(100.0, -50.0), pos2(100.0, 150.0)));
        assert!(!w.crosses(pos2(300.0, -50.0), pos2(300.0, 150.0)));
    }

    #[test]
    fn a_wire_down_turns_two_corners() {
        let w = Wire::down(pos2(0.0, 0.0), pos2(120.0, 80.0), 1.0);
        assert_eq!(w.points.first(), Some(&pos2(0.0, 0.0)));
        assert_eq!(w.points.last(), Some(&pos2(120.0, 80.0)));
        // Half way down it runs across.
        assert!(w.distance(pos2(60.0, 40.0)) < 0.5);
        assert_eq!(Wire::down(pos2(5.0, 0.0), pos2(5.0, 50.0), 1.0).points.len(), 2);
    }

    /// Gear Render's `wire_down` and `wire_reach` as they are in its `canvas_view.rs`, kept
    /// here as written there: `curve_down` must give its very points.
    fn render_wire_down(a: egui::Pos2, b: egui::Pos2, zoom: f32) -> Vec<egui::Pos2> {
        const WIRE_REACH: [f32; 2] = [24.0, 240.0];
        const WIRE_TOLERANCE: f32 = 0.2;
        fn wire_reach(dx: f32, dy: f32, zoom: f32) -> f32 {
            (0.5 * dy.abs() + 0.15 * dx.abs()).clamp(WIRE_REACH[0] * zoom, WIRE_REACH[1] * zoom)
        }
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        if dx.abs() < 0.5 && dy >= 0.0 {
            return vec![a, b];
        }
        let k = wire_reach(dx, dy, zoom);
        let [p0, p1, p2, p3] = [a.to_vec2(), (a + egui::vec2(0.0, k)).to_vec2(), (b - egui::vec2(0.0, k)).to_vec2(), b.to_vec2()];
        let m = (p0 - p1 * 2.0 + p2).length().max((p1 - p2 * 2.0 + p3).length());
        let n = ((0.75 * m / WIRE_TOLERANCE).sqrt().ceil() as usize).clamp(1, 128);
        (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let u = 1.0 - t;
                (p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)).to_pos2()
            })
            .collect()
    }

    /// Every wire of a grid of ends and zooms is Gear Render's, point for point (bit for bit),
    /// so its graphs look the same drawn with this one.
    #[test]
    fn a_curve_down_is_gear_render_s() {
        let mut n = 0;
        for zoom in [0.05, 0.2, 0.37, 1.0, 1.6, 4.0] {
            for ax in [-310.0f32, 0.0, 12.25] {
                for dx in [-900.0f32, -120.0, -0.4, 0.0, 0.3, 0.6, 7.0, 333.3, 2500.0] {
                    for dy in [-800.0f32, -40.0, -0.1, 0.0, 3.0, 64.0, 200.0, 1777.7] {
                        let (a, b) = (pos2(ax, 50.0), pos2(ax + dx, 50.0 + dy));
                        let ours = Wire::curve_down(a, b, zoom).points;
                        let theirs = render_wire_down(a, b, zoom);
                        assert_eq!(ours.len(), theirs.len(), "{a:?} {b:?} {zoom}");
                        for (p, q) in ours.iter().zip(&theirs) {
                            assert!(p.x.to_bits() == q.x.to_bits() && p.y.to_bits() == q.y.to_bits(), "{a:?} {b:?} {zoom}: {p:?} {q:?}");
                        }
                        n += 1;
                    }
                }
            }
        }
        assert_eq!(n, 6 * 3 * 9 * 8);
    }

    /// A wire leaves its output straight down and comes into its input straight from above; its
    /// points stay on the curve; it has more of them zoomed in than out, and a wire straight
    /// down is its two ends (Gear Render's test).
    #[test]
    fn a_curve_down_leaves_and_arrives_straight() {
        let (a, b) = (pos2(100.0, 100.0), pos2(400.0, 180.0));
        let pts = Wire::curve_down(a, b, 1.0).points;
        assert_eq!((pts[0], *pts.last().unwrap()), (a, b));
        let first = pts[1] - pts[0];
        let last = pts[pts.len() - 1] - pts[pts.len() - 2];
        assert!(first.y > 0.0 && first.x.abs() < first.y * 0.1, "{first:?}");
        assert!(last.y > 0.0 && last.x.abs() < last.y * 0.1, "{last:?}");
        // (Each chord's middle on the curve: within the tolerance.)
        let k = curve_reach(b.x - a.x, b.y - a.y, 1.0);
        let curve = |t: f32| {
            let u = 1.0 - t;
            a.to_vec2() * (u * u * u) + (a + vec2(0.0, k)).to_vec2() * (3.0 * u * u * t) + (b - vec2(0.0, k)).to_vec2() * (3.0 * u * t * t) + b.to_vec2() * (t * t * t)
        };
        let n = pts.len() - 1;
        for i in 0..n {
            let mid = (pts[i].to_vec2() + pts[i + 1].to_vec2()) * 0.5;
            assert!((curve((i as f32 + 0.5) / n as f32) - mid).length() <= CURVE_TOLERANCE + 1e-3);
        }
        // Zoomed out a fifth: the same wire a fifth the size, fewer points.
        let small = Wire::curve_down(a, a + (b - a) * 0.2, 0.2).points;
        assert!(small.len() < pts.len() && small.len() >= 3, "{} {}", small.len(), pts.len());
        assert_eq!(Wire::curve_down(a, a + vec2(0.0, 90.0), 1.0).points.len(), 2);
    }

    /// The tangents' reach: half the height and some of the width, within bounds (times the
    /// zoom); a wire going up makes an S that goes below its output and above its input.
    #[test]
    fn a_curve_reach_and_a_backward_s() {
        assert_eq!(curve_reach(0.0, 100.0, 1.0), 50.0);
        assert_eq!(curve_reach(0.0, 4.0, 1.0), CURVE_REACH[0]);
        assert_eq!(curve_reach(0.0, 4.0, 0.5), CURVE_REACH[0] * 0.5);
        assert_eq!(curve_reach(3000.0, 2000.0, 1.0), CURVE_REACH[1]);
        let (a, b) = (pos2(0.0, 300.0), pos2(250.0, 0.0));
        let pts = Wire::curve_down(a, b, 1.0).points;
        let (lo, hi) = pts.iter().fold((f32::MIN, f32::MAX), |(lo, hi), p| (lo.max(p.y), hi.min(p.y)));
        assert!(lo > a.y + 10.0 && hi < b.y - 10.0, "{lo} {hi}");
        // (No kink: each turn between two chords is small.)
        for w in pts.windows(3) {
            let (u, v) = ((w[1] - w[0]).normalized(), (w[2] - w[1]).normalized());
            assert!(u.dot(v) > 0.9, "{w:?}");
        }
    }

    #[test]
    fn small_text_is_not_drawn() {
        assert_eq!(detail(1.0, 13.0), Detail::Full);
        assert_eq!(detail(0.55, 13.0), Detail::Title);
        assert_eq!(detail(0.3, 13.0), Detail::Box);
    }
}
