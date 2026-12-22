//! The interface language. Strings in `ui/app.slint` use Slint's `@tr()` with the bundled
//! catalog in `translations/`; strings that Rust builds go through [`tr`] and the table here.
//! English text is the lookup key, so an untranslated string falls back to English.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Vietnamese,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::Vietnamese];

    /// The value saved in the settings file. It is also the folder name in `translations/`.
    pub fn key(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Vietnamese => "vi",
        }
    }

    /// Each language is named in itself, so it can be found whatever the current language is.
    pub fn label(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Vietnamese => "Tiếng Việt",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.key() == key)
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_language(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}

pub fn language() -> Language {
    Language::ALL[CURRENT.load(Ordering::Relaxed) as usize]
}

/// English text and its Vietnamese translation. `{}` stands for one inserted value.
const VIETNAMESE: &[(&str, &str)] = &[
    ("Sonnet: better writing", "Sonnet: viết hay hơn"),
    ("Opus: most capable, slower", "Opus: mạnh nhất, chậm hơn"),
    ("Haiku: faster", "Haiku: nhanh hơn"),
    ("Version {}", "Phiên bản {}"),
    ("Draft reply", "Soạn trả lời"),
    ("Explain", "Giải thích"),
    ("Translate", "Dịch"),
    ("Or say how to rewrite it…", "Hoặc nói cách viết lại…"),
    ("Ask a follow-up question…", "Đặt câu hỏi tiếp theo…"),
    ("Shorter", "Ngắn hơn"),
    ("Friendlier", "Thân thiện hơn"),
    ("More formal", "Trang trọng hơn"),
    ("More casual", "Thoải mái hơn"),
    ("Decline politely", "Từ chối lịch sự"),
    ("Simpler", "Đơn giản hơn"),
    ("Give an example", "Cho ví dụ"),
    ("Copy", "Sao chép"),
    ("New line", "Xuống dòng"),
    ("Close", "Đóng"),
    ("Fluent needs Accessibility access", "Fluent cần quyền Trợ năng"),
    (
        "It uses this to detect selections and copy your selected text. Turn on Fluent in System Settings, then try again.",
        "Fluent dùng quyền này để phát hiện vùng chọn và sao chép văn bản bạn chọn. Hãy bật Fluent trong Cài đặt hệ thống rồi thử lại.",
    ),
    ("The icon bar is turned off", "Thanh biểu tượng đã bị tắt"),
    (
        "Fluent could not monitor the mouse, which security software can block. You can still select text and press the hotkey.",
        "Fluent không theo dõi được chuột, việc này có thể bị phần mềm bảo mật chặn. Bạn vẫn có thể chọn văn bản và nhấn phím tắt.",
    ),
    ("The selection cannot be read", "Không đọc được vùng chọn"),
    ("The copied content has no text.", "Nội dung đã sao chép không có văn bản."),
    ("The selection could not be copied", "Không sao chép được vùng chọn"),
    ("The hotkey is not available", "Phím tắt không khả dụng"),
    (
        "Another app may be using {}. Choose a different hotkey in Settings.",
        "Có thể một ứng dụng khác đang dùng {}. Hãy chọn phím tắt khác trong Cài đặt.",
    ),
    ("Settings…", "Cài đặt…"),
    ("Edit Style…", "Sửa văn phong…"),
    ("Open Diagnostic Log", "Mở nhật ký chẩn đoán"),
    ("Quit Fluent", "Thoát Fluent"),
    ("Interface language", "Ngôn ngữ giao diện"),
    ("Primary language", "Ngôn ngữ chính"),
    ("Secondary language", "Ngôn ngữ phụ"),
    ("Claude CLI path", "Đường dẫn Claude CLI"),
    ("{} is required.", "Cần nhập {}."),
    ("Saved", "Đã lưu"),
    ("Could not save: {}", "Không lưu được: {}"),
    ("The Claude CLI reported an error.", "Claude CLI báo lỗi."),
    (
        "{} is a script launcher, which is not supported. Use claude.exe.",
        "{} là tệp khởi chạy dạng script, chưa được hỗ trợ. Hãy dùng claude.exe.",
    ),
    ("Claude CLI not found at {}.", "Không tìm thấy Claude CLI tại {}."),
    ("The Claude CLI exited with status {}.", "Claude CLI đã thoát với mã {}."),
    ("The Claude CLI stopped before finishing.", "Claude CLI dừng trước khi hoàn tất."),
    ("No response for {} seconds.", "Không có phản hồi trong {} giây."),
    (
        "Inbox API URL must start with https:// or http://.",
        "URL API của hộp thư phải bắt đầu bằng https:// hoặc http://.",
    ),
    ("Set the Inbox API URL in Settings first.", "Hãy nhập URL API của hộp thư trong Cài đặt trước."),
    ("{} Your entry is kept; try again.", "{} Mục của bạn vẫn được giữ, hãy thử lại."),
];

fn lookup(language: Language, text: &str) -> Option<String> {
    if language == Language::English {
        return None;
    }
    for (english, vietnamese) in VIETNAMESE {
        if *english == text {
            return Some((*vietnamese).to_string());
        }
        // A template also matches text it was already filled in with, such as CLI errors.
        if let (Some((head, tail)), Some((vi_head, vi_tail))) = (english.split_once("{}"), vietnamese.split_once("{}"))
            && text.len() >= head.len() + tail.len()
            && text.starts_with(head)
            && text.ends_with(tail)
        {
            let value = &text[head.len()..text.len() - tail.len()];
            return Some(format!("{vi_head}{value}{vi_tail}"));
        }
    }
    None
}

/// Translates text into the current language, or returns it unchanged if there is no entry.
pub fn tr(text: &str) -> String {
    lookup(language(), text).unwrap_or_else(|| text.to_string())
}

/// Translates a template with one `{}` and fills in the value, which is not translated.
pub fn tr_with(template: &str, value: &str) -> String {
    tr(template).replacen("{}", value, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_language_keys() {
        for language in Language::ALL {
            assert_eq!(Language::from_key(language.key()), Some(language));
        }
        assert_eq!(Language::from_key("fr"), None);
    }

    #[test]
    fn leaves_english_text_alone() {
        assert_eq!(lookup(Language::English, "Copy"), None);
    }

    #[test]
    fn translates_exact_text() {
        assert_eq!(lookup(Language::Vietnamese, "Shorter").as_deref(), Some("Ngắn hơn"));
    }

    #[test]
    fn keeps_unknown_text_in_english() {
        assert_eq!(lookup(Language::Vietnamese, "Not logged in"), None);
    }

    #[test]
    fn translates_filled_in_templates() {
        assert_eq!(
            lookup(Language::Vietnamese, "Claude CLI not found at /bin/claude.").as_deref(),
            Some("Không tìm thấy Claude CLI tại /bin/claude.")
        );
        assert_eq!(
            lookup(Language::Vietnamese, "No response for 30 seconds.").as_deref(),
            Some("Không có phản hồi trong 30 giây.")
        );
    }

    #[test]
    fn every_template_keeps_its_placeholder_in_both_languages() {
        for (english, vietnamese) in VIETNAMESE {
            assert_eq!(english.matches("{}").count(), vietnamese.matches("{}").count(), "{english}");
        }
    }
}
