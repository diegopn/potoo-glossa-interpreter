use potoo_glossa_interpreter::{SourceRegionKind, editor_regions};

#[test]
fn reports_native_regions_in_unicode_and_incomplete_source() {
    let source = "α <- 'β!γ''δ' ! comentário\nΓΡΑΨΕ 'aberto\n! τέλος";
    let characters = source.chars().collect::<Vec<_>>();
    let regions = editor_regions(source, &|| false).unwrap();
    let text = regions
        .iter()
        .map(|region| characters[region.range.clone()].iter().collect::<String>())
        .collect::<Vec<_>>();
    assert_eq!(text, ["'β!γ''δ'", "! comentário", "'aberto", "! τέλος"]);
    assert_eq!(
        regions.iter().map(|region| region.kind).collect::<Vec<_>>(),
        [
            SourceRegionKind::Literal,
            SourceRegionKind::Comment,
            SourceRegionKind::Literal,
            SourceRegionKind::Comment
        ]
    );
    assert_eq!(
        regions
            .iter()
            .map(|region| region.closed)
            .collect::<Vec<_>>(),
        [true, false, false, false]
    );
    assert!(editor_regions(source, &|| true).is_none());
}

#[test]
fn cancellation_interrupts_a_long_literal() {
    let source = format!("'{}'", "é🧮".repeat(100_000));
    let calls = std::cell::Cell::new(0);
    let cancelled = || {
        calls.set(calls.get() + 1);
        calls.get() > 5
    };
    assert!(editor_regions(&source, &cancelled).is_none());
}

#[test]
fn cancellation_is_preserved_even_when_the_next_poll_is_false() {
    let calls = std::cell::Cell::new(0);
    let cancelled = || {
        calls.set(calls.get() + 1);
        calls.get() == 2
    };
    assert!(editor_regions("'x'", &cancelled).is_none());
    assert!(editor_regions("'unfinished", &|| false).is_some());
}
