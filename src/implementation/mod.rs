use std::{collections::HashMap, fmt, io, sync::Arc};

include!("model.rs");
mod syntax;
use syntax::canonical;
pub use syntax::parse;
mod runtime;
use runtime::is_builtin;
pub use runtime::{ConsoleHost, Host, RunError, RuntimeError, execute, run};
