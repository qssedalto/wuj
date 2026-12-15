use wuj::{ExecutionError, Interpreter, Vm, BUILTINS};

fn run(source: &str) -> Vec<String> {
    Vm::default().line(source, false).unwrap()
}

#[test]
fn builtin_math_and_types() {
    assert_eq!(run("输出 绝对值（-5）\n输出 平方根（9）\n输出 类型（3.0）\n输出 长度（「甲戊😀」）\n输出 文本（真）"), ["5", "3.0", "浮点数", "3", "真"]);
    assert!(BUILTINS.contains(&"均值"));
}

#[test]
fn descriptive_statistics() {
    assert_eq!(run("输出 求和（1、2、3、4、5）\n输出 均值（1、2、3、4、5）\n输出 方差（1、2、3、4、5）\n输出 样本方差（1、2、3、4、5）\n输出 标准差（2、4）"), ["15", "3.0", "2.0", "2.5", "1.0"]);
    assert_eq!(run("输出 求和（1e16、1.0、-1e16）\n输出 方差（1000000001、1000000002、1000000003）"), ["1.0", "0.6666666666666666"]);
}

#[test]
fn builtin_validation_and_shadowing() {
    for source in ["平方根（-1）", "均值（）", "样本方差（1）", "求和（真）", "求和（9223372036854775807、1）", "长度（1）", "类型（）", "不存在（）"] {
        assert!(Vm::default().line(source, true).is_err(), "{source}");
    }
    assert_eq!(run("函数 均值（甲）：\n返回 甲\n结束\n输出 均值（9）"), ["9"]);
}

#[test]
fn interpreter_persists_state_and_classifies_errors() {
    let mut interpreter = Interpreter::default();
    interpreter.execute("定义 甲 为 3", false).unwrap();
    assert_eq!(interpreter.execute("甲 + 2", true).unwrap(), ["5"]);
    assert!(matches!(interpreter.execute("如果 真：", true), Err(ExecutionError::Compile(e)) if e.incomplete));
    let mut output = Vec::new();
    let result = interpreter.execute_with_output("输出 甲\n输出 1 / 0", false, |s| {
        output.push(s.to_owned());
        Ok(())
    });
    assert!(matches!(result, Err(ExecutionError::Runtime(_))));
    assert_eq!(output, ["3"]);
}
