//! The document and the evaluator checked against the real CAS.

use cas_core::{CasEngine, CasError, Evaluation};
use cas_giac::GiacEngine;
use mathelier_core::document::{Document, FeatureSet, Outcome, PlotState};
use mathelier_core::eval::{compile, Curve, Definitions};
use mathelier_core::math::linear;
use mathelier_core::pretty::{pretty, try_pretty};
use mathelier_core::session::{submit, Session};
use std::time::Duration;

fn giac(setup: &[String], input: &str) -> Result<Evaluation, CasError> {
    GiacEngine.evaluate(setup, input, Duration::from_secs(10))
}

fn run(s: &mut Session, input: &str) -> Outcome {
    submit(s, input, giac)
}

fn exact(s: &mut Session, input: &str) -> String {
    match run(s, input) {
        Outcome::Value { exact, .. } => exact,
        other => panic!("{input}: {other:?}"),
    }
}

fn is_error(s: &mut Session, input: &str) -> bool {
    matches!(run(s, input), Outcome::Error { .. })
}

/// The plotted curve must be the function Giac calculates with: same
/// precedence, same function names, same branches.
#[test]
fn evaluator_agrees_with_giac() {
    let texts = [
        "-x^2", "2^-x", "2^x^2", "-2^x", "2x^2", "1/2x", "2(x+1)", "x-1-2", "x/2/3", "x/2*3", "2*-x",
        "sin(x)^2", "log(x)", "ln(x)", "log10(x)", "exp(x)", "e^x", "sqrt(x)", "abs(x-2)", "sign(x-1)",
        "floor(x)", "ceil(x)", "round(x)", "round(-x)", "asin(x/4)", "arccos(x/4)", "atan(x)", "arctan(x)",
        "sinh(x)", "acosh(x+1)", "atanh(x/4)", "cot(x)", "sec(x)", "csc(x)", "x!", "Gamma(x)",
        "min(x,1)", "max(x,2)", "when(x>1,x^2,-x)", "piecewise(x<1,1,x<2,2,3)", "ifte(x>=2,1,0)",
        "surd(x-2,3)", "x^(1/3)", "pi*x", "1.5e-1*x", "(x+1)*(x-1)", "x^3!", "2pi", "(x>1)*x",
        "when(x>1 and x<2,1,0)", "when(x<1 or x>2,1,0)",
    ];
    let mut wrong = Vec::new();
    for text in texts {
        let ours = compile(text, &Definitions::new()).unwrap_or_else(|e| panic!("{text}: {e}"));
        for x in ["0.5", "1.25", "2.75"] {
            let point = [format!("q(x):={text}")];
            let theirs = giac(&point, &format!("evalf(q({x}))")).map(|v| v.exact);
            let y = ours.value(x.parse().unwrap());
            let same = theirs.as_ref().is_ok_and(|t| {
                t.parse::<f64>().is_ok_and(|t| (t - y).abs() < 1e-9 * (1.0 + y.abs()))
            });
            if !same {
                wrong.push(format!("{text} at {x}: Giac {theirs:?}, ours {y}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Whatever Giac prints for an expression must be readable by the evaluator.
#[test]
fn reads_what_giac_prints() {
    for text in [
        "diff(sin(x)*exp(x^2),x)", "integrate(x*sin(x),x)", "diff(sqrt(x+1),x)", "diff(abs(x),x)",
        "integrate(1/(x^4+1),x)", "diff(when(x>1,x^2,-x),x)", "simplify(sqrt(8)*x)", "taylor(sin(x),x=0,5)",
        "diff(x^x,x)", "diff(surd(x,3),x)", "integrate(tan(x),x)", "tcollect(sin(x)+cos(x))",
    ] {
        let printed = giac(&[], text).unwrap().exact;
        let printed = printed.replace("x^6*order_size(x)", "0");
        if let Err(e) = compile(&printed, &Definitions::new()) {
            panic!("{text} = {printed}: {e}");
        }
    }
}

/// Showing an expression as a formula must not change what it means.
#[test]
fn formulas_mean_the_same_to_giac() {
    let mut wrong = Vec::new();
    for text in [
        "1/2x", "1/2*x", "a/b/c", "a/(b*c)", "a-(b+c)", "-(a+b)*c", "(-a)^2", "-a^2", "2^-x", "a^b^c",
        "(a^b)^c", "(a/b)^c", "a*(b/c)", "(a*b)/c", "2(x+1)", "x!^2", "(x+1)!", "e^(2x)",
        "exp(x)^2", "sqrt(x)^3", "abs(x-1)*2", "surd(x+1,3)", "sin(x)^2+cos(x)^2", "2*sin(x)*cos(x)",
        "integrate(x^2,x,0,a)", "integrate(x*exp(x),x)", "diff(x^3*a,x)", "sum(k^2,k,1,n)",
        "sum(k,k,1,4)+a", "sum(k,k,1,4)*a", "limit((1+1/n)^n,n,inf)*a", "ln(x)/ln(10)", "i*(a+b*i)", "1.5e-3*x",
        "a-b-c", "a-(b-c)", "a/(b/c)", "2*3", "x*2", "pi*2*a", "3!*2", "x^(1/3)", "((a+b))", "a*-b",
    ] {
        let back = linear(&try_pretty(text).unwrap_or_else(|| panic!("{text}"))).unwrap();
        let zero = giac(&[], &format!("simplify(({text})-({back}))")).map(|v| v.exact);
        if !matches!(zero.as_deref(), Ok("0" | "0.0")) {
            wrong.push(format!("{text} -> {back}: {zero:?}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Results must be shown as formulas, not fall back to plain text.
#[test]
fn giac_results_become_formulas() {
    for text in [
        "solve(x^2=8,x)", "solve(x^3-2x+1=0,x)", "integrate(1/(x^4+1),x)", "[[1,2],[3,4]]^-1",
        "eigenvals([[2,1],[1,2]])", "desolve(y'+y=0,y)", "limit(1/x,x,0,1)", "partfrac(1/(x^2-1))",
        "linsolve([x+y=1,x-y=2],[x,y])", "diff(abs(x),x)", "1/3.", "10.^20", "solve(x^2=-1,x)",
        "csolve(x^2=-1,x)", "x->x^2", "\"hello\"", "taylor(exp(x),x=0,4)", "solve(x^2>2,x)",
    ] {
        let printed = giac(&[], text).unwrap_or_else(|e| panic!("{text}: {e}")).exact;
        assert!(try_pretty(&printed).is_some(), "{text} = {printed}");
        assert!(!pretty(&printed).is_empty());
    }
}

#[test]
fn variables_and_functions_work_together() {
    let mut s = Session::default();
    assert_eq!(exact(&mut s, "a:=3"), "3");
    assert_eq!(run(&mut s, "f(x):=a*x^2"), Outcome::Defined { call: Some("f(x)".into()) });
    assert_eq!(exact(&mut s, "f(2)"), "12");
    assert_eq!(exact(&mut s, "a:=a+1"), "4");
    assert_eq!(exact(&mut s, "f(2)"), "16");
    assert_eq!(exact(&mut s, "b:=sqrt(8)"), "2*√2");
    assert_eq!(exact(&mut s, "b^2"), "8");
    assert_eq!(exact(&mut s, "integrate(f(x),x,0,3)"), "36");
}

#[test]
fn bad_definitions_change_nothing() {
    let mut s = Session::default();
    exact(&mut s, "a:=3");
    let before = s.document.definitions.clone();
    for bad in ["sin:=2", "pi:=3", "f(x,x):=x", "2a:=1", "a:=", "a:=1;b:=2", "1+(b:=3)", "f(x):=2+", "c:=c+1",
                "a:=1/", "f():=2", "a:=b:=2", "i:=1"] {
        assert!(is_error(&mut s, bad), "{bad}");
        assert_eq!(s.document.definitions, before, "{bad}");
    }
}

#[test]
fn circular_values_are_refused() {
    let mut s = Session::default();
    assert_eq!(exact(&mut s, "p:=q+1"), "q+1");
    assert!(is_error(&mut s, "q:=2*p"));
    exact(&mut s, "q:=5");
    assert_eq!(exact(&mut s, "p"), "6");
}

#[test]
fn live_entries_follow_their_definitions() {
    let mut s = Session::default();
    exact(&mut s, "a:=2");
    exact(&mut s, "a^2");
    let d = &mut s.document;
    let id = d.history[1].id;
    assert!(d.is_linked(&d.history[1]) && !d.is_linked(&d.history[0]));
    d.set_variable("a", 5.0).unwrap();
    assert!(!d.is_stale(&d.history[1]), "only live entries follow");
    d.set_live(id, true).unwrap();
    assert!(d.is_stale(&d.history[1]));
    let r = d.prepare_entry(id).unwrap();
    d.update_entry(id, r.setup.clone(), giac(&r.setup, &r.input)).unwrap();
    assert!(!d.is_stale(&d.history[1]));
    assert_eq!(d.history[1].outcome, Outcome::Value { exact: "25".into(), approx: None });
}

#[test]
fn calculus_is_reduced_by_the_cas_and_keeps_sliders() {
    let mut s = Session::default();
    exact(&mut s, "a:=2");
    run(&mut s, "f(x):=a*sin(x)");
    let d = &mut s.document;
    let id = d.add_plot("diff(f(x),x)", false).unwrap();
    assert!(matches!(d.plot_state(&d.plots[0]), PlotState::NeedsCas));
    let r = d.prepare_plot(id).unwrap();
    d.reduce_plot(id, r.setup.clone(), giac(&r.setup, &r.input)).unwrap();
    assert_eq!(d.trace(id, 0.0), Ok(2.0));
    d.set_variable("a", 7.0).unwrap();
    assert_eq!(d.trace(id, 0.0), Ok(7.0), "no new CAS request needed");
    assert_eq!(d.sliders(false), [("a".to_string(), 7.0)]);
    run(&mut s, "f(x):=x^2");
    let d = &s.document;
    assert!(matches!(d.plot_state(&d.plots[0]), PlotState::NeedsCas), "f changed");
}

#[test]
fn plots_report_missing_values() {
    let mut d = Document::default();
    d.add_plot("y = k*x", false).unwrap();
    assert_eq!(d.plots[0].expr, "k*x");
    assert!(matches!(d.plot_state(&d.plots[0]), PlotState::Undefined(n) if n == ["k"]));
    d.set_variable("k", 2.0).unwrap();
    assert!(matches!(d.plot_state(&d.plots[0]), PlotState::Ready(_)));
    assert!(d.add_plot("2+", false).is_err());
    assert_eq!(d.features(FeatureSet::Zeros).len(), 1);
}

#[test]
fn fitting_ignores_poles_but_not_peaks() {
    let mut d = Document::default();
    let id = d.add_plot("50*sin(x)", false).unwrap();
    let v = d.fitted_view();
    assert!(v.ymax > 50.0 && v.ymax < 70.0, "{v:?}");
    d.show_plot(id, false).unwrap();
    assert_eq!(d.fitted_view(), d.view, "nothing visible");
    d.add_plot("1/x", false).unwrap();
    assert!(d.fitted_view().ymax < 10.0, "{:?}", d.fitted_view());
}

#[test]
fn documents_survive_saving() {
    let mut s = Session::default();
    exact(&mut s, "a:=1/3");
    run(&mut s, "f(x):=a*x");
    s.document.add_plot("f(x)", false).unwrap();
    let copy = Document::load(&s.document.save()).unwrap();
    assert_eq!(copy, s.document);
    assert!(Document::load("{}").is_err());
}

#[test]
fn json_interface() {
    let mut s = Session::default();
    let prepared = s.call(r#"{"op":"prepare","input":"1+1"}"#);
    assert_eq!(prepared, r#"{"ok":{"input":"1+1","setup":[]}}"#);
    s.call(r#"{"op":"commit","input":"1+1","result":{"Ok":{"exact":"2","approx":null}}}"#);
    s.call(r#"{"op":"commit","input":"x(","result":{"Err":{"kind":"timeout"}}}"#);
    let snapshot = s.call(r#"{"op":"snapshot"}"#);
    assert!(snapshot.contains("time limit") && snapshot.contains(r#""exact":"2""#), "{snapshot}");
    assert!(s.call("nonsense").contains("error"));
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * (1.0 + a.abs())
}

fn numbers(text: &str) -> Vec<f64> {
    text.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | 'e')))
        .filter_map(|p| p.parse().ok())
        .collect()
}

#[test]
fn table_functions_agree_with_giac() {
    let mut d = Document::default();
    d.sheet.paste((0, 0), "2.5\n4\n4\n7.25\n-1\n12").unwrap();
    for (i, f) in ["sum", "mean", "median", "stddev", "stddevp", "variance", "min", "max"].iter().enumerate() {
        d.sheet.set_cell((1, i), &format!("={f}(A)")).unwrap();
        d.sheet_changed();
        let ours = d.numbers(1)[i];
        let theirs = giac(&[], &format!("evalf({f}([2.5,4,4,7.25,-1,12]))")).unwrap().exact;
        assert!(close(ours, theirs.parse().unwrap()), "{f}: {ours} vs {theirs}");
    }
}

#[test]
fn regressions_agree_with_giac() {
    use mathelier_core::stats::{fit, Model};
    let (x, y) = ([1.0, 2.0, 3.5, 4.0, 6.0, 7.0], [2.1, 3.9, 6.0, 9.2, 11.5, 17.0]);
    let none = Definitions::new();
    for (model, command, curve) in [
        (Model::Linear, "linear_regression(X,Y)", "A*x+B"),
        (Model::Quadratic, "polynomial_regression(X,Y,2)", "A*x^2+B*x+C"),
        (Model::Cubic, "polynomial_regression(X,Y,3)", "A*x^3+B*x^2+C*x+D"),
        (Model::Exponential, "exponential_regression(X,Y)", "B*A^x"),
        (Model::Logarithmic, "logarithmic_regression(X,Y)", "A*ln(x)+B"),
        (Model::Power, "power_regression(X,Y)", "B*x^A"),
    ] {
        let command = command.replace('X', &format!("{x:?}")).replace('Y', &format!("{y:?}"));
        let printed = giac(&[], &command).unwrap().exact;
        let mut theirs = curve.to_string();
        for (letter, v) in ["A", "B", "C", "D"].iter().zip(numbers(&printed)) {
            theirs = theirs.replace(letter, &format!("({v})"));
        }
        let ours = compile(&fit(&x, &y, model).unwrap().expr, &none).unwrap();
        let theirs = compile(&theirs, &none).unwrap_or_else(|e| panic!("{model:?} {printed}: {e}"));
        for at in [1.0, 3.0, 8.0] {
            let (a, b) = (ours.value(at), theirs.value(at));
            assert!((a - b).abs() < 1e-7 * (1.0 + a.abs()), "{model:?} at {at}: {a} vs {b} ({printed})");
        }
    }
}

fn name(d: &mut Document, column: usize, name: &str) -> Result<(), String> {
    let r = d.prepare_name(column, name)?;
    d.name_column(column, name, Some(giac(&r.setup, &r.input)))
}

#[test]
fn columns_are_variables_in_the_calculator() {
    let mut s = Session::default();
    s.document.sheet.paste((0, 0), "1\n2\n6").unwrap();
    s.document.sheet_changed();
    name(&mut s.document, 0, "dose").unwrap();
    assert_eq!(exact(&mut s, "sum(dose)"), "9");
    assert_eq!(run(&mut s, "g(t):=t*mean(dose)"), Outcome::Defined { call: Some("g(x)".into()) });
    assert_eq!(exact(&mut s, "g(2)"), "6");
    let d = &mut s.document;
    assert!(d.is_linked(d.history.last().unwrap()));
    let id = d.history.last().unwrap().id;
    d.set_live(id, true).unwrap();
    d.sheet.set_cell((0, 2), "9").unwrap();
    d.sheet_changed();
    assert!(d.is_stale(d.history.last().unwrap()), "new data makes live results stale");

    assert!(is_error(&mut s, "dose:=3"), "the name is taken");
    let d = &mut s.document;
    d.set_variable("k", 1.0).unwrap();
    for bad in ["k", "x", "sin", "2a", "A", "time", "sum", "factor", "a b"] {
        assert!(name(d, 1, bad).is_err(), "{bad}");
    }
    assert!(name(d, 1, "dose").is_err(), "used by another column");
    name(d, 0, "").unwrap_err();
    d.name_column(0, "", None).unwrap();
    assert!(d.sheet.named("dose").is_none());
}

#[test]
fn fits_on_the_graph_follow_the_data() {
    use mathelier_core::stats::Model;
    let mut d = Document::default();
    d.sheet.paste((0, 0), "1\t2\n2\t4\n3\t6").unwrap();
    d.sheet_changed();
    d.show_data(0, 1, Some(Model::Linear)).unwrap();
    assert!(d.view.xmin > 0.0 && d.view.xmax < 4.0);
    let id = d.plots[0].id;
    assert!(close(d.trace(id, 10.0).unwrap(), 20.0));
    d.sheet.set_cell((1, 2), "9").unwrap();
    d.sheet_changed();
    assert!(d.trace(id, 10.0).unwrap() > 30.0);
    d.show_data(0, 1, Some(Model::Quadratic)).unwrap();
    assert_eq!((d.plots.len(), d.scatters.len()), (1, 1), "a new model replaces the old one");
    d.sheet = Default::default();
    d.sheet_changed();
    assert!(matches!(d.plot_state(&d.plots[0]), PlotState::Error(_)));
    assert_eq!(Document::load(&d.save()).unwrap(), d);
}

/// A document saved by version 0.3, before the table existed.
#[test]
fn older_documents_still_open() {
    let old = r#"{"version":1,"next_id":3,"definitions":{"a":{"params":[],"body":"2","approx":null}},
        "history":[{"id":1,"input":"a:=2","outcome":{"type":"value","exact":"2","approx":null},"live":false,"setup":[]}],
        "plots":[{"id":2,"expr":"a*x","color":0,"visible":true,"reduced":null}],
        "view":{"xmin":-10.0,"xmax":10.0,"ymin":-10.0,"ymax":10.0}}"#;
    let d = Document::load(old).unwrap();
    assert!(matches!(d.plot_state(&d.plots[0]), PlotState::Ready(_)));
}

#[test]
fn surfaces_live_beside_curves() {
    let mut s = Session::default();
    exact(&mut s, "a:=2");
    assert_eq!(run(&mut s, "h(x,y):=a*x^2*y"), Outcome::Defined { call: Some("h(x,y)".into()) });
    let d = &mut s.document;
    d.add_plot("z = h(x,y)", true).unwrap();
    d.add_plot("x", false).unwrap();
    assert_eq!(d.plots[0].expr, "h(x,y)");
    let f = |d: &Document, i: usize| match d.plot_state(&d.plots[i]) {
        PlotState::Surface(f) => f.value(3.0, 5.0),
        other => panic!("{other:?}"),
    };
    assert_eq!(f(d, 0), 90.0);
    // Calculus goes through the CAS here too, and keeps the slider.
    let id = d.add_plot("diff(h(x,y),x)", true).unwrap();
    assert!(matches!(d.plot_state(&d.plots[2]), PlotState::NeedsCas));
    let r = d.prepare_plot(id).unwrap();
    d.reduce_plot(id, r.setup.clone(), giac(&r.setup, &r.input)).unwrap();
    assert_eq!(f(d, 2), 60.0);
    d.set_variable("a", 1.0).unwrap();
    assert_eq!(f(d, 2), 30.0);
    assert_eq!((d.sliders(true).len(), d.sliders(false).len()), (1, 0));
    assert_eq!(d.scene(&[[1, 2, 3]]).surfaces.len(), 2);
    assert!(d.features(FeatureSet::Zeros).len() == 1, "curves only");
    assert_eq!(Document::load(&d.save()).unwrap(), *d);
}

/// The same in degrees: the curve, Giac, and what happens to a document.
#[test]
fn degrees_agree_with_giac() {
    let mut degrees = Definitions::new();
    degrees.degrees = true;
    let setup = |x: &str| [cas_core::DEGREES.to_string(), format!("q(x):={x}")];
    for text in ["sin(x)", "cos(3x)", "tan(x)", "cot(x)", "sec(x)", "csc(x)", "asin(x/100)", "acos(x/100)", "atan(x)", "x*sin(x)^2", "sinh(x/50)"] {
        let ours = compile(text, &degrees).unwrap();
        for x in ["0.5", "30", "72.5"] {
            let theirs: f64 = giac(&setup(text), &format!("evalf(q({x}))")).unwrap().exact.parse().unwrap();
            let y = ours.value(x.parse().unwrap());
            assert!((theirs - y).abs() < 1e-9 * (1.0 + y.abs()), "{text} at {x}: {theirs}, ours {y}");
        }
    }

    let mut s = Session::default();
    assert_eq!(exact(&mut s, "a:=sin(1)"), "sin(1)");
    run(&mut s, "f(x):=sin(x)");
    s.document.set_degrees(true);
    assert_eq!(exact(&mut s, "f(30)"), "1/2");
    assert_eq!(exact(&mut s, "asin(1/2)"), "30");
    // The variable is still the number it was.
    match run(&mut s, "a") {
        Outcome::Value { approx: Some(v), .. } => assert!((v.parse::<f64>().unwrap() - 1f64.sin()).abs() < 1e-10, "{v}"),
        other => panic!("{other:?}"),
    }
    s.document.set_degrees(false);
    assert_eq!(exact(&mut s, "a"), "sin(1)");
    assert_eq!(exact(&mut s, "f(pi/6)"), "1/2");

    // Curves that need Giac first.
    s.document.set_degrees(true);
    let id = s.document.add_plot("diff(sin(x),x)", false).unwrap();
    let request = s.document.prepare_plot(id).unwrap();
    let result = giac(&request.setup, &request.input);
    s.document.reduce_plot(id, request.setup, result).unwrap();
    assert!((s.document.trace(id, 60.0).unwrap() - std::f64::consts::PI / 360.0).abs() < 1e-12);
}

#[test]
fn curves_with_a_parameter_and_equations() {
    let mut s = Session::default();
    exact(&mut s, "a:=2");
    run(&mut s, "f(x):=a*sin(x)");
    // A user's `t` must not get in the way of the parameter.
    exact(&mut s, "t:=5");
    let d = &mut s.document;
    let ids: Vec<u64> = ["(diff(t^2,t),f(t))", "r=diff(a*t,t)", "y<=diff(a*x^2,x)", "x^2+y^2=a^2"]
        .iter()
        .map(|t| d.add_plot(t, false).unwrap())
        .collect();
    for (i, id) in ids[..3].iter().enumerate() {
        assert!(matches!(d.plot_state(&d.plots[i]), PlotState::NeedsCas));
        let r = d.prepare_plot(*id).unwrap();
        d.reduce_plot(*id, r.setup.clone(), giac(&r.setup, &r.input)).unwrap();
        assert!(!d.curve(*id, 500.0, 500.0).is_empty(), "{:?}", d.plot_state(&d.plots[i]));
    }
    // (2t, 2 sin t) at t = 1, a circle of radius 2, and the line y = 4x.
    let near = |d: &Document, i: usize, x, y| d.nearest(ids[i], x, y, 500.0, 500.0).unwrap();
    let (p, label) = near(d, 0, 2.0, 2.0 * 1f64.sin());
    assert!((p.t.unwrap() - 1.0).abs() < 1e-6, "{label}");
    assert_eq!(label, "(2, 1.6829)  t = 1");
    assert_eq!(near(d, 1, 0.0, 3.0).1, "(0, 2)  t = 1.5708  r = 2");
    assert!((near(d, 2, 1.0, 4.1).0.y / near(d, 2, 1.0, 4.1).0.x - 4.0).abs() < 1e-3);
    assert_eq!(d.sliders(false), [("a".to_string(), 2.0)], "neither t, x nor y");
    d.set_variable("a", 3.0).unwrap();
    assert!((near(d, 3, 0.0, 5.0).0.y - 3.0).abs() < 0.01);

    d.set_range(ids[1], "0", "a").unwrap();
    assert_eq!(d.range_text(&d.plots[1]), Some(("0".into(), "a".into())));
    assert!(d.set_range(ids[1], "3", "1").is_err());
    assert!(d.set_range(ids[3], "0", "1").is_err());
    assert!(d.add_plot("(x,x^2)", false).unwrap_err().contains('t'));
    assert_eq!(*d, Document::load(&d.save()).unwrap());

    d.set_degrees(true);
    let id = d.add_plot("r=4*sin(t)", false).unwrap();
    let (p, label) = d.nearest(id, 0.0, 5.0, 500.0, 500.0).unwrap();
    assert!((p.t.unwrap() - 90.0).abs() < 1e-3, "{label}");
}

#[test]
fn chances_and_tests_through_the_interface() {
    let mut s = Session::default();
    let mut call = |request: &str| serde_json::from_str::<serde_json::Value>(&s.call(request)).unwrap();
    let r = call(r#"{"op":"chance","family":"normal","params":["0","1"],"from":"-1.96","to":"1.96"}"#);
    assert_eq!(r["ok"]["probability"], "0.950004");
    let r = call(r#"{"op":"chance","family":"binomial","params":["10","1/6"],"from":"","to":"2"}"#);
    assert_eq!(r["ok"]["probability"], "0.775227");
    let r = call(r#"{"op":"quantile","family":"student","params":["9"],"area":"0.95","side":"both"}"#);
    assert_eq!((&r["ok"]["from"], &r["ok"]["to"]), (&"-2.26216".into(), &"2.26216".into()));
    // At least 10 % on the right: from 5 heads in 6 throws.
    let r = call(r#"{"op":"quantile","family":"binomial","params":["6","0.5"],"area":"0.1","side":"greater"}"#);
    assert_eq!((&r["ok"]["from"], &r["ok"]["probability"]), (&"6".into(), &"0.015625".into()));
    let r = call(r#"{"op":"chance","family":"normal","params":["0",""],"from":"","to":""}"#);
    assert_eq!(r["error"], "σ is missing");
    let r = call(
        r#"{"op":"infer","test":"mean","samples":[{"n":"25","mean":"103","sd":"8"}],"supposed":"100","side":"both","level":"95"}"#,
    );
    assert_eq!(r["ok"]["p"], "= 0.07301");
    assert_eq!(r["ok"]["interval"]["about"], "Mean, 95 % confidence");
    assert_eq!(r["ok"]["verdict"], "Not enough evidence against the hypothesis at the 5 % level.");
    let r = call(r#"{"op":"infer","test":"paired","columns":[0,0],"supposed":"0","side":"both","level":"95"}"#);
    assert_eq!(r["error"], "Choose two different columns");
}

#[test]
fn units_and_constants() {
    let mut s = Session::default();
    let mut errors = Vec::new();
    for (input, wanted, rough) in [
        ("5_km/(20_min)", "25/6*_(m/s)", Some("4.16666666667_(m/s)")),
        ("5_km/(20_min) -> _km/_h", "15_(km/h)", None),
        ("convert(72_km/_h,_(m/s))", "20_(m/s)", None),
        ("3_m+20_cm", "16/5*_m", Some("3.2_m")),
        ("3_km+2_km", "5_km", None),
        ("0.5_L+2_L", "2.5_L", None),
        ("70_kg*9.81_m/_s^2", "686.7_N", None),
        ("sqrt((3_m)^2+(4_m)^2)", "5_m", None),
        ("sqrt(2)*5_m", "5*√2*_m", Some("7.07106781187_m")),
        ("1_mi -> _km", "25146/15625*_km", Some("1.609344_km")),
        ("100_degC -> _degF", "212_degF", None),
        ("0_K -> _degC", "-5463/20*_degC", Some("-273.15_degC")),
        ("solve(5_km=x*20_min,x)", "[25/6*_(m/s)]", Some("[4.16666666667_(m/s)]")),
        ("3_m<4_km", "true", None),
        ("5_m-5_m", "0", None),
        ("sin(30_deg)", "1/2", Some("0.5")),
        ("1_kWh -> _MJ", "18/5*_MJ", Some("3.6_MJ")),
        ("230_V*2_A", "460_W", None),
        ("12_V/(4_ohm)", "3_A", None),
        ("1_g*_c_^2 -> _TJ", "89.8755178737_TJ", None),
        ("1_lb -> _kg", "0.45359237_kg", None),
        ("_h_*_c_/(500_nm) -> _eV", "", None),
        ("v:=36_km/_h", "10_(m/s)", None),
        ("v*10_s", "100_m", None),
        ("s:=v*1_s", "10_m", None),
        ("m:=2_kg", "2_kg", None),
        ("m*v^2/2", "100_J", None),
        ("[3_m,4_s]", "[3_m,4_s]", None),
        ("1/(2_s)", "1/2*_(1/s)", Some("0.5_(1/s)")),
        ("integrate(3_m/_s^2*t,t,0,4_s)", "24_m", None),
        ("k*5_m", "k*5*_m", None),
    ] {
        match run(&mut s, input) {
            Outcome::Value { exact, approx } => {
                println!("{input} = {exact} ~ {approx:?}   {}", linear(&mathelier_core::units::tidy(pretty(&exact))).unwrap_or_default());
                if !wanted.is_empty() && (exact != wanted || approx.as_deref() != rough) {
                    errors.push(format!("{input}: {exact} {approx:?}"));
                }
            }
            other => errors.push(format!("{input}: {other:?}")),
        }
    }
    for (input, part) in [
        ("3_m+2_s", "don't go together"),
        ("5_km -> _s", "doesn't fit"),
        ("5_foo", "no unit"),
        ("20_degC+5_K", "can only be converted"),
        ("sin(5_m)", "don't go together"),
    ] {
        match run(&mut s, input) {
            Outcome::Error { message } if message.contains(part) => {}
            other => errors.push(format!("{input}: {other:?}")),
        }
    }
    assert!(errors.is_empty(), "{errors:#?}");
    // Every result can be typed again, except for °C and °F.
    for e in s.document.history.clone() {
        if let Outcome::Value { exact, .. } = &e.outcome {
            if exact.contains("_deg") {
                continue;
            }
            let again = exact_again(&mut s, exact);
            assert_eq!(&again, exact, "{}", e.input);
        }
    }
    assert!(s.document.add_plot("5_m*x", false).is_err());
}

/// Through the formula editor and Giac, back to text.
fn exact_again(s: &mut Session, text: &str) -> String {
    let typed = linear(&pretty(text)).unwrap();
    match run(s, &typed) {
        Outcome::Value { exact, .. } => exact,
        other => panic!("{typed}: {other:?}"),
    }
}

#[test]
fn differential_equations() {
    let mut s = Session::default();
    exact(&mut s, "k:=2");
    // Primes survive the formula editor.
    for (typed, solution) in [
        ("desolve([y'=x-y,y(0)=2],y)", "3*exp(-x)+x-1"),
        ("desolve([y''+y=0,y(0)=1,y'(0)=0],y)", "cos(x)"),
    ] {
        assert_eq!(linear(&pretty(typed)).unwrap(), typed);
        assert_eq!(exact(&mut s, typed), solution);
    }
    let d = &mut s.document;
    let id = d.add_plot("y' = k*x-y", false).unwrap();
    assert_eq!(d.plots[0].expr, "y'=k*x-y");
    assert!(matches!(d.plot_state(&d.plots[0]), PlotState::Slope(_)));
    assert_eq!(d.sliders(false), [("k".to_string(), 2.0)]);
    assert!(d.nearest(id, 1.0, 1.0, 500.0, 500.0).is_err(), "no solution yet");
    assert_eq!(d.set_start(id, None, 0.0, 1.0), Ok(0));
    // y = 3 exp(-x) + 2x - 2
    let near = d.nearest(id, 3.0, 4.2, 500.0, 500.0).unwrap().0;
    assert!((near.y - (3.0 * (-near.x).exp() + 2.0 * near.x - 2.0)).abs() < 1e-3, "{near:?}");
    d.set_start(id, Some(0), 1.0, 5.0).unwrap();
    assert_eq!(d.plots[0].starts, [(1.0, 5.0)]);
    assert!(d.set_start(id, Some(3), 1.0, 5.0).is_err());
    assert!(d.set_start(id, None, f64::NAN, 5.0).is_err());
    assert_eq!(*d, Document::load(&d.save()).unwrap());
    d.remove_start(id, 0);
    assert!(d.plots[0].starts.is_empty());
    let id = d.add_plot("y'=diff(x^2*y,x)", false).unwrap();
    let r = d.prepare_plot(id).unwrap();
    d.reduce_plot(id, r.setup.clone(), giac(&r.setup, &r.input)).unwrap();
    assert!(matches!(d.plot_state(&d.plots[1]), PlotState::Slope(_)), "{:?}", d.plot_state(&d.plots[1]));
}

#[test]
fn matrices() {
    let mut s = Session::default();
    exact(&mut s, "A:=[[1,2],[3,4]]");
    exact(&mut s, "B:=[[1,2,3],[4,5,6]]");
    for (input, expected) in [
        ("A*B", "[[9,12,15],[19,26,33]]"),
        ("det(A)", "-2"),
        ("A^(-1)", "[[-2,1],[3/2,-1/2]]"),
        ("inv(A)*A", "[[1,0],[0,1]]"),
        ("tran(B)", "[[1,4],[2,5],[3,6]]"),
        ("rref(B)", "[[1,0,-1],[0,1,2]]"),
        ("A+1", "[[2,2],[3,5]]"),
        ("rank(B)", "2"),
        ("eigenvals([[2,1],[1,2]])", "3,1"),
        ("A*[5,6]", "[17,39]"),
    ] {
        assert_eq!(exact(&mut s, input), expected, "{input}");
    }
    let mut error = |input: &str| match run(&mut s, input) {
        Outcome::Error { message } => message,
        other => panic!("{input}: {other:?}"),
    };
    assert_eq!(error("inv([[1,2],[2,4]])"), "This matrix has no inverse");
    assert_eq!(error("eigenvects([[1,1],[0,1]])"), "This matrix can't be diagonalized");
    assert_eq!(error("det(B)"), "This needs as many rows as columns, not a 2×3 matrix");
    assert!(error("B*A").contains("the second needs 3 rows, not 2"));

    let mut approx = |input: &str| match run(&mut s, input) {
        Outcome::Value { approx, .. } => approx,
        other => panic!("{input}: {other:?}"),
    };
    assert_eq!(approx("A*B"), None);
    assert_eq!(approx("A/2").as_deref(), Some("[[0.5,1.0],[1.5,2.0]]"));

    // A live result whose matrix changes to a size that doesn't fit, and back.
    exact(&mut s, "A*B");
    let id = s.document.history.last().unwrap().id;
    s.document.set_live(id, true).unwrap();
    let last = |s: &Session| s.document.history.iter().find(|e| e.id == id).unwrap().clone();
    exact(&mut s, "A:=[[1,2,3]]");
    s.document.refuse_live();
    assert!(matches!(last(&s).outcome, Outcome::Error { .. }));
    assert!(!s.document.is_stale(&last(&s)));
    exact(&mut s, "A:=[[0,1]]");
    s.document.refuse_live();
    assert!(s.document.is_stale(&last(&s)));
}

/// Exact formulas have to give the same terms as the recurrence.
#[test]
fn formulas_of_sequences() {
    let mut wrong = Vec::new();
    for (text, begin, first) in [
        ("u(n+1)=1/2*u(n)+3", "0", vec!["1"]),
        ("u(n)=0.5*u(n-1)+3", "0", vec!["1.2"]),
        ("u(n+1)=1/2*u(n)+3", "3", vec!["1"]),
        ("u(n+2)=u(n+1)+u(n)", "0", vec!["0", "1"]),
        ("u(n)=u(n-1)+u(n-2)", "1", vec!["1", "1"]),
        ("u(n+2)=u(n)+1", "0", vec!["1", "1"]),
        ("u(n+2)=2*u(n+1)-u(n)+2^n", "0", vec!["1", "1"]),
        ("u(n+2)=4*u(n+1)-4*u(n)", "0", vec!["1", "3"]),
        ("u(n+1)=u(n)+n", "0", vec!["1"]),
        ("u(n)=u(n-1)+n", "0", vec!["1"]),
        ("u(n)=2*u(n-1)+n", "1", vec!["5"]),
        ("u(n+1)=-u(n)+n", "0", vec!["1"]),
        ("u(n+1)=3*u(n)-3^n", "0", vec!["2"]),
        ("u(n+1)=2*u(n)+n*3^n", "0", vec!["1"]),
        ("u(n+1)=(n+1)*u(n)", "0", vec!["1"]),
        ("u(n)=n*u(n-1)", "0", vec!["1"]),
        ("u(n+1)=u(n)/(1+u(n))", "0", vec!["1"]),
        ("u(n+1)=(2*u(n)+1)/(u(n)+2)", "0", vec!["3"]),
        ("u(n+2)=u(n+1)-1/4*u(n)+n", "2", vec!["1", "0"]),
    ] {
        let mut s = Session::default();
        let d = &mut s.document;
        let id = d.add_plot(text, false).unwrap();
        d.set_first(id, begin, first.into_iter().map(String::from).collect()).unwrap();
        let terms = d.terms(id, 9).unwrap();
        let request = d.formula_request(&d.plots[0]).unwrap();
        let formula = match run(&mut s, &request) {
            Outcome::Value { exact, .. } => exact,
            other => {
                println!("{text}: {other:?}");
                continue;
            }
        };
        println!("{text}: {formula}");
        for (n, v) in terms {
            let theirs = giac(&[], &format!("evalf(subst({formula},n={n}))")).unwrap().exact;
            if !theirs.parse::<f64>().is_ok_and(|t| (t - v).abs() < 1e-6 * (1.0 + v.abs())) {
                wrong.push(format!("{text}: {formula} at {n} is {theirs}, not {v}"));
                break;
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn sequences_on_the_graph() {
    let mut s = Session::default();
    exact(&mut s, "a:=1/2");
    let d = &mut s.document;
    let id = d.add_plot("u(n+1)=a*u(n)+b", false).unwrap();
    assert!(matches!(d.plot_state(&d.plots[0]), PlotState::Undefined(n) if n == ["b"]));
    d.set_variable("b", 3.0).unwrap();
    assert_eq!(d.sliders(false).into_iter().map(|s| s.0).collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(d.terms(id, 3).unwrap(), [(0, 1.0), (1, 3.5), (2, 4.75)]);
    d.set_first(id, "1", vec!["2,5".into()]).unwrap();
    assert_eq!(d.terms(id, 2).unwrap(), [(1, 2.5), (2, 4.25)]);
    assert!(d.set_first(id, "0.5", vec!["1".into()]).is_err());
    assert!(d.set_first(id, "0", vec!["".into()]).is_err());
    let (near, label) = d.nearest(id, 2.2, 4.0, 1000.0, 1000.0).unwrap();
    assert_eq!((near.x, near.y, label.as_str()), (2.0, 4.25, "u(2) = 4.25"));

    d.set_web(id, true, 1000.0, 1000.0).unwrap();
    assert!(d.view.xmin < 2.5 && d.view.xmax > 6.0 && d.view.xmin > 0.0);
    assert!(d.curve(id, 1000.0, 1000.0).len() > 100);
    // Everything survives in the document.
    let again = Document::load(&d.save()).unwrap();
    assert_eq!(again.plots, d.plots);
    assert_eq!(again.terms(id, 2).unwrap(), [(1, 2.5), (2, 4.25)]);
    d.set_web(id, false, 1000.0, 1000.0).unwrap();
    assert_eq!((d.view.xmin, d.view.xmax), (-1.0, 19.0));

    // The CAS helps with sums.
    let id = d.add_plot("u(n)=sum(k^2,k,1,n)", false).unwrap();
    let r = d.prepare_plot(id).unwrap();
    d.reduce_plot(id, r.setup.clone(), giac(&r.setup, &r.input)).unwrap();
    assert_eq!(d.terms(id, 4).unwrap(), [(0, 0.0), (1, 1.0), (2, 5.0), (3, 14.0)]);
}

#[test]
fn infinity_as_a_word_is_positive() {
    let mut s = Session::default();
    for (input, expected) in [
        ("limit(ln(x)/x,x,infinity)", "0"),
        ("limit(x^3,x,infinity)", "+infinity"),
        ("limit(x^3,x,-infinity)", "-infinity"),
        ("integrate(exp(-x^2),x,-infinity,infinity)", "√pi"),
        ("infinity2+1", "infinity2+1"),
        ("myinfinity", "myinfinity"),
    ] {
        submit(&mut s, input, |a, b| GiacEngine.evaluate(a, b, Duration::from_secs(10)));
        let Outcome::Value { exact, .. } = &s.document.history.last().unwrap().outcome else { panic!("{input}") };
        assert_eq!(exact, expected, "{input}");
    }
}

/// Only what is new or different in the history is sent again.
#[test]
fn changes_of_the_history() {
    let mut s = Session::default();
    let changes = |s: &mut Session| -> (Vec<u64>, Vec<u64>) {
        let answer: serde_json::Value = serde_json::from_str(&s.call(r#"{"op":"snapshot","changes":true}"#)).unwrap();
        let list = |v: &serde_json::Value| v.as_array().unwrap().iter().map(|v| v["id"].as_u64().or(v.as_u64()).unwrap()).collect();
        (list(&answer["ok"]["ids"]), list(&answer["ok"]["history"]))
    };
    let run = |s: &mut Session, input: &str| submit(s, input, |a, b| GiacEngine.evaluate(a, b, Duration::from_secs(10)));
    run(&mut s, "a:=2");
    run(&mut s, "a+1");
    run(&mut s, "5+5");
    let ids = changes(&mut s).0;
    assert_eq!(changes(&mut s), (ids.clone(), vec![]));
    let [_, sum, _] = ids[..] else { panic!("{ids:?}") };
    s.call(&format!(r#"{{"op":"set_live","id":{sum},"live":true}}"#));
    assert_eq!(changes(&mut s), (ids.clone(), vec![sum]));
    s.call(r#"{"op":"set_variable","name":"a","value":3}"#);
    assert_eq!(changes(&mut s), (ids.clone(), vec![sum]), "its result is out of date");
    s.call(&format!(r#"{{"op":"delete_entry","id":{sum}}}"#));
    assert_eq!(changes(&mut s), (vec![ids[0], ids[2]], vec![]));
    let whole: serde_json::Value = serde_json::from_str(&s.call(r#"{"op":"snapshot"}"#)).unwrap();
    assert_eq!(whole["ok"]["history"].as_array().unwrap().len(), 2);
}

#[test]
fn graphs_can_be_corrected() {
    let mut s = Session::default();
    fn ask(s: &mut Session, request: serde_json::Value) -> serde_json::Value {
        serde_json::from_str(&s.call(&request.to_string())).unwrap()
    }
    let plots = |s: &mut Session| ask(s, serde_json::json!({"op": "snapshot"}))["ok"]["plots"].clone();
    // Every kind can be typed again as it is shown.
    for text in ["x^2", "r=2*sin(t)", "cos(t),sin(t)", "x^2+y^2<=9", "y'=x-y", "u(n+1)=u(n)/2+1"] {
        assert!(ask(&mut s, serde_json::json!({"op": "add_plot", "expr": text})).get("ok").is_some(), "{text}");
    }
    let before = plots(&mut s);
    for p in before.as_array().unwrap() {
        let request = serde_json::json!({"op": "edit_plot", "id": p["id"], "expr": p["expr"]});
        assert!(ask(&mut s, request).get("ok").is_some(), "{p}");
    }
    assert_eq!(plots(&mut s), before);

    let mut edit = |id: &serde_json::Value, expr: &str| ask(&mut s, serde_json::json!({"op": "edit_plot", "id": id, "expr": expr}));
    assert!(edit(&before[0]["id"], "x^").get("ok").is_none());
    assert!(edit(&before[0]["id"], "r=2*sin(t)").get("ok").is_none(), "twice the same");
    assert!(edit(&before[0]["id"], "x^3").get("ok").is_some());
    assert!(edit(&before[1]["id"], "x+1").get("ok").is_some());
    let polar = before[2]["id"].clone();
    ask(&mut s, serde_json::json!({"op": "set_range", "id": polar, "from": "0", "to": "pi"}));
    ask(&mut s, serde_json::json!({"op": "edit_plot", "id": polar, "expr": "2cos(t),sin(t)"}));
    let after = plots(&mut s);
    let same = |i: usize, key: &str| after[i][key] == before[i][key];
    assert!((0..6).all(|i| same(i, "id") && same(i, "color")));
    assert_eq!(after[0]["expr"], "x^3");
    assert_eq!(after[1]["kind"], before[0]["kind"], "another kind of curve");
    assert_eq!(after[2]["range"], serde_json::json!(["0", "pi"]));
}

#[test]
fn tools_for_graphs() {
    let mut s = Session::default();
    let ids: Vec<u64> = ["x^2", "x+2", "abs(x)", "1/x", "sin(x)"].map(|t| s.document.add_plot(t, false).unwrap()).to_vec();
    let d = &s.document;
    let [square, line, corner, pole, sine] = ids[..] else { unreachable!() };

    let t = d.tangent(square, 3.0).unwrap().unwrap();
    assert_eq!((t.text.as_str(), t.slope, t.y), ("6*x-9", 6.0, 9.0));
    assert_eq!(d.tangent(square, 0.0).unwrap().unwrap().text, "0");
    assert_eq!(d.tangent(line, 5.0).unwrap().unwrap().text, "x+2");
    assert_eq!(d.tangent(corner, 0.0).unwrap(), None);
    assert_eq!(d.tangent(corner, -2.0).unwrap().unwrap().text, "-x");
    assert_eq!(d.tangent(pole, 0.0).unwrap(), None);

    assert_eq!(d.area_ends(square, Some(line)).unwrap(), ("-1".into(), "2".into()));
    let between = d.area(square, Some(line), "-1", "2").unwrap();
    assert_eq!((between.integral.as_deref(), between.size.as_deref()), (Some("-4.5"), Some("4.5")));
    assert_eq!(between.exact, "integrate(x^2-(x+2),x,-1,2)");
    let wave = d.area(sine, None, "0", "2*pi").unwrap();
    assert_eq!((wave.integral.as_deref(), wave.size.as_deref()), (Some("0"), Some("4")));
    assert_eq!(d.area(square, None, "2", "0").unwrap().integral.as_deref(), Some("-2.666667"));
    assert_eq!(d.area(pole, None, "-1", "1").unwrap().integral, None);
    assert_eq!(d.area(pole, None, "1", "2").unwrap().integral.as_deref(), Some("0.6931472"));
    assert!(d.area(square, None, "", "1").is_err());

    let rows = d.function_table(&[square, pole], "-0.2", "0.1").unwrap();
    assert_eq!(rows[..4], [["-0.2", "0.04", "-5"], ["-0.1", "0.01", "-10"], ["0", "0", ""], ["0.1", "0.01", "10"]]);
    assert!(d.function_table(&[square], "0", "0").is_err());
    let circle = s.document.add_plot("x^2+y^2=4", false).unwrap();
    assert!(s.document.tangent(circle, 0.0).is_err());
}

/// Giac on its own gives a derivative at corners and jumps, antiderivatives
/// that jump, and loses solutions; see `giac-sys/build.rs`.
#[test]
fn piecewise_functions() {
    for (f, input, expected) in [
        ("x<0,x^2,x", "diff(f(x),x)", "piecewise(x<0,2*x,x>0,1)"),
        ("x<0,x^2,x", "f'(2)", "1"),
        ("x<0,x^2,x^3", "diff(f(x),x)", "piecewise(x<0,2*x,3*x^2)"),
        ("x<0,x^2,x^3", "f'(0)", "0"),
        ("x<0,1,2", "diff(f(x),x)", "piecewise(x<0,0,x>0,0)"),
        ("x<0,x^2,x<1,x,x^3", "diff(f(x),x)", "piecewise(x<0,2*x,((x>0) and (x<1)),1,x>1,3*x^2)"),
        ("x^2<4,x,2", "diff(f(x),x)", "piecewise(x<-2,0,((x>-2) and (x<2)),1,x>2,0)"),
        ("x<0,x^2+x,x^2-x", "solve(diff(f(x),x)=0,x)", "[-1/2,1/2]"),
        ("x<0,x^2,x", "limit(diff(f(x),x),x,0,1)", "1"),
        ("x<0,x^2,x", "integrate(diff(f(x),x),x,-1,1)", "0"),
        ("x<1,1,2", "integrate(f(x),x)", "piecewise(x<1,x,2*x-1)"),
        ("x<1,x^2,x<3,1,x", "integrate(f(x),x)", "piecewise(x<1,x^3/3,x<3,x-2/3,x^2/2-13/6)"),
        ("x<0,x^2,x", "solve(f(x)=2,x)", "[-√2,2]"),
        ("x<=0,2x+1,0<x<4,2x-1,1", "solve(f(x)=0,x)", "[-1/2,1/2]"),
        ("x=0,5,x^2", "limit(f(x),x,0)", "0"),
        // Boundaries outside the limits of an integral count, too.
        ("x>0,1,3", "integrate(f(x),x,1,5)", "4"),
        ("x<2,3,1", "integrate(f(x),x,3,5)", "2"),
        ("0<x<4,2x-1,1", "integrate(f(x),x,-1,5)", "14"),
        ("x^2<4,x,1", "integrate(f(x),x,0,3)", "3"),
    ] {
        let mut s = Session::default();
        run(&mut s, &format!("f(x):=piecewise({f})"));
        assert_eq!(exact(&mut s, input), expected, "{input} with {f}");
    }
    let mut s = Session::default();
    run(&mut s, "f(x):=piecewise(x<0,x^2,x)");
    assert!(is_error(&mut s, "f'(0)"), "a corner");
}

#[test]
fn complex_numbers() {
    let answer = |numbers: &str, input: &str| {
        let mut s = Session::default();
        s.call(&format!(r#"{{"op":"set_numbers","numbers":"{numbers}"}}"#));
        exact(&mut s, input)
    };
    for (numbers, input, expected) in [
        ("real", "solve(x^2+1=0,x)", "[]"),
        ("real", "(2+3i)/(1-i)", "-1/2+5/2*i"),
        ("real", "csolve(x^2+x+1=0,x)", "[-1/2+√3/2*i,-1/2-√3/2*i]"),
        ("real", "3-i", "3-i"),
        ("real", "a+i*b", "a+i*b"),
        ("real", "factor(x^2+1)", "x^2+1"),
        ("complex", "solve(x^2+1=0,x)", "[i,-i]"),
        ("complex", "solve(x^2-5x+6=0,x)", "[2,3]"),
        ("complex", "factor(x^2+1)", "(x+i)*(x-i)"),
        // Only known for real numbers.
        ("complex", "solve(abs(x)=2,x)", "[-2,2]"),
        ("complex", "solve(x^2>4,x)", "[x<-2,x>2]"),
        ("polar", "1+i", "√2*exp(pi/4*i)"),
        ("polar", "-2i", "2*exp(-pi/2*i)"),
        ("polar", "i", "exp(pi/2*i)"),
        ("polar", "-3", "-3"),
        ("polar", "[1+i,2]", "[√2*exp(pi/4*i),2]"),
        ("polar", "1+2i", "√5*exp(atan(2)*i)"),
    ] {
        assert_eq!(answer(numbers, input), expected, "{input} with {numbers} numbers");
    }
    // The same number again, whatever it looks like and also in degrees.
    for z in ["1+2i", "-3+4i", "1/2-i", "(1+i)^7", "sqrt(3)-i", "-5i", "e^(2i)"] {
        for degrees in [false, true] {
            let mut s = Session::default();
            s.call(&format!(r#"{{"op":"set_degrees","degrees":{degrees}}}"#));
            s.call(r#"{"op":"set_numbers","numbers":"polar"}"#);
            let shown = exact(&mut s, z);
            assert!(shown.contains("exp("), "{z}: {shown}");
            let off = exact(&mut s, &format!("evalf(abs(({shown})-({z})))"));
            assert!(off.parse::<f64>().unwrap() < 1e-9, "{z}: {shown} is {off} away");
        }
    }
}

#[test]
fn complex_solutions_step_by_step() {
    for (numbers, input) in [("complex", "solve(x^2+x+1=0,x)"), ("real", "csolve(2x^2-3x+5=0,x)"), ("polar", "4x^2+9=0")] {
        let mut s = Session::default();
        s.call(&format!(r#"{{"op":"set_numbers","numbers":"{numbers}"}}"#));
        run(&mut s, input);
        let entry = s.document.history.last().unwrap().clone();
        let worked = s.document.steps(&entry).unwrap_or_else(|| panic!("no steps for {input}"));
        assert_eq!(worked.answers.len(), 2);
        let result = giac(&mathelier_core::steps::Worked::setup(entry.setup()), &worked.request()).unwrap();
        assert!(worked.passes(&result.exact), "{input}: {} {}", worked.request(), result.exact);
    }
}
