use std::io;

use potoo_glossa_interpreter::{Host, Value, run};

#[derive(Default)]
struct Capture(Vec<Value>);

impl Host for Capture {
    fn read_values(&mut self, _: usize) -> io::Result<Vec<String>> {
        Err(io::ErrorKind::UnexpectedEof.into())
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        self.0.extend_from_slice(values);
        Ok(())
    }
}

fn program(expression: &str) -> String {
    format!("ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ {expression}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")
}

#[test]
fn integer_division_truncates_toward_zero() {
    for (dividend, divisor, quotient, remainder) in [
        (17, 5, 3, 2),
        (-17, 5, -3, -2),
        (17, -5, -3, 2),
        (-17, -5, 3, -2),
        (-15, 5, -3, 0),
        (0, -5, 0, 0),
    ] {
        let expression = format!("({dividend}) DIV ({divisor}), ({dividend}) MOD ({divisor})");
        let mut host = Capture::default();
        run(&program(&expression), &mut host).unwrap();
        assert_eq!(
            host.0,
            [Value::Integer(quotient), Value::Integer(remainder)]
        );
        assert_eq!(dividend, divisor * quotient + remainder);
    }
}

#[test]
fn integer_division_rejects_zero_and_overflow() {
    for (expression, message) in [
        ("1 DIV 0", "invalid integer division"),
        ("1 MOD 0", "invalid integer remainder"),
        (
            "(-9223372036854775808) DIV (-1)",
            "invalid integer division",
        ),
        (
            "(-9223372036854775808) MOD (-1)",
            "invalid integer remainder",
        ),
    ] {
        let error = run(&program(expression), &mut Capture::default()).unwrap_err();
        assert!(error.to_string().contains(message), "{expression}: {error}");
    }
}
