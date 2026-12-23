use std::{collections::HashMap, fmt, io, sync::Arc};

include!("model.rs");
mod syntax;
use syntax::canonical;
pub use syntax::parse;
mod runtime;
use runtime::is_builtin;
pub use runtime::{
    ConsoleHost, DebugAction, DebugEvent, DebugFrame, DebugVariable, Debugger, Host, RunError,
    RuntimeError, execute, execute_debug, run,
};
