use potoo_glossa_interpreter::{parse, parse_for_editor};
#[test]
fn independent_lexical_errors_do_not_hide_later_statements() {
    let source = format!(
        "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\n{}ΓΡΑΨΕ 42\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
        "ΓΡΑΨΕ 'unterminated\n".repeat(256)
    );
    assert!(parse(&source).is_err());
    let program = parse_for_editor(&source).expect("recover later lines");
    assert!(program.editor_line(&source, 259).is_some());
}
