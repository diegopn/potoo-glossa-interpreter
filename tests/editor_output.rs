use potoo_glossa_interpreter::editor_output_line_break;

#[test]
fn output_commands_end_a_line() {
    assert_eq!(editor_output_line_break("ΓΡΑΨΕ"), Some(true));
    assert_eq!(editor_output_line_break("γραψε"), Some(true));
    for name in ["ΔΙΑΒΑΣΕ", "ΑΝ", "ΓΡΑΨΕ κάτι", ""] {
        assert_eq!(editor_output_line_break(name), None);
    }
}
