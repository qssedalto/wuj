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
    fn sample(&mut self, depth: usize, derivative: bool) -> Result<Expr, String> {
        let Some(Token::Word(n)) = self.tokens.get(self.pos) else { return Err("数值微积分需要变量".into()); };
        let n = n.clone();
        if reserved(&n) { return Err("无效微积分变量".into()); }
        self.pos += 1;
        self.expect(&Token::Assign)?;
        let start = self.parse(0, depth + 1)?;
        let end = if derivative { Expr::Literal(Value::Null) } else { self.expect(&Token::Comma)?; self.parse(0, depth + 1)? };
        self.expect(&Token::ListRight)?;
        let body = self.parse(0, depth + 1)?;
        Ok(Expr::Sample(n, Box::new(start), Box::new(end), Box::new(body), derivative))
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
            Token::Word(n) if n == "导数" && self.take(&Token::ListLeft) => {
                self.sample(depth, true)?
            }
            Token::Integral => { self.expect(&Token::ListLeft)?; self.sample(depth, false)? }
            Token::Word(mut n) if !reserved(&n) => {
                if self.take(&Token::Dot) {
                    let Some(Token::Word(member)) = self.tokens.get(self.pos) else { return Err("模块成员名缺失".into()); };
                    if reserved(member) { return Err("无效模块成员名".into()); }
                    n.push('.');
                    n.push_str(member);
                    self.pos += 1;
                }
                if self.tokens.get(self.pos) != Some(&Token::Left) {
                    Expr::Name(n)
                } else {
                    self.pos += 1;
                    let args = self.sequence(Token::Right, depth)?;
                    if n == "P" { probability_expr(args)? } else { Expr::Call(n, args) }
                }
            },
            Token::Operator(op @ (Op::Sub | Op::Add | Op::Not | Op::PyNot)) => {
                Expr::Unary(op, Box::new(self.parse(if op == Op::PyNot { 3 } else { 7 }, depth + 1)?))
            }
            Token::Bang => Expr::Unary(Op::Not, Box::new(self.parse(7, depth + 1)?)),
            Token::Root(n) => Expr::Unary(match n { 2 => Op::Sqrt, 3 => Op::Cbrt, _ => Op::FourthRoot }, Box::new(self.parse(9, depth + 1)?)),
            Token::Bar => {
                let inner = self.parse(0, depth + 1)?;
                self.expect(&Token::Bar)?;
                Expr::Unary(Op::Abs, Box::new(inner))
            }
            Token::Fold(product) => {
                self.expect(&Token::ListLeft)?;
                let Some(Token::Word(n)) = self.tokens.get(self.pos) else { return Err("求和/连乘需要索引变量".into()); };
                let n = n.clone();
                if reserved(&n) { return Err("无效求和索引".into()); }
                self.pos += 1;
                self.expect(&Token::Assign)?;
                let start = self.parse(0, depth + 1)?;
                self.expect(&Token::Comma)?;
                let end = self.parse(0, depth + 1)?;
                self.expect(&Token::ListRight)?;
                let body = self.parse(0, depth + 1)?;
                Expr::Fold(n, Box::new(start), Box::new(end), Box::new(body), product)
            }
            Token::Left => {
                if self.take(&Token::Right) { Expr::Tuple(Vec::new()) }
                else {
                    let first = self.parse(0, depth + 1)?;
                    if self.take(&Token::Comma) {
                        let mut items = vec![first];
                        items.extend(self.sequence(Token::Right, depth)?);
                        Expr::Tuple(items)
                    } else { self.expect(&Token::Right)?; Expr::Group(Box::new(first)) }
                }
            }
            Token::ListLeft => Expr::List(self.sequence(Token::ListRight, depth)?),
            Token::MapLeft => {
                if self.take(&Token::MapRight) { Expr::Map(Vec::new()) }
                else {
                    let first = self.parse(0, depth + 1)?;
                    if self.take(&Token::Colon) {
                        let mut pairs = vec![(first, self.parse(0, depth + 1)?)];
                        while !self.take(&Token::MapRight) {
                            self.expect(&Token::Comma)?;
                            if self.take(&Token::MapRight) { break; }
                            let key = self.parse(0, depth + 1)?;
                            self.expect(&Token::Colon)?;
                            pairs.push((key, self.parse(0, depth + 1)?));
                        }
                        Expr::Map(pairs)
                    } else {
                        let mut items = vec![first];
                        if !self.take(&Token::MapRight) {
                            self.expect(&Token::Comma)?;
                            items.extend(self.sequence(Token::MapRight, depth)?);
                        }
                        Expr::Set(items)
                    }
                }
            }
            _ => return Err("无效表达式".into()),
        };
        loop {
            if let Some(Token::SupPower(power)) = self.tokens.get(self.pos) {
                let power = *power;
                self.pos += 1;
                left = Expr::Binary(Op::Pow, Box::new(left), Box::new(Expr::Literal(Value::Int(power))));
                continue;
            }
            if self.take(&Token::Bang) {
                left = Expr::Unary(Op::Factorial, Box::new(left));
                continue;
            }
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
            let implicit = match self.tokens.get(self.pos) {
                Some(Token::Word(n)) if !reserved(n) => matches!(self.tokens.get(self.pos.wrapping_sub(1)), Some(Token::Literal(Value::Int(_) | Value::Float(_)) | Token::Right | Token::SupPower(_) | Token::Bang)),
                Some(Token::Left | Token::Root(_)) => matches!(self.tokens.get(self.pos.wrapping_sub(1)), Some(Token::Literal(Value::Int(_) | Value::Float(_)) | Token::Right | Token::SupPower(_) | Token::Bang)),
                _ => false,
            };
            let (op, consumed) = if implicit { (Op::Mul, 0) }
                else if let Some(Token::Operator(op)) = self.tokens.get(self.pos) {
                    if *op == Op::PyNot && self.tokens.get(self.pos+1) == Some(&Token::Operator(Op::In)) { (Op::NotIn, 2) }
                    else { (*op, 1) }
                } else { break; };
            let Some(p) = op.precedence() else { break; };
            if p < min { break; }
            self.pos += consumed;
            let right = self.parse(if op == Op::Pow { p } else { p + 1 }, depth + 1)?;
            if op.is_comparison() {
                match left {
                    Expr::Compare(first, mut rest) => { rest.push((op, right)); left = Expr::Compare(first, rest); }
                    _ => left = Expr::Compare(Box::new(left), vec![(op, right)]),
                }
            } else { left = Expr::Binary(op, Box::new(left), Box::new(right)); }
        }
        if min == 0 && word(self.tokens.get(self.pos), "if") {
            self.pos += 1;
            let cond = self.parse(1, depth + 1)?;
            if !word(self.tokens.get(self.pos), "else") { return Err("条件表达式缺少 else".into()); }
            self.pos += 1;
            let other = self.parse(0, depth + 1)?;
            left = Expr::Conditional(Box::new(cond), Box::new(left), Box::new(other));
        }
        Ok(left)
    }
}

fn probability_expr(mut args: Vec<Expr>) -> Result<Expr, String> {
    if args.len() != 1 { return Err("P 需要一个比较事件".into()); }
    let Expr::Compare(first, rest) = args.pop().unwrap() else { return Err("P 需要 X≤a 或 a<X≤b 形式的事件".into()); };
    let mut values = vec![*first];
    for (op, value) in rest {
        let symbol = match op {
            Op::Lt => "<", Op::Le => "<=", Op::Gt => ">", Op::Ge => ">=", Op::Eq => "==", Op::Ne => "!=",
            _ => return Err("P 不支持该比较".into()),
        };
        values.push(Expr::Literal(Value::Text(symbol.into())));
        values.push(value);
    }
    if !matches!(values.len(), 3 | 5) { return Err("P 只支持单边或双边事件".into()); }
    Ok(Expr::Call("$event".into(), values))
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
            if word(tokens.first(), "结束") || word(tokens.first(), "否则") || word(tokens.first(), "捕获") { break; }
            if depth > 64 { return Err(error(line, "语句块嵌套过深")); }
            self.pos += 1;
            let kind = match tokens.as_slice() {
                [Token::Word(k), rest @ ..] if k == "引入" || k == "import" => {
                    if depth != 0 { return Err(error(line, "引入只能在模块顶层使用")); }
                    match rest {
                        [Token::Word(module)] => Kind::Import(module.clone(), name(module, line)?, true),
                        [Token::Word(module), Token::Word(link), Token::Word(alias)] if link == "为" || link == "as" => Kind::Import(module.clone(), name(alias, line)?, true),
                        [Token::Literal(Value::Text(path)), Token::Word(link), Token::Word(alias)] if link == "为" => Kind::Import(path.clone(), name(alias, line)?, false),
                        _ => return Err(error(line, "引入语法：引入 数学 或 引入 「文件.wuj」 为 名称")),
                    }
                }
                [Token::Word(k), rest @ ..] if k == "抛出" => Kind::Raise(expression(rest, line)?),
                [Token::Word(k), Token::Colon] if k == "尝试" => {
                    let body = self.block(depth + 1, in_function, in_loop)?;
                    let Some((catch_line, catch)) = self.lines.get(self.pos) else {
                        return Err(Diagnostic { line, message: "尝试缺少捕获和结束".into(), incomplete: true });
                    };
                    let [Token::Word(marker), Token::Word(binding), Token::Colon] = catch.as_slice() else {
                        return Err(error(*catch_line, "需要捕获 名称："));
                    };
                    if marker != "捕获" { return Err(error(*catch_line, "需要捕获 名称：")); }
                    let binding = name(binding, *catch_line)?;
                    self.pos += 1;
                    let handler = self.block(depth + 1, in_function, in_loop)?;
                    self.end(line)?;
                    Kind::Try(body, binding, handler)
                }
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
                    let mut params: Vec<(String, Option<Expr>)> = Vec::new();
                    let mut variadic = None;
                    let mut seen_default = false;
                    let mut parser = Expressions { tokens: &rest[..rest.len()-1], pos: 0 };
                    while parser.pos < parser.tokens.len() {
                        let is_rest = parser.take(&Token::Operator(Op::Mul));
                        let Some(Token::Word(param)) = parser.tokens.get(parser.pos) else {
                            return Err(error(line, "无效的函数参数"));
                        };
                        let param = name(param, line)?;
                        parser.pos += 1;
                        if params.iter().any(|(n, _)| n == &param) { return Err(error(line, "函数参数重复")); }
                        if is_rest {
                            variadic = Some(param);
                            if parser.pos != parser.tokens.len() { return Err(error(line, "可变参数必须位于末尾")); }
                            break;
                        }
                        let default = if parser.take(&Token::Assign) {
                            seen_default = true;
                            Some(parser.parse(0, 0).map_err(|e| error(line, e))?)
                        } else {
                            if seen_default { return Err(error(line, "必需参数不能位于默认参数之后")); }
                            None
                        };
                        params.push((param, default));
                        if parser.pos == parser.tokens.len() { break; }
                        if !parser.take(&Token::Comma) || parser.pos == parser.tokens.len() {
                            return Err(error(line, "函数参数之间需要逗号"));
                        }
                    }
                    let body = self.block(depth + 1, true, false)?;
                    self.end(line)?;
                    Kind::Function(n, params, variadic, body)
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
                [Token::Word(n), Token::Assign, rest @ ..] => Kind::Define(name(n, line)?, expression(rest, line)?),
                [Token::Word(n), Token::Tilde, rest @ ..] => Kind::Define(name(n, line)?, Expr::Call("$distribution".into(), vec![expression(rest, line)?])),
                _ => {
                    let mut p = Expressions { tokens: &tokens, pos: 0 };
                    let target = p.parse(0, 0).map_err(|e| error(line, e))?;
                    if p.take(&Token::Assign) {
                        if let Expr::Call(n, args) = target {
                            if depth != 0 || n.contains('.') { return Err(error(line, "数学函数只能在模块顶层定义")); }
                            let mut params = Vec::new();
                            for arg in args {
                                let Expr::Name(param) = arg else { return Err(error(line, "数学函数参数必须是变量名")); };
                                if param.contains('.') || params.iter().any(|(n, _)| n == &param) { return Err(error(line, "无效或重复参数")); }
                                params.push((param, None));
                            }
                            let body = expression(&tokens[p.pos..], line)?;
                            statements.push(Statement { line, kind: Kind::Function(n, params, None, vec![Statement { line, kind: Kind::Return(body) }]) });
                            continue;
                        }
                        let mut path = Vec::new();
                        let mut target = target;
                        let root = loop {
                            match target {
                                Expr::Index(base, key) => { path.push(*key); target = *base; }
                                Expr::Name(n) if !n.contains('.') => break n,
                                _ => return Err(error(line, "索引赋值需要普通变量及索引路径")),
                            }
                        };
                        if path.is_empty() { return Err(error(line, "无效赋值目标")); }
                        path.reverse();
                        Kind::SetIndex(root, path, expression(&tokens[p.pos..], line)?)
                    } else {
                        if p.pos != tokens.len() { return Err(error(line, "表达式后存在多余内容")); }
                        Kind::Evaluate(target)
                    }
                }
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
