//! 編集欄の下の表示欄。左に文字数と行数、右に整形のキーの説明を出す（候補 1）。
use windows::Win32::Foundation::{HINSTANCE, HWND};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, MoveWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WS_CHILD, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use super::edit_ctl::selection;
use super::edit_ctl::{set_text, window_text};
use super::{Editor, dpi};
use crate::textops::Counts;
use crate::textops::{count_chars, counts};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONUP, WM_MOUSEMOVE,
};

// STATIC の書式（winuser.h）。windows クレートでは Win32_System_SystemServices にあり、そのためだけに機能を足さない
/// `&` を下線の印として扱わない
const SS_NOPREFIX: u32 = 0x80;
/// 右寄せ
const SS_RIGHT: u32 = 0x2;
/// 左寄せで折り返さない（幅が足りないと2行目に回って見えなくなるのを防ぐ）
const SS_LEFTNOWORDWRAP: u32 = 0xC;
/// 入りきらないときは末尾を「…」にする
const SS_ENDELLIPSIS: u32 = 0x4000;

/// `WM_MOUSEMOVE` の wParam で、左ボタンが押されている印（winuser.h）
const MK_LBUTTON: usize = 0x1;

/// 右の表示欄に出す、整形のキーの説明。
pub(super) const KEYS_TEXT: &str = "Ctrl+J: 改行をつなげる\u{3000}Ctrl+T: 空白を消す";
/// 表示欄の高さ（96 dpi のとき）。
const BASE_HEIGHT: i32 = 22;
/// 表示欄の左右の余白（96 dpi のとき）。
const BASE_MARGIN: i32 = 6;

/// 左の表示欄の文字。選んでいるとき（selected）は、選んだ部分の文字数も出す。
pub(super) fn status_text(total: Counts, selected: Option<usize>) -> String {
    let Counts { chars, lines } = total;
    match selected {
        Some(n) => format!("選択 {n} 文字 / 全体 {chars} 文字 / {lines} 行"),
        None => format!("{chars} 文字 / {lines} 行"),
    }
}

/// parent の中に、左と右の表示欄（STATIC）を作る。
pub(super) fn create(parent: HWND, instance: HINSTANCE) -> windows::core::Result<(HWND, HWND)> {
    let make = |extra: u32| {
        // SAFETY: "STATIC" は w! で作った 0 終端の文字列。parent はこのスレッドで作った自分の窓。
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(SS_NOPREFIX | extra),
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(instance),
                None,
            )
        }
    };
    let left = make(SS_LEFTNOWORDWRAP | SS_ENDELLIPSIS)?;
    let right = make(SS_RIGHT | SS_ENDELLIPSIS)?;
    set_text(right, KEYS_TEXT);
    Ok((left, right))
}

/// 幅 width・高さ height の窓の中で、編集欄 edits を上に、表示欄 left・right を下に置く。
pub(super) fn layout(edits: [HWND; 2], left: HWND, right: HWND, width: i32, height: i32, dpi: u32) {
    let bar = dpi::scale(BASE_HEIGHT, dpi).min(height);
    let margin = dpi::scale(BASE_MARGIN, dpi);
    let top = height - bar;
    // 右のキーの説明は幅が決まっているので、左（文字数）に残りを渡す
    let split = width * 45 / 100;
    // SAFETY: 自分の子の窓を動かすだけ。
    unsafe {
        for edit in edits {
            let _ = MoveWindow(edit, 0, 0, width, top, true);
        }
        let _ = MoveWindow(left, margin, top, (split - margin).max(0), bar, true);
        let _ = MoveWindow(
            right,
            split,
            top,
            (width - split - margin).max(0),
            bar,
            true,
        );
    }
}

/// 表示欄の文字を text にする。前と同じなら付け直さない（ちらつかせない）。
pub(super) fn set_if_changed(label: HWND, text: &str) {
    if window_text(label) != text {
        set_text(label, text);
    }
}

impl Editor {
    /// 編集欄の下の表示欄に、今の文字数と行数（選んでいれば選んだ部分の文字数も）を出す。
    pub(super) fn update_status(&self) {
        let text = self.text();
        let (start, end) = selection(self.active());
        let selected = (start != end).then(|| {
            let units: Vec<u16> = text.encode_utf16().collect();
            let end = end.min(units.len());
            count_chars(&String::from_utf16_lossy(&units[start.min(end)..end]))
        });
        set_if_changed(self.status_left, &status_text(counts(&text), selected));
    }

    /// メッセージループで `DispatchMessageW` の後に呼ぶ。キーやマウスで選択が変わったかもしれないとき、
    /// 表示欄を更新する（選択の変化は編集欄から通知されないため）。
    pub fn after_message(&self, msg: &MSG) {
        let selecting = match msg.message {
            WM_KEYDOWN | WM_KEYUP | WM_LBUTTONUP => true,
            // 左ボタンを押したまま動かしている（ドラッグで選んでいる）
            WM_MOUSEMOVE => msg.wParam.0 & MK_LBUTTON != 0,
            _ => false,
        };
        if selecting && (msg.hwnd == self.edit || msg.hwnd == self.edit_nowrap) {
            self.update_status();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textops::Counts;

    #[test]
    fn status_text_shows_counts_and_selection() {
        let total = Counts {
            chars: 123,
            lines: 4,
        };
        assert_eq!(status_text(total, None), "123 文字 / 4 行");
        assert_eq!(
            status_text(total, Some(12)),
            "選択 12 文字 / 全体 123 文字 / 4 行"
        );
        assert_eq!(status_text(Counts::default(), None), "0 文字 / 0 行");
    }
}
