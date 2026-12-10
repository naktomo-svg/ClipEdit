//! 編集欄の下の表示欄（文字数と行数）のテスト（候補 1）。
use super::*;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, WM_KEYUP};

fn key_up(editor: &Editor) -> MSG {
    MSG {
        hwnd: editor.active(),
        message: WM_KEYUP,
        ..Default::default()
    }
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn status_shows_counts() {
    let editor = new_editor();
    editor.show_with(plain("ab\r\ncd"));
    assert_eq!(
        window_text(editor.status_left),
        "選択 4 文字 / 全体 4 文字 / 2 行",
        "開いた直後は全文を選んでいる"
    );
    assert_eq!(window_text(editor.status_right), status::KEYS_TEXT);
    put_caret_at_end(&editor);
    editor.after_message(&key_up(&editor));
    assert_eq!(window_text(editor.status_left), "4 文字 / 2 行");
    send_to_edit(&editor, WM_CHAR, usize::from(b'x'));
    assert_eq!(
        window_text(editor.status_left),
        "5 文字 / 2 行",
        "打つと変わる"
    );
    editor.hide();
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn status_follows_transform() {
    let editor = new_editor();
    editor.show_with(plain("a\r\nb"));
    put_caret_at_end(&editor);
    assert!(editor.press(u16::from(b'J'), Modifiers::CTRL, false));
    assert_eq!(
        window_text(editor.status_left),
        "選択 3 文字 / 全体 3 文字 / 1 行"
    );
    editor.hide();
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn edit_leaves_room_for_status() {
    let editor = new_editor();
    editor.show_with(plain("x"));
    let rect = |hwnd: HWND| {
        let mut r = RECT::default();
        // SAFETY: r はローカル変数。
        unsafe { GetWindowRect(hwnd, &raw mut r) }.unwrap();
        r
    };
    let (edit, status) = (rect(editor.active()), rect(editor.status_left));
    assert!(
        edit.bottom <= status.top,
        "編集欄 {edit:?} / 表示欄 {status:?}"
    );
    assert!(status.bottom > status.top, "表示欄に高さがある");
    editor.hide();
}

// 最終レビュー: メニューやトレイからお気に入りを選んで入れ替えたときも、文字数を更新する
#[test]
#[ignore = "実際にウィンドウを出す"]
fn status_follows_favorite_replacement() {
    let dir = std::env::temp_dir().join("clipedit-status-bar-tests");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let long = "z".repeat(WRAP_LIMIT + 1);
    std::fs::write(dir.join("01 long.txt"), &long).unwrap();
    let editor = new_editor();
    editor.show_with(plain("ab"));
    assert!(editor.recall(&dir, 0));
    assert_eq!(
        editor.active(),
        editor.edit_nowrap,
        "別の編集欄に入れ替わる"
    );
    assert_eq!(
        window_text(editor.status_left),
        format!("{} 文字 / 1 行", WRAP_LIMIT + 1)
    );
    editor.hide();
}
