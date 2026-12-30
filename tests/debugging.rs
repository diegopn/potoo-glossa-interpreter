use std::{collections::VecDeque, io};

use potoo_glossa_interpreter::{
    DebugAction, DebugEvent, Debugger, Host, RunError, Value, execute, execute_debug, parse,
};

#[derive(Default)]
struct MemoryHost {
    input: VecDeque<Vec<String>>,
    output: Vec<Vec<Value>>,
}

impl Host for MemoryHost {
    fn read_values(&mut self, _: usize) -> io::Result<Vec<String>> {
        self.input
            .pop_front()
            .ok_or_else(|| io::Error::other("missing input"))
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        self.output.push(values.to_vec());
        Ok(())
    }
}

#[derive(Default)]
struct Steps {
    events: Vec<DebugEvent>,
    breakpoint: Option<usize>,
    stop_after: Option<usize>,
    polls: usize,
    stop_poll: Option<usize>,
    stop_on_resume: bool,
}

impl Debugger for Steps {
    fn before_statement(&mut self, event: &DebugEvent) -> DebugAction {
        self.events.push(event.clone());
        if self.stop_after == Some(self.events.len()) {
            DebugAction::Stop
        } else if self.breakpoint.is_some() {
            DebugAction::Continue
        } else {
            DebugAction::Step
        }
    }

    fn should_stop(&mut self) -> bool {
        self.polls += 1;
        (self.stop_on_resume && !self.events.is_empty())
            || self.stop_poll.is_some_and(|limit| self.polls >= limit)
    }

    fn is_breakpoint(&mut self, line: usize) -> bool {
        self.breakpoint == Some(line)
    }
}

#[test]
fn stepping_preserves_scopes_calls_selection_loops_and_typed_input() {
    let source = r#"ΠΡΟΓΡΑΜΜΑ Δοκιμή
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: value, result, data[2]
ΠΡΑΓΜΑΤΙΚΕΣ: real
ΑΡΧΗ
ΔΙΑΒΑΣΕ value, real
data[1] <- value
data[2] <- 5
ΚΑΛΕΣΕ Increment(data)
result <- Double(data[1])
ΕΠΙΛΕΞΕ result
ΠΕΡΙΠΤΩΣΗ ΑΠΟ 1 ΜΕΧΡΙ 20
  ΓΡΑΨΕ result, data[1], real
ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ
  ΓΡΑΨΕ 0
ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
ΔΙΑΔΙΚΑΣΙΑ Increment(items)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: items[2], i
ΑΡΧΗ
ΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ 2 ΕΠΑΝΑΛΑΒΕ
  items[i] <- items[i] + 1
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ
ΣΥΝΑΡΤΗΣΗ Double(n): ΑΚΕΡΑΙΑ
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: n
ΑΡΧΗ
Double <- n * 2
ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ"#;
    let program = parse(source).unwrap();
    let mut normal = MemoryHost {
        input: [vec!["3".into(), "1,25".into()]].into(),
        ..Default::default()
    };
    let mut debug = MemoryHost {
        input: [vec!["3".into(), "1,25".into()]].into(),
        ..Default::default()
    };
    let mut steps = Steps::default();
    execute(&program, &mut normal).unwrap();
    execute_debug(&program, &mut debug, &mut steps).unwrap();
    assert_eq!(debug.output, normal.output);
    assert_eq!(
        debug.output,
        [vec![
            Value::Integer(8),
            Value::Integer(4),
            Value::Real(1.25)
        ]]
    );
    assert!(steps.events.iter().any(|event| {
        event.depth == 1
            && event.span.line == 23
            && event.callers.len() == 1
            && event.callers[0].name == "main"
            && event.callers[0]
                .variables
                .iter()
                .any(|v| v.name == "VALUE" && v.values == [Some(Value::Integer(3))])
            && event
                .variables
                .iter()
                .any(|v| v.name == "ITEMS" && v.dimensions == [2])
    }));
    assert!(
        !steps
            .events
            .last()
            .unwrap()
            .variables
            .iter()
            .any(|v| v.name == "I")
    );
    assert_eq!(
        steps
            .events
            .iter()
            .filter(|event| event.span.line == 22)
            .count(),
        2
    );
}

#[test]
fn continue_breakpoint_stop_and_poll_empty_loop() {
    let program =
        parse("ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nx <- 1\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")
            .unwrap();
    let mut host = MemoryHost::default();
    let mut steps = Steps {
        breakpoint: Some(6),
        stop_after: Some(2),
        ..Default::default()
    };
    let RunError::Runtime(error) = execute_debug(&program, &mut host, &mut steps).unwrap_err()
    else {
        panic!("expected runtime error")
    };
    assert_eq!(error.span.line, 6);
    assert_eq!(
        steps.events.iter().map(|e| e.span.line).collect::<Vec<_>>(),
        [5, 6]
    );
    assert!(host.output.is_empty());

    let program =
        parse("ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΟΣΟ ΑΛΗΘΗΣ ΕΠΑΝΑΛΑΒΕ\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")
            .unwrap();
    let mut steps = Steps {
        breakpoint: Some(99),
        stop_poll: Some(8),
        ..Default::default()
    };
    let RunError::Runtime(error) = execute_debug(&program, &mut host, &mut steps).unwrap_err()
    else {
        panic!("expected runtime error")
    };
    assert_eq!(error.span.line, 3);
    assert_eq!(error.message, "execution stopped");
}

#[test]
fn runtime_errors_match_normal_execution() {
    let program =
        parse("ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΔΙΑΒΑΣΕ x\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")
            .unwrap();
    let mut normal = MemoryHost {
        input: [vec!["invalid".into()]].into(),
        ..Default::default()
    };
    let mut debug = MemoryHost {
        input: [vec!["invalid".into()]].into(),
        ..Default::default()
    };
    let RunError::Runtime(expected) = execute(&program, &mut normal).unwrap_err() else {
        panic!("expected runtime error")
    };
    let RunError::Runtime(actual) =
        execute_debug(&program, &mut debug, &mut Steps::default()).unwrap_err()
    else {
        panic!("expected runtime error")
    };
    assert_eq!(actual.span, expected.span);
    assert_eq!(actual.message, expected.message);
}

#[test]
fn cancellation_during_a_debug_pause_prevents_the_pending_statement() {
    let program = parse("ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ").unwrap();
    let mut host = MemoryHost::default();
    let mut steps = Steps {
        stop_on_resume: true,
        ..Default::default()
    };
    let RunError::Runtime(error) = execute_debug(&program, &mut host, &mut steps).unwrap_err()
    else {
        panic!("expected runtime error")
    };
    assert_eq!(error.span.line, 3);
    assert!(host.output.is_empty());
}

#[test]
fn large_array_snapshots_are_bounded() {
    let program =
        parse("ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: data[100]\nΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")
            .unwrap();
    let mut steps = Steps::default();
    execute_debug(&program, &mut MemoryHost::default(), &mut steps).unwrap();
    let data = steps.events[0]
        .variables
        .iter()
        .find(|v| v.name == "DATA")
        .unwrap();
    assert_eq!(data.dimensions, [100]);
    assert_eq!(data.values.len(), 64);
}

#[test]
fn host_cancellation_stops_normal_execution() {
    struct StopHost;
    impl Host for StopHost {
        fn read_values(&mut self, _: usize) -> io::Result<Vec<String>> {
            unreachable!()
        }
        fn write_values(&mut self, _: &[Value]) -> io::Result<()> {
            panic!("output executed")
        }
        fn should_stop(&mut self) -> bool {
            true
        }
    }
    let program = parse("ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ").unwrap();
    let RunError::Runtime(error) = execute(&program, &mut StopHost).unwrap_err() else {
        panic!("expected runtime error")
    };
    assert_eq!(error.message, "execution stopped");
}
