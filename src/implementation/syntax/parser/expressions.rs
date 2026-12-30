use super::*;

const MAX_EXPRESSION_DEPTH: usize = 48;
const MAX_EXPRESSION_PARSER_DEPTH: usize = 16;

fn expression_depth_exceeds(root: &Expression) -> bool {
    let mut pending = vec![(root, 1)];
    while let Some((expression, depth)) = pending.pop() {
        if depth > MAX_EXPRESSION_DEPTH {
            return true;
        }
        match expression {
            Expression::Index(_, arguments, _) | Expression::Call(_, arguments, _) => {
                pending.extend(arguments.iter().map(|argument| (argument, depth + 1)));
            }
            Expression::Unary { value, .. } => pending.push((value, depth + 1)),
            Expression::Binary { left, right, .. } => {
                pending.push((left, depth + 1));
                pending.push((right, depth + 1));
            }
            _ => {}
        }
    }
    false
}

impl Parser {
    fn checked_expression(&self, expression: Expression) -> Result<Expression, Vec<Diagnostic>> {
        if expression_depth_exceeds(&expression) {
            Err(vec![Diagnostic {
                code: crate::DiagnosticCode::ExpectedSyntax,
                kind: crate::DiagnosticKind::Syntax,
                span: expression.span(),
                message: "expression nesting exceeds the 48-level limit".to_owned(),
            }])
        } else {
            Ok(expression)
        }
    }

    pub(super) fn expression(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<Expression, Vec<Diagnostic>> {
        if self.expression_depth >= MAX_EXPRESSION_PARSER_DEPTH {
            return self.diagnostic(format!(
                "expression parser nesting exceeds the {MAX_EXPRESSION_PARSER_DEPTH}-level limit"
            ));
        }
        self.expression_depth += 1;
        let result = self.expression_inner(minimum_precedence);
        self.expression_depth -= 1;
        result
    }

    pub(super) fn expression_without_decimal_comma(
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
            if self.symbol_is("+") || self.symbol_is("-") {
                return self.diagnostic(
                    "parenthesize a signed operand after a binary operator, for example 3 + (-2)",
                );
            }
            let right = self.expression(next_minimum)?;
            left = self.checked_expression(Expression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
                span,
            })?;
        }
        self.checked_expression(left)
    }

    pub(super) fn comma_decimal_fraction_follows(&self) -> bool {
        self.comma_decimal
            && self.tokens.get(self.index + 1).is_some_and(|next| {
                matches!(&next.kind, TokenKind::Symbol(symbol) if symbol == ",")
                    && next.span.line == self.current().span.line
                    && next.span.column == self.current().span.column + 19
            })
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
                if symbol == "-"
                    && matches!(&self.current().kind, TokenKind::Number(number) if number == "9223372036854775808")
                    && !self.comma_decimal_fraction_follows()
                {
                    self.advance();
                    return Ok(Expression::Literal(Value::Integer(i64::MIN), token.span));
                }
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
                code: crate::DiagnosticCode::ExpectedExpression,
                kind: crate::DiagnosticKind::Syntax,
                span: token.span,
                message: "expected an expression".to_owned(),
            }]),
        }
    }
}
