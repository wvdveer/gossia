//! Tests of `gossia.diagram` and the Graph chart (DESIGN.md, "Diagrams,
//! 0.8.0", step 20a), run through the real calculation layer and engine.

use gossia_core::Value;

use super::tests::Book;

fn book(source: &str) -> Book {
    let mut b = Book::new();
    b.calc.add_module("Ch", source).unwrap();
    b
}

/// The text a formula gives, run after the module `Ch`.
fn svg_of(source: &str, formula: &str) -> String {
    let mut b = book(source);
    b.formula("text", formula);
    b.run();
    match b.get("text") {
        Some(Value::Str(s)) => s.to_string(),
        other => panic!("not text: {other:?} ({})", b.message("text")),
    }
}

/// The error message a formula ends in.
fn error_of(source: &str, formula: &str) -> String {
    let mut b = book(source);
    b.formula("text", formula);
    b.run();
    b.message("text")
}

/// The texts of the `<text>` elements of an SVG, in order.
fn texts(svg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<text") {
        let after = &rest[start..];
        let open = after.find('>').unwrap() + 1;
        let close = after.find("</text>").unwrap();
        out.push(after[open..close].replace("&amp;", "&"));
        rest = &after[close..];
    }
    out
}

/// The scale of the diagram's group.
fn scale(svg: &str) -> f64 {
    let at = svg.find("scale(").expect("a scale") + 6;
    let end = svg[at..].find(')').unwrap();
    svg[at..at + end].parse().unwrap()
}

const FLOW: &str = r#"
import gossia.diagram as dg

def flow(width=400, height=300):
    d = dg.Diagram()
    d.node("start", "Order received", shape="stadium")
    d.node("check", "In stock?", shape="diamond")
    d.edge("start", "check")
    d.edge("check", "ship", label="yes")
    d.edge("check", "wait", label="no", dashed=True)
    d.edge("wait", "check")
    return d.svg(width, height, title="Orders")
"#;

#[test]
fn a_diagram_draws_its_boxes_lines_and_labels() {
    let svg = svg_of(FLOW, "flow()");
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\""));
    let t = texts(&svg);
    for want in [
        "Orders",
        "Order received",
        "In stock?",
        "ship",
        "wait",
        "yes",
        "no",
    ] {
        assert!(t.iter().any(|s| s == want), "{want}: {t:?}");
    }
    // The diamond, the stadium, and two plain boxes made by the edges.
    assert!(svg.contains("<path d=\"M"), "{svg}");
    assert!(svg.matches("class=\"surface\"").count() >= 4, "{svg}");
    // Four lines, each with a filled arrow; one dashed.
    assert_eq!(svg.matches("stroke-opacity=\"0.7\"").count(), 4, "{svg}");
    assert_eq!(svg.matches("stroke-dasharray=\"5 3\"").count(), 1, "{svg}");
    // The diagram fits and is not scaled up.
    assert!(scale(&svg) <= 1.0);
}

#[test]
fn compartments_shapes_and_ends() {
    let source = r##"
from gossia import diagram

def classes():
    d = diagram.Diagram(direction="up")
    d.node("Shape", lines=[["area: float"], ["draw()"]])
    d.node("Circle", lines=[["radius: float"]], colour="tab:blue")
    d.node("Note", shape="note", fill="#ffeeaa")
    d.node("E", shape="ellipse")
    d.edge("Circle", "Shape", head="triangle")
    d.edge("Shape", "E", head="hollow_diamond", tail="circle")
    d.edge("E", "Note", head="open", tail="diamond")
    d.edge("Note", "Note", label="again")
    return d.svg(500, 400)
"##;
    let svg = svg_of(source, "classes()");
    let t = texts(&svg);
    for want in [
        "Shape",
        "area: float",
        "draw()",
        "Circle",
        "radius: float",
        "again",
    ] {
        assert!(t.iter().any(|s| s == want), "{want}: {t:?}");
    }
    // A class name is bold; its compartments are under rules.
    assert!(svg.contains("font-weight=\"600\">Shape<"), "{svg}");
    assert!(svg.matches("<line ").count() >= 3, "{svg}");
    assert!(svg.contains("<ellipse"), "{svg}");
    assert!(svg.contains("stroke=\"#1f77b4\""), "{svg}");
    assert!(svg.contains("fill=\"#ffeeaa\""), "{svg}");
    assert!(svg.contains("<circle cx="), "{svg}");
    // The loop on Note.
    assert!(svg.contains(" C"), "{svg}");
}

#[test]
fn a_tree_and_images() {
    let source = r#"
import gossia.diagram as dg

PIXEL = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="

def org(stack=False):
    d = dg.Diagram(layout="tree", stack_leaves=stack)
    d.node("ceo", "Ada", image=PIXEL)
    for name in ["Bo", "Cy", "Di"]:
        d.edge("ceo", name, head="none")
    return d.svg(600, 400)

def two_parents():
    d = dg.Diagram(layout="tree")
    d.edge("a", "c")
    d.edge("b", "c")
    return d.svg(300, 200)
"#;
    let svg = svg_of(source, "org()");
    assert!(
        svg.contains("<image href=\"data:image/png;base64,"),
        "{svg}"
    );
    assert!(svg.contains("<clipPath id=\"dg"), "{svg}");
    // Elbows with rounded corners, no arrows.
    assert!(svg.contains(" Q"), "{svg}");
    assert!(!svg.contains(" Z\" fill=\"currentColor\""), "{svg}");
    let stacked = svg_of(source, "org(True)");
    assert_ne!(svg, stacked);
    let e = error_of(source, "two_parents()");
    assert!(
        e.contains("one edge into it at most") && e.contains("c has two"),
        "{e}"
    );
}

#[test]
fn refusals_by_name() {
    let source = r#"
import gossia.diagram as dg

def bad(what):
    d = dg.Diagram()
    if what == "shape":
        d.node("a", shape="hexagon")
    if what == "twice":
        d.node("a")
        d.node("a")
    if what == "image":
        d.node("a", image="C:/photo.png")
    if what == "end":
        d.edge("a", "b", head="star")
    if what == "lines":
        d.node("a", lines=[["x"]], shape="circle")
    if what == "kwarg":
        d.node("a", rotation=3)
    return d.svg(300, 200)
"#;
    let cases = [
        ("shape", "a shape is one of"),
        ("twice", "the box a is in the diagram twice"),
        ("image", "an image is a data: URI"),
        ("end", "a head is one of"),
        ("lines", "compartments go in a 'box' or 'round' shape"),
        ("kwarg", "rotation"),
    ];
    for (what, want) in cases {
        let e = error_of(source, &format!("bad('{what}')"));
        assert!(e.contains(want), "{what}: {e}");
    }
    let e = error_of(
        "import gossia.diagram as dg\ndef f():\n    return dg.Diagram(direction='sideways')\n",
        "f()",
    );
    assert!(
        e.contains("the direction is down, right, up or left"),
        "{e}"
    );
}

#[test]
fn a_large_diagram_is_scaled_down_to_fit() {
    let source = r#"
import gossia.diagram as dg

def big():
    d = dg.Diagram()
    for i in range(1, 60):
        d.edge(str(i // 3), str(i))
    return d.svg(200, 150)
"#;
    let svg = svg_of(source, "big()");
    assert!(scale(&svg) < 0.5, "{}", scale(&svg));
}

#[test]
fn the_module_adds_no_name_to_formulas() {
    let mut b = book("def f():\n    return 1\n");
    b.formula("text", "dg");
    b.run();
    assert!(b.message("text").contains("dg"), "{}", b.message("text"));
}

#[test]
fn the_graph_chart() {
    let svg = svg_of(
        "",
        "graph_chart(['Plan', 'Build', 'Build'], ['Build', 'Test', 'Ship'], \
         edge_labels=['', 'unit', None], nodes=['Plan', 'Build', 'Test', 'Ship', 'Idea'], \
         node_labels=['Plan it', None, 'Test it', 'Ship it', 'Idea'], \
         node_groups=['Design', 'Work', 'Work', 'Release', 'Design'], \
         direction='right', title='Steps', width=500, height=300)",
    );
    let t = texts(&svg);
    for want in [
        "Steps", "Plan it", "Build", "Test it", "Ship it", "Idea", "unit", "Design", "Work",
        "Release",
    ] {
        assert!(t.iter().any(|s| s == want), "{want}: {t:?}");
    }
    // Three groups, coloured, with a legend.
    for colour in ["#2a78d6", "#eb6834", "#1baf7a"] {
        assert!(
            svg.contains(&format!("fill=\"{colour}\"")),
            "{colour}: {svg}"
        );
    }
    // Only names given: a box for each name in the arrows.
    let plain = svg_of(
        "",
        "graph_chart(['a', 'b'], ['b', 'c'], width=300, height=200)",
    );
    let t = texts(&plain);
    assert_eq!(t, vec!["a", "b", "c"]);
}

#[test]
fn the_graph_chart_refuses_what_does_not_fit() {
    let cases = [
        (
            "graph_chart(['a'], ['b', 'c'], width=300, height=200)",
            "1 sources and 2 targets",
        ),
        (
            "graph_chart(['a'], [None], width=300, height=200)",
            "a source or target is empty",
        ),
        (
            "graph_chart(['a'], ['b'], edge_labels=['x', 'y'], width=300, height=200)",
            "2 edge labels for 1 arrows",
        ),
        (
            "graph_chart(['a'], ['b'], node_labels=['x'], width=300, height=200)",
            "node_labels go with nodes",
        ),
        (
            "graph_chart(['a'], ['b'], nodes=['a', 'a'], width=300, height=200)",
            "a is in nodes twice",
        ),
        (
            "graph_chart(['a'], ['b'], nodes=list('abcdefghi'), node_groups=list('abcdefghi'), width=300, height=200)",
            "at most 8 groups",
        ),
        (
            "graph_chart(['a'], ['b'], direction='north', width=300, height=200)",
            "the direction is down, right, up or left",
        ),
    ];
    for (formula, want) in cases {
        let e = error_of("", formula);
        assert!(e.contains(want), "{formula}: {e}");
    }
}
