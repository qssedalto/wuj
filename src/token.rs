//! Lexical vocabulary and reserved words.
use crate::value::{Op, Value};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
    Word(String), Literal(Value), Operator(Op), Left, Right, ListLeft, ListRight, MapLeft, MapRight, Colon, Assign, Comma, Separator, Dot, Bang, Bar, SupPower(i64), Root(u8), Fold(bool), Integral, Tilde,
}

pub(crate) fn reserved(s: &str) -> bool {
    matches!(s, "定义" | "为" | "输出" | "如果" | "否则" | "结束" | "当" | "对于" | "从" | "到" | "真" | "假" | "且" | "或" | "非" | "退出" | "函数" | "返回" | "空" | "在" | "跳出" | "继续" | "引入" | "尝试" | "捕获" | "抛出" | "import" | "as" | "if" | "else")
}

