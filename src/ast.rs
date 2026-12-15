//! Syntax tree shared by the parser and bytecode compiler.
use crate::value::{Op, Value};

#[derive(Debug)]
pub(crate) enum Expr {
    Literal(Value),
    Name(String),
    Call(String, Vec<Expr>),
    Unary(Op, Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
}

#[derive(Debug)]
pub(crate) struct Statement {
    pub line: usize,
    pub kind: Kind,
}

#[derive(Debug)]
pub(crate) enum Kind {
    Function(String, Vec<String>, Vec<Statement>),
    Return(Expr),
    Define(String, Expr),
    Assign(String, Expr),
    Print(Expr),
    Evaluate(Expr),
    If(Expr, Vec<Statement>, Vec<Statement>),
    While(Expr, Vec<Statement>),
    For(String, Expr, Expr, Vec<Statement>),
}

