use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    List(std::sync::Arc<[Value]>),
    Tuple(std::sync::Arc<[Value]>),
    Map(std::sync::Arc<std::collections::BTreeMap<String, Value>>),
    Set(std::sync::Arc<[Value]>),
    Distribution(crate::probability::Distribution),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => f.write_str("空"),
            Self::Int(n) => write!(f, "{n}"),
            Self::Float(n) => write!(f, "{n:?}"),
            Self::Bool(b) => f.write_str(if *b { "真" } else { "假" }),
            Self::Text(s) => f.write_str(s),
            Self::List(items) | Self::Tuple(items) => {
                let tuple = matches!(self, Self::Tuple(_));
                f.write_str(if tuple { "(" } else { "[" })?;
                for (i, value) in items.iter().enumerate() {
                    if i != 0 { f.write_str(", ")?; }
                    write!(f, "{}", value.repr())?;
                }
                if tuple && items.len() == 1 { f.write_str(",")?; }
                f.write_str(if tuple { ")" } else { "]" })
            }
            Self::Set(items) => {
                if items.is_empty() { return f.write_str("∅"); }
                f.write_str("{")?;
                for (i, value) in items.iter().enumerate() {
                    if i != 0 { f.write_str(", ")?; }
                    write!(f, "{}", value.repr())?;
                }
                f.write_str("}")
            }
            Self::Distribution(d) => write!(f, "{d}"),
            Self::Map(items) => {
                f.write_str("{")?;
                for (i, (key, value)) in items.iter().enumerate() {
                    if i != 0 { f.write_str(", ")?; }
                    write!(f, "{key:?}: {}", value.repr())?;
                }
                f.write_str("}")
            }
        }
    }
}

impl Value {
    pub(crate) fn repr(&self) -> String {
        match self { Self::Text(s) => format!("{s:?}"), _ => self.to_string() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add, Sub, Mul, Div, FloorDiv, Rem, Pow, Eq, Ne, Lt, Le, Gt, Ge, And, Or, Not,
    PyAnd, PyOr, PyNot, Factorial, Sqrt, Cbrt, FourthRoot, Abs,
    In, NotIn, Union, Intersect, Difference, Subset, ProperSubset, Superset, ProperSuperset,
}

impl Op {
    pub(crate) fn is_comparison(self) -> bool { self.precedence() == Some(3) }
    pub(crate) fn precedence(self) -> Option<u8> {
        Some(match self {
            Self::Or | Self::PyOr => 1,
            Self::And | Self::PyAnd => 2,
            Self::Eq | Self::Ne | Self::Lt | Self::Le | Self::Gt | Self::Ge |
            Self::In | Self::NotIn | Self::Subset | Self::ProperSubset | Self::Superset | Self::ProperSuperset => 3,
            Self::Union | Self::Difference => 4,
            Self::Add | Self::Sub | Self::Intersect => 5,
            Self::Mul | Self::Div | Self::FloorDiv | Self::Rem => 6,
            Self::Pow => 8,
            _ => return None,
        })
    }
}

pub(crate) fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false, Value::Bool(b) => *b, Value::Int(n) => *n != 0,
        Value::Float(n) => *n != 0.0, Value::Text(s) => !s.is_empty(),
        Value::List(v) | Value::Tuple(v) | Value::Set(v) => !v.is_empty(),
        Value::Map(v) => !v.is_empty(), Value::Distribution(_) => true,
    }
}

pub(crate) fn boolean(v: Value) -> Result<bool, String> {
    match v {
        Value::Bool(b) => Ok(b),
        _ => Err("条件及逻辑运算需要布尔值".into()),
    }
}

fn finite(n: f64) -> Result<Value, String> {
    if n.is_finite() { Ok(Value::Float(n)) } else { Err("浮点运算超出有限范围".into()) }
}

pub(crate) fn unary(op: Op, v: Value) -> Result<Value, String> {
    match (op, v) {
        (Op::Not, v) => Ok(Value::Bool(!boolean(v)?)),
        (Op::PyNot, v) => Ok(Value::Bool(!truth(&v))),
        (Op::Add, v @ (Value::Int(_) | Value::Float(_))) => Ok(v),
        (Op::Factorial | Op::Sqrt | Op::Cbrt | Op::FourthRoot | Op::Abs, v) => crate::notation_runtime::unary(op, v),
        (Op::Sub, Value::Int(n)) => n.checked_neg().map(Value::Int).ok_or_else(|| "整数溢出".into()),
        (Op::Sub, Value::Float(n)) => finite(-n),
        _ => Err("无效的单目运算".into()),
    }
}

fn float_binary(op: Op, a: f64, b: f64) -> Result<Value, String> {
    if matches!(op, Op::Div | Op::FloorDiv | Op::Rem) && b == 0.0 {
        return Err("除数不能为零".into());
    }
    match op {
        Op::Add => finite(a + b),
        Op::Sub => finite(a - b),
        Op::Mul => finite(a * b),
        Op::Div => finite(a / b),
        Op::FloorDiv => finite((a / b).floor()),
        Op::Rem => { let r = a % b; finite(if r != 0.0 && (r < 0.0) != (b < 0.0) { r + b } else { r }) },
        Op::Pow => finite(a.powf(b)),
        Op::Eq => Ok(Value::Bool(a == b)),
        Op::Ne => Ok(Value::Bool(a != b)),
        Op::Lt => Ok(Value::Bool(a < b)),
        Op::Le => Ok(Value::Bool(a <= b)),
        Op::Gt => Ok(Value::Bool(a > b)),
        Op::Ge => Ok(Value::Bool(a >= b)),
        _ => Err("无效的浮点运算".into()),
    }
}

// Mixed integer/float operations use IEEE 754 binary64 conversion.
pub(crate) fn binary(op: Op, a: Value, b: Value) -> Result<Value, String> {
    if matches!(op, Op::Eq | Op::Ne) {
        return Ok(Value::Bool(crate::notation_runtime::equal(&a,&b) == (op == Op::Eq)));
    }
    if matches!(op, Op::In | Op::NotIn | Op::Union | Op::Intersect | Op::Difference | Op::Subset | Op::ProperSubset | Op::Superset | Op::ProperSuperset) || matches!((&a, &b), (Value::Set(_), Value::Set(_))) {
        return crate::notation_runtime::sets(op, a, b);
    }
    if matches!(op, Op::Lt | Op::Le | Op::Gt | Op::Ge) {
        let order = match (&a,&b) {
            (Value::Int(a), Value::Float(b)) => Some(crate::notation_runtime::cmp_int_float(*a,*b)),
            (Value::Float(a), Value::Int(b)) => Some(crate::notation_runtime::cmp_int_float(*b,*a).reverse()),
            (Value::Text(a), Value::Text(b)) => Some(a.cmp(b)),
            _ => None,
        };
        if let Some(order) = order {
            return Ok(Value::Bool(match op { Op::Lt => order.is_lt(), Op::Le => order.is_le(), Op::Gt => order.is_gt(), _ => order.is_ge() }));
        }
    }
    match (a, b) {
        (Value::Null, Value::Null) if matches!(op, Op::Eq | Op::Ne) => Ok(Value::Bool(op == Op::Eq)),
        (Value::Null, _) | (_, Value::Null) if matches!(op, Op::Eq | Op::Ne) => Ok(Value::Bool(op == Op::Ne)),
        (Value::Int(a), Value::Int(b)) => {
            if matches!(op, Op::Div | Op::FloorDiv | Op::Rem) && b == 0 {
                return Err("除数不能为零".into());
            }
            let n = match op {
                Op::Add => a.checked_add(b),
                Op::Sub => a.checked_sub(b),
                Op::Mul => a.checked_mul(b),
                Op::Div => return float_binary(op, a as f64, b as f64),
                Op::FloorDiv => a.checked_div(b).and_then(|q| {
                    let r = a.checked_rem(b)?;
                    if r != 0 && (r < 0) != (b < 0) { q.checked_sub(1) } else { Some(q) }
                }),
                Op::Rem => a.checked_rem(b).and_then(|r| if r != 0 && (r < 0) != (b < 0) { r.checked_add(b) } else { Some(r) }),
                Op::Pow if b < 0 => return float_binary(op, a as f64, b as f64),
                Op::Pow => u32::try_from(b).ok().and_then(|exp| a.checked_pow(exp)),
                Op::Eq => return Ok(Value::Bool(a == b)),
                Op::Ne => return Ok(Value::Bool(a != b)),
                Op::Lt => return Ok(Value::Bool(a < b)),
                Op::Le => return Ok(Value::Bool(a <= b)),
                Op::Gt => return Ok(Value::Bool(a > b)),
                Op::Ge => return Ok(Value::Bool(a >= b)),
                _ => return Err("无效的整数运算".into()),
            };
            n.map(Value::Int).ok_or_else(|| "整数运算溢出".into())
        }
        (Value::Float(a), Value::Float(b)) => float_binary(op, a, b),
        (Value::Int(a), Value::Float(b)) => float_binary(op, a as f64, b),
        (Value::Float(a), Value::Int(b)) => float_binary(op, a, b as f64),
        (Value::List(a), Value::List(b)) => match op {
            Op::Add => Ok(Value::List(a.iter().chain(b.iter()).cloned().collect::<Vec<_>>().into())),
            Op::Eq => Ok(Value::Bool(a == b)),
            Op::Ne => Ok(Value::Bool(a != b)),
            _ => Err("无效的列表运算".into()),
        },
        (Value::Tuple(a), Value::Tuple(b)) => match op {
            Op::Add => Ok(Value::Tuple(a.iter().chain(b.iter()).cloned().collect::<Vec<_>>().into())),
            Op::Eq => Ok(Value::Bool(a == b)),
            Op::Ne => Ok(Value::Bool(a != b)),
            _ => Err("无效的元组运算".into()),
        },
        (Value::Map(a), Value::Map(b)) if matches!(op, Op::Eq | Op::Ne) => Ok(Value::Bool((a == b) == (op == Op::Eq))),
        (Value::Distribution(a), Value::Distribution(b)) if matches!(op, Op::Eq | Op::Ne) => Ok(Value::Bool((a == b) == (op == Op::Eq))),
        (Value::Text(a), Value::Text(b)) => match op {
            Op::Add => Ok(Value::Text(a + &b)),
            Op::Eq => Ok(Value::Bool(a == b)),
            Op::Ne => Ok(Value::Bool(a != b)),
            _ => Err("文本仅支持拼接和相等比较".into()),
        },
        (Value::Bool(a), Value::Bool(b)) => match op {
            Op::Eq => Ok(Value::Bool(a == b)),
            Op::Ne => Ok(Value::Bool(a != b)),
            Op::And => Ok(Value::Bool(a && b)),
            Op::Or => Ok(Value::Bool(a || b)),
            _ => Err("无效的布尔运算".into()),
        },
        _ => Err("数据类型不匹配".into()),
    }
}
