//! Small dense numeric operations; finite f64 results only.
use crate::Value;

fn vector(value: &Value) -> Result<Vec<f64>, String> {
    let (Value::List(items) | Value::Tuple(items)) = value else { return Err("需要数值序列".into()); };
    items.iter().map(|v| match v {
        Value::Int(n) => Ok(*n as f64),
        Value::Float(n) if n.is_finite() => Ok(*n),
        _ => Err("向量元素必须为有限数值".into()),
    }).collect()
}

fn matrix(value: &Value) -> Result<Vec<Vec<f64>>, String> {
    let (Value::List(items) | Value::Tuple(items)) = value else { return Err("需要二维序列".into()); };
    let rows = items.iter().map(vector).collect::<Result<Vec<_>, _>>()?;
    if rows.is_empty() || rows[0].is_empty() || rows.iter().any(|row| row.len() != rows[0].len()) {
        return Err("矩阵必须非空且每行等长".into());
    }
    Ok(rows)
}

fn dot(a: &[f64], b: &[f64]) -> Result<f64, String> {
    if a.len() != b.len() { return Err("向量长度不一致".into()); }
    let n: f64 = a.iter().zip(b).map(|(x, y)| x*y).sum();
    if n.is_finite() { Ok(n) } else { Err("点积超出有限范围".into()) }
}

fn rows(values: Vec<Vec<f64>>) -> Value {
    Value::List(values.into_iter().map(|row| Value::List(row.into_iter().map(Value::Float).collect::<Vec<_>>().into())).collect::<Vec<_>>().into())
}

pub(crate) fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match (name, args) {
        ("点积", [a,b]) => Ok(Value::Float(dot(&vector(a)?, &vector(b)?)?)),
        ("转置", [a]) => {
            let a = matrix(a)?;
            Ok(rows((0..a[0].len()).map(|j| a.iter().map(|row| row[j]).collect()).collect()))
        }
        ("矩阵乘法", [a,b]) => {
            let a = matrix(a)?;
            let b = matrix(b)?;
            if a[0].len() != b.len() { return Err("矩阵维度不匹配".into()); }
            let cols: Vec<Vec<f64>> = (0..b[0].len()).map(|j| b.iter().map(|row| row[j]).collect()).collect();
            let result = a.iter().map(|row| cols.iter().map(|col| dot(row,col)).collect::<Result<Vec<_>,_>>()).collect::<Result<Vec<_>,_>>()?;
            Ok(rows(result))
        }
        _ => Err(format!("{name} 参数数量不正确")),
    }
}
