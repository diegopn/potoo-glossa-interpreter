use potoo_glossa_interpreter::{
    DebugAction, DebugEvent, Debugger, Host, RunError, Value, check, execute_debug, parse,
};
use std::io;

#[derive(Default)]
struct Probe {
    steps: usize,
    effects: usize,
}
impl Host for Probe {
    fn read_values(&mut self, _: usize) -> io::Result<Vec<String>> {
        self.effects += 1;
        panic!("unexpected input")
    }
    fn write_values(&mut self, _: &[Value]) -> io::Result<()> {
        self.effects += 1;
        panic!("unexpected output")
    }
}
impl Debugger for Probe {
    fn before_statement(&mut self, _: &DebugEvent) -> DebugAction {
        self.steps += 1;
        DebugAction::Stop
    }
}
fn probe(source: &str) -> (Result<(), RunError>, Probe, Probe) {
    let p = parse(source).unwrap();
    let (mut host, mut debug) = (Probe::default(), Probe::default());
    let result = execute_debug(&p, &mut host, &mut debug);
    (result, host, debug)
}
#[test]
fn invalid_programs_fail_before_the_first_step() {
    for statement in [
        "ΓΡΑΨΕ missing",
        "x <- 'text'",
        "ΔΙΑΒΑΣΕ missing",
        "ΚΑΛΕΣΕ Missing",
        "ΑΝ ΨΕΥΔΗΣ ΤΟΤΕ\nΓΡΑΨΕ missing\nΤΕΛΟΣ_ΑΝ",
    ] {
        let s = format!(
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΓΡΑΨΕ 1\n{statement}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
        );
        let (result, host, debug) = probe(&s);
        let Err(RunError::Runtime(error)) = result else {
            panic!("expected semantic error for {statement}")
        };
        assert_ne!(error.message, "execution stopped");
        assert_eq!(debug.steps, 0);
        assert_eq!(host.effects, 0);
    }
}
#[test]
fn valid_programs_stop_before_effects_or_expression_evaluation() {
    for statement in [
        "ΓΡΑΨΕ 1",
        "ΔΙΑΒΑΣΕ x",
        "x <- 1 DIV 0",
        "ΟΣΟ ΑΛΗΘΗΣ ΕΠΑΝΑΛΑΒΕ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ",
    ] {
        let s =
            format!("ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\n{statement}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
        let (result, host, debug) = probe(&s);
        let Err(RunError::Runtime(error)) = result else {
            panic!("expected stop for {statement}")
        };
        assert_eq!(error.message, "execution stopped");
        assert_eq!(debug.steps, 1);
        assert_eq!(host.effects, 0);
    }
}
#[test]
fn empty_program_completes_without_a_debug_event() {
    let (result, host, debug) = probe("ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
    result.unwrap();
    assert_eq!(debug.steps, 0);
    assert_eq!(host.effects, 0);
}
#[test]
fn allocation_limit_precedes_debug_stop() {
    let (result, host, debug) =
        probe("ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[1000001]\nΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
    let Err(RunError::Runtime(error)) = result else {
        panic!("expected resource limit")
    };
    assert!(error.message.contains("one-million-cell"), "{error}");
    assert_eq!(debug.steps, 0);
    assert_eq!(host.effects, 0);
}

#[test]
fn semantic_check_and_execution_report_the_same_error_without_side_effects() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ 1\nΓΡΑΨΕ missing\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let program = parse(source).unwrap();
    let checked = check(&program).unwrap_err();
    let (result, host, debug) = probe(source);
    let Err(RunError::Runtime(executed)) = result else {
        panic!("expected semantic error")
    };
    assert_eq!(checked.span, executed.span);
    assert_eq!(checked.message, executed.message);
    assert_eq!(host.effects, 0);
    assert_eq!(debug.steps, 0);
}

#[test]
fn semantic_check_does_not_allocate_declared_arrays() {
    let program =
        parse("ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[1000001]\nΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")
            .unwrap();
    check(&program).unwrap();
}
