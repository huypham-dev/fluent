use crate::actions::ActionId;
use crate::cli::CliError;
use crate::prompt::{FollowUp, Languages, Turn, system_prompt, user_prompt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Generating,
    Ready,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionState {
    pub phase: Phase,
    pub result: String,
    pub error: Option<CliError>,
}

#[derive(Debug, PartialEq)]
pub struct GenerateRequest {
    pub system: String,
    pub prompt: String,
}

/// A question or answer shown above the latest answer.
#[derive(Debug, PartialEq)]
pub struct EarlierMessage {
    pub question: bool,
    pub text: String,
}

/// A generation the caller must start. Its events carry `id` back to the session.
#[derive(Debug)]
pub struct Run {
    pub id: u64,
    pub request: GenerateRequest,
}

pub struct SessionConfig {
    pub action: ActionId,
    pub selected_text: String,
    pub primary_language: String,
    pub secondary_language: String,
    /// Read for each generation, so edits to the style apply at once.
    pub load_style: Box<dyn Fn() -> Option<String>>,
}

/// The state of one action, from the first generation through any follow-ups.
/// It decides what to generate; the caller runs it and reports back.
pub struct ActionSession {
    config: SessionConfig,
    pub state: SessionState,
    run_id: u64,
    last_prompt: String,
    previous_result: String,
    received_text: bool,
    /// Earlier turns of an Explain conversation. Kept in memory only.
    history: Vec<Turn>,
    /// Joins the history once its answer starts, so an unanswered question is left out.
    pending_turn: Option<Turn>,
}

impl ActionSession {
    pub fn new(config: SessionConfig) -> Self {
        let last_prompt = user_prompt(&config.selected_text, None);
        Self {
            config,
            state: SessionState { phase: Phase::Generating, result: String::new(), error: None },
            run_id: 0,
            last_prompt,
            previous_result: String::new(),
            received_text: false,
            history: Vec::new(),
            pending_turn: None,
        }
    }

    pub fn action(&self) -> ActionId {
        self.config.action
    }

    /// The conversation before the latest answer, oldest first. Empty except for Explain.
    pub fn earlier_messages(&self) -> Vec<EarlierMessage> {
        // A failed question has the previous answer back as the latest one, so leave it out.
        let pending = self.pending_turn.as_ref().filter(|_| self.state.phase != Phase::Failed);
        self.history
            .iter()
            .chain(pending)
            .flat_map(|turn| {
                [
                    EarlierMessage { question: false, text: turn.answer.clone() },
                    EarlierMessage { question: true, text: turn.instruction.clone() },
                ]
            })
            .collect()
    }

    pub fn start(&mut self) -> Run {
        self.run(self.last_prompt.clone())
    }

    pub fn retry(&mut self) -> Run {
        self.run(self.last_prompt.clone())
    }

    pub fn submit_input(&mut self, text: &str) -> Option<Run> {
        let instruction = text.trim();
        if instruction.is_empty() {
            return None;
        }
        let follow_up = FollowUp { history: &self.history, current_result: &self.state.result, instruction };
        let prompt = user_prompt(&self.config.selected_text, Some(follow_up));
        // Draft and Translate rewrite one result, so only Explain is a conversation.
        self.pending_turn = (self.config.action == ActionId::Explain)
            .then(|| Turn { answer: self.state.result.clone(), instruction: instruction.to_string() });
        Some(self.run(prompt))
    }

    pub fn set_result(&mut self, text: &str) {
        if self.state.phase != Phase::Generating {
            self.state.result = text.to_string();
        }
    }

    /// Makes events from the running generation stale. The caller stops the process.
    pub fn cancel(&mut self) {
        self.run_id += 1;
    }

    /// Returns whether the state changed.
    pub fn on_text(&mut self, id: u64, text: &str) -> bool {
        if id != self.run_id {
            return false;
        }
        self.received_text = true;
        self.history.extend(self.pending_turn.take());
        self.state.result.push_str(text);
        true
    }

    /// Returns whether the state changed.
    pub fn on_done(&mut self, id: u64, result: Result<(), CliError>) -> bool {
        if id != self.run_id {
            return false;
        }
        match result {
            Ok(()) => self.state.phase = Phase::Ready,
            Err(error) => {
                if !self.received_text {
                    self.state.result = self.previous_result.clone();
                }
                self.state.phase = Phase::Failed;
                self.state.error = Some(error);
            }
        }
        true
    }

    fn run(&mut self, prompt: String) -> Run {
        self.cancel();
        self.previous_result = std::mem::take(&mut self.state.result);
        self.received_text = false;
        self.last_prompt = prompt.clone();
        self.state = SessionState { phase: Phase::Generating, result: String::new(), error: None };
        let style = (self.config.load_style)();
        let languages =
            Languages { primary: &self.config.primary_language, secondary: &self.config.secondary_language };
        Run {
            id: self.run_id,
            request: GenerateRequest {
                system: system_prompt(self.config.action, &languages, style.as_deref()),
                prompt,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::CliErrorKind;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn session_with_style(style: Rc<RefCell<Option<String>>>) -> ActionSession {
        session_for(ActionId::Draft, style)
    }

    fn session_for(action: ActionId, style: Rc<RefCell<Option<String>>>) -> ActionSession {
        ActionSession::new(SessionConfig {
            action,
            selected_text: "Review my PR?".into(),
            primary_language: "Vietnamese".into(),
            secondary_language: "English".into(),
            load_style: Box::new(move || style.borrow().clone()),
        })
    }

    fn session() -> ActionSession {
        session_with_style(Rc::default())
    }

    fn error(kind: CliErrorKind, message: &str) -> CliError {
        CliError { kind, message: message.into() }
    }

    fn finish(session: &mut ActionSession, run: &Run, pieces: &[&str], result: Result<(), CliError>) {
        for piece in pieces {
            session.on_text(run.id, piece);
        }
        session.on_done(run.id, result);
    }

    fn shown(session: &ActionSession) -> Vec<(bool, String)> {
        session.earlier_messages().into_iter().map(|m| (m.question, m.text)).collect()
    }

    fn explain_with_first_answer() -> ActionSession {
        let mut s = session_for(ActionId::Explain, Rc::default());
        let run = s.start();
        finish(&mut s, &run, &["First"], Ok(()));
        s
    }

    #[test]
    fn explain_keeps_the_whole_conversation_on_screen() {
        let mut s = explain_with_first_answer();
        assert_eq!(shown(&s), []);
        let run = s.submit_input("Why?").unwrap();
        // The question shows at once, before its answer starts.
        assert_eq!(shown(&s), [(false, "First".into()), (true, "Why?".into())]);
        assert_eq!(s.state.result, "");
        finish(&mut s, &run, &["Second"], Ok(()));
        assert_eq!(shown(&s), [(false, "First".into()), (true, "Why?".into())]);
        assert_eq!(s.state.result, "Second");
        s.submit_input("And then?").unwrap();
        assert_eq!(
            shown(&s),
            [(false, "First".into()), (true, "Why?".into()), (false, "Second".into()), (true, "And then?".into())]
        );
    }

    #[test]
    fn explain_does_not_repeat_the_answer_when_a_question_fails() {
        let mut s = explain_with_first_answer();
        let run = s.submit_input("Why?").unwrap();
        finish(&mut s, &run, &[], Err(error(CliErrorKind::Failed, "boom")));
        // The previous answer is restored as the latest one, so it is not listed twice.
        assert_eq!(shown(&s), []);
        assert_eq!(s.state.result, "First");
        s.retry();
        assert_eq!(shown(&s), [(false, "First".into()), (true, "Why?".into())]);
    }

    #[test]
    fn draft_shows_only_the_latest_result() {
        let mut s = session();
        let run = s.start();
        finish(&mut s, &run, &["First"], Ok(()));
        s.submit_input("Shorter").unwrap();
        assert_eq!(shown(&s), []);
    }

    #[test]
    fn accumulates_text_and_becomes_ready() {
        let mut s = session();
        let run = s.start();
        assert_eq!(s.state.phase, Phase::Generating);
        finish(&mut s, &run, &["Sure", ", today"], Ok(()));
        assert_eq!(s.state.phase, Phase::Ready);
        assert_eq!(s.state.result, "Sure, today");
    }

    #[test]
    fn keeps_partial_text_on_failure() {
        let mut s = session();
        let run = s.start();
        finish(&mut s, &run, &["Sure"], Err(error(CliErrorKind::Failed, "usage limit")));
        assert_eq!(s.state.phase, Phase::Failed);
        assert_eq!(s.state.result, "Sure");
        assert_eq!(s.state.error, Some(error(CliErrorKind::Failed, "usage limit")));
    }

    #[test]
    fn sends_the_edited_result_in_a_follow_up() {
        let mut s = session();
        let run = s.start();
        finish(&mut s, &run, &["First"], Ok(()));
        s.set_result("My edit");
        let follow = s.submit_input("shorter").unwrap();
        assert!(follow.request.prompt.contains("My edit"));
        assert!(follow.request.prompt.contains("shorter"));
        assert!(follow.request.prompt.contains("Review my PR?"));
        finish(&mut s, &follow, &["Short"], Ok(()));
        assert_eq!(s.state.result, "Short");
    }

    #[test]
    fn restores_the_edit_when_a_follow_up_fails_with_no_output() {
        let mut s = session();
        let run = s.start();
        finish(&mut s, &run, &["First"], Ok(()));
        s.set_result("My edit");
        let follow = s.submit_input("shorter").unwrap();
        finish(&mut s, &follow, &[], Err(error(CliErrorKind::Timeout, "slow")));
        assert_eq!(s.state.phase, Phase::Failed);
        assert_eq!(s.state.result, "My edit");
    }

    #[test]
    fn retries_the_last_request() {
        let mut s = session();
        let run = s.start();
        finish(&mut s, &run, &["First"], Ok(()));
        s.set_result("My edit");
        let follow = s.submit_input("shorter").unwrap();
        finish(&mut s, &follow, &[], Err(error(CliErrorKind::Timeout, "slow")));
        let retry = s.retry();
        assert_eq!(retry.request.prompt, follow.request.prompt);
        finish(&mut s, &retry, &["Short"], Ok(()));
        assert_eq!(s.state.phase, Phase::Ready);
        assert_eq!(s.state.result, "Short");
    }

    #[test]
    fn ignores_events_from_a_replaced_or_cancelled_run() {
        let mut s = session();
        let old = s.start();
        s.on_text(old.id, "Old");
        let new = s.submit_input("shorter").unwrap();
        assert!(!s.on_text(old.id, "late"));
        assert!(!s.on_done(old.id, Ok(())));
        finish(&mut s, &new, &["New"], Ok(()));
        assert_eq!(s.state.result, "New");
        s.cancel();
        assert!(!s.on_text(new.id, "x"));
    }

    #[test]
    fn ignores_blank_input() {
        let mut s = session();
        s.start();
        assert!(s.submit_input("   ").is_none());
    }

    #[test]
    fn ignores_edits_while_generating() {
        let mut s = session();
        let run = s.start();
        s.on_text(run.id, "x");
        s.set_result("mine");
        assert_eq!(s.state.result, "x");
    }

    /// An Explain session that has shown its first explanation, "First".
    fn explained() -> ActionSession {
        let mut s = session_for(ActionId::Explain, Rc::default());
        let run = s.start();
        finish(&mut s, &run, &["First"], Ok(()));
        s
    }

    fn ask(s: &mut ActionSession, question: &str, answer: &str) -> String {
        let run = s.submit_input(question).unwrap();
        finish(s, &run, &[answer], Ok(()));
        run.request.prompt
    }

    #[test]
    fn explain_sends_the_whole_conversation_in_a_follow_up() {
        let mut s = explained();
        ask(&mut s, "why?", "Second");
        ask(&mut s, "example?", "Third");
        let prompt = ask(&mut s, "and then?", "Fourth");
        for part in ["First", "why?", "Second", "example?", "Third", "and then?"] {
            assert_eq!(prompt.matches(part).count(), 1, "{part}");
        }
        assert!(prompt.contains("<current_result>\nThird\n</current_result>"));
    }

    #[test]
    fn explain_leaves_an_unanswered_question_out_of_the_conversation() {
        let mut s = explained();
        let failed = s.submit_input("lost question").unwrap();
        finish(&mut s, &failed, &[], Err(error(CliErrorKind::Timeout, "slow")));
        let prompt = ask(&mut s, "why?", "Second");
        assert!(!prompt.contains("lost question"));
        assert!(!prompt.contains("<earlier_answer>"));
        assert!(prompt.contains("<current_result>\nFirst\n</current_result>"));
    }

    #[test]
    fn explain_remembers_a_question_answered_on_retry() {
        let mut s = explained();
        let failed = s.submit_input("why?").unwrap();
        finish(&mut s, &failed, &[], Err(error(CliErrorKind::Timeout, "slow")));
        let retry = s.retry();
        finish(&mut s, &retry, &["Sec", "ond"], Ok(()));
        let prompt = ask(&mut s, "example?", "Third");
        assert_eq!(prompt.matches("why?").count(), 1);
        assert_eq!(prompt.matches("<earlier_answer>").count(), 1);
    }

    #[test]
    fn explain_remembers_a_question_with_a_partial_answer() {
        let mut s = explained();
        let failed = s.submit_input("why?").unwrap();
        finish(&mut s, &failed, &["Beca"], Err(error(CliErrorKind::Failed, "usage limit")));
        let prompt = ask(&mut s, "go on", "Second");
        assert!(prompt.contains("<earlier_instruction>\nwhy?\n</earlier_instruction>"));
        assert!(prompt.contains("<current_result>\nBeca\n</current_result>"));
    }

    #[test]
    fn rewrite_actions_do_not_keep_a_conversation() {
        for action in [ActionId::Draft, ActionId::Translate] {
            let mut s = session_for(action, Rc::default());
            let run = s.start();
            finish(&mut s, &run, &["First"], Ok(()));
            ask(&mut s, "shorter", "Second");
            let prompt = ask(&mut s, "friendlier", "Third");
            assert!(!prompt.contains("<earlier_answer>"));
            assert!(!prompt.contains("shorter"));
        }
    }

    #[test]
    fn reads_the_style_for_each_generation() {
        let style = Rc::new(RefCell::new(Some("first style".to_string())));
        let mut s = session_with_style(style.clone());
        let first = s.start();
        finish(&mut s, &first, &[], Ok(()));
        *style.borrow_mut() = Some("second style".into());
        let second = s.submit_input("again").unwrap();
        assert!(first.request.system.contains("first style"));
        assert!(second.request.system.contains("second style"));
    }
}
