# 甲 & 戊 · Wuj

Wuj（甲 & 戊）是一门中文原生语法的实验性编程语言，使用 Rust 实现独立字节码虚拟机，零第三方依赖，不转译为 Python。原名天枢（Tianshu），本仓库延续原有 Git 历史。

## 0.4.3 开发版

- 五种值：整数、浮点数、布尔值、文本、空。
- 数学符号、逻辑短路、条件分支、范围循环和条件循环。
- 函数、多参数、递归、提前返回、独立局部作用域及调用栈。
- 多行交互解释器（REPL）、字节码反汇编、语法检查。
- 旧 .tsu 源文件兼容；新源文件使用 .wuj。

当前为开发源码，构建和测试状态以 CI 为准。

## 构建

    cargo test --all-targets
    cargo clippy --all-targets -- -D warnings
    cargo build --release
    ./target/release/wuj --version
    ./target/release/wuj
    ./target/release/wuj examples/函数.wuj
    ./target/release/wuj -q
    ./target/release/wuj -c '输出 2 + 3'
    ./target/release/wuj run examples/函数.wuj
    ./target/release/wuj dis examples/函数.wuj
    ./target/release/wuj check examples/函数.wuj

## 示例

    函数 阶乘（数）：
        如果 数 ≤ 1：
            返回 1
        结束
        返回 数 × 阶乘（数 - 1）
    结束

    输出 阶乘（10）

预期输出 3628800。

交互式提示符采用 >>> 和 ...；脚本及管道模式不输出横幅或提示符。详情见 [CLI 设计](docs/cli.md)。

支持终端 bracketed paste 多行粘贴、全角数字及运算符、中文引号、分号和括号内跨行表达式。详见 [标点兼容规范](docs/punctuation.md)。

内置函数包括类型、文本、长度、绝对值、平方根、求和、均值、方差、样本方差和标准差。参阅 [标准库](docs/stdlib.md)。

## 架构

源代码 → Lexer → Parser / AST → Bytecode Compiler → WujVM

核心模块职责详见 [工程架构](docs/architecture.md)。

参阅 [语言规范](docs/spec.md) 和 [变更记录](CHANGELOG.md)。

暂未指定开源许可证；公开仓库不等同于授予开源许可。
