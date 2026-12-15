//! Explicit punctuation aliases. Never normalize string contents or comments.

pub(crate) fn quote_end(c: char) -> Option<char> {
    Some(match c {
        '"' => '"', '\'' => '\'', '＂' => '＂', '＇' => '＇',
        '‘' => '’', '“' => '”', '「' => '」', '『' => '』',
        '〈' => '〉', '《' => '》', '〝' => '〞', '〟' => '〟',
        '﹁' => '﹂', '﹃' => '﹄', '︽' => '︾', '︿' => '﹀',
        _ => return None,
    })
}

pub(crate) fn canonical(c: char) -> char {
    match c {
        '。' | '；' | '︒' | '︔' | '﹔' => ';',
        '、' | '︐' | '︑' | '﹐' | '﹑' => ',',
        '︓' | '﹕' => ':',
        '﹒' => '.',
        '︕' | '﹗' => '!',
        '︖' | '﹖' => '?',
        '—' | '−' | '﹣' => '-',
        '〜' => '~',
        '︵' | '﹙' | '〔' | '【' | '〖' | '〘' | '〚' | '︷' | '︹' | '︻' | '﹛' | '﹝' => '(',
        '︶' | '﹚' | '〕' | '】' | '〗' | '〙' | '〛' | '︸' | '︺' | '︼' | '﹜' | '﹞' => ')',
        '[' | '{' | '［' | '｛' => '(',
        ']' | '}' | '］' | '｝' => ')',
        '﹟' => '#', '﹠' => '&', '﹡' => '*', '﹢' => '+',
        '﹤' => '<', '﹥' => '>', '﹦' => '=', '﹨' => '\\',
        '﹩' => '$', '﹪' => '%', '﹫' => '@',
        '︰' => ':', '︳' | '︴' => '|',
        '\u{3000}' => ' ',
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        _ => c,
    }
}

// Only normalize outside quoted strings. Quotes are preserved for the lexer.
pub(crate) fn normalize(line: &str) -> String {
    let mut result = String::with_capacity(line.len());
    let mut quote = None;
    let mut escaped = false;
    let mut comment = false;
    for c in line.chars() {
        if comment {
            result.push(c);
        } else if let Some(end) = quote {
            result.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == end || (end == '〞' && c == '〟') {
                quote = None;
            }
        } else if let Some(end) = quote_end(c) {
            result.push(c);
            quote = Some(end);
        } else {
            let c = canonical(c);
            result.push(c);
            if c == '#' { comment = true; }
        }
    }
    result
}
