use super::value_ops::{matches_type, type_name, type_name_for};
use super::*;

impl<'a> Machine<'a> {
    pub(super) fn call_procedure(
        &mut self,
        name: &str,
        expressions: &[Expression],
        span: Span,
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        let routine = self.routines.get(name).cloned().ok_or_else(|| {
            Self::error_code(
                DiagnosticCode::UnknownRoutine,
                span,
                format!("unknown procedure {name}"),
            )
        })?;
        if routine.kind != RoutineKind::Procedure {
            return Err(Self::error_code(
                DiagnosticCode::UnknownRoutine,
                span,
                format!("{name} is not a procedure"),
            ));
        }
        let arguments = self.evaluate_arguments(expressions, true, host)?;
        if arguments
            .iter()
            .filter_map(|argument| argument.output.as_ref())
            .any(|target| self.active_counters.iter().any(|name| name == &target.name))
        {
            return Err(Self::error_code(
                DiagnosticCode::Arguments,
                span,
                "a counted-loop variable cannot be passed as procedure output",
            ));
        }
        self.invoke(&routine, &arguments, span, host).map(|_| ())
    }

    pub(super) fn call_function(
        &mut self,
        name: &str,
        arguments: &[RuntimeArgument],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        let routine = self.routines.get(name).cloned().ok_or_else(|| {
            Self::error_code(
                DiagnosticCode::UnknownRoutine,
                span,
                format!("unknown function {name}"),
            )
        })?;
        if !matches!(routine.kind, RoutineKind::Function(_)) {
            return Err(Self::error_code(
                DiagnosticCode::UnknownRoutine,
                span,
                format!("{name} is not a function"),
            ));
        }
        self.invoke(&routine, &arguments, span, host)?
            .ok_or_else(|| Self::error(span, format!("function {name} returned no value")))
    }

    pub(super) fn evaluate_arguments(
        &mut self,
        expressions: &[Expression],
        allow_uninitialized_output: bool,
        host: &mut impl Host,
    ) -> Result<Vec<RuntimeArgument>, RunError> {
        let mut snapshot_cells = 0usize;
        for expression in expressions {
            if let Expression::Name(name, _) = expression
                && let Some(cell) = self.cells.get(name)
                && !cell.dimensions.is_empty()
            {
                snapshot_cells = snapshot_cells.saturating_add(cell.values.len());
            }
        }
        if self.allocated_cells.saturating_add(snapshot_cells) > 1_000_000 {
            let span = expressions
                .first()
                .map_or(Span::default(), Expression::span);
            return Err(Self::error(
                span,
                "argument snapshots exceed the one-million-cell limit",
            ));
        }
        self.allocated_cells += snapshot_cells;
        let result = (|| {
            let mut arguments = Vec::with_capacity(expressions.len());
            for expression in expressions {
                match expression {
                    Expression::Name(name, span) if self.cells.contains_key(name) => {
                        let cell = self.cells.get(name).expect("checked above");
                        if cell.dimensions.is_empty() {
                            arguments.push(RuntimeArgument {
                                value: if allow_uninitialized_output {
                                    cell.values.first().cloned().flatten()
                                } else {
                                    Some(self.get_resolved(name, &[], *span)?)
                                },
                                array: None,
                                output: Some(OutputTarget {
                                    name: name.clone(),
                                    indexes: Vec::new(),
                                    whole_array: false,
                                    span: *span,
                                }),
                            });
                        } else {
                            arguments.push(RuntimeArgument {
                                value: None,
                                array: Some(cell.clone()),
                                output: Some(OutputTarget {
                                    name: name.clone(),
                                    indexes: Vec::new(),
                                    whole_array: true,
                                    span: *span,
                                }),
                            });
                        }
                    }
                    Expression::Index(name, indexes, span) => {
                        let indexes = self.indexes(indexes, host)?;
                        let value = if allow_uninitialized_output {
                            let cell = self.cells.get(name).ok_or_else(|| {
                                Self::error_code(
                                    DiagnosticCode::UnknownVariable,
                                    *span,
                                    format!("unknown variable {name}"),
                                )
                            })?;
                            let offset = cell.offset(&indexes, *span).map_err(RunError::Runtime)?;
                            cell.values[offset].clone()
                        } else {
                            Some(self.get_resolved(name, &indexes, *span)?)
                        };
                        arguments.push(RuntimeArgument {
                            value,
                            array: None,
                            output: Some(OutputTarget {
                                name: name.clone(),
                                indexes,
                                whole_array: false,
                                span: *span,
                            }),
                        });
                    }
                    _ => arguments.push(RuntimeArgument {
                        value: Some(self.expression(expression, host)?),
                        array: None,
                        output: None,
                    }),
                }
            }
            Ok(arguments)
        })();
        self.allocated_cells -= snapshot_cells;
        result
    }

    fn invoke(
        &mut self,
        routine: &Routine,
        arguments: &[RuntimeArgument],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Option<Value>, RunError> {
        if self.call_depth >= 256 {
            return Err(Self::error(span, "subprogram call depth exceeds 256"));
        }
        if arguments.len() != routine.parameters.len() {
            return Err(Self::error_code(
                DiagnosticCode::Arguments,
                span,
                format!(
                    "{} expects {} argument(s), received {}",
                    routine.name,
                    routine.parameters.len(),
                    arguments.len()
                ),
            ));
        }

        let snapshot_cells = arguments
            .iter()
            .filter_map(|argument| argument.array.as_ref())
            .map(|array| array.values.len())
            .sum::<usize>();
        let mut frame = HashMap::with_capacity(routine.declarations.len());
        let mut frame_cells = 0usize;
        for declaration in &routine.declarations {
            if frame.contains_key(&declaration.name) {
                return Err(Self::error_code(
                    DiagnosticCode::DuplicateDeclaration,
                    declaration.span,
                    format!("duplicate declaration {}", declaration.name),
                ));
            }
            let size = Cell::count(declaration).map_err(RunError::Runtime)?;
            frame_cells = frame_cells.saturating_add(size);
            if self
                .allocated_cells
                .saturating_add(frame_cells)
                .saturating_add(snapshot_cells)
                > 1_000_000
            {
                return Err(Self::error(
                    span,
                    "active program frames and arguments exceed the one-million-cell limit",
                ));
            }
            let cell = Cell::new(declaration, size).map_err(RunError::Runtime)?;
            frame.insert(declaration.name.clone(), cell);
        }
        if self.allocated_cells.saturating_add(frame_cells) > 1_000_000 {
            return Err(Self::error(
                span,
                "active program frames exceed the one-million-cell limit",
            ));
        }

        for (parameter, argument) in routine.parameters.iter().zip(arguments) {
            let cell = frame.get_mut(parameter).ok_or_else(|| {
                Self::error_code(
                    DiagnosticCode::ParameterDeclaration,
                    span,
                    format!("parameter {parameter} is not declared"),
                )
            })?;
            match (
                &cell.dimensions.is_empty(),
                &argument.value,
                &argument.array,
            ) {
                (true, Some(value), None) if matches_type(cell.ty, value) => {
                    cell.values[0] = Some(value.clone());
                }
                (true, None, None)
                    if routine.kind == RoutineKind::Procedure
                        && argument.output.as_ref().is_some_and(|target| {
                            self.cells
                                .get(&target.name)
                                .is_some_and(|actual| actual.ty == cell.ty)
                        }) => {}
                (false, None, Some(array))
                    if cell.ty == array.ty && cell.dimensions == array.dimensions =>
                {
                    cell.values.clone_from(&array.values);
                }
                (true, Some(value), None) => {
                    return Err(Self::error_code(
                        DiagnosticCode::Arguments,
                        span,
                        format!(
                            "argument for {parameter} has type {}, expected {}",
                            type_name(value),
                            type_name_for(cell.ty)
                        ),
                    ));
                }
                (false, None, Some(array)) => {
                    return Err(Self::error_code(
                        DiagnosticCode::Arguments,
                        span,
                        format!(
                            "array argument for {parameter} has type or dimensions incompatible with its declaration ({} elements, {} expected)",
                            array.values.len(),
                            cell.values.len()
                        ),
                    ));
                }
                _ => {
                    return Err(Self::error_code(
                        DiagnosticCode::Arguments,
                        span,
                        format!("argument shape does not match parameter {parameter}"),
                    ));
                }
            }
        }

        let mut active_constants = HashMap::with_capacity(routine.constants.len());
        for constant in &routine.constants {
            if frame.contains_key(&constant.name) || active_constants.contains_key(&constant.name) {
                return Err(Self::error_code(
                    DiagnosticCode::DuplicateDeclaration,
                    constant.span,
                    format!("duplicate or conflicting constant {}", constant.name),
                ));
            }
            active_constants.insert(constant.name.clone(), constant.value.clone());
        }

        if self.debugger.is_some() {
            let caller = DebugFrame {
                name: std::mem::replace(&mut self.debug_frame_name, routine.name.clone()),
                variables: self.debug_variables().into(),
            };
            self.debug_callers.push(caller);
        }
        let previous_cells = std::mem::replace(&mut self.cells, frame);
        let previous_constants = std::mem::replace(&mut self.constants, active_constants);
        self.allocated_cells += frame_cells + snapshot_cells;
        self.call_depth += 1;
        let caller_counters = std::mem::take(&mut self.active_counters);
        let execution = self.block(&routine.statements, host);
        self.active_counters = caller_counters;

        let returned = match (execution.is_ok(), routine.kind) {
            (true, RoutineKind::Function(_)) => {
                match self
                    .cells
                    .get(&routine.name)
                    .and_then(|cell| cell.values.first())
                {
                    Some(Some(value)) => Some(value.clone()),
                    _ => {
                        return self.restore_after_call(
                            previous_cells,
                            previous_constants,
                            frame_cells + snapshot_cells,
                            Err(Self::error_code(
                                DiagnosticCode::Uninitialized,
                                span,
                                format!("function {} did not assign its result", routine.name),
                            )),
                        );
                    }
                }
            }
            _ => None,
        };
        let returned_parameters = if execution.is_ok() && routine.kind == RoutineKind::Procedure {
            let mut returned = Vec::new();
            for (parameter, argument) in routine.parameters.iter().zip(arguments) {
                let Some(target) = argument.output.clone() else {
                    continue;
                };
                let Some(cell) = self.cells.remove(parameter) else {
                    continue;
                };
                if cell.dimensions.is_empty() {
                    if let Some(value) = cell.values.first().cloned().flatten() {
                        returned.push(ReturnedArgument::Scalar(target, value));
                    }
                } else {
                    returned.push(ReturnedArgument::Array(target, cell));
                }
            }
            returned
        } else {
            Vec::new()
        };

        self.cells = previous_cells;
        self.constants = previous_constants;
        self.restore_debug_caller();
        self.allocated_cells -= frame_cells + snapshot_cells;
        self.call_depth -= 1;
        execution?;
        for returned in returned_parameters {
            match returned {
                ReturnedArgument::Scalar(target, value) => {
                    self.assign_resolved(&target.name, &target.indexes, value, target.span)?;
                }
                ReturnedArgument::Array(target, cell) => {
                    self.assign_array_resolved(&target, cell)?;
                }
            }
        }
        Ok(returned)
    }

    fn restore_after_call(
        &mut self,
        cells: HashMap<String, Cell>,
        constants: HashMap<String, Value>,
        frame_cells: usize,
        result: Result<Option<Value>, RunError>,
    ) -> Result<Option<Value>, RunError> {
        self.cells = cells;
        self.constants = constants;
        self.restore_debug_caller();
        self.allocated_cells -= frame_cells;
        self.call_depth -= 1;
        result
    }

    fn restore_debug_caller(&mut self) {
        if let Some(caller) = self.debug_callers.pop() {
            self.debug_frame_name = caller.name;
        }
    }
}
