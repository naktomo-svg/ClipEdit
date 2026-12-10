//! 編集欄（EDIT コントロール）に送るメッセージを包んだ小さな関数。
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::{
    EM_EMPTYUNDOBUFFER, EM_GETMODIFY, EM_GETSEL, EM_REPLACESEL, EM_SETMODIFY, EM_SETSEL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowTextLengthW, GetWindowTextW, SendMessageW, SetWindowTextW,
};
use windows::core::HSTRING;

/// 編集欄の内容を消す。
pub(super) fn forget(edit: HWND) {
    set_text(edit, "");
    empty_undo(edit);
}

/// ウィンドウ（編集欄など）の文字列を text にする。
pub(super) fn set_text(hwnd: HWND, text: &str) {
    // SAFETY: text を HSTRING（0 終端）にして渡す。
    unsafe {
        let _ = SetWindowTextW(hwnd, &HSTRING::from(text));
    }
}

/// ウィンドウ（編集欄など）の文字列。
pub(super) fn window_text(hwnd: HWND) -> String {
    // SAFETY: buf は長さ+1（終端の 0 の分）を確保し、GetWindowTextW はその大きさを超えて書かない。
    // 返った文字数（buf の長さ以下）までを読む。
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        let mut buf = vec![0u16; usize::try_from(len).unwrap_or_default() + 1];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..usize::try_from(copied).unwrap_or_default()])
    }
}

/// 編集欄で選んでいる範囲（UTF-16 の位置で、始まり, 終わり）。何も選んでいなければ両方がキャレットの位置。
pub(super) fn selection(edit: HWND) -> (usize, usize) {
    let (mut start, mut end) = (0u32, 0u32);
    // SAFETY: EM_GETSEL には、この関数のローカル変数 start と end（u32、メッセージが求める DWORD）の場所を渡す。
    unsafe {
        SendMessageW(
            edit,
            EM_GETSEL,
            Some(WPARAM(&raw mut start as usize)),
            Some(LPARAM(&raw mut end as isize)),
        );
    }
    (start as usize, end as usize)
}

/// 編集欄の start から end まで（UTF-16 の位置）を選ぶ。同じ位置ならキャレットを置くだけ。
/// end が本文より後ろなら末尾まで（`usize::MAX` で全文）。
pub(super) fn set_selection(edit: HWND, start: usize, end: usize) {
    // EM_SETSEL は位置を int として読み、-1 を「末尾まで」として扱う
    let end = i32::try_from(end).unwrap_or(-1);
    // SAFETY: EM_SETSEL はポインタを渡さない。範囲が文字列の外なら、編集欄が切り詰める。
    unsafe {
        SendMessageW(
            edit,
            EM_SETSEL,
            Some(WPARAM(start)),
            Some(LPARAM(isize::try_from(end).unwrap_or(-1))),
        );
    }
}

/// 編集欄で選んでいるところを text に置き換える。元に戻す (Ctrl+Z) で戻せる。
pub(super) fn replace_selection(edit: HWND, text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: text は HSTRING（0 終端）で、呼び出しの間は生きている。
    // WPARAM(1): 元に戻す (Ctrl+Z) で戻せるようにする
    unsafe {
        SendMessageW(
            edit,
            EM_REPLACESEL,
            Some(WPARAM(1)),
            Some(LPARAM(text.as_ptr() as isize)),
        );
    }
}

/// 編集欄の「元に戻す」の履歴だけを消す。
pub(super) fn empty_undo(edit: HWND) {
    // SAFETY: EM_EMPTYUNDOBUFFER はポインタを渡さない。
    unsafe {
        SendMessageW(edit, EM_EMPTYUNDOBUFFER, None, None);
    }
}

/// 編集欄の内容を、開いたあと（または `clear_modified` のあと）に変えたか。
pub(super) fn is_modified(edit: HWND) -> bool {
    // SAFETY: EM_GETMODIFY はポインタを渡さない。
    unsafe { SendMessageW(edit, EM_GETMODIFY, None, None).0 != 0 }
}

/// 編集欄の「変えた」の印を下ろす。
pub(super) fn clear_modified(edit: HWND) {
    // SAFETY: EM_SETMODIFY はポインタを渡さない。
    unsafe {
        SendMessageW(edit, EM_SETMODIFY, Some(WPARAM(0)), None);
    }
}
