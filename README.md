# 天枢 · Tianshu

天枢是一门中文原生语法的实验性编程语言，以 Rust 实现，零第三方依赖，不转译为 Python。

## 当前版本

0.3.0 开发版：模块化解释器、完整程序 AST、内存字节码编译器、栈式虚拟机、多行 REPL、浮点数、布尔值、条件分支与循环。源码已编写，构建及运行结果以实际测试为准。

## 构建与运行

    cargo fmt
    cargo test
    cargo clippy --all-targets -- -D warnings
    cargo build --release
    ./target/release/tianshu --version
    ./target/release/tianshu
    ./target/release/tianshu run examples/控制流.tsu
    ./target/release/tianshu dis examples/控制流.tsu
    ./target/release/tianshu check examples/控制流.tsu

## 示例

    定义 总和 为 0
    对于 数字 从 1 到 100：
        总和 = 总和 + 数字
    结束
    输出 总和

预期输出 5050。交互式解释器保留变量，自动等待未完成的语句块，输入退出结束。

## 架构

源代码 → Lexer → Parser → AST → Bytecode → VM

详见 [语言规范](docs/spec.md)。

## 后续路线

- 函数、递归、局部作用域及调用栈。
- 容器、模块系统、数学统计标准库。
- 持久化字节码及跨平台发行。

暂未指定开源许可证；公开仓库不等同于授予开源许可。
