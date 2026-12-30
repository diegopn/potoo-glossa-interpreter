use std::io::Write as _;

pub trait Host {
    /// Poll for cancellation in normal and debug execution.
    /// Blocking host operations must support cancellation independently.
    fn should_stop(&mut self) -> bool {
        false
    }
    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>>;
    fn write_values(&mut self, values: &[Value]) -> io::Result<()>;
}

/// Action selected before a statement executes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugAction {
    Continue,
    Step,
    Stop,
}

/// A variable in the current scope. Array values are in row-major order.
/// At most 64 array cells are included in a snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugVariable {
    pub name: String,
    pub dimensions: Vec<usize>,
    pub values: Vec<Option<Value>>,
}

/// State immediately before an executable statement or repeated loop header.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugEvent {
    pub span: Span,
    pub depth: usize,
    pub frame_name: String,
    pub variables: Vec<DebugVariable>,
    /// Suspended callers, from the main program to the immediate caller.
    pub callers: Vec<DebugFrame>,
}

/// A suspended caller's scope at the time of the call.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugFrame {
    pub name: String,
    pub variables: Arc<[DebugVariable]>,
}

/// Cooperative debugger. Blocking host I/O must be made cancellable by the host.
pub trait Debugger {
    fn before_statement(&mut self, event: &DebugEvent) -> DebugAction;
    fn should_stop(&mut self) -> bool {
        false
    }
    fn is_breakpoint(&mut self, _line: usize) -> bool {
        false
    }
}

#[derive(Debug)]
pub struct RuntimeError {
    pub code: DiagnosticCode,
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

/// Validates declarations, names, types and subprogram calls without executing the program.
/// Value-dependent errors are reported during execution.
pub fn check(program: &Program) -> Result<(), RuntimeError> {
    semantic::check(program).map_err(|error| *error)
}

pub fn execute(program: &Program, host: &mut impl Host) -> Result<(), RunError> {
    Machine::new(program)?.block(&program.statements, host)
}

/// Executes using the same runtime as `execute`, with cooperative debugging.
pub fn execute_debug(
    program: &Program,
    host: &mut impl Host,
    debugger: &mut dyn Debugger,
) -> Result<(), RunError> {
    let mut machine = Machine::new(program)?;
    machine.debugger = Some(debugger);
    machine.block(&program.statements, host)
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
    fn count(declaration: &Declaration) -> Result<usize, RuntimeError> {
        let count = declaration
            .dimensions
            .iter()
            .try_fold(1usize, |total, dimension| total.checked_mul(*dimension))
            .ok_or_else(|| RuntimeError {
                code: DiagnosticCode::Other,
                span: declaration.span,
                message: "array size exceeds addressable memory".to_owned(),
            })?;
        if count > 1_000_000 {
            return Err(RuntimeError {
                code: DiagnosticCode::Other,
                span: declaration.span,
                message: "array exceeds the interpreter's one-million-cell limit".to_owned(),
            });
        }
        Ok(count)
    }

    fn new(declaration: &Declaration, count: usize) -> Result<Self, RuntimeError> {
        let mut values = Vec::new();
        values.try_reserve_exact(count).map_err(|_| RuntimeError {
            code: DiagnosticCode::Other,
            span: declaration.span,
            message: "cannot allocate variable cells".to_owned(),
        })?;
        values.resize(count, None);
        Ok(Self {
            ty: declaration.ty,
            dimensions: declaration.dimensions.clone(),
            values,
        })
    }

    fn offset(&self, indexes: &[usize], span: Span) -> Result<usize, RuntimeError> {
        if self.dimensions.is_empty() {
            if indexes.is_empty() {
                return Ok(0);
            }
            return Err(RuntimeError {
                code: DiagnosticCode::ArrayIndex,
                span,
                message: "a scalar variable cannot be indexed".to_owned(),
            });
        }
        if indexes.len() != self.dimensions.len() {
            return Err(RuntimeError {
                code: DiagnosticCode::ArrayIndex,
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
                    code: DiagnosticCode::ArrayIndex,
                    span,
                    message: format!("array index {index} is outside 1..={dimension}"),
                });
            }
            offset = offset
                .checked_mul(*dimension)
                .and_then(|value| value.checked_add(index - 1))
                .ok_or_else(|| RuntimeError {
                    code: DiagnosticCode::ArrayIndex,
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
    routines: &'a HashMap<String, Arc<Routine>>,
    steps: usize,
    call_depth: usize,
    allocated_cells: usize,
    active_counters: Vec<String>,
    debugger: Option<&'a mut dyn Debugger>,
    debug_step: bool,
    debug_frame_name: String,
    debug_callers: Vec<DebugFrame>,
}

use super::*;

mod calls;
mod debugging;
mod expressions;
mod input;
mod semantic;
mod statements;
mod value_ops;

impl<'a> Machine<'a> {
    fn new(program: &'a Program) -> Result<Self, RunError> {
        check(program).map_err(RunError::Runtime)?;
        let mut cells = HashMap::with_capacity(program.declarations.len());
        let mut count = 0usize;
        let mut constants = HashMap::with_capacity(program.constants.len());
        for constant in &program.constants {
            if constants
                .insert(constant.name.clone(), constant.value.clone())
                .is_some()
            {
                return Err(RunError::Runtime(RuntimeError {
                    code: DiagnosticCode::DuplicateDeclaration,
                    span: constant.span,
                    message: format!("duplicate constant {}", constant.name),
                }));
            }
        }
        for declaration in &program.declarations {
            if cells.contains_key(&declaration.name) || constants.contains_key(&declaration.name) {
                return Err(RunError::Runtime(RuntimeError {
                    code: DiagnosticCode::DuplicateDeclaration,
                    span: declaration.span,
                    message: format!("duplicate or conflicting declaration {}", declaration.name),
                }));
            }
            let size = Cell::count(declaration).map_err(RunError::Runtime)?;
            count = count.saturating_add(size);
            if count > 1_000_000 {
                return Err(RunError::Runtime(RuntimeError {
                    code: DiagnosticCode::Other,
                    span: declaration.span,
                    message: "program exceeds the interpreter's one-million-cell limit".to_owned(),
                }));
            }
            let cell = Cell::new(declaration, size).map_err(RunError::Runtime)?;
            cells.insert(declaration.name.clone(), cell);
        }
        Ok(Self {
            cells,
            constants,
            routines: &program.routines,
            steps: 0,
            call_depth: 0,
            allocated_cells: count,
            active_counters: Vec::new(),
            debugger: None,
            debug_step: true,
            debug_frame_name: "main".into(),
            debug_callers: Vec::new(),
        })
    }

    fn error(span: Span, message: impl Into<String>) -> RunError {
        Self::error_code(DiagnosticCode::Other, span, message)
    }

    fn error_code(code: DiagnosticCode, span: Span, message: impl Into<String>) -> RunError {
        RunError::Runtime(RuntimeError {
            code,
            span,
            message: message.into(),
        })
    }

    fn contains_constant(&self, name: &str) -> bool {
        self.constant(name).is_some()
    }

    fn constant(&self, name: &str) -> Option<&Value> {
        self.constants.get(name)
    }

    fn tick(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        self.debug_poll(span, host)?;
        self.steps += 1;
        if self.steps > 1_000_000 {
            return Err(Self::error(
                span,
                "execution exceeded the one-million-step safety limit",
            ));
        }
        Ok(())
    }
}

pub struct ConsoleHost;

impl Host for ConsoleHost {
    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "standard input is closed",
            ));
        }
        let values = if count == 1 {
            vec![line.trim_end_matches(['\r', '\n']).to_owned()]
        } else {
            input::console_fields(&line)?
        };
        Ok(values)
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        let stdout = io::stdout();
        let mut output = stdout.lock();
        for (index, value) in values.iter().enumerate() {
            if index > 0 {
                output.write_all(b" ")?;
            }
            write!(output, "{value}")?;
        }
        output.write_all(b"\n")?;
        output.flush()
    }
}
