//! Selected Python expression spellings; not a CPython implementation.
use crate::{Op, Value, containers, notation_runtime::{number,finite}};
use crate::value::binary;

pub(crate) fn alias(name:&str)->Option<&'static str>{
    Some(match name{
        "abs"=>"绝对值","sqrt"=>"平方根","cbrt"=>"立方根","sin"=>"正弦","cos"=>"余弦","tan"=>"正切",
        "exp"=>"指数","factorial"=>"阶乘","len"=>"长度","int"=>"整数","float"=>"浮点数","bool"=>"布尔值","str"=>"文本",
        "mean"=>"均值","median"=>"中位数","variance"=>"样本方差","pvariance"=>"方差","stdev"=>"样本标准差","pstdev"=>"标准差",
        "covariance"=>"协方差","correlation"=>"相关系数","set"=>"集合",
        _=>return None,
    })
}
fn int(v:&Value)->Result<i64,String>{match v{Value::Int(n)=>Ok(*n),_=>Err("range 需要整数参数".into())}}
fn range(args:&[Value])->Result<Value,String>{
    let(start,end,step)=match args{[end]=>(0,int(end)?,1),[start,end]=>(int(start)?,int(end)?,1),[start,end,step]=>(int(start)?,int(end)?,int(step)?),_=>return Err("range 需要 1 至 3 个参数".into())};
    if step==0{return Err("range 步长不能为零".into());}
    let(mut i,end,step)=(i128::from(start),i128::from(end),i128::from(step));
    let mut items=Vec::new();
    while if step>0{i<end}else{i>end}{
        if items.len()>=1_000_000{return Err("range 最多生成一百万个元素".into());}
        items.push(Value::Int(i as i64));i+=step;
    }
    Ok(Value::List(items.into()))
}
fn order(a:&Value,b:&Value)->std::cmp::Ordering{
    match(a,b){
        (Value::Int(a),Value::Int(b))=>a.cmp(b),
        (Value::Text(a),Value::Text(b))=>a.cmp(b),
        (Value::Int(a),Value::Float(b))=>crate::notation_runtime::cmp_int_float(*a,*b),
        (Value::Float(a),Value::Int(b))=>crate::notation_runtime::cmp_int_float(*b,*a).reverse(),
        _=>number(a).unwrap_or_default().total_cmp(&number(b).unwrap_or_default()),
    }
}
fn ordered(name:&str,args:&[Value])->Result<Value,String>{
    let mut items=match args{
        [v]=>containers::iterable(v.clone())?.to_vec(),
        _ if name!="sorted"=>args.to_vec(),
        _=>return Err("sorted 需要一个序列".into()),
    };
    if !items.iter().all(|v|matches!(v,Value::Int(_)|Value::Float(_))) && !items.iter().all(|v|matches!(v,Value::Text(_))){return Err("排序需要数值或文本同类序列".into());}
    if name=="sorted"{items.sort_by(order);return Ok(Value::List(items.into()));}
    if name=="min"{items.into_iter().min_by(order)}else{items.into_iter().max_by(order)}.ok_or_else(||"空序列没有最值".into())
}
pub(crate) fn call(name:&str,args:&[Value])->Option<Result<Value,String>>{
    if !matches!(name,"range"|"list"|"tuple"|"pow"|"log"|"floor"|"ceil"|"sum"|"sorted"|"min"|"max"|"round"|"all"|"any"|"fabs"){return None;}
    Some((||match(name,args){
        ("range",a)=>range(a),
        ("list"|"tuple",[])=>Ok(if name=="list"{Value::List(Vec::new().into())}else{Value::Tuple(Vec::new().into())}),
        ("list"|"tuple",[v])=>{let v=containers::iterable(v.clone())?;Ok(if name=="list"{Value::List(v)}else{Value::Tuple(v)})},
        ("pow",[a,b])=>binary(Op::Pow,a.clone(),b.clone()),
        ("fabs",[v])=>finite(number(v)?.abs()),
        ("log",[v])=>finite(number(v)?.ln()),
        ("log",[v,b])=>finite(number(v)?.ln()/number(b)?.ln()),
        ("floor"|"ceil",[v])=>{
            if let Value::Int(n)=v{return Ok(Value::Int(*n));}
            let x=number(v)?;
            let n=if name=="floor"{x.floor()}else{x.ceil()};
            if !(i64::MIN as f64..-(i64::MIN as f64)).contains(&n){return Err("取整超出 i64 范围".into());}
            Ok(Value::Int(n as i64))
        }
        ("round",[v])=>{
            if let Value::Int(n)=v{return Ok(Value::Int(*n));}
            let n=number(v)?.round_ties_even();
            if !(i64::MIN as f64..-(i64::MIN as f64)).contains(&n){return Err("取整超出 i64 范围".into());}
            Ok(Value::Int(n as i64))
        }
        ("sum",[v])|("sum",[v,_])=>{
            let values=containers::iterable(v.clone())?;
            let mut total=args.get(1).cloned().unwrap_or(Value::Int(0));
            for v in values.iter(){total=binary(Op::Add,total,v.clone())?;}Ok(total)
        }
        ("sorted"|"min"|"max",a)=>ordered(name,a),
        ("all"|"any",[v])=>{
            let seq=containers::iterable(v.clone())?;
            Ok(Value::Bool(if name=="all"{seq.iter().all(crate::value::truth)}else{seq.iter().any(crate::value::truth)}))
        }
        _=>Err(format!("{name} 参数数量或类型不正确")),
    })())
}
