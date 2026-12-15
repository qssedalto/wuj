use crate::ast::{Expr, Kind, Statement};
use crate::diagnostic::{error, Diagnostic};
use crate::lexer::lex;
use crate::token::{reserved, Token};
use crate::value::{Op, Value};

struct Expressions<'a> {
    tokens: &'a [Token],
    pos: usize,
}
impl Expressions<'_> {
    fn take(&mut self, token: &Token) -> bool {
        if self.tokens.get(self.pos) == Some(token) { self.pos += 1; true } else { false }
    }
    fn expect(&mut self, token: &Token) -> Result<(), String> {
        if self.take(token) { Ok(()) } else { Err(format!("需要符号：{token:?}")) }
    }
    fn sequence(&mut self, close: Token, depth: usize) -> Result<Vec<Expr>, String> {
        let mut items = Vec::new();
        if !self.take(&close) {
            loop {
                items.push(self.parse(0, depth + 1)?);
                if self.take(&close) { break; }
                self.expect(&Token::Comma)?;
                if self.take(&close) { break; }
            }
        }
        Ok(items)
    }
    fn optional_bound(&mut self, depth: usize) -> Result<Expr, String> {
        if matches!(self.tokens.get(self.pos), Some(Token::Colon | Token::ListRight)) {
            Ok(Expr::Literal(Value::Null))
        } else { self.parse(0, depth + 1) }
    }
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
                if self.take(&Token::Right) { Expr::Tuple(Vec::new()) }
                else {
                    let first = self.parse(0, depth + 1)?;
                    if self.take(&Token::Comma) {
                        let mut items = vec![first];
                        items.extend(self.sequence(Token::Right, depth)?);
                        Expr::Tuple(items)
                    } else { self.expect(&Token::Right)?; first }
                }
            }
            Token::ListLeft => Expr::List(self.sequence(Token::ListRight, depth)?),
            Token::MapLeft => {
                let mut pairs = Vec::new();
                if !self.take(&Token::MapRight) {
                    loop {
                        let key = self.parse(0, depth + 1)?;
                        self.expect(&Token::Colon)?;
                        let value = self.parse(0, depth + 1)?;
                        pairs.push((key, value));
                        if self.take(&Token::MapRight) { break; }
                        self.expect(&Token::Comma)?;
                        if self.take(&Token::MapRight) { break; }
                    }
                }
                Expr::Map(pairs)
            }
            _ => return Err("无效表达式".into()),
        };
        loop {
            if self.take(&Token::ListLeft) {
                let first = self.optional_bound(depth)?;
                if self.take(&Token::Colon) {
                    let end = self.optional_bound(depth)?;
                    let step = if self.take(&Token::Colon) { self.optional_bound(depth)? } else { Expr::Literal(Value::Null) };
                    self.expect(&Token::ListRight)?;
                    left = Expr::Slice(Box::new(left), Box::new(first), Box::new(end), Box::new(step));
                } else {
                    self.expect(&Token::ListRight)?;
                    left = Expr::Index(Box::new(left), Box::new(first));
                }
                continue;
            }
            let Some(Token::Operator(op)) = self.tokens.get(self.pos) else { break; };
            let op = *op;
            let Some(p) = op.precedence() else { break; };
            if p < min { break; }
            self.pos += 1;
            let right = self.parse(if op == Op::Pow { p } else { p + 1 }, depth + 1)?;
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
    fn block(&mut self, depth: usize, in_function: bool, in_loop: bool) -> Result<Vec<Statement>, Diagnostic> {
        let mut statements = Vec::new();
        while let Some((line, tokens)) = self.lines.get(self.pos).cloned() {
            if word(tokens.first(), "结束") || word(tokens.first(), "否则") { break; }
            if depth > 64 { return Err(error(line, "语句块嵌套过深")); }
            self.pos += 1;
            let kind = match tokens.as_slice() {
                [Token::Word(k)] if k == "跳出" || k == "继续" => {
                    if !in_loop { return Err(error(line, "跳出和继续只能在循环中使用")); }
                    if k == "跳出" { Kind::Break } else { Kind::Continue }
                }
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
                    let body = self.block(depth + 1, true, false)?;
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
                    let yes = self.block(depth + 1, in_function, in_loop)?;
                    let mut no = Vec::new();
                    if let Some((other_line, other)) = self.lines.get(self.pos) {
                        if word(other.first(), "否则") {
                            if other.len() != 2 || other.get(1) != Some(&Token::Colon) {
                                return Err(error(*other_line, "否则语句应写为：否则："));
                            }
                            self.pos += 1;
                            no = self.block(depth + 1, in_function, in_loop)?;
                        }
                    }
                    self.end(line)?;
                    Kind::If(cond, yes, no)
                }
                [Token::Word(k), ..] if k == "当" => {
                    let cond = expression(header(&tokens, line)?, line)?;
                    let body = self.block(depth + 1, in_function, true)?;
                    self.end(line)?;
                    Kind::While(cond, body)
                }
                [Token::Word(k), ..] if k == "对于" => {
                    let h = header(&tokens, line)?;
                    let [Token::Word(n), Token::Word(from), rest @ ..] = h else {
                        return Err(error(line, "对于语法：对于 变量 从 起点 到 终点："));
                    };
                    if from == "在" {
                        let iterable = expression(rest, line)?;
                        let n = name(n, line)?;
                        let body = self.block(depth + 1, in_function, true)?;
                        self.end(line)?;
                        statements.push(Statement { line, kind: Kind::Each(n, iterable, body) });
                        continue;
                    }
                    if from != "从" { return Err(error(line, "对于语句需要“从”或“在”")); }
                    let split = rest.iter().position(|t| word(Some(t), "到")).ok_or_else(|| error(line, "对于语句缺少“到”"))?;
                    let start = expression(&rest[..split], line)?;
                    let end = expression(&rest[split+1..], line)?;
                    let n = name(n, line)?;
                    let body = self.block(depth + 1, in_function, true)?;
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
    let mut nesting = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let line_no = i + 1;
        for token in lex(line).map_err(|e| error(line_no, e))? {
            if token == Token::Separator {
                if !nesting.is_empty() { return Err(error(line_no, "括号内不能使用语句分隔符")); }
                if !pending.is_empty() { lines.push((start, std::mem::take(&mut pending))); }
                continue;
            }
            if pending.is_empty() { start = line_no; }
            match token {
                Token::Left => nesting.push(Token::Right),
                Token::ListLeft => nesting.push(Token::ListRight),
                Token::MapLeft => nesting.push(Token::MapRight),
                Token::Right | Token::ListRight | Token::MapRight
                    if nesting.pop().as_ref() != Some(&token) => {
                        return Err(error(line_no, "括号不匹配"));
                    }
                _ => {}
            }
            pending.push(token);
            if pending.len() > 512 { return Err(error(start, "语句过长（最多512个词法单元）")); }
        }
        if nesting.is_empty() && !pending.is_empty() {
            lines.push((start, std::mem::take(&mut pending)));
        }
    }
    if !nesting.is_empty() {
        return Err(Diagnostic { line: start, message: "缺少右括号".into(), incomplete: true });
    }
    let mut p = Program { lines, pos: 0 };
    let result = p.block(0, false, false)?;
    if let Some((line, _)) = p.lines.get(p.pos) {
        return Err(error(*line, "没有匹配的如果或循环语句块"));
    }
    Ok(result)
}
