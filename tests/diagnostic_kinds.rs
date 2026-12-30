use potoo_glossa_interpreter::{DiagnosticKind, parse};

#[test]
fn reports_native_lexical_and_syntax_kinds() {
    let lexical = parse("ΠΡΟΓΡΑΜΜΑ P\n@").unwrap_err();
    assert_eq!(lexical[0].kind, DiagnosticKind::Lexical);
    let syntax = parse("ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\n").unwrap_err();
    assert_eq!(syntax[0].kind, DiagnosticKind::Syntax);
}
