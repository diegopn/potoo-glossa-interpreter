pub(super) fn canonical(value: &str) -> String {
    value.chars().flat_map(char::to_uppercase).collect()
}

fn is_reserved_identifier(name: &str) -> bool {
    LANGUAGE_KEYWORDS.contains(&name)
}

fn is_identifier_letter(character: char) -> bool {
    character.is_alphabetic()
        && matches!(character as u32, 0x41..=0x5a | 0x61..=0x7a | 0x00c0..=0x024f | 0x0370..=0x03ff | 0x1e00..=0x1fff)
}

fn is_combining_mark(character: char) -> bool {
    matches!(character as u32, 0x0300..=0x036f)
}

pub(in crate::implementation) fn identifier_continuation(character: char) -> bool {
    is_identifier_letter(character)
        || character.is_ascii_digit()
        || character == '_'
        || is_combining_mark(character)
}

pub(in crate::implementation) fn identifier_end(source: &str, start: usize) -> Option<usize> {
    identifier_end_cancelled(source, start, &|| false)
}

pub(in crate::implementation) fn identifier_end_cancelled(
    source: &str,
    start: usize,
    cancelled: &dyn Fn() -> bool,
) -> Option<usize> {
    let mut characters = source.get(start..)?.char_indices();
    let (_, first) = characters.next()?;
    if !is_identifier_letter(first) {
        return None;
    }
    let mut end = start + first.len_utf8();
    let mut next_check = start.saturating_add(4096);
    for (offset, character) in characters {
        if start + offset >= next_check {
            if cancelled() {
                return None;
            }
            next_check = (start + offset).saturating_add(4096);
        }
        if !identifier_continuation(character) {
            break;
        }
        end = start + offset + character.len_utf8();
    }
    Some(end)
}

fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    lex_regions(source, |_, _, _| {})
}

pub(super) fn lex_regions(
    source: &str,
    region: impl FnMut(std::ops::Range<usize>, bool, bool),
) -> Result<Vec<Token>, Vec<Diagnostic>> {
    lex_with_options(source, region, &|| false, false, true, Vec::new())
}

pub(in crate::implementation) fn editor_lex(
    source: &str,
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<Token>> {
    let tokens = lex_with_options(source, |_, _, _| {}, cancelled, true, true, Vec::new()).ok()?;
    (!cancelled()).then_some(tokens)
}

pub(in crate::implementation) fn lex_for_regions(
    source: &str,
    cancelled: &dyn Fn() -> bool,
    region: impl FnMut(std::ops::Range<usize>, bool, bool),
) -> Option<()> {
    match lex_with_options(source, region, cancelled, false, false, Vec::new()) {
        Err(diagnostics) if diagnostics.is_empty() => None,
        _ => Some(()),
    }
}

pub(in crate::implementation) fn editor_lex_into(
    source: &str,
    cancelled: &dyn Fn() -> bool,
    tokens: &mut Vec<Token>,
) -> Option<()> {
    tokens.clear();
    *tokens = lex_with_options(
        source,
        |_, _, _| {},
        cancelled,
        true,
        false,
        std::mem::take(tokens),
    )
    .ok()?;
    (!cancelled()).then_some(())
}

fn lex_with_options(
    source: &str,
    mut region: impl FnMut(std::ops::Range<usize>, bool, bool),
    cancelled: &dyn Fn() -> bool,
    recover: bool,
    capture_literals: bool,
    mut tokens: Vec<Token>,
) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let trailing_spaces = source.len() - source.trim_end_matches(' ').len();
    let source = &source[..source.len() - trailing_spaces];
    let mut line = 1;
    let mut column = 1;
    let mut diagnostics = Vec::new();
    let mut line_prefix_is_whitespace = true;
    let mut characters = source.char_indices().peekable();

    while let Some((start, character)) = characters.next() {
        if cancelled() {
            return Err(Vec::new());
        }
        let span = Span { line, column };

        if character == '\n' {
            tokens.push(Token {
                kind: TokenKind::Newline,
                span,
            });
            line += 1;
            column = 1;
            line_prefix_is_whitespace = true;
            continue;
        }

        if character == '\r' {
            column += 1;
            line_prefix_is_whitespace = true;
            continue;
        }

        if character.is_whitespace() {
            column += 1;
            continue;
        }

        if character == '&' && line_prefix_is_whitespace {
            if tokens
                .last()
                .is_some_and(|token: &Token| token.kind == TokenKind::Newline)
            {
                tokens.pop();
            }
            line_prefix_is_whitespace = false;
            column += 1;
            continue;
        }

        line_prefix_is_whitespace = false;

        if character == '!' {
            column += 1;
            while characters.peek().is_some_and(|(_, next)| *next != '\n') {
                characters.next();
                column += 1;
            }
            let end = characters
                .peek()
                .map_or(source.len(), |(offset, _)| *offset);
            region(start..end, false, false);
            continue;
        }

        if character == '\'' {
            column += 1;
            let mut value = String::new();
            let mut closed = false;
            while let Some(&(_, current)) = characters.peek() {
                if column % 4096 == 0 && cancelled() {
                    return Err(Vec::new());
                }
                if current == '\n' {
                    break;
                }
                characters.next();
                if current == '\'' {
                    if characters.peek().is_some_and(|(_, next)| *next == '\'') {
                        characters.next();
                        if capture_literals {
                            value.push('\'');
                        }
                        column += 2;
                    } else {
                        column += 1;
                        closed = true;
                        break;
                    }
                } else if current == '\n' {
                    break;
                } else {
                    if capture_literals {
                        value.push(current);
                    }
                    column += 1;
                }
            }
            if !closed {
                let end = source[start..]
                    .find('\n')
                    .map_or(source.len(), |n| start + n);
                region(start..end, true, false);
                diagnostics.push(Diagnostic {
                    code: crate::DiagnosticCode::UnterminatedLiteral,
                    kind: crate::DiagnosticKind::Lexical,
                    span,
                    message: "unterminated character literal".to_owned(),
                });
                if recover {
                    // The unfinished literal invalidates this physical line only.
                    while tokens.last().is_some_and(|token: &Token| token.span.line == line) {
                        tokens.pop();
                    }
                    continue;
                }
                break;
            }
            let end = characters
                .peek()
                .map_or(source.len(), |(offset, _)| *offset);
            region(start..end, true, true);
            tokens.push(Token {
                kind: TokenKind::Text(value),
                span,
            });
            continue;
        }

        if is_identifier_letter(character) {
            let end = identifier_end_cancelled(source, start, cancelled).ok_or_else(Vec::new)?;
            column += 1;
            while characters.peek().is_some_and(|(offset, _)| *offset < end) {
                if column % 4096 == 0 && cancelled() {
                    return Err(Vec::new());
                }
                characters.next();
                column += 1;
            }
            let word = &source[start..end];
            tokens.push(Token {
                kind: TokenKind::Word(canonical(&word)),
                span,
            });
            continue;
        }

        if character.is_ascii_digit()
            || (character == '.'
                && characters
                    .peek()
                    .is_some_and(|(_, next)| next.is_ascii_digit()))
        {
            let mut end = start + character.len_utf8();
            let mut has_dot = false;
            if character == '.' {
                has_dot = true;
            }
            column += 1;
            loop {
                if column % 4096 == 0 && cancelled() {
                    return Err(Vec::new());
                }
                let Some((next_start, current)) = characters.peek().copied() else {
                    break;
                };
                if current.is_ascii_digit() {
                    let (_, current) = characters.next().expect("peeked character exists");
                    end = next_start + current.len_utf8();
                    column += 1;
                } else if current == '.'
                    && !has_dot
                    && characters
                        .clone()
                        .nth(1)
                        .is_none_or(|(_, following)| following != '.')
                {
                    let (_, current) = characters.next().expect("peeked character exists");
                    has_dot = true;
                    end = next_start + current.len_utf8();
                    column += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Number(source[start..end].to_owned()),
                span,
            });
            continue;
        }

        let is_two_character_symbol = characters.peek().is_some_and(|(_, next)| {
            matches!(
                (character, *next),
                ('<', '-') | ('<', '=') | ('>', '=') | ('<', '>') | ('.', '.')
            )
        });
        if is_two_character_symbol {
            let (next_start, next) = characters.next().expect("peeked symbol exists");
            let end = next_start + next.len_utf8();
            tokens.push(Token {
                kind: TokenKind::Symbol(source[start..end].to_owned()),
                span,
            });
            column += 2;
            continue;
        }

        if "+-*/^=<>(),:[]".contains(character) {
            tokens.push(Token {
                kind: TokenKind::Symbol(character.to_string()),
                span,
            });
            column += 1;
            continue;
        }

        diagnostics.push(Diagnostic {
            code: crate::DiagnosticCode::Other,
            kind: crate::DiagnosticKind::Lexical,
            span,
            message: format!("unexpected character {character:?}"),
        });
        column += 1;
    }

    column += trailing_spaces;
    if diagnostics.is_empty() || recover {
        tokens.push(Token {
            kind: TokenKind::End,
            span: Span { line, column },
        });
        Ok(tokens)
    } else {
        Err(diagnostics)
    }
}
