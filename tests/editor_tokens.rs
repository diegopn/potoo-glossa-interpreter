use potoo_glossa_interpreter::{EditorTokenKind as Kind, editor_tokens};

fn tokens(source: &str) -> Vec<(String, Kind)> {
    let chars = source.chars().collect::<Vec<_>>();
    editor_tokens(source, &|| false)
        .unwrap()
        .into_iter()
        .map(|token| (chars[token.range].iter().collect(), token.kind))
        .collect()
}

#[test]
fn uses_native_lexing_and_unicode_offsets() {
    assert_eq!(
        tokens("α\u{301}β ΑΝ x < 12.5 ΤΟΤΕ ! 99\nΓΡΑΨΕ 'ΑΝ 4'\n@ ΔΙΑΒΑΣΕ τιμή"),
        vec![
            ("α\u{301}β".into(), Kind::Identifier),
            ("ΑΝ".into(), Kind::Keyword),
            ("x".into(), Kind::Identifier),
            ("12.5".into(), Kind::Number),
            ("ΤΟΤΕ".into(), Kind::Keyword),
            ("ΓΡΑΨΕ".into(), Kind::Keyword),
            ("ΔΙΑΒΑΣΕ".into(), Kind::Keyword),
            ("τιμή".into(), Kind::Identifier),
        ]
    );
}

#[test]
fn cancellation_interrupts_long_tokens() {
    let calls = std::cell::Cell::new(0);
    let cancelled = || {
        calls.set(calls.get() + 1);
        calls.get() > 5
    };
    assert!(editor_tokens(&"α".repeat(100_000), &cancelled).is_none());
}

#[test]
fn literals_do_not_change_following_unicode_offsets() {
    let source = "ΓΡΑΨΕ 'é🧮''α' ΑΝ\nΑΝ 'unfinished\nΔΙΑΒΑΣΕ τιμή";
    assert_eq!(
        tokens(source),
        vec![
            ("ΓΡΑΨΕ".into(), Kind::Keyword),
            ("ΑΝ".into(), Kind::Keyword),
            ("ΔΙΑΒΑΣΕ".into(), Kind::Keyword),
            ("τιμή".into(), Kind::Identifier),
        ]
    );
}
