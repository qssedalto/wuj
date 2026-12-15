use wuj::{Vm,compile_program};
fn run(source:&str)->Vec<String>{Vm::default().line(source,false).unwrap()}
fn near(source:&str,expected:f64,tolerance:f64){
    let result=run(&format!("输出 {source}"))[0].parse::<f64>().unwrap();
    assert!((result-expected).abs()<=tolerance,"{source}: {result} != {expected}");
}

#[test]
fn python_operators_and_calls(){
    assert_eq!(run("x = 5\nprint(x ** 2, 5 / 2, -5 // 2, -5 % 2)\nprint(True and 7, 0 or 3, not [], None == 空)\nprint(10 if x > 0 else 1/0)\nprint(1 if 0 else 2)\nprint(2 in [1,2], 3 not in [1,2])\nprint(+3, -2**2, 2**-2)"),["25 2.5 -3 1","7 3 真 真","10","2","真 真","3 -4 0.25"]);
}
#[test]
fn python_native_modules_and_builtins(){
    assert_eq!(run("import math as m\nimport statistics\nprint(m.sqrt(81), m.factorial(5), statistics.mean([1,2,3]))\nprint(len(range(0,5,2)), sum(range(1,6)), sorted([3,1,2]))\nprint(list(range(4,0,-2)), tuple([1,2]), round(2.5), round(3.5))\nprint(min([2,1]), max(1,2,3), all([1,2]), any([0,0]))"),["9.0 120 2.0","3 15 [1, 2, 3]","[4, 2] (1, 2) 2 4","1 3 真 假"]);
    near("sin(π/2)",1.0,1e-15);
    near("exp(1)-e",0.0,1e-15);
}
#[test]
fn natural_math_and_functions(){
    assert_eq!(run("x=5\nf(t)=3t²+2t+1\n输出 2³+3²\n输出 √144\n输出 ∛27\n输出 ｜-25｜\n输出 5!\n输出 2x²+3x+1\n输出 f(2)\n输出 2(3+4)\n输出 3·4\n输出 2⁻³\n输出 2¹⁰"),["17","12.0","3.0","25","120","66","17","14","12","0.125","1024"]);
    assert_eq!(run("μ=3\nσ=2\nx̄=μ+σ²\n输出 x̄"),["7"]);
}
#[test]
fn comparison_chain_single_evaluation_and_short_circuit(){
    assert_eq!(run("函数 中间（）：\n输出 「一次」\n返回 2\n结束\n输出 1<中间()<3\n输出 3<2<不存在（）\n输出 1≤2≠3\n输出 9007199254740993 > 9007199254740992.0\n输出 9007199254740993 == 9007199254740992.0"),["一次","真","假","真","真","假"]);
    assert!(Vm::default().line("(1<2)<3",true).is_err());
}
#[test]
fn mathematical_sets(){
    assert_eq!(run("A={1,2,2,3}\nB={3,4}\n输出 A∪B\n输出 A∩B\n输出 A∖B\n输出 2∈A\n输出 7∉B\n输出 ∅⊂A\n输出 {3,1,2}==A\n输出 {1,1.0}\n输出 len(set([1,1,2]))"),["{1, 2, 3, 4}","{3}","{1, 2}","真","真","真","真","{1}","2"]);
    assert_eq!(run("输出 类型（{}）\n输出 类型（∅）"),["字典","集合"]);
}
#[test]
fn summation_product_and_scope(){
    assert_eq!(run("i=99\n输出 Σ[i=1,100] i\n输出 Π[i=1,5] i\n输出 Σ[i=2,1] i\n输出 Π[i=2,1] i\n输出 Σ[i=1,3] (Σ[j=1,2] i*j)\n输出 i"),["5050","120","0","1","18","99"]);
    let mut vm=Vm::with_instruction_limit(100);
    assert!(vm.line("Σ[i=1,100000] i",true).unwrap_err().contains("步数上限"));
}
#[test]
fn numerical_calculus_and_scope(){
    near("∫[x=0,1] x²",1.0/3.0,1e-12);
    near("∫[x=1,0] x²",-1.0/3.0,1e-12);
    near("导数[x=2] x³",12.0,1e-8);
    assert_eq!(run("x=99\n输出 ∫[x=1,1] 不存在（）\n输出 x"),["0.0","99"]);
    assert_eq!(run("尝试：\n输出 Σ[i=1,3] 1/(i-2)\n捕获 错误：\n输出 7\n结束\n输出 Σ[i=1,2] i"),["7","3"]);
}
#[test]
fn probability_distribution_events(){
    assert_eq!(run("X ~ N(0,1)\n输出 E(X)\n输出 Var(X)\n输出 P(X≤0)\nY～B(2,0.5)\n输出 E(Y)"),["0.0","1.0","0.5","1.0"]);
    for (expr,expected) in [("P(B(2,0.5)==1)",0.5),("P(B(2,0.5)<1)",0.25),("P(B(2,0.5)>=1)",0.75),("P(0<B(2,0.5)≤1)",0.5),("P(1≤B(2,0.5)≤1)",0.5)] {near(expr,expected,1e-14);}
    near("P(N(0,1)≤1.96)",0.9750021048517795,1e-7);
    near("P(-1<N(0,1)<1)",0.6826894921370859,2e-7);
    near("PDF(N(0,1),0)",0.3989422804014327,1e-14);
    near("CDF(U(0,2),1)",0.5,1e-15);
    near("P(Exp(2)>1)",(-2.0_f64).exp(),1e-15);
    near("正态分位数(0.975)",1.959963984540054,2e-6);
    near("P(B(1000,0.5)≤500)",0.51261250908918,1e-10);
}
#[test]
fn scientific_matrix_and_quantile(){
    near("行列式([[1,2],[3,4]])",-2.0,1e-12);
    assert_eq!(run("输出 求解线性方程([[2,0],[0,4]],[6,8])\n输出 逆矩阵([[2,0],[0,4]])\n输出 分位数([1,2,3,4],0.25)"),["[3.0, 2.0]","[[0.5, 0.0], [0.0, 0.25]]","1.75"]);
}
#[test]
fn math_diagnostics(){
    for s in ["21!","(-1)!","√(-1)","1//0","{[1]}","N(0,0)","B(2,1.1)","X~2","P(1<2)","P(N(0,1))","Σ[i=1.1,2] i","逆矩阵([[1,2],[2,4]])","分位数([],0.5)","|1", "1|2"]{
        assert!(Vm::default().line(s,true).is_err(),"{s}");
    }
    assert!(compile_program("输出 Σ[i=1,\n",true).unwrap_err().incomplete);
}
