//! Extended standard-library operations. No shell execution.
use crate::Value;
use std::{collections::BTreeMap, fs, io::Write, path::Path, time::{SystemTime, UNIX_EPOCH}};

fn text(value: &Value) -> Result<&str, String> {
    match value { Value::Text(s) => Ok(s), _ => Err("需要文本参数".into()) }
}
fn number(value: &Value) -> Result<f64, String> {
    match value {
        Value::Int(n) => Ok(*n as f64),
        Value::Float(n) if n.is_finite() => Ok(*n),
        _ => Err("需要有限数值".into()),
    }
}
fn finite(n: f64) -> Result<Value, String> {
    if n.is_finite() { Ok(Value::Float(n)) } else { Err("数值超出有限范围".into()) }
}
fn integer(value: &Value) -> Result<Value, String> {
    match value {
        Value::Int(n) => Ok(Value::Int(*n)),
        Value::Bool(b) => Ok(Value::Int(i64::from(*b))),
        Value::Float(n) if *n >= -9223372036854775808.0 && *n < 9223372036854775808.0 => Ok(Value::Int(n.trunc() as i64)),
        Value::Text(s) => s.trim().parse::<i64>().map(Value::Int).map_err(|_| "无法转换为整数".into()),
        _ => Err("无法转换为整数".into()),
    }
}
fn float(value: &Value) -> Result<Value, String> {
    match value {
        Value::Text(s) => finite(s.trim().parse::<f64>().map_err(|_| "无法转换为浮点数")?),
        Value::Bool(b) => finite(if *b { 1.0 } else { 0.0 }),
        v => finite(number(v)?),
    }
}
fn truth(value: &Value) -> bool {
    match value {
        Value::Null => false, Value::Bool(b) => *b, Value::Int(n) => *n != 0,
        Value::Float(n) => *n != 0.0, Value::Text(s) => !s.is_empty(),
        Value::List(v) | Value::Tuple(v) | Value::Set(v) => !v.is_empty(), Value::Map(v) => !v.is_empty(),
        Value::Distribution(_) => true,
    }
}
fn vector(value: &Value) -> Result<Vec<f64>, String> {
    match value {
        Value::List(items) | Value::Tuple(items) => items.iter().map(number).collect(),
        _ => Err("需要数值列表或元组".into()),
    }
}
fn pair_stats(name: &str, a: &Value, b: &Value) -> Result<Value, String> {
    let x = vector(a)?;
    let y = vector(b)?;
    if x.len() != y.len() || x.len() < 2 { return Err("两个样本长度必须相同且至少为2".into()); }
    let mut mx = 0.0;
    let mut my = 0.0;
    let mut xx = 0.0;
    let mut yy = 0.0;
    let mut xy = 0.0;
    for (i, (&x, &y)) in x.iter().zip(&y).enumerate() {
        let n = (i + 1) as f64;
        let dx = x - mx;
        let dy = y - my;
        mx += dx / n;
        my += dy / n;
        xx += dx * (x - mx);
        yy += dy * (y - my);
        xy += dx * (y - my);
    }
    if ![mx, my, xx, yy, xy].iter().all(|v| v.is_finite()) { return Err("统计运算超出有限范围".into()); }
    match name {
        "协方差" => finite(xy / (x.len() - 1) as f64),
        "相关系数" => {
            if xx <= 0.0 || yy <= 0.0 { return Err("常量样本不存在相关系数".into()); }
            finite(((xy / xx.sqrt()) / yy.sqrt()).clamp(-1.0, 1.0))
        }
        "线性回归" => {
            if xx <= 0.0 { return Err("自变量没有变化".into()); }
            let slope = xy / xx;
            let intercept = my - slope * mx;
            let mut result = BTreeMap::new();
            result.insert("斜率".into(), finite(slope)?);
            result.insert("截距".into(), finite(intercept)?);
            if yy > 0.0 {
                let r = ((xy / xx.sqrt()) / yy.sqrt()).clamp(-1.0, 1.0);
                result.insert("决定系数".into(), finite(r*r)?);
            } else { result.insert("决定系数".into(), Value::Null); }
            Ok(Value::Map(result.into()))
        }
        _ => Err("未知统计函数".into()),
    }
}
fn io_error(e: std::io::Error) -> String { format!("文件或系统错误：{e}") }

pub(crate) fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match (name, args) {
        ("整数", [v]) => integer(v),
        ("浮点数", [v]) => float(v),
        ("布尔值", [v]) => Ok(Value::Bool(truth(v))),
        ("正切", [v]) => finite(number(v)?.tan()),
        ("向下取整", [v]) => finite(number(v)?.floor()),
        ("向上取整", [v]) => finite(number(v)?.ceil()),
        ("四舍五入", [v]) => finite(number(v)?.round()),
        ("协方差" | "相关系数" | "线性回归", [a,b]) => pair_stats(name, a, b),
        ("分割", [s, sep]) => {
            let sep = text(sep)?;
            if sep.is_empty() { return Err("分隔符不能为空".into()); }
            Ok(Value::List(text(s)?.split(sep).map(|s| Value::Text(s.into())).collect::<Vec<_>>().into()))
        }
        ("连接", [seq, sep]) => {
            let (Value::List(items) | Value::Tuple(items)) = seq else { return Err("连接需要文本序列".into()); };
            Ok(Value::Text(items.iter().map(text).collect::<Result<Vec<_>,_>>()?.join(text(sep)?)))
        }
        ("替换", [s, old, new]) => Ok(Value::Text(text(s)?.replace(text(old)?, text(new)?))),
        ("去除空白", [s]) => Ok(Value::Text(text(s)?.trim().into())),
        ("读取文本", [path]) => fs::read_to_string(text(path)?).map(Value::Text).map_err(io_error),
        ("写入文本", [path, body]) => {
            fs::write(text(path)?, text(body)?).map_err(io_error)?;
            Ok(Value::Null)
        }
        ("追加文本", [path, body]) => {
            let mut file = fs::OpenOptions::new().create(true).append(true).open(text(path)?).map_err(io_error)?;
            file.write_all(text(body)?.as_bytes()).map_err(io_error)?;
            Ok(Value::Null)
        }
        ("存在", [path]) => Path::new(text(path)?).try_exists().map(Value::Bool).map_err(io_error),
        ("列出目录", [path]) => {
            let mut names = Vec::new();
            for entry in fs::read_dir(text(path)?).map_err(io_error)? {
                let name = entry.map_err(io_error)?.file_name().into_string().map_err(|_| "目录项不是 UTF-8")?;
                names.push(name);
            }
            names.sort();
            Ok(Value::List(names.into_iter().map(Value::Text).collect::<Vec<_>>().into()))
        }
        ("当前目录", []) => std::env::current_dir().map_err(io_error)?.into_os_string().into_string().map(Value::Text).map_err(|_| "当前目录不是 UTF-8".into()),
        ("环境变量", [key]) => match std::env::var(text(key)?) {
            Ok(s) => Ok(Value::Text(s)),
            Err(std::env::VarError::NotPresent) => Ok(Value::Null),
            Err(e) => Err(e.to_string()),
        },
        ("系统名称", []) => Ok(Value::Text(std::env::consts::OS.into())),
        ("处理器架构", []) => Ok(Value::Text(std::env::consts::ARCH.into())),
        ("时间戳", []) => finite(SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs_f64()),
        _ => Err(format!("{name} 参数数量或类型不正确")),
    }
}
