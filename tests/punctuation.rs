use wuj::{compile_program, Vm};

fn run(source: &str) -> Vec<String> {
    Vm::default().line(source, false).unwrap()
}

#[test]
fn chinese_quotes_preserve_payload() {
    assert_eq!(
        run("输出 ‘甲，乙。’；输出 「你好！世界？」；输出 『甲＆戊』；输出 ＂Ａ＋１＂；输出 《书名》；输出 〝引文〟；输出 'abc'"),
        ["甲，乙。", "你好！世界？", "甲＆戊", "Ａ＋１", "书名", "引文", "abc"]
    );
    assert_eq!(run("输出 「‘’“”『』。，、；：？！……——·〈〉《》（）［］｛｝〔〕【】〖〗〘〙〚〛＜＞〝〞〟～〜／＼｜﹒⁇‼⁈⁉‽⋯⋮︐︑︒︓︔︕︖︵︶︷︸︹︺︻︼︽︾︿﹀﹁﹂﹃﹄︱︲︳︴︙︰﹐﹑﹒﹔﹕﹖﹗﹙﹚﹛﹜﹝﹞﹟﹠﹡﹢﹣﹤﹥﹦﹨﹩﹪﹫＃＄％＆＊＠＋－＝＾＿｀＂＇」"), ["‘’“”『』。，、；：？！……——·〈〉《》（）［］｛｝〔〕【】〖〗〘〙〚〛＜＞〝〞〟～〜／＼｜﹒⁇‼⁈⁉‽⋯⋮︐︑︒︓︔︕︖︵︶︷︸︹︺︻︼︽︾︿﹀﹁﹂﹃﹄︱︲︳︴︙︰﹐﹑﹒﹔﹕﹖﹗﹙﹚﹛﹜﹝﹞﹟﹠﹡﹢﹣﹤﹥﹦﹨﹩﹪﹫＃＄％＆＊＠＋－＝＾＿｀＂＇"]);
}

#[test]
fn fullwidth_numbers_operators_and_separators() {
    assert_eq!(run("定义 Ａ＿１ 为 １２；Ａ＿１ ＝ Ａ＿１ ＋ ３。输出 Ａ＿１；输出 ５﹒５／２；输出 ３＜＝４；输出 ５﹪２ ＃注释；输出 99"), ["15", "2.75", "真", "1"]);
}

#[test]
fn aliases_and_multiline_expression() {
    assert_eq!(run("函数 加【甲、乙】︓\n返回 甲﹢乙；结束\n输出 加（\n  ２、\n  ３\n）\n输出 〔２＋３〕×［４］"), ["5", "20"]);
    assert!(compile_program("输出 （1 +\n", true).unwrap_err().incomplete);
    assert!(compile_program("输出 1）", false).is_err());
}

#[test]
fn reserved_punctuation_is_not_silently_discarded() {
    for source in ["输出 1？", "输出 1……", "输出 2＾3", "输出 1｜2", "输出 1·2", "输出 1⋮2"] {
        assert!(compile_program(source, false).is_err(), "{source}");
    }
}
