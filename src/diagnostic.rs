//! Compilation diagnostics and runtime call traces.
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub line: usize,
    pub message: String,
    pub incomplete: bool,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "第 {} 行：{}", self.line, self.message)
    }
}
impl std::error::Error for Diagnostic {}

pub(crate) fn error(line: usize, message: impl Into<String>) -> Diagnostic {
    Diagnostic { line, message: message.into(), incomplete: false }
}


/// Render a runtime failure, retaining the innermost-first frame order.
pub(crate) fn runtime_trace<'a>(
    message: &str,
    frames: impl Iterator<Item = (&'a str, usize)>,
) -> String {
    let mut result = message.to_owned();
    for (name, line) in frames {
        result.push_str(&format!("\n  在 {name}，第 {line} 行"));
    }
    result
}
