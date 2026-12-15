//! Immutable, shared container values; indexing and slicing use Unicode scalars.
use crate::Value;
use std::collections::BTreeMap;

pub(crate) fn map(pairs: Vec<Value>) -> Result<Value, String> {
    let mut result = BTreeMap::new();
    let (pairs, remainder) = pairs.as_chunks::<2>();
    if !remainder.is_empty() { return Err("字典键值对不完整".into()); }
    for pair in pairs {
        let Value::Text(key) = &pair[0] else { return Err("字典键必须为文本".into()); };
        result.insert(key.clone(), pair[1].clone());
    }
    Ok(Value::Map(result.into()))
}

fn integer(value: &Value) -> Result<i64, String> {
    match value { Value::Int(n) => Ok(*n), _ => Err("索引必须为整数".into()) }
}

fn offset(index: &Value, len: usize) -> Result<usize, String> {
    let n = i128::from(integer(index)?);
    let len = len as i128;
    let n = if n < 0 { n + len } else { n };
    if n < 0 || n >= len { Err("索引越界".into()) } else { Ok(n as usize) }
}

pub(crate) fn index(value: Value, key: Value) -> Result<Value, String> {
    match value {
        Value::List(items) | Value::Tuple(items) => Ok(items[offset(&key, items.len())?].clone()),
        Value::Text(s) => {
            let chars: Vec<char> = s.chars().collect();
            Ok(Value::Text(chars[offset(&key, chars.len())?].to_string()))
        }
        Value::Map(items) => {
            let Value::Text(key) = key else { return Err("字典键必须为文本".into()); };
            items.get(&key).cloned().ok_or_else(|| format!("字典中没有键：{key}"))
        }
        _ => Err("该类型不支持索引".into()),
    }
}

fn bound(v: &Value, default: i128, len: i128, positive: bool) -> Result<i128, String> {
    if *v == Value::Null { return Ok(default); }
    let n = i128::from(integer(v)?);
    let n = if n < 0 { n + len } else { n };
    Ok(if positive { n.clamp(0, len) } else { n.clamp(-1, len - 1) })
}

fn positions(len: usize, start: &Value, end: &Value, step: &Value) -> Result<Vec<usize>, String> {
    let stride = if *step == Value::Null { 1 } else { i128::from(integer(step)?) };
    if stride == 0 { return Err("切片步长不能为零".into()); }
    let len = len as i128;
    let positive = stride > 0;
    let mut n = bound(start, if positive { 0 } else { len - 1 }, len, positive)?;
    let stop = bound(end, if positive { len } else { -1 }, len, positive)?;
    let mut result = Vec::new();
    while if positive { n < stop } else { n > stop } {
        result.push(n as usize);
        n += stride;
    }
    Ok(result)
}

pub(crate) fn slice(value: Value, start: Value, end: Value, step: Value) -> Result<Value, String> {
    match value {
        Value::Text(s) => {
            let chars: Vec<char> = s.chars().collect();
            Ok(Value::Text(positions(chars.len(), &start, &end, &step)?.into_iter().map(|i| chars[i]).collect()))
        }
        Value::List(ref items) | Value::Tuple(ref items) => {
            let result: Vec<Value> = positions(items.len(), &start, &end, &step)?.into_iter().map(|i| items[i].clone()).collect();
            Ok(if matches!(value, Value::Tuple(_)) { Value::Tuple(result.into()) } else { Value::List(result.into()) })
        }
        _ => Err("该类型不支持切片".into()),
    }
}

pub(crate) fn iterable(value: Value) -> Result<std::sync::Arc<[Value]>, String> {
    match value {
        Value::List(items) | Value::Tuple(items) | Value::Set(items) => Ok(items),
        Value::Text(s) => Ok(s.chars().map(|c| Value::Text(c.to_string())).collect::<Vec<_>>().into()),
        Value::Map(items) => Ok(items.keys().cloned().map(Value::Text).collect::<Vec<_>>().into()),
        _ => Err("该类型不可遍历".into()),
    }
}

/// Persistent update: copy only containers along the indexed path.
pub(crate) fn set_path(value: Value, keys: &[Value], replacement: Value) -> Result<Value, String> {
    let Some((key, rest)) = keys.split_first() else { return Ok(replacement); };
    match value {
        Value::List(items) => {
            let at = offset(key, items.len())?;
            let updated = set_path(items[at].clone(), rest, replacement)?;
            let mut items = items.to_vec();
            items[at] = updated;
            Ok(Value::List(items.into()))
        }
        Value::Map(items) => {
            let Value::Text(key) = key else { return Err("字典键必须为文本".into()); };
            let updated = if rest.is_empty() { replacement } else {
                set_path(items.get(key).cloned().ok_or_else(|| format!("字典中没有键：{key}"))?, rest, replacement)?
            };
            let mut items = (*items).clone();
            items.insert(key.clone(), updated);
            Ok(Value::Map(items.into()))
        }
        _ => Err("索引赋值只支持列表和字典".into()),
    }
}
