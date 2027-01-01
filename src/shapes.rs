//! Node shapes: a node that is not one more step on the way of the data (a camera, a light, an
//! axis) is drawn as what it is, and found at a glance in a large graph, zoomed out past reading
//! its name. Out of Gear Render's graph (its designer's drawings), with the axis added.
//!
//! [`geo`] gives a shape as lines and triangles in its own units (the canvas's at zoom 1), read
//! once. The app places it by the middle of its box and says its colours: [`draw`] for the whole
//! node, or its parts ([`Geo::fill`], [`Geo::fill_band`], [`Geo::details`], [`Geo::outline`],
//! [`Geo::contour`]) for an app whose shapes' ends are buttons. Wires may come from any side:
//! [`Geo::edge_toward`] is where one meets the shape.

use egui::{Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

/// A node's shape.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    /// The plain node: a rounded box, as wide as asked.
    Pill,
    /// A bulb lying down, its cap on the left.
    Light,
    /// A film camera from the side, its lens on the right.
    Camera,
    /// Three arrows from one point: up, and down to each side.
    Axis,
}

/// The pill's size as drawn; [`geo`] widens it.
pub const PILL: Vec2 = vec2(78.0, 32.0);
const PILL_END: f32 = 15.0;

/// A shape's drawing: its box (from 0, 0), its body, the lines on it (their width, an opacity,
/// whether they are a highlight of its own colour), its rules (thin lines where its ends begin),
/// and its ends.
struct Art {
    size: Vec2,
    body: &'static str,
    lines: &'static [(&'static str, f32, f32, bool)],
    rules: &'static [[f32; 4]],
    ends: (f32, f32),
}

/// A highlight's colour (the bulb's glass).
const HIGHLIGHT: Color32 = Color32::from_rgb(0xff, 0xf6, 0xdc);

impl Shape {
    pub const ALL: [Shape; 4] = [Shape::Pill, Shape::Light, Shape::Camera, Shape::Axis];

    fn art(self) -> Art {
        match self {
            Shape::Pill => Art {
                size: PILL,
                body: "M9 0 H69 Q78 0 78 9 V23 Q78 32 69 32 H9 Q0 32 0 23 V9 Q0 0 9 0 Z",
                lines: &[],
                rules: &[[15.0, 7.0, 15.0, 25.0], [63.0, 7.0, 63.0, 25.0]],
                ends: (PILL_END, PILL.x - PILL_END),
            },
            // (Its ends: the cap and its neck, the glass past its middle.)
            Shape::Light => Art {
                size: vec2(58.0, 40.0),
                body: "M38 3 A17 17 0 1 1 38 37 C33 37 30 34 27 31 L21 27 V13 L27 9 C30 6 33 3 38 3 Z",
                lines: &[
                    (
                        "M21 13 H13 Q11 13 11 15 V25 Q11 27 13 27 H21 M15 13 V27 M18 13 V27 M11 17.5 H8 Q6.5 17.5 6.5 19 V21 Q6.5 22.5 8 22.5 H11 \
                         M29.5 20.5 C31 15 34.5 15 35.5 20 C36.5 25 39.5 25 40.5 20 C41.5 15 45 15 46.5 20.5",
                        1.3,
                        1.0,
                        false,
                    ),
                    ("M45 8 Q51 11 53 17", 1.3, 0.6, true),
                ],
                rules: &[[24.5, 14.5, 24.5, 25.5], [46.0, 6.5, 46.0, 33.5]],
                ends: (24.5, 46.0),
            },
            // (Its ends: its back, its lens.)
            Shape::Camera => Art {
                size: vec2(48.0, 46.0),
                body: "M9 9 H30 Q36 9 36 15 V31 Q36 37 30 37 H9 Q3 37 3 31 V15 Q3 9 9 9 Z M36 17 L43 12 Q46 10 46 14 V32 Q46 36 43 34 L36 29 Z",
                lines: &[],
                rules: &[[13.0, 9.0, 13.0, 37.0]],
                ends: (13.0, 36.0),
            },
            // (The same on both sides of the upright arrow, which a wire down runs along.)
            Shape::Axis => Art {
                size: vec2(48.0, 46.0),
                body: "M24 3 L31 13 H26.6 V22.1 L37.2 28.2 L39.4 24.4 L44.6 35.4 L32.4 36.5 L34.6 32.7 L24 26.6 L13.4 32.7 L15.6 36.5 L3.4 35.4 L8.6 24.4 L10.8 28.2 L21.4 22.1 V13 H17 Z",
                lines: &[],
                rules: &[],
                ends: (0.0, 48.0),
            },
        }
    }
}

/// A line drawn on a shape.
pub struct Line {
    pub points: Vec<Pos2>,
    pub closed: bool,
    pub width: f32,
    pub opacity: f32,
    /// Its own colour (a highlight's), whatever the shape's.
    pub colour: Option<Color32>,
}

/// A shape ready to draw, in its own units.
pub struct Geo {
    pub shape: Shape,
    /// Its box, from (0, 0): its middle is where the app places it.
    pub size: Vec2,
    /// What is drawn of it.
    pub extent: Rect,
    /// Its ends (Gear Render's buttons): the left one up to `.0`, the right one from `.1`.
    pub ends: (f32, f32),
    /// Its body's closed outlines.
    pub body: Vec<Vec<Pos2>>,
    /// The lines on it.
    pub lines: Vec<Line>,
    /// Thin lines where its ends begin.
    pub rules: Vec<[Pos2; 2]>,
    tris: Vec<[Pos2; 3]>,
    /// What its lines close (the bulb's cap and its plug): filled with it.
    cap: Vec<[Pos2; 3]>,
}

/// Shape `shape`, a pill `width` wide (never narrower than [`PILL`]; the others: as drawn). Kept:
/// an app has a few widths at most.
pub fn geo(shape: Shape, width: f32) -> &'static Geo {
    static KEPT: OnceLock<Mutex<HashMap<(Shape, i32), &'static Geo>>> = OnceLock::new();
    let width = if shape == Shape::Pill { (width.max(PILL.x) * 4.0).round() } else { 0.0 };
    let mut kept = KEPT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    kept.entry((shape, width as i32)).or_insert_with(|| Box::leak(Box::new(build(shape, width / 4.0))))
}

fn build(shape: Shape, width: f32) -> Geo {
    let art = shape.art();
    let stretch = if shape == Shape::Pill { width - PILL.x } else { 0.0 };
    // (A wider pill: its right half moved right.)
    let at = |p: Pos2| if stretch > 0.0 && p.x > PILL.x * 0.5 { pos2(p.x + stretch, p.y) } else { p };
    let read = |d: &str| subpaths(d).into_iter().map(|(p, closed)| (p.into_iter().map(at).collect::<Vec<_>>(), closed));
    let body: Vec<Vec<Pos2>> = read(art.body).map(|(p, _)| p).collect();
    let lines: Vec<Line> = art
        .lines
        .iter()
        .flat_map(|&(d, width, opacity, highlight)| {
            read(d).map(move |(points, closed)| Line { points, closed, width, opacity, colour: highlight.then_some(HIGHLIGHT) })
        })
        .collect();
    let ends = (art.ends.0, art.ends.1 + stretch);
    // (What is drawn past the body, closed by it: the cap, its plug. Not a line across, nor a
    // filament.)
    let closes = |l: &&Line| {
        let b = Rect::from_points(&l.points);
        b.width() > 2.0 && b.height() > 2.0 && b.right() <= ends.0 + 0.5
    };
    Geo {
        shape,
        size: art.size + vec2(stretch, 0.0),
        extent: body.iter().chain(lines.iter().map(|l| &l.points)).fold(Rect::NOTHING, |r, p| r.union(Rect::from_points(p))),
        ends,
        tris: body.iter().flat_map(|p| triangulate(p)).collect(),
        cap: lines.iter().filter(closes).flat_map(|l| triangulate(&l.points)).collect(),
        rules: art.rules.iter().map(|r| [at(pos2(r[0], r[1])), at(pos2(r[2], r[3]))]).collect(),
        body,
        lines,
    }
}

/// How a node of a shape is drawn ([`draw`]).
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Inside.
    pub fill: Color32,
    /// Its outline (its width at zoom 1); none: `Stroke::NONE`.
    pub outline: Stroke,
    /// The lines on it.
    pub line: Color32,
    /// Its rules, which part the ends an app makes buttons of; elsewhere they say nothing:
    /// `TRANSPARENT`.
    pub rule: Color32,
    /// Its outline dashed (a node bypassed).
    pub dashed: bool,
    /// Its silhouette alone, zoomed out past seeing the lines on it.
    pub small: bool,
}

/// Where a line round a shape runs ([`Geo::contour`]).
#[derive(Clone, Copy, Debug)]
pub struct Around {
    /// How far from the shape its middle is, in screen points.
    pub away: f32,
    /// Round its body alone: what [`Look::small`] draws.
    pub small: bool,
    /// Round a second body behind it too, moved by this much (screen).
    pub card: Option<Vec2>,
}

/// Shape `geo` drawn about `mid` (screen) at `zoom`.
pub fn draw(painter: &egui::Painter, geo: &Geo, mid: Pos2, zoom: f32, look: &Look) {
    geo.fill(painter, mid, zoom, look.fill);
    if !look.small {
        geo.details(painter, mid, zoom, look.line, look.rule);
    }
    if !look.outline.is_empty() {
        geo.outline(painter, mid, zoom, Stroke::new(line_width(look.outline.width, zoom), look.outline.color), look.dashed);
    }
}

/// A line's width on the screen, `width` at zoom 1: never too thin to see.
pub fn line_width(width: f32, zoom: f32) -> f32 {
    (width * zoom).max(0.8)
}

impl Geo {
    /// Where the shape's point `p` lands on the screen, its box centred on `mid`.
    pub fn to_screen(&self, mid: Pos2, zoom: f32, p: Pos2) -> Pos2 {
        mid + (p.to_vec2() - self.size * 0.5) * zoom
    }

    /// What is drawn of it, on the screen.
    pub fn rect(&self, mid: Pos2, zoom: f32) -> Rect {
        Rect::from_two_pos(self.to_screen(mid, zoom, self.extent.min), self.to_screen(mid, zoom, self.extent.max))
    }

    /// Half the size, at zoom 1, of the smallest box about its middle that holds what is drawn: an
    /// app's layout takes it for the node's.
    pub fn half(&self) -> Vec2 {
        let c = (self.size * 0.5).to_pos2();
        (self.extent.max - c).max(c - self.extent.min)
    }

    /// Where a wire from its middle to `to` (screen) leaves the shape: its body's outermost
    /// crossing on that line. Its middle when `to` is there or nearer.
    pub fn edge_toward(&self, mid: Pos2, zoom: f32, to: Pos2) -> Pos2 {
        let d = to - mid;
        let c = (self.size * 0.5).to_pos2();
        let far = d.length() / zoom.max(1e-6);
        if far < 1e-3 {
            return mid;
        }
        let u = d.normalized();
        let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
        let mut out = 0.0f32;
        let closed = self.lines.iter().filter(|l| l.colour.is_none()).map(|l| (&l.points, l.closed));
        for (p, closed) in self.body.iter().map(|p| (p, true)).chain(closed) {
            for i in 0..if closed { p.len() } else { p.len() - 1 } {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                let (e, w) = (b - a, a - c);
                let k = cross(u, e);
                if k.abs() < 1e-9 {
                    continue;
                }
                let (t, s) = (cross(w, e) / k, cross(w, u) / k);
                if t > out && (0.0..=1.0).contains(&s) {
                    out = t;
                }
            }
        }
        mid + u * out.min(far) * zoom
    }

    /// Its inside, and what its lines close.
    pub fn fill(&self, painter: &egui::Painter, mid: Pos2, zoom: f32, colour: Color32) {
        self.fill_band(painter, mid, zoom, [f32::MIN, f32::MAX], colour);
        self.fill_cap(painter, mid, zoom, colour);
    }

    /// Its body between two of its abscissas (its own units): an end that is on.
    pub fn fill_band(&self, painter: &egui::Painter, mid: Pos2, zoom: f32, x: [f32; 2], colour: Color32) {
        let cut = self.tris.iter().map(|t| clip_x(t, x[0], x[1]));
        fill(painter, cut.map(|p| p.into_iter().map(|p| self.to_screen(mid, zoom, p)).collect()), colour);
    }

    /// What its lines close past its body (the bulb's cap and its plug).
    pub fn fill_cap(&self, painter: &egui::Painter, mid: Pos2, zoom: f32, colour: Color32) {
        fill(painter, self.cap.iter().map(|t| t.iter().map(|p| self.to_screen(mid, zoom, *p)).collect()), colour);
    }

    /// The lines on it in `line` (a highlight in its own colour), its rules in `rule`.
    pub fn details(&self, painter: &egui::Painter, mid: Pos2, zoom: f32, line: Color32, rule: Color32) {
        for r in self.rules.iter().filter(|_| rule != Color32::TRANSPARENT) {
            painter.line_segment(r.map(|p| self.to_screen(mid, zoom, p)), Stroke::new(line_width(1.0, zoom), rule));
        }
        for l in &self.lines {
            let points = l.points.iter().map(|p| self.to_screen(mid, zoom, *p)).collect();
            let stroke = Stroke::new(line_width(l.width, zoom), l.colour.unwrap_or(line).gamma_multiply(l.opacity));
            painter.add(if l.closed { egui::Shape::closed_line(points, stroke) } else { egui::Shape::line(points, stroke) });
        }
    }

    /// Its body's outline (`stroke` in screen points).
    pub fn outline(&self, painter: &egui::Painter, mid: Pos2, zoom: f32, stroke: Stroke, dashed: bool) {
        for o in &self.body {
            let mut points: Vec<Pos2> = o.iter().map(|p| self.to_screen(mid, zoom, *p)).collect();
            if dashed {
                points.push(points[0]);
                painter.extend(egui::Shape::dashed_line(&points, stroke, (4.0 * zoom).max(2.0), (3.0 * zoom).max(2.0)));
            } else {
                painter.add(egui::Shape::closed_line(points, stroke));
            }
        }
    }

    /// A line round the shape as drawn (`stroke` in screen points): the selection's, the same at
    /// every zoom.
    pub fn contour(&self, painter: &egui::Painter, mid: Pos2, zoom: f32, around: Around, stroke: Stroke) {
        for o in self.contour_lines(zoom, around).iter() {
            painter.add(egui::Shape::closed_line(o.iter().map(|p| self.to_screen(mid, zoom, *p)).collect(), stroke));
        }
    }

    /// Where that line runs, in the shape's units, kept by zoom (to 2 %: under a tenth of a point
    /// of the distance).
    fn contour_lines(&self, zoom: f32, Around { away, small, card }: Around) -> Arc<Loops> {
        type Key = (Shape, [i32; 5], [bool; 2]);
        static KEPT: OnceLock<Mutex<HashMap<Key, Arc<Loops>>>> = OnceLock::new();
        let step = (zoom.max(0.01).ln() * 50.0).round();
        let z = (step / 50.0).exp();
        let shift = card.unwrap_or(Vec2::ZERO) / zoom.max(0.01);
        let r = |v: f32, k: f32| (v * k).round() as i32;
        let key = (self.shape, [r(self.size.x, 4.0), step as i32, r(away, 20.0), r(shift.x, 20.0), r(shift.y, 20.0)], [small, card.is_some()]);
        let mut kept = KEPT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
        if kept.len() > 1000 {
            kept.clear();
        }
        kept.entry(key)
            .or_insert_with(|| {
                let mut lines: Vec<(Vec<Pos2>, bool)> = self.body.iter().map(|o| (o.clone(), true)).collect();
                if !small {
                    lines.extend(self.lines.iter().map(|l| (l.points.clone(), l.closed)));
                }
                if card.is_some() {
                    lines.extend(self.body.iter().map(|o| (o.iter().map(|p| *p + shift).collect(), true)));
                }
                Arc::new(offset_contour(&lines, away / z))
            })
            .clone()
    }
}

/// Convex polygons filled in one colour.
fn fill(painter: &egui::Painter, polys: impl IntoIterator<Item = Vec<Pos2>>, colour: Color32) {
    let mut mesh = egui::Mesh::default();
    for poly in polys {
        let base = mesh.vertices.len() as u32;
        for p in &poly {
            mesh.colored_vertex(*p, colour);
        }
        for k in 1..poly.len().saturating_sub(1) as u32 {
            mesh.add_triangle(base, base + k, base + k + 1);
        }
    }
    if !mesh.is_empty() {
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// Closed lines, in a shape's units.
type Loops = Vec<Vec<Pos2>>;

/// The line `away` outside of `lines` taken together (each closed, filled, or open), round about
/// their corners: where the distance to them is `away`, read on a grid (its squares marched
/// through). Closed loops, the outer ones alone.
fn offset_contour(lines: &[(Vec<Pos2>, bool)], away: f32) -> Loops {
    let sides = |l: &[Pos2], closed: bool| if closed { l.len() } else { l.len().saturating_sub(1) };
    let segs: Vec<[Pos2; 2]> = lines.iter().flat_map(|(l, closed)| (0..sides(l, *closed)).map(move |i| [l[i], l[(i + 1) % l.len()]])).collect();
    if segs.is_empty() || away <= 0.0 {
        return Vec::new();
    }
    let distance = |p: Pos2| {
        let inside = lines.iter().any(|(l, closed)| *closed && holds(l, p));
        if inside { 0.0 } else { segs.iter().map(|[a, b]| crate::canvas::point_segment(p, *a, *b)).fold(f32::MAX, f32::min) }
    };
    let cell = (away * 0.25).clamp(0.5, 2.0);
    let b = segs.iter().fold(Rect::NOTHING, |r, s| r.union(Rect::from_two_pos(s[0], s[1]))).expand(away + 1.5 * cell);
    let (w, h) = ((b.width() / cell).ceil() as usize + 1, (b.height() / cell).ceil() as usize + 1);
    let at = |x: usize, y: usize| b.min + vec2(x as f32, y as f32) * cell;
    let d: Vec<f32> = (0..w * h).map(|k| distance(at(k % w, k / w)) - away).collect();
    // Each square's crossings joined, from one of its edges to another, the shapes always on the
    // same hand. (An edge: its first corner, and whether it goes down.)
    type Edge = (usize, usize, bool);
    let mut next: BTreeMap<Edge, Edge> = Default::default();
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let near = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)].map(|(x, y)| d[y * w + x] < 0.0);
            let edges: [Edge; 4] = [(x, y, false), (x + 1, y, true), (x, y + 1, false), (x, y, true)];
            for k in (0..4).filter(|&k| near[k] && !near[(k + 1) % 4]) {
                if let Some(c) = (1..4).map(|i| (k + i) % 4).find(|&c| !near[c] && near[(c + 1) % 4]) {
                    next.insert(edges[k], edges[c]);
                }
            }
        }
    }
    let point = |(x, y, down): Edge| {
        let (x2, y2) = if down { (x, y + 1) } else { (x + 1, y) };
        let (a, b) = (d[y * w + x], d[y2 * w + x2]);
        at(x, y) + (at(x2, y2) - at(x, y)) * (a / (a - b))
    };
    let mut out = Vec::new();
    while let Some((&start, _)) = next.first_key_value() {
        let (mut e, mut l) = (start, Vec::<Pos2>::new());
        while let Some(n) = next.remove(&e) {
            // (Two crossings about one corner of the grid: one point.)
            let p = point(e);
            if l.last().is_none_or(|q| q.distance(p) > cell * 0.3) {
                l.push(p);
            }
            e = n;
        }
        if l.len() > 1 && l[0].distance(l[l.len() - 1]) <= cell * 0.3 {
            l.pop();
        }
        // (A hole between two shapes turns the other way.)
        if l.len() > 2 && area2(&l) > 0.0 {
            out.push(l);
        }
    }
    out
}

/// Whether `p` is inside the closed line `l`.
fn holds(l: &[Pos2], p: Pos2) -> bool {
    (0..l.len()).fold(false, |odd, i| {
        let (a, b) = (l[i], l[(i + 1) % l.len()]);
        odd != ((a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x))
    })
}

/// Twice a polygon's signed area.
fn area2(p: &[Pos2]) -> f32 {
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| a.x * b.y - b.x * a.y).sum()
}

fn cross3(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b - a).x * (c - b).y - (b - a).y * (c - b).x
}

/// A simple polygon cut in triangles (its ears clipped one by one).
fn triangulate(poly: &[Pos2]) -> Vec<[Pos2; 3]> {
    let mut out = Vec::new();
    if poly.len() < 3 {
        return out;
    }
    let sign = area2(poly).signum();
    let mut idx: Vec<usize> = (0..poly.len()).collect();
    while idx.len() > 3 {
        let m = idx.len();
        let mut cut = None;
        for i in 0..m {
            let (a, b, c) = (poly[idx[(i + m - 1) % m]], poly[idx[i]], poly[idx[(i + 1) % m]]);
            let k = cross3(a, b, c);
            if k.abs() < 1e-6 {
                // (In a line: dropped, nothing lost.)
                cut = Some((i, None));
                break;
            }
            if k.signum() != sign {
                continue;
            }
            // (On its edge too: a point there, an arrow's head on its shaft, is cut across.)
            let inside = |p: Pos2| [cross3(a, b, p), cross3(b, c, p), cross3(c, a, p)].iter().all(|v| v * sign > -1e-3);
            if idx.iter().map(|&j| poly[j]).any(|p| p != a && p != b && p != c && inside(p)) {
                continue;
            }
            cut = Some((i, Some([a, b, c])));
            break;
        }
        match cut {
            Some((i, t)) => {
                out.extend(t);
                idx.remove(i);
            }
            None => break,
        }
    }
    if idx.len() == 3 {
        out.push([poly[idx[0]], poly[idx[1]], poly[idx[2]]]);
    }
    out
}

/// Triangle `t` cut to `x0 ≤ x ≤ x1`: a convex polygon (maybe empty).
fn clip_x(t: &[Pos2; 3], x0: f32, x1: f32) -> Vec<Pos2> {
    let mut poly: Vec<Pos2> = t.to_vec();
    for (edge, keep_above) in [(x0, true), (x1, false)] {
        let ins = |p: Pos2| if keep_above { p.x >= edge } else { p.x <= edge };
        let mut out = Vec::new();
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if ins(a) {
                out.push(a);
            }
            if ins(a) != ins(b) {
                out.push(a + (b - a) * ((edge - a.x) / (b.x - a.x)));
            }
        }
        poly = out;
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    poly
}

/// An SVG path's subpaths (absolute M L H V C Q A Z) as points, their curves cut in short lines,
/// each with whether it is closed.
fn subpaths(d: &str) -> Vec<(Vec<Pos2>, bool)> {
    let mut words: Vec<String> = Vec::new();
    for c in d.chars() {
        match c {
            _ if c.is_ascii_alphabetic() => words.extend([c.to_string(), String::new()]),
            ',' | ' ' => words.push(String::new()),
            '-' if words.last().is_some_and(|w| !w.is_empty()) => words.push(c.to_string()),
            _ => match words.last_mut() {
                Some(w) => w.push(c),
                None => words.push(c.to_string()),
            },
        }
    }
    words.retain(|w| !w.is_empty());
    let mut out: Vec<(Vec<Pos2>, bool)> = Vec::new();
    let mut cur: Vec<Pos2> = Vec::new();
    let (mut i, mut cmd) = (0, 'M');
    while i < words.len() {
        if let Some(c) = words[i].chars().next().filter(char::is_ascii_alphabetic) {
            (cmd, i) = (c, i + 1);
            if c == 'Z' {
                // (Its last point on its first: dropped, the line closes it.)
                if cur.len() > 2 && cur[0].distance(cur[cur.len() - 1]) < 1e-3 {
                    cur.pop();
                }
                out.push((std::mem::take(&mut cur), true));
                continue;
            }
        }
        let mut n = || {
            i += 1;
            words.get(i - 1).and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0)
        };
        let p = cur.last().copied().unwrap_or_default();
        match cmd {
            'M' => {
                let start = pos2(n(), n());
                if cur.len() > 1 {
                    out.push((std::mem::take(&mut cur), false));
                }
                cur = vec![start];
                // (Pairs after a move are lines.)
                cmd = 'L';
            }
            'H' => cur.push(pos2(n(), p.y)),
            'V' => cur.push(pos2(p.x, n())),
            'C' => cubic(&mut cur, [p, pos2(n(), n()), pos2(n(), n()), pos2(n(), n())]),
            'Q' => {
                let (c, b) = (pos2(n(), n()), pos2(n(), n()));
                let k = steps(p.distance(c) + c.distance(b));
                cur.extend((1..=k).map(|j| {
                    let t = j as f32 / k as f32;
                    let u = 1.0 - t;
                    (p.to_vec2() * u * u + c.to_vec2() * 2.0 * u * t + b.to_vec2() * t * t).to_pos2()
                }));
            }
            'A' => {
                let (r, turn) = (vec2(n(), n()), n());
                let (large, sweep) = (n() != 0.0, n() != 0.0);
                arc(&mut cur, p, r, turn, large, sweep, pos2(n(), n()));
            }
            _ => cur.push(pos2(n(), n())),
        }
    }
    if cur.len() > 1 {
        out.push((cur, false));
    }
    out
}

/// How many lines a curve of this length is cut in: round still, zoomed in.
fn steps(length: f32) -> usize {
    (length / 1.5).ceil().clamp(4.0, 24.0) as usize
}

fn cubic(to: &mut Vec<Pos2>, [a, c1, c2, b]: [Pos2; 4]) {
    let k = steps(a.distance(c1) + c1.distance(c2) + c2.distance(b));
    to.extend((1..=k).map(|j| {
        let t = j as f32 / k as f32;
        let u = 1.0 - t;
        (a.to_vec2() * u * u * u + c1.to_vec2() * 3.0 * u * u * t + c2.to_vec2() * 3.0 * u * t * t + b.to_vec2() * t * t * t).to_pos2()
    }));
}

/// An SVG elliptical arc from `p1` to `p2` as cubic curves (SVG 1.1, F.6.5).
fn arc(to: &mut Vec<Pos2>, p1: Pos2, r: Vec2, turn: f32, large: bool, sweep: bool, p2: Pos2) {
    let (mut rx, mut ry) = (r.x.abs() as f64, r.y.abs() as f64);
    if rx == 0.0 || ry == 0.0 || p1 == p2 {
        to.push(p2);
        return;
    }
    let (x1, y1, x2, y2) = (p1.x as f64, p1.y as f64, p2.x as f64, p2.y as f64);
    let (sin, cos) = (turn as f64).to_radians().sin_cos();
    let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
    let (x1p, y1p) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    let l = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if l > 1.0 {
        rx *= l.sqrt();
        ry *= l.sqrt();
    }
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut co = ((rx * rx * ry * ry - den) / den).max(0.0).sqrt();
    if large == sweep {
        co = -co;
    }
    let (cxp, cyp) = (co * rx * y1p / ry, -co * ry * x1p / rx);
    let (cx, cy) = (cos * cxp - sin * cyp + (x1 + x2) / 2.0, sin * cxp + cos * cyp + (y1 + y2) / 2.0);
    let angle = |ux: f64, uy: f64, vx: f64, vy: f64| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let t1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dt = angle((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry);
    if !sweep && dt > 0.0 {
        dt -= std::f64::consts::TAU;
    } else if sweep && dt < 0.0 {
        dt += std::f64::consts::TAU;
    }
    let n = (dt.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = dt / n as f64;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    // (Its point and its slope at angle `t`, `k` of the slope added.)
    let point = |t: f64, k: f64| {
        let (s, c) = t.sin_cos();
        let (px, py) = (cx + rx * c * cos - ry * s * sin, cy + rx * c * sin + ry * s * cos);
        let (tx, ty) = (-rx * s * cos - ry * c * sin, -rx * s * sin + ry * c * cos);
        pos2((px + k * tx) as f32, (py + k * ty) as f32)
    };
    for i in 0..n {
        let (a, b) = (t1 + step * i as f64, t1 + step * (i + 1) as f64);
        let from = to.last().copied().unwrap_or(p1);
        cubic(to, [from, point(a, k), point(b, -k), point(b, 0.0)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(t: &[[Pos2; 3]]) -> f32 {
        t.iter().map(|t| cross3(t[0], t[1], t[2]).abs() * 0.5).sum()
    }

    /// The shapes filled whole, their ends where the designer put them.
    #[test]
    fn the_shapes_fill_and_their_ends() {
        let pill = geo(Shape::Pill, 0.0);
        assert_eq!((pill.size, pill.ends, pill.rules.len()), (PILL, (15.0, 63.0), 2));
        // (A box of 78 × 32, its corners of 9 drawn as quadratic curves: each cuts a sixth of its
        // corner's square.)
        let want = 78.0 * 32.0 - 4.0 * 81.0 / 6.0;
        assert!((area(&pill.tris) - want).abs() < 4.0, "{} {want}", area(&pill.tris));
        let wide = geo(Shape::Pill, 120.0);
        assert_eq!((wide.size.x, wide.ends, wide.rules[1][0].x), (120.0, (15.0, 105.0), 105.0));
        for shape in Shape::ALL {
            let g = geo(shape, 0.0);
            let whole: f32 = g.body.iter().map(|b| area2(b).abs() * 0.5).sum();
            assert!((area(&g.tris) - whole).abs() < 0.01, "{shape:?}: {} of {whole}", area(&g.tris));
            assert!(Rect::from_min_size(Pos2::ZERO, g.size).expand(0.01).contains_rect(g.extent), "{shape:?}: {:?} in {:?}", g.extent, g.size);
        }
        assert!(area(&geo(Shape::Light, 0.0).cap) > 100.0, "the cap and its plug");
        assert!([Shape::Pill, Shape::Camera, Shape::Axis].iter().all(|s| geo(*s, 0.0).cap.is_empty()));
    }

    #[test]
    fn a_path_is_read() {
        let p = subpaths("M9 2.5 A6.5 6.5 0 1 0 9 15.5 A6.5 6.5 0 1 0 9 2.5");
        let b = Rect::from_points(&p[0].0);
        assert!((b.left() - 2.5).abs() < 0.05 && (b.right() - 15.5).abs() < 0.05, "{b:?}");
        let p = subpaths("M0 0 L4 0 V4 H0 Z M1-1,2 3");
        assert_eq!(p, vec![(vec![pos2(0.0, 0.0), pos2(4.0, 0.0), pos2(4.0, 4.0), pos2(0.0, 4.0)], true), (vec![pos2(1.0, -1.0), pos2(2.0, 3.0)], false)]);
    }

    /// A wire from any side stops on the shape, and one along the axis's upright at its tip.
    #[test]
    fn a_wire_meets_the_shape() {
        let mid = pos2(300.0, 200.0);
        for shape in Shape::ALL {
            for z in [0.2f32, 1.0, 2.5] {
                let g = geo(shape, 0.0);
                for k in 0..32 {
                    let to = mid + Vec2::angled(k as f32 * 0.19635) * 500.0 * z;
                    let e = g.edge_toward(mid, z, to);
                    assert!(g.rect(mid, z).expand(0.01).contains(e), "{shape:?} at {z}: {e:?}");
                    let p = ((e - mid) / z + g.size * 0.5).to_pos2();
                    let lines = g.body.iter().chain(g.lines.iter().map(|l| &l.points));
                    let d = lines.flat_map(|l| (0..l.len()).map(move |i| crate::canvas::point_segment(p, l[i], l[(i + 1) % l.len()]))).fold(f32::MAX, f32::min);
                    assert!(d < 0.02, "{shape:?} at {z}: {d} from its line");
                }
                assert_eq!(g.edge_toward(mid, z, mid), mid);
            }
        }
        let up = geo(Shape::Axis, 0.0).edge_toward(mid, 1.0, mid - vec2(0.0, 100.0));
        assert!((up - pos2(300.0, 180.0)).length() < 0.01, "{up:?}");
    }

    /// The selection's line: one round each shape, everywhere as far from it, at any zoom.
    #[test]
    fn the_contour_follows_the_shape() {
        for (shape, card) in [(Shape::Pill, None), (Shape::Light, None), (Shape::Camera, None), (Shape::Axis, None), (Shape::Pill, Some(vec2(4.0, 4.0)))] {
            for z in [0.12f32, 0.25, 0.5, 1.0, 3.0] {
                let (g, away) = (geo(shape, 0.0), 5.0);
                let c = g.contour_lines(z, Around { away, small: false, card });
                assert_eq!(c.len(), 1, "{shape:?} at {z}: one line");
                let mut lines: Vec<(Vec<Pos2>, bool)> = g.body.iter().map(|b| (b.clone(), true)).chain(g.lines.iter().map(|l| (l.points.clone(), l.closed))).collect();
                if let Some(d) = card {
                    lines.extend(g.body.iter().map(|o| (o.iter().map(|p| *p + d / z).collect(), true)));
                }
                for p in &c[0] {
                    let near = lines.iter().flat_map(|(l, closed)| (0..if *closed { l.len() } else { l.len() - 1 }).map(move |i| crate::canvas::point_segment(*p, l[i], l[(i + 1) % l.len()])));
                    let d = near.fold(f32::MAX, f32::min) * z;
                    assert!((d - away).abs() < 0.2, "{shape:?} at {z}: {d} from the shape at {p:?}");
                }
            }
        }
    }

    /// Shapes apart are gone round together, a hole between them left out.
    #[test]
    fn shapes_near_each_other_have_one_contour() {
        let sq = |x: f32, y: f32, s: f32| (vec![pos2(x, y), pos2(x + s, y), pos2(x + s, y + s), pos2(x, y + s)], true);
        assert_eq!(offset_contour(&[sq(0.0, 0.0, 10.0), sq(13.0, 0.0, 10.0)], 3.0).len(), 1);
        assert_eq!(offset_contour(&[sq(0.0, 0.0, 10.0), sq(30.0, 0.0, 10.0)], 3.0).len(), 2);
        let ring = vec![pos2(0.0, 0.0), pos2(40.0, 0.0), pos2(40.0, 40.0), pos2(0.0, 40.0), pos2(0.0, 0.0)];
        assert_eq!(offset_contour(&[(ring, false)], 3.0).len(), 1);
        assert!(offset_contour(&[], 3.0).is_empty());
    }

    #[test]
    fn a_triangle_cut_to_a_band() {
        let t = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(0.0, 10.0)];
        let p = clip_x(&t, f32::MIN, 5.0);
        assert!((area2(&p).abs() * 0.5 - 37.5).abs() < 1e-3, "{p:?}");
        assert!(clip_x(&t, 11.0, f32::MAX).is_empty());
    }
}
