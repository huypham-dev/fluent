//! Restores the space that winit loses on macOS: when a space ends a composition, as in the
//! Vietnamese input methods, winit reports the committed word and the release of the space
//! bar, but never the press, so the user has to type a second space.

#[derive(Default)]
pub struct LostSpace {
    pending: bool,
}

impl LostSpace {
    pub fn committed(&mut self, text: &str) {
        // Only for Latin words. Chinese, Japanese and Korean input methods use the space bar
        // to pick or end a word, and must not get an extra space.
        let latin =
            |c: char| matches!(c, '!'..='~' | '\u{c0}'..='\u{24f}' | '\u{300}'..='\u{36f}' | '\u{1e00}'..='\u{1eff}');
        self.pending = !text.is_empty() && text.chars().all(latin);
    }

    /// Call for every key event. Returns true when a space has to be typed for the user.
    pub fn key(&mut self, space: bool, pressed: bool) -> bool {
        if pressed {
            self.pending = false;
            return false;
        }
        space && std::mem::take(&mut self.pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACE: bool = true;
    const OTHER: bool = false;
    const PRESSED: bool = true;
    const RELEASED: bool = false;

    #[test]
    fn restores_a_space_that_only_arrives_as_a_release() {
        let mut lost = LostSpace::default();
        lost.committed("chào");
        assert!(lost.key(SPACE, RELEASED));
        // Only once.
        assert!(!lost.key(SPACE, RELEASED));
    }

    #[test]
    fn waits_past_a_letter_released_late() {
        let mut lost = LostSpace::default();
        lost.committed("chào");
        assert!(!lost.key(OTHER, RELEASED));
        assert!(lost.key(SPACE, RELEASED));
    }

    #[test]
    fn adds_nothing_when_the_press_arrives() {
        let mut lost = LostSpace::default();
        lost.committed("chào");
        assert!(!lost.key(SPACE, PRESSED));
        assert!(!lost.key(SPACE, RELEASED));
    }

    #[test]
    fn adds_nothing_without_a_commit() {
        assert!(!LostSpace::default().key(SPACE, RELEASED));
    }

    #[test]
    fn adds_nothing_when_the_commit_already_ends_with_a_space() {
        let mut lost = LostSpace::default();
        lost.committed("chào ");
        assert!(!lost.key(SPACE, RELEASED));
    }

    #[test]
    fn leaves_input_methods_that_use_space_to_pick_a_word() {
        for text in ["你好", "にほん", "한", ""] {
            let mut lost = LostSpace::default();
            lost.committed(text);
            assert!(!lost.key(SPACE, RELEASED), "{text:?}");
        }
    }
}
