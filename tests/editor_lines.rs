use potoo_glossa_interpreter::{EditorLineKind as Kind, parse_for_editor};

#[test]
fn classifies_continuations_and_ignores_operators_inside_text() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 2\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a,\n& b[N]\nΑΡΧΗ\nΓΡΑΨΕ '<-'\na <- 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let program = parse_for_editor(source).unwrap();
    for (line, expected) in [
        (3, Kind::ConstantDeclaration),
        (5, Kind::VariableDeclaration),
        (6, Kind::VariableDeclaration),
        (8, Kind::Output),
        (9, Kind::Assignment),
    ] {
        assert_eq!(program.editor_line(source, line).unwrap().kind, expected);
    }
    let continued = program.editor_line(source, 6).unwrap();
    assert_eq!((continued.first_line, continued.last_line), (5, 6));
    assert!(program.editor_line(source, 100).is_none());
}

#[test]
fn distinguishes_function_results_and_incomplete_output() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ 'unfinished\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(x): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nf <- x\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
    let program = parse_for_editor(source).unwrap();
    assert_eq!(program.editor_line(source, 3).unwrap().kind, Kind::Output);
    let result = program.editor_line(source, 9).unwrap();
    assert_eq!(result.kind, Kind::Return);
    assert_eq!(result.name, "f");
}

#[test]
fn resolved_editor_analysis_preserves_scope_spelling_and_calls() {
    use potoo_glossa_interpreter::{EditorLineKind as K, Type, parse_for_editor};
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x,\n& a[N, 2]\nΑΡΧΗ\nΚΑΛΕΣΕ G(x, a[1, 2])\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(p): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: p\nΑΡΧΗ\nF <- p\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
    let program = parse_for_editor(source).unwrap();
    let declaration = program.editor_analysis(source, 6).unwrap();
    assert_eq!(declaration.kind, K::VariableDeclaration);
    assert_eq!(
        declaration
            .variables
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        ["x", "a"]
    );
    assert_eq!(declaration.variables[1].dimensions, [Some(3), Some(2)]);
    let routine = program.editor_analysis(source, 10).unwrap();
    assert_eq!(routine.name.as_deref(), Some("F"));
    assert_eq!(routine.return_type, Some(Type::Integer));
    assert_eq!(routine.parameters[0].name, "p");
    let call = program.editor_analysis(source, 8).unwrap().call.unwrap();
    assert_eq!(call.member, "G");
    assert_eq!(call.arguments, ["x", "a[1, 2]"]);
}

#[test]
fn logical_lines_keep_comments_continuations_and_document_edges() {
    let source = "ΓΡΑΨΕ 0\n  ΓΡΑΨΕ 'a!b', ! comentário\n  & x\nΓΡΑΨΕ 2\n";
    let first = potoo_glossa_interpreter::editor_statement(source, 2).unwrap();
    assert_eq!(
        potoo_glossa_interpreter::editor_statement(source, 3),
        Some(first.clone())
    );
    assert!(first.contains("'a!b'"));
    assert!(!first.contains("comentário"));
    assert!(first.ends_with(" x"));
    assert_eq!(
        potoo_glossa_interpreter::editor_statement(source, 4).as_deref(),
        Some("ΓΡΑΨΕ 2")
    );
    assert_eq!(
        potoo_glossa_interpreter::editor_statement(source, 5).as_deref(),
        Some("")
    );
    assert!(potoo_glossa_interpreter::editor_statement(source, 0).is_none());
    assert!(potoo_glossa_interpreter::editor_statement(source, 6).is_none());
}
