use crate::lexer::{lex, reserved, Token};
use crate::value::{Op, Value};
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

fn error(line: usize, message: impl Into<String>) -> Diagnostic {
    Diagnostic { line, message: message.into(), incomplete: false }
}

#[derive(Debug)]
pub(crate) enum Expr {
    Literal(Value),
    Name(String),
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
    Define(String, Expr),
    Assign(String, Expr),
    Print(Expr),
    Evaluate(Expr),
    If(Expr, Vec<Statement>, Vec<Statement>),
    While(Expr, Vec<Statement>),
    For(String, Expr, Expr, Vec<Statement>),
}

struct Expressions<'a> {
    tokens: &'a [Token],
    pos: usize,
}
impl Expressions<'_> {
    fn parse(&mut self, min: u8, depth: usize) -> Result<Expr, String> {
        if depth > 128 { return Err("表达式嵌套过深".into()); }
        let token = self.tokens.get(self.pos).cloned().ok_or("缺少表达式")?;
        self.pos += 1;
        let mut left = match token {
            Token::Literal(v) => Expr::Literal(v),
            Token::Word(n) if !reserved(&n) => Expr::Name(n),
            Token::Operator(op @ (Op::Sub | Op::Not)) => {
                Expr::Unary(op, Box::new(self.parse(7, depth + 1)?))
            }
            Token::Left => {
                let inner = self.parse(0, depth + 1)?;
                if self.tokens.get(self.pos) != Some(&Token::Right) { return Err("缺少右括号".into()); }
                self.pos += 1;
                inner
            }
            _ => return Err("无效表达式".into()),
        };
        while let Some(Token::Operator(op)) = self.tokens.get(self.pos) {
            let op = *op;
            let Some(p) = op.precedence() else { break; };
            if p < min { break; }
            self.pos += 1;
            let right = self.parse(p + 1, depth + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }
}

fn expression(tokens: &[Token], line: usize) -> Result<Expr, Diagnostic> {
    let mut p = Expressions { tokens, pos: 0 };
    let expr = p.parse(0, 0).map_err(|e| error(line, e))?;
    if p.pos != tokens.len() { return Err(error(line, "表达式后存在多余内容")); }
    Ok(expr)
}

fn word(token: Option<&Token>, name: &str) -> bool {
    matches!(token, Some(Token::Word(s)) if s == name)
}

fn name(s: &str, line: usize) -> Result<String, Diagnostic> {
    if reserved(s) { Err(error(line, "变量名不能是保留字")) } else { Ok(s.into()) }
}

fn header(tokens: &[Token], line: usize) -> Result<&[Token], Diagnostic> {
    if tokens.last() != Some(&Token::Colon) {
        return Err(error(line, "语句头必须以冒号结束"));
    }
    Ok(&tokens[1..tokens.len()-1])
}

struct Program {
    lines: Vec<(usize, Vec<Token>)>,
    pos: usize,
}

impl Program {
    fn block(&mut self, depth: usize) -> Result<Vec<Statement>, Diagnostic> {
        let mut statements = Vec::new();
        while let Some((line, tokens)) = self.lines.get(self.pos).cloned() {
            if word(tokens.first(), "结束") || word(tokens.first(), "否则") { break; }
            if depth > 64 { return Err(error(line, "语句块嵌套过深")); }
            self.pos += 1;
            let kind = match tokens.as_slice() {
                [Token::Word(k), Token::Word(n), Token::Word(link), rest @ ..] if k == "定义" && link == "为" => {
                    Kind::Define(name(n, line)?, expression(rest, line)?)
                }
                [Token::Word(k), rest @ ..] if k == "输出" => Kind::Print(expression(rest, line)?),
                [Token::Word(k), ..] if k == "如果" => {
                    let cond = expression(header(&tokens, line)?, line)?;
                    let yes = self.block(depth + 1)?;
                    let mut no = Vec::new();
                    if let Some((other_line, other)) = self.lines.get(self.pos) {
                        if word(other.first(), "否则") {
                            if other.len() != 2 || other.get(1) != Some(&Token::Colon) {
                                return Err(error(*other_line, "否则语句应写为：否则："));
                            }
                            self.pos += 1;
                            no = self.block(depth + 1)?;
                        }
                    }
                    self.end(line)?;
                    Kind::If(cond, yes, no)
                }
                [Token::Word(k), ..] if k == "当" => {
                    let cond = expression(header(&tokens, line)?, line)?;
                    let body = self.block(depth + 1)?;
                    self.end(line)?;
                    Kind::While(cond, body)
                }
                [Token::Word(k), ..] if k == "对于" => {
                    let h = header(&tokens, line)?;
                    let [Token::Word(n), Token::Word(from), rest @ ..] = h else {
                        return Err(error(line, "对于语法：对于 变量 从 起点 到 终点："));
                    };
                    if from != "从" { return Err(error(line, "对于语句缺少“从”")); }
                    let split = rest.iter().position(|t| word(Some(t), "到")).ok_or_else(|| error(line, "对于语句缺少“到”"))?;
                    let start = expression(&rest[..split], line)?;
                    let end = expression(&rest[split+1..], line)?;
                    let n = name(n, line)?;
                    let body = self.block(depth + 1)?;
                    self.end(line)?;
                    Kind::For(n, start, end, body)
                }
                [Token::Word(n), Token::Assign, rest @ ..] => Kind::Assign(name(n, line)?, expression(rest, line)?),
                _ => Kind::Evaluate(expression(&tokens, line)?),
            };
            statements.push(Statement { line, kind });
        }
        Ok(statements)
    }
    fn end(&mut self, start: usize) -> Result<(), Diagnostic> {
        match self.lines.get(self.pos) {
            Some((_, tokens)) if tokens.len() == 1 && word(tokens.first(), "结束") => {
                self.pos += 1;
                Ok(())
            }
            Some((line, _)) => Err(error(*line, "此处需要单独的“结束”")),
            None => Err(Diagnostic { line: start, message: "语句块缺少“结束”".into(), incomplete: true }),
        }
    }
}

pub(crate) fn parse(source: &str) -> Result<Vec<Statement>, Diagnostic> {
    let mut lines = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let tokens = lex(line).map_err(|e| error(i + 1, e))?;
        if !tokens.is_empty() { lines.push((i + 1, tokens)); }
    }
    let mut p = Program { lines, pos: 0 };
    let result = p.block(0)?;
    if let Some((line, _)) = p.lines.get(p.pos) {
        return Err(error(*line, "没有匹配的如果或循环语句块"));
    }
    Ok(result)
}
