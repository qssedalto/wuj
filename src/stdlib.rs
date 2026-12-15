//! Native builtins, resolved after user-defined functions.
use crate::Value;

pub const BUILTINS: &[&str] = &[
    "类型", "文本", "长度", "绝对值", "平方根", "求和", "均值", "方差", "样本方差", "标准差", "样本标准差", "中位数", "最小值", "最大值", "排序", "追加", "键", "值", "包含", "更新", "正弦", "余弦", "自然对数", "指数", "圆周率", "点积", "转置", "矩阵乘法",
    "整数", "浮点数", "布尔值", "正切", "向下取整", "向上取整", "四舍五入",
    "读取文本", "写入文本", "追加文本", "存在", "列出目录", "当前目录", "环境变量", "系统名称", "处理器架构", "时间戳",
    "分割", "连接", "替换", "去除空白", "协方差", "相关系数", "线性回归",
    "阶乘", "立方根", "集合", "N", "B", "U", "Exp", "E", "Var", "CDF", "PDF", "PMF",
    "正态分布", "二项分布", "均匀分布", "指数分布", "数学期望", "分位数", "正态分位数", "行列式", "求解线性方程", "逆矩阵",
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

fn data(args: &[Value]) -> &[Value] { match args { [Value::List(items) | Value::Tuple(items)] => items, _ => args } }

fn sum(args: &[Value]) -> Result<Value, String> {
    let args = data(args);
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
    let args = data(args);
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
    if let Some(result) = crate::python_compat::call(name, args) { return Some(result); }
    if let Some(result) = crate::probability::call(name, args) { return Some(result); }
    if let Some(result) = crate::science::call(name, args) { return Some(result); }
    let name = crate::python_compat::alias(name).unwrap_or(name);
    if !BUILTINS.contains(&name) { return None; }
    Some((|| match name {
        "类型" => Ok(Value::Text(match exactly_one(name, args)? {
            Value::Null => "空",
            Value::Int(_) => "整数",
            Value::Float(_) => "浮点数",
            Value::Bool(_) => "布尔值",
            Value::Text(_) => "文本",
            Value::List(_) => "列表", Value::Tuple(_) => "元组", Value::Map(_) => "字典",
            Value::Set(_) => "集合", Value::Distribution(_) => "概率分布",
        }.into())),
        "文本" => Ok(Value::Text(exactly_one(name, args)?.to_string())),
        "长度" => match exactly_one(name, args)? {
            Value::Text(s) => i64::try_from(s.chars().count()).map(Value::Int).map_err(|_| "文本过长".into()),
            Value::List(items) | Value::Tuple(items) | Value::Set(items) => i64::try_from(items.len()).map(Value::Int).map_err(|_| "容器过长".into()),
            Value::Map(items) => i64::try_from(items.len()).map(Value::Int).map_err(|_| "容器过长".into()),
            _ => Err("长度需要文本或容器".into()),
        },
        "绝对值" => match exactly_one(name, args)? {
            Value::Int(n) => n.checked_abs().map(Value::Int).ok_or_else(|| "整数溢出".into()),
            v => finite(number(v)?.abs()),
        },
        "阶乘" => crate::notation_runtime::unary(crate::Op::Factorial, exactly_one(name, args)?.clone()),
        "立方根" => crate::notation_runtime::unary(crate::Op::Cbrt, exactly_one(name, args)?.clone()),
        "集合" => match args {
            [] => crate::notation_runtime::make_set(Vec::new()),
            [value] => crate::notation_runtime::make_set(crate::containers::iterable(value.clone())?.to_vec()),
            _ => Err("集合需要零或一个可遍历值".into()),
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
        "样本标准差" => moments(args, true, true, false),
        "最小值" | "最大值" | "中位数" | "排序" => {
            let mut numbers = data(args).iter().map(number).collect::<Result<Vec<_>, _>>()?;
            if numbers.is_empty() && name != "排序" { return Err("至少需要一个数值".into()); }
            numbers.sort_by(f64::total_cmp);
            match name {
                "最小值" => finite(numbers[0]),
                "最大值" => finite(numbers[numbers.len()-1]),
                "中位数" => { let m = numbers.len()/2; finite(if numbers.len().is_multiple_of(2) { numbers[m-1]/2.0 + numbers[m]/2.0 } else { numbers[m] }) }
                _ => Ok(Value::List(numbers.into_iter().map(Value::Float).collect::<Vec<_>>().into())),
            }
        }
        "追加" => match args {
            [Value::List(items), value] => Ok(Value::List(items.iter().cloned().chain(std::iter::once(value.clone())).collect::<Vec<_>>().into())),
            _ => Err("追加需要列表和值".into()),
        },
        "键" => match exactly_one(name, args)? {
            Value::Map(items) => Ok(Value::List(items.keys().cloned().map(Value::Text).collect::<Vec<_>>().into())),
            _ => Err("键需要字典".into()),
        },
        "值" => match exactly_one(name, args)? {
            Value::Map(items) => Ok(Value::List(items.values().cloned().collect::<Vec<_>>().into())),
            _ => Err("值需要字典".into()),
        },
        "包含" => match args {
            [Value::List(items) | Value::Tuple(items) | Value::Set(items), value] => Ok(Value::Bool(items.iter().any(|v| crate::notation_runtime::equal(v, value)))),
            [Value::Map(items), Value::Text(key)] => Ok(Value::Bool(items.contains_key(key))),
            [Value::Text(text), Value::Text(part)] => Ok(Value::Bool(text.contains(part))),
            _ => Err("包含需要容器和查找值".into()),
        },
        "更新" => match args {
            [Value::Map(items), Value::Text(key), value] => {
                let mut items = (**items).clone(); items.insert(key.clone(), value.clone()); Ok(Value::Map(items.into()))
            }
            _ => Err("更新需要字典、文本键和值".into()),
        },
        "正弦" => finite(number(exactly_one(name, args)?)?.sin()),
        "余弦" => finite(number(exactly_one(name, args)?)?.cos()),
        "自然对数" => finite(number(exactly_one(name, args)?)?.ln()),
        "指数" => finite(number(exactly_one(name, args)?)?.exp()),
        "圆周率" if args.is_empty() => finite(std::f64::consts::PI),
        "圆周率" => Err("圆周率不接受参数".into()),
        "点积" | "转置" | "矩阵乘法" => crate::math::call(name, args),
        _ => crate::native::call(name, args),
    })())
}
