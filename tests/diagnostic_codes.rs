use potoo_glossa_interpreter::{DiagnosticCode as Code, Host, RunError, Value, check, parse, run};
use std::io;

struct Sink;
impl Host for Sink {
    fn read_values(&mut self, _: usize) -> io::Result<Vec<String>> {
        Err(io::ErrorKind::UnexpectedEof.into())
    }
    fn write_values(&mut self, _: &[Value]) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn parser_codes_describe_the_error_without_changing_messages() {
    for (source, code, message) in [
        (
            "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ (\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            Code::ExpectedExpression,
            "expected an expression",
        ),
        (
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΛΑΘΟΣ: x\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            Code::DeclarationType,
            "expected a declared data type or ΑΡΧΗ",
        ),
        (
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[0]\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            Code::ArrayDimensions,
            "array extents must be positive",
        ),
        (
            "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ 'abc",
            Code::UnterminatedLiteral,
            "unterminated character literal",
        ),
    ] {
        let diagnostics = parse(source).unwrap_err();
        assert_eq!(diagnostics[0].code, code, "{source}");
        assert_eq!(diagnostics[0].message, message);
    }
}

#[test]
fn checker_codes_are_independent_of_spelling() {
    for (body, code) in [
        ("ΓΡΑΨΕ missing", Code::UnknownVariable),
        ("x <- 'text'", Code::TypeMismatch),
        ("ΓΡΑΨΕ x[1]", Code::ArrayIndex),
        ("ΚΑΛΕΣΕ Missing()", Code::UnknownRoutine),
        ("ΚΑΛΕΣΕ Proc()", Code::Arguments),
    ] {
        let source = format!(
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\n{body}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ Proc(p)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: p\nΑΡΧΗ\np <- 1\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"
        );
        let program = parse(&source).unwrap();
        assert_eq!(check(&program).unwrap_err().code, code, "{body}");
    }
}

#[test]
fn runtime_codes_cover_value_dependent_errors() {
    for (source, code) in [
        (
            "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ 1 / 0\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            Code::Division,
        ),
        (
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            Code::Uninitialized,
        ),
        (
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[3]\nΑΡΧΗ\nΓΡΑΨΕ a[0]\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            Code::ArrayIndex,
        ),
    ] {
        match run(source, &mut Sink).unwrap_err() {
            RunError::Runtime(error) => assert_eq!(error.code, code, "{source}: {error}"),
            error => panic!("unexpected error {error}"),
        }
    }
}

#[test]
fn duplicate_constants_are_reported_after_many_declarations() {
    let declarations = (0..2_000)
        .map(|index| format!("Name{index} = {index}\n"))
        .collect::<String>();
    let source =
        format!("ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\n{declarations}NAME0 = 1\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
    let errors = parse(&source).unwrap_err();
    assert_eq!(errors[0].code, Code::DuplicateDeclaration);
    assert_eq!(errors[0].span.line, 2_003);
}
