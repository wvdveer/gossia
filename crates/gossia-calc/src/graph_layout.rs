//! Laying out diagrams (DESIGN.md, "Diagrams, 0.8.0"): boxes of given sizes
//! and the edges between them, placed by Gossia rather than by hand.
//!
//! - [`layered`] puts the boxes of a graph in ranks along the direction of
//!   its edges, in the steps of Sugiyama's method: cycles broken, ranks,
//!   placeholders for long edges, fewer crossings, places within the ranks,
//!   and routes.
//! - [`tree`] lays out a forest as tidy trees, each parent centred over its
//!   children, with leaves optionally stacked in a column.
//!
//! Both work in "down" coordinates (ranks along y) and turn the result for
//! the other directions. Sizes and places are in points.

use std::collections::HashMap;

/// The way the edges point (layered) or the tree grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Down,
    Right,
    Up,
    Left,
}

impl Direction {
    /// `down`, `right`, `up` or `left` (also Mermaid's `TB`, `TD`, `LR`, `BT`
    /// and `RL`).
    pub fn parse(text: &str) -> Option<Direction> {
        Some(match text.to_ascii_lowercase().as_str() {
            "down" | "tb" | "td" => Direction::Down,
            "right" | "lr" => Direction::Right,
            "up" | "bt" => Direction::Up,
            "left" | "rl" => Direction::Left,
            _ => return None,
        })
    }

    fn across(self) -> bool {
        matches!(self, Direction::Right | Direction::Left)
    }
}

/// What both layouts take besides the boxes and edges.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub direction: Direction,
    /// Between boxes of one rank.
    pub node_gap: f64,
    /// Between ranks.
    pub rank_gap: f64,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            direction: Direction::Down,
            node_gap: 16.0,
            rank_gap: 40.0,
        }
    }
}

/// Where everything goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// The centre of each box.
    pub centres: Vec<(f64, f64)>,
    /// The route of each edge, from its first box to its second. Empty for
    /// an edge from a box to itself (the caller draws a loop) and, in a
    /// tree, for a root.
    pub routes: Vec<Vec<(f64, f64)>>,
    pub width: f64,
    pub height: f64,
}

/// The most boxes, edges, and boxes with placeholders a layout takes.
pub const MAX_BOXES: usize = 5_000;
pub const MAX_EDGES: usize = 20_000;
pub const MAX_WITH_PLACEHOLDERS: usize = 50_000;

/// Why a layout was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutError {
    TooMany(String),
    Bad(String),
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LayoutError::TooMany(s) | LayoutError::Bad(s) => f.write_str(s),
        }
    }
}

fn check_sizes(sizes: &[(f64, f64)], opts: &Options) -> Result<(), LayoutError> {
    if sizes.len() > MAX_BOXES {
        return Err(LayoutError::TooMany(format!(
            "a diagram has at most {MAX_BOXES} boxes, not {}",
            sizes.len()
        )));
    }
    for &(w, h) in sizes {
        if !(w.is_finite() && h.is_finite() && w >= 0.0 && h >= 0.0) {
            return Err(LayoutError::Bad(
                "the sizes of boxes must be finite and not negative".to_owned(),
            ));
        }
    }
    for g in [opts.node_gap, opts.rank_gap] {
        if !(g.is_finite() && g >= 0.0) {
            return Err(LayoutError::Bad(
                "the gaps must be finite and not negative".to_owned(),
            ));
        }
    }
    Ok(())
}

/// Sizes as the "down" layout sees them.
fn turned_sizes(sizes: &[(f64, f64)], dir: Direction) -> Vec<(f64, f64)> {
    if dir.across() {
        sizes.iter().map(|&(w, h)| (h, w)).collect()
    } else {
        sizes.to_vec()
    }
}

/// Turns a "down" layout to its direction.
fn turn(mut layout: Layout, dir: Direction) -> Layout {
    let (w, h) = (layout.width, layout.height);
    let f = |(x, y): (f64, f64)| match dir {
        Direction::Down => (x, y),
        Direction::Up => (x, h - y),
        Direction::Right => (y, x),
        Direction::Left => (h - y, x),
    };
    for c in &mut layout.centres {
        *c = f(*c);
    }
    for r in &mut layout.routes {
        for p in r.iter_mut() {
            *p = f(*p);
        }
    }
    if dir.across() {
        layout.width = h;
        layout.height = w;
    }
    layout
}

// ------------------------------------------------------------------ layered

/// Lays out a graph in ranks. `edges` are pairs of indices into `sizes`.
pub fn layered(
    sizes: &[(f64, f64)],
    edges: &[(usize, usize)],
    opts: &Options,
) -> Result<Layout, LayoutError> {
    check_sizes(sizes, opts)?;
    if edges.len() > MAX_EDGES {
        return Err(LayoutError::TooMany(format!(
            "a diagram has at most {MAX_EDGES} edges, not {}",
            edges.len()
        )));
    }
    let n = sizes.len();
    for &(a, b) in edges {
        if a >= n || b >= n {
            return Err(LayoutError::Bad(format!(
                "an edge names box {}, but there are {n} boxes",
                a.max(b)
            )));
        }
    }
    let down = turned_sizes(sizes, opts.direction);

    // The edges once each, as pairs not caring which way they point for the
    // parts, but keeping it for the layout.
    let mut unique: Vec<(usize, usize)> = Vec::new();
    let mut unique_of: HashMap<(usize, usize), usize> = HashMap::new();
    let mut edge_unique = vec![usize::MAX; edges.len()];
    for (k, &(a, b)) in edges.iter().enumerate() {
        if a == b {
            continue;
        }
        let u = *unique_of.entry((a, b)).or_insert_with(|| {
            unique.push((a, b));
            unique.len() - 1
        });
        edge_unique[k] = u;
    }

    // The separate parts, by union-find.
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for &(a, b) in &unique {
        let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
        if ra != rb {
            parent[ra.max(rb)] = ra.min(rb);
        }
    }
    let mut parts: Vec<Vec<usize>> = Vec::new();
    let mut part_of_root: HashMap<usize, usize> = HashMap::new();
    for i in 0..n {
        let r = find(&mut parent, i);
        let p = *part_of_root.entry(r).or_insert_with(|| {
            parts.push(Vec::new());
            parts.len() - 1
        });
        parts[p].push(i);
    }
    // The largest first; the order of their first boxes otherwise.
    parts.sort_by(|a, b| b.len().cmp(&a.len()).then(a[0].cmp(&b[0])));

    let mut part_edges: Vec<Vec<usize>> = vec![Vec::new(); parts.len()];
    let mut part_index = vec![0usize; n];
    let mut local = vec![0usize; n];
    for (p, members) in parts.iter().enumerate() {
        for (l, &i) in members.iter().enumerate() {
            part_index[i] = p;
            local[i] = l;
        }
    }
    for (u, &(a, _)) in unique.iter().enumerate() {
        part_edges[part_index[a]].push(u);
    }

    let mut centres = vec![(0.0, 0.0); n];
    let mut unique_routes: Vec<Vec<(f64, f64)>> = vec![Vec::new(); unique.len()];
    let mut placeholders = 0usize;
    let mut x0 = 0.0f64;
    let mut height = 0.0f64;
    for (p, members) in parts.iter().enumerate() {
        let sz: Vec<(f64, f64)> = members.iter().map(|&i| down[i]).collect();
        let es: Vec<(usize, usize)> = part_edges[p]
            .iter()
            .map(|&u| (local[unique[u].0], local[unique[u].1]))
            .collect();
        let part = layered_part(&sz, &es, opts, &mut placeholders)?;
        for (l, &i) in members.iter().enumerate() {
            centres[i] = (part.centres[l].0 + x0, part.centres[l].1);
        }
        for (k, &u) in part_edges[p].iter().enumerate() {
            unique_routes[u] = part.routes[k].iter().map(|&(x, y)| (x + x0, y)).collect();
        }
        x0 += part.width + opts.node_gap * 2.0;
        height = height.max(part.height);
    }
    let width = if parts.is_empty() {
        0.0
    } else {
        x0 - opts.node_gap * 2.0
    };
    let routes = edge_unique
        .iter()
        .map(|&u| {
            if u == usize::MAX {
                Vec::new()
            } else {
                unique_routes[u].clone()
            }
        })
        .collect();
    Ok(turn(
        Layout {
            centres,
            routes,
            width,
            height,
        },
        opts.direction,
    ))
}

/// One connected part. `edges` are distinct and none is a loop.
fn layered_part(
    sizes: &[(f64, f64)],
    edges: &[(usize, usize)],
    opts: &Options,
    placeholders: &mut usize,
) -> Result<Layout, LayoutError> {
    let n = sizes.len();
    let mut outs: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (k, &(a, _)) in edges.iter().enumerate() {
        outs[a].push(k);
    }

    // 1. Cycles: the edges that close one, found depth first from the boxes
    // in order, are turned round.
    let mut reversed = vec![false; edges.len()];
    {
        // 0 not seen, 1 on the path, 2 done.
        let mut state = vec![0u8; n];
        for start in 0..n {
            if state[start] != 0 {
                continue;
            }
            let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
            state[start] = 1;
            while let Some(top) = stack.last_mut() {
                let v = top.0;
                if top.1 < outs[v].len() {
                    let k = outs[v][top.1];
                    top.1 += 1;
                    let w = edges[k].1;
                    match state[w] {
                        0 => {
                            state[w] = 1;
                            stack.push((w, 0));
                        }
                        1 => reversed[k] = true,
                        _ => {}
                    }
                } else {
                    state[v] = 2;
                    stack.pop();
                }
            }
        }
    }
    // The edges as the layout sees them, pointing down, once each.
    let oriented: Vec<(usize, usize)> = edges
        .iter()
        .zip(&reversed)
        .map(|(&(a, b), &r)| if r { (b, a) } else { (a, b) })
        .collect();
    let mut down_of: HashMap<(usize, usize), usize> = HashMap::new();
    let mut downs: Vec<(usize, usize)> = Vec::new();
    let edge_down: Vec<usize> = oriented
        .iter()
        .map(|&e| {
            *down_of.entry(e).or_insert_with(|| {
                downs.push(e);
                downs.len() - 1
            })
        })
        .collect();
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut pred: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b) in &downs {
        succ[a].push(b);
        pred[b].push(a);
    }

    // 2. Ranks: the longest path from a start, then each start moved down
    // to just above its nearest successor.
    let mut rank = vec![0usize; n];
    {
        let mut waiting: Vec<usize> = pred.iter().map(|p| p.len()).collect();
        let mut ready: Vec<usize> = (0..n).filter(|&i| waiting[i] == 0).rev().collect();
        let mut order = Vec::with_capacity(n);
        while let Some(v) = ready.pop() {
            order.push(v);
            for &w in &succ[v] {
                rank[w] = rank[w].max(rank[v] + 1);
                waiting[w] -= 1;
                if waiting[w] == 0 {
                    ready.push(w);
                }
            }
        }
        debug_assert_eq!(order.len(), n, "the cycles were broken");
        for v in 0..n {
            if pred[v].is_empty() && !succ[v].is_empty() {
                rank[v] = succ[v].iter().map(|&w| rank[w]).min().unwrap() - 1;
            }
        }
    }
    let ranks = rank.iter().copied().max().map_or(0, |m| m + 1);

    // 3. Placeholders: a node in each rank a long edge crosses. Nodes 0..n
    // are the boxes; the rest are placeholders, of no size.
    let mut node_rank = rank.clone();
    let mut node_size = sizes.to_vec();
    let mut up: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut below: Vec<Vec<usize>> = vec![Vec::new(); n];
    // The nodes each edge passes through, its ends included.
    let mut chains: Vec<Vec<usize>> = Vec::with_capacity(downs.len());
    for &(a, b) in &downs {
        let mut chain = vec![a];
        let mut prev = a;
        for r in rank[a] + 1..rank[b] {
            let d = node_rank.len();
            *placeholders += 1;
            if n + *placeholders > MAX_WITH_PLACEHOLDERS {
                return Err(LayoutError::TooMany(format!(
                    "this diagram's long edges need more than {MAX_WITH_PLACEHOLDERS} \
                     places; draw fewer boxes or edges"
                )));
            }
            node_rank.push(r);
            node_size.push((0.0, 0.0));
            up.push(Vec::new());
            below.push(Vec::new());
            below[prev].push(d);
            up[d].push(prev);
            chain.push(d);
            prev = d;
        }
        below[prev].push(b);
        up[b].push(prev);
        chain.push(b);
        chains.push(chain);
    }
    let total = node_rank.len();
    let is_box = |v: usize| v < n;

    // 4. Order within the ranks. First, depth first from the starts in the
    // order given, so that what was written together starts together.
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); ranks];
    {
        let mut seen = vec![false; total];
        let mut roots: Vec<usize> = (0..n).filter(|&v| up[v].is_empty()).collect();
        roots.extend(0..n);
        for r in roots {
            if seen[r] {
                continue;
            }
            let mut stack = vec![r];
            while let Some(v) = stack.pop() {
                if seen[v] {
                    continue;
                }
                seen[v] = true;
                layers[node_rank[v]].push(v);
                for &w in below[v].iter().rev() {
                    if !seen[w] {
                        stack.push(w);
                    }
                }
            }
        }
    }
    let mut pos = vec![0usize; total];
    let set_pos = |layers: &Vec<Vec<usize>>, pos: &mut Vec<usize>| {
        for layer in layers {
            for (i, &v) in layer.iter().enumerate() {
                pos[v] = i;
            }
        }
    };
    set_pos(&layers, &mut pos);
    let crossings = |layers: &Vec<Vec<usize>>, pos: &Vec<usize>| -> usize {
        (0..ranks.saturating_sub(1))
            .map(|r| crossings_between(&layers[r], &layers[r + 1], &below, pos))
            .sum()
    };
    let mut best = layers.clone();
    let mut best_count = crossings(&layers, &pos);
    let mut sweeps = 0;
    while best_count > 0 && sweeps < 24 {
        let before = best_count;
        for downward in [true, false] {
            sweeps += 1;
            let range: Vec<usize> = if downward {
                (1..ranks).collect()
            } else {
                (0..ranks.saturating_sub(1)).rev().collect()
            };
            for r in range {
                let nbrs = if downward { &up } else { &below };
                let mut keyed: Vec<(f64, usize)> = layers[r]
                    .iter()
                    .map(|&v| {
                        let ns = &nbrs[v];
                        let key = if ns.is_empty() {
                            pos[v] as f64
                        } else {
                            ns.iter().map(|&w| pos[w] as f64).sum::<f64>() / ns.len() as f64
                        };
                        (key, v)
                    })
                    .collect();
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
                layers[r] = keyed.into_iter().map(|(_, v)| v).collect();
                for (i, &v) in layers[r].iter().enumerate() {
                    pos[v] = i;
                }
            }
            transpose(&mut layers, &mut pos, &up, &below);
            let count = crossings(&layers, &pos);
            if count < best_count {
                best_count = count;
                best = layers.clone();
            }
        }
        if best_count >= before {
            break;
        }
    }
    let layers = best;
    set_pos(&layers, &mut pos);

    // 5. Places within the ranks.
    let gap = opts.node_gap;
    let sep = |a: usize, b: usize| -> f64 {
        let g = if is_box(a) && is_box(b) {
            gap
        } else {
            gap / 2.0
        };
        node_size[a].0 / 2.0 + node_size[b].0 / 2.0 + g
    };
    let mut x = vec![0.0f64; total];
    for layer in &layers {
        let mut at = 0.0;
        for (i, &v) in layer.iter().enumerate() {
            if i > 0 {
                at += sep(layer[i - 1], v);
            } else {
                at = node_size[v].0 / 2.0;
            }
            x[v] = at;
        }
    }
    // Centre the ranks on the widest one to start from.
    {
        let spans: Vec<(f64, f64)> = layers
            .iter()
            .map(|l| {
                if l.is_empty() {
                    (0.0, 0.0)
                } else {
                    let a = l[0];
                    let b = l[l.len() - 1];
                    (x[a] - node_size[a].0 / 2.0, x[b] + node_size[b].0 / 2.0)
                }
            })
            .collect();
        let widest = spans.iter().map(|s| s.1 - s.0).fold(0.0, f64::max);
        for (l, s) in layers.iter().zip(&spans) {
            let shift = (widest - (s.1 - s.0)) / 2.0;
            for &v in l {
                x[v] += shift;
            }
        }
    }
    let rounds: [Option<bool>; 9] = [
        Some(true),
        Some(false),
        Some(true),
        Some(false),
        Some(true),
        Some(false),
        Some(true),
        Some(false),
        None,
    ];
    for round in rounds {
        let order: Vec<usize> = match round {
            Some(true) => (1..ranks).collect(),
            Some(false) => (0..ranks.saturating_sub(1)).rev().collect(),
            None => (0..ranks).collect(),
        };
        for r in order {
            let layer = &layers[r];
            let wanted: Vec<Option<f64>> = layer
                .iter()
                .map(|&v| {
                    let mut xs: Vec<f64> = match round {
                        Some(true) => up[v].iter().map(|&w| x[w]).collect(),
                        Some(false) => below[v].iter().map(|&w| x[w]).collect(),
                        None => up[v].iter().chain(&below[v]).map(|&w| x[w]).collect(),
                    };
                    median(&mut xs)
                })
                .collect();
            let priority: Vec<usize> = layer
                .iter()
                .map(|&v| {
                    if !is_box(v) {
                        usize::MAX
                    } else {
                        match round {
                            Some(true) => up[v].len(),
                            Some(false) => below[v].len(),
                            None => up[v].len() + below[v].len(),
                        }
                    }
                })
                .collect();
            place_by_priority(layer, &wanted, &priority, &mut x, &sep);
        }
    }
    let left = (0..total)
        .map(|v| x[v] - node_size[v].0 / 2.0)
        .fold(f64::INFINITY, f64::min);
    let left = if left.is_finite() { left } else { 0.0 };
    for v in x.iter_mut() {
        *v -= left;
    }
    let width = (0..total)
        .map(|v| x[v] + node_size[v].0 / 2.0)
        .fold(0.0, f64::max);

    // Ranks as thick as their largest box.
    let thick: Vec<f64> = layers
        .iter()
        .map(|l| l.iter().map(|&v| node_size[v].1).fold(0.0, f64::max))
        .collect();
    let mut rank_y = vec![0.0f64; ranks];
    let mut at = 0.0;
    for r in 0..ranks {
        rank_y[r] = at + thick[r] / 2.0;
        at += thick[r] + opts.rank_gap;
    }
    let height = if ranks == 0 { 0.0 } else { at - opts.rank_gap };
    let y = |v: usize| rank_y[node_rank[v]];

    // 6. Routes, with the ends of the edges at a box spread along its side
    // in the order of what they lead to.
    let mut out_offset: Vec<f64> = vec![0.0; chains.len()];
    let mut in_offset: Vec<f64> = vec![0.0; chains.len()];
    {
        let mut by_tail: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut by_head: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (k, c) in chains.iter().enumerate() {
            by_tail[c[0]].push(k);
            by_head[c[c.len() - 1]].push(k);
        }
        let spread =
            |list: &mut Vec<usize>, key: &dyn Fn(usize) -> f64, w: f64, out: &mut [f64]| {
                list.sort_by(|&a, &b| key(a).total_cmp(&key(b)));
                let m = list.len();
                if m < 2 {
                    return;
                }
                let span = w * 0.6;
                for (i, &k) in list.iter().enumerate() {
                    out[k] = ((i + 1) as f64 / (m + 1) as f64 - 0.5) * span;
                }
            };
        for v in 0..n {
            let w = node_size[v].0;
            spread(&mut by_tail[v], &|k| x[chains[k][1]], w, &mut out_offset);
            spread(
                &mut by_head[v],
                &|k| x[chains[k][chains[k].len() - 2]],
                w,
                &mut in_offset,
            );
        }
    }
    let mut down_routes: Vec<Vec<(f64, f64)>> = Vec::with_capacity(chains.len());
    for (k, chain) in chains.iter().enumerate() {
        let a = chain[0];
        let b = chain[chain.len() - 1];
        let mut route = vec![(x[a] + out_offset[k], y(a) + node_size[a].1 / 2.0)];
        for &d in &chain[1..chain.len() - 1] {
            let r = node_rank[d];
            let half = thick[r] / 2.0;
            if half > 0.0 {
                route.push((x[d], rank_y[r] - half));
                route.push((x[d], rank_y[r] + half));
            } else {
                route.push((x[d], rank_y[r]));
            }
        }
        route.push((x[b] + in_offset[k], y(b) - node_size[b].1 / 2.0));
        down_routes.push(route);
    }
    let routes = edge_down
        .iter()
        .zip(&reversed)
        .map(|(&d, &r)| {
            let mut route = down_routes[d].clone();
            if r {
                route.reverse();
            }
            route
        })
        .collect();
    Ok(Layout {
        centres: (0..n).map(|v| (x[v], y(v))).collect(),
        routes,
        width,
        height,
    })
}

fn median(xs: &mut [f64]) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(f64::total_cmp);
    let m = xs.len();
    Some(if m % 2 == 1 {
        xs[m / 2]
    } else {
        (xs[m / 2 - 1] + xs[m / 2]) / 2.0
    })
}

/// Sugiyama's priority method for one rank: each node, highest priority
/// first, as near as it can be to where it wants to be without moving a
/// node placed before it, pushing those not yet placed aside.
fn place_by_priority(
    layer: &[usize],
    wanted: &[Option<f64>],
    priority: &[usize],
    x: &mut [f64],
    sep: &dyn Fn(usize, usize) -> f64,
) {
    let m = layer.len();
    let mut order: Vec<usize> = (0..m).collect();
    order.sort_by(|&a, &b| priority[b].cmp(&priority[a]).then(a.cmp(&b)));
    let mut placed = vec![false; m];
    for i in order {
        let Some(target) = wanted[i] else {
            placed[i] = true;
            continue;
        };
        // How far left and right it may go, kept clear of the placed nodes
        // with room for the others between.
        let mut lo = f64::NEG_INFINITY;
        let mut room = 0.0;
        for j in (0..i).rev() {
            room += sep(layer[j], layer[j + 1]);
            if placed[j] {
                lo = x[layer[j]] + room;
                break;
            }
        }
        let mut hi = f64::INFINITY;
        let mut room = 0.0;
        for j in i + 1..m {
            room += sep(layer[j - 1], layer[j]);
            if placed[j] {
                hi = x[layer[j]] - room;
                break;
            }
        }
        let at = if lo > hi { lo } else { target.clamp(lo, hi) };
        x[layer[i]] = at;
        placed[i] = true;
        for j in (0..i).rev() {
            if placed[j] {
                break;
            }
            let limit = x[layer[j + 1]] - sep(layer[j], layer[j + 1]);
            if x[layer[j]] > limit {
                x[layer[j]] = limit;
            } else {
                break;
            }
        }
        for j in i + 1..m {
            if placed[j] {
                break;
            }
            let limit = x[layer[j - 1]] + sep(layer[j - 1], layer[j]);
            if x[layer[j]] < limit {
                x[layer[j]] = limit;
            } else {
                break;
            }
        }
    }
}

/// The crossings between the edges from `upper` to `lower`, counted with a
/// Fenwick tree (Barth, Jünger and Mutzel).
fn crossings_between(
    upper: &[usize],
    lower: &[usize],
    below: &[Vec<usize>],
    pos: &[usize],
) -> usize {
    let mut targets: Vec<usize> = Vec::new();
    for &v in upper {
        let mut ps: Vec<usize> = below[v].iter().map(|&w| pos[w]).collect();
        ps.sort_unstable();
        targets.extend(ps);
    }
    let size = lower.len();
    if size == 0 || targets.len() < 2 {
        return 0;
    }
    let mut tree = vec![0usize; size + 1];
    let mut count = 0;
    for (seen, &p) in targets.iter().enumerate() {
        // Those seen so far that end to the right of p.
        let mut i = p + 1;
        let mut not_greater = 0;
        while i > 0 {
            not_greater += tree[i];
            i &= i - 1;
        }
        count += seen - not_greater;
        let mut i = p + 1;
        while i <= size {
            tree[i] += 1;
            i += i.isolate_lowest_one();
        }
    }
    count
}

/// Swaps neighbours in a rank while that crosses less, for a few rounds.
fn transpose(
    layers: &mut [Vec<usize>],
    pos: &mut [usize],
    up: &[Vec<usize>],
    below: &[Vec<usize>],
) {
    // The crossings among the edges of u and v to one side, u left of v.
    let pair = |u: usize, v: usize, nb: &[Vec<usize>], pos: &[usize]| -> usize {
        let mut c = 0;
        for &a in &nb[u] {
            for &b in &nb[v] {
                if pos[a] > pos[b] {
                    c += 1;
                }
            }
        }
        c
    };
    for _ in 0..4 {
        let mut better = false;
        for layer in layers.iter_mut() {
            for i in 0..layer.len().saturating_sub(1) {
                let (u, v) = (layer[i], layer[i + 1]);
                let now = pair(u, v, up, pos) + pair(u, v, below, pos);
                let swapped = pair(v, u, up, pos) + pair(v, u, below, pos);
                if swapped < now {
                    layer.swap(i, i + 1);
                    pos[u] = i + 1;
                    pos[v] = i;
                    better = true;
                }
            }
        }
        if !better {
            break;
        }
    }
}

// --------------------------------------------------------------------- tree

/// Lays out a forest. `parents[i]` is the index of box `i`'s parent, or
/// `None` for a root; children keep the order of their indices. With
/// `stack_leaves`, the children of a box that are all leaves (two or more)
/// go in a column under it, a little to the side.
///
/// Each route goes from the parent to the box (empty for a root): down from
/// the parent, across, and down into the child; a stacked leaf is reached
/// from the side, off a line down the column.
pub fn tree(
    sizes: &[(f64, f64)],
    parents: &[Option<usize>],
    stack_leaves: bool,
    opts: &Options,
) -> Result<Layout, LayoutError> {
    check_sizes(sizes, opts)?;
    let n = sizes.len();
    if parents.len() != n {
        return Err(LayoutError::Bad(format!(
            "there are {} parents for {n} boxes",
            parents.len()
        )));
    }
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut roots = Vec::new();
    for (i, p) in parents.iter().enumerate() {
        match *p {
            Some(p) if p >= n => {
                return Err(LayoutError::Bad(format!(
                    "box {i} has parent {p}, but there are {n} boxes"
                )));
            }
            Some(p) => children[p].push(i),
            None => roots.push(i),
        }
    }
    // Depths, from the roots; a box not reached is in a circle.
    let mut depth = vec![usize::MAX; n];
    let mut order = Vec::with_capacity(n);
    for &r in &roots {
        depth[r] = 0;
        let mut stack = vec![r];
        while let Some(v) = stack.pop() {
            order.push(v);
            for &c in children[v].iter().rev() {
                depth[c] = depth[v] + 1;
                stack.push(c);
            }
        }
    }
    if let Some(i) = (0..n).find(|&i| depth[i] == usize::MAX) {
        return Err(LayoutError::Bad(format!(
            "box {i} is in a circle of parents, with no root above it"
        )));
    }
    let down = turned_sizes(sizes, opts.direction);
    let gap = opts.node_gap;
    let stacked: Vec<bool> = (0..n)
        .map(|v| {
            stack_leaves
                && children[v].len() >= 2
                && children[v].iter().all(|&c| children[c].is_empty())
        })
        .collect();
    let in_column = |c: usize| parents[c].is_some_and(|p| stacked[p]);

    // Level thickness from the boxes not in a column; the levels go on
    // past the deepest with no thickness, for columns that hang into them.
    let levels = depth.iter().copied().max().map_or(0, |m| m + 1);
    let mut thick = vec![0.0f64; levels];
    for v in 0..n {
        if !in_column(v) {
            thick[depth[v]] = thick[depth[v]].max(down[v].1);
        }
    }
    let mut level_top = Vec::with_capacity(levels);
    let mut at = 0.0;
    for t in &thick {
        level_top.push(at);
        at += t + opts.rank_gap;
    }
    let past = at;
    let top_of = |d: usize| -> f64 {
        if d < levels {
            level_top[d]
        } else {
            past + (d - levels) as f64 * opts.rank_gap
        }
    };
    let thick_of = |d: usize| -> f64 { if d < levels { thick[d] } else { 0.0 } };
    // The deepest level a column from y0 to y1 reaches.
    let level_at = |y1: f64, from: usize| -> usize {
        let mut d = from;
        while top_of(d + 1) < y1 {
            d += 1;
        }
        d
    };

    // Each subtree's contour, level by level from its root: the left and
    // right edges relative to the root's centre. Children's offsets from
    // their parent's centre.
    let indent = 12.0f64;
    let vgap = (gap / 2.0).max(4.0);
    let mut offset = vec![0.0f64; n];
    let mut column_y = vec![0.0f64; n];
    let mut contour: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
    for &v in order.iter().rev() {
        let (w, _) = down[v];
        let mut own = vec![(-w / 2.0, w / 2.0)];
        if children[v].is_empty() {
            contour[v] = own;
            continue;
        }
        if stacked[v] {
            // A column from the parent's left side plus an indent.
            let d = depth[v];
            let left = -w / 2.0 + indent;
            let mut y = top_of(d) + thick_of(d) + opts.rank_gap * 0.6;
            let mut right = w / 2.0;
            for &c in &children[v] {
                let (cw, ch) = down[c];
                offset[c] = left + cw / 2.0;
                column_y[c] = y + ch / 2.0;
                y += ch + vgap;
                right = right.max(left + cw);
            }
            let end = y - vgap;
            let last = level_at(end, d + 1);
            for _ in d + 1..=last {
                own.push((-w / 2.0, right));
            }
            contour[v] = own;
            continue;
        }
        // Children packed left to right, each as close as the contours
        // allow, then the parent centred over the first and last.
        let mut acc: Vec<(f64, f64)> = Vec::new();
        let mut at = Vec::with_capacity(children[v].len());
        for &c in &children[v] {
            let cc = &contour[c];
            let mut shift = 0.0f64;
            if !acc.is_empty() {
                shift = f64::NEG_INFINITY;
                for (a, b) in acc.iter().zip(cc) {
                    shift = shift.max(a.1 - b.0 + gap);
                }
                if shift == f64::NEG_INFINITY {
                    shift = 0.0;
                }
            }
            for (i, &(l, r)) in cc.iter().enumerate() {
                if i < acc.len() {
                    acc[i].1 = r + shift;
                } else {
                    acc.push((l + shift, r + shift));
                }
            }
            at.push(shift);
        }
        let mid = (at[0] + at[at.len() - 1]) / 2.0;
        for (&c, s) in children[v].iter().zip(&at) {
            offset[c] = s - mid;
        }
        for (l, r) in acc {
            own.push((l - mid, r - mid));
        }
        contour[v] = own;
    }

    // Roots side by side, as close as their contours allow.
    let mut x = vec![0.0f64; n];
    let mut acc: Vec<(f64, f64)> = Vec::new();
    for &r in &roots {
        let cc = &contour[r];
        let mut shift = 0.0f64;
        if !acc.is_empty() {
            shift = f64::NEG_INFINITY;
            for (a, b) in acc.iter().zip(cc) {
                shift = shift.max(a.1 - b.0 + gap * 2.0);
            }
            if shift == f64::NEG_INFINITY {
                shift = 0.0;
            }
        }
        for (i, &(l, rr)) in cc.iter().enumerate() {
            if i < acc.len() {
                acc[i].1 = rr + shift;
            } else {
                acc.push((l + shift, rr + shift));
            }
        }
        x[r] = shift;
    }
    for &v in &order {
        if let Some(p) = parents[v] {
            x[v] = x[p] + offset[v];
        }
    }
    let y: Vec<f64> = (0..n)
        .map(|v| {
            if in_column(v) {
                column_y[v]
            } else {
                top_of(depth[v]) + thick_of(depth[v]) / 2.0
            }
        })
        .collect();
    let left = (0..n)
        .map(|v| x[v] - down[v].0 / 2.0)
        .fold(f64::INFINITY, f64::min);
    let left = if left.is_finite() { left } else { 0.0 };
    for v in x.iter_mut() {
        *v -= left;
    }
    let width = (0..n).map(|v| x[v] + down[v].0 / 2.0).fold(0.0, f64::max);
    let height = (0..n).map(|v| y[v] + down[v].1 / 2.0).fold(0.0, f64::max);

    let routes = (0..n)
        .map(|v| {
            let Some(p) = parents[v] else {
                return Vec::new();
            };
            let (pw, ph) = down[p];
            let bottom = y[p] + ph / 2.0;
            if in_column(v) {
                let spine = x[p] - pw / 2.0 + indent / 2.0;
                let (cw, _) = down[v];
                vec![(spine, bottom), (spine, y[v]), (x[v] - cw / 2.0, y[v])]
            } else {
                let top = y[v] - down[v].1 / 2.0;
                let d = depth[p];
                let mid = top_of(d) + thick_of(d) + opts.rank_gap / 2.0;
                if (x[p] - x[v]).abs() < 0.05 {
                    vec![(x[p], bottom), (x[v], top)]
                } else {
                    vec![(x[p], bottom), (x[p], mid), (x[v], mid), (x[v], top)]
                }
            }
        })
        .collect();
    Ok(turn(
        Layout {
            centres: (0..n).map(|v| (x[v], y[v])).collect(),
            routes,
            width,
            height,
        },
        opts.direction,
    ))
}
