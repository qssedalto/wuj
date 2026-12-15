# 甲 & 戊 · Wuj

Wuj（甲 & 戊）是一门中文原生语法的实验性编程语言，使用 Rust 实现独立字节码虚拟机，零第三方依赖，不转译为 Python。原名天枢（Tianshu），本仓库延续原有 Git 历史。

## 0.7.0 开发版

- 十种值：整数、浮点数、布尔值、文本、空、列表、元组、字典、集合、概率分布。
- 数学符号、逻辑短路、条件分支、范围循环、条件循环、容器遍历、跳出及继续。
- 函数、多参数、递归、提前返回、独立局部作用域及调用栈。
- 多行交互解释器（REPL）、字节码反汇编、语法检查。
- 可读取旧 .tsu 源文件；新源文件使用 .wuj（0.7.0 有除法等语义迁移）。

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

内置标准库覆盖容器、描述统计、数学函数、向量及矩阵运算。参阅 [标准库](docs/stdlib.md) 和 [容器规范](docs/containers.md)。

    定义 样本 为 ［12、15、18、21、24］
    输出 均值（样本）
    输出 样本方差（样本）
    输出 样本［1：4］

注意：0.5.0 起方括号用于列表和索引，花括号用于字典，不再是分组别名。

支持独立源模块及原生模块、默认参数、可变参数、异常捕获、路径复制式索引赋值、文件和系统标准库以及线性回归。详见 [运行时](docs/runtime.md)。

    ./target/release/wuj examples/运行时.wuj

## 自然数学 + Python 表达式子集

    import math
    x = 5
    f(x) = 3x² + 2x + 1
    print(f(2))
    输出 √144
    输出 Σ[i=1,100] i
    输出 ∫[x=0,1] x²
    X～N(0,1)
    输出 P(X≤1.96)

同一独立虚拟机执行；并非完整 Python 实现。/ 为真除法，// 为向下取整；^ 仍为幂。参阅 [自然数学规范及迁移](docs/notation.md)。

## 架构

源代码 → Lexer → Parser / AST → Bytecode Compiler → WujVM

核心模块职责详见 [工程架构](docs/architecture.md)。

参阅 [语言规范](docs/spec.md) 和 [变更记录](CHANGELOG.md)。

暂未指定开源许可证；公开仓库不等同于授予开源许可。
