//! Visual snapshot tests (DESIGN.md, "Testing and CI", level 7). Key screens
//! are rendered with wgpu and compared with stored images with a small
//! tolerance. They need a graphics adapter (a software Vulkan driver, Mesa
//! lavapipe, on Linux CI), so they run only when `GOSSIA_SNAPSHOTS` is set:
//! `cargo xtask snapshots`.
//!
//! The images differ between operating systems, so each has its own directory
//! under `tests/snapshots/`. `UPDATE_SNAPSHOTS=1` writes the ones that differ.
//! A failing run leaves `*.new.png` and `*.diff.png` beside the stored image,
//! which the CI job uploads.

use std::time::Duration;

use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults};
use gossia_app::GossiaApp;

fn enabled() -> bool {
    let on = std::env::var_os("GOSSIA_SNAPSHOTS").is_some_and(|v| !v.is_empty());
    if !on {
        eprintln!("skipped: set GOSSIA_SNAPSHOTS=1 (needs a graphics adapter)");
    }
    on
}

fn window() -> Harness<'static, GossiaApp> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 700.0))
        .wgpu()
        .build_ui_state(|ui, app: &mut GossiaApp| app.show(ui), GossiaApp::sample());
    settle(&mut harness);
    harness
}

fn settle(harness: &mut Harness<'_, GossiaApp>) {
    assert!(
        harness
            .state_mut()
            .session
            .wait_idle(Duration::from_secs(60))
    );
    harness.run();
}

fn click(harness: &mut Harness<'_, GossiaApp>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// Chooses a view of the current tab: View, Show as, the view.
fn show_as(harness: &mut Harness<'_, GossiaApp>, view: &str) {
    harness.get_by_label("View").click();
    harness.run();
    harness.get_by_label("Show as").click();
    harness.run();
    harness.get_by_label(view).click();
    harness.run();
}

fn options() -> SnapshotOptions {
    let directory = format!("tests/snapshots/{}", std::env::consts::OS);
    // A few pixels may differ between drivers; a moved or missing widget differs
    // by far more.
    SnapshotOptions::new()
        .output_path(directory)
        .max_failed_pixels(50)
}

fn check(harness: &mut Harness<'_, GossiaApp>, name: &str, results: &mut SnapshotResults) {
    results.add(harness.try_snapshot_options(name, &options()));
}

#[test]
fn the_sample_workbook() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness.state_mut().reveal(&"customer".parse().unwrap());
    harness.run();
    check(&mut harness, "tree_of_the_sample", &mut results);

    click(&mut harness, "Prices");
    check(&mut harness, "prices_tab", &mut results);
}

#[test]
fn the_tabular_view_and_its_dialogs() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness
        .state_mut()
        .set_tabular(&"items".parse().unwrap(), true);
    harness.run();
    settle(&mut harness);
    check(&mut harness, "table_of_items", &mut results);

    harness.get_by_label("sku").click_secondary();
    harness.run();
    check(&mut harness, "column_menu", &mut results);
    click(&mut harness, "Filter...");
    check(&mut harness, "filter_dialog", &mut results);
}

#[test]
fn errors_are_marked_and_listed() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    click(&mut harness, "0.21");
    harness.event(egui::Event::Text("=1 / 0".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    settle(&mut harness);
    click(&mut harness, "View");
    click(&mut harness, "Issues panel");
    check(&mut harness, "errors_and_issues", &mut results);
}

#[test]
fn the_insert_function_dialog_and_completion() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    click(&mut harness, "0.21");
    harness.event(egui::Event::Text("=Orders.".to_owned()));
    harness.run();
    check(&mut harness, "completion", &mut results);
    harness.key_combination_modifiers(Modifiers::NONE, &[Key::Escape]);
    harness.run();

    click(&mut harness, "fx");
    check(&mut harness, "insert_function", &mut results);
}

#[test]
fn a_schema_tab_and_its_field_dialog() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    click(&mut harness, "Orders_schema");
    check(&mut harness, "schema_tab", &mut results);
    click(&mut harness, "Auto-update");
    click(&mut harness, "Orders");
    harness.get_by_label("customer").click_secondary();
    harness.run();
    click(&mut harness, "Add field...");
    check(&mut harness, "add_field_dialog", &mut results);
}

/// The Default form of Orders with the first control of its header coloured
/// by expressions and the second hidden by one.
#[test]
fn a_form_with_expressions_on_its_controls() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    {
        let app = harness.state_mut();
        let mut design = app.design_of("Default");
        let header = &mut design.controls[0].children;
        header[0].fill_colour = Some("'#fff2cc' if Orders.customer.vip else None".to_owned());
        header[0].text_colour = Some("'darkred'".to_owned());
        header[1].visible_when = Some("not Orders.customer.vip".to_owned());
        app.session
            .calc_mut()
            .forms_mut()
            .set("Orders", "Default", design);
    }
    show_as(&mut harness, "Default");
    settle(&mut harness);
    check(&mut harness, "form_expressions", &mut results);
}

/// The look of 0.2.0 on the Default form of Orders: fixed colours, bold and
/// italic, a group with a border and fill, a vertical separator, and percent,
/// prefix and suffix.
#[test]
fn a_form_with_its_look() {
    use gossia_core::form::{Control, ControlKind};
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    {
        let app = harness.state_mut();
        let mut design = app.design_of("Default");
        let value = |label: &str, value: &str| {
            let mut field = Control::new(ControlKind::Field);
            field.label = Some(label.into());
            field.value = Some(value.into());
            field
        };
        let mut group = Control::new(ControlKind::Group);
        group.label = Some("Totals".into());
        group.columns = Some(3);
        group.border_width = Some(2);
        group.border_colour = Some("#336699".into());
        group.fill_colour = Some("#eef4ff".into());
        let mut share = value("Share", "0.125");
        share.percent = true;
        share.decimals = Some(1);
        share.bold = Some(true);
        let mut price = value("Price", "1234.5");
        price.prefix = Some("€ ".into());
        price.thousands = true;
        price.decimals = Some(2);
        price.text_colour = Some("#990000".into());
        let mut weight = value("Weight", "3");
        weight.suffix = Some(" kg".into());
        weight.italic = Some(true);
        let mut note = Control::new(ControlKind::Label);
        note.text = Some("Bold and italic, in serif".into());
        note.font = Some(gossia_core::form::FontFamily::Serif);
        note.bold = Some(true);
        note.italic = Some(true);
        let mut line = Control::new(ControlKind::Separator);
        line.vertical = true;
        let mut after = Control::new(ControlKind::Label);
        after.text = Some("after a vertical line".into());
        after.fill_colour = Some("#fff2cc".into());
        group.children = vec![share, price, weight, note, line, after];
        // Three columns of fields with labels need a wider form.
        design.width = Some(1000);
        group.width = Some(984);
        let spec = app.calc().spec("Orders").unwrap().clone();
        design.place_on_header(&spec, group);
        app.session
            .calc_mut()
            .forms_mut()
            .set("Orders", "Default", design);
    }
    show_as(&mut harness, "Default");
    settle(&mut harness);
    check(&mut harness, "form_look", &mut results);
}

/// The fields of the row of the repeater section of items with expressions:
/// colours that follow each row, a field disabled in some rows, and one
/// hidden in all.
#[test]
fn a_repeater_row_with_expressions_on_its_fields() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    {
        let app = harness.state_mut();
        let mut design = app.design_of("Default");
        let section = design.repeater_sections()[0];
        for field in &mut design.controls[section].children {
            match field.path.as_deref() {
                Some("qty") => {
                    field.fill_colour = Some("'#ffd6d6' if this > 5 else None".to_owned());
                    field.text_colour = Some("'darkred' if this > 5 else None".to_owned());
                }
                Some("sku") => field.enabled_when = Some("parent.qty < 10".to_owned()),
                Some("note") => field.visible_when = Some("False".to_owned()),
                Some("total") => {
                    field.fill_colour = Some("'lightgreen' if this > 20 else None".to_owned());
                }
                _ => {}
            }
        }
        app.session
            .calc_mut()
            .forms_mut()
            .set("Orders", "Default", design);
    }
    show_as(&mut harness, "Default");
    settle(&mut harness);
    check(&mut harness, "row_expressions", &mut results);
}

#[test]
fn the_default_form() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    show_as(&mut harness, "Default");
    check(&mut harness, "default_form_orders", &mut results);

    click(&mut harness, "Prices");
    show_as(&mut harness, "Default");
    check(&mut harness, "default_form_prices", &mut results);
}

#[test]
fn the_raw_view() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    show_as(&mut harness, "Raw");
    check(&mut harness, "raw_view_orders", &mut results);
}

#[test]
fn layout_mode_and_a_custom_form() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    show_as(&mut harness, "Default");
    harness.get_by_label("View").click();
    harness.run();
    harness.get_by_label("Forms").click();
    harness.run();
    harness.get_by_label("Edit form").click();
    harness.run();
    click(&mut harness, "Field customer.name");
    check(&mut harness, "layout_mode_orders", &mut results);

    // A form of its own: the customer group in two columns, no layout mode.
    harness.get_by_label("Finish edit").click();
    harness.run();
    harness.state_mut().edit_design(|d| {
        d.get_mut(&[0, 0])?.columns = Some(2);
        Some(None)
    });
    harness.run();
    check(&mut harness, "two_column_form_orders", &mut results);
}

#[test]
fn the_options_dialog() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    click(&mut harness, "Tools");
    click(&mut harness, "Options...");
    click(&mut harness, "Evaluation");
    // A workbook value above its ceiling, which the page explains.
    harness.state_mut().options.as_mut().unwrap().texts.insert(
        gossia_app::options::Field::Workbook(gossia_calc::Setting::FormulaTimeLimit),
        "90".to_owned(),
    );
    harness.run();
    check(&mut harness, "options_evaluation", &mut results);
    click(&mut harness, "About");
    check(&mut harness, "options_about", &mut results);
}

#[test]
fn the_code_editor() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut app = GossiaApp::sample();
    let calc = app.session.calc_mut();
    calc.add_module(
        "Tax",
        "import math\n\n\ndef vat(x, rate=0.21):\n    \"\"\"The VAT on an amount.\"\"\"\n    return round(x * rate, 2)\n\n\ndef gross(x):\n    # The amount with VAT.\n    return x + vat(x)\n",
    )
    .unwrap();
    calc.add_module("Broken", "def oops(:\n    pass\n").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 700.0))
        .wgpu()
        .build_ui_state(|ui, app: &mut GossiaApp| app.show(ui), app);
    settle(&mut harness);
    harness.key_combination_modifiers(Modifiers::ALT, &[Key::F11]);
    harness.run();
    // No blinking cursor in the image.
    harness.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    harness.run();
    check(&mut harness, "code_editor", &mut results);
}

/// An XML tab with comments: the triangle on two cells, and the popup of
/// one of them.
#[test]
fn comments_on_an_xml_tab() {
    use gossia_core::{metaschema, xml, xsd};
    if !enabled() {
        return;
    }
    const XSD: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <xs:element name="order"><xs:complexType><xs:sequence>
    <xs:element name="customer" type="xs:string"/>
    <xs:element name="qty" type="xs:integer"/>
    <xs:element name="note" type="xs:string"/>
  </xs:sequence></xs:complexType></xs:element></xs:schema>"#;
    const XML: &str = "<order><!--Who pays: the account holder, not the person who \
        placed the order, unless the account says otherwise.--><customer>Acme</customer>\
        <!--Boxes--><qty>2</qty><note>Leave at the door</note></order>";
    let mut calc = gossia_calc::Calc::new(std::sync::Arc::new(gossia_calc::python::PythonSyntax));
    let spec = xsd::lower_str(XSD).unwrap();
    let data = xml::parse(XML, &spec).unwrap();
    calc.add_sheet("Order", spec, data.node).unwrap();
    calc.set_xml_document("Order", data.document).unwrap();
    let schema = xml::parse(XSD, metaschema::xsd_meta()).unwrap();
    calc.add_xsd_sheet("S", schema.node, schema.document)
        .unwrap();
    calc.bind_schema("Order", "S").unwrap();
    let mut app = GossiaApp::new(calc);
    app.user.prefs.display.comment_delay = 0;
    app.user.prefs.display.comment_width = 260;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 500.0))
        .wgpu()
        .build_ui_state(|ui, app: &mut GossiaApp| app.show(ui), app);
    settle(&mut harness);
    harness.get_by_label("Acme").hover();
    harness.run();
    harness.run();
    let mut results = SnapshotResults::new();
    check(&mut harness, "comments", &mut results);
}

/// *New tab...* with Report chosen, and the page of a report tab, with the
/// chart on its tab.
#[test]
fn a_report_tab() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness.state_mut().begin_new_report();
    harness.run();
    harness.run();
    check(&mut harness, "new_report_dialog", &mut results);
    click(&mut harness, "Create");
    settle(&mut harness);
    check(&mut harness, "report_tab", &mut results);
}

/// A single page report drawn from its design: a title, a group of two
/// columns with fields, on the canvas.
#[test]
fn a_drawn_report() {
    use gossia_core::form::{Control, ControlKind};
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    {
        let app = harness.state_mut();
        app.create_report_tab("Sales", Default::default(), None)
            .unwrap();
        let mut design = app.calc().report("Sales").unwrap().clone();
        let mut title = Control::new(ControlKind::Label);
        title.text = Some("Order for {Orders.customer.name}".into());
        title.template = true;
        title.font_size = Some(20);
        title.bold = Some(true);
        let field = |label: &str, value: &str| {
            let mut f = Control::new(ControlKind::Field);
            f.label = Some(label.into());
            f.value = Some(value.into());
            f.label_width = Some(90);
            f
        };
        let mut totals = Control::new(ControlKind::Group);
        totals.label = Some("Totals".into());
        totals.columns = Some(2);
        totals.border_width = Some(1);
        totals.fill_colour = Some("#eef4ff".into());
        let mut total = field("Total", "Orders.total");
        total.prefix = Some("€ ".into());
        total.decimals = Some(2);
        total.bold = Some(true);
        totals.children = vec![
            field("Subtotal", "Orders.subtotal"),
            field("Tax", "Orders.tax"),
            field("City", "Orders.customer.city"),
            total,
        ];
        design.layout.controls.insert(0, totals);
        design.layout.controls.insert(0, title);
        app.session.calc_mut().set_report("Sales", design).unwrap();
    }
    for _ in 0..3 {
        settle(&mut harness);
    }
    check(&mut harness, "report_drawn", &mut results);
    // Edit report: the form designer on the report, the field selected.
    harness.state_mut().set_layout(true);
    harness.state_mut().select_control(Some(vec![1, 0]));
    for _ in 0..2 {
        settle(&mut harness);
    }
    check(&mut harness, "report_layout", &mut results);
}

/// A multipage report started from the items of Orders: its first page, and
/// in Edit report its stack of bands with the detail band selected.
#[test]
fn a_multipage_report() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness
        .state_mut()
        .create_report_tab(
            "Lines",
            gossia_core::report::ReportKind::Multipage,
            Some(&("Orders".to_owned(), "items".parse().unwrap())),
        )
        .unwrap();
    for _ in 0..3 {
        settle(&mut harness);
    }
    check(&mut harness, "report_pages", &mut results);
    harness.state_mut().set_layout(true);
    harness.state_mut().select_control(Some(vec![2]));
    for _ in 0..2 {
        settle(&mut harness);
    }
    check(&mut harness, "report_bands", &mut results);
}

/// A report with parameters: the parameter bar over the page, with a
/// choice, a period and a required text left empty, which stops the report.
#[test]
fn a_report_with_parameters() {
    use gossia_core::report::{ParamKind, PeriodPreset, ReportParam};
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness
        .state_mut()
        .create_report_tab(
            "Lines",
            gossia_core::report::ReportKind::Multipage,
            Some(&("Orders".to_owned(), "items".parse().unwrap())),
        )
        .unwrap();
    let mut design = harness.state().calc().report("Lines").unwrap().clone();
    let mut sku = ReportParam::new("sku", ParamKind::Choice);
    sku.label = Some("Product".into());
    sku.choices = Some("[i.sku for i in Orders.items]".into());
    sku.default = Some("'A-100'".into());
    let mut when = ReportParam::new("when", ParamKind::Period);
    when.label = Some("Period".into());
    when.preset = Some(PeriodPreset::LastMonth);
    let mut note = ReportParam::new("note", ParamKind::Text);
    note.label = Some("Note".into());
    note.required = true;
    design.params = vec![sku, when, note];
    harness
        .state_mut()
        .session
        .calc_mut()
        .set_report("Lines", design)
        .unwrap();
    for _ in 0..3 {
        settle(&mut harness);
    }
    check(&mut harness, "report_params", &mut results);
}

/// Charts on a report: a bar chart of two series, a donut and a line, the
/// bar chart selected in layout mode with its property page.
#[test]
fn a_report_with_charts() {
    use gossia_core::form::{Control, ControlKind};
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness
        .state_mut()
        .create_report_tab("Charts", gossia_core::report::ReportKind::SinglePage, None)
        .unwrap();
    let mut design = harness.state().calc().report("Charts").unwrap().clone();
    let chart = |name: &str, args: &[(&str, &str)], x: u32, y: u32, w: u32, h: u32| {
        let mut c = Control::new(ControlKind::Chart);
        c.chart = Some(name.into());
        for (k, v) in args {
            c.chart_args.insert((*k).into(), (*v).into());
        }
        c.x = Some(x);
        c.y = Some(y);
        c.width = Some(w);
        c.height = Some(h);
        c
    };
    let skus = "[i.sku for i in Orders.items]";
    design.canvas = true;
    design.layout.controls = vec![
        chart(
            "Bar",
            &[
                ("labels", skus),
                (
                    "values",
                    "[[i.qty * i.price for i in Orders.items], [10, 20, 5]]",
                ),
                ("series", "['Ordered', 'Budget']"),
                ("title", "'Sales by product'"),
            ],
            0,
            0,
            290,
            180,
        ),
        chart(
            "Pie",
            &[
                ("labels", skus),
                ("values", "[i.qty for i in Orders.items]"),
            ],
            300,
            0,
            200,
            180,
        ),
        {
            // On a fill of its own, with white text.
            let mut c = chart(
                "Line",
                &[
                    ("labels", "['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun']"),
                    ("values", "[3, 5, 4, 8, 7, 11]"),
                    ("title", "'Orders per month'"),
                ],
                0,
                200,
                500,
                150,
            );
            c.fill_colour = Some("#1f2a44".into());
            c
        },
    ];
    harness
        .state_mut()
        .session
        .calc_mut()
        .set_report("Charts", design)
        .unwrap();
    harness.state_mut().set_layout(true);
    harness.state_mut().select_control(Some(vec![0]));
    for _ in 0..3 {
        settle(&mut harness);
    }
    check(&mut harness, "report_charts", &mut results);
}

#[test]
fn a_report_with_a_sankey_diagram() {
    use gossia_core::form::{Control, ControlKind};
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness
        .state_mut()
        .create_report_tab("Budget", gossia_core::report::ReportKind::SinglePage, None)
        .unwrap();
    let mut design = harness.state().calc().report("Budget").unwrap().clone();
    let mut c = Control::new(ControlKind::Chart);
    c.chart = Some("Sankey".into());
    for (k, v) in [
        (
            "sources",
            "['Salary', 'Salary', 'Freelance', 'Budget', 'Budget', 'Budget', 'Budget', 'Living', 'Living']",
        ),
        (
            "targets",
            "['Budget', 'Tax', 'Budget', 'Rent', 'Living', 'Savings', 'Holidays', 'Food', 'Transport']",
        ),
        (
            "values",
            "[3200, 1100, 600, 1300, 1100, 900, 500, 700, 400]",
        ),
        ("title", "'Where the money goes'"),
    ] {
        c.chart_args.insert(k.into(), v.into());
    }
    c.x = Some(0);
    c.y = Some(0);
    c.width = Some(500);
    c.height = Some(230);
    design.canvas = true;
    design.layout.controls = vec![c];
    harness
        .state_mut()
        .session
        .calc_mut()
        .set_report("Budget", design)
        .unwrap();
    for _ in 0..3 {
        settle(&mut harness);
    }
    check(&mut harness, "report_sankey", &mut results);
}

/// Gossia pyplot (16c): charts of a module written as with matplotlib, on a
/// report: bars and a line with a legend, a pie and box plots side by side,
/// a scatter, and a map of Europe on the Mercator scale.
const PYPLOT_GALLERY: &str = "\
@chart('Sales')
def sales(*, width, height):
    plt.clear()
    months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun']
    plt.bar(months, [12, 18, 15, 22, 25, 21], label='Sales')
    plt.plot(months, [14, 16, 18, 20, 22, 24], 'r--o', label='Target')
    plt.title('Sales')
    plt.ylabel('Euro (thousands)')
    plt.legend()
    return plt.svg()

@chart('Shares')
def shares(*, width, height):
    plt.clear()
    fig, axs = plt.subplots(1, 2)
    axs[0].pie([15, 30, 45, 10], labels=['A', 'B', 'C', 'D'], autopct='%1.0f%%')
    axs[1].boxplot([[1, 2, 3, 4, 9], [2, 4, 5, 6, 7]], tick_labels=['x', 'y'])
    return plt.svg()

@chart('Spread')
def spread(*, width, height):
    plt.clear()
    xs = [i * 0.37 % 10 for i in range(40)]
    ys = [x * 1.8 + (i * 7 % 5) for i, x in enumerate(xs)]
    plt.scatter(xs, ys, s=[10 + i for i in range(40)], alpha=0.7)
    plt.grid(True)
    plt.title('Spread')
    return plt.svg()

@chart('Cities')
def cities(*, width, height):
    plt.clear()
    ax = plt.gca()
    ax.world()
    ax.set_yscale('mercator')
    names = ['Amsterdam', 'Paris', 'Rome', 'Madrid']
    lons, lats = [4.9, 2.35, 12.5, -3.7], [52.4, 48.9, 41.9, 40.4]
    ax.scatter(lons, lats, color='tab:red')
    for n, x, y in zip(names, lons, lats):
        ax.annotate(n, (x, y), xytext=(4, 4), textcoords='offset points', fontsize=8)
    ax.set_title('Cities')
    return plt.svg()
";

#[test]
fn a_report_with_gossia_pyplot_charts() {
    use gossia_core::form::{Control, ControlKind};
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness
        .state_mut()
        .session
        .calc_mut()
        .add_module("Gallery", PYPLOT_GALLERY)
        .unwrap();
    harness
        .state_mut()
        .create_report_tab("Charts", gossia_core::report::ReportKind::SinglePage, None)
        .unwrap();
    let mut design = harness.state().calc().report("Charts").unwrap().clone();
    let mut controls = Vec::new();
    for (i, name) in ["Sales", "Shares", "Spread", "Cities"]
        .into_iter()
        .enumerate()
    {
        let mut c = Control::new(ControlKind::Chart);
        c.chart = Some(name.into());
        c.x = Some((i as u32 % 2) * 260);
        c.y = Some((i as u32 / 2) * 200);
        c.width = Some(250);
        c.height = Some(190);
        controls.push(c);
    }
    design.canvas = true;
    design.layout.controls = controls;
    harness
        .state_mut()
        .session
        .calc_mut()
        .set_report("Charts", design)
        .unwrap();
    // The whole page in view.
    harness.state_mut().report.zoom = Some(1.25);
    for _ in 0..3 {
        settle(&mut harness);
    }
    check(&mut harness, "report_pyplot", &mut results);
}

/// Diagrams (20a): a module's own diagrams written with gossia.diagram (a
/// class diagram, and a tree with stacked leaves) beside the built-in graph.
const DIAGRAM_GALLERY: &str = "import gossia.diagram as dg

@chart('Classes')
def classes(*, width, height):
    d = dg.Diagram(direction='up')
    d.node('Shape', lines=[['name: str'], ['area()', 'draw()']])
    d.node('Circle', lines=[['radius: float']])
    d.node('Square', lines=[['side: float']])
    d.node('Canvas', lines=[['shapes: list']], colour='tab:green')
    d.edge('Circle', 'Shape', head='triangle')
    d.edge('Square', 'Shape', head='triangle')
    d.edge('Shape', 'Canvas', head='diamond', label='0..*')
    return d.svg(width, height, title='Shapes')

@chart('Team')
def team(*, width, height):
    d = dg.Diagram(layout='tree', stack_leaves=True, node_gap=12, rank_gap=28)
    d.node('ada', 'Ada Lovelace\\nDirector', shape='round', colour='tab:blue')
    for lead, people in [('Bo', ['Cy', 'Di', 'Ed']), ('Fay', ['Gus', 'Hal']), ('Ivy', [])]:
        d.node(lead, shape='round')
        d.edge('ada', lead, head='none')
        for p in people:
            d.node(p, shape='round')
            d.edge(lead, p, head='none')
    return d.svg(width, height, title='Team')
";

#[test]
fn a_report_with_diagrams() {
    use gossia_core::form::{Control, ControlKind};
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness
        .state_mut()
        .session
        .calc_mut()
        .add_module("Gallery", DIAGRAM_GALLERY)
        .unwrap();
    harness
        .state_mut()
        .create_report_tab(
            "Diagrams",
            gossia_core::report::ReportKind::SinglePage,
            None,
        )
        .unwrap();
    let mut design = harness.state().calc().report("Diagrams").unwrap().clone();
    let mut graph = Control::new(ControlKind::Chart);
    graph.chart = Some("Graph".into());
    for (k, v) in [
        (
            "sources",
            "['Idea', 'Plan', 'Plan', 'Build', 'Test', 'Test', 'Fix']",
        ),
        (
            "targets",
            "['Plan', 'Build', 'Docs', 'Test', 'Ship', 'Fix', 'Test']",
        ),
        (
            "edge_labels",
            "[None, None, None, None, 'pass', 'fail', None]",
        ),
        (
            "nodes",
            "['Idea', 'Plan', 'Build', 'Docs', 'Test', 'Fix', 'Ship']",
        ),
        (
            "node_groups",
            "['Design', 'Design', 'Work', 'Work', 'Check', 'Work', 'Release']",
        ),
        ("title", "'Release flow'"),
    ] {
        graph.chart_args.insert(k.into(), v.into());
    }
    let mut controls = vec![graph];
    for name in ["Classes", "Team"] {
        let mut c = Control::new(ControlKind::Chart);
        c.chart = Some(name.into());
        controls.push(c);
    }
    for (i, c) in controls.iter_mut().enumerate() {
        c.x = Some(i as u32 * 260);
        c.y = Some(0);
        c.width = Some(250);
        c.height = Some(300);
    }
    design.canvas = true;
    design.layout.controls = controls;
    harness
        .state_mut()
        .session
        .calc_mut()
        .set_report("Diagrams", design)
        .unwrap();
    harness.state_mut().report.zoom = Some(1.25);
    for _ in 0..3 {
        settle(&mut harness);
    }
    check(&mut harness, "report_diagrams", &mut results);
}

/// DESIGN.md, "Diagrams, 0.8.0", step 20b: the built-in org chart, with a
/// photo, initials, departments, a vacancy, stacked leaves and people left
/// out below `depth`.
#[test]
fn a_report_with_an_org_chart() {
    use gossia_core::form::{Control, ControlKind};
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness
        .state_mut()
        .create_report_tab("Staff", gossia_core::report::ReportKind::SinglePage, None)
        .unwrap();
    let mut design = harness.state().calc().report("Staff").unwrap().clone();
    let mut org = Control::new(ControlKind::Chart);
    org.chart = Some("Org chart".into());
    let pixel = "'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=='";
    let photos = format!("[{pixel}, None, None, None, None, None, None, None, None, None, None]");
    for (k, v) in [
        ("ids", "[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]"),
        ("manager_ids", "[None, 1, 1, 1, 2, 2, 3, 3, 3, 4, 10]"),
        (
            "names",
            "['Ada Lovelace', 'Bo Chen', 'Cy Diaz', 'Di Evans', 'Ed Fox', 'Fay Gill',              'Gus Hall', '', 'Ivy Jones', 'Jo King', 'Kai Lee']",
        ),
        (
            "titles",
            "['Director', 'Engineering', 'Sales', 'Finance', 'Developer', 'Tester',              'Account manager', 'Account manager', 'Account manager', 'Accountant', 'Clerk']",
        ),
        (
            "departments",
            "['Board', 'Engineering', 'Sales', 'Finance', 'Engineering', 'Engineering',              'Sales', 'Sales', 'Sales', 'Finance', 'Finance']",
        ),
        (
            "vacant",
            "[False, False, False, False, False, False, False, True, False, False, False]",
        ),
        ("depth", "2"),
        ("title", "'Staff'"),
    ] {
        org.chart_args.insert(k.into(), v.into());
    }
    org.chart_args.insert("photos".into(), photos);
    org.x = Some(0);
    org.y = Some(0);
    org.width = Some(770);
    org.height = Some(320);
    design.canvas = true;
    design.layout.controls = vec![org];
    harness
        .state_mut()
        .session
        .calc_mut()
        .set_report("Staff", design)
        .unwrap();
    harness.state_mut().report.zoom = Some(1.25);
    for _ in 0..3 {
        settle(&mut harness);
    }
    check(&mut harness, "report_org_chart", &mut results);
}

/// Owner, 2026-11-10: a node of a simple type whose formula returned the
/// wrong kind shows that result in red at the end of the formula bar, cut
/// short when it is long.
#[test]
fn a_refused_result_is_shown_in_the_formula_bar() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = window();
    harness
        .state_mut()
        .session
        .calc_mut()
        .set_formula(
            "Orders",
            &"tax_rate".parse().unwrap(),
            "'twenty-one percent, ' * 8",
        )
        .unwrap();
    settle(&mut harness);
    click(&mut harness, "tax_rate");
    check(&mut harness, "refused_result", &mut results);
}

/// A phone's width used with a finger (DESIGN.md, 17d): the larger targets,
/// the menus in one button, and the side panel folded, then unfolded.
#[test]
fn a_narrow_window_used_with_a_finger() {
    if !enabled() {
        return;
    }
    let mut results = SnapshotResults::new();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(400.0, 720.0))
        .wgpu()
        .build_ui_state(|ui, app: &mut GossiaApp| app.show(ui), GossiaApp::sample());
    settle(&mut harness);
    harness.event(egui::Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(1),
        phase: egui::TouchPhase::Start,
        pos: egui::pos2(390.0, 700.0),
        force: None,
    });
    harness.state_mut().show_issues = true;
    harness.run();
    check(&mut harness, "narrow_touch", &mut results);

    click(&mut harness, "Unfold the side panel");
    // The click was a mouse's; the finger again, and the panel opened.
    harness.state_mut().touch = true;
    for _ in 0..30 {
        harness.step();
    }
    harness.run();
    check(&mut harness, "narrow_touch_unfolded", &mut results);
}
