use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn closed_stdin_is_an_error_but_an_empty_line_is_valid() {
    let path = std::env::temp_dir().join(format!("glossa-stdin-{}.glossa", std::process::id()));
    std::fs::write(
        &path,
        "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΧΑΡΑΚΤΗΡΕΣ: x\nΑΡΧΗ\nΔΙΑΒΑΣΕ x\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
    )
    .unwrap();
    let run = |input: &[u8]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_potoo-glossa"))
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    };
    let eof = run(b"");
    assert!(!eof.status.success());
    let empty = run(b"\n");
    assert!(
        empty.status.success(),
        "{}",
        String::from_utf8_lossy(&empty.stderr)
    );
    std::fs::remove_file(path).unwrap();
}

#[test]
fn quoted_multiple_console_fields_preserve_spaces() {
    let path = std::env::temp_dir().join(format!("glossa-quoted-{}.glossa", std::process::id()));
    std::fs::write(
        &path,
        "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΧΑΡΑΚΤΗΡΕΣ: x, y\nΑΡΧΗ\nΔΙΑΒΑΣΕ x, y\nΓΡΑΨΕ x, y\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
    )
    .unwrap();
    let run = |input: &[u8]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_potoo-glossa"))
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    };
    let valid = run(b"\"New York\" Paris\n");
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stderr)
    );
    assert_eq!(valid.stdout, b"New York Paris\n");
    let escaped = run(b"\"New \"\"York\"\"\" Paris\n");
    assert!(escaped.status.success());
    assert_eq!(escaped.stdout, b"New \"York\" Paris\n");
    assert!(!run(b"\"New York\n").status.success());
    assert!(!run(b"Paris\n").status.success());
    std::fs::remove_file(path).unwrap();
}
