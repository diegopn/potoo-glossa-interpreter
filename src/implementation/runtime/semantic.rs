use super::value_ops::{is_builtin, type_name_for};
use super::*;

type Checked<T> = Result<T, Box<RuntimeError>>;

#[derive(Clone, Copy)]
enum Symbol<'a> {
    Variable(&'a Declaration),
    Constant(&'a Constant),
}

#[derive(Clone, Copy)]
enum ExprType {
    Known(Type),
    // An integer exponent can produce either an integer or a real.
    Numeric,
}

impl ExprType {
    fn numeric(self) -> bool {
        matches!(
            self,
            Self::Known(Type::Integer | Type::Real) | Self::Numeric
        )
    }

    fn accepts(self, expected: Type) -> bool {
        match self {
            Self::Known(ty) => ty == expected,
            Self::Numeric => matches!(expected, Type::Integer | Type::Real),
        }
    }

    fn compatible(self, other: Self) -> bool {
        (self.numeric() && other.numeric())
            || matches!((self, other), (Self::Known(a), Self::Known(b)) if a == b)
    }
}

fn value_type(value: &Value) -> Type {
    match value {
        Value::Integer(_) => Type::Integer,
        Value::Real(_) => Type::Real,
        Value::Character(_) => Type::Character,
        Value::Logical(_) => Type::Logical,
    }
}

fn error(code: DiagnosticCode, span: Span, message: impl Into<String>) -> Box<RuntimeError> {
    Box::new(RuntimeError {
        code,
        span,
        message: message.into(),
    })
}

struct Scope<'a> {
    symbols: HashMap<&'a str, Symbol<'a>>,
    routines: &'a HashMap<String, Arc<Routine>>,
    function: bool,
}

impl<'a> Scope<'a> {
    fn new(
        constants: &'a [Constant],
        declarations: &'a [Declaration],
        routines: &'a HashMap<String, Arc<Routine>>,
        function: bool,
    ) -> Checked<Self> {
        let mut symbols = HashMap::new();
        for constant in constants {
            if symbols
                .insert(constant.name.as_str(), Symbol::Constant(constant))
                .is_some()
            {
                return Err(error(
                    DiagnosticCode::DuplicateDeclaration,
                    constant.span,
                    format!("duplicate constant {}", constant.name),
                ));
            }
        }
        for declaration in declarations {
            if symbols
                .insert(declaration.name.as_str(), Symbol::Variable(declaration))
                .is_some()
            {
                return Err(error(
                    DiagnosticCode::DuplicateDeclaration,
                    declaration.span,
                    format!("duplicate or conflicting declaration {}", declaration.name),
                ));
            }
        }
        Ok(Self {
            symbols,
            routines,
            function,
        })
    }

    fn variable(&self, name: &str, span: Span) -> Checked<&Declaration> {
        match self.symbols.get(name) {
            Some(Symbol::Variable(declaration)) => Ok(declaration),
            Some(Symbol::Constant(_)) => Err(error(
                DiagnosticCode::TypeMismatch,
                span,
                format!("constant {name} cannot be assigned"),
            )),
            None => Err(error(
                DiagnosticCode::UnknownVariable,
                span,
                format!("unknown variable {name}"),
            )),
        }
    }

    fn indexes(
        &self,
        declaration: &Declaration,
        indexes: &[Expression],
        span: Span,
    ) -> Checked<()> {
        if declaration.dimensions.len() != indexes.len() {
            return Err(error(
                DiagnosticCode::ArrayIndex,
                span,
                format!(
                    "expected {} array index(es), received {}",
                    declaration.dimensions.len(),
                    indexes.len()
                ),
            ));
        }
        for index in indexes {
            if !self.expression(index)?.accepts(Type::Integer) {
                return Err(error(
                    DiagnosticCode::TypeMismatch,
                    index.span(),
                    "integer value required",
                ));
            }
        }
        Ok(())
    }

    fn target(&self, target: &LValue, counters: &[String]) -> Checked<Type> {
        if counters.contains(&target.name) {
            return Err(error(
                DiagnosticCode::TypeMismatch,
                target.span,
                format!(
                    "counted-loop variable {} cannot be modified in its body",
                    target.name
                ),
            ));
        }
        let declaration = self.variable(&target.name, target.span)?;
        self.indexes(declaration, &target.indexes, target.span)?;
        Ok(declaration.ty)
    }

    fn integer_constant(&self, expression: &Expression) -> Option<i64> {
        match expression {
            Expression::Literal(Value::Integer(value), _) => Some(*value),
            Expression::Name(name, _) => match self.symbols.get(name.as_str()) {
                Some(Symbol::Constant(Constant {
                    value: Value::Integer(value),
                    ..
                })) => Some(*value),
                _ => None,
            },
            Expression::Unary {
                operator, value, ..
            } if operator == "+" => self.integer_constant(value),
            Expression::Unary {
                operator, value, ..
            } if operator == "-" => self.integer_constant(value)?.checked_neg(),
            _ => None,
        }
    }

    fn expression(&self, expression: &Expression) -> Checked<ExprType> {
        use ExprType::{Known, Numeric};
        match expression {
            Expression::Literal(value, _) => Ok(Known(value_type(value))),
            Expression::Name(name, span) => match self.symbols.get(name.as_str()) {
                Some(Symbol::Variable(declaration)) => {
                    self.indexes(declaration, &[], *span)?;
                    Ok(Known(declaration.ty))
                }
                Some(Symbol::Constant(constant)) => Ok(Known(value_type(&constant.value))),
                None if !self.routines.contains_key(name) => Err(error(
                    DiagnosticCode::UnknownVariable,
                    *span,
                    format!("unknown variable or constant {name}"),
                )),
                None => match self.call(name, &[], false, *span, &[])? {
                    RoutineKind::Function(ty) => Ok(Known(ty)),
                    RoutineKind::Procedure => unreachable!(),
                },
            },
            Expression::Index(name, indexes, span) => {
                let Some(Symbol::Variable(declaration)) = self.symbols.get(name.as_str()) else {
                    return Err(error(
                        DiagnosticCode::UnknownVariable,
                        *span,
                        format!("unknown variable {name}"),
                    ));
                };
                self.indexes(declaration, indexes, *span)?;
                Ok(Known(declaration.ty))
            }
            Expression::Call(name, arguments, span) if is_builtin(name) => {
                if arguments.len() != 1 {
                    return Err(error(
                        DiagnosticCode::Arguments,
                        *span,
                        format!("built-in function {name} expects one argument"),
                    ));
                }
                let argument = self.expression(&arguments[0])?;
                if !argument.numeric() {
                    return Err(error(
                        DiagnosticCode::TypeMismatch,
                        arguments[0].span(),
                        "numeric value required",
                    ));
                }
                Ok(match name.as_str() {
                    "Α_Μ" => Known(Type::Integer),
                    "Α_Τ" => argument,
                    _ => Known(Type::Real),
                })
            }
            Expression::Call(name, arguments, span) => {
                match self.call(name, arguments, false, *span, &[])? {
                    RoutineKind::Function(ty) => Ok(Known(ty)),
                    RoutineKind::Procedure => unreachable!(),
                }
            }
            Expression::Unary {
                operator,
                value,
                span,
            } => {
                let ty = self.expression(value)?;
                if operator == "ΟΧΙ" {
                    if !ty.accepts(Type::Logical) {
                        return Err(error(
                            DiagnosticCode::TypeMismatch,
                            *span,
                            "condition must have logical type",
                        ));
                    }
                    Ok(Known(Type::Logical))
                } else if ty.numeric() {
                    Ok(ty)
                } else {
                    Err(error(
                        DiagnosticCode::TypeMismatch,
                        *span,
                        format!("unary {operator} requires a numeric value"),
                    ))
                }
            }
            Expression::Binary {
                operator,
                left,
                right,
                span,
            } => {
                let left_type = self.expression(left)?;
                let right_type = self.expression(right)?;
                if matches!(operator.as_str(), "ΚΑΙ" | "Ή") {
                    if !left_type.accepts(Type::Logical) || !right_type.accepts(Type::Logical) {
                        return Err(error(
                            DiagnosticCode::TypeMismatch,
                            *span,
                            "logical operators require logical values",
                        ));
                    }
                    return Ok(Known(Type::Logical));
                }
                if matches!(operator.as_str(), "=" | "<>" | "<" | "<=" | ">" | ">=") {
                    self.comparison(left_type, right_type, operator, *span)?;
                    return Ok(Known(Type::Logical));
                }
                if matches!(operator.as_str(), "DIV" | "MOD") {
                    if !left_type.accepts(Type::Integer) || !right_type.accepts(Type::Integer) {
                        return Err(error(
                            DiagnosticCode::TypeMismatch,
                            *span,
                            "integer value required",
                        ));
                    }
                    return Ok(Known(Type::Integer));
                }
                if !left_type.numeric() || !right_type.numeric() {
                    return Err(error(
                        DiagnosticCode::TypeMismatch,
                        *span,
                        "numeric value required",
                    ));
                }
                if operator == "/"
                    || matches!(
                        (left_type, right_type),
                        (Known(Type::Real), _) | (_, Known(Type::Real))
                    )
                {
                    return Ok(Known(Type::Real));
                }
                if operator == "^" {
                    return Ok(match self.integer_constant(right) {
                        Some(exponent) if !(0..=u32::MAX as i64).contains(&exponent) => {
                            Known(Type::Real)
                        }
                        Some(_) if matches!(left_type, Known(Type::Integer)) => {
                            Known(Type::Integer)
                        }
                        _ => Numeric,
                    });
                }
                Ok(
                    if matches!(
                        (left_type, right_type),
                        (Known(Type::Integer), Known(Type::Integer))
                    ) {
                        Known(Type::Integer)
                    } else {
                        Numeric
                    },
                )
            }
        }
    }

    fn comparison(
        &self,
        left: ExprType,
        right: ExprType,
        operator: &str,
        span: Span,
    ) -> Checked<()> {
        if !left.compatible(right) {
            return Err(error(
                DiagnosticCode::TypeMismatch,
                span,
                "comparison requires values of compatible types",
            ));
        }
        if matches!(left, ExprType::Known(Type::Logical)) && !matches!(operator, "=" | "<>") {
            return Err(error(
                DiagnosticCode::TypeMismatch,
                span,
                "logical values support only equality and inequality comparisons",
            ));
        }
        Ok(())
    }

    fn call(
        &self,
        name: &str,
        arguments: &[Expression],
        procedure: bool,
        span: Span,
        counters: &[String],
    ) -> Checked<RoutineKind> {
        let routine = self.routines.get(name).ok_or_else(|| {
            error(
                DiagnosticCode::UnknownRoutine,
                span,
                format!(
                    "unknown {} {name}",
                    if procedure { "procedure" } else { "function" }
                ),
            )
        })?;
        if procedure != matches!(routine.kind, RoutineKind::Procedure) {
            return Err(error(
                DiagnosticCode::UnknownRoutine,
                span,
                format!(
                    "{name} is not a {}",
                    if procedure { "procedure" } else { "function" }
                ),
            ));
        }
        if arguments.len() != routine.parameters.len() {
            return Err(error(
                DiagnosticCode::Arguments,
                span,
                format!(
                    "{} expects {} argument(s), received {}",
                    name,
                    routine.parameters.len(),
                    arguments.len()
                ),
            ));
        }
        for (argument, parameter) in arguments.iter().zip(&routine.parameters) {
            let declaration = routine
                .declarations
                .iter()
                .find(|item| item.name == *parameter)
                .ok_or_else(|| {
                    error(
                        DiagnosticCode::ParameterDeclaration,
                        routine.span,
                        format!("parameter {parameter} is not declared"),
                    )
                })?;
            if let Expression::Name(actual, actual_span) = argument {
                if procedure && counters.contains(actual) {
                    return Err(error(
                        DiagnosticCode::TypeMismatch,
                        *actual_span,
                        "a counted-loop variable cannot be passed as procedure output",
                    ));
                }
                if let Some(Symbol::Variable(actual_declaration)) =
                    self.symbols.get(actual.as_str())
                    && !actual_declaration.dimensions.is_empty()
                {
                    if actual_declaration.ty != declaration.ty
                        || actual_declaration.dimensions != declaration.dimensions
                    {
                        return Err(error(
                            DiagnosticCode::Arguments,
                            *actual_span,
                            format!(
                                "array argument for {parameter} has type or dimensions incompatible with its declaration"
                            ),
                        ));
                    }
                    continue;
                }
            }
            if !declaration.dimensions.is_empty() {
                return Err(error(
                    DiagnosticCode::Arguments,
                    argument.span(),
                    format!("array argument required for {parameter}"),
                ));
            }
            let actual = self.expression(argument)?;
            if !actual.accepts(declaration.ty) {
                return Err(error(
                    DiagnosticCode::Arguments,
                    argument.span(),
                    format!(
                        "argument for {parameter} must have type {}",
                        type_name_for(declaration.ty)
                    ),
                ));
            }
        }
        Ok(routine.kind)
    }

    fn condition(&self, expression: &Expression) -> Checked<()> {
        if !self.expression(expression)?.accepts(Type::Logical) {
            return Err(error(
                DiagnosticCode::TypeMismatch,
                expression.span(),
                "condition must have logical type",
            ));
        }
        Ok(())
    }

    fn statements(&self, statements: &[Statement], counters: &mut Vec<String>) -> Checked<()> {
        for statement in statements {
            match statement {
                Statement::Read { span, .. } | Statement::Write { span, .. } if self.function => {
                    return Err(error(
                        DiagnosticCode::TypeMismatch,
                        *span,
                        "input and output statements are not allowed in functions",
                    ));
                }
                Statement::Assign {
                    target,
                    value,
                    span,
                } => {
                    let expected = self.target(target, counters)?;
                    let actual = self.expression(value)?;
                    if !actual.accepts(expected) {
                        return Err(error(
                            DiagnosticCode::TypeMismatch,
                            *span,
                            format!("value cannot be assigned to {}", type_name_for(expected)),
                        ));
                    }
                }
                Statement::Read { targets, .. } => {
                    for target in targets {
                        self.target(target, counters)?;
                    }
                }
                Statement::Write { values, .. } => {
                    for value in values {
                        self.expression(value)?;
                    }
                }
                Statement::If {
                    branches,
                    otherwise,
                    ..
                } => {
                    for (condition, body) in branches {
                        self.condition(condition)?;
                        self.statements(body, counters)?;
                    }
                    self.statements(otherwise, counters)?;
                }
                Statement::Select {
                    value,
                    cases,
                    otherwise,
                    ..
                } => {
                    let selected = self.expression(value)?;
                    for (alternatives, body) in cases {
                        for alternative in alternatives {
                            match alternative {
                                CaseAlternative::Value(candidate) => {
                                    self.comparison(
                                        selected,
                                        self.expression(candidate)?,
                                        "=",
                                        candidate.span(),
                                    )?;
                                }
                                CaseAlternative::Compare(operator, candidate) => {
                                    self.comparison(
                                        selected,
                                        self.expression(candidate)?,
                                        operator,
                                        candidate.span(),
                                    )?;
                                }
                                CaseAlternative::Range(start, end) => {
                                    for bound in [start, end] {
                                        if !selected.compatible(self.expression(bound)?) {
                                            return Err(error(
                                                DiagnosticCode::TypeMismatch,
                                                bound.span(),
                                                "comparison requires values of compatible types",
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                        self.statements(body, counters)?;
                    }
                    self.statements(otherwise, counters)?;
                }
                Statement::Call {
                    name,
                    arguments,
                    span,
                } => {
                    self.call(name, arguments, true, *span, counters)?;
                }
                Statement::While {
                    condition, body, ..
                } => {
                    self.condition(condition)?;
                    self.statements(body, counters)?;
                }
                Statement::RepeatUntil {
                    body, condition, ..
                } => {
                    self.statements(body, counters)?;
                    self.condition(condition)?;
                }
                Statement::For {
                    variable,
                    start,
                    end,
                    step,
                    body,
                    span,
                } => {
                    if counters.contains(variable) {
                        return Err(error(
                            DiagnosticCode::TypeMismatch,
                            *span,
                            "a counted-loop variable cannot be reused in a nested loop",
                        ));
                    }
                    let declaration = self.variable(variable, *span)?;
                    self.indexes(declaration, &[], *span)?;
                    if !matches!(declaration.ty, Type::Integer | Type::Real) {
                        return Err(error(
                            DiagnosticCode::TypeMismatch,
                            *span,
                            "the ΓΙΑ control variable must be numeric",
                        ));
                    }
                    for bound in [start, end, step] {
                        let ty = self.expression(bound)?;
                        if (declaration.ty == Type::Integer && !ty.accepts(Type::Integer))
                            || !ty.numeric()
                        {
                            return Err(error(
                                DiagnosticCode::TypeMismatch,
                                bound.span(),
                                "numeric loop bounds required",
                            ));
                        }
                    }
                    counters.push(variable.clone());
                    self.statements(body, counters)?;
                    counters.pop();
                }
            }
        }
        Ok(())
    }
}

pub(super) fn check(program: &Program) -> Checked<()> {
    let main = Scope::new(
        &program.constants,
        &program.declarations,
        &program.routines,
        false,
    )?;
    let mut routines: Vec<_> = program.routines.values().collect();
    routines.sort_by_key(|routine| (routine.span.line, routine.span.column));
    let scopes = routines
        .iter()
        .map(|routine| {
            Scope::new(
                &routine.constants,
                &routine.declarations,
                &program.routines,
                matches!(routine.kind, RoutineKind::Function(_)),
            )
        })
        .collect::<Checked<Vec<_>>>()?;
    main.statements(&program.statements, &mut Vec::new())?;
    for (routine, scope) in routines.iter().zip(scopes) {
        scope.statements(&routine.statements, &mut Vec::new())?;
    }
    Ok(())
}
