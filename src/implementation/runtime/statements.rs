use super::input::parse_input;
use super::value_ops::{binary, compare, matches_type, type_name, type_name_for};
use super::*;

impl<'a> Machine<'a> {
    pub(super) fn block(
        &mut self,
        statements: &[Statement],
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        for statement in statements {
            self.statement(statement, host)?;
        }
        Ok(())
    }

    fn statement(&mut self, statement: &Statement, host: &mut impl Host) -> Result<(), RunError> {
        let span = match statement {
            Statement::Assign { span, .. }
            | Statement::Read { span, .. }
            | Statement::Write { span, .. }
            | Statement::If { span, .. }
            | Statement::Select { span, .. }
            | Statement::Call { span, .. }
            | Statement::While { span, .. }
            | Statement::RepeatUntil { span, .. }
            | Statement::For { span, .. } => *span,
        };
        self.debug_before(span, host)?;
        self.tick(span, host)?;

        match statement {
            Statement::Assign { target, value, .. } => {
                let value = self.expression(value, host)?;
                self.assign(target, value, host)
            }
            Statement::Read { targets, .. } => {
                if targets
                    .iter()
                    .any(|target| self.active_counters.iter().any(|name| name == &target.name))
                {
                    return Err(Self::error(
                        span,
                        "a counted-loop variable cannot be read into",
                    ));
                }
                let raw_values = host.read_values(targets.len()).map_err(RunError::Host)?;
                if raw_values.len() != targets.len() {
                    return Err(Self::error(
                        span,
                        format!(
                            "input host returned {} values for {} targets",
                            raw_values.len(),
                            targets.len()
                        ),
                    ));
                }
                for (target, raw) in targets.iter().zip(raw_values) {
                    let expected = self.target_type(target)?;
                    let value = parse_input(&raw, expected, target.span)?;
                    self.assign(target, value, host)?;
                }
                Ok(())
            }
            Statement::Write { values, .. } => {
                let values = values
                    .iter()
                    .map(|value| self.expression(value, host))
                    .collect::<Result<Vec<_>, _>>()?;
                host.write_values(&values).map_err(RunError::Host)
            }
            Statement::If {
                branches,
                otherwise,
                ..
            } => self.execute_if(branches, otherwise, host),
            Statement::Select {
                value,
                cases,
                otherwise,
                ..
            } => self.execute_select(value, cases, otherwise, host),
            Statement::Call {
                name, arguments, ..
            } => self.call_procedure(name, arguments, span, host),
            Statement::While {
                condition, body, ..
            } => self.execute_while(condition, body, span, host),
            Statement::RepeatUntil {
                body, condition, ..
            } => self.execute_repeat_until(body, condition, span, host),
            Statement::For {
                variable,
                start,
                end,
                step,
                body,
                ..
            } => self.execute_for(variable, start, end, step, body, span, host),
        }
    }

    fn execute_if(
        &mut self,
        branches: &[(Expression, Vec<Statement>)],
        otherwise: &[Statement],
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        for (condition, body) in branches {
            let value = self.expression(condition, host)?;
            if self.logical(value, condition.span())? {
                return self.block(body, host);
            }
        }
        self.block(otherwise, host)
    }

    fn execute_select(
        &mut self,
        value: &Expression,
        cases: &[(Vec<CaseAlternative>, Vec<Statement>)],
        otherwise: &[Statement],
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        let selected = self.expression(value, host)?;
        for (alternatives, body) in cases {
            for alternative in alternatives {
                match alternative {
                    CaseAlternative::Value(expression) => {
                        let candidate = self.expression(expression, host)?;
                        if compare(&selected, &candidate, expression.span())?
                            == std::cmp::Ordering::Equal
                        {
                            return self.block(body, host);
                        }
                    }
                    CaseAlternative::Compare(operator, expression) => {
                        let candidate = self.expression(expression, host)?;
                        if self.logical(
                            binary(operator, selected.clone(), candidate, expression.span())?,
                            expression.span(),
                        )? {
                            return self.block(body, host);
                        }
                    }
                    CaseAlternative::Range(start, end) => {
                        let lower = self.expression(start, host)?;
                        let upper = self.expression(end, host)?;
                        let in_range = compare(&selected, &lower, start.span())?
                            != std::cmp::Ordering::Less
                            && compare(&selected, &upper, end.span())?
                                != std::cmp::Ordering::Greater
                            && compare(&lower, &upper, start.span())?
                                != std::cmp::Ordering::Greater;
                        if in_range {
                            return self.block(body, host);
                        }
                    }
                }
            }
        }
        self.block(otherwise, host)
    }

    fn execute_while(
        &mut self,
        condition: &Expression,
        body: &[Statement],
        span: Span,
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        let mut first = true;
        loop {
            if !first {
                self.debug_before(span, host)?;
            }
            first = false;
            let value = self.expression(condition, host)?;
            if !self.logical(value, condition.span())? {
                break;
            }
            self.tick(span, host)?;
            self.block(body, host)?;
        }
        Ok(())
    }

    fn execute_repeat_until(
        &mut self,
        body: &[Statement],
        condition: &Expression,
        span: Span,
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        let mut first = true;
        loop {
            if !first {
                self.debug_before(span, host)?;
            }
            first = false;
            self.tick(span, host)?;
            self.block(body, host)?;
            let value = self.expression(condition, host)?;
            if self.logical(value, condition.span())? {
                break;
            }
        }
        Ok(())
    }

    fn execute_for(
        &mut self,
        variable: &str,
        start: &Expression,
        end: &Expression,
        step: &Expression,
        body: &[Statement],
        span: Span,
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        let start_value = self.expression(start, host)?;
        let end_value = self.expression(end, host)?;
        let step_value = self.expression(step, host)?;
        let target = LValue {
            name: variable.to_owned(),
            indexes: Vec::new(),
            span,
        };
        if self.active_counters.iter().any(|name| name == variable) {
            return Err(Self::error(
                span,
                "a counted-loop variable cannot be reused in a nested loop",
            ));
        }
        let ty = self.target_type(&target)?;
        let (mut current, end, step) = match ty {
            Type::Integer => (
                Value::Integer(self.integer(start_value, start.span())?),
                Value::Integer(self.integer(end_value, end.span())?),
                Value::Integer(self.integer(step_value, step.span())?),
            ),
            Type::Real => {
                let number = |value, location| match value {
                    Value::Integer(n) => Ok(Value::Real(n as f64)),
                    Value::Real(n) if n.is_finite() => Ok(Value::Real(n)),
                    _ => Err(Self::error_code(
                        DiagnosticCode::TypeMismatch,
                        location,
                        "numeric loop bounds required",
                    )),
                };
                (
                    number(start_value, start.span())?,
                    number(end_value, end.span())?,
                    number(step_value, step.span())?,
                )
            }
            _ => {
                return Err(Self::error_code(
                    DiagnosticCode::TypeMismatch,
                    span,
                    "the ΓΙΑ control variable must be numeric",
                ));
            }
        };
        let negative = compare(
            &step,
            &match ty {
                Type::Integer => Value::Integer(0),
                _ => Value::Real(0.0),
            },
            span,
        )?;
        if negative.is_eq() {
            return Err(Self::error_code(
                DiagnosticCode::LoopStep,
                span,
                "a counted-loop step cannot be zero",
            ));
        }
        self.assign(&target, current.clone(), host)?;
        let mut first = true;
        loop {
            let ordering = compare(&current, &end, span)?;
            if (negative.is_gt() && ordering.is_gt()) || (negative.is_lt() && ordering.is_lt()) {
                break;
            }
            if !first {
                self.debug_before(span, host)?;
            }
            first = false;
            self.tick(span, host)?;
            self.active_counters.push(variable.to_owned());
            let result = self.block(body, host);
            self.active_counters.pop();
            result?;
            let next = match (&current, &step) {
                (Value::Integer(current), Value::Integer(step)) => Value::Integer(
                    current
                        .checked_add(*step)
                        .ok_or_else(|| Self::error(span, "counted-loop variable overflowed"))?,
                ),
                (Value::Real(current), Value::Real(step)) => {
                    let next = current + step;
                    if !next.is_finite() || next == *current {
                        return Err(Self::error(span, "counted-loop variable cannot advance"));
                    }
                    Value::Real(next)
                }
                _ => unreachable!(),
            };
            current = next;
            self.assign(&target, current.clone(), host)?;
        }
        Ok(())
    }

    fn target_type(&self, target: &LValue) -> Result<Type, RunError> {
        if let Some(cell) = self.cells.get(&target.name) {
            Ok(cell.ty)
        } else if self.contains_constant(&target.name) {
            Err(Self::error_code(
                DiagnosticCode::TypeMismatch,
                target.span,
                format!("constant {} cannot be assigned", target.name),
            ))
        } else {
            Err(Self::error_code(
                DiagnosticCode::UnknownVariable,
                target.span,
                format!("unknown variable {}", target.name),
            ))
        }
    }

    pub(super) fn indexes(
        &mut self,
        expressions: &[Expression],
        host: &mut impl Host,
    ) -> Result<Vec<usize>, RunError> {
        let mut indexes = Vec::with_capacity(expressions.len());
        for expression in expressions {
            let value = self.expression(expression, host)?;
            let index = self.integer(value, expression.span())?;
            indexes.push(usize::try_from(index).map_err(|_| {
                Self::error_code(
                    DiagnosticCode::ArrayIndex,
                    expression.span(),
                    "array index must be positive",
                )
            })?);
        }
        Ok(indexes)
    }

    fn assign(
        &mut self,
        target: &LValue,
        value: Value,
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        let indexes = self.indexes(&target.indexes, host)?;
        self.assign_resolved(&target.name, &indexes, value, target.span)
    }

    pub(super) fn assign_resolved(
        &mut self,
        name: &str,
        indexes: &[usize],
        value: Value,
        span: Span,
    ) -> Result<(), RunError> {
        if self.active_counters.iter().any(|counter| counter == name) {
            return Err(Self::error(
                span,
                format!("counted-loop variable {name} cannot be modified in its body"),
            ));
        }
        if self.contains_constant(name) {
            return Err(Self::error_code(
                DiagnosticCode::TypeMismatch,
                span,
                format!("constant {name} cannot be assigned"),
            ));
        }
        let cell = self.cells.get_mut(name).ok_or_else(|| {
            Self::error_code(
                DiagnosticCode::UnknownVariable,
                span,
                format!("unknown variable {name}"),
            )
        })?;
        let offset = cell.offset(indexes, span).map_err(RunError::Runtime)?;
        if !matches_type(cell.ty, &value) {
            return Err(Self::error_code(
                DiagnosticCode::TypeMismatch,
                span,
                format!(
                    "value of type {} cannot be assigned to {}",
                    type_name(&value),
                    type_name_for(cell.ty)
                ),
            ));
        }
        cell.values[offset] = Some(value);
        Ok(())
    }

    pub(super) fn assign_array_resolved(
        &mut self,
        target: &OutputTarget,
        value: Cell,
    ) -> Result<(), RunError> {
        if !target.whole_array || !target.indexes.is_empty() {
            return Err(Self::error_code(
                DiagnosticCode::Arguments,
                target.span,
                "array output requires an array variable",
            ));
        }
        if self.contains_constant(&target.name) {
            return Err(Self::error_code(
                DiagnosticCode::TypeMismatch,
                target.span,
                format!("constant {} cannot be assigned", target.name),
            ));
        }
        let cell = self.cells.get_mut(&target.name).ok_or_else(|| {
            Self::error_code(
                DiagnosticCode::UnknownVariable,
                target.span,
                format!("unknown array {}", target.name),
            )
        })?;
        if cell.ty != value.ty || cell.dimensions != value.dimensions {
            return Err(Self::error_code(
                DiagnosticCode::Arguments,
                target.span,
                "returned array type or dimensions do not match the actual argument",
            ));
        }
        *cell = value;
        Ok(())
    }

    pub(super) fn get_resolved(
        &self,
        name: &str,
        indexes: &[usize],
        span: Span,
    ) -> Result<Value, RunError> {
        if let Some(cell) = self.cells.get(name) {
            let offset = cell.offset(indexes, span).map_err(RunError::Runtime)?;
            return cell.values[offset].clone().ok_or_else(|| {
                Self::error_code(
                    DiagnosticCode::Uninitialized,
                    span,
                    format!("variable {name} is uninitialized"),
                )
            });
        }
        if indexes.is_empty() {
            if let Some(value) = self.constant(name) {
                return Ok(value.clone());
            }
        }
        Err(Self::error_code(
            DiagnosticCode::UnknownVariable,
            span,
            format!("unknown variable or constant {name}"),
        ))
    }

    pub(super) fn get(
        &mut self,
        name: &str,
        expressions: &[Expression],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        let indexes = self.indexes(expressions, host)?;
        self.get_resolved(name, &indexes, span)
    }
}
