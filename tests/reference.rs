use std::{collections::VecDeque, io};

use potoo_glossa_interpreter::{Host, RunError, Value, run};

#[derive(Default)]
struct MemoryHost {
    input: VecDeque<Vec<String>>,
    output: Vec<Vec<Value>>,
}

impl Host for MemoryHost {
    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
        let values = self.input.pop_front().unwrap_or_default();
        if values.len() != count {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("expected {count} values, received {}", values.len()),
            ));
        }
        Ok(values)
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        self.output.push(values.to_vec());
        Ok(())
    }
}

fn execute(source: &str, input: impl IntoIterator<Item = Vec<String>>) -> MemoryHost {
    let mut host = MemoryHost {
        input: input.into_iter().collect(),
        output: Vec::new(),
    };
    run(source, &mut host).expect("reference program should execute");
    host
}

#[test]
fn scalar_types_constants_greek_names_input_output_and_multidimensional_arrays() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ Παράδειγμα
ΣΤΑΘΕΡΕΣ
Μέγεθος = 2
Ενεργό = ΑΛΗΘΗΣ
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: πλήθος, πίνακας[Μέγεθος, 2]
ΠΡΑΓΜΑΤΙΚΕΣ: τιμή
ΧΑΡΑΚΤΗΡΕΣ: γράμμα
ΛΟΓΙΚΕΣ: κατάσταση
ΑΡΧΗ
ΔΙΑΒΑΣΕ πλήθος, τιμή, γράμμα, κατάσταση
πίνακας[1, 1] <- πλήθος
πίνακας[1, 2] <- 2
πίνακας[2, 1] <- 3
πίνακας[2, 2] <- 4
ΓΡΑΨΕ πίνακας[1, 1] + πίνακας[2, 2], τιμή, γράμμα, κατάσταση, Ενεργό
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    let host = execute(
        source,
        [vec!["5".into(), "1,25".into(), "Ω".into(), "ΨΕΥΔΗΣ".into()]],
    );

    assert_eq!(
        host.output,
        vec![vec![
            Value::Integer(9),
            Value::Real(1.25),
            Value::Character("Ω".into()),
            Value::Logical(false),
            Value::Logical(true),
        ]]
    );
}

#[test]
fn arithmetic_relational_logical_and_all_textbook_functions_execute() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ Εκφράσεις
ΜΕΤΑΒΛΗΤΕΣ
ΠΡΑΓΜΑΤΙΚΕΣ: a, b, c, d, e, f
ΑΚΕΡΑΙΕΣ: g, h, quotient, remainder
ΛΟΓΙΚΕΣ: logic
ΑΡΧΗ
a <- ΗΜ(0)
b <- ΣΥΝ(0)
c <- ΕΦ(0)
d <- Τ_Ρ(9)
e <- ΛΟΓ(Ε(1))
f <- Ε(0)
g <- Α_Μ(-3.8)
h <- Α_Τ(-4)
quotient <- 17 DIV 5
remainder <- 17 MOD 5
logic <- ΟΧΙ ΨΕΥΔΗΣ ΚΑΙ 2 < 3 Ή 4 = 5
ΓΡΑΨΕ a, b, c, d, e, f, g, h, quotient, remainder, logic
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    let host = execute(source, []);
    let values = &host.output[0];

    assert_eq!(values[0], Value::Real(0.0));
    assert_eq!(values[1], Value::Real(1.0));
    assert_eq!(values[2], Value::Real(0.0));
    assert_eq!(values[3], Value::Real(3.0));
    assert!((as_real(&values[4]) - 1.0).abs() < 1e-12);
    assert_eq!(values[5], Value::Real(1.0));
    assert_eq!(values[6], Value::Integer(-3));
    assert_eq!(values[7], Value::Integer(4));
    assert_eq!(values[8], Value::Integer(3));
    assert_eq!(values[9], Value::Integer(2));
    assert_eq!(values[10], Value::Logical(true));
}

#[test]
fn logical_operator_precedence_applies_not_then_and_then_or() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ ΛογικήΠροτεραιότητα
ΜΕΤΑΒΛΗΤΕΣ
ΛΟΓΙΚΕΣ: όχιΚαι, ήΚαι
ΑΡΧΗ
όχιΚαι <- ΟΧΙ ΑΛΗΘΗΣ ΚΑΙ ΨΕΥΔΗΣ
ήΚαι <- ΑΛΗΘΗΣ Ή ΑΛΗΘΗΣ ΚΑΙ ΨΕΥΔΗΣ
ΓΡΑΨΕ όχιΚαι, ήΚαι
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    let host = execute(source, []);

    assert_eq!(
        host.output,
        vec![vec![Value::Logical(false), Value::Logical(true)]]
    );
}

fn as_real(value: &Value) -> f64 {
    match value {
        Value::Real(value) => *value,
        Value::Integer(value) => *value as f64,
        other => panic!("expected numeric value, got {other:?}"),
    }
}

#[test]
fn selection_and_all_three_repetition_forms_follow_their_conditions() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ Ροή
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: i, total, selected
ΑΡΧΗ
i <- 0
total <- 0
ΟΣΟ i < 3 ΕΠΑΝΑΛΑΒΕ
  i <- i + 1
  total <- total + i
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ
  i <- i - 1
ΜΕΧΡΙΣ_ΟΤΟΥ i = 0
ΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ 5 ΜΕ_ΒΗΜΑ 2 ΕΠΑΝΑΛΑΒΕ
  total <- total + i
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΑΝ total = 15 ΤΟΤΕ
  selected <- 4
ΑΛΛΙΩΣ_ΑΝ total = 14 ΤΟΤΕ
  selected <- 3
ΑΛΛΙΩΣ
  selected <- 0
ΤΕΛΟΣ_ΑΝ
ΕΠΙΛΕΞΕ selected
ΠΕΡΙΠΤΩΣΗ 1, 2
  total <- 100
ΠΕΡΙΠΤΩΣΗ ΑΠΟ 3 ΜΕΧΡΙ 5
  total <- total + 20
ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ
  total <- -1
ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ
ΓΡΑΨΕ total, i, selected
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    let host = execute(source, []);

    assert_eq!(
        host.output,
        vec![vec![
            Value::Integer(35),
            Value::Integer(7),
            Value::Integer(4),
        ]]
    );
}

#[test]
fn procedures_functions_recursion_local_scope_and_array_parameters_work() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ Υποπρογράμματα
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: value, result, data[3]
ΑΡΧΗ
value <- 4
data[1] <- 1
data[2] <- 2
data[3] <- 3
ΚΑΛΕΣΕ Increment(value)
ΚΑΛΕΣΕ IncrementArray(data)
result <- Factorial(value)
ΓΡΑΨΕ value, result, data[1], data[2], data[3]
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ

ΔΙΑΔΙΚΑΣΙΑ Increment(number)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: number
ΑΡΧΗ
number <- number + 1
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ

ΔΙΑΔΙΚΑΣΙΑ IncrementArray(items)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: items[3], index
ΑΡΧΗ
ΓΙΑ index ΑΠΟ 1 ΜΕΧΡΙ 3 ΕΠΑΝΑΛΑΒΕ
  items[index] <- items[index] + 1
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ

ΣΥΝΑΡΤΗΣΗ Factorial(number): ΑΚΕΡΑΙΑ
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: number
ΑΡΧΗ
ΑΝ number <= 1 ΤΟΤΕ
  Factorial <- 1
ΑΛΛΙΩΣ
  Factorial <- number * Factorial(number - 1)
ΤΕΛΟΣ_ΑΝ
ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ
"#;
    let host = execute(source, []);

    assert_eq!(
        host.output,
        vec![vec![
            Value::Integer(5),
            Value::Integer(120),
            Value::Integer(2),
            Value::Integer(3),
            Value::Integer(4),
        ]]
    );
}

#[test]
fn continuation_comments_and_case_insensitive_keywords_are_accepted() {
    let source = r#"
! full-line comment
προγραμμα Συνέχεια
μεταβλητες
ακεραιες: result
αρχη
result <- 2 +
& 3 ! comment after continued expression
γραψε result
τελος_προγραμματος
"#;
    let host = execute(source, []);

    assert_eq!(host.output, vec![vec![Value::Integer(5)]]);
}

#[test]
fn exponent_precedence_mixed_numbers_comparisons_and_character_literals_work() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ Τελεστές
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: power, negative_power, integer_division, remainder
ΠΡΑΓΜΑΤΙΚΕΣ: fraction, square_root, absolute, mixed, decimal_point, decimal_comma
ΛΟΓΙΚΕΣ: less, less_equal, greater, greater_equal, equal, unequal, logic
ΧΑΡΑΚΤΗΡΕΣ: letter
ΑΡΧΗ
power <- 2 ^ 3 ^ 2
negative_power <- (-2) ^ 3
integer_division <- -17 DIV 5
remainder <- -17 MOD 5
fraction <- 5 / 2
square_root <- Τ_Ρ(81)
absolute <- Α_Τ(-3.2)
mixed <- 1 + 1.5
decimal_point <- 1.25
decimal_comma <- 1,25
less <- 2 < 3
less_equal <- 3 <= 3
greater <- 4 > 3
greater_equal <- 4 >= 4
equal <- 4 = 4
unequal <- 4 <> 5
logic <- ΟΧΙ ΨΕΥΔΗΣ ΚΑΙ (2 < 3 Ή 4 < 3)
letter <- 'Ω'
ΓΡΑΨΕ power, negative_power, integer_division, remainder, fraction, square_root, absolute, mixed, decimal_point, decimal_comma, less, less_equal, greater, greater_equal, equal, unequal, logic, letter
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    let host = execute(source, []);
    let values = &host.output[0];

    assert_eq!(values[0], Value::Integer(64));
    assert_eq!(values[1], Value::Integer(-8));
    assert_eq!(values[2], Value::Integer(-3));
    assert_eq!(values[3], Value::Integer(-2));
    assert_eq!(values[4], Value::Real(2.5));
    assert_eq!(values[5], Value::Real(9.0));
    assert_eq!(values[6], Value::Real(3.2));
    assert_eq!(values[7], Value::Real(2.5));
    assert_eq!(values[8], Value::Real(1.25));
    assert_eq!(values[9], Value::Real(1.25));
    assert_eq!(
        values[10..17],
        [
            Value::Logical(true),
            Value::Logical(true),
            Value::Logical(true),
            Value::Logical(true),
            Value::Logical(true),
            Value::Logical(true),
            Value::Logical(true),
        ]
    );
    assert_eq!(values[17], Value::Character("Ω".into()));
}

#[test]
fn descending_counted_loops_and_all_selection_alternative_forms_are_inclusive() {
    let source = r#"
ΠΡΟΓΡΑΜΜΑ Fluxo
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: i, sum, choice, result
ΑΡΧΗ
sum <- 0
ΓΙΑ i ΑΠΟ 5 ΜΕΧΡΙ 1 ΜΕ_ΒΗΜΑ -2 ΕΠΑΝΑΛΑΒΕ
  sum <- sum + i
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
choice <- 2
ΕΠΙΛΕΞΕ choice
ΠΕΡΙΠΤΩΣΗ 1, 2
  result <- 10
ΠΕΡΙΠΤΩΣΗ ΑΠΟ -4 ΜΕΧΡΙ -2
  result <- 20
ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ
  result <- -1
ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ
ΓΡΑΨΕ sum, i, result
choice <- -3
ΕΠΙΛΕΞΕ choice
ΠΕΡΙΠΤΩΣΗ 1..2
  result <- 10
ΠΕΡΙΠΤΩΣΗ -4..-2
  result <- 20
ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ
  result <- -1
ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ
ΓΡΑΨΕ result
choice <- 8
ΕΠΙΛΕΞΕ choice
ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ
  result <- -1
ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ
ΓΡΑΨΕ result
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    let host = execute(source, []);

    assert_eq!(
        host.output,
        vec![
            vec![Value::Integer(9), Value::Integer(-1), Value::Integer(10)],
            vec![Value::Integer(20)],
            vec![Value::Integer(-1)],
        ]
    );

    let zero_step = r#"
ΠΡΟΓΡΑΜΜΑ ΜηδενικόΒήμα
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: i
ΑΡΧΗ
ΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ 2 ΜΕ_ΒΗΜΑ 0 ΕΠΑΝΑΛΑΒΕ
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    let mut host = MemoryHost::default();
    assert!(matches!(
        run(zero_step, &mut host),
        Err(RunError::Runtime(_))
    ));
}

#[test]
fn array_bounds_type_errors_and_read_conversion_are_source_located_runtime_errors() {
    let invalid_index = r#"
ΠΡΟΓΡΑΜΜΑ Όρια
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: data[2]
ΑΡΧΗ
data[0] <- 1
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    let mut host = MemoryHost::default();
    assert!(matches!(
        run(invalid_index, &mut host),
        Err(RunError::Runtime(_))
    ));

    let invalid_assignment = r#"
ΠΡΟΓΡΑΜΜΑ Τύποι
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: number
ΑΡΧΗ
number <- 'x'
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    assert!(matches!(
        run(invalid_assignment, &mut host),
        Err(RunError::Runtime(_))
    ));

    let invalid_input = r#"
ΠΡΟΓΡΑΜΜΑ Είσοδος
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: number
ΑΡΧΗ
ΔΙΑΒΑΣΕ number
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
    let mut bad_input = MemoryHost {
        input: [vec!["δύο".into()]].into(),
        output: Vec::new(),
    };
    assert!(matches!(
        run(invalid_input, &mut bad_input),
        Err(RunError::Runtime(_))
    ));
}

#[test]
fn control_flow_errors_keep_their_message_and_source_line() {
    let cases = [
        (
            "ΠΡΟΓΡΑΜΜΑ ΛάθοςΑν\nΑΡΧΗ\nΑΝ 1 ΤΟΤΕ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΑΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            "condition must have logical type",
            3,
        ),
        (
            "ΠΡΟΓΡΑΜΜΑ ΛάθοςΕπιλογή\nΑΡΧΗ\nΕΠΙΛΕΞΕ 1\nΠΕΡΙΠΤΩΣΗ 'x'\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            "comparison requires values of compatible types",
            4,
        ),
        (
            "ΠΡΟΓΡΑΜΜΑ ΛάθοςΌσο\nΑΡΧΗ\nΟΣΟ 1 ΕΠΑΝΑΛΑΒΕ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            "condition must have logical type",
            3,
        ),
        (
            "ΠΡΟΓΡΑΜΜΑ ΛάθοςΜέχρι\nΑΡΧΗ\nΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ\nΓΡΑΨΕ 1\nΜΕΧΡΙΣ_ΟΤΟΥ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            "condition must have logical type",
            5,
        ),
        (
            "ΠΡΟΓΡΑΜΜΑ ΜηδενικόΒήμα\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: i\nΑΡΧΗ\nΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ 2 ΜΕ_ΒΗΜΑ 0 ΕΠΑΝΑΛΑΒΕ\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            "a counted-loop step cannot be zero",
            5,
        ),
    ];

    for (source, expected_message, expected_line) in cases {
        let mut host = MemoryHost::default();
        let error = run(source, &mut host).expect_err("invalid control flow should fail");
        let RunError::Runtime(error) = error else {
            panic!("expected a runtime diagnostic, got {error:?} for {source}");
        };
        assert_eq!(error.message, expected_message);
        assert_eq!(error.span.line, expected_line);
    }
}

#[test]
fn integer_part_preserves_large_integer_values() {
    let host = execute(
        "ΠΡΟΓΡΑΜΜΑ Δοκιμή\nΑΡΧΗ\nΓΡΑΨΕ Α_Μ(9007199254740993), Α_Μ(9223372036854775807)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
        [],
    );
    assert_eq!(
        host.output,
        vec![vec![
            Value::Integer(9007199254740993),
            Value::Integer(i64::MAX)
        ]]
    );
}
