use super::*;

mod expressions;
mod program;
mod statements;

#[derive(Clone)]
struct Parser {
    tokens: Arc<Vec<Token>>,
    index: usize,
    block_depth: usize,
    expression_depth: usize,
    comma_decimal: bool,
    editor: bool,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens: Arc::new(tokens),
            index: 0,
            block_depth: 0,
            expression_depth: 0,
            comma_decimal: true,
            editor: false,
        }
    }

    fn current(&self) -> &Token {
        &self.tokens[self.index]
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !matches!(token.kind, TokenKind::End) {
            self.index += 1;
        }
        token
    }

    fn word_is(&self, word: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Word(value) if value == word)
    }

    fn symbol_is(&self, symbol: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Symbol(value) if value == symbol)
    }

    fn skip_newlines(&mut self) {
        while matches!(self.current().kind, TokenKind::Newline) {
            self.advance();
        }
    }

    fn diagnostic<T>(&self, message: impl Into<String>) -> Result<T, Vec<Diagnostic>> {
        self.diagnostic_code(crate::DiagnosticCode::ExpectedSyntax, message)
    }

    fn diagnostic_code<T>(
        &self,
        code: crate::DiagnosticCode,
        message: impl Into<String>,
    ) -> Result<T, Vec<Diagnostic>> {
        Err(vec![Diagnostic {
            code,
            kind: crate::DiagnosticKind::Syntax,
            span: self.current().span,
            message: message.into(),
        }])
    }

    fn take_word(&mut self, expected: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.word_is(expected) {
            Ok(self.advance())
        } else if self.editor
            && ((expected == "ΑΡΧΗ")
                || (expected.starts_with("ΤΕΛΟΣ_")
                    && (matches!(self.current().kind, TokenKind::End)
                        || matches!(&self.current().kind, TokenKind::Word(word)
                            if word.starts_with("ΤΕΛΟΣ_") || word == "ΔΙΑΔΙΚΑΣΙΑ" || word == "ΣΥΝΑΡΤΗΣΗ"))))
        {
            Ok(Token {
                kind: TokenKind::Word(expected.to_owned()),
                span: self.current().span,
            })
        } else {
            self.diagnostic(format!("expected {expected}"))
        }
    }

    fn take_symbol(&mut self, expected: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.symbol_is(expected) {
            Ok(self.advance())
        } else if self.editor
            && matches!(expected, "]" | ")")
            && matches!(self.current().kind, TokenKind::Newline | TokenKind::End)
        {
            Ok(Token {
                kind: TokenKind::Symbol(expected.to_owned()),
                span: self.current().span,
            })
        } else {
            self.diagnostic(format!("expected {expected}"))
        }
    }

    fn take_identifier(&mut self) -> Result<(String, Span), Vec<Diagnostic>> {
        let token = self.advance();
        if let TokenKind::Word(name) = token.kind {
            if is_reserved_identifier(&name) {
                Err(vec![Diagnostic {
                    code: crate::DiagnosticCode::InvalidIdentifier,
                    kind: crate::DiagnosticKind::Syntax,
                    span: token.span,
                    message: format!("{name} is a reserved word and cannot be an identifier"),
                }])
            } else {
                Ok((name, token.span))
            }
        } else {
            Err(vec![Diagnostic {
                code: crate::DiagnosticCode::InvalidIdentifier,
                kind: crate::DiagnosticKind::Syntax,
                span: token.span,
                message: "expected an identifier".to_owned(),
            }])
        }
    }

    fn end_line(&mut self) -> Result<(), Vec<Diagnostic>> {
        if matches!(self.current().kind, TokenKind::Newline | TokenKind::End) {
            self.skip_newlines();
            Ok(())
        } else if self.editor {
            Ok(())
        } else {
            self.diagnostic("expected the end of the line")
        }
    }
}

pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let tokens = lex(source)?;
    Parser::new(tokens).program()
}

/// Parses the usable parts of an in-progress source for editor features.
/// The recovered representation cannot be executed or validated as a program.
pub fn parse_for_editor(source: &str) -> Option<EditorProgram> {
    if let Ok(program) = parse(source) {
        return Some(EditorProgram(program));
    }

    // Recover lexical errors in one pass, retaining source spans and later lines.
    let mut tokens = editor_lex(source, &|| false)?;
    // Retry with the offending token or incomplete line removed. The parser
    // determines the error location and handles all declarations and scopes.
    for _ in 0..128 {
        let mut parser = Parser::new(tokens.clone());
        parser.editor = true;
        match parser.program() {
            Ok(program) => return Some(EditorProgram(program)),
            Err(diagnostics) => {
                let span = diagnostics.first()?.span;
                let index = tokens.iter().position(|token| {
                    token.span.line == span.line && token.span.column == span.column
                })?;
                if matches!(tokens[index].kind, TokenKind::Newline | TokenKind::End) {
                    let previous = (0..index).rev().find(|&i| {
                        tokens[i].span.line == span.line
                            && !matches!(tokens[i].kind, TokenKind::Newline)
                    })?;
                    tokens.remove(previous);
                } else {
                    let end = (index..tokens.len())
                        .find(|&i| {
                            matches!(tokens[i].kind, TokenKind::Newline | TokenKind::End)
                                || tokens[i].span.line != span.line
                        })
                        .unwrap_or(tokens.len());
                    if end == index {
                        return None;
                    }
                    tokens.drain(index..end);
                }
            }
        }
    }
    None
}

/// Extracts source text with the same expression and target parser used at runtime.
pub(in crate::implementation) fn inspect_editor_expression(
    source: &str,
) -> Option<(Option<String>, Option<String>)> {
    let mut parser = Parser::new(lex(source).ok()?);
    let byte_at = |column: usize| {
        source
            .char_indices()
            .nth(column.checked_sub(1)?)
            .map(|(byte, _)| byte)
            .or_else(|| (column == source.chars().count() + 1).then_some(source.len()))
    };
    let position = |parser: &Parser| byte_at(parser.current().span.column);
    let text = |start: usize, end: usize| {
        let value = source.get(start..end)?.trim();
        (!value.is_empty()).then(|| value.to_owned())
    };
    let at_end =
        |parser: &Parser| matches!(parser.current().kind, TokenKind::End | TokenKind::Newline);
    let head = match &parser.current().kind {
        TokenKind::Word(word) => word.clone(),
        _ => return None,
    };
    match head.as_str() {
        crate::implementation::language_info::OUTPUT_COMMAND => {
            parser.advance();
            let start = position(&parser)?;
            parser.expression_without_decimal_comma(0).ok()?;
            while parser.symbol_is(",") {
                parser.advance();
                parser.expression_without_decimal_comma(0).ok()?;
            }
            if !at_end(&parser) {
                return None;
            }
            Some((text(start, position(&parser)?), None))
        }
        "ΔΙΑΒΑΣΕ" => {
            parser.advance();
            let start = position(&parser)?;
            parser.lvalue().ok()?;
            while parser.symbol_is(",") {
                parser.advance();
                parser.lvalue().ok()?;
            }
            if !at_end(&parser) {
                return None;
            }
            Some((None, text(start, position(&parser)?)))
        }
        "ΑΝ" | "ΑΛΛΙΩΣ_ΑΝ" | "ΟΣΟ" | "ΕΠΙΛΕΞΕ" | "ΜΕΧΡΙΣ_ΟΤΟΥ" => {
            parser.advance();
            let mut start = position(&parser)?;
            let mut first = parser.index;
            parser.expression(0).ok()?;
            let mut end = position(&parser)?;
            let mut last = parser.index;
            // Parentheses around the complete condition are presentation-only.
            // Keep any grouping that applies to a proper subexpression.
            while first < last
                && matches!(&parser.tokens[first].kind, TokenKind::Symbol(symbol) if symbol == "(")
                && matches!(&parser.tokens[last - 1].kind, TokenKind::Symbol(symbol) if symbol == ")")
            {
                let mut depth = 0usize;
                let mut closing = None;
                for index in first..last {
                    match &parser.tokens[index].kind {
                        TokenKind::Symbol(symbol) if symbol == "(" => depth += 1,
                        TokenKind::Symbol(symbol) if symbol == ")" => {
                            depth = depth.checked_sub(1)?;
                            if depth == 0 {
                                closing = Some(index);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                if closing != Some(last - 1) {
                    break;
                }
                start = byte_at(parser.tokens[first].span.column + 1)?;
                end = byte_at(parser.tokens[last - 1].span.column)?;
                first += 1;
                last -= 1;
            }
            let marker = match head.as_str() {
                "ΑΝ" | "ΑΛΛΙΩΣ_ΑΝ" => Some("ΤΟΤΕ"),
                "ΟΣΟ" => Some("ΕΠΑΝΑΛΑΒΕ"),
                _ => None,
            };
            if at_end(&parser) {
                if marker.is_some_and(|marker| {
                    parser
                        .tokens
                        .get(parser.index.saturating_sub(1))
                        .is_some_and(
                            |token| matches!(&token.kind, TokenKind::Word(word) if word == marker),
                        )
                }) {
                    return None;
                }
            } else if !marker.is_some_and(|word| parser.word_is(word)) {
                return None;
            }
            Some((text(start, end), None))
        }
        "ΓΙΑ" => {
            parser.advance();
            let start = position(&parser)?;
            parser.take_identifier().ok()?;
            parser.take_word("ΑΠΟ").ok()?;
            parser.expression(0).ok()?;
            parser.take_word("ΜΕΧΡΙ").ok()?;
            parser.expression(0).ok()?;
            if parser.word_is("ΜΕ_ΒΗΜΑ") {
                parser.advance();
                parser.expression(0).ok()?;
            }
            if !at_end(&parser) && !parser.word_is("ΕΠΑΝΑΛΑΒΕ") {
                return None;
            }
            Some((text(start, position(&parser)?), None))
        }
        _ => {
            let start = position(&parser)?;
            parser.lvalue().ok()?;
            let end = position(&parser)?;
            parser.take_symbol(crate::ASSIGNMENT_OPERATOR).ok()?;
            let value = position(&parser)?;
            parser.expression(0).ok()?;
            if !at_end(&parser) {
                return None;
            }
            Some((text(value, position(&parser)?), text(start, end)))
        }
    }
}
