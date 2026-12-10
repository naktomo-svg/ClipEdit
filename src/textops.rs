//! 文字列を受け取って返すだけの処理（ウィンドウを使わない）。

/// 改行を CRLF にそろえる（LF だけ・CR だけの改行も EDIT コントロールで改行として見えるように）。
pub fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n")
}

/// 折り返して表示すると開くのが遅くなる1行の長さ（文字数）。これより長い行があるテキストは、
/// 折り返さない編集欄で開く（監査 S10・台帳 D46）。折り返すと、空白も改行もない行は長さの2乗に近く遅くなる
/// （開くまで 1 万文字 0.5 秒、2 万文字 1.4 秒、5 万文字 6.5 秒）。この上限ちょうどでは 0.3 秒。
pub const WRAP_LIMIT: usize = 5_000;

/// text に、`WRAP_LIMIT` 文字より長い行があるか。
pub fn has_long_line(text: &str) -> bool {
    // バイト数は文字数以上なので、バイト数で足りる行は数えずに済ませる
    text.split(['\r', '\n'])
        .any(|line| line.len() > WRAP_LIMIT && line.chars().count() > WRAP_LIMIT)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CharKind {
    Newline,
    Space,
    Word,
    Hiragana,
    Katakana,
    Kanji,
    Other,
}

fn char_kind(c: char) -> CharKind {
    match c {
        '\r' | '\n' => CharKind::Newline,
        c if c.is_whitespace() => CharKind::Space,
        '\u{3041}'..='\u{309F}' => CharKind::Hiragana,
        '\u{30A0}'..='\u{30FF}' | '\u{FF66}'..='\u{FF9F}' => CharKind::Katakana,
        '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '々' => {
            CharKind::Kanji
        }
        c if c.is_alphanumeric() || c == '_' => CharKind::Word,
        _ => CharKind::Other,
    }
}

/// Ctrl+Backspace で消す範囲の先頭（UTF-16 の位置）。caret の直前の改行は改行だけ、
/// それ以外は直前の空白と、その前にある同じ種類の文字（英数字・ひらがな・カタカナ・漢字・記号）の並びを消す。
pub fn prev_word_start(units: &[u16], caret: usize) -> usize {
    let mut chars = Vec::new();
    let mut index = 0;
    for c in char::decode_utf16(units[..caret].iter().copied()) {
        let c = c.unwrap_or('\u{FFFD}');
        chars.push((index, c));
        index += c.len_utf16();
    }
    let mut i = chars.len();
    let kind_at = |i: usize| char_kind(chars[i - 1].1);
    if i > 0 && kind_at(i) == CharKind::Newline {
        i -= 1;
        if chars[i].1 == '\n' && i > 0 && chars[i - 1].1 == '\r' {
            i -= 1;
        }
    } else {
        while i > 0 && kind_at(i) == CharKind::Space {
            i -= 1;
        }
        if i > 0 && kind_at(i) != CharKind::Newline {
            let kind = kind_at(i);
            while i > 0 && kind_at(i) == kind {
                i -= 1;
            }
        }
    }
    chars.get(i).map_or(caret, |&(index, _)| index)
}

/// text を行に分ける（CRLF・LF・CR をどれも1つの改行とする）。末尾が改行なら、最後の空の行は含めず true を返す。
fn split_lines(text: &str) -> (Vec<&str>, bool) {
    let mut lines = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(['\r', '\n']) {
        lines.push(&rest[..i]);
        let skip = if rest[i..].starts_with("\r\n") { 2 } else { 1 };
        rest = &rest[i + skip..];
    }
    let trailing = !text.is_empty() && rest.is_empty();
    if !trailing {
        lines.push(rest);
    }
    (lines, trailing)
}

/// 行を CRLF でつなぎ、trailing なら末尾に改行を足す。
fn join_crlf(lines: &[String], trailing: bool) -> String {
    let mut out = lines.join("\r\n");
    if trailing {
        out.push_str("\r\n");
    }
    out
}

/// 行の前後で消す空白（半角・全角の空白とタブ）。
fn is_blank_char(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\u{3000}')
}

fn trim_line(line: &str) -> &str {
    line.trim_matches(is_blank_char)
}

/// 改行をつなげるときに、空白なしでつなぐ文字（ひらがな・カタカナ・漢字・半角カナ・全角の記号）。
fn is_japanese(c: char) -> bool {
    matches!(
        char_kind(c),
        CharKind::Hiragana | CharKind::Katakana | CharKind::Kanji
    ) || matches!(c, '\u{3000}'..='\u{303F}' | '\u{FF00}'..='\u{FFEF}')
}

/// 段落（空の行・空白だけの行で区切る）の中の改行を消してつなげる（Ctrl+J）。
/// つなぎ目の前後の空白は消し、どちらかの端が日本語なら何も挟まず、そうでなければ空白1つでつなぐ。
/// 区切りの行と末尾の改行は残す。改行は CRLF にそろえる。
pub fn join_lines(text: &str) -> String {
    let (lines, trailing) = split_lines(text);
    let mut out: Vec<String> = Vec::new();
    // 直前に足した行が、段落の途中（次の行をつなげてよい）か
    let mut open = false;
    for line in lines {
        if trim_line(line).is_empty() {
            out.push(line.to_string());
            open = false;
        } else if open {
            let last = out.last_mut().expect("open なら直前の行がある");
            let head = last.trim_end_matches(is_blank_char).len();
            last.truncate(head);
            let next = line.trim_start_matches(is_blank_char);
            let japanese = last.chars().next_back().is_some_and(is_japanese)
                || next.chars().next().is_some_and(is_japanese);
            if !japanese {
                last.push(' ');
            }
            last.push_str(next);
        } else {
            out.push(line.to_string());
            open = true;
        }
    }
    join_crlf(&out, trailing)
}

/// 各行の前後の空白を消し、続く空の行を1つにし、先頭と末尾の空の行を消す（Ctrl+T）。
/// 末尾の改行は1つだけ残す。改行は CRLF にそろえる。
pub fn trim_blank(text: &str) -> String {
    let (lines, trailing) = split_lines(text);
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        let line = trim_line(line);
        if line.is_empty() && out.last().is_none_or(String::is_empty) {
            continue;
        }
        out.push(line.to_string());
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    join_crlf(&out, trailing && !out.is_empty())
}

/// UTF-16 の範囲 start..end を、それを含む行全体（改行は含めない）に広げる。
/// end の直前が改行なら（行を改行まで選んでいれば）、次の行は足さない。
pub fn line_bounds(units: &[u16], start: usize, end: usize) -> (usize, usize) {
    let is_break = |u: &u16| *u == u16::from(b'\r') || *u == u16::from(b'\n');
    let end = end.min(units.len());
    let start = start.min(end);
    let line_start = units[..start]
        .iter()
        .rposition(is_break)
        .map_or(0, |i| i + 1);
    let line_end = if end > start && is_break(&units[end - 1]) {
        end
    } else {
        units[end..]
            .iter()
            .position(is_break)
            .map_or(units.len(), |i| end + i)
    };
    (line_start, line_end)
}

/// 文字数と行数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// 改行を除いた、Unicode の文字（コードポイント）の数
    pub chars: usize,
    /// 改行の数＋1（CRLF は1つの改行）。空なら 0
    pub lines: usize,
}

/// 改行（CR・LF）を除いた、Unicode の文字（コードポイント）の数。
pub fn count_chars(text: &str) -> usize {
    text.chars().filter(|c| !matches!(c, '\r' | '\n')).count()
}

/// text の文字数と行数。
pub fn counts(text: &str) -> Counts {
    if text.is_empty() {
        return Counts::default();
    }
    let breaks = text.matches(['\r', '\n']).count() - text.matches("\r\n").count();
    Counts {
        chars: count_chars(text),
        lines: breaks + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_all_newline_kinds_to_crlf() {
        assert_eq!(normalize_newlines("a\nb"), "a\r\nb");
        assert_eq!(normalize_newlines("a\rb"), "a\r\nb");
        assert_eq!(normalize_newlines("a\r\nb"), "a\r\nb");
        assert_eq!(normalize_newlines("a\n\r\nb\r"), "a\r\n\r\nb\r\n");
        assert_eq!(normalize_newlines(""), "");
    }

    // 監査 S10: 折り返すと開くのが遅くなるほど長い行があるときだけ、折り返さない編集欄で開く
    #[test]
    fn long_line_is_detected_by_chars_not_bytes() {
        assert!(!has_long_line(""));
        assert!(
            !has_long_line(&"x".repeat(WRAP_LIMIT)),
            "ちょうど上限は折り返す"
        );
        assert!(has_long_line(&"x".repeat(WRAP_LIMIT + 1)));
        assert!(
            !has_long_line(&"あ".repeat(WRAP_LIMIT)),
            "バイト数ではなく文字数で数える"
        );
        let many_short = format!("{}\r\n", "y".repeat(100)).repeat(WRAP_LIMIT);
        assert!(
            !has_long_line(&many_short),
            "全体が長くても、行が短ければ折り返す"
        );
        let one_long = format!("短い行\r\n{}\nまた短い行", "z".repeat(WRAP_LIMIT + 1));
        assert!(has_long_line(&one_long), "途中の1行だけ長い");
    }

    fn word_start(text: &str) -> usize {
        let units: Vec<u16> = text.encode_utf16().collect();
        prev_word_start(&units, units.len())
    }

    #[test]
    fn prev_word_start_handles_ascii_words_and_spaces() {
        assert_eq!(word_start("hello world"), 6);
        assert_eq!(word_start("hello world  "), 6, "直前の空白も一緒に消す");
        assert_eq!(word_start("snake_case1"), 0);
        assert_eq!(word_start("a, b."), 4, "記号は記号だけで1語");
        assert_eq!(word_start(""), 0);
    }

    #[test]
    fn prev_word_start_splits_japanese_by_script() {
        // 「日本語のテキスト」→ テキスト / の / 日本語 の順に消える
        assert_eq!(word_start("日本語のテキスト"), 4);
        assert_eq!(word_start("日本語の"), 3);
        assert_eq!(word_start("日本語"), 0);
        assert_eq!(word_start("コーヒー"), 0, "長音記号はカタカナの一部");
    }

    #[test]
    fn prev_word_start_deletes_line_break_as_one_unit() {
        assert_eq!(word_start("abc\r\n"), 3);
        assert_eq!(word_start("abc\n"), 3);
        assert_eq!(word_start("abc\r\ndef"), 5, "改行の手前までは戻らない");
    }

    #[test]
    fn prev_word_start_counts_surrogate_pairs_as_one_char() {
        assert_eq!(word_start("ab😀😀"), 2, "絵文字は記号の扱い");
    }

    #[test]
    fn prev_word_start_uses_caret_position() {
        let units: Vec<u16> = "foo bar baz".encode_utf16().collect();
        assert_eq!(prev_word_start(&units, 7), 4);
    }

    // 候補 1: Ctrl+J は段落の中の改行をつなげる。日本語の側は空白なし、そうでなければ空白1つ
    #[test]
    fn join_lines_joins_within_paragraphs() {
        assert_eq!(join_lines("今日は\r\n晴れ"), "今日は晴れ");
        assert_eq!(join_lines("hello\r\nworld"), "hello world");
        assert_eq!(join_lines("end.\r\nNext"), "end. Next");
        assert_eq!(join_lines("日本\r\nabc"), "日本abc");
        assert_eq!(
            join_lines("abc  \r\n  日本"),
            "abc日本",
            "つなぎ目の空白は消す"
        );
        assert_eq!(
            join_lines("「引用」\r\nです"),
            "「引用」です",
            "全角の記号も日本語"
        );
        assert_eq!(join_lines("co-\r\nop"), "co- op", "行末のハイフンは残す");
        assert_eq!(join_lines("a\nb\rc"), "a b c", "LF・CR だけの改行もつなぐ");
        assert_eq!(join_lines(""), "");
    }

    #[test]
    fn join_lines_keeps_blank_lines_and_trailing_newline() {
        assert_eq!(join_lines("a\r\nb\r\n\r\nc\r\nd"), "a b\r\n\r\nc d");
        assert_eq!(
            join_lines("a\r\n  \r\nb"),
            "a\r\n  \r\nb",
            "空白だけの行も区切り"
        );
        assert_eq!(join_lines("a\r\nb\r\n"), "a b\r\n", "末尾の改行は残す");
        assert_eq!(join_lines("\r\na\r\nb"), "\r\na b");
    }

    // 候補 1: Ctrl+T は行の前後の空白と、続く空の行を消す
    #[test]
    fn trim_blank_trims_lines_and_squeezes_blank_lines() {
        assert_eq!(trim_blank("  a  \r\n\u{3000}b\t"), "a\r\nb");
        assert_eq!(trim_blank("a\r\n\r\n\r\n\r\nb"), "a\r\n\r\nb");
        assert_eq!(
            trim_blank("a\r\n \r\nb"),
            "a\r\n\r\nb",
            "空白だけの行は空の行"
        );
        assert_eq!(
            trim_blank("\r\n\r\na\r\n\r\n"),
            "a\r\n",
            "先頭と末尾の空の行は消す"
        );
        assert_eq!(trim_blank("a\nb\r\n"), "a\r\nb\r\n");
        assert_eq!(trim_blank(" \r\n "), "");
        assert_eq!(trim_blank(""), "");
    }

    #[test]
    fn counts_ignore_newlines_and_count_code_points() {
        let c = |t: &str| {
            let Counts { chars, lines } = counts(t);
            (chars, lines)
        };
        assert_eq!(c(""), (0, 0));
        assert_eq!(c("abc"), (3, 1));
        assert_eq!(c("a\r\nb"), (2, 2));
        assert_eq!(c("a\r\n"), (1, 2));
        assert_eq!(c("a\nb\rc"), (3, 3));
        assert_eq!(c("👍"), (1, 1));
        assert_eq!(c("👨\u{200D}👩\u{200D}👧"), (5, 1), "部品の数");
        assert_eq!(count_chars("a\r\nあ"), 2);
    }

    // Ctrl+T は、選んだところを含む行全体にかける（単語のダブルクリックで後ろの空白まで選ばれても、単語をくっつけない）
    #[test]
    fn line_bounds_widen_selection_to_whole_lines() {
        let b = |text: &str, start: usize, end: usize| {
            let units: Vec<u16> = text.encode_utf16().collect();
            line_bounds(&units, start, end)
        };
        assert_eq!(b("foo bar", 0, 4), (0, 7));
        assert_eq!(
            b("ab\r\ncd\r\nef", 5, 5),
            (4, 6),
            "キャレットだけならその行"
        );
        assert_eq!(b("ab\r\ncd\r\nef", 1, 5), (0, 6), "2行にまたがる");
        assert_eq!(
            b("ab\r\ncd\r\nef", 0, 4),
            (0, 4),
            "改行まで選んでいれば次の行を足さない"
        );
        assert_eq!(b("ab\ncd", 4, 4), (3, 5), "LF だけの改行");
        assert_eq!(b("", 0, 0), (0, 0));
    }
}
