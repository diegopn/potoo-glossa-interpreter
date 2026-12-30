use potoo_glossa_interpreter::{editor_call, editor_statement};

#[test]
fn calls_keep_nested_arguments_and_greek_spelling() {
    let source =
        "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΚΑΛΕΣΕ Δοκιμή(α, συν(1, 2), 'α,β') ! σχόλιο\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let call = editor_call(source, 3).unwrap();
    assert_eq!(call.member, "Δοκιμή");
    assert_eq!(call.arguments, ["α", "συν(1, 2)", "'α,β'"]);
}

#[test]
fn continued_input_and_unfinished_calls_are_available() {
    let source = "ΔΙΑΒΑΣΕ α[1, 2], ! σχόλιο\n& β\nΚΑΛΕΣΕ F(a, g(1, 2),";
    assert_eq!(
        editor_statement(source, 2).as_deref(),
        Some("ΔΙΑΒΑΣΕ α[1, 2], β")
    );
    assert_eq!(editor_call(source, 2).unwrap().arguments, ["α[1, 2]", "β"]);
    assert_eq!(editor_call(source, 3).unwrap().arguments, ["a", "g(1, 2)"]);
}

#[test]
fn punctuation_after_keywords_and_literals_are_preserved() {
    assert_eq!(
        editor_statement("ΑΝ(α) ΤΟΤΕ ! σχόλιο", 1).as_deref(),
        Some("ΑΝ (α) ΤΟΤΕ")
    );
    assert_eq!(
        editor_call("ΔΙΑΒΑΣΕ 'όχι'", 1).unwrap().arguments,
        ["'όχι'"]
    );
    assert!(editor_call("ΓΡΑΨΕ 'ΚΑΛΕΣΕ F(a)'", 1).is_none());
}
