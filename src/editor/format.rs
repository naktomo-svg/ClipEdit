//! 編集欄の整形（Ctrl+J・Ctrl+T）。選んだ部分を置き換えて、Ctrl+Z で戻せるようにする（候補 1）。
use super::Editor;
use super::edit_ctl::{replace_selection, selection, set_selection};
use super::title::show_failure;
use crate::textops::{has_long_line, line_bounds};

impl Editor {
    /// 選んでいる部分（選んでいなければ全文。`whole_lines` なら選んだところを含む行全体）を f で整形して置き換え、
    /// 置き換えた範囲を選ぶ。変わらなければ何もしない（元に戻す履歴を上書きしない）。Ctrl+Z で戻せる。
    /// 折り返す編集欄に `WRAP_LIMIT` を超える行ができるときは、固まるので（監査 S10）置き換えずに理由を出す。
    pub(super) fn transform(&self, f: fn(&str) -> String, whole_lines: bool) {
        let edit = self.active();
        let units: Vec<u16> = self.text().encode_utf16().collect();
        let (mut start, mut end) = selection(edit);
        if start == end {
            (start, end) = (0, units.len());
        }
        let (start, end) = if whole_lines {
            line_bounds(&units, start, end)
        } else {
            let end = end.min(units.len());
            (start.min(end), end)
        };
        let before = String::from_utf16_lossy(&units[start..end]);
        let after = f(&before);
        if after == before {
            return;
        }
        if edit == self.edit {
            let whole = String::from_utf16_lossy(&units[..start]) + &after;
            if has_long_line(&(whole + &String::from_utf16_lossy(&units[end..]))) {
                let reason = "5,000 文字を超える行になり、表示が固まるため。範囲を選んでください";
                show_failure(self.hwnd, "改行をつなげられません", reason);
                return;
            }
        }
        set_selection(edit, start, end);
        replace_selection(edit, &after);
        set_selection(edit, start, start + after.encode_utf16().count());
        self.update_status();
    }
}
