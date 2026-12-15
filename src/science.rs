//! Small dense linear systems with partial pivoting, and type-7 quantiles.
use crate::{Value, notation_runtime::{number,finite}};

fn vector(v:&Value)->Result<Vec<f64>,String>{
    match v{Value::List(items)|Value::Tuple(items)=>items.iter().map(number).collect(),_=>Err("需要数值序列".into())}
}
fn square(v:&Value)->Result<Vec<Vec<f64>>,String>{
    let (Value::List(items)|Value::Tuple(items))=v else{return Err("需要矩阵".into());};
    if items.is_empty()||items.len()>256{return Err("方阵阶数必须为 1 至 256".into());}
    let a=items.iter().map(vector).collect::<Result<Vec<_>,_>>()?;
    if a.iter().any(|row|row.len()!=a.len()){return Err("需要方阵".into());}
    Ok(a)
}
fn pivot(a:&[Vec<f64>],k:usize)->usize{
    (k..a.len()).max_by(|&i,&j|a[i][k].abs().total_cmp(&a[j][k].abs())).unwrap_or(k)
}
fn determinant(mut a:Vec<Vec<f64>>)->Result<Value,String>{
    let n=a.len();let mut det=1.0;
    for k in 0..n{
        let p=pivot(&a,k);
        if a[p][k]==0.0{return finite(0.0);}
        if p!=k{a.swap(p,k);det = -det;}
        let d=a[k][k];det*=d;
        let row=a[k].clone();
        for r in a.iter_mut().skip(k+1){
            let factor=r[k]/d;
            for (v,&u) in r.iter_mut().zip(&row).skip(k+1){*v-=factor*u;if !v.is_finite(){return Err("消元超出有限范围".into());}}
        }
    }finite(det)
}
fn solve(mut a:Vec<Vec<f64>>,mut b:Vec<Vec<f64>>)->Result<Vec<Vec<f64>>,String>{
    let n=a.len();
    for k in 0..n{
        let p=pivot(&a,k);
        if a[p][k]==0.0{return Err("矩阵奇异".into());}
        a.swap(p,k);b.swap(p,k);
        let d=a[k][k];
        for v in &mut a[k]{*v/=d;}
        for v in &mut b[k]{*v/=d;}
        if a[k].iter().chain(&b[k]).any(|v|!v.is_finite()){return Err("消元超出有限范围".into());}
        let row=a[k].clone();let rhs=b[k].clone();
        for i in 0..n{
            if i==k{continue;}
            let factor=a[i][k];
            for(v,&u)in a[i].iter_mut().zip(&row){*v-=factor*u;}
            for(v,&u)in b[i].iter_mut().zip(&rhs){*v-=factor*u;}
            if a[i].iter().chain(&b[i]).any(|v|!v.is_finite()){return Err("消元超出有限范围".into());}
        }
    }Ok(b)
}
fn list(v:Vec<f64>)->Value{Value::List(v.into_iter().map(Value::Float).collect::<Vec<_>>().into())}
pub(crate) fn call(name:&str,args:&[Value])->Option<Result<Value,String>>{
    if !matches!(name,"分位数"|"行列式"|"求解线性方程"|"逆矩阵"){return None;}
    Some((||match(name,args){
        ("分位数",[v,p])=>{
            let mut a=vector(v)?;let p=number(p)?;
            if a.is_empty()||!(0.0..=1.0).contains(&p){return Err("分位数需要非空样本和 0≤p≤1".into());}
            a.sort_by(f64::total_cmp);
            let h=p*(a.len()-1) as f64;let i=h.floor() as usize;let w=h-i as f64;
            finite(a[i]*(1.0-w)+a[(i+1).min(a.len()-1)]*w)
        }
        ("行列式",[a])=>determinant(square(a)?),
        ("求解线性方程",[a,b])=>{
            let a=square(a)?;let b=vector(b)?;
            if b.len()!=a.len(){return Err("右端向量维度不匹配".into());}
            Ok(list(solve(a,b.into_iter().map(|v|vec![v]).collect())?.into_iter().map(|r|r[0]).collect()))
        }
        ("逆矩阵",[a])=>{
            let a=square(a)?;let n=a.len();
            let eye=(0..n).map(|i|(0..n).map(|j|if i==j{1.0}else{0.0}).collect()).collect();
            Ok(Value::List(solve(a,eye)?.into_iter().map(list).collect::<Vec<_>>().into()))
        }
        _=>Err(format!("{name} 参数数量或类型不正确")),
    })())
}
