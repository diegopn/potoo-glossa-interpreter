use potoo_glossa_interpreter::{Span, editor_spelling};

#[test]
fn spelling_preserves_unicode_and_rejects_partial_identifiers() {
    let source = "! σχόλιο\n  Γεωμετρία2 <- 1\n  α\u{301}β <- 2";
    assert_eq!(
        editor_spelling(source, Span { line: 2, column: 3 }),
        Some("Γεωμετρία2")
    );
    assert_eq!(editor_spelling(source, Span { line: 2, column: 4 }), None);
    assert_eq!(
        editor_spelling(source, Span { line: 3, column: 3 }),
        Some("α\u{301}β")
    );
    assert_eq!(editor_spelling(source, Span { line: 0, column: 1 }), None);
    assert_eq!(editor_spelling(source, Span { line: 2, column: 0 }), None);
}
