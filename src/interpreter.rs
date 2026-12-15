//! High-level source execution interface. The VM remains the execution engine.
use crate::{compile_program, Diagnostic, Instruction, Vm};
use std::fmt;

#[derive(Debug)]
pub enum ExecutionError {
    Compile(Diagnostic),
    Runtime(String),
}

impl fmt::Display for ExecutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Compile(error) => write!(f, "{error}"),
            Self::Runtime(error) => f.write_str(error),
        }
    }
}
impl std::error::Error for ExecutionError {}

#[derive(Default)]
pub struct Interpreter {
    vm: Vm,
}

impl Interpreter {
    pub fn set_base_dir(&mut self, path: impl AsRef<std::path::Path>) { self.vm.set_base_dir(path); }

    pub fn with_instruction_limit(limit: usize) -> Self {
        Self { vm: Vm::with_instruction_limit(limit) }
    }

    pub fn compile(source: &str, interactive: bool) -> Result<Vec<Instruction>, Diagnostic> {
        compile_program(source, interactive)
    }

    pub fn execute(&mut self, source: &str, interactive: bool) -> Result<Vec<String>, ExecutionError> {
        let code = Self::compile(source, interactive).map_err(ExecutionError::Compile)?;
        self.vm.run(&code).map_err(ExecutionError::Runtime)
    }

    pub fn execute_with_output(
        &mut self,
        source: &str,
        interactive: bool,
        output: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), ExecutionError> {
        let code = Self::compile(source, interactive).map_err(ExecutionError::Compile)?;
        self.run_compiled_with_output(&code, output).map_err(ExecutionError::Runtime)
    }

    pub fn run_compiled_with_output(
        &mut self,
        code: &[Instruction],
        output: impl FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        self.vm.run_with_output(code, output)
    }
}
