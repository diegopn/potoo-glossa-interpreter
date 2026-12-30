use potoo_glossa_interpreter::{
    DebugAction, DebugEvent, Debugger, Host, RunError, Value, check, execute_debug, parse, run,
};
use std::io;

#[derive(Default)]
struct Effects {
    reads: usize,
    writes: Vec<Vec<Value>>,
    steps: usize,
}

impl Host for Effects {
    fn read_values(&mut self, _: usize) -> io::Result<Vec<String>> {
        self.reads += 1;
        Ok(vec!["1".into()])
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        self.writes.push(values.to_vec());
        Ok(())
    }
}

impl Debugger for Effects {
    fn before_statement(&mut self, _: &DebugEvent) -> DebugAction {
        self.steps += 1;
        DebugAction::Step
    }
}

#[test]
fn invalid_names_and_types_are_reported_before_any_effect() {
    for body in [
        "ΑΝ ΨΕΥΔΗΣ ΤΟΤΕ\nΓΡΑΨΕ unknown\nΤΕΛΟΣ_ΑΝ",
        "ΚΑΛΕΣΕ Missing",
        "x <- 'text'",
        "ΔΙΑΒΑΣΕ missing",
        "ΓΡΑΨΕ ΑΛΗΘΗΣ Ή (1 + 'text' = 2)",
        "ΓΡΑΨΕ a[1.5]",
        "ΓΡΑΨΕ a[1, 2]",
        "ΚΑΛΕΣΕ P('text')",
        "ΚΑΛΕΣΕ P()",
        "ΓΡΑΨΕ P(1)",
        "ΚΑΛΕΣΕ P(a)",
        "ΓΡΑΨΕ Τ_Ρ('text')",
        "ΓΡΑΨΕ ΗΜ(1, 2)",
    ] {
        let source = format!(
            "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, a[2]\nΑΡΧΗ\nΓΡΑΨΕ 1\nΔΙΑΒΑΣΕ x\n{body}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ P(y)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: y\nΑΡΧΗ\ny <- 2\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"
        );
        let program = parse(&source).expect("syntax should be valid");
        let mut normal = Effects::default();
        let RunError::Runtime(error) = run(&source, &mut normal).expect_err(body) else {
            panic!("expected semantic error for {body}");
        };
        assert!(error.span.line >= 7, "{body}: {error}");
        assert_eq!(normal.reads, 0, "{body}");
        assert!(normal.writes.is_empty(), "{body}");

        let mut host = Effects::default();
        let mut debugger = Effects::default();
        assert!(execute_debug(&program, &mut host, &mut debugger).is_err());
        assert_eq!(debugger.steps, 0, "{body}");
        assert_eq!(host.reads, 0, "{body}");
        assert!(host.writes.is_empty(), "{body}");
    }
}

#[test]
fn unused_routines_are_checked_in_their_own_scope() {
    for routine in [
        "ΔΙΑΔΙΚΑΣΙΑ P\nΑΡΧΗ\nΓΡΑΨΕ global\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ",
        "ΔΙΑΔΙΚΑΣΙΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, x\nΑΡΧΗ\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ",
        "ΣΥΝΑΡΤΗΣΗ F: ΑΚΕΡΑΙΑ\nΑΡΧΗ\nF <- ΨΕΥΔΗΣ\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ",
    ] {
        let source = format!(
            "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: global\nΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\n{routine}"
        );
        let mut host = Effects::default();
        assert!(run(&source, &mut host).is_err(), "{routine}");
        assert!(host.writes.is_empty(), "{routine}");
    }
}

#[test]
fn valid_scopes_arrays_calls_and_dynamic_powers_remain_supported() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ Test
ΣΤΑΘΕΡΕΣ
K = 2
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: x, a[K], n
ΠΡΑΓΜΑΤΙΚΕΣ: r
ΑΡΧΗ
n <- 2
x <- 2 ^ n
n <- -1
r <- 2 ^ n
a[1] <- x
ΚΑΛΕΣΕ P(a)
ΓΡΑΨΕ F(a), r
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
ΔΙΑΔΙΚΑΣΙΑ P(v)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: v[2]
ΑΡΧΗ
v[1] <- v[1] + 1
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ
ΣΥΝΑΡΤΗΣΗ F(v): ΑΚΕΡΑΙΑ
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: v[2]
ΑΡΧΗ
F <- v[1]
ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ
"#;
    let mut host = Effects::default();
    run(source, &mut host).unwrap();
    assert_eq!(host.writes, [vec![Value::Integer(5), Value::Real(0.5)]]);
}

#[test]
fn public_check_reports_the_same_error_as_execution_without_running() {
    let source =
        "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ 1\nΑΝ ΨΕΥΔΗΣ ΤΟΤΕ\nΓΡΑΨΕ missing\nΤΕΛΟΣ_ΑΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let program = parse(source).unwrap();
    let checked = check(&program).unwrap_err();
    let mut host = Effects::default();
    let RunError::Runtime(executed) = run(source, &mut host).unwrap_err() else {
        panic!("expected semantic diagnostic");
    };
    assert_eq!(checked.span, executed.span);
    assert_eq!(checked.message, executed.message);
    assert!(host.writes.is_empty());
    assert_eq!(host.reads, 0);
}

#[test]
fn public_check_does_not_evaluate_expressions_or_allocate_declared_arrays() {
    let source =
        "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[1000001], x\nΑΡΧΗ\nx <- 1 DIV 0\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let program = parse(source).unwrap();
    check(&program).unwrap();
}

#[test]
fn constants_declared_in_main_are_not_visible_in_routines() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 2\nΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F: ΑΚΕΡΑΙΑ\nΑΡΧΗ\nF <- N\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
    let program = parse(source).unwrap();
    let error = check(&program).expect_err("main constants are local to the main program");
    assert!(
        error.message.contains("unknown variable or constant N"),
        "{error}"
    );
    assert_eq!(error.span.line, 9);
}
