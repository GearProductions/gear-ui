//! Where the nodes of a graph go, and which of them belong together.
//!
//! A graph here is sizes and index pairs: nothing of an application's own.

use std::collections::HashMap;
use std::hash::Hash;

use egui::{Pos2, Vec2};

/// How [`layered`] spaces a graph.
#[derive(Clone, Copy, Debug)]
pub struct Layered {
    /// Room between two layers (x) and between two nodes of a layer (y).
    pub gap: Vec2,
    /// A layer taller than this wraps into columns side by side.
    pub max_height: f32,
    /// How far apart a node's inputs are: a node's place in its layer follows the input it
    /// feeds, so wires into one node do not cross.
    pub port_step: f32,
}

impl Default for Layered {
    fn default() -> Self {
        Self { gap: Vec2::new(70.0, 14.0), max_height: 520.0, port_step: 16.0 }
    }
}

/// A graph that flows left to right, laid out in layers: a node with no output is in the last
/// layer, every other one layer before the nearest node it feeds through its longest way
/// there. Within a layer the nodes are in the order of what they feed (the node, then the
/// input on it), which leaves no two wires into the same layer crossing when every node feeds
/// one other. A layer taller than `max_height` wraps into columns.
///
/// `sizes`: each node's size. `edges`: `(from, to, input)`, node `from` feeding input number
/// `input` of node `to`. Returns each node's top left corner, the graph's own at the origin.
pub fn layered(sizes: &[Vec2], edges: &[(usize, usize, usize)], opts: &Layered) -> Vec<Pos2> {
    let n = sizes.len();
    let edges: Vec<(usize, usize, usize)> = edges.iter().copied().filter(|(a, b, _)| *a < n && *b < n && a != b).collect();
    // How many layers from the last one: the longest way to a node with no output. (A cycle
    // would never settle: the passes are bounded, and what a cycle leaves is still a layout.)
    let mut depth = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for (a, b, _) in &edges {
            if depth[*a] < depth[*b] + 1 && depth[*b] + 1 < n.max(1) {
                depth[*a] = depth[*b] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let deepest = depth.iter().copied().max().unwrap_or(0);
    let mut pos = vec![Pos2::ZERO; n];
    // Columns from the last layer back: (its nodes top to bottom, its width).
    let mut columns: Vec<Vec<(Vec<usize>, f32)>> = Vec::with_capacity(deepest + 1);
    for d in 0..=deepest {
        let mut layer: Vec<(f32, usize)> = (0..n)
            .filter(|i| depth[*i] == d)
            .map(|i| {
                let fed: Vec<f32> = edges.iter().filter(|(a, _, _)| *a == i).map(|(_, b, port)| pos[*b].y + *port as f32 * opts.port_step).collect();
                let key = if fed.is_empty() { f32::MAX } else { fed.iter().sum::<f32>() / fed.len() as f32 };
                (key, i)
            })
            .collect();
        layer.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut cols: Vec<(Vec<usize>, f32)> = Vec::new();
        let mut y = 0.0;
        for (_, i) in layer {
            let h = sizes[i].y;
            if cols.is_empty() || (y > 0.0 && y + h > opts.max_height) {
                cols.push((Vec::new(), 0.0));
                y = 0.0;
            }
            let col = cols.last_mut().unwrap();
            pos[i].y = y;
            col.0.push(i);
            col.1 = col.1.max(sizes[i].x);
            y += h + opts.gap.y;
        }
        columns.push(cols);
    }
    // x, from the first layer on the left. A wrapped layer's columns are a smaller gap apart.
    let mut x = 0.0;
    for cols in columns.iter().rev() {
        for (k, (nodes, width)) in cols.iter().enumerate() {
            if k > 0 {
                x += (opts.gap.x * 0.35).max(12.0);
            }
            for i in nodes {
                pos[*i].x = x;
            }
            x += width;
        }
        if !cols.is_empty() {
            x += opts.gap.x;
        }
    }
    pos
}

/// A name without the number that ends it: "Debris 12", "Debris_12", "Debris #12" and
/// "Debris12" are all of the family "Debris". A name that is only a number is its own.
pub fn stem(name: &str) -> &str {
    let name = name.trim();
    let digits = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if digits.len() == name.len() {
        return name;
    }
    let s = digits.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '_' | '#' | '-' | '.'));
    if s.is_empty() {
        name
    } else {
        s
    }
}

/// A name with every number taken out of it: "Window 3 jet 2" and "Window 4 jet 1" are both
/// "Window jet", so the items of several numbered groups of one thing are one family (as
/// [`stem`], which takes only the number that ends a name, does not see). A name that is only
/// numbers is its own.
pub fn pattern(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.trim().chars() {
        if c.is_ascii_digit() {
            // The number goes, and what ties it to the word before it ("Debris_12", "Debris #12").
            while out.ends_with(['_', '#', '-', '.']) {
                out.pop();
            }
        } else if c.is_whitespace() {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    let out = out.trim();
    if out.is_empty() {
        name.trim().to_string()
    } else {
        out.to_string()
    }
}

/// The items gathered by what they have in common: each group of at least `min` items with
/// the same key, and every other item alone, in the order of each one's first item. A scene of
/// sixty pieces of debris is then one thing to show, not sixty.
pub fn families<K: Eq + Hash>(keys: &[K], min: usize) -> Vec<Vec<usize>> {
    let mut by_key: HashMap<&K, Vec<usize>> = HashMap::new();
    for (i, k) in keys.iter().enumerate() {
        by_key.entry(k).or_default().push(i);
    }
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        let group = &by_key[k];
        if group.len() >= min.max(2) {
            if group[0] == i {
                out.push(group.clone());
            }
        } else {
            out.push(vec![i]);
        }
    }
    out
}

/// `n` cells of `cell` size, `gap` apart, in columns of at most `rows`: each one's top left
/// corner (the first at the origin), and the size of the whole block.
pub fn columns(n: usize, cell: Vec2, gap: Vec2, rows: usize) -> (Vec<Pos2>, Vec2) {
    let rows = rows.max(1);
    let cells = (0..n).map(|i| Pos2::new((i / rows) as f32 * (cell.x + gap.x), (i % rows) as f32 * (cell.y + gap.y))).collect();
    if n == 0 {
        return (cells, Vec2::ZERO);
    }
    let cols = n.div_ceil(rows);
    let used = rows.min(n);
    (cells, Vec2::new(cols as f32 * cell.x + (cols - 1) as f32 * gap.x, used as f32 * cell.y + (used - 1) as f32 * gap.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{vec2, Rect};

    fn overlaps(sizes: &[Vec2], pos: &[Pos2]) -> Option<(usize, usize)> {
        for i in 0..sizes.len() {
            for j in 0..i {
                if Rect::from_min_size(pos[i], sizes[i]).shrink(0.5).intersects(Rect::from_min_size(pos[j], sizes[j]).shrink(0.5)) {
                    return Some((j, i));
                }
            }
        }
        None
    }

    /// Sources feed a stage, the stage and a lamp feed the last stage: three layers, left to
    /// right, nothing over anything.
    #[test]
    fn layers_run_from_sources_to_sinks() {
        let sizes = vec![vec2(160.0, 40.0); 6];
        // 0, 1, 2 -> 3 (inputs 0, 1, 0); 3 -> 5 (input 0); 4 -> 5 (input 1).
        let edges = [(0, 3, 0), (1, 3, 1), (2, 3, 0), (3, 5, 0), (4, 5, 1)];
        let p = layered(&sizes, &edges, &Layered::default());
        assert_eq!(overlaps(&sizes, &p), None);
        assert!(p[0].x < p[3].x && p[3].x < p[5].x);
        assert_eq!(p[3].x, p[4].x, "what feeds the same node is in one layer");
        assert_eq!(p[5].x - (p[3].x + 160.0), 70.0);
        // In the order of the inputs they feed: 0 and 2 (input 0) above 1 (input 1).
        assert!(p[0].y < p[2].y && p[2].y < p[1].y);
        assert!(p[3].y < p[4].y);
    }

    #[test]
    fn a_tall_layer_wraps() {
        let mut sizes = vec![vec2(100.0, 50.0); 40];
        sizes.push(vec2(120.0, 80.0));
        let edges: Vec<(usize, usize, usize)> = (0..40).map(|i| (i, 40, 0)).collect();
        let opts = Layered { max_height: 400.0, ..Layered::default() };
        let p = layered(&sizes, &edges, &opts);
        assert_eq!(overlaps(&sizes, &p), None);
        let bottom = (0..40).map(|i| p[i].y + 50.0).fold(0.0, f32::max);
        assert!(bottom <= 400.0, "a column ends at {bottom}");
        assert!((0..40).all(|i| p[i].x + 100.0 <= p[40].x), "the sink is right of every column");
    }

    #[test]
    fn a_cycle_or_a_stray_edge_still_gives_places() {
        let sizes = vec![vec2(100.0, 40.0); 3];
        let p = layered(&sizes, &[(0, 1, 0), (1, 0, 0), (2, 9, 0), (2, 2, 0)], &Layered::default());
        assert_eq!(p.len(), 3);
        assert!(p.iter().all(|q| q.x.is_finite() && q.y.is_finite()));
        assert!(layered(&[], &[], &Layered::default()).is_empty());
    }

    #[test]
    fn a_name_loses_the_number_that_ends_it() {
        for (name, s) in [("Debris 12", "Debris"), ("Debris_3", "Debris"), ("Debris #4", "Debris"), ("Finger12", "Finger"), ("Window 3 jet", "Window 3 jet"), ("Dust skirt 1", "Dust skirt"), ("42", "42"), ("Car", "Car"), (" Pole 7 ", "Pole"), ("Chain copy 2", "Chain copy")] {
            assert_eq!(stem(name), s, "{name}");
        }
    }

    #[test]
    fn a_pattern_is_a_name_without_its_numbers() {
        for (name, p) in [("Window 3 jet 2", "Window jet"), ("Window 4 jet 1", "Window jet"), ("Debris 12", "Debris"), ("Debris_3", "Debris"), ("Debris #4", "Debris"), ("Finger12", "Finger"), ("42", "42"), ("Car", "Car"), (" Pole 7 ", "Pole"), ("Dust off the front 1", "Dust off the front")] {
            assert_eq!(pattern(name), p, "{name}");
        }
    }

    #[test]
    fn items_of_one_name_make_a_family() {
        let names = ["Debris 1", "Charge", "Debris 2", "Finger 1", "Debris 3", "Finger 2"];
        let keys: Vec<&str> = names.iter().map(|n| stem(n)).collect();
        assert_eq!(families(&keys, 3), vec![vec![0, 2, 4], vec![1], vec![3], vec![5]]);
        assert_eq!(families(&keys, 2), vec![vec![0, 2, 4], vec![1], vec![3, 5]]);
    }

    #[test]
    fn cells_fill_columns() {
        let (cells, size) = columns(7, vec2(100.0, 20.0), vec2(8.0, 4.0), 3);
        assert_eq!(cells[0], Pos2::new(0.0, 0.0));
        assert_eq!(cells[3], Pos2::new(108.0, 0.0));
        assert_eq!(cells[6], Pos2::new(216.0, 0.0));
        assert_eq!(size, vec2(316.0, 68.0));
        assert_eq!(columns(2, vec2(100.0, 20.0), vec2(8.0, 4.0), 3).1, vec2(100.0, 44.0));
        assert_eq!(columns(0, vec2(100.0, 20.0), vec2(8.0, 4.0), 3).1, Vec2::ZERO);
    }
}
