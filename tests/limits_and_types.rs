use potoo_glossa_interpreter::{Host, RunError, Value, parse, run};
use std::io;

#[derive(Default)]
struct OutputHost(Vec<Vec<Value>>);
impl Host for OutputHost {
    fn read_values(&mut self, _: usize) -> io::Result<Vec<String>> {
        Err(io::ErrorKind::UnexpectedEof.into())
    }
    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        self.0.push(values.to_vec());
        Ok(())
    }
}

#[test]
fn long_expressions_return_diagnostics_without_aborting() {
    const CHILD: &str = "GLOSSA_DEPTH_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "long_expressions_return_diagnostics_without_aborting",
            ])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success(), "parsing terminated the host");
        return;
    }
    std::thread::Builder::new()
        .stack_size(if cfg!(target_os = "linux") {
            256 * 1024
        } else {
            1024 * 1024
        })
        .spawn(|| {
            for expression in [
                vec!["1"; 5_000].join("+"),
                format!("{}1{}", "(".repeat(20_000), ")".repeat(20_000)),
                format!("{}1", "-".repeat(10_000)),
            ] {
                let source =
                    format!("ΠΡΟΓΡΑΜΜΑ Test\nΑΡΧΗ\nΓΡΑΨΕ {expression}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
                let error = parse(&source).unwrap_err();
                assert!(error[0].message.contains("limit"));
            }
            for (expression, expected) in [
                (vec!["1"; 48].join("+"), Value::Integer(48)),
                (
                    format!("{}1{}", "Α_Μ(".repeat(15), ")".repeat(15)),
                    Value::Integer(1),
                ),
                (format!("{}1", "-".repeat(15)), Value::Integer(-1)),
                (
                    format!("{}1{}", "(".repeat(15), ")".repeat(15)),
                    Value::Integer(1),
                ),
            ] {
                let source = format!(
                    "ΠΡΟΓΡΑΜΜΑ Test\nΑΡΧΗ\n{}ΓΡΑΨΕ {expression}\n{}ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                    "ΑΝ ΑΛΗΘΗΣ ΤΟΤΕ\n".repeat(15),
                    "ΤΕΛΟΣ_ΑΝ\n".repeat(15),
                );
                let mut host = OutputHost::default();
                run(&source, &mut host).unwrap();
                assert_eq!(host.0, [vec![expected]]);
            }
            for expression in [
                vec!["1"; 49].join("+"),
                format!("{}1{}", "Α_Μ(".repeat(16), ")".repeat(16)),
                format!("{}1", "-".repeat(16)),
                format!("{}1{}", "(".repeat(16), ")".repeat(16)),
            ] {
                let source =
                    format!("ΠΡΟΓΡΑΜΜΑ Test\nΑΡΧΗ\nΓΡΑΨΕ {expression}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
                assert!(parse(&source).unwrap_err()[0].message.contains("limit"));
            }
            let blocks = format!(
                "ΠΡΟΓΡΑΜΜΑ Test\nΑΡΧΗ\n{}{}ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "ΑΝ ΑΛΗΘΗΣ ΤΟΤΕ\n".repeat(100),
                "ΤΕΛΟΣ_ΑΝ\n".repeat(100)
            );
            let error = parse(&blocks).unwrap_err();
            assert!(error[0].message.contains("block nesting"));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn mixed_numeric_comparison_and_minimum_literal_are_exact() {
    let source = "ΠΡΟΓΡΑΜΜΑ Test\nΣΤΑΘΕΡΕΣ\nMin = -9223372036854775808\nΑΡΧΗ\nΓΡΑΨΕ Min\nΓΡΑΨΕ -9223372036854775808\nΓΡΑΨΕ 9007199254740993 > 9007199254740992.0\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let mut host = OutputHost::default();
    run(source, &mut host).unwrap();
    assert_eq!(
        host.0,
        [
            vec![Value::Integer(i64::MIN)],
            vec![Value::Integer(i64::MIN)],
            vec![Value::Logical(true)],
        ]
    );
    for literal in ["9223372036854775808", "-9223372036854775809"] {
        let source = format!("ΠΡΟΓΡΑΜΜΑ Test\nΑΡΧΗ\nΓΡΑΨΕ {literal}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
        assert!(parse(&source).is_err());
    }
}

#[test]
fn logical_short_circuit_checks_types_without_evaluating_the_right_side() {
    for expression in ["ΑΛΗΘΗΣ Ή 1", "ΨΕΥΔΗΣ ΚΑΙ 1"] {
        let source = format!("ΠΡΟΓΡΑΜΜΑ Test\nΑΡΧΗ\nΓΡΑΨΕ {expression}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ");
        assert!(matches!(
            run(&source, &mut OutputHost::default()),
            Err(RunError::Runtime(_))
        ));
    }
    let source = "ΠΡΟΓΡΑΜΜΑ Test\nΑΡΧΗ\nΓΡΑΨΕ ΑΛΗΘΗΣ Ή (1 DIV 0 = 0)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let mut host = OutputHost::default();
    run(source, &mut host).unwrap();
    assert_eq!(host.0, [vec![Value::Logical(true)]]);
}

#[test]
fn total_cell_limit_applies_before_allocating_the_next_array() {
    let source =
        "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[600000], b[600000]\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let error = run(source, &mut OutputHost::default()).unwrap_err();
    assert!(error.to_string().contains("one-million-cell limit"));
}

#[test]
fn array_argument_snapshots_count_toward_the_cell_limit() {
    let source = "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[400000]\nΑΡΧΗ\nΚΑΛΕΣΕ P(a, a)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ P(x, y)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x[400000], y[400000]\nΑΡΧΗ\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ";
    let error = run(source, &mut OutputHost::default()).unwrap_err();
    assert!(error.to_string().contains("one-million-cell limit"));
}

#[test]
fn identifier_diagnostics_point_at_the_invalid_token() {
    let error = parse("ΠΡΟΓΡΑΜΜΑ 123\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ").unwrap_err();
    assert_eq!(error[0].span.line, 1);
    assert_eq!(error[0].span.column, 11);
    let invalid = "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: Кириллица\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    assert!(parse(invalid).is_err());
    let valid = "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: άλφα2, value_1\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    parse(valid).unwrap();
}

#[test]
fn readme_example_uses_the_supported_string_delimiter() {
    let readme = include_str!("../README.md");
    let source = readme
        .split_once("let source = r#\"")
        .unwrap()
        .1
        .split_once("\"#;")
        .unwrap()
        .0;
    run(source, &mut OutputHost::default()).unwrap();
}
