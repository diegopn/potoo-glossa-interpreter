use super::value_ops::{binary, builtin, is_builtin};
use super::*;

impl<'a> Machine<'a> {
    pub(super) fn expression(
        &mut self,
        expression: &Expression,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        match expression {
            Expression::Literal(value, _) => Ok(value.clone()),
            Expression::Name(name, span) => {
                if self.cells.contains_key(name) || self.contains_constant(name) {
                    self.get(name, &[], *span, host)
                } else if self
                    .routines
                    .get(name)
                    .is_some_and(|routine| matches!(routine.kind, RoutineKind::Function(_)))
                {
                    self.call_function(name, &[], *span, host)
                } else {
                    Err(Self::error_code(
                        DiagnosticCode::UnknownVariable,
                        *span,
                        format!("unknown variable or constant {name}"),
                    ))
                }
            }
            Expression::Index(name, indexes, span) => self.get(name, indexes, *span, host),
            Expression::Call(name, arguments, span) => {
                if is_builtin(name) {
                    let mut values = Vec::with_capacity(arguments.len());
                    for argument in arguments {
                        values.push(self.expression(argument, host)?);
                    }
                    builtin(name, &values, *span)
                } else {
                    let values = self.evaluate_arguments(arguments, false, host)?;
                    self.call_function(name, &values, *span, host)
                }
            }
            Expression::Unary {
                operator,
                value,
                span,
            } => {
                let value = self.expression(value, host)?;
                match operator.as_str() {
                    "ΟΧΙ" => Ok(Value::Logical(!self.logical(value, *span)?)),
                    "+" => match value {
                        Value::Integer(_) | Value::Real(_) => Ok(value),
                        _ => Err(Self::error_code(
                            DiagnosticCode::TypeMismatch,
                            *span,
                            "unary + requires a numeric value",
                        )),
                    },
                    "-" => match value {
                        Value::Integer(value) => value
                            .checked_neg()
                            .map(Value::Integer)
                            .ok_or_else(|| Self::error(*span, "integer negation overflowed")),
                        Value::Real(value) => Ok(Value::Real(-value)),
                        _ => Err(Self::error_code(
                            DiagnosticCode::TypeMismatch,
                            *span,
                            "unary - requires a numeric value",
                        )),
                    },
                    _ => Err(Self::error(*span, "unknown unary operator")),
                }
            }
            Expression::Binary {
                operator,
                left,
                right,
                span,
            } => {
                let left_value = self.expression(left, host)?;
                if (operator == "ΚΑΙ" || operator == "Ή") && !self.is_logical_expression(right)
                {
                    return Err(Self::error_code(
                        DiagnosticCode::TypeMismatch,
                        *span,
                        "logical operators require logical values",
                    ));
                }
                if operator == "ΚΑΙ" && !self.logical(left_value.clone(), *span)? {
                    return Ok(Value::Logical(false));
                }
                if operator == "Ή" && self.logical(left_value.clone(), *span)? {
                    return Ok(Value::Logical(true));
                }
                let right_value = self.expression(right, host)?;
                binary(operator, left_value, right_value, *span)
            }
        }
    }

    fn is_logical_expression(&self, expression: &Expression) -> bool {
        match expression {
            Expression::Literal(Value::Logical(_), _) => true,
            Expression::Name(name, _) => {
                self.cells
                    .get(name)
                    .is_some_and(|cell| cell.ty == Type::Logical)
                    || matches!(self.constant(name), Some(Value::Logical(_)))
                    || self.routines.get(name).is_some_and(|routine| {
                        matches!(routine.kind, RoutineKind::Function(Type::Logical))
                    })
            }
            Expression::Index(name, _, _) => self
                .cells
                .get(name)
                .is_some_and(|cell| cell.ty == Type::Logical),
            Expression::Call(name, _, _) => self.routines.get(name).is_some_and(|routine| {
                matches!(routine.kind, RoutineKind::Function(Type::Logical))
            }),
            Expression::Unary {
                operator, value, ..
            } => operator == "ΟΧΙ" && self.is_logical_expression(value),
            Expression::Binary {
                operator,
                left,
                right,
                ..
            } => match operator.as_str() {
                "ΚΑΙ" | "Ή" => {
                    self.is_logical_expression(left) && self.is_logical_expression(right)
                }
                "=" | "<>" | "<" | "<=" | ">" | ">=" => true,
                _ => false,
            },
            _ => false,
        }
    }

    pub(super) fn logical(&self, value: Value, span: Span) -> Result<bool, RunError> {
        match value {
            Value::Logical(value) => Ok(value),
            _ => Err(Self::error_code(
                DiagnosticCode::TypeMismatch,
                span,
                "condition must have logical type",
            )),
        }
    }

    pub(super) fn integer(&self, value: Value, span: Span) -> Result<i64, RunError> {
        match value {
            Value::Integer(value) => Ok(value),
            _ => Err(Self::error_code(
                DiagnosticCode::TypeMismatch,
                span,
                "integer value required",
            )),
        }
    }
}
