//! Finite distribution values; N(mu, variance), B(n,p), U(a,b), Exp(rate).
use crate::{Value, notation_runtime::{number,finite}};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Distribution {
    Normal { mean: f64, variance: f64 },
    Binomial { n: u32, p: f64 },
    Uniform { a: f64, b: f64 },
    Exponential { rate: f64 },
}
impl fmt::Display for Distribution {
    fn fmt(&self,f:&mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Normal{mean,variance} => write!(f,"N({mean:?}, {variance:?})"),
            Self::Binomial{n,p} => write!(f,"B({n}, {p:?})"),
            Self::Uniform{a,b} => write!(f,"U({a:?}, {b:?})"),
            Self::Exponential{rate} => write!(f,"Exp({rate:?})"),
        }
    }
}

// Abramowitz-Stegun 26.2.17, absolute CDF error approximately 7.5e-8.
// Evaluate the small tail directly, not as 1 minus a rounded CDF.
fn normal_tail(z: f64) -> f64 {
    if z == 0.0 { return 0.5; }
    let t = 1.0/(1.0+0.2316419*z);
    let poly = t*(0.319381530+t*(-0.356563782+t*(1.781477937+t*(-1.821255978+t*1.330274429))));
    (-0.5*z*z).exp()/((2.0*std::f64::consts::PI).sqrt())*poly
}
fn normal_cdf(z:f64)->f64 {
    if z < 0.0 { normal_tail(-z) } else { 1.0-normal_tail(z) }
}
fn binomial_mass(n:u32,p:f64,k:u32)->f64 {
    if k>n {return 0.0;}
    if p==0.0 {return if k==0 {1.0} else {0.0};}
    if p==1.0 {return if k==n {1.0} else {0.0};}
    let small=k.min(n-k);
    let mut log_choose=0.0;
    for j in 1..=small { log_choose += (f64::from(n-small+j)/f64::from(j)).ln(); }
    (log_choose+f64::from(k)*p.ln()+f64::from(n-k)*(-p).ln_1p()).exp()
}
fn binomial_cdf(n:u32,p:f64,k:f64)->f64 {
    if k<0.0{return 0.0;}
    if k>=f64::from(n){return 1.0;}
    let k=k.floor() as u32;
    if p==0.0{return 1.0;}
    if p==1.0{return 0.0;}
    // Sum starting at the boundary nearest the mode, moving toward its tail.
    // The first mass is computed in log space, avoiding underflow from p(0).
    if f64::from(k)<(f64::from(n)+1.0)*p {
        let mut mass=binomial_mass(n,p,k);
        let mut total=mass;
        for j in (1..=k).rev() {
            mass *= (f64::from(j)/f64::from(n-j+1))*((1.0-p)/p);
            total+=mass;
            if mass==0.0 {break;}
        }
        total.clamp(0.0,1.0)
    } else {
        let mut mass=binomial_mass(n,p,k+1);
        let mut total=mass;
        for j in k+1..n {
            mass *= (f64::from(n-j)/f64::from(j+1))*(p/(1.0-p));
            total+=mass;
            if mass==0.0 {break;}
        }
        (1.0-total).clamp(0.0,1.0)
    }
}
impl Distribution {
    fn mean(&self)->f64 {match *self {
        Self::Normal{mean,..}=>mean, Self::Binomial{n,p}=>f64::from(n)*p,
        Self::Uniform{a,b}=>a/2.0+b/2.0, Self::Exponential{rate}=>1.0/rate,
    }}
    fn variance(&self)->f64 {match *self {
        Self::Normal{variance,..}=>variance, Self::Binomial{n,p}=>f64::from(n)*p*(1.0-p),
        Self::Uniform{a,b}=>((b-a)/12.0_f64.sqrt()).powi(2), Self::Exponential{rate}=>(1.0/rate).powi(2),
    }}
    fn cdf(&self,x:f64,strict:bool)->f64 {match *self {
        Self::Normal{mean,variance}=>normal_cdf((x-mean)/variance.sqrt()),
        Self::Binomial{n,p}=>binomial_cdf(n,p,if strict{x.ceil()-1.0}else{x.floor()}),
        Self::Uniform{a,b}=>if x<=a{0.0}else if x>=b{1.0}else{(x-a)/(b-a)},
        Self::Exponential{rate}=>if x<=0.0{0.0}else{-(-rate*x).exp_m1()},
    }}
    fn upper(&self,x:f64,include:bool)->f64 { match *self {
        Self::Normal{mean,variance}=>normal_cdf(-(x-mean)/variance.sqrt()),
        Self::Exponential{rate}=>if x<=0.0{1.0}else{(-rate*x).exp()},
        _=>1.0-self.cdf(x,include),
    }}
    fn mass(&self,x:f64)->f64 {match *self {
        Self::Binomial{n,p}
    if x>=0.0 && x<=f64::from(n) && x.fract()==0.0 => binomial_mass(n,p,x as u32),
        _=>0.0,
    }}
    fn pdf(&self,x:f64)->Result<Value,String> {
        finite(match *self {
            Self::Normal{mean,variance}=>{let z=(x-mean)/variance.sqrt();(-0.5*z*z).exp()/(variance.sqrt()*(2.0*std::f64::consts::PI).sqrt())},
            Self::Uniform{a,b}=>if x>=a && x<=b{1.0/(b-a)}else{0.0},
            Self::Exponential{rate}=>if x>=0.0{rate*(-rate*x).exp()}else{0.0},
            Self::Binomial{..}=>return Err("离散分布请使用 PMF".into()),
        })
    }
}
fn distribution(v:&Value)->Result<&Distribution,String>{match v{Value::Distribution(d)=>Ok(d),_=>Err("需要概率分布".into())}}
fn symbol(v:&Value)->Result<&str,String>{match v{Value::Text(s)=>Ok(s),_=>Err("无效概率事件".into())}}
fn reverse(s:&str)->&str{match s{"<"=>">","<="=>">=",">"=>"<",">="=>"<=",_=>s}}
fn single(d:&Distribution,op:&str,x:f64)->Result<f64,String>{Ok(match op{
    "<"=>d.cdf(x,true),"<="=>d.cdf(x,false),">"=>d.upper(x,false),">="=>d.upper(x,true),
    "=="=>d.mass(x),"!="=>1.0-d.mass(x),_=>return Err("无效概率比较".into()),
})}
fn event(args:&[Value])->Result<Value,String>{
    let result=match args{
        [a,op,b]=>{
            let op=symbol(op)?;
            if let Value::Distribution(d)=a{single(d,op,number(b)?)?}
            else{single(distribution(b)?,reverse(op),number(a)?)?}
        }
        [a,op1,d,op2,b]=>{
            let d=distribution(d)?;
            let (a,b)=(number(a)?,number(b)?);
            let (left,right)=(reverse(symbol(op1)?),symbol(op2)?);
            // Two opposing interval bounds; accept ascending or descending notation.
            let (lo,lc,hi,hc)=match (left,right){
                (">"|">=","<"|"<=")=>(a,left==">=",b,right=="<="),
                ("<"|"<=",">"|">=")=>(b,right==">=",a,left=="<="),
                _=>return Err("双边事件需要一侧下界和一侧上界".into()),
            };
            if lo>hi || (lo==hi && !(lc&&hc)){0.0}
            else if lo==hi{d.mass(lo)}
            else{
                let upper=d.cdf(hi,!hc);
                let lower=d.cdf(lo,lc);
                if lower>0.5 {(d.upper(lo,lc)-d.upper(hi,!hc)).max(0.0)}else{(upper-lower).max(0.0)}
            }
        }
        _=>return Err("无效概率事件".into()),
    };
    finite(result.clamp(0.0,1.0))
}
fn quantile(p:f64)->Result<Value,String>{
    if !(0.0<p&&p<1.0){return Err("概率必须在 0 与 1 之间".into());}
    let (mut lo,mut hi)=(-38.0,38.0);
    for _ in 0..100 {let m=(lo+hi)/2.0;if normal_cdf(m)<p{lo=m}else{hi=m}}
    finite((lo+hi)/2.0)
}
pub(crate) fn call(name:&str,args:&[Value])->Option<Result<Value,String>>{
    let name=match name{
        "正态分布"=>"N","二项分布"=>"B","均匀分布"=>"U","指数分布"=>"Exp","数学期望"=>"E",n=>n,
    };
    if !matches!(name,"N"|"B"|"U"|"Exp"|"E"|"Var"|"CDF"|"PDF"|"PMF"|"正态分位数"|"$event"|"$distribution"){return None;}
    Some((||match(name,args){
        ("N",[m,v])=>{let(mean,variance)=(number(m)?,number(v)?);if variance<=0.0{return Err("正态方差必须为正".into());}Ok(Value::Distribution(Distribution::Normal{mean,variance}))}
        ("B",[Value::Int(n),p])=>{let p=number(p)?;if !(0..=100000).contains(n)||!(0.0..=1.0).contains(&p){return Err("二项分布需要 0≤n≤100000 且 0≤p≤1".into());}Ok(Value::Distribution(Distribution::Binomial{n:*n as u32,p}))}
        ("U",[a,b])=>{let(a,b)=(number(a)?,number(b)?);if b<=a||!(b-a).is_finite(){return Err("均匀分布需要有限正区间宽度".into());}Ok(Value::Distribution(Distribution::Uniform{a,b}))}
        ("Exp",[r])=>{let rate=number(r)?;if rate<=0.0{return Err("指数分布速率必须为正".into());}Ok(Value::Distribution(Distribution::Exponential{rate}))}
        ("E",[v])=>finite(distribution(v)?.mean()),
        ("Var",[v])=>finite(distribution(v)?.variance()),
        ("CDF",[d,x])=>finite(distribution(d)?.cdf(number(x)?,false)),
        ("PDF",[d,x])=>distribution(d)?.pdf(number(x)?),
        ("PMF",[d,x])=>{let d=distribution(d)?;if !matches!(d,Distribution::Binomial{..}){return Err("连续分布请使用 PDF".into());}finite(d.mass(number(x)?))}
        ("正态分位数",[p])=>quantile(number(p)?),
        ("$event",args)=>event(args),
        ("$distribution",[v])=>{distribution(v)?;Ok(v.clone())}
        _=>Err(format!("{name} 参数数量或类型不正确")),
    })())
}
