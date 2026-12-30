use potoo_glossa_interpreter::editor_expression;

#[test]
fn reads_native_expressions_and_targets_with_original_spelling() {
    let source = "  ΓΡΑΨΕ 'Γεια! ΤΟΤΕ', άθροισμα ! σχόλιο\n  ΑΝ δείκτης > 0 ΤΟΤΕ\n  ΔΙΑΒΑΣΕ πίνακας[δείκτης], τιμή\n  τιμή <- τιμή + 1";
    for (line, text, target) in [
        (1, Some("'Γεια! ΤΟΤΕ', άθροισμα"), None),
        (2, Some("δείκτης > 0"), None),
        (3, None, Some("πίνακας[δείκτης], τιμή")),
        (4, Some("τιμή + 1"), Some("τιμή")),
    ] {
        let expression = editor_expression(source, line, 3).unwrap();
        assert_eq!(
            (expression.text.as_deref(), expression.target.as_deref()),
            (text, target)
        );
    }
}

#[test]
fn handles_loops_continuation_and_invalid_input() {
    assert_eq!(
        editor_expression("  ΟΣΟ x < 3 ΕΠΑΝΑΛΑΒΕ", 1, 3)
            .unwrap()
            .text
            .as_deref(),
        Some("x < 3")
    );
    assert_eq!(
        editor_expression("ΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ 5 ΜΕ_ΒΗΜΑ 2 ΕΠΑΝΑΛΑΒΕ", 1, 1)
            .unwrap()
            .text
            .as_deref(),
        Some("i ΑΠΟ 1 ΜΕΧΡΙ 5 ΜΕ_ΒΗΜΑ 2")
    );
    assert_eq!(
        editor_expression("ΓΡΑΨΕ 1 +\n  & 2", 2, 1)
            .unwrap()
            .text
            .as_deref(),
        Some("1 + 2")
    );
    assert!(editor_expression("ΑΝ x + ΤΟΤΕ", 1, 1).is_none());
    assert!(editor_expression("ΓΡΑΨΕ 'unfinished", 1, 1).is_none());
    assert!(editor_expression("x <- 2", 1, 2).is_none());
}

#[test]
fn integer_ranges_use_bytes_and_skip_strings_and_reals() {
    let expression = editor_expression("ΑΝ '7' = λέξη Ή x < 1.5 Ή x < (-12) ΤΟΤΕ", 1, 1).unwrap();
    let text = expression.text.unwrap();
    assert_eq!(&text[expression.integer_range.unwrap()], "12");
    assert!(
        editor_expression("ΑΝ x < 1.5 ΤΟΤΕ", 1, 1)
            .unwrap()
            .integer_range
            .is_none()
    );
}

#[test]
fn strips_only_grouping_around_the_whole_condition() {
    for (source, expected) in [
        ("ΑΝ(α > 0) ΤΟΤΕ", "α > 0"),
        ("ΑΝ ((α > 0)) ΤΟΤΕ", "α > 0"),
        ("ΑΝ (α) > 0 ΤΟΤΕ", "(α) > 0"),
        ("ΑΝ (α > 0) ΚΑΙ (β > 1) ΤΟΤΕ", "(α > 0) ΚΑΙ (β > 1)"),
        ("ΑΝ ('(' = ')') ΤΟΤΕ", "'(' = ')'"),
    ] {
        assert_eq!(
            editor_expression(source, 1, 1).unwrap().text.as_deref(),
            Some(expected),
            "{source}"
        );
    }
}
