//! Mathematical values and bounded numerical evaluation.
use crate::{Op, Value};
use crate::value::binary;

pub(crate) fn number(v: &Value) -> Result<f64, String> {
    match v {
        Value::Int(n) => Ok(*n as f64),
        Value::Float(n) if n.is_finite() => Ok(*n),
        _ => Err("需要有限数值".into()),
    }
}
pub(crate) fn finite(n: f64) -> Result<Value, String> {
    if n.is_finite() { Ok(Value::Float(n)) } else { Err("数值超出有限范围".into()) }
}

pub(crate) fn unary(op: Op, v: Value) -> Result<Value, String> {
    match op {
        Op::Factorial => {
            let Value::Int(n) = v else { return Err("阶乘需要非负整数".into()); };
            if !(0..=20).contains(&n) { return Err("阶乘超出 i64 范围或参数为负".into()); }
            Ok(Value::Int((1..=n).product()))
        }
        Op::Abs => match v {
            Value::Int(n) => n.checked_abs().map(Value::Int).ok_or_else(|| "整数溢出".into()),
            _ => finite(number(&v)?.abs()),
        },
        Op::Sqrt => finite(number(&v)?.sqrt()),
        Op::Cbrt => finite(number(&v)?.cbrt()),
        Op::FourthRoot => finite(number(&v)?.sqrt().sqrt()),
        _ => Err("未知数学单目运算".into()),
    }
}

pub(crate) fn cmp_int_float(a: i64, b: f64) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    if b >= -(i64::MIN as f64) { return Ordering::Less; }
    if b < i64::MIN as f64 { return Ordering::Greater; }
    match a.cmp(&(b.trunc() as i64)) {
        Ordering::Equal if b.fract() > 0.0 => Ordering::Less,
        Ordering::Equal if b.fract() < 0.0 => Ordering::Greater,
        order => order,
    }
}

pub(crate) fn equal(a: &Value, b: &Value) -> bool {
    match (a,b) {
        (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) =>
            *b >= i64::MIN as f64 && *b < -(i64::MIN as f64) && b.fract() == 0.0 && *a == *b as i64,
        (Value::Set(a), Value::Set(b)) => a.len() == b.len() && subset(a,b),
        (Value::List(a), Value::List(b)) | (Value::Tuple(a), Value::Tuple(b)) =>
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(a,b)| equal(a,b)),
        (Value::Map(a), Value::Map(b)) => a.len() == b.len() && a.iter().all(|(k,v)| b.get(k).is_some_and(|other| equal(v,other))),
        _ => a == b,
    }
}
fn subset(a: &[Value], b: &[Value]) -> bool { a.iter().all(|v| b.iter().any(|w| equal(v,w))) }
pub(crate) fn make_set(items: Vec<Value>) -> Result<Value, String> {
    let mut result = Vec::new();
    for item in items {
        if !matches!(item, Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Text(_)) {
            return Err("集合元素目前只支持标量".into());
        }
        if !result.iter().any(|v| equal(v,&item)) { result.push(item); }
    }
    Ok(Value::Set(result.into()))
}

pub(crate) fn sets(op: Op, a: Value, b: Value) -> Result<Value, String> {
    if matches!(op, Op::In | Op::NotIn) {
        let found = match &b {
            Value::List(v) | Value::Tuple(v) | Value::Set(v) => v.iter().any(|item| equal(item,&a)),
            Value::Map(v) => match &a { Value::Text(k) => v.contains_key(k), _ => false },
            Value::Text(s) => match &a { Value::Text(part) => s.contains(part), _ => return Err("文本成员需要文本".into()) },
            _ => return Err("成员运算需要容器".into()),
        };
        return Ok(Value::Bool(found == (op == Op::In)));
    }
    let (Value::Set(a), Value::Set(b)) = (a,b) else { return Err("集合运算需要两个集合".into()); };
    match op {
        Op::Union => make_set(a.iter().chain(b.iter()).cloned().collect()),
        Op::Intersect => make_set(a.iter().filter(|v| b.iter().any(|w| equal(v,w))).cloned().collect()),
        Op::Difference => make_set(a.iter().filter(|v| !b.iter().any(|w| equal(v,w))).cloned().collect()),
        Op::Subset => Ok(Value::Bool(subset(&a,&b))),
        Op::ProperSubset => Ok(Value::Bool(a.len() < b.len() && subset(&a,&b))),
        Op::Superset => Ok(Value::Bool(subset(&b,&a))),
        Op::ProperSuperset => Ok(Value::Bool(a.len() > b.len() && subset(&b,&a))),
        Op::Eq | Op::Ne => Ok(Value::Bool((a.len() == b.len() && subset(&a,&b)) == (op == Op::Eq))),
        _ => Err("不支持的集合运算".into()),
    }
}

const PANELS: u32 = 1024;
enum Evaluation {
    Fold { current: i64, end: i64, accumulator: Value, product: bool },
    Integral { a: f64, width: f64, at: u32, total: f64, correction: f64 },
    Derivative { x: f64, h: f64, first: Option<f64> },
}
pub(crate) struct MathFrame {
    pub(crate) name: String,
    state: Evaluation,
}
impl MathFrame {
    pub(crate) fn fold(name: String, start: Value, end: Value, product: bool) -> Result<Result<Self,Value>,String> {
        let (Value::Int(current), Value::Int(end)) = (start,end) else { return Err("求和/连乘边界需要整数".into()); };
        let accumulator = Value::Int(if product { 1 } else { 0 });
        if current > end { return Ok(Err(accumulator)); }
        Ok(Ok(Self { name, state: Evaluation::Fold { current,end,accumulator,product } }))
    }
    pub(crate) fn sample(name: String, start: Value, end: Value, derivative: bool) -> Result<Result<Self,Value>,String> {
        let a = number(&start)?;
        if derivative {
            let h = a.abs().max(1.0) * 1e-5;
            if !(a+h).is_finite() || !(a-h).is_finite() { return Err("求导采样点超出范围".into()); }
            Ok(Ok(Self { name, state: Evaluation::Derivative { x:a,h,first:None } }))
        } else {
            let b = number(&end)?;
            let width = b-a;
            if !width.is_finite() { return Err("积分区间超出范围".into()); }
            if width == 0.0 { return Ok(Err(Value::Float(0.0))); }
            Ok(Ok(Self { name, state: Evaluation::Integral { a,width,at:0,total:0.0,correction:0.0 } }))
        }
    }
    pub(crate) fn current(&self) -> Value {
        match &self.state {
            Evaluation::Fold {current,..} => Value::Int(*current),
            Evaluation::Integral {a,width,at,..} => Value::Float(a + width * (f64::from(*at)/f64::from(PANELS))),
            Evaluation::Derivative {x,h,first} => Value::Float(if first.is_none() { x-h } else { x+h }),
        }
    }
    pub(crate) fn advance(&mut self, value: Value) -> Result<Option<Value>, String> {
        match &mut self.state {
            Evaluation::Fold {current,end,accumulator,product} => {
                number(&value)?;
                *accumulator = binary(if *product { Op::Mul } else { Op::Add }, accumulator.clone(), value)?;
                if *current == *end { Ok(Some(accumulator.clone())) } else { *current += 1; Ok(None) }
            }
            Evaluation::Integral {width,at,total,correction,..} => {
                let weight = if *at == 0 || *at == PANELS { 1.0 } else if (*at).is_multiple_of(2) { 2.0 } else { 4.0 };
                // Weight each sample by h/3 before addition to reduce overflow.
                let term = number(&value)? * (*width / (3.0*f64::from(PANELS))) * weight;
                let next = *total + term;
                *correction += if total.abs() >= term.abs() { (*total-next)+term } else { (term-next)+*total };
                *total = next;
                if *at == PANELS { finite(*total+*correction).map(Some) } else { *at += 1; Ok(None) }
            }
            Evaluation::Derivative {x,h,first} => {
                let n = number(&value)?;
                if let Some(lo) = first {
                    finite((n-*lo)/((*x+*h)-(*x-*h))).map(Some)
                } else { *first = Some(n); Ok(None) }
            }
        }
    }
}
