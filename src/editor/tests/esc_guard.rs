//! 直した内容があるときは、Esc を2回押さないと閉じないことのテスト（案 A）。
use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RIGHT};

const WARNING: &str = "  - もう一度 Esc で閉じる: 直した内容は消えます";

fn esc(editor: &Editor, repeat: bool) {
    assert!(editor.press(VK_ESCAPE.0, Modifiers::NONE, repeat));
}

fn type_char(editor: &Editor, c: u8) {
    send_to_edit(editor, WM_CHAR, usize::from(c));
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn esc_closes_at_once_when_unchanged() {
    let editor = new_editor();
    editor.show_with(plain("abc"));
    esc(&editor, false);
    assert!(!editor.is_visible());
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn esc_needs_two_presses_after_edit() {
    let editor = new_editor();
    editor.show_with(plain("abc"));
    put_caret_at_end(&editor);
    type_char(&editor, b'x');
    esc(&editor, false);
    assert!(editor.is_visible(), "1回目では閉じない");
    assert!(
        title_of(&editor).ends_with(WARNING),
        "{}",
        title_of(&editor)
    );
    esc(&editor, false);
    assert!(!editor.is_visible(), "2回目で閉じる");
    assert_eq!(editor.text(), "", "閉じたら消える");
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn other_key_after_warning_rearms() {
    let editor = new_editor();
    editor.show_with(plain("abc"));
    put_caret_at_end(&editor);
    type_char(&editor, b'x');
    esc(&editor, false);
    // ほかのキーを押すと注意を取り下げ、タイトルを戻す
    let key = MSG {
        hwnd: editor.active(),
        message: WM_KEYDOWN,
        wParam: WPARAM(usize::from(VK_RIGHT.0)),
        ..Default::default()
    };
    assert!(!editor.handle_key(&key));
    assert!(!title_of(&editor).ends_with(WARNING));
    esc(&editor, false);
    assert!(editor.is_visible(), "もう一度注意から");
    editor.hide();
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn typing_after_warning_rearms() {
    let editor = new_editor();
    editor.show_with(plain("abc"));
    put_caret_at_end(&editor);
    type_char(&editor, b'x');
    esc(&editor, false);
    type_char(&editor, b'y');
    assert!(
        !title_of(&editor).ends_with(WARNING),
        "打つと注意を取り下げる"
    );
    esc(&editor, false);
    assert!(editor.is_visible());
    editor.hide();
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn held_esc_does_not_close() {
    let editor = new_editor();
    editor.show_with(plain("abc"));
    put_caret_at_end(&editor);
    type_char(&editor, b'x');
    esc(&editor, false);
    esc(&editor, true);
    esc(&editor, true);
    assert!(editor.is_visible(), "押しっぱなしの繰り返しでは閉じない");
    editor.hide();
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn recall_alone_is_not_an_edit() {
    let dir = std::env::temp_dir().join("clipedit-esc-guard-tests");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("01 a.txt"), "お気に入り").unwrap();
    let editor = new_editor();
    editor.show_with(plain("abc"));
    assert!(editor.recall(&dir, 0));
    esc(&editor, false);
    assert!(!editor.is_visible(), "入れ替えただけなら1回で閉じる");
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn ctrl_j_counts_as_edit() {
    let editor = new_editor();
    editor.show_with(plain("a\r\nb"));
    assert!(editor.press(u16::from(b'J'), Modifiers::CTRL, false));
    esc(&editor, false);
    assert!(editor.is_visible());
    editor.hide();
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn hide_resets_the_warning() {
    let editor = new_editor();
    editor.show_with(plain("abc"));
    put_caret_at_end(&editor);
    type_char(&editor, b'x');
    esc(&editor, false);
    editor.hide();
    editor.show_with(plain("abc"));
    put_caret_at_end(&editor);
    type_char(&editor, b'x');
    esc(&editor, false);
    assert!(editor.is_visible(), "前回の注意を持ち越さない");
    editor.hide();
}

// 最終レビュー: 注意の表示がほかの理由（コピーの成功・失敗）で消えたら、次の Esc はまた注意から
#[test]
#[ignore = "実際にウィンドウを出す"]
fn warning_replaced_in_title_needs_a_new_warning() {
    let editor = new_editor();
    editor.show_with(plain("abc"));
    put_caret_at_end(&editor);
    type_char(&editor, b'x');
    esc(&editor, false);
    title::restore_title(editor.hwnd);
    esc(&editor, false);
    assert!(editor.is_visible(), "成功したコピーでタイトルが戻ったあと");
    assert!(title_of(&editor).ends_with(WARNING));
    title::show_failure(editor.hwnd, "コピー失敗", "開けません");
    esc(&editor, false);
    assert!(editor.is_visible(), "失敗の表示に置き換わったあと");
    editor.hide();
}
