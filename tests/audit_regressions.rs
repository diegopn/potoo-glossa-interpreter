use std::io;

use potoo_glossa_interpreter::{Host, Value, run};

#[derive(Default)]
struct Capture {
    output: Vec<Vec<Value>>,
}

impl Host for Capture {
    fn read_values(&mut self, _: usize) -> io::Result<Vec<String>> {
        Err(io::Error::other("unexpected input"))
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        self.output.push(values.to_vec());
        Ok(())
    }
}

#[test]
fn counted_loops_accept_school_headers_and_update_the_visible_counter() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ P
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: i
ΠΡΑΓΜΑΤΙΚΕΣ: r
ΑΡΧΗ
ΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ 3
  ΓΡΑΨΕ i
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΓΡΑΨΕ i
ΓΙΑ r ΑΠΟ 10 ΜΕΧΡΙ 9 ΜΕ_ΒΗΜΑ -0.5
  ΓΡΑΨΕ r
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΓΡΑΨΕ r
ΓΙΑ i ΑΠΟ 4 ΜΕΧΡΙ 2
  ΓΡΑΨΕ 99
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΓΡΑΨΕ i
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ P
"#;
    let mut host = Capture::default();
    run(source, &mut host).unwrap();
    assert_eq!(
        host.output,
        vec![
            vec![Value::Integer(1)],
            vec![Value::Integer(2)],
            vec![Value::Integer(3)],
            vec![Value::Integer(4)],
            vec![Value::Real(10.0)],
            vec![Value::Real(9.5)],
            vec![Value::Real(9.0)],
            vec![Value::Real(8.5)],
            vec![Value::Integer(4)],
        ]
    );
    let wrong_name = source.replace("ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ P", "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ Q");
    assert!(
        run(&wrong_name, &mut Capture::default())
            .unwrap_err()
            .to_string()
            .contains("expected P")
    );
}

#[test]
fn procedure_outputs_can_be_uninitialized_and_are_checked_when_read() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ P
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: x, a[1]
ΑΡΧΗ
ΚΑΛΕΣΕ Set(x)
ΚΑΛΕΣΕ Set(a[1])
ΓΡΑΨΕ x, a[1]
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
ΔΙΑΔΙΚΑΣΙΑ Set(y)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: y
ΑΡΧΗ
y <- 42
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ
"#;
    let mut host = Capture::default();
    run(source, &mut host).unwrap();
    assert_eq!(
        host.output,
        vec![vec![Value::Integer(42), Value::Integer(42)]]
    );
    let read_first = source.replace("y <- 42", "y <- y + 1");
    assert!(
        run(&read_first, &mut Capture::default())
            .unwrap_err()
            .to_string()
            .contains("uninitialized")
    );
}

#[test]
fn main_constants_are_not_visible_in_subprograms() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ P
ΣΤΑΘΕΡΕΣ
K = 7
ΑΡΧΗ
ΚΑΛΕΣΕ Show
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
ΔΙΑΔΙΚΑΣΙΑ Show
ΑΡΧΗ
ΓΡΑΨΕ K
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ
"#;
    assert!(
        run(source, &mut Capture::default())
            .unwrap_err()
            .to_string()
            .contains("unknown")
    );
    let local = source.replace(
        "ΔΙΑΔΙΚΑΣΙΑ Show\nΑΡΧΗ\nΓΡΑΨΕ K",
        "ΔΙΑΔΙΚΑΣΙΑ Show\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: K\nΑΡΧΗ\nK <- 3\nΓΡΑΨΕ K",
    );
    let mut host = Capture::default();
    run(&local, &mut host).unwrap();
    assert_eq!(host.output, vec![vec![Value::Integer(3)]]);
    let local_constant = source.replace(
        "ΔΙΑΔΙΚΑΣΙΑ Show\nΑΡΧΗ",
        "ΔΙΑΔΙΚΑΣΙΑ Show\nΣΤΑΘΕΡΕΣ\nK = 9\nΑΡΧΗ",
    );
    let mut host = Capture::default();
    run(&local_constant, &mut host).unwrap();
    assert_eq!(host.output, vec![vec![Value::Integer(9)]]);
}

#[test]
fn selection_supports_relational_cases_and_default() {
    for (operator, expected) in [
        ("<", false),
        ("<=", true),
        (">", false),
        (">=", true),
        ("=", true),
        ("<>", false),
    ] {
        let source = format!(
            "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΕΠΙΛΕΞΕ 17.5\nΠΕΡΙΠΤΩΣΗ {operator} 17.5\nΓΡΑΨΕ 1\nΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ\nΓΡΑΨΕ 0\nΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
        );
        let mut host = Capture::default();
        run(&source, &mut host).unwrap();
        assert_eq!(host.output, vec![vec![Value::Integer(i64::from(expected))]]);
    }
}

#[test]
fn counted_loop_variables_cannot_be_modified_or_reused_in_the_body() {
    for body in [
        "i <- 99",
        "ΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ 2\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ",
        "ΚΑΛΕΣΕ Set(i)",
    ] {
        let source = format!(
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: i\nΑΡΧΗ\nΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ 2\n{body}\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ Set(x)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nx <- 3\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"
        );
        assert!(run(&source, &mut Capture::default()).is_err());
    }
}
