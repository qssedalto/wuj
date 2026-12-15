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
            Token::Word(n) if !reserved(&n) => {
                if self.tokens.get(self.pos) != Some(&Token::Left) {
                    Expr::Name(n)
                } else {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if self.tokens.get(self.pos) != Some(&Token::Right) {
                        loop {
                            args.push(self.parse(0, depth + 1)?);
                            if self.tokens.get(self.pos) != Some(&Token::Comma) { break; }
                            self.pos += 1;
                        }
                    }
                    if self.tokens.get(self.pos) != Some(&Token::Right) {
                        return Err("函数调用缺少右括号".into());
                    }
                    self.pos += 1;
                    Expr::Call(n, args)
                }
            },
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
    fn block(&mut self, depth: usize, in_function: bool) -> Result<Vec<Statement>, Diagnostic> {
        let mut statements = Vec::new();
        while let Some((line, tokens)) = self.lines.get(self.pos).cloned() {
            if word(tokens.first(), "结束") || word(tokens.first(), "否则") { break; }
            if depth > 64 { return Err(error(line, "语句块嵌套过深")); }
            self.pos += 1;
            let kind = match tokens.as_slice() {
                [Token::Word(k), ..] if k == "函数" => {
                    if depth != 0 { return Err(error(line, "函数只能在程序顶层定义")); }
                    let h = header(&tokens, line)?;
                    let [Token::Word(n), Token::Left, rest @ ..] = h else {
                        return Err(error(line, "函数语法：函数 名称（参数）："));
                    };
                    let n = name(n, line)?;
                    if rest.last() != Some(&Token::Right) {
                        return Err(error(line, "函数参数缺少右括号"));
                    }
                    let mut params = Vec::new();
                    let mut p = &rest[..rest.len()-1];
                    while !p.is_empty() {
                        let [Token::Word(param), tail @ ..] = p else {
                            return Err(error(line, "无效的函数参数"));
                        };
                        let param = name(param, line)?;
                        if params.contains(&param) { return Err(error(line, "函数参数重复")); }
                        params.push(param);
                        if tail.is_empty() { break; }
                        if tail.first() != Some(&Token::Comma) || tail.len() == 1 {
                            return Err(error(line, "函数参数之间需要逗号"));
                        }
                        p = &tail[1..];
                    }
                    let body = self.block(depth + 1, true)?;
                    self.end(line)?;
                    Kind::Function(n, params, body)
                }
                [Token::Word(k), rest @ ..] if k == "返回" => {
                    if !in_function { return Err(error(line, "返回只能在函数内部使用")); }
                    let value = if rest.is_empty() { Expr::Literal(Value::Null) } else { expression(rest, line)? };
                    Kind::Return(value)
                }
                [Token::Word(k), Token::Word(n), Token::Word(link), rest @ ..] if k == "定义" && link == "为" => {
                    Kind::Define(name(n, line)?, expression(rest, line)?)
                }
                [Token::Word(k), rest @ ..] if k == "输出" => Kind::Print(expression(rest, line)?),
                [Token::Word(k), ..] if k == "如果" => {
                    let cond = expression(header(&tokens, line)?, line)?;
                    let yes = self.block(depth + 1, in_function)?;
                    let mut no = Vec::new();
                    if let Some((other_line, other)) = self.lines.get(self.pos) {
                        if word(other.first(), "否则") {
                            if other.len() != 2 || other.get(1) != Some(&Token::Colon) {
                                return Err(error(*other_line, "否则语句应写为：否则："));
                            }
                            self.pos += 1;
                            no = self.block(depth + 1, in_function)?;
                        }
                    }
                    self.end(line)?;
                    Kind::If(cond, yes, no)
                }
                [Token::Word(k), ..] if k == "当" => {
                    let cond = expression(header(&tokens, line)?, line)?;
                    let body = self.block(depth + 1, in_function)?;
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
                    let body = self.block(depth + 1, in_function)?;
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
    let mut pending = Vec::new();
    let mut start = 1;
    let mut nesting = 0usize;
    for (i, line) in source.lines().enumerate() {
        let line_no = i + 1;
        for token in lex(line).map_err(|e| error(line_no, e))? {
            if token == Token::Separator {
                if nesting != 0 { return Err(error(line_no, "括号内不能使用语句分隔符")); }
                if !pending.is_empty() { lines.push((start, std::mem::take(&mut pending))); }
                continue;
            }
            if pending.is_empty() { start = line_no; }
            match token {
                Token::Left => nesting += 1,
                Token::Right => nesting = nesting.checked_sub(1).ok_or_else(|| error(line_no, "没有匹配的左括号"))?,
                _ => {}
            }
            pending.push(token);
            if pending.len() > 512 { return Err(error(start, "语句过长（最多512个词法单元）")); }
        }
        if nesting == 0 && !pending.is_empty() {
            lines.push((start, std::mem::take(&mut pending)));
        }
    }
    if nesting != 0 {
        return Err(Diagnostic { line: start, message: "缺少右括号".into(), incomplete: true });
    }
    let mut p = Program { lines, pos: 0 };
    let result = p.block(0, false)?;
    if let Some((line, _)) = p.lines.get(p.pos) {
        return Err(error(*line, "没有匹配的如果或循环语句块"));
    }
    Ok(result)
}
