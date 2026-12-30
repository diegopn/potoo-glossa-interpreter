use potoo_glossa_interpreter::{
    DebugAction, DebugEvent, Debugger, Host, Value, execute, execute_debug, parse,
};
use std::io;

#[derive(Default)]
struct Effects {
    reads: usize,
    writes: Vec<Vec<Value>>,
    calls: Vec<i64>,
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
    fn before_statement(&mut self, event: &DebugEvent) -> DebugAction {
        if event.frame_name == "F" {
            let parameter = event
                .variables
                .iter()
                .find(|variable| variable.name == "N")
                .unwrap();
            let Some(Value::Integer(value)) = parameter.values[0] else {
                panic!("expected integer parameter")
            };
            self.calls.push(value);
        }
        DebugAction::Step
    }
}

#[test]
fn function_input_and_output_are_rejected_before_execution() {
    for statement in ["ΔΙΑΒΑΣΕ x", "ΓΡΑΨΕ x"] {
        let source = format!(
            "ΠΡΟΓΡΑΜΜΑ Test\nΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F: ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΑΝ ΨΕΥΔΗΣ ΤΟΤΕ\n{statement}\nΤΕΛΟΣ_ΑΝ\nF <- 1\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ"
        );
        let program = parse(&source).unwrap();
        let mut host = Effects::default();
        assert!(execute(&program, &mut host).is_err(), "{statement}");
        assert_eq!(host.reads, 0);
        assert!(host.writes.is_empty());
        let mut debugger = Effects::default();
        assert!(execute_debug(&program, &mut host, &mut debugger).is_err());
        assert!(host.writes.is_empty());
    }
}

#[test]
fn logical_operands_follow_short_circuit_in_normal_and_debug_execution() {
    let program = parse(
        "ΠΡΟΓΡΑΜΜΑ Test\nΑΡΧΗ\nΓΡΑΨΕ F(1) Ή F(2)\nΓΡΑΨΕ F(2) ΚΑΙ F(1)\nΓΡΑΨΕ F(2) Ή F(1)\nΓΡΑΨΕ F(1) ΚΑΙ F(2)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(n): ΛΟΓΙΚΗ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: n\nΑΡΧΗ\nF <- n = 1\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ"
    ).unwrap();
    let mut normal = Effects::default();
    execute(&program, &mut normal).unwrap();
    let mut host = Effects::default();
    let mut debugger = Effects::default();
    execute_debug(&program, &mut host, &mut debugger).unwrap();
    assert_eq!(host.writes, normal.writes);
    assert_eq!(
        host.writes,
        [true, false, true, false].map(|value| vec![Value::Logical(value)])
    );
    assert_eq!(debugger.calls, [1, 2, 2, 1, 1, 2]);
}
