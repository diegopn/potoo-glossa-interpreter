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

#[test]
fn completion_preserves_spelling_across_lines_and_scopes() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, α, Βήτα\nΑΡΧΗ\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(p): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: p\nΑΡΧΗ\nF <- p\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
    let program = potoo_glossa_interpreter::parse_for_editor(source).unwrap();
    assert_eq!(
        program.editor_identifiers_at(source, 2),
        ["F", "N", "x", "α", "Βήτα"]
    );
}

#[test]
fn routine_analysis_keeps_parameter_order_and_source_spelling() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(q, p): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: P, Q\nΑΡΧΗ\nF <- p\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
    let program = potoo_glossa_interpreter::parse_for_editor(source).unwrap();
    let routine = program.editor_analysis(source, 4).unwrap();
    assert_eq!(routine.name.as_deref(), Some("F"));
    assert_eq!(
        routine
            .parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
            .collect::<Vec<_>>(),
        ["Q", "P"]
    );
}
