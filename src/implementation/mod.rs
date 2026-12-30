use std::{collections::HashMap, fmt, io, sync::Arc};

include!("model.rs");
mod editor;
mod language_info;
pub use editor::{
    EditorAnalysis, EditorCall, EditorExpression, EditorLine, EditorLineKind, EditorToken,
    EditorTokenKind, SourceRegion, SourceRegionKind, editor_call, editor_expression,
    editor_output_line_break, editor_regions, editor_spelling, editor_statement, editor_tokens,
};
pub use language_info::{BUILTINS, LANGUAGE_KEYWORDS};
mod syntax;

/// Canonical assignment operator in Glossa source.
pub const ASSIGNMENT_OPERATOR: &str = "<-";
use syntax::canonical;
pub use syntax::{
    SourceToken, SourceTokenKind, parse, parse_for_editor, source_tokens, source_view,
};
mod runtime;
pub use runtime::{
    ConsoleHost, DebugAction, DebugEvent, DebugFrame, DebugVariable, Debugger, Host, RunError,
    RuntimeError, check, execute, execute_debug, run,
};
