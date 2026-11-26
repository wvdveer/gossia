//! Tests of the diagram layouts (DESIGN.md, "Diagrams, 0.8.0", step 20a).

use crate::graph_layout::{Direction, Layout, LayoutError, Options, layered, tree};

fn opts(direction: Direction) -> Options {
    Options {
        direction,
        ..Options::default()
    }
}

fn boxes(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| (40.0 + (i % 3) as f64 * 20.0, 24.0))
        .collect()
}

/// No two boxes overlap (with a little slack for rounding).
fn assert_apart(layout: &Layout, sizes: &[(f64, f64)]) {
    for i in 0..sizes.len() {
        for j in i + 1..sizes.len() {
            let (a, b) = (layout.centres[i], layout.centres[j]);
            let dx = (a.0 - b.0).abs() - (sizes[i].0 + sizes[j].0) / 2.0;
            let dy = (a.1 - b.1).abs() - (sizes[i].1 + sizes[j].1) / 2.0;
            assert!(
                dx >= -0.01 || dy >= -0.01,
                "boxes {i} and {j} overlap: {:?} {:?}",
                a,
                b
            );
        }
    }
}

/// Every box is inside the layout's size.
fn assert_inside(layout: &Layout, sizes: &[(f64, f64)]) {
    for (i, (&(x, y), &(w, h))) in layout.centres.iter().zip(sizes).enumerate() {
        assert!(x - w / 2.0 >= -0.01, "box {i} sticks out left");
        assert!(y - h / 2.0 >= -0.01, "box {i} sticks out at the top");
        assert!(
            x + w / 2.0 <= layout.width + 0.01,
            "box {i} sticks out right"
        );
        assert!(
            y + h / 2.0 <= layout.height + 0.01,
            "box {i} sticks out at the bottom"
        );
    }
}

/// Segments (a, b) and (c, d) cross properly.
fn cross(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let side = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
    };
    let (d1, d2) = (side(c, d, a), side(c, d, b));
    let (d3, d4) = (side(a, b, c), side(a, b, d));
    d1 * d2 < -1e-6 && d3 * d4 < -1e-6
}

fn crossings(layout: &Layout) -> usize {
    let mut count = 0;
    type Segment = ((f64, f64), (f64, f64));
    let segs: Vec<Vec<Segment>> = layout
        .routes
        .iter()
        .map(|r| r.windows(2).map(|w| (w[0], w[1])).collect())
        .collect();
    for i in 0..segs.len() {
        for j in i + 1..segs.len() {
            if segs[i]
                .iter()
                .any(|&(a, b)| segs[j].iter().any(|&(c, d)| cross(a, b, c, d)))
            {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn a_chain_goes_down_in_ranks_and_straight() {
    let sizes = boxes(4);
    let edges = [(0, 1), (1, 2), (2, 3)];
    let l = layered(&sizes, &edges, &Options::default()).unwrap();
    assert_apart(&l, &sizes);
    assert_inside(&l, &sizes);
    for w in l.centres.windows(2) {
        assert!(w[1].1 > w[0].1, "{:?}", l.centres);
        assert!(
            (w[1].0 - w[0].0).abs() < 0.01,
            "a chain is straight: {:?}",
            l.centres
        );
    }
    // Each route leaves the bottom of its first box and reaches the top of
    // its second.
    for (k, &(a, b)) in edges.iter().enumerate() {
        let r = &l.routes[k];
        assert!((r[0].1 - (l.centres[a].1 + 12.0)).abs() < 0.01, "{r:?}");
        assert!(
            (r[r.len() - 1].1 - (l.centres[b].1 - 12.0)).abs() < 0.01,
            "{r:?}"
        );
    }
}

#[test]
fn edges_point_along_the_direction() {
    let sizes = boxes(5);
    let edges = [(0, 1), (0, 2), (1, 3), (2, 3), (3, 4)];
    for dir in [
        Direction::Down,
        Direction::Up,
        Direction::Right,
        Direction::Left,
    ] {
        let l = layered(&sizes, &edges, &opts(dir)).unwrap();
        let turned: Vec<(f64, f64)> = if matches!(dir, Direction::Right | Direction::Left) {
            sizes.iter().map(|&(w, h)| (w, h)).collect()
        } else {
            sizes.clone()
        };
        assert_apart(&l, &turned);
        assert_inside(&l, &turned);
        for &(a, b) in &edges {
            let (pa, pb) = (l.centres[a], l.centres[b]);
            let ok = match dir {
                Direction::Down => pb.1 > pa.1,
                Direction::Up => pb.1 < pa.1,
                Direction::Right => pb.0 > pa.0,
                Direction::Left => pb.0 < pa.0,
            };
            assert!(ok, "{dir:?}: {a} -> {b}: {pa:?} {pb:?}");
        }
    }
}

#[test]
fn a_start_sits_just_above_what_it_leads_to() {
    // 0 -> 1 -> 2 -> 3, and 4 -> 3: box 4 is a rank above 3, not at the top.
    let sizes = boxes(5);
    let l = layered(
        &sizes,
        &[(0, 1), (1, 2), (2, 3), (4, 3)],
        &Options::default(),
    )
    .unwrap();
    assert!(
        (l.centres[4].1 - l.centres[2].1).abs() < 0.01,
        "{:?}",
        l.centres
    );
}

#[test]
fn crossings_are_removed_where_none_are_needed() {
    // Two parents whose children are given crosswise.
    let sizes = boxes(6);
    let edges = [(0, 3), (0, 4), (1, 2), (1, 5), (0, 2)];
    let l = layered(&sizes, &edges[..4], &Options::default()).unwrap();
    assert_eq!(crossings(&l), 0, "{l:?}");
    // A wider one: a binary tree written in a scrambled order.
    let sizes = boxes(7);
    let edges = [(0, 6), (0, 3), (6, 1), (6, 5), (3, 2), (3, 4)];
    let l = layered(&sizes, &edges, &Options::default()).unwrap();
    assert_eq!(crossings(&l), 0, "{l:?}");
    assert_apart(&l, &sizes);
}

#[test]
fn long_edges_bend_round_boxes() {
    // 0 -> 1 -> 2 -> 3 and 0 -> 3: the long edge passes ranks 1 and 2
    // beside the boxes there.
    let sizes = boxes(4);
    let l = layered(
        &sizes,
        &[(0, 1), (1, 2), (2, 3), (0, 3)],
        &Options::default(),
    )
    .unwrap();
    let long = &l.routes[3];
    assert!(long.len() >= 4, "{long:?}");
    for b in [1, 2] {
        let (cx, cy) = l.centres[b];
        let (w, h) = sizes[b];
        for p in &long[1..long.len() - 1] {
            let inside = (p.0 - cx).abs() < w / 2.0 && (p.1 - cy).abs() < h / 2.0;
            assert!(!inside, "{p:?} is inside box {b}");
        }
    }
}

#[test]
fn cycles_are_drawn_with_their_arrows_kept() {
    let sizes = boxes(3);
    let edges = [(0, 1), (1, 2), (2, 0)];
    let l = layered(&sizes, &edges, &Options::default()).unwrap();
    assert_apart(&l, &sizes);
    // Each route starts at the box the edge leaves.
    for (k, &(a, b)) in edges.iter().enumerate() {
        let r = &l.routes[k];
        let near = |p: (f64, f64), v: usize| {
            (p.0 - l.centres[v].0).abs() <= sizes[v].0 / 2.0 + 0.01
                && (p.1 - l.centres[v].1).abs() <= sizes[v].1 / 2.0 + 0.01
        };
        assert!(near(r[0], a) && near(r[r.len() - 1], b), "{k}: {r:?}");
    }
}

#[test]
fn loops_and_repeated_edges() {
    let sizes = boxes(2);
    let l = layered(&sizes, &[(0, 0), (0, 1), (0, 1)], &Options::default()).unwrap();
    assert!(l.routes[0].is_empty(), "a loop is the caller's to draw");
    assert_eq!(l.routes[1], l.routes[2]);
}

#[test]
fn separate_parts_side_by_side_largest_first() {
    let sizes = boxes(5);
    // Box 0 alone; 1 -> 2 -> 3; box 4 alone.
    let l = layered(&sizes, &[(1, 2), (2, 3)], &Options::default()).unwrap();
    assert_apart(&l, &sizes);
    assert_inside(&l, &sizes);
    assert!(l.centres[1].0 < l.centres[0].0, "{:?}", l.centres);
    assert!(l.centres[0].0 < l.centres[4].0, "{:?}", l.centres);
    // Nothing at all.
    let l = layered(&[], &[], &Options::default()).unwrap();
    assert_eq!((l.width, l.height), (0.0, 0.0));
}

#[test]
fn the_same_layout_each_time() {
    let sizes = boxes(12);
    let edges: Vec<(usize, usize)> = (1..12).map(|i| ((i * 7) % i, i)).collect();
    let a = layered(&sizes, &edges, &Options::default()).unwrap();
    let b = layered(&sizes, &edges, &Options::default()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn a_larger_graph_is_quick_and_tidy() {
    let n = 300;
    let sizes = boxes(n);
    let edges: Vec<(usize, usize)> = (1..n)
        .map(|i| ((i * 31 + 7) % i, i))
        .chain((0..n / 3).map(|i| (i, (i * 13 + 50) % n)))
        .collect();
    let started = std::time::Instant::now();
    let l = layered(&sizes, &edges, &Options::default()).unwrap();
    assert!(
        started.elapsed().as_secs_f64() < 5.0,
        "{:?}",
        started.elapsed()
    );
    assert_apart(&l, &sizes);
    assert_inside(&l, &sizes);
}

#[test]
fn refusals() {
    let sizes = boxes(2);
    assert!(matches!(
        layered(&sizes, &[(0, 2)], &Options::default()),
        Err(LayoutError::Bad(_))
    ));
    assert!(matches!(
        layered(&[(f64::NAN, 1.0)], &[], &Options::default()),
        Err(LayoutError::Bad(_))
    ));
    let many = vec![(1.0, 1.0); crate::graph_layout::MAX_BOXES + 1];
    assert!(matches!(
        layered(&many, &[], &Options::default()),
        Err(LayoutError::TooMany(_))
    ));
    assert!(matches!(
        tree(&sizes, &[Some(1), Some(0)], false, &Options::default()),
        Err(LayoutError::Bad(e)) if e.contains("circle")
    ));
}

#[test]
fn a_tree_centres_parents_over_their_children() {
    //        0
    //     1     2
    //    3 4    5
    let sizes = boxes(6);
    let parents = [None, Some(0), Some(0), Some(1), Some(1), Some(2)];
    let l = tree(&sizes, &parents, false, &Options::default()).unwrap();
    assert_apart(&l, &sizes);
    assert_inside(&l, &sizes);
    let x = |i: usize| l.centres[i].0;
    assert!((x(1) - (x(3) + x(4)) / 2.0).abs() < 0.01);
    assert!((x(0) - (x(1) + x(2)) / 2.0).abs() < 0.01);
    assert!((x(2) - x(5)).abs() < 0.01);
    assert!(x(3) < x(4) && x(4) < x(5), "children keep their order");
    // Levels go down.
    assert!(l.centres[1].1 > l.centres[0].1 && l.centres[3].1 > l.centres[1].1);
    assert!(l.routes[0].is_empty());
    // An elbow from 1 to 3: down, across, down.
    assert_eq!(l.routes[3].len(), 4);
}

#[test]
fn subtrees_pack_by_their_contours() {
    // A deep left subtree and a shallow right one: the right one comes in
    // under nothing, so it sits closer than the deep one's widest level.
    let mut sizes = boxes(8);
    sizes[4] = (300.0, 24.0);
    let parents = [
        None,
        Some(0),
        Some(0),
        Some(1),
        Some(3),
        Some(2),
        Some(1),
        Some(2),
    ];
    let l = tree(&sizes, &parents, false, &Options::default()).unwrap();
    assert_apart(&l, &sizes);
    assert_inside(&l, &sizes);
}

#[test]
fn leaves_stack_in_a_column() {
    let sizes = boxes(6);
    let parents = [None, Some(0), Some(0), Some(0), Some(0), Some(0)];
    let flat = tree(&sizes, &parents, false, &Options::default()).unwrap();
    let stacked = tree(&sizes, &parents, true, &Options::default()).unwrap();
    assert_apart(&stacked, &sizes);
    assert_inside(&stacked, &sizes);
    assert!(
        stacked.width < flat.width / 2.0,
        "{} {}",
        stacked.width,
        flat.width
    );
    for i in 2..6 {
        assert!(stacked.centres[i].1 > stacked.centres[i - 1].1);
    }
    // Reached from the side, off a line down the column.
    let r = &stacked.routes[3];
    assert_eq!(r.len(), 3);
    assert!((r[2].0 - (stacked.centres[3].0 - sizes[3].0 / 2.0)).abs() < 0.01);
    // A column beside a deeper subtree keeps clear of it.
    let parents = [
        None,
        Some(0),
        Some(0),
        Some(1),
        Some(1),
        Some(1),
        Some(1),
        Some(2),
        Some(7),
        Some(8),
    ];
    let sizes = boxes(10);
    let l = tree(&sizes, &parents, true, &Options::default()).unwrap();
    assert_apart(&l, &sizes);
    assert_inside(&l, &sizes);
}

#[test]
fn a_tree_grows_to_the_right_and_roots_sit_side_by_side() {
    let sizes = boxes(5);
    let parents = [None, Some(0), Some(0), None, Some(3)];
    let l = tree(&sizes, &parents, false, &opts(Direction::Right)).unwrap();
    assert_apart(&l, &sizes);
    assert_inside(&l, &sizes);
    assert!(l.centres[1].0 > l.centres[0].0);
    assert!(l.centres[3].1 > l.centres[1].1.max(l.centres[2].1));
}
