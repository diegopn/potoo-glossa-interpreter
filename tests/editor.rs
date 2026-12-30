use potoo_glossa_interpreter::{SourceTokenKind, Type, parse, source_tokens, source_view};

#[test]
fn editor_scopes_follow_the_parser() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, a[N, 2]\nΑΡΧΗ\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(p): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: p\nΑΡΧΗ\nF <- p\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
    let program = parse(source).unwrap();
    let main = program.editor_scope(7);
    assert!(main.routine.is_none());
    assert_eq!(
        main.symbols
            .iter()
            .find(|s| s.name == "A")
            .unwrap()
            .dimensions,
        [Some(3), Some(2)]
    );
    let routine = program.editor_scope(13);
    assert_eq!(
        routine.routine.as_ref().unwrap().result,
        Some(Type::Integer)
    );
    assert_eq!(routine.routine.as_ref().unwrap().parameters, ["P"]);
    assert!(!routine.symbols.iter().any(|s| s.name == "X"));
    assert_eq!(program.editor_routines().len(), 1);
}

#[test]
fn source_views_and_tokens_follow_the_parser() {
    let source = "ΓΡΑΨΕ 'α!β''γ' ! κρυφό\n";
    let visible = source_view(source, true).unwrap();
    let masked = source_view(source, false).unwrap();
    assert!(visible.contains("'α!β''γ'"));
    assert!(!visible.contains("κρυφό"));
    assert!(!masked.contains('α'));
    assert_eq!(masked.chars().count(), source.chars().count());
    let tokens = source_tokens(source).unwrap();
    assert!(
        tokens
            .iter()
            .any(|t| matches!(&t.kind, SourceTokenKind::Text(s) if s == "α!β'γ"))
    );
    assert!(source_view("'incomplete", false).is_err());
}

#[test]
fn incomplete_statements_do_not_hide_later_routines() {
    use potoo_glossa_interpreter::parse_for_editor;
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΓΡΑΨΕ (\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ G(a)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[2], b\nΑΡΧΗ\nΓΡΑΨΕ 'unfinished\n";
    assert!(parse(source).is_err());
    let editor = parse_for_editor(source).expect("recover usable source");
    assert!(editor.editor_scope(5).symbols.iter().any(|s| s.name == "X"));
    let scope = editor.editor_scope(12);
    assert_eq!(scope.routine.as_ref().unwrap().name, "G");
    assert!(
        scope
            .symbols
            .iter()
            .any(|s| s.name == "A" && s.dimensions == [Some(2)])
    );
    assert!(scope.symbols.iter().any(|s| s.name == "B"));
}

#[test]
fn incomplete_and_unknown_dimensions_preserve_other_declarations() {
    use potoo_glossa_interpreter::parse_for_editor;
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[N], b[UNKNOWN]\nΠΡΑΓΜΑΤΙΚΕΣ: r, partial[\nΑΡΧΗ\nΓΡΑΨΕ r\n";
    assert!(parse(source).is_err());
    let scope = parse_for_editor(source).unwrap().editor_scope(8);
    assert_eq!(
        scope
            .symbols
            .iter()
            .find(|s| s.name == "A")
            .unwrap()
            .dimensions,
        [Some(3)]
    );
    assert_eq!(
        scope
            .symbols
            .iter()
            .find(|s| s.name == "B")
            .unwrap()
            .dimensions,
        [None]
    );
    assert!(scope.symbols.iter().any(|s| s.name == "R"));
    assert_eq!(
        scope
            .symbols
            .iter()
            .find(|s| s.name == "PARTIAL")
            .unwrap()
            .dimensions,
        [None]
    );
}

#[test]
fn malformed_line_does_not_hide_following_declarations() {
    use potoo_glossa_interpreter::parse_for_editor;
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nBAD =\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[N]\nΑΡΧΗ\nΓΡΑΨΕ a[1]\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let scope = parse_for_editor(source).unwrap().editor_scope(8);
    assert!(scope.symbols.iter().any(|s| s.name == "N"));
    assert_eq!(
        scope
            .symbols
            .iter()
            .find(|s| s.name == "A")
            .unwrap()
            .dimensions,
        [Some(3)]
    );
}

#[test]
fn missing_begin_and_incomplete_headers_keep_available_symbols() {
    use potoo_glossa_interpreter::parse_for_editor;
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[N]\nΓΡΑΨΕ a[1]\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(x):\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nF <- x\n";
    let editor = parse_for_editor(source).unwrap();
    assert!(editor.editor_scope(6).symbols.iter().any(|s| s.name == "A"));
    let routine = editor.editor_scope(11);
    assert_eq!(routine.routine.as_ref().unwrap().name, "F");
    assert!(routine.routine.as_ref().unwrap().is_function);
    assert_eq!(routine.routine.as_ref().unwrap().result, None);
    assert!(routine.symbols.iter().any(|s| s.name == "X"));
}

#[test]
fn missing_terminators_preserve_following_subprograms() {
    use potoo_glossa_interpreter::parse_for_editor;
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΑΝ ΑΛΗΘΗΣ ΤΟΤΕ\nΓΡΑΨΕ 1\nΔΙΑΔΙΚΑΣΙΑ G(a\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a\nΑΡΧΗ\nΓΡΑΨΕ a";
    let editor = parse_for_editor(source).unwrap();
    let scope = editor.editor_scope(9);
    assert_eq!(scope.routine.as_ref().unwrap().name, "G");
    assert!(scope.symbols.iter().any(|s| s.name == "A"));
}
