//! 編集ウィンドウの Ctrl+J（改行をつなげる）・Ctrl+T（空白を消す）のテスト（候補 1）。
use super::*;
use windows::Win32::UI::Controls::EM_UNDO;

const KEY_J: u16 = b'J' as u16;
const KEY_T: u16 = b'T' as u16;

#[test]
#[ignore = "実際にウィンドウを出す"]
fn ctrl_j_joins_whole_text_and_undoes() {
    let editor = new_editor();
    editor.show_with(plain("a\r\nb"));
    put_caret_at_end(&editor);
    assert!(editor.press(KEY_J, Modifiers::CTRL, false));
    assert_eq!(editor.text(), "a b");
    assert_eq!(selection(editor.active()), (0, 3), "整形した範囲を選ぶ");
    send_to_edit(&editor, EM_UNDO, 0);
    assert_eq!(editor.text(), "a\r\nb", "Ctrl+Z で戻せる");
    editor.hide();
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn ctrl_t_trims_only_selection() {
    let editor = new_editor();
    editor.show_with(plain("  a  \r\n  b  "));
    set_selection(editor.active(), 0, 5);
    assert!(editor.press(KEY_T, Modifiers::CTRL, false));
    assert_eq!(editor.text(), "a\r\n  b  ");
    assert_eq!(selection(editor.active()), (0, 1));
    editor.hide();
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn transform_works_in_nowrap_editor() {
    let editor = new_editor();
    let long = "x".repeat(WRAP_LIMIT + 1);
    editor.show_with(plain(&format!("{long}\r\n  y  ")));
    assert_eq!(editor.active(), editor.edit_nowrap);
    // 開いた直後は全文が選ばれている
    assert!(editor.press(KEY_T, Modifiers::CTRL, false));
    assert_eq!(editor.text(), format!("{long}\r\ny"));
    editor.hide();
}

#[test]
#[ignore = "実際にウィンドウを出す"]
fn transform_without_change_keeps_undo() {
    let editor = new_editor();
    editor.show_with(plain("abc"));
    put_caret_at_end(&editor);
    assert!(editor.press(KEY_T, Modifiers::CTRL, false));
    assert_eq!(editor.text(), "abc");
    assert!(!can_undo(&editor), "変わらなければ元に戻す履歴を作らない");
    editor.hide();
}

// 最終レビュー: つなげると WRAP_LIMIT を超える行になるときは、折り返す編集欄が固まるので（監査 S10）つなげない
#[test]
#[ignore = "実際にウィンドウを出す"]
fn ctrl_j_refuses_to_make_a_long_line_in_the_wrapping_editor() {
    let editor = new_editor();
    let half = "x".repeat(WRAP_LIMIT / 2 + 10);
    let text = format!("{half}\r\n{half}");
    editor.show_with(plain(&text));
    assert_eq!(editor.active(), editor.edit);
    assert!(editor.press(KEY_J, Modifiers::CTRL, false));
    assert_eq!(editor.text(), text, "つなげない");
    assert!(
        title_of(&editor).contains("改行をつなげられません"),
        "{}",
        title_of(&editor)
    );
    editor.hide();
}

// 最終レビュー: 単語をダブルクリックすると後ろの空白まで選ばれる。Ctrl+T は選んだ行の前後だけを消し、単語をくっつけない
#[test]
#[ignore = "実際にウィンドウを出す"]
fn ctrl_t_trims_whole_lines_of_a_partial_selection() {
    let editor = new_editor();
    editor.show_with(plain("foo bar"));
    set_selection(editor.active(), 0, 4);
    assert!(editor.press(KEY_T, Modifiers::CTRL, false));
    assert_eq!(editor.text(), "foo bar");
    editor.show_with(plain("  a b  \r\n  c  "));
    set_selection(editor.active(), 3, 4);
    assert!(editor.press(KEY_T, Modifiers::CTRL, false));
    assert_eq!(editor.text(), "a b\r\n  c  ", "選んだところを含む行だけ");
    assert_eq!(selection(editor.active()), (0, 3), "整えた行を選ぶ");
    editor.hide();
}
