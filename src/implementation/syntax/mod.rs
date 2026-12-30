use super::*;

include!("lexer.rs");

mod parser;
pub(in crate::implementation) use parser::inspect_editor_expression;
pub use parser::{parse, parse_for_editor};

/// Masks comments and optionally literals while preserving character positions.
/// Returns lexer diagnostics when the source is incomplete or invalid.
pub fn source_view(source: &str, preserve_literals: bool) -> Result<String, Vec<Diagnostic>> {
    let mut regions = Vec::new();
    lex_regions(source, |range, literal, _| {
        if !literal || !preserve_literals {
            regions.push(range);
        }
    })?;
    let mut view = String::with_capacity(source.len());
    let mut cursor = 0;
    for range in regions {
        view.push_str(&source[cursor..range.start]);
        view.extend(
            source[range.clone()]
                .chars()
                .map(|c| if c == '\n' { '\n' } else { ' ' }),
        );
        cursor = range.end;
    }
    view.push_str(&source[cursor..]);
    Ok(view)
}

/// A lexical unit for source-aware editor features.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceTokenKind {
    Word(String),
    Number(String),
    Text(String),
    Symbol(String),
    Newline,
}

/// A lexical unit with its one-based source location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceToken {
    pub kind: SourceTokenKind,
    pub span: Span,
}

/// Returns the same tokens used by the parser, excluding comments and the end marker.
pub fn source_tokens(source: &str) -> Result<Vec<SourceToken>, Vec<Diagnostic>> {
    Ok(lex(source)?
        .into_iter()
        .filter_map(|token| {
            let kind = match token.kind {
                TokenKind::Word(value) => SourceTokenKind::Word(value),
                TokenKind::Number(value) => SourceTokenKind::Number(value),
                TokenKind::Text(value) => SourceTokenKind::Text(value),
                TokenKind::Symbol(value) => SourceTokenKind::Symbol(value),
                TokenKind::Newline => SourceTokenKind::Newline,
                TokenKind::End => return None,
            };
            Some(SourceToken {
                kind,
                span: token.span,
            })
        })
        .collect())
}
