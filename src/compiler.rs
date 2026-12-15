use crate::ast::{Expr, Kind, Statement};
use crate::diagnostic::Diagnostic;
use crate::parser;
use crate::value::{Op, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum Instruction {
    Line(usize),
    Function(String, Vec<String>, usize, Option<String>, Vec<Instruction>),
    Import(String, String, bool),
    PushHandler(usize, String), PopHandler, Raise,
    SetIndex(String, usize),
    Call(String, usize),
    Return,
    BuildSet(usize), CompareNext(Op, usize), JumpIfTruth(bool, usize),
    FoldStart(String, bool, usize), SampleStart(String, bool, usize), MathNext(usize),
    BuildList(usize), BuildTuple(usize), BuildMap(usize), Index, Slice,
    EachStart(String, usize), EachNext(usize), DropLoop,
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
        Instruction::Jump(n) | Instruction::JumpIfFalse(n) | Instruction::ForStart(_, n) | Instruction::EachStart(_, n) | Instruction::PushHandler(n, _) | Instruction::CompareNext(_, n) | Instruction::JumpIfTruth(_, n) | Instruction::FoldStart(_, _, n) | Instruction::SampleStart(_, _, n) => *n = target,
        _ => unreachable!("compiler jump patch invariant"),
    }
}

fn emit(e: Expr, code: &mut Vec<Instruction>) {
    match e {
        Expr::Literal(v) => code.push(Instruction::Constant(v)),
        Expr::Name(n) => code.push(Instruction::Load(n)),
        Expr::Group(inner) => emit(*inner, code),
        Expr::Conditional(cond, yes, no) => {
            emit(*cond, code);
            let branch = code.len(); code.push(Instruction::JumpIfTruth(false, 0));
            code.push(Instruction::Pop); emit(*yes, code);
            let done = code.len(); code.push(Instruction::Jump(0));
            let other = code.len(); patch(code, branch, other);
            code.push(Instruction::Pop); emit(*no, code);
            let end = code.len(); patch(code, done, end);
        }
        Expr::Set(items) => { let count = items.len(); for item in items { emit(item, code); } code.push(Instruction::BuildSet(count)); }
        Expr::Compare(first, rest) => {
            emit(*first, code);
            let count = rest.len();
            let mut branches = Vec::new();
            for (i, (op, right)) in rest.into_iter().enumerate() {
                emit(right, code);
                if i + 1 == count { code.push(Instruction::Binary(op)); }
                else { branches.push(code.len()); code.push(Instruction::CompareNext(op, 0)); }
            }
            let end = code.len();
            for at in branches { patch(code, at, end); }
        }
        Expr::Fold(name, start, end, body, product) => {
            emit(*start, code); emit(*end, code);
            let init = code.len(); code.push(Instruction::FoldStart(name, product, 0));
            let body_start = code.len(); emit(*body, code);
            code.push(Instruction::MathNext(body_start));
            let end = code.len(); patch(code, init, end);
        }
        Expr::Sample(name, start, end, body, derivative) => {
            emit(*start, code); emit(*end, code);
            let init = code.len(); code.push(Instruction::SampleStart(name, derivative, 0));
            let body_start = code.len(); emit(*body, code);
            code.push(Instruction::MathNext(body_start));
            let end = code.len(); patch(code, init, end);
        }
        Expr::List(items) => { let count = items.len(); for item in items { emit(item, code); } code.push(Instruction::BuildList(count)); }
        Expr::Tuple(items) => { let count = items.len(); for item in items { emit(item, code); } code.push(Instruction::BuildTuple(count)); }
        Expr::Map(items) => { let count = items.len(); for (key, value) in items { emit(key, code); emit(value, code); } code.push(Instruction::BuildMap(count)); }
        Expr::Index(value, index) => { emit(*value, code); emit(*index, code); code.push(Instruction::Index); }
        Expr::Slice(value, start, end, step) => { emit(*value, code); emit(*start, code); emit(*end, code); emit(*step, code); code.push(Instruction::Slice); }
        Expr::Call(n, args) => {
            let count = args.len();
            for arg in args { emit(arg, code); }
            code.push(Instruction::Call(n, count));
        }
        Expr::Unary(op, e) => { emit(*e, code); code.push(Instruction::Unary(op)); }
        Expr::Binary(op @ (Op::PyAnd | Op::PyOr), a, b) => {
            emit(*a, code);
            let jump = code.len();
            code.push(Instruction::JumpIfTruth(op == Op::PyOr, 0));
            code.push(Instruction::Pop);
            emit(*b, code);
            let end = code.len(); patch(code, jump, end);
        }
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

#[derive(Default)]
struct LoopContext {
    breaks: Vec<usize>,
    continues: Vec<usize>,
    owns_iterator: bool,
    handler_depth: usize,
}

fn finish_loop(code: &mut [Instruction], context: LoopContext, next: usize, end: usize) {
    for at in context.breaks { patch(code, at, end); }
    for at in context.continues { patch(code, at, next); }
}

fn statements(stmts: Vec<Statement>, code: &mut Vec<Instruction>, interactive: bool, loops: &mut Vec<LoopContext>, handler_depth: usize) {
    for stmt in stmts {
        let start = code.len();
        code.push(Instruction::Line(stmt.line));
        match stmt.kind {
            Kind::Break => {
                let context = loops.last_mut().expect("parser validated loop");
                for _ in context.handler_depth..handler_depth { code.push(Instruction::PopHandler); }
                if context.owns_iterator { code.push(Instruction::DropLoop); }
                context.breaks.push(code.len());
                code.push(Instruction::Jump(0));
            }
            Kind::Continue => {
                let context = loops.last_mut().expect("parser validated loop");
                for _ in context.handler_depth..handler_depth { code.push(Instruction::PopHandler); }
                context.continues.push(code.len());
                code.push(Instruction::Jump(0));
            }
            Kind::Function(n, params, variadic, body) => {
                let mut function = Vec::new();
                statements(body, &mut function, false, &mut Vec::new(), 0);
                function.push(Instruction::Constant(Value::Null));
                function.push(Instruction::Return);
                let mut names = Vec::new();
                let mut defaults = 0;
                for (name, default) in params {
                    names.push(name);
                    if let Some(value) = default { emit(value, code); defaults += 1; }
                }
                code.push(Instruction::Function(n, names, defaults, variadic, function));
            }
            Kind::Import(path, alias, native) => code.push(Instruction::Import(path, alias, native)),
            Kind::Raise(e) => { emit(e, code); code.push(Instruction::Raise); }
            Kind::Try(body, binding, handler) => {
                let push = code.len();
                code.push(Instruction::PushHandler(0, binding));
                statements(body, code, false, loops, handler_depth + 1);
                code.push(Instruction::PopHandler);
                let done = code.len();
                code.push(Instruction::Jump(0));
                let catch = code.len();
                patch(code, push, catch);
                statements(handler, code, false, loops, handler_depth);
                let end = code.len();
                patch(code, done, end);
            }
            Kind::SetIndex(n, path, value) => {
                let count = path.len();
                for key in path { emit(key, code); }
                emit(value, code);
                code.push(Instruction::SetIndex(n, count));
            }
            Kind::Return(e) => { emit(e, code); code.push(Instruction::Return); }
            Kind::Define(n, e) => { emit(e, code); code.push(Instruction::Store(n)); }
            Kind::Print(e) => { emit(e, code); code.push(Instruction::Print); }
            Kind::Evaluate(e) => { emit(e, code); code.push(if interactive { Instruction::Display } else { Instruction::Pop }); }
            Kind::If(cond, yes, no) => {
                emit(cond, code);
                let branch = code.len();
                code.push(Instruction::JumpIfFalse(0));
                statements(yes, code, false, loops, handler_depth);
                let done = code.len();
                code.push(Instruction::Jump(0));
                let other = code.len();
                patch(code, branch, other);
                statements(no, code, false, loops, handler_depth);
                let end = code.len();
                patch(code, done, end);
            }
            Kind::While(cond, body) => {
                emit(cond, code);
                let branch = code.len();
                code.push(Instruction::JumpIfFalse(0));
                loops.push(LoopContext { handler_depth, ..LoopContext::default() });
                statements(body, code, false, loops, handler_depth);
                code.push(Instruction::Jump(start));
                let end = code.len();
                patch(code, branch, end);
                finish_loop(code, loops.pop().unwrap(), start, end);
            }
            Kind::For(n, first, last, body) => {
                emit(first, code);
                emit(last, code);
                let init = code.len();
                code.push(Instruction::ForStart(n, 0));
                let body_start = code.len();
                loops.push(LoopContext { owns_iterator: true, handler_depth, ..LoopContext::default() });
                statements(body, code, false, loops, handler_depth);
                let next = code.len();
                code.push(Instruction::Line(stmt.line));
                code.push(Instruction::ForNext(body_start));
                let end = code.len();
                patch(code, init, end);
                finish_loop(code, loops.pop().unwrap(), next, end);
            }
            Kind::Each(n, iterable, body) => {
                emit(iterable, code);
                let init = code.len();
                code.push(Instruction::EachStart(n, 0));
                let body_start = code.len();
                loops.push(LoopContext { owns_iterator: true, handler_depth, ..LoopContext::default() });
                statements(body, code, false, loops, handler_depth);
                let next = code.len();
                code.push(Instruction::Line(stmt.line));
                code.push(Instruction::EachNext(body_start));
                let end = code.len();
                patch(code, init, end);
                finish_loop(code, loops.pop().unwrap(), next, end);
            }
        }
    }
}

pub fn compile_program(source: &str, interactive: bool) -> Result<Vec<Instruction>, Diagnostic> {
    let mut code = Vec::new();
    statements(parser::parse(source)?, &mut code, interactive, &mut Vec::new(), 0);
    Ok(code)
}

pub fn compile(source: &str, interactive: bool) -> Result<Vec<Instruction>, String> {
    compile_program(source, interactive).map_err(|e| e.to_string())
}
