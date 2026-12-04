fn canonical(value: &str) -> String {
    value.chars().flat_map(char::to_uppercase).collect()
}

fn is_reserved_identifier(name: &str) -> bool {
    is_builtin(name)
        || matches!(
            name,
            "ΠΡΟΓΡΑΜΜΑ"
                | "ΣΤΑΘΕΡΕΣ"
                | "ΜΕΤΑΒΛΗΤΕΣ"
                | "ΑΚΕΡΑΙΕΣ"
                | "ΠΡΑΓΜΑΤΙΚΕΣ"
                | "ΧΑΡΑΚΤΗΡΕΣ"
                | "ΛΟΓΙΚΕΣ"
                | "ΑΚΕΡΑΙΑ"
                | "ΠΡΑΓΜΑΤΙΚΗ"
                | "ΧΑΡΑΚΤΗΡΑΣ"
                | "ΛΟΓΙΚΗ"
                | "ΑΡΧΗ"
                | "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
                | "ΔΙΑΒΑΣΕ"
                | "ΓΡΑΨΕ"
                | "ΑΝ"
                | "ΤΟΤΕ"
                | "ΑΛΛΙΩΣ"
                | "ΑΛΛΙΩΣ_ΑΝ"
                | "ΤΕΛΟΣ_ΑΝ"
                | "ΕΠΙΛΕΞΕ"
                | "ΠΕΡΙΠΤΩΣΗ"
                | "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ"
                | "ΟΣΟ"
                | "ΕΠΑΝΑΛΑΒΕ"
                | "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ"
                | "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ"
                | "ΜΕΧΡΙΣ_ΟΤΟΥ"
                | "ΓΙΑ"
                | "ΑΠΟ"
                | "ΜΕΧΡΙ"
                | "ΜΕ_ΒΗΜΑ"
                | "ΚΑΛΕΣΕ"
                | "ΔΙΑΔΙΚΑΣΙΑ"
                | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"
                | "ΣΥΝΑΡΤΗΣΗ"
                | "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ"
                | "DIV"
                | "MOD"
                | "ΚΑΙ"
                | "Ή"
                | "ΟΧΙ"
                | "ΑΛΗΘΗΣ"
                | "ΨΕΥΔΗΣ"
        )
}

fn is_combining_mark(character: char) -> bool {
    matches!(character as u32, 0x0300..=0x036f)
}

fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut column = 1;
    let mut diagnostics = Vec::new();
    let mut line_prefix_is_whitespace = true;
    let mut characters = source.char_indices().peekable();

    while let Some((start, character)) = characters.next() {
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
            continue;
        }

        if character == '\'' {
            column += 1;
            let mut value = String::new();
            let mut closed = false;
            while let Some((_, current)) = characters.next() {
                if current == '\'' {
                    if characters.peek().is_some_and(|(_, next)| *next == '\'') {
                        characters.next();
                        value.push('\'');
                        column += 2;
                    } else {
                        column += 1;
                        closed = true;
                        break;
                    }
                } else if current == '\n' {
                    break;
                } else {
                    value.push(current);
                    column += 1;
                }
            }
            if !closed {
                diagnostics.push(Diagnostic {
                    span,
                    message: "unterminated character literal".to_owned(),
                });
                break;
            }
            tokens.push(Token {
                kind: TokenKind::Text(value),
                span,
            });
            continue;
        }

        if character.is_alphabetic() {
            let mut end = start + character.len_utf8();
            column += 1;
            while characters.peek().is_some_and(|(_, next)| {
                next.is_alphanumeric() || *next == '_' || is_combining_mark(*next)
            }) {
                let (next_start, next) = characters.next().expect("peeked character exists");
                end = next_start + next.len_utf8();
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
            span,
            message: format!("unexpected character {character:?}"),
        });
        column += 1;
    }

    if diagnostics.is_empty() {
        tokens.push(Token {
            kind: TokenKind::End,
            span: Span { line, column },
        });
        Ok(tokens)
    } else {
        Err(diagnostics)
    }
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    block_depth: usize,
    expression_depth: usize,
    comma_decimal: bool,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            index: 0,
            block_depth: 0,
            expression_depth: 0,
            comma_decimal: true,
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
        Err(vec![Diagnostic {
            span: self.current().span,
            message: message.into(),
        }])
    }

    fn take_word(&mut self, expected: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.word_is(expected) {
            Ok(self.advance())
        } else {
            self.diagnostic(format!("expected {expected}"))
        }
    }

    fn take_symbol(&mut self, expected: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.symbol_is(expected) {
            Ok(self.advance())
        } else {
            self.diagnostic(format!("expected {expected}"))
        }
    }

    fn take_identifier(&mut self) -> Result<(String, Span), Vec<Diagnostic>> {
        let token = self.advance();
        if let TokenKind::Word(name) = token.kind {
            if is_reserved_identifier(&name) {
                Err(vec![Diagnostic {
                    span: token.span,
                    message: format!("{name} is a reserved word and cannot be an identifier"),
                }])
            } else {
                Ok((name, token.span))
            }
        } else {
            self.diagnostic("expected an identifier")
        }
    }

    fn end_line(&mut self) -> Result<(), Vec<Diagnostic>> {
        if matches!(self.current().kind, TokenKind::Newline | TokenKind::End) {
            self.skip_newlines();
            Ok(())
        } else {
            self.diagnostic("expected the end of the line")
        }
    }

    fn program(&mut self) -> Result<Program, Vec<Diagnostic>> {
        self.skip_newlines();
        self.take_word("ΠΡΟΓΡΑΜΜΑ")?;
        self.take_identifier()?;
        self.end_line()?;
        self.skip_newlines();
        let constants = self.constants_section()?;
        let declarations = self.declarations_section(&constants)?;

        self.take_word("ΑΡΧΗ")?;
        self.end_line()?;
        let statements = self.block(&["ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"])?;
        self.take_word("ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")?;
        self.end_line()?;

        let mut routines = HashMap::new();
        loop {
            self.skip_newlines();
            if matches!(self.current().kind, TokenKind::End) {
                break;
            }
            let routine = self.routine()?;
            if routines.contains_key(&routine.name) {
                return Err(vec![Diagnostic {
                    span: routine.span,
                    message: format!("duplicate subprogram {}", routine.name),
                }]);
            }
            routines.insert(routine.name.clone(), Arc::new(routine));
        }
        Ok(Program {
            constants,
            declarations,
            statements,
            routines,
        })
    }

    fn constants_section(&mut self) -> Result<Vec<Constant>, Vec<Diagnostic>> {
        if !self.word_is("ΣΤΑΘΕΡΕΣ") {
            return Ok(Vec::new());
        }
        self.advance();
        self.end_line()?;
        let mut constants = Vec::new();
        loop {
            self.skip_newlines();
            if self.word_is("ΜΕΤΑΒΛΗΤΕΣ") || self.word_is("ΑΡΧΗ") {
                break;
            }
            let (name, span) = self.take_identifier()?;
            self.take_symbol("=")?;
            let value = self.constant_value()?;
            self.end_line()?;
            if constants
                .iter()
                .any(|constant: &Constant| constant.name == name)
            {
                return Err(vec![Diagnostic {
                    span,
                    message: format!("duplicate constant {name}"),
                }]);
            }
            constants.push(Constant { name, value, span });
        }
        Ok(constants)
    }

    fn constant_value(&mut self) -> Result<Value, Vec<Diagnostic>> {
        let negative = if self.symbol_is("-") {
            self.advance();
            true
        } else if self.symbol_is("+") {
            self.advance();
            false
        } else {
            false
        };
        let token = self.advance();
        match token.kind {
            TokenKind::Number(number) => {
                let value = self.numeric_literal(number, token.span)?;
                if negative {
                    match value {
                        Value::Integer(value) => {
                            value.checked_neg().map(Value::Integer).ok_or_else(|| {
                                vec![Diagnostic {
                                    span: token.span,
                                    message: "constant value is out of range".to_owned(),
                                }]
                            })
                        }
                        Value::Real(value) => Ok(Value::Real(-value)),
                        _ => unreachable!(),
                    }
                } else {
                    Ok(value)
                }
            }
            TokenKind::Text(value) if !negative => Ok(Value::Character(value)),
            TokenKind::Word(value) if !negative && value == "ΑΛΗΘΗΣ" => {
                Ok(Value::Logical(true))
            }
            TokenKind::Word(value) if !negative && value == "ΨΕΥΔΗΣ" => {
                Ok(Value::Logical(false))
            }
            _ => self.diagnostic("a symbolic constant must have a literal value"),
        }
    }

    fn numeric_literal(&mut self, number: String, span: Span) -> Result<Value, Vec<Diagnostic>> {
        let mut normalized = number;
        if self.comma_decimal && !normalized.contains('.') && self.symbol_is(",") {
            let comma = self.current().span;
            if let Some(Token {
                kind: TokenKind::Number(fraction),
                span: fraction_span,
            }) = self.tokens.get(self.index + 1).cloned()
            {
                let integer_end = span.column + normalized.len();
                if comma.line == span.line
                    && comma.column == integer_end
                    && fraction_span.line == comma.line
                    && fraction_span.column == comma.column + 1
                {
                    self.advance();
                    normalized.push('.');
                    normalized.push_str(&fraction);
                    self.advance();
                }
            }
        }
        if normalized.contains('.') {
            normalized
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .map(Value::Real)
                .ok_or_else(|| {
                    vec![Diagnostic {
                        span,
                        message: "numeric literal is out of range".to_owned(),
                    }]
                })
        } else {
            normalized.parse::<i64>().map(Value::Integer).map_err(|_| {
                vec![Diagnostic {
                    span,
                    message: "numeric literal is out of range".to_owned(),
                }]
            })
        }
    }

    fn declarations_section(
        &mut self,
        constants: &[Constant],
    ) -> Result<Vec<Declaration>, Vec<Diagnostic>> {
        if !self.word_is("ΜΕΤΑΒΛΗΤΕΣ") {
            return Ok(Vec::new());
        }
        self.advance();
        self.end_line()?;
        let mut declarations = Vec::new();
        loop {
            self.skip_newlines();
            if self.word_is("ΑΡΧΗ") {
                break;
            }
            let ty = match &self.current().kind {
                TokenKind::Word(name) => match name.as_str() {
                    "ΑΚΕΡΑΙΕΣ" => Type::Integer,
                    "ΠΡΑΓΜΑΤΙΚΕΣ" => Type::Real,
                    "ΧΑΡΑΚΤΗΡΕΣ" => Type::Character,
                    "ΛΟΓΙΚΕΣ" => Type::Logical,
                    _ => return self.diagnostic("expected a declared data type or ΑΡΧΗ"),
                },
                _ => return self.diagnostic("expected a declared data type or ΑΡΧΗ"),
            };
            let declaration_span = self.advance().span;
            self.take_symbol(":")?;
            loop {
                let (name, span) = self.take_identifier()?;
                let mut dimensions = Vec::new();
                if self.symbol_is("[") {
                    self.advance();
                    loop {
                        let token = self.advance();
                        let extent = match token.kind {
                            TokenKind::Number(value) => value.parse::<usize>().ok(),
                            TokenKind::Word(name) => constants.iter().find_map(|constant| {
                                if constant.name != name {
                                    return None;
                                }
                                match constant.value {
                                    Value::Integer(value) => usize::try_from(value).ok(),
                                    _ => None,
                                }
                            }),
                            _ => None,
                        }
                        .ok_or_else(|| {
                            vec![Diagnostic {
                                span: token.span,
                                message:
                                    "array extents must be positive integer literals or constants"
                                        .to_owned(),
                            }]
                        })?;
                        if extent == 0 {
                            return self.diagnostic("array extents must be positive");
                        }
                        dimensions.push(extent);
                        if self.symbol_is(",") {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.take_symbol("]")?;
                }
                declarations.push(Declaration {
                    name,
                    ty,
                    dimensions,
                    span,
                });
                if self.symbol_is(",") {
                    self.advance();
                } else {
                    break;
                }
            }
            if self.current().span.line == declaration_span.line {
                self.end_line()?;
            }
        }
        Ok(declarations)
    }

    fn routine(&mut self) -> Result<Routine, Vec<Diagnostic>> {
        self.skip_newlines();
        let keyword = self.advance();
        let kind = match keyword.kind {
            TokenKind::Word(word) if word == "ΔΙΑΔΙΚΑΣΙΑ" => RoutineKind::Procedure,
            TokenKind::Word(word) if word == "ΣΥΝΑΡΤΗΣΗ" => {
                RoutineKind::Function(Type::Integer)
            }
            _ => return self.diagnostic("expected a subprogram definition"),
        };
        let (name, span) = self.take_identifier()?;
        let mut parameters = Vec::new();
        if self.symbol_is("(") {
            self.advance();
            if !self.symbol_is(")") {
                parameters.push(self.take_identifier()?.0);
                while self.symbol_is(",") {
                    self.advance();
                    parameters.push(self.take_identifier()?.0);
                }
            }
            self.take_symbol(")")?;
        }
        let kind = if matches!(kind, RoutineKind::Function(_)) {
            self.take_symbol(":")?;
            RoutineKind::Function(self.singular_type()?)
        } else {
            kind
        };
        self.end_line()?;

        let constants = self.constants_section()?;
        let mut declarations = self.declarations_section(&constants)?;
        self.take_word("ΑΡΧΗ")?;
        self.end_line()?;

        for parameter in &parameters {
            let declaration = declarations.iter().find(|item| item.name == *parameter);
            if declaration.is_none() {
                return Err(vec![Diagnostic {
                    span,
                    message: format!("parameter {parameter} must be declared in ΜΕΤΑΒΛΗΤΕΣ"),
                }]);
            }
        }
        let mut unique_parameters = parameters.clone();
        unique_parameters.sort();
        unique_parameters.dedup();
        if unique_parameters.len() != parameters.len() {
            return Err(vec![Diagnostic {
                span,
                message: "subprogram parameter names must be unique".to_owned(),
            }]);
        }

        if let RoutineKind::Function(return_type) = kind {
            if declarations.iter().any(|item| item.name == name) {
                return Err(vec![Diagnostic {
                    span,
                    message: format!("function result name {name} is already declared"),
                }]);
            }
            declarations.push(Declaration {
                name: name.clone(),
                ty: return_type,
                dimensions: Vec::new(),
                span,
            });
        }

        let terminator = match kind {
            RoutineKind::Procedure => "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ",
            RoutineKind::Function(_) => "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ",
        };
        let statements = self.block(&[terminator])?;
        self.take_word(terminator)?;
        self.end_line()?;

        Ok(Routine {
            name,
            kind,
            parameters,
            constants,
            declarations,
            statements,
            span,
        })
    }

    fn singular_type(&mut self) -> Result<Type, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Word(word) => match word.as_str() {
                "ΑΚΕΡΑΙΑ" => {
                    self.advance();
                    Ok(Type::Integer)
                }
                "ΠΡΑΓΜΑΤΙΚΗ" => {
                    self.advance();
                    Ok(Type::Real)
                }
                "ΧΑΡΑΚΤΗΡΑΣ" => {
                    self.advance();
                    Ok(Type::Character)
                }
                "ΛΟΓΙΚΗ" => {
                    self.advance();
                    Ok(Type::Logical)
                }
                _ => self.diagnostic("expected a function result type"),
            },
            _ => self.diagnostic("expected a function result type"),
        }
    }

    fn block(&mut self, stops: &[&str]) -> Result<Vec<Statement>, Vec<Diagnostic>> {
        if self.block_depth >= 256 {
            return self.diagnostic("block nesting exceeds the 256-level parser limit");
        }
        self.block_depth += 1;
        let result = self.block_inner(stops);
        self.block_depth -= 1;
        result
    }

    fn block_inner(&mut self, stops: &[&str]) -> Result<Vec<Statement>, Vec<Diagnostic>> {
        let mut statements = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.current().kind, TokenKind::End) {
                return self.diagnostic("unexpected end of source inside a block");
            }
            if matches!(&self.current().kind, TokenKind::Word(word) if stops.contains(&word.as_str()))
            {
                return Ok(statements);
            }
            statements.push(self.statement()?);
        }
    }

    fn statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        self.skip_newlines();
        match &self.current().kind {
            TokenKind::Word(word) if word == "ΔΙΑΒΑΣΕ" => self.read_statement(),
            TokenKind::Word(word) if word == "ΓΡΑΨΕ" => self.write_statement(),
            TokenKind::Word(word) if word == "ΑΝ" => self.if_statement(),
            TokenKind::Word(word) if word == "ΕΠΙΛΕΞΕ" => self.select_statement(),
            TokenKind::Word(word) if word == "ΟΣΟ" => self.while_statement(),
            TokenKind::Word(word) if word == "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" => {
                self.repeat_statement()
            }
            TokenKind::Word(word) if word == "ΓΙΑ" => self.for_statement(),
            TokenKind::Word(word) if word == "ΚΑΛΕΣΕ" => self.call_statement(),
            TokenKind::Word(_) => self.assignment_statement(),
            _ => self.diagnostic("expected a Glossa statement"),
        }
    }

    fn read_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let mut targets = vec![self.lvalue()?];
        while self.symbol_is(",") {
            self.advance();
            targets.push(self.lvalue()?);
        }
        self.end_line()?;
        Ok(Statement::Read { targets, span })
    }

    fn write_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let mut values = vec![self.expression_without_decimal_comma(0)?];
        while self.symbol_is(",") {
            self.advance();
            values.push(self.expression_without_decimal_comma(0)?);
        }
        self.end_line()?;
        Ok(Statement::Write { values, span })
    }

    fn if_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let mut branches = Vec::new();
        let mut condition = self.expression(0)?;
        self.take_word("ΤΟΤΕ")?;
        self.end_line()?;
        let body = self.block(&["ΑΛΛΙΩΣ_ΑΝ", "ΑΛΛΙΩΣ", "ΤΕΛΟΣ_ΑΝ"])?;
        branches.push((condition, body));

        while self.word_is("ΑΛΛΙΩΣ_ΑΝ") {
            self.advance();
            condition = self.expression(0)?;
            self.take_word("ΤΟΤΕ")?;
            self.end_line()?;
            let body = self.block(&["ΑΛΛΙΩΣ_ΑΝ", "ΑΛΛΙΩΣ", "ΤΕΛΟΣ_ΑΝ"])?;
            branches.push((condition, body));
        }

        let otherwise = if self.word_is("ΑΛΛΙΩΣ") {
            self.advance();
            self.end_line()?;
            self.block(&["ΤΕΛΟΣ_ΑΝ"])?
        } else {
            Vec::new()
        };
        self.take_word("ΤΕΛΟΣ_ΑΝ")?;
        self.end_line()?;
        Ok(Statement::If {
            branches,
            otherwise,
            span,
        })
    }

    fn while_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let condition = self.expression(0)?;
        self.take_word("ΕΠΑΝΑΛΑΒΕ")?;
        self.end_line()?;
        let body = self.block(&["ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ"])?;
        self.take_word("ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ")?;
        self.end_line()?;
        Ok(Statement::While {
            condition,
            body,
            span,
        })
    }

    fn select_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let value = self.expression(0)?;
        self.end_line()?;
        let mut cases = Vec::new();
        let mut otherwise = Vec::new();

        loop {
            self.skip_newlines();
            if self.word_is("ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ") {
                break;
            }
            self.take_word("ΠΕΡΙΠΤΩΣΗ")?;
            if self.word_is("ΑΛΛΙΩΣ") {
                self.advance();
                if self.symbol_is(":") {
                    self.advance();
                }
                self.end_line()?;
                otherwise = self.block(&["ΠΕΡΙΠΤΩΣΗ", "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ"])?;
                break;
            }

            let mut alternatives = vec![self.select_alternative()?];
            while self.symbol_is(",") {
                self.advance();
                alternatives.push(self.select_alternative()?);
            }
            if self.symbol_is(":") {
                self.advance();
            }
            self.end_line()?;
            let body = self.block(&["ΠΕΡΙΠΤΩΣΗ", "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ"])?;
            cases.push((alternatives, body));
        }

        self.take_word("ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ")?;
        self.end_line()?;
        Ok(Statement::Select {
            value,
            cases,
            otherwise,
            span,
        })
    }

    fn select_alternative(&mut self) -> Result<CaseAlternative, Vec<Diagnostic>> {
        if self.word_is("ΑΠΟ") {
            self.advance();
            let start = self.expression_without_decimal_comma(0)?;
            self.take_word("ΜΕΧΡΙ")?;
            let end = self.expression_without_decimal_comma(0)?;
            return Ok(CaseAlternative::Range(start, end));
        }
        let start = self.expression_without_decimal_comma(0)?;
        if self.symbol_is("..") {
            self.advance();
            let end = self.expression_without_decimal_comma(0)?;
            Ok(CaseAlternative::Range(start, end))
        } else {
            Ok(CaseAlternative::Value(start))
        }
    }

    fn repeat_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        self.end_line()?;
        let body = self.block(&["ΜΕΧΡΙΣ_ΟΤΟΥ"])?;
        self.take_word("ΜΕΧΡΙΣ_ΟΤΟΥ")?;
        let condition = self.expression(0)?;
        self.end_line()?;
        Ok(Statement::RepeatUntil {
            body,
            condition,
            span,
        })
    }

    fn for_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let (variable, _) = self.take_identifier()?;
        self.take_word("ΑΠΟ")?;
        let start = self.expression(0)?;
        self.take_word("ΜΕΧΡΙ")?;
        let end = self.expression(0)?;
        let step = if self.word_is("ΜΕ_ΒΗΜΑ") {
            self.advance();
            self.expression(0)?
        } else {
            Expression::Literal(Value::Integer(1), span)
        };
        self.take_word("ΕΠΑΝΑΛΑΒΕ")?;
        self.end_line()?;
        let body = self.block(&["ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ"])?;
        self.take_word("ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ")?;
        self.end_line()?;
        Ok(Statement::For {
            variable,
            start,
            end,
            step,
            body,
            span,
        })
    }

    fn assignment_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let target = self.lvalue()?;
        let span = target.span;
        self.take_symbol("<-")?;
        let value = self.expression(0)?;
        self.end_line()?;
        Ok(Statement::Assign {
            target,
            value,
            span,
        })
    }

    fn call_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let (name, _) = self.take_identifier()?;
        let arguments = self.call_arguments()?;
        self.end_line()?;
        Ok(Statement::Call {
            name,
            arguments,
            span,
        })
    }

    fn call_arguments(&mut self) -> Result<Vec<Expression>, Vec<Diagnostic>> {
        if !self.symbol_is("(") {
            return Ok(Vec::new());
        }
        self.advance();
        let mut arguments = Vec::new();
        if !self.symbol_is(")") {
            arguments.push(self.expression_without_decimal_comma(0)?);
            while self.symbol_is(",") {
                self.advance();
                arguments.push(self.expression_without_decimal_comma(0)?);
            }
        }
        self.take_symbol(")")?;
        Ok(arguments)
    }

    fn lvalue(&mut self) -> Result<LValue, Vec<Diagnostic>> {
        let (name, span) = self.take_identifier()?;
        let indexes = if self.symbol_is("[") {
            self.advance();
            let mut indexes = vec![self.expression_without_decimal_comma(0)?];
            while self.symbol_is(",") {
                self.advance();
                indexes.push(self.expression_without_decimal_comma(0)?);
            }
            self.take_symbol("]")?;
            indexes
        } else {
            Vec::new()
        };
        Ok(LValue {
            name,
            indexes,
            span,
        })
    }

    fn expression(&mut self, minimum_precedence: u8) -> Result<Expression, Vec<Diagnostic>> {
        if self.expression_depth >= 256 {
            return self.diagnostic("expression nesting exceeds the 256-level parser limit");
        }
        self.expression_depth += 1;
        let result = self.expression_inner(minimum_precedence);
        self.expression_depth -= 1;
        result
    }

    fn expression_without_decimal_comma(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<Expression, Vec<Diagnostic>> {
        let previous = self.comma_decimal;
        self.comma_decimal = false;
        let result = self.expression(minimum_precedence);
        self.comma_decimal = previous;
        result
    }

    fn expression_inner(&mut self, minimum_precedence: u8) -> Result<Expression, Vec<Diagnostic>> {
        let mut left = self.prefix()?;
        loop {
            let Some((operator, precedence, right_associative)) = self.binary_operator() else {
                break;
            };
            if precedence < minimum_precedence {
                break;
            }
            let span = left.span();
            self.advance();
            let next_minimum = if right_associative {
                precedence
            } else {
                precedence + 1
            };
            let right = self.expression(next_minimum)?;
            left = Expression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn binary_operator(&self) -> Option<(String, u8, bool)> {
        match &self.current().kind {
            TokenKind::Word(word) if word == "Ή" => Some((word.clone(), 1, false)),
            TokenKind::Word(word) if word == "ΚΑΙ" => Some((word.clone(), 2, false)),
            TokenKind::Word(word) if word == "DIV" || word == "MOD" => {
                Some((word.clone(), 5, false))
            }
            TokenKind::Symbol(symbol)
                if ["=", "<>", "<", "<=", ">", ">="].contains(&symbol.as_str()) =>
            {
                Some((symbol.clone(), 3, false))
            }
            TokenKind::Symbol(symbol) if symbol == "+" || symbol == "-" => {
                Some((symbol.clone(), 4, false))
            }
            TokenKind::Symbol(symbol) if ["*", "/"].contains(&symbol.as_str()) => {
                Some((symbol.clone(), 5, false))
            }
            TokenKind::Symbol(symbol) if symbol == "^" => Some((symbol.clone(), 6, false)),
            _ => None,
        }
    }

    fn prefix(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        let token = self.advance();
        match token.kind {
            TokenKind::Number(number) => self
                .numeric_literal(number, token.span)
                .map(|value| Expression::Literal(value, token.span)),
            TokenKind::Text(value) => Ok(Expression::Literal(Value::Character(value), token.span)),
            TokenKind::Word(word) if word == "ΑΛΗΘΗΣ" => {
                Ok(Expression::Literal(Value::Logical(true), token.span))
            }
            TokenKind::Word(word) if word == "ΨΕΥΔΗΣ" => {
                Ok(Expression::Literal(Value::Logical(false), token.span))
            }
            TokenKind::Word(word) if word == "ΟΧΙ" => {
                let value = self.expression(3)?;
                Ok(Expression::Unary {
                    operator: word,
                    value: Box::new(value),
                    span: token.span,
                })
            }
            TokenKind::Symbol(symbol) if symbol == "-" || symbol == "+" => {
                let value = self.expression(6)?;
                Ok(Expression::Unary {
                    operator: symbol,
                    value: Box::new(value),
                    span: token.span,
                })
            }
            TokenKind::Symbol(symbol) if symbol == "(" => {
                let value = self.expression(0)?;
                self.take_symbol(")")?;
                Ok(value)
            }
            TokenKind::Word(name) => {
                if self.symbol_is("(") {
                    let arguments = self.call_arguments()?;
                    Ok(Expression::Call(name, arguments, token.span))
                } else if self.symbol_is("[") {
                    self.advance();
                    let mut indexes = vec![self.expression_without_decimal_comma(0)?];
                    while self.symbol_is(",") {
                        self.advance();
                        indexes.push(self.expression_without_decimal_comma(0)?);
                    }
                    self.take_symbol("]")?;
                    Ok(Expression::Index(name, indexes, token.span))
                } else {
                    Ok(Expression::Name(name, token.span))
                }
            }
            _ => Err(vec![Diagnostic {
                span: token.span,
                message: "expected an expression".to_owned(),
            }]),
        }
    }
}

pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let tokens = lex(source)?;
    Parser::new(tokens).program()
}
