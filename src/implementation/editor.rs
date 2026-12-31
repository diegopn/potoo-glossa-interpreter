use super::*;

/// The language construct occupying a logical source line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorLineKind {
    Program,
    Function,
    Procedure,
    VariableDeclaration,
    ConstantDeclaration,
    Output,
    Input,
    Decision,
    Loop,
    Call,
    Assignment,
    Return,
}

/// Source information for an editor, including continued physical lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLine {
    pub kind: EditorLineKind,
    pub name: String,
    pub first_line: usize,
    pub last_line: usize,
}

impl EditorProgram {
    /// Classifies a line with the same lexical rules and scopes as the parser.
    /// Unrecognizable or incomplete lines may return `None`.
    pub fn editor_line(&self, source: &str, line: usize) -> Option<EditorLine> {
        self.editor_line_with_scope(source, line)
            .map(|(item, _)| item)
    }

    fn editor_line_with_scope(
        &self,
        source: &str,
        line: usize,
    ) -> Option<(EditorLine, EditorScope)> {
        let (first, logical) = logical_source(source, line)?;
        let end = first + logical.split('\n').count();
        // A partially typed literal must not hide the leading construct.
        let mut text = logical;
        let tokens = loop {
            match source_tokens(text) {
                Ok(tokens) => break tokens,
                Err(errors) => {
                    let error = errors.first()?;
                    let offset = text
                        .lines()
                        .take(error.span.line.saturating_sub(1))
                        .map(|line| line.len() + 1)
                        .sum::<usize>()
                        + text
                            .lines()
                            .nth(error.span.line.saturating_sub(1))?
                            .char_indices()
                            .nth(error.span.column.saturating_sub(1))?
                            .0;
                    if offset == 0 || offset >= text.len() {
                        return None;
                    }
                    text = &text[..offset];
                }
            }
        };
        let mut tokens = tokens
            .iter()
            .filter(|token| token.kind != SourceTokenKind::Newline);
        let SourceTokenKind::Word(word) = &tokens.next()?.kind else {
            return None;
        };
        let assignment = tokens
            .find(|token| matches!(&token.kind, SourceTokenKind::Symbol(s) if s == "<-"))
            .map(|token| token.span);
        use EditorLineKind::*;
        let scope = self.editor_scope(line);
        let kind = match word.as_str() {
            "ΠΡΟΓΡΑΜΜΑ"
            | "ΣΤΑΘΕΡΕΣ"
            | "ΜΕΤΑΒΛΗΤΕΣ"
            | "ΑΡΧΗ"
            | "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
            | "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ"
            | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ" => Program,
            "ΣΥΝΑΡΤΗΣΗ" => Function,
            "ΔΙΑΔΙΚΑΣΙΑ" => Procedure,
            "ΑΚΕΡΑΙΕΣ" | "ΠΡΑΓΜΑΤΙΚΕΣ" | "ΧΑΡΑΚΤΗΡΕΣ" | "ΛΟΓΙΚΕΣ" => {
                VariableDeclaration
            }
            language_info::OUTPUT_COMMAND => Output,
            "ΔΙΑΒΑΣΕ" => Input,
            "ΑΝ"
            | "ΑΛΛΙΩΣ_ΑΝ"
            | "ΑΛΛΙΩΣ"
            | "ΤΕΛΟΣ_ΑΝ"
            | "ΕΠΙΛΕΞΕ"
            | "ΠΕΡΙΠΤΩΣΗ"
            | "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ" => Decision,
            "ΟΣΟ" | "ΓΙΑ" | "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" | "ΜΕΧΡΙΣ_ΟΤΟΥ" | "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ" => {
                Loop
            }
            "ΚΑΛΕΣΕ" => Call,
            _ if scope.symbols.iter().any(|symbol| {
                symbol.constant.is_some() && (first + 1..=end).contains(&symbol.span.line)
            }) =>
            {
                ConstantDeclaration
            }
            _ if assignment.is_some() => {
                if scope
                    .routine
                    .as_ref()
                    .is_some_and(|routine| routine.is_function && routine.name == *word)
                {
                    Return
                } else {
                    Assignment
                }
            }
            _ => return None,
        };
        let name = if matches!(kind, Assignment | Return) {
            let span = assignment?;
            let offset = logical
                .split('\n')
                .take(span.line.saturating_sub(1))
                .map(|line| line.len() + 1)
                .sum::<usize>()
                + logical
                    .split('\n')
                    .nth(span.line.saturating_sub(1))?
                    .char_indices()
                    .nth(span.column.saturating_sub(1))?
                    .0;
            logical[..offset].trim().to_owned()
        } else {
            word.clone()
        };
        Some((
            EditorLine {
                kind,
                name,
                first_line: first + 1,
                last_line: end,
            },
            scope,
        ))
    }
}

/// A resolved line in its enclosing program or subprogram scope.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorAnalysis {
    pub line: usize,
    pub column: usize,
    pub kind: EditorLineKind,
    pub name: Option<String>,
    pub return_type: Option<Type>,
    pub parameters: Vec<EditorSymbol>,
    pub variables: Vec<EditorSymbol>,
    pub call: Option<EditorCall>,
}

impl EditorProgram {
    /// Names visible for completion at a one-based source line, in source
    /// spelling. Subprograms precede the symbols of the current scope.
    pub fn editor_identifiers_at(&self, source: &str, line: usize) -> Vec<String> {
        let scope = self.editor_scope(line);
        let mut seen = std::collections::HashSet::new();
        let lines: Vec<_> = source.split('\n').collect();
        self.editor_routines()
            .iter()
            .map(|routine| routine.span)
            .chain(scope.symbols.iter().map(|symbol| symbol.span))
            .filter_map(|span| spelling_in_line(lines.get(span.line.checked_sub(1)?)?, span.column))
            .filter(|name| seen.insert(syntax::canonical(name)))
            .map(str::to_owned)
            .collect()
    }

    /// Resolve the declarations and parameters associated with this line.
    /// The recovered program supports incomplete source without becoming executable.
    pub fn editor_analysis(&self, source: &str, line: usize) -> Option<EditorAnalysis> {
        let (item, scope) = self.editor_line_with_scope(source, line)?;
        let lines = std::cell::OnceCell::new();
        let spelling_at = |span: Span| {
            let line = lines
                .get_or_init(|| source.split('\n').collect::<Vec<_>>())
                .get(span.line.checked_sub(1)?)?;
            spelling_in_line(line, span.column)
        };
        let spelling = |mut symbol: EditorSymbol| {
            symbol.name = spelling_at(symbol.span)?.to_owned();
            Some(symbol)
        };
        let raw = source.lines().nth(item.first_line.checked_sub(1)?)?;
        let mut result = EditorAnalysis {
            line,
            column: raw.chars().take_while(|c| c.is_whitespace()).count() + 1,
            kind: item.kind,
            name: Some(item.name),
            return_type: None,
            parameters: Vec::new(),
            variables: Vec::new(),
            call: None,
        };
        use EditorLineKind::*;
        match item.kind {
            Function | Procedure => {
                if let Some(routine) = scope.routine {
                    result.name = spelling_at(routine.span).map(str::to_owned);
                    result.return_type = routine.result;
                    let mut symbols = HashMap::new();
                    for symbol in &scope.symbols {
                        symbols.entry(symbol.name.as_str()).or_insert(symbol);
                    }
                    result.parameters = routine
                        .parameters
                        .iter()
                        .filter_map(|name| symbols.get(name.as_str()).copied())
                        .cloned()
                        .filter_map(spelling)
                        .collect();
                }
            }
            VariableDeclaration | ConstantDeclaration => {
                result.variables = scope
                    .symbols
                    .into_iter()
                    .filter(|symbol| {
                        (item.first_line..=item.last_line).contains(&symbol.span.line)
                            && symbol.constant.is_some() == (item.kind == ConstantDeclaration)
                    })
                    .filter_map(spelling)
                    .collect();
            }
            Call | Input => result.call = editor_call(source, line),
            _ => {}
        }
        Some(result)
    }
}

/// A lexical region for source presentation. Ranges count Unicode characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRegion {
    pub range: std::ops::Range<usize>,
    pub kind: SourceRegionKind,
    pub closed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRegionKind {
    Literal,
    Comment,
}

/// Visits the parser's literal and comment regions, including an unfinished
/// literal up to the end of its line. Returns `None` when cancelled.
pub fn editor_regions(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<SourceRegion>> {
    let mut result = Vec::new();
    let mut base = 0;
    for line in source.split('\n') {
        if cancelled() {
            return None;
        }
        let mut byte = 0;
        let mut character = 0;
        syntax::lex_for_regions(line, cancelled, |range, literal, closed| {
            character += line[byte..range.start].chars().count();
            let start = character;
            character += line[range.clone()].chars().count();
            byte = range.end;
            result.push(SourceRegion {
                range: base + start..base + character,
                kind: if literal {
                    SourceRegionKind::Literal
                } else {
                    SourceRegionKind::Comment
                },
                closed,
            });
        })?;
        base += line.chars().count() + 1;
    }
    (!cancelled()).then_some(result)
}

/// A procedure call or input statement, with source-spelled arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorCall {
    pub member: String,
    pub arguments: Vec<String>,
}

/// Returns the logical statement containing a physical line. Comments and
/// continuation markers follow the same lexer rules as the parser.
pub fn editor_statement(source: &str, line: usize) -> Option<String> {
    let (_, logical) = logical_source(source, line)?;
    statement_from_logical(logical)
}

fn statement_from_logical(logical: &str) -> Option<String> {
    let mut statement = String::new();
    for (index, raw) in logical.split('\n').enumerate() {
        let mut comments = Vec::new();
        let _ = syntax::lex_regions(raw, |range, literal, _| {
            if !literal {
                comments.push(range);
            }
        });
        let mut code = String::new();
        let mut cursor = 0;
        for range in comments {
            code.push_str(&raw[cursor..range.start]);
            code.extend(raw[range.clone()].chars().map(|_| ' '));
            cursor = range.end;
        }
        code.push_str(&raw[cursor..]);
        let part = if index == 0 {
            code.trim()
        } else {
            code.trim_start().strip_prefix('&')?.trim()
        };
        if index != 0 {
            statement.push(' ');
        }
        statement.push_str(part);
    }
    // Teaching consumers also accept keywords immediately followed by punctuation.
    let word_end = statement
        .char_indices()
        .find(|(_, c)| !(c.is_alphanumeric() || *c == '_' || matches!(*c as u32, 0x0300..=0x036f)))
        .map_or(statement.len(), |(offset, _)| offset);
    if word_end > 0
        && LANGUAGE_KEYWORDS
            .iter()
            .any(|word| word.to_uppercase() == statement[..word_end].to_uppercase())
        && statement[word_end..]
            .chars()
            .next()
            .is_some_and(|c| !c.is_whitespace())
    {
        statement.insert(word_end, ' ');
    }
    Some(statement)
}

fn logical_source(source: &str, line: usize) -> Option<(usize, &str)> {
    let mut first = line.checked_sub(1)?;
    let mut start = if first == 0 {
        0
    } else {
        source.match_indices('\n').nth(first - 1)?.0 + 1
    };
    while first > 0
        && source[start..]
            .split('\n')
            .next()?
            .trim_start()
            .starts_with('&')
    {
        start = source[..start - 1].rfind('\n').map_or(0, |index| index + 1);
        first -= 1;
    }
    let mut lines = source[start..].split('\n');
    let mut end = start + lines.next()?.len();
    for raw in lines {
        if !raw.trim_start().starts_with('&') {
            break;
        }
        end += 1 + raw.len();
    }
    Some((first, &source[start..end]))
}

/// Inspects calls and input using native tokens. An unfinished argument list
/// retains the arguments that can still be read.
pub fn editor_call(source: &str, line: usize) -> Option<EditorCall> {
    let statement = editor_statement(source, line)?;
    let mut text = statement.as_str();
    let tokens = loop {
        match syntax::source_tokens(text) {
            Ok(tokens) => break tokens,
            Err(diagnostics) => {
                let error = diagnostics.first()?;
                let offset = text
                    .char_indices()
                    .nth(error.span.column.checked_sub(1)?)?
                    .0;
                if offset == 0 || offset >= text.len() {
                    return None;
                }
                text = &text[..offset];
            }
        }
    };
    let byte_at = |column: usize| {
        text.char_indices()
            .nth(column.checked_sub(1)?)
            .map(|(byte, _)| byte)
            .or_else(|| (column == text.chars().count() + 1).then_some(text.len()))
    };
    let syntax::SourceTokenKind::Word(head) = &tokens.first()?.kind else {
        return None;
    };
    let (member, begin, parenthesized) = match head.as_str() {
        "ΔΙΑΒΑΣΕ" => ("ΔΙΑΒΑΣΕ".to_owned(), 1, false),
        "ΚΑΛΕΣΕ" => {
            let name = tokens.get(1)?;
            if !matches!(name.kind, syntax::SourceTokenKind::Word(_)) {
                return None;
            }
            let start = byte_at(name.span.column)?;
            let end = tokens
                .get(2)
                .and_then(|token| byte_at(token.span.column))
                .unwrap_or(text.len());
            let name = text[start..end].trim().to_owned();
            if !tokens.get(2).is_some_and(|token| matches!(&token.kind, syntax::SourceTokenKind::Symbol(symbol) if symbol == "(")) {
                return Some(EditorCall { member: name, arguments: Vec::new() });
            }
            (name, 3, true)
        }
        _ => return None,
    };
    let mut arguments = Vec::new();
    let mut start = tokens
        .get(begin)
        .and_then(|token| byte_at(token.span.column))
        .unwrap_or(text.len());
    let mut depth = 0usize;
    for token in tokens.iter().skip(begin) {
        let syntax::SourceTokenKind::Symbol(symbol) = &token.kind else {
            continue;
        };
        let offset = byte_at(token.span.column)?;
        match symbol.as_str() {
            "(" | "[" => depth += 1,
            ")" if depth == 0 && parenthesized => {
                let argument = text[start..offset].trim();
                if !argument.is_empty() {
                    arguments.push(argument.to_owned());
                }
                return Some(EditorCall { member, arguments });
            }
            ")" | "]" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                let argument = text[start..offset].trim();
                if !argument.is_empty() {
                    arguments.push(argument.to_owned());
                }
                start = offset + 1;
            }
            _ => {}
        }
    }
    let argument = text[start..].trim();
    if !argument.is_empty() {
        arguments.push(argument.to_owned());
    }
    Some(EditorCall { member, arguments })
}

/// Source-spelled expression and target for a teaching view of a statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorExpression {
    pub text: Option<String>,
    pub target: Option<String>,
    /// Byte range of the first integer literal in `text`.
    pub integer_range: Option<std::ops::Range<usize>>,
}

/// Inspects the logical statement containing a physical line. The column is
/// the one-based character position of the statement on its first line.
/// Incomplete statements return a value only when their expression parses.
pub fn editor_expression(source: &str, line: usize, column: usize) -> Option<EditorExpression> {
    let (_, logical) = logical_source(source, line)?;
    let start = logical
        .split('\n')
        .next()?
        .chars()
        .take_while(|c| c.is_whitespace())
        .count()
        + 1;
    if column != start {
        return None;
    }
    let statement = statement_from_logical(logical)?;
    let (text, target) = syntax::inspect_editor_expression(&statement)?;
    let integer_range = text.as_deref().and_then(first_integer);
    Some(EditorExpression {
        text,
        target,
        integer_range,
    })
}

fn first_integer(source: &str) -> Option<std::ops::Range<usize>> {
    let tokens = source_tokens(source).ok()?;
    let token = tokens.iter().find(|token| {
        matches!(&token.kind, SourceTokenKind::Number(number) if number.parse::<i64>().is_ok())
    })?;
    let SourceTokenKind::Number(number) = &token.kind else {
        return None;
    };
    let start = source
        .char_indices()
        .nth(token.span.column.checked_sub(1)?)?
        .0;
    Some(start..start + number.len())
}

/// Returns the original spelling of an identifier at a parser span.
/// Columns count Unicode characters and start at one.
pub fn editor_spelling(source: &str, span: crate::Span) -> Option<&str> {
    let line = source.split('\n').nth(span.line.checked_sub(1)?)?;
    spelling_in_line(line, span.column)
}

fn spelling_in_line(line: &str, column: usize) -> Option<&str> {
    let start = line.char_indices().nth(column.checked_sub(1)?)?.0;
    if line[..start]
        .chars()
        .next_back()
        .is_some_and(syntax::identifier_continuation)
    {
        return None;
    }
    let end = syntax::identifier_end(line, start)?;
    line.get(start..end)
}

/// A token highlighted by the editor, in Unicode character offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorToken {
    pub range: std::ops::Range<usize>,
    pub kind: EditorTokenKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTokenKind {
    Keyword,
    Identifier,
    Number,
}

/// Returns native keywords, identifiers and numbers, including after lexical
/// errors. Cancellation returns `None`.
pub fn editor_tokens(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<EditorToken>> {
    let mut result = Vec::new();
    let mut tokens = Vec::new();
    let mut base = 0;
    for raw in source.split_inclusive('\n') {
        if cancelled() {
            return None;
        }
        let line = raw.strip_suffix('\n').unwrap_or(raw);
        syntax::editor_lex_into(line, cancelled, &mut tokens)?;
        let mut characters = line.char_indices();
        let (mut character, mut byte) = (0, 0);
        for token in tokens.drain(..) {
            if cancelled() {
                return None;
            }
            let start = token.span.column.checked_sub(1)?;
            while character < start {
                let (offset, current) = characters.next()?;
                byte = offset + current.len_utf8();
                character += 1;
                if character % 4096 == 0 && cancelled() {
                    return None;
                }
            }
            let (kind, length) = match token.kind {
                super::TokenKind::Word(word) => {
                    let kind = if crate::LANGUAGE_KEYWORDS.contains(&word.as_str()) {
                        EditorTokenKind::Keyword
                    } else {
                        EditorTokenKind::Identifier
                    };
                    let end = syntax::identifier_end_cancelled(line, byte, cancelled)?;
                    (kind, line[byte..end].chars().count())
                }
                super::TokenKind::Number(number) => (EditorTokenKind::Number, number.len()),
                _ => continue,
            };
            result.push(EditorToken {
                range: base + start..base + start + length,
                kind,
            });
        }
        base += raw.chars().count();
    }
    (!cancelled()).then_some(result)
}

/// Returns whether the named output command ends a line.
pub fn editor_output_line_break(name: &str) -> Option<bool> {
    (canonical(name) == language_info::OUTPUT_COMMAND).then_some(true)
}
