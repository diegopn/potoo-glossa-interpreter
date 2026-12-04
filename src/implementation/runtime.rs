pub trait Host {
    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>>;
    fn write_values(&mut self, values: &[Value]) -> io::Result<()>;
}

#[derive(Debug)]
pub struct RuntimeError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug)]
pub enum RunError {
    Parse(Vec<Diagnostic>),
    Runtime(RuntimeError),
    Host(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(diagnostics) => {
                for (index, diagnostic) in diagnostics.iter().enumerate() {
                    if index > 0 {
                        f.write_str("\n")?;
                    }
                    write!(f, "{diagnostic}")?;
                }
                Ok(())
            }
            Self::Runtime(error) => write!(f, "{error}"),
            Self::Host(error) => write!(f, "host input/output failed: {error}"),
        }
    }
}

impl std::error::Error for RunError {}

pub fn run(source: &str, host: &mut impl Host) -> Result<(), RunError> {
    let program = parse(source).map_err(RunError::Parse)?;
    execute(&program, host)
}

pub fn execute(program: &Program, host: &mut impl Host) -> Result<(), RunError> {
    Machine::new(program)?.block(&program.statements, host)
}

#[derive(Clone)]
struct OutputTarget {
    name: String,
    indexes: Vec<usize>,
    whole_array: bool,
    span: Span,
}

struct RuntimeArgument {
    value: Option<Value>,
    array: Option<Cell>,
    output: Option<OutputTarget>,
}

enum ReturnedArgument {
    Scalar(OutputTarget, Value),
    Array(OutputTarget, Cell),
}

#[derive(Clone, Debug)]
struct Cell {
    ty: Type,
    dimensions: Vec<usize>,
    values: Vec<Option<Value>>,
}

impl Cell {
    fn new(declaration: &Declaration) -> Result<Self, RuntimeError> {
        let count = declaration
            .dimensions
            .iter()
            .try_fold(1usize, |total, dimension| total.checked_mul(*dimension))
            .ok_or_else(|| RuntimeError {
                span: declaration.span,
                message: "array size exceeds addressable memory".to_owned(),
            })?;
        if count > 1_000_000 {
            return Err(RuntimeError {
                span: declaration.span,
                message: "array exceeds the interpreter's one-million-cell limit".to_owned(),
            });
        }
        Ok(Self {
            ty: declaration.ty,
            dimensions: declaration.dimensions.clone(),
            values: vec![None; count],
        })
    }

    fn offset(&self, indexes: &[usize], span: Span) -> Result<usize, RuntimeError> {
        if self.dimensions.is_empty() {
            if indexes.is_empty() {
                return Ok(0);
            }
            return Err(RuntimeError {
                span,
                message: "a scalar variable cannot be indexed".to_owned(),
            });
        }
        if indexes.len() != self.dimensions.len() {
            return Err(RuntimeError {
                span,
                message: format!(
                    "expected {} array index(es), received {}",
                    self.dimensions.len(),
                    indexes.len()
                ),
            });
        }
        let mut offset = 0usize;
        for (index, dimension) in indexes.iter().zip(&self.dimensions) {
            if *index == 0 || *index > *dimension {
                return Err(RuntimeError {
                    span,
                    message: format!("array index {index} is outside 1..={dimension}"),
                });
            }
            offset = offset
                .checked_mul(*dimension)
                .and_then(|value| value.checked_add(index - 1))
                .ok_or_else(|| RuntimeError {
                    span,
                    message: "array index calculation overflowed".to_owned(),
                })?;
        }
        Ok(offset)
    }
}

struct Machine<'a> {
    cells: HashMap<String, Cell>,
    constants: HashMap<String, Value>,
    global_constants: HashMap<String, Value>,
    routines: &'a HashMap<String, Arc<Routine>>,
    steps: usize,
    call_depth: usize,
    allocated_cells: usize,
}

impl<'a> Machine<'a> {
    fn new(program: &'a Program) -> Result<Self, RunError> {
        let mut cells = HashMap::new();
        let mut count = 0usize;
        let mut constants = HashMap::new();
        for constant in &program.constants {
            if constants
                .insert(constant.name.clone(), constant.value.clone())
                .is_some()
            {
                return Err(RunError::Runtime(RuntimeError {
                    span: constant.span,
                    message: format!("duplicate constant {}", constant.name),
                }));
            }
        }
        for declaration in &program.declarations {
            if cells.contains_key(&declaration.name) || constants.contains_key(&declaration.name) {
                return Err(RunError::Runtime(RuntimeError {
                    span: declaration.span,
                    message: format!("duplicate or conflicting declaration {}", declaration.name),
                }));
            }
            let cell = Cell::new(declaration).map_err(RunError::Runtime)?;
            count = count.saturating_add(cell.values.len());
            if count > 1_000_000 {
                return Err(RunError::Runtime(RuntimeError {
                    span: declaration.span,
                    message: "program exceeds the interpreter's one-million-cell limit".to_owned(),
                }));
            }
            cells.insert(declaration.name.clone(), cell);
        }
        Ok(Self {
            cells,
            global_constants: constants.clone(),
            constants,
            routines: &program.routines,
            steps: 0,
            call_depth: 0,
            allocated_cells: count,
        })
    }

    fn error(span: Span, message: impl Into<String>) -> RunError {
        RunError::Runtime(RuntimeError {
            span,
            message: message.into(),
        })
    }

    fn tick(&mut self, span: Span) -> Result<(), RunError> {
        self.steps += 1;
        if self.steps > 1_000_000 {
            return Err(Self::error(
                span,
                "execution exceeded the one-million-step safety limit",
            ));
        }
        Ok(())
    }

    fn block(&mut self, statements: &[Statement], host: &mut impl Host) -> Result<(), RunError> {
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
        self.tick(span)?;

        match statement {
            Statement::Assign { target, value, .. } => {
                let value = self.expression(value, host)?;
                self.assign(target, value, host)
            }
            Statement::Read { targets, .. } => {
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
            } => {
                for (condition, body) in branches {
                    let value = self.expression(condition, host)?;
                    if self.logical(value, condition.span())? {
                        return self.block(body, host);
                    }
                }
                self.block(otherwise, host)
            }
            Statement::Select {
                value,
                cases,
                otherwise,
                ..
            } => {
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
            Statement::Call {
                name, arguments, ..
            } => self.call_procedure(name, arguments, span, host),
            Statement::While {
                condition, body, ..
            } => {
                loop {
                    let value = self.expression(condition, host)?;
                    if !self.logical(value, condition.span())? {
                        break;
                    }
                    self.tick(span)?;
                    self.block(body, host)?;
                }
                Ok(())
            }
            Statement::RepeatUntil {
                body, condition, ..
            } => {
                loop {
                    self.tick(span)?;
                    self.block(body, host)?;
                    let value = self.expression(condition, host)?;
                    if self.logical(value, condition.span())? {
                        break;
                    }
                }
                Ok(())
            }
            Statement::For {
                variable,
                start,
                end,
                step,
                body,
                ..
            } => {
                let start_value = self.expression(start, host)?;
                let start = self.integer(start_value, start.span())?;
                let end_value = self.expression(end, host)?;
                let end = self.integer(end_value, end.span())?;
                let step_value = self.expression(step, host)?;
                let step = self.integer(step_value, step.span())?;
                if step == 0 {
                    return Err(Self::error(span, "a counted-loop step cannot be zero"));
                }
                let target = LValue {
                    name: variable.clone(),
                    indexes: Vec::new(),
                    span,
                };
                if self.target_type(&target)? != Type::Integer {
                    return Err(Self::error(
                        span,
                        "the ΓΙΑ control variable must be integer",
                    ));
                }
                let mut current = start;
                while (step > 0 && current <= end) || (step < 0 && current >= end) {
                    self.tick(span)?;
                    self.assign(&target, Value::Integer(current), host)?;
                    self.block(body, host)?;
                    current = current
                        .checked_add(step)
                        .ok_or_else(|| Self::error(span, "counted-loop variable overflowed"))?;
                }
                Ok(())
            }
        }
    }

    fn target_type(&self, target: &LValue) -> Result<Type, RunError> {
        if let Some(cell) = self.cells.get(&target.name) {
            Ok(cell.ty)
        } else if self.constants.contains_key(&target.name) {
            Err(Self::error(
                target.span,
                format!("constant {} cannot be assigned", target.name),
            ))
        } else {
            Err(Self::error(
                target.span,
                format!("unknown variable {}", target.name),
            ))
        }
    }

    fn indexes(
        &mut self,
        expressions: &[Expression],
        host: &mut impl Host,
    ) -> Result<Vec<usize>, RunError> {
        let mut indexes = Vec::with_capacity(expressions.len());
        for expression in expressions {
            let value = self.expression(expression, host)?;
            let index = self.integer(value, expression.span())?;
            indexes.push(
                usize::try_from(index)
                    .map_err(|_| Self::error(expression.span(), "array index must be positive"))?,
            );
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

    fn assign_resolved(
        &mut self,
        name: &str,
        indexes: &[usize],
        value: Value,
        span: Span,
    ) -> Result<(), RunError> {
        if self.constants.contains_key(name) {
            return Err(Self::error(
                span,
                format!("constant {name} cannot be assigned"),
            ));
        }
        let cell = self
            .cells
            .get_mut(name)
            .ok_or_else(|| Self::error(span, format!("unknown variable {name}")))?;
        let offset = cell.offset(indexes, span).map_err(RunError::Runtime)?;
        if !matches_type(cell.ty, &value) {
            return Err(Self::error(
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

    fn assign_array_resolved(
        &mut self,
        target: &OutputTarget,
        value: Cell,
    ) -> Result<(), RunError> {
        if !target.whole_array || !target.indexes.is_empty() {
            return Err(Self::error(
                target.span,
                "array output requires an array variable",
            ));
        }
        if self.constants.contains_key(&target.name) {
            return Err(Self::error(
                target.span,
                format!("constant {} cannot be assigned", target.name),
            ));
        }
        let cell = self
            .cells
            .get_mut(&target.name)
            .ok_or_else(|| Self::error(target.span, format!("unknown array {}", target.name)))?;
        if cell.ty != value.ty || cell.dimensions != value.dimensions {
            return Err(Self::error(
                target.span,
                "returned array type or dimensions do not match the actual argument",
            ));
        }
        *cell = value;
        Ok(())
    }

    fn get_resolved(&self, name: &str, indexes: &[usize], span: Span) -> Result<Value, RunError> {
        if let Some(cell) = self.cells.get(name) {
            let offset = cell.offset(indexes, span).map_err(RunError::Runtime)?;
            return cell.values[offset]
                .clone()
                .ok_or_else(|| Self::error(span, format!("variable {name} is uninitialized")));
        }
        if indexes.is_empty() {
            if let Some(value) = self.constants.get(name) {
                return Ok(value.clone());
            }
        }
        Err(Self::error(
            span,
            format!("unknown variable or constant {name}"),
        ))
    }

    fn get(
        &mut self,
        name: &str,
        expressions: &[Expression],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        let indexes = self.indexes(expressions, host)?;
        self.get_resolved(name, &indexes, span)
    }

    fn expression(
        &mut self,
        expression: &Expression,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        match expression {
            Expression::Literal(value, _) => Ok(value.clone()),
            Expression::Name(name, span) => {
                if self.cells.contains_key(name) || self.constants.contains_key(name) {
                    self.get(name, &[], *span, host)
                } else if self
                    .routines
                    .get(name)
                    .is_some_and(|routine| matches!(routine.kind, RoutineKind::Function(_)))
                {
                    self.call_function(name, &[], *span, host)
                } else {
                    Err(Self::error(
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
                    let values = self.evaluate_arguments(arguments, host)?;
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
                        _ => Err(Self::error(*span, "unary + requires a numeric value")),
                    },
                    "-" => match value {
                        Value::Integer(value) => value
                            .checked_neg()
                            .map(Value::Integer)
                            .ok_or_else(|| Self::error(*span, "integer negation overflowed")),
                        Value::Real(value) => Ok(Value::Real(-value)),
                        _ => Err(Self::error(*span, "unary - requires a numeric value")),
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

    fn call_procedure(
        &mut self,
        name: &str,
        expressions: &[Expression],
        span: Span,
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        let routine = self
            .routines
            .get(name)
            .cloned()
            .ok_or_else(|| Self::error(span, format!("unknown procedure {name}")))?;
        if routine.kind != RoutineKind::Procedure {
            return Err(Self::error(span, format!("{name} is not a procedure")));
        }
        let arguments = self.evaluate_arguments(expressions, host)?;
        self.invoke(&routine, &arguments, span, host).map(|_| ())
    }

    fn call_function(
        &mut self,
        name: &str,
        arguments: &[RuntimeArgument],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        let routine = self
            .routines
            .get(name)
            .cloned()
            .ok_or_else(|| Self::error(span, format!("unknown function {name}")))?;
        if !matches!(routine.kind, RoutineKind::Function(_)) {
            return Err(Self::error(span, format!("{name} is not a function")));
        }
        self.invoke(&routine, &arguments, span, host)?
            .ok_or_else(|| Self::error(span, format!("function {name} returned no value")))
    }

    fn evaluate_arguments(
        &mut self,
        expressions: &[Expression],
        host: &mut impl Host,
    ) -> Result<Vec<RuntimeArgument>, RunError> {
        let mut arguments = Vec::with_capacity(expressions.len());
        for expression in expressions {
            match expression {
                Expression::Name(name, span) if self.cells.contains_key(name) => {
                    let cell = self.cells.get(name).expect("checked above");
                    if cell.dimensions.is_empty() {
                        arguments.push(RuntimeArgument {
                            value: Some(self.get_resolved(name, &[], *span)?),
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
                    let value = self.get_resolved(name, &indexes, *span)?;
                    arguments.push(RuntimeArgument {
                        value: Some(value),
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
            return Err(Self::error(
                span,
                format!(
                    "{} expects {} argument(s), received {}",
                    routine.name,
                    routine.parameters.len(),
                    arguments.len()
                ),
            ));
        }

        let mut frame = HashMap::new();
        let mut frame_cells = 0usize;
        for declaration in &routine.declarations {
            if frame.contains_key(&declaration.name) {
                return Err(Self::error(
                    declaration.span,
                    format!("duplicate declaration {}", declaration.name),
                ));
            }
            let cell = Cell::new(declaration).map_err(RunError::Runtime)?;
            frame_cells = frame_cells.saturating_add(cell.values.len());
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
                Self::error(span, format!("parameter {parameter} is not declared"))
            })?;
            match (
                &cell.dimensions.is_empty(),
                &argument.value,
                &argument.array,
            ) {
                (true, Some(value), None) if matches_type(cell.ty, value) => {
                    cell.values[0] = Some(value.clone());
                }
                (false, None, Some(array))
                    if cell.ty == array.ty && cell.dimensions == array.dimensions =>
                {
                    *cell = array.clone();
                }
                (true, Some(value), None) => {
                    return Err(Self::error(
                        span,
                        format!(
                            "argument for {parameter} has type {}, expected {}",
                            type_name(value),
                            type_name_for(cell.ty)
                        ),
                    ));
                }
                (false, None, Some(array)) => {
                    return Err(Self::error(
                        span,
                        format!(
                            "array argument for {parameter} has type or dimensions incompatible with its declaration ({} elements, {} expected)",
                            array.values.len(),
                            cell.values.len()
                        ),
                    ));
                }
                _ => {
                    return Err(Self::error(
                        span,
                        format!("argument shape does not match parameter {parameter}"),
                    ));
                }
            }
        }

        let mut active_constants = self.global_constants.clone();
        for constant in &routine.constants {
            if frame.contains_key(&constant.name)
                || active_constants
                    .insert(constant.name.clone(), constant.value.clone())
                    .is_some()
            {
                return Err(Self::error(
                    constant.span,
                    format!("duplicate or conflicting constant {}", constant.name),
                ));
            }
        }

        let previous_cells = std::mem::replace(&mut self.cells, frame);
        let previous_constants = std::mem::replace(&mut self.constants, active_constants);
        self.allocated_cells += frame_cells;
        self.call_depth += 1;
        let execution = self.block(&routine.statements, host);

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
                            frame_cells,
                            Err(Self::error(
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
                let Some(cell) = self.cells.get(parameter) else {
                    continue;
                };
                if cell.dimensions.is_empty() {
                    if let Some(value) = cell.values.first().cloned().flatten() {
                        returned.push(ReturnedArgument::Scalar(target, value));
                    }
                } else {
                    returned.push(ReturnedArgument::Array(target, cell.clone()));
                }
            }
            returned
        } else {
            Vec::new()
        };

        self.cells = previous_cells;
        self.constants = previous_constants;
        self.allocated_cells -= frame_cells;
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
        self.allocated_cells -= frame_cells;
        self.call_depth -= 1;
        result
    }

    fn logical(&self, value: Value, span: Span) -> Result<bool, RunError> {
        match value {
            Value::Logical(value) => Ok(value),
            _ => Err(Self::error(span, "condition must have logical type")),
        }
    }

    fn integer(&self, value: Value, span: Span) -> Result<i64, RunError> {
        match value {
            Value::Integer(value) => Ok(value),
            _ => Err(Self::error(span, "integer value required")),
        }
    }
}

fn matches_type(ty: Type, value: &Value) -> bool {
    matches!(
        (ty, value),
        (Type::Integer, Value::Integer(_))
            | (Type::Real, Value::Real(_))
            | (Type::Character, Value::Character(_))
            | (Type::Logical, Value::Logical(_))
    )
}

fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Integer(_) => "integer",
        Value::Real(_) => "real",
        Value::Character(_) => "character",
        Value::Logical(_) => "logical",
    }
}

fn type_name_for(value: Type) -> &'static str {
    match value {
        Type::Integer => "integer",
        Type::Real => "real",
        Type::Character => "character",
        Type::Logical => "logical",
    }
}

fn parse_input(raw: &str, ty: Type, span: Span) -> Result<Value, RunError> {
    let invalid = || {
        Machine::error(
            span,
            format!("cannot read {raw:?} as {}", type_name_for(ty)),
        )
    };
    match ty {
        Type::Integer => raw
            .trim()
            .parse::<i64>()
            .map(Value::Integer)
            .map_err(|_| invalid()),
        Type::Real => match raw.trim().replace(',', ".").parse::<f64>() {
            Ok(value) if value.is_finite() => Ok(Value::Real(value)),
            _ => Err(invalid()),
        },
        Type::Character => Ok(Value::Character(raw.to_owned())),
        Type::Logical => match canonical(raw.trim()).as_str() {
            "ΑΛΗΘΗΣ" => Ok(Value::Logical(true)),
            "ΨΕΥΔΗΣ" => Ok(Value::Logical(false)),
            _ => Err(invalid()),
        },
    }
}

fn number(value: Value, span: Span) -> Result<f64, RunError> {
    match value {
        Value::Integer(value) => Ok(value as f64),
        Value::Real(value) => Ok(value),
        _ => Err(Machine::error(span, "numeric value required")),
    }
}

fn numeric_result(value: f64, span: Span) -> Result<Value, RunError> {
    if value.is_finite() {
        Ok(Value::Real(value))
    } else {
        Err(Machine::error(span, "numeric result is not finite"))
    }
}

fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "ΗΜ" | "ΣΥΝ" | "ΕΦ" | "Τ_Ρ" | "ΛΟΓ" | "Ε" | "Α_Μ" | "Α_Τ"
    )
}

fn builtin(name: &str, arguments: &[Value], span: Span) -> Result<Value, RunError> {
    if arguments.len() != 1 {
        return Err(Machine::error(
            span,
            format!("built-in function {name} expects one argument"),
        ));
    }
    let value = number(arguments[0].clone(), span)?;
    let result = match name {
        "ΗΜ" => value.sin(),
        "ΣΥΝ" => value.cos(),
        "ΕΦ" => value.tan(),
        "Τ_Ρ" => value.sqrt(),
        "ΛΟΓ" => value.ln(),
        "Ε" => value.exp(),
        "Α_Μ" => {
            let truncated = value.trunc();
            if truncated < i64::MIN as f64 || truncated >= i64::MAX as f64 {
                return Err(Machine::error(
                    span,
                    "integer part is outside the supported range",
                ));
            }
            return Ok(Value::Integer(truncated as i64));
        }
        "Α_Τ" => {
            if let Value::Integer(integer) = arguments[0] {
                return integer
                    .checked_abs()
                    .map(Value::Integer)
                    .ok_or_else(|| Machine::error(span, "integer absolute value overflowed"));
            }
            value.abs()
        }
        _ => return Err(Machine::error(span, format!("unknown function {name}"))),
    };
    numeric_result(result, span)
}

fn compare(left: &Value, right: &Value, span: Span) -> Result<std::cmp::Ordering, RunError> {
    match (left, right) {
        (Value::Integer(left), Value::Integer(right)) => Ok(left.cmp(right)),
        (Value::Real(left), Value::Real(right)) => left
            .partial_cmp(right)
            .ok_or_else(|| Machine::error(span, "cannot compare a non-finite real number")),
        (Value::Integer(left), Value::Real(right)) => (*left as f64)
            .partial_cmp(right)
            .ok_or_else(|| Machine::error(span, "cannot compare a non-finite real number")),
        (Value::Real(left), Value::Integer(right)) => left
            .partial_cmp(&(*right as f64))
            .ok_or_else(|| Machine::error(span, "cannot compare a non-finite real number")),
        (Value::Character(left), Value::Character(right)) => Ok(left.chars().cmp(right.chars())),
        (Value::Logical(left), Value::Logical(right)) => Ok(left.cmp(right)),
        _ => Err(Machine::error(
            span,
            "comparison requires values of compatible types",
        )),
    }
}

fn binary(operator: &str, left: Value, right: Value, span: Span) -> Result<Value, RunError> {
    use std::cmp::Ordering;

    if ["=", "<>", "<", "<=", ">", ">="].contains(&operator) {
        if matches!(left, Value::Logical(_))
            && matches!(right, Value::Logical(_))
            && !["=", "<>"].contains(&operator)
        {
            return Err(Machine::error(
                span,
                "logical values support only equality and inequality comparisons",
            ));
        }
        let ordering = compare(&left, &right, span)?;
        let result = match operator {
            "=" => ordering == Ordering::Equal,
            "<>" => ordering != Ordering::Equal,
            "<" => ordering == Ordering::Less,
            "<=" => ordering != Ordering::Greater,
            ">" => ordering == Ordering::Greater,
            ">=" => ordering != Ordering::Less,
            _ => false,
        };
        return Ok(Value::Logical(result));
    }

    if operator == "ΚΑΙ" || operator == "Ή" {
        let (Value::Logical(left), Value::Logical(right)) = (left, right) else {
            return Err(Machine::error(
                span,
                "logical operators require logical values",
            ));
        };
        return Ok(Value::Logical(if operator == "ΚΑΙ" {
            left && right
        } else {
            left || right
        }));
    }

    match (operator, left, right) {
        ("+", Value::Integer(left), Value::Integer(right)) => left
            .checked_add(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "integer addition overflowed")),
        ("-", Value::Integer(left), Value::Integer(right)) => left
            .checked_sub(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "integer subtraction overflowed")),
        ("*", Value::Integer(left), Value::Integer(right)) => left
            .checked_mul(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "integer multiplication overflowed")),
        ("DIV", Value::Integer(left), Value::Integer(right)) => left
            .checked_div(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "invalid integer division")),
        ("MOD", Value::Integer(left), Value::Integer(right)) => left
            .checked_rem(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "invalid integer remainder")),
        ("^", Value::Integer(left), Value::Integer(right))
            if (0..=u32::MAX as i64).contains(&right) =>
        {
            left.checked_pow(right as u32)
                .map(Value::Integer)
                .ok_or_else(|| Machine::error(span, "integer exponentiation overflowed"))
        }
        (operator, left, right) if ["+", "-", "*", "/", "^"].contains(&operator) => {
            let left = number(left, span)?;
            let right = number(right, span)?;
            let result = match operator {
                "+" => left + right,
                "-" => left - right,
                "*" => left * right,
                "/" if right != 0.0 => left / right,
                "/" => return Err(Machine::error(span, "division by zero")),
                "^" => left.powf(right),
                _ => unreachable!(),
            };
            numeric_result(result, span)
        }
        _ => Err(Machine::error(
            span,
            format!("operator {operator} does not accept these values"),
        )),
    }
}

pub struct ConsoleHost;

impl Host for ConsoleHost {
    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        let values = if count == 1 {
            vec![line.trim_end_matches(['\r', '\n']).to_owned()]
        } else {
            line.split_whitespace().map(str::to_owned).collect()
        };
        Ok(values)
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        let line = values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        println!("{line}");
        Ok(())
    }
}
