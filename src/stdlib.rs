//! Native builtins, resolved after user-defined functions.
use crate::Value;

pub const BUILTINS: &[&str] = &[
    "类型", "文本", "长度", "绝对值", "平方根", "求和", "均值", "方差", "样本方差", "标准差",
];

fn exactly_one<'a>(name: &str, args: &'a [Value]) -> Result<&'a Value, String> {
    match args {
        [value] => Ok(value),
        _ => Err(format!("{name} 需要 1 个参数，实际收到 {} 个", args.len())),
    }
}

fn number(value: &Value) -> Result<f64, String> {
    let n = match value {
        Value::Int(n) => *n as f64,
        Value::Float(n) => *n,
        _ => return Err("需要数值参数（整数或浮点数）".into()),
    };
    if n.is_finite() { Ok(n) } else { Err("需要有限数值".into()) }
}

fn finite(n: f64) -> Result<Value, String> {
    if n.is_finite() { Ok(Value::Float(n)) } else { Err("数值运算超出有限范围".into()) }
}

fn sum(args: &[Value]) -> Result<Value, String> {
    if args.iter().all(|v| matches!(v, Value::Int(_))) {
        let mut total = 0i64;
        for v in args {
            if let Value::Int(n) = v {
                total = total.checked_add(*n).ok_or("整数求和溢出")?;
            }
        }
        return Ok(Value::Int(total));
    }
    // Neumaier compensated summation for mixed numeric arguments.
    let mut total: f64 = 0.0;
    let mut correction: f64 = 0.0;
    for value in args {
        let n = number(value)?;
        let next = total + n;
        correction += if total.abs() >= n.abs() { (total - next) + n } else { (n - next) + total };
        total = next;
    }
    finite(total + correction)
}

fn moments(args: &[Value], sample: bool, stddev: bool, mean_only: bool) -> Result<Value, String> {
    if args.is_empty() || (sample && args.len() < 2) {
        return Err(if sample { "样本方差至少需要 2 个数值" } else { "至少需要 1 个数值" }.into());
    }
    // Welford online variance; no subtraction of two large squared sums.
    let mut mean = 0.0;
    let mut m2 = 0.0;
    for (i, v) in args.iter().enumerate() {
        let x = number(v)?;
        let delta = x - mean;
        mean += delta / (i + 1) as f64;
        if !mean_only { m2 += delta * (x - mean); }
    }
    if mean_only { return finite(mean); }
    let divisor = (args.len() - usize::from(sample)) as f64;
    let variance = m2 / divisor;
    if !variance.is_finite() || variance < 0.0 { return Err("方差计算超出有限范围".into()); }
    finite(if stddev { variance.sqrt() } else { variance })
}

pub(crate) fn call(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    if !BUILTINS.contains(&name) { return None; }
    Some((|| match name {
        "类型" => Ok(Value::Text(match exactly_one(name, args)? {
            Value::Null => "空",
            Value::Int(_) => "整数",
            Value::Float(_) => "浮点数",
            Value::Bool(_) => "布尔值",
            Value::Text(_) => "文本",
        }.into())),
        "文本" => Ok(Value::Text(exactly_one(name, args)?.to_string())),
        "长度" => match exactly_one(name, args)? {
            Value::Text(s) => i64::try_from(s.chars().count()).map(Value::Int).map_err(|_| "文本过长".into()),
            _ => Err("长度目前只接受文本".into()),
        },
        "绝对值" => match exactly_one(name, args)? {
            Value::Int(n) => n.checked_abs().map(Value::Int).ok_or_else(|| "整数溢出".into()),
            v => finite(number(v)?.abs()),
        },
        "平方根" => {
            let n = number(exactly_one(name, args)?)?;
            if n < 0.0 { Err("平方根的参数不能为负数".into()) } else { finite(n.sqrt()) }
        }
        "求和" => sum(args),
        "均值" => moments(args, false, false, true),
        "方差" => moments(args, false, false, false),
        "样本方差" => moments(args, true, false, false),
        "标准差" => moments(args, false, true, false),
        _ => Err("未知内置函数".into()),
    })())
}
