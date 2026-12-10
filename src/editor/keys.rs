//! 編集欄で押されたキーを、ClipEdit の操作（書き込む・閉じる・お気に入りの呼び出しなど）に対応させる。

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_ESCAPE, VK_NUMPAD0, VK_RETURN};

/// キーと一緒に押されていた修飾キー。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Modifiers {
    #[cfg(test)]
    pub const NONE: Self = Self {
        ctrl: false,
        shift: false,
        alt: false,
    };
    #[cfg(test)]
    pub const CTRL: Self = Self {
        ctrl: true,
        shift: false,
        alt: false,
    };
}

/// 編集欄で押されたキーに対応する操作。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum KeyAction {
    Commit,
    Hide,
    SelectAll,
    DeleteWord,
    /// 段落の中の改行をつなげる（Ctrl+J）
    JoinLines,
    /// 行の前後の空白と、続く空の行を消す（Ctrl+T）
    TrimBlank,
    /// お気に入りの番号（0 から）
    Recall(usize),
}

/// IME で変換中のキーは `VK_PROCESSKEY` として届くので、どれにも当たらない。
/// `AltGr` は Ctrl+Alt として届くので、Alt が押されているときはお気に入りの呼び出しにせず、
/// 文字の入力に回す（ドイツ語などの配列で AltGr+7 が `{` になるため）。
///
/// お気に入りの番号は、Ctrl+1〜9 が 1〜9 番目、Ctrl+0 が 10 番目、
/// Ctrl+Shift+1〜9 が 11〜19 番目、Ctrl+Shift+0 が 20 番目（`favorites::MAX_ITEMS` まで）。
/// テンキーは Ctrl+1〜9・Ctrl+0 だけ（Shift を押すと `NumLock` 中は別のキーとして届くため）。
pub(super) fn key_action(key: u16, ctrl: bool, shift: bool, alt: bool) -> Option<KeyAction> {
    if !ctrl {
        return (key == VK_ESCAPE.0).then_some(KeyAction::Hide);
    }
    match key {
        k if k == VK_RETURN.0 => Some(KeyAction::Commit),
        k if k == VK_ESCAPE.0 => Some(KeyAction::Hide),
        k if k == u16::from(b'A') => Some(KeyAction::SelectAll),
        k if k == VK_BACK.0 => Some(KeyAction::DeleteWord),
        k if k == u16::from(b'J') && !shift && !alt => Some(KeyAction::JoinLines),
        k if k == u16::from(b'T') && !shift && !alt => Some(KeyAction::TrimBlank),
        _ if alt => None,
        k => {
            let position = digit_position(k, shift)?;
            Some(KeyAction::Recall(if shift {
                position + 10
            } else {
                position
            }))
        }
    }
}

/// 数字キーの、1 を先頭にした並びでの位置（1→0 … 9→8、0→9）。数字でなければ None。
/// Shift が押されているときはテンキーを数えない。
fn digit_position(key: u16, shift: bool) -> Option<usize> {
    let digit = |zero: u16| {
        let d = key.checked_sub(zero).filter(|d| *d <= 9)?;
        Some(if d == 0 { 9 } else { usize::from(d - 1) })
    };
    digit(u16::from(b'0')).or_else(|| if shift { None } else { digit(VK_NUMPAD0.0) })
}

/// Esc を押したときにすること。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum EscOutcome {
    /// 閉じる
    Close,
    /// 閉じずに、もう一度押すと閉じることをタイトルで知らせる
    Warn,
    /// 何もしない
    Ignore,
}

/// Esc を押したときにすること（案 A）。modified は開いてから内容を直したか、armed は直前に注意を出したか、
/// repeat は押しっぱなしの繰り返しか。直していなければすぐ閉じる。直していれば1回目は注意を出し、
/// 注意のあとにもう一度押したら閉じる。注意のあとの押しっぱなしでは閉じない。
pub(super) fn on_escape(modified: bool, armed: bool, repeat: bool) -> EscOutcome {
    if !modified {
        EscOutcome::Close
    } else if !armed {
        EscOutcome::Warn
    } else if repeat {
        EscOutcome::Ignore
    } else {
        EscOutcome::Close
    }
}

/// `WM_KEYDOWN` の lParam が、押しっぱなしによる繰り返し（bit 30: 直前も押されていた）か。
pub(super) fn is_repeat(lparam: isize) -> bool {
    lparam & (1 << 30) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_SPACE;

    #[test]
    fn keys_map_to_actions() {
        use KeyAction::*;
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_NUMPAD3, VK_PROCESSKEY};
        assert_eq!(key_action(VK_RETURN.0, true, false, false), Some(Commit));
        assert_eq!(key_action(VK_RETURN.0, false, false, false), None);
        assert_eq!(key_action(VK_ESCAPE.0, false, false, false), Some(Hide));
        assert_eq!(
            key_action(u16::from(b'1'), true, false, false),
            Some(Recall(0))
        );
        assert_eq!(
            key_action(u16::from(b'9'), true, false, false),
            Some(Recall(8))
        );
        assert_eq!(
            key_action(VK_NUMPAD3.0, true, false, false),
            Some(Recall(2)),
            "テンキーも同じ"
        );
        assert_eq!(
            key_action(u16::from(b'0'), true, false, false),
            Some(Recall(9)),
            "Ctrl+0 は 10 番目"
        );
        assert_eq!(
            key_action(u16::from(b'1'), false, false, false),
            None,
            "Ctrl なしの数字は普通に入力する"
        );
        // Ctrl+Space は IME のオン／オフに使われていることがあるので、ClipEdit では使わない（メニューは Alt+F）
        assert_eq!(key_action(VK_SPACE.0, true, false, false), None);
        assert_eq!(key_action(VK_SPACE.0, false, false, false), None);
        assert_eq!(
            key_action(VK_PROCESSKEY.0, true, false, false),
            None,
            "IME の変換中は反応しない"
        );
    }

    #[test]
    fn ctrl_shift_digits_recall_eleventh_to_twentieth() {
        use KeyAction::*;
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_NUMPAD0, VK_NUMPAD1};
        assert_eq!(
            key_action(u16::from(b'1'), true, true, false),
            Some(Recall(10))
        );
        assert_eq!(
            key_action(u16::from(b'9'), true, true, false),
            Some(Recall(18))
        );
        assert_eq!(
            key_action(u16::from(b'0'), true, true, false),
            Some(Recall(19))
        );
        assert_eq!(
            key_action(VK_NUMPAD0.0, true, false, false),
            Some(Recall(9))
        );
        assert_eq!(
            key_action(VK_NUMPAD1.0, true, true, false),
            None,
            "Shift つきのテンキーは使わない"
        );
        assert_eq!(
            key_action(u16::from(b'1'), false, true, false),
            None,
            "Shift+数字（記号の入力）はそのまま"
        );
        assert_eq!(
            key_action(u16::from(b'1'), true, true, true),
            None,
            "AltGr+Shift+数字も呼び出しにしない"
        );
        // 既存のキーは Shift の有無に関わらず変えない
        assert_eq!(
            key_action(u16::from(b'A'), true, true, false),
            Some(SelectAll)
        );
        assert_eq!(key_action(VK_RETURN.0, true, true, false), Some(Commit));
        // 呼び出す番号が上限の中に収まる
        let last = key_action(u16::from(b'0'), true, true, false);
        assert_eq!(last, Some(Recall(crate::favorites::MAX_ITEMS - 1)));
    }

    #[test]
    fn alt_with_ctrl_is_altgr_and_does_not_recall() {
        use KeyAction::*;
        assert_eq!(
            key_action(u16::from(b'7'), true, false, true),
            None,
            "AltGr+7"
        );
        assert_eq!(
            key_action(u16::from(b'7'), true, false, false),
            Some(Recall(6))
        );
        // 既存のキーは Alt の有無に関わらず変えない
        assert_eq!(
            key_action(u16::from(b'A'), true, false, true),
            Some(SelectAll)
        );
        assert_eq!(key_action(VK_RETURN.0, true, false, true), Some(Commit));
        assert_eq!(key_action(VK_BACK.0, true, false, true), Some(DeleteWord));
    }

    // 候補 1: Ctrl+J で改行をつなげ、Ctrl+T で空白を消す。Shift・Alt つきは使わない
    #[test]
    fn ctrl_j_and_ctrl_t_format_text() {
        use KeyAction::*;
        let j = u16::from(b'J');
        let t = u16::from(b'T');
        assert_eq!(key_action(j, true, false, false), Some(JoinLines));
        assert_eq!(key_action(t, true, false, false), Some(TrimBlank));
        assert_eq!(key_action(j, true, true, false), None);
        assert_eq!(key_action(j, true, false, true), None, "AltGr+J");
        assert_eq!(key_action(t, true, true, false), None);
        assert_eq!(key_action(j, false, false, false), None, "J の入力");
    }

    // 案 A: 直した内容があるときは、Esc を2回押さないと閉じない。押しっぱなしでは閉じない
    #[test]
    fn escape_needs_a_second_press_after_edits() {
        use EscOutcome::*;
        assert_eq!(
            on_escape(false, false, false),
            Close,
            "直していなければ1回で閉じる"
        );
        assert_eq!(on_escape(false, false, true), Close);
        assert_eq!(on_escape(true, false, false), Warn);
        assert_eq!(on_escape(true, true, false), Close, "注意のあとの2回目");
        assert_eq!(on_escape(true, false, true), Warn);
        assert_eq!(
            on_escape(true, true, true),
            Ignore,
            "押しっぱなしでは閉じない"
        );
    }

    #[test]
    fn repeat_flag_is_bit_30() {
        assert!(!is_repeat(0x0001_0001));
        assert!(is_repeat(0x4001_0001));
    }
}
