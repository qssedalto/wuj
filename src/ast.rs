//! Syntax tree shared by the parser and bytecode compiler.
use crate::value::{Op, Value};

#[derive(Debug)]
pub(crate) enum Expr {
    Literal(Value),
    Name(String),
    Compare(Box<Expr>, Vec<(Op, Expr)>),
    Group(Box<Expr>),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
    Sample(String, Box<Expr>, Box<Expr>, Box<Expr>, bool),
    Set(Vec<Expr>),
    Fold(String, Box<Expr>, Box<Expr>, Box<Expr>, bool),
    List(Vec<Expr>),
    Tuple(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    Index(Box<Expr>, Box<Expr>),
    Slice(Box<Expr>, Box<Expr>, Box<Expr>, Box<Expr>),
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
    Function(String, Vec<(String, Option<Expr>)>, Option<String>, Vec<Statement>),
    Import(String, String, bool),
    Try(Vec<Statement>, String, Vec<Statement>),
    Raise(Expr),
    SetIndex(String, Vec<Expr>, Expr),
    Return(Expr),
    Define(String, Expr),
    Print(Expr),
    Evaluate(Expr),
    If(Expr, Vec<Statement>, Vec<Statement>),
    While(Expr, Vec<Statement>),
    For(String, Expr, Expr, Vec<Statement>),
    Each(String, Expr, Vec<Statement>),
    Break,
    Continue,
}

