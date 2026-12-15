use crate::ast::{Expr, Kind, Statement};
use crate::diagnostic::Diagnostic;
use crate::parser;
use crate::value::{Op, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum Instruction {
    Line(usize),
    Function(String, Vec<String>, Vec<Instruction>),
    Call(String, usize),
    Return,
    Constant(Value),
    Load(String),
    Store(String),
    Assign(String),
    Unary(Op),
    Binary(Op),
    RequireBool,
    Print,
    Display,
    Pop,
    Jump(usize),
    JumpIfFalse(usize),
    ForStart(String, usize),
    ForNext(usize),
}

fn patch(code: &mut [Instruction], index: usize, target: usize) {
    match &mut code[index] {
        Instruction::Jump(n) | Instruction::JumpIfFalse(n) | Instruction::ForStart(_, n) => *n = target,
        _ => unreachable!("compiler jump patch invariant"),
    }
}

fn emit(e: Expr, code: &mut Vec<Instruction>) {
    match e {
        Expr::Literal(v) => code.push(Instruction::Constant(v)),
        Expr::Name(n) => code.push(Instruction::Load(n)),
        Expr::Call(n, args) => {
            let count = args.len();
            for arg in args { emit(arg, code); }
            code.push(Instruction::Call(n, count));
        }
        Expr::Unary(op, e) => { emit(*e, code); code.push(Instruction::Unary(op)); }
        Expr::Binary(op @ (Op::And | Op::Or), a, b) => {
            emit(*a, code);
            let condition = code.len();
            code.push(Instruction::JumpIfFalse(0));
            if op == Op::And {
                emit(*b, code);
                code.push(Instruction::RequireBool);
                let done = code.len();
                code.push(Instruction::Jump(0));
                let other = code.len();
                patch(code, condition, other);
                code.push(Instruction::Constant(Value::Bool(false)));
                let end = code.len();
                patch(code, done, end);
            } else {
                code.push(Instruction::Constant(Value::Bool(true)));
                let done = code.len();
                code.push(Instruction::Jump(0));
                let other = code.len();
                patch(code, condition, other);
                emit(*b, code);
                code.push(Instruction::RequireBool);
                let end = code.len();
                patch(code, done, end);
            }
        }
        Expr::Binary(op, a, b) => { emit(*a, code); emit(*b, code); code.push(Instruction::Binary(op)); }
    }
}

fn statements(stmts: Vec<Statement>, code: &mut Vec<Instruction>, interactive: bool) {
    for stmt in stmts {
        let start = code.len();
        code.push(Instruction::Line(stmt.line));
        match stmt.kind {
            Kind::Function(n, params, body) => {
                let mut function = Vec::new();
                statements(body, &mut function, false);
                function.push(Instruction::Constant(Value::Null));
                function.push(Instruction::Return);
                code.push(Instruction::Function(n, params, function));
            }
            Kind::Return(e) => { emit(e, code); code.push(Instruction::Return); }
            Kind::Define(n, e) => { emit(e, code); code.push(Instruction::Store(n)); }
            Kind::Assign(n, e) => { emit(e, code); code.push(Instruction::Assign(n)); }
            Kind::Print(e) => { emit(e, code); code.push(Instruction::Print); }
            Kind::Evaluate(e) => { emit(e, code); code.push(if interactive { Instruction::Display } else { Instruction::Pop }); }
            Kind::If(cond, yes, no) => {
                emit(cond, code);
                let branch = code.len();
                code.push(Instruction::JumpIfFalse(0));
                statements(yes, code, false);
                let done = code.len();
                code.push(Instruction::Jump(0));
                let other = code.len();
                patch(code, branch, other);
                statements(no, code, false);
                let end = code.len();
                patch(code, done, end);
            }
            Kind::While(cond, body) => {
                emit(cond, code);
                let branch = code.len();
                code.push(Instruction::JumpIfFalse(0));
                statements(body, code, false);
                code.push(Instruction::Jump(start));
                let end = code.len();
                patch(code, branch, end);
            }
            Kind::For(n, first, last, body) => {
                emit(first, code);
                emit(last, code);
                let init = code.len();
                code.push(Instruction::ForStart(n, 0));
                let body_start = code.len();
                statements(body, code, false);
                code.push(Instruction::Line(stmt.line));
                code.push(Instruction::ForNext(body_start));
                let end = code.len();
                patch(code, init, end);
            }
        }
    }
}

pub fn compile_program(source: &str, interactive: bool) -> Result<Vec<Instruction>, Diagnostic> {
    let mut code = Vec::new();
    statements(parser::parse(source)?, &mut code, interactive);
    Ok(code)
}

pub fn compile(source: &str, interactive: bool) -> Result<Vec<Instruction>, String> {
    compile_program(source, interactive).map_err(|e| e.to_string())
}
