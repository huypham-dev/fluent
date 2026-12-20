//! Drives the Slint windows headlessly with Slint's testing backend and mock time.

use crate::{Bar, ChatMessage, Popup, SettingsWindow};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementRoot, mock_elapsed_time};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, ModelRc, VecModel};
use std::time::Duration;

const ICON_LABELS: [&str; 3] = ["Draft", "Explain", "Translate"];
const ICON_TIPS: [&str; 3] =
    ["Draft a reply to this text", "Explain this in Vietnamese", "Translate the selected text"];
const CLOSE_TIP: &str = "Close this popup (Esc)";

fn init() {
    i_slint_backend_testing::init_no_event_loop();
}

fn bar(tip_above: bool) -> Bar {
    let bar = Bar::new().unwrap();
    bar.set_tip_above(tip_above);
    bar.set_primary_language("Vietnamese".into());
    bar.set_shown(true);
    bar.show().unwrap();
    settle();
    bar
}

fn popup(kind: &str) -> Popup {
    let popup = Popup::new().unwrap();
    popup.set_kind(kind.into());
    popup.set_side("below".into());
    popup.set_result("Some text".into());
    popup.set_shown(true);
    popup.show().unwrap();
    settle();
    popup
}

/// Runs pending change handlers and instantiates conditional elements.
fn settle() {
    mock_elapsed_time(Duration::ZERO);
}

fn button(root: &impl ElementRoot, label: &str) -> ElementHandle {
    let found: Vec<_> = ElementHandle::find_by_accessible_label(root, label)
        .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .collect();
    assert_eq!(found.len(), 1, "one button labelled {label}");
    found.into_iter().next().unwrap()
}

fn center(element: &ElementHandle) -> LogicalPosition {
    let at = element.absolute_position();
    let size = element.size();
    LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn move_pointer(window: &slint::Window, position: LogicalPosition) {
    window.dispatch_event(WindowEvent::PointerMoved { position });
    settle();
}

fn bubble(root: &impl ElementRoot) -> Option<ElementHandle> {
    ElementHandle::find_by_element_id(root, "Tooltip::bubble").next()
}

/// The text of the tooltip that is showing, if any.
fn tooltip(root: &impl ElementRoot) -> Option<String> {
    let bubble = bubble(root)?;
    let label = ElementHandle::find_by_element_id(root, "Tooltip::label").next().expect("tooltip label");
    assert!(bubble.is_valid());
    Some(label.accessible_label().unwrap_or_default().to_string())
}

enum Host {
    Bar(Bar),
    Popup(Popup),
}

impl Host {
    fn window(&self) -> &slint::Window {
        match self {
            Host::Bar(bar) => bar.window(),
            Host::Popup(popup) => popup.window(),
        }
    }

    fn tooltip(&self) -> Option<String> {
        match self {
            Host::Bar(bar) => tooltip(bar),
            Host::Popup(popup) => tooltip(popup),
        }
    }

    fn bubble(&self) -> Option<ElementHandle> {
        match self {
            Host::Bar(bar) => bubble(bar),
            Host::Popup(popup) => bubble(popup),
        }
    }
}

/// An icon-only control, the window it lives in and its expected tooltip.
struct Target {
    name: &'static str,
    text: &'static str,
    host: Host,
    element: ElementHandle,
    above: bool,
}

fn bar_targets(tip_above: bool) -> Vec<Target> {
    ICON_LABELS
        .into_iter()
        .zip(ICON_TIPS)
        .map(|(label, text)| {
            let bar = bar(tip_above);
            let element = button(&bar, label);
            Target { name: label, text, host: Host::Bar(bar), element, above: tip_above }
        })
        .collect()
}

fn targets() -> Vec<Target> {
    let mut all = bar_targets(true);
    for (name, kind) in [("session close", "session"), ("message close", "message")] {
        let popup = popup(kind);
        let element = button(&popup, CLOSE_TIP);
        all.push(Target { name, text: CLOSE_TIP, host: Host::Popup(popup), element, above: false });
    }
    all
}

#[test]
fn icon_controls_have_accessible_labels() {
    init();
    let bar = bar(true);
    for label in ICON_LABELS {
        button(&bar, label);
    }
    for kind in ["session", "message"] {
        button(&popup(kind), CLOSE_TIP);
    }
}

#[test]
fn tooltip_shows_after_delay() {
    init();
    for target in targets() {
        assert_eq!(target.host.tooltip(), None, "{}: hidden at first", target.name);
        move_pointer(target.host.window(), center(&target.element));
        mock_elapsed_time(Duration::from_millis(399));
        assert_eq!(target.host.tooltip(), None, "{}: hidden before 400 ms", target.name);
        mock_elapsed_time(Duration::from_millis(2));
        assert_eq!(target.host.tooltip().as_deref(), Some(target.text), "{}: shown after 400 ms", target.name);
    }
}

#[test]
fn tooltip_hides_on_leave() {
    init();
    for target in targets() {
        move_pointer(target.host.window(), center(&target.element));
        mock_elapsed_time(Duration::from_millis(500));
        assert!(target.host.tooltip().is_some(), "{}: shown", target.name);
        move_pointer(target.host.window(), LogicalPosition::new(1.0, 1.0));
        assert_eq!(target.host.tooltip(), None, "{}: hidden at once on leave", target.name);
    }
}

#[test]
fn tooltip_hides_on_press() {
    init();
    for target in targets() {
        let at = center(&target.element);
        move_pointer(target.host.window(), at);
        mock_elapsed_time(Duration::from_millis(500));
        let button = slint::platform::PointerEventButton::Left;
        target.host.window().dispatch_event(WindowEvent::PointerPressed { position: at, button });
        settle();
        assert_eq!(target.host.tooltip(), None, "{}: hidden on press", target.name);
        mock_elapsed_time(Duration::from_millis(1000));
        assert_eq!(target.host.tooltip(), None, "{}: stays hidden until the pointer leaves", target.name);
    }
}

fn overlaps(a: &ElementHandle, b: &ElementHandle) -> bool {
    let (pa, sa, pb, sb) = (a.absolute_position(), a.size(), b.absolute_position(), b.size());
    pa.x < pb.x + sb.width && pb.x < pa.x + sa.width && pa.y < pb.y + sb.height && pb.y < pa.y + sa.height
}

fn assert_clear_of_target(target: &Target) {
    move_pointer(target.host.window(), center(&target.element));
    mock_elapsed_time(Duration::from_millis(500));
    let bubble = target.host.bubble().unwrap_or_else(|| panic!("{}: tooltip shown", target.name));
    assert!(!overlaps(&bubble, &target.element), "{}: tooltip covers the control", target.name);
    let (b, e) = (bubble.absolute_position(), target.element.absolute_position());
    if target.above {
        assert!(b.y + bubble.size().height <= e.y, "{}: tooltip above the control", target.name);
    } else {
        assert!(b.y >= e.y + target.element.size().height, "{}: tooltip below the control", target.name);
    }
    // The tooltip stays inside the window, so it is never clipped.
    let window = target.host.window().size().to_logical(target.host.window().scale_factor());
    assert!(b.x >= 0.0 && b.y >= 0.0, "{}: inside the window", target.name);
    assert!(b.x + bubble.size().width <= window.width, "{}: inside the window", target.name);
    assert!(b.y + bubble.size().height <= window.height, "{}: inside the window", target.name);
}

#[test]
fn tooltip_does_not_overlap_target() {
    init();
    for target in targets().iter().chain(&bar_targets(false)) {
        assert_clear_of_target(target);
    }
}

#[test]
fn labelled_button_has_no_tooltip() {
    init();
    let popup = popup("session");
    let copy = button(&popup, "Copy");
    move_pointer(popup.window(), center(&copy));
    mock_elapsed_time(Duration::from_millis(1000));
    assert_eq!(tooltip(&popup), None);
}

fn conversation(sentences: usize) -> Popup {
    let popup = popup("session");
    popup.set_action("explain".into());
    let long = "A long answer that has to wrap over several lines. ".repeat(sentences);
    let messages = vec![
        ChatMessage { question: false, text: long.as_str().into() },
        ChatMessage { question: true, text: "Why?".into() },
    ];
    popup.set_earlier(ModelRc::new(VecModel::from(messages)));
    popup.set_result(long.as_str().into());
    settle();
    popup
}

#[test]
fn explain_shows_earlier_questions_and_answers() {
    init();
    // Short enough to fit, since elements scrolled out of view are not found.
    let popup = conversation(2);
    let values = |id: &str| -> Vec<String> {
        ElementHandle::find_by_element_id(&popup, id)
            .map(|e| e.accessible_value().unwrap_or_default().to_string())
            .collect()
    };
    assert_eq!(values("Popup::question-text"), ["Why?"]);
    assert_eq!(values("Popup::answer-text").len(), 1);
}

#[test]
fn a_long_conversation_scrolls() {
    init();
    let popup = conversation(30);
    popup.invoke_scroll_to_end();
    settle();
    assert!(popup.invoke_at_end());
    let position = LogicalPosition::new(268.0, 160.0);
    popup.window().dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y: 120.0 });
    mock_elapsed_time(Duration::from_millis(500));
    // Scrolled up, so streaming text must not pull the view back down.
    assert!(!popup.invoke_at_end());
}

#[test]
fn the_latest_answer_gets_its_full_height() {
    init();
    let popup = conversation(2);
    // Both answers hold the same text, so they wrap to the same height.
    let height = |id: &str| ElementHandle::find_by_element_id(&popup, id).next().expect(id).size().height;
    assert_eq!(height("Popup::result-edit"), height("Popup::answer-text"));
}

#[test]
fn the_latest_answer_can_be_scrolled_to_its_end() {
    init();
    let popup = conversation(12);
    popup.invoke_scroll_to_end();
    settle();
    let find = |id: &str| ElementHandle::find_by_element_id(&popup, id).next().expect(id);
    let bottom = |e: ElementHandle| e.absolute_position().y + e.size().height;
    assert!(bottom(find("Popup::result-edit")) <= bottom(find("Popup::result-scroll")));
}

#[test]
fn wrapped_messages_never_overlap() {
    init();
    let popup = popup("session");
    let long = "A long message that has to wrap over several lines. ".repeat(3);
    let message = |question: bool| ChatMessage { question, text: long.as_str().into() };
    let messages = vec![message(false), message(true)];
    popup.set_earlier(ModelRc::new(VecModel::from(messages)));
    popup.set_result(long.as_str().into());
    settle();
    let find = |id: &str| ElementHandle::find_by_element_id(&popup, id).next().expect(id);
    let bottom = |e: ElementHandle| e.absolute_position().y + e.size().height;
    assert!(bottom(find("Popup::answer-text")) <= find("Popup::question-text").absolute_position().y);
    assert!(bottom(find("Popup::question-text")) <= find("Popup::result-edit").absolute_position().y);
}

fn settings_window() -> SettingsWindow {
    let window = SettingsWindow::new().unwrap();
    window.show().unwrap();
    settle();
    window
}

fn click(window: &slint::Window, element: &ElementHandle) {
    let (position, button) = (center(element), slint::platform::PointerEventButton::Left);
    move_pointer(window, position);
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
}

fn text_areas(root: &impl ElementRoot) -> Vec<String> {
    ElementHandle::find_by_element_id(root, "TextArea::input")
        .map(|e| e.accessible_value().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn each_action_has_a_settings_tab_for_its_prompt_and_buttons() {
    init();
    let window = settings_window();
    window.set_explain_prompt("Be brief.".into());
    window.set_explain_quick("Why?".into());
    // General has no prompt.
    assert_eq!(text_areas(&window), Vec::<String>::new());
    click(window.window(), &button(&window, "Explain"));
    assert_eq!(text_areas(&window), ["Be brief.", "Why?"]);
}

#[test]
fn reset_asks_for_the_defaults_of_the_open_tab() {
    init();
    let window = settings_window();
    let asked = std::rc::Rc::new(std::cell::Cell::new(-1));
    let seen = asked.clone();
    window.on_reset(move |action| seen.set(action));
    click(window.window(), &button(&window, "Translate"));
    click(window.window(), &button(&window, "Reset to default"));
    assert_eq!(asked.get(), 2);
}

#[test]
fn long_quick_buttons_stay_inside_the_popup() {
    init();
    let popup = popup("session");
    let long: Vec<slint::SharedString> = vec!["A rather long instruction to send".into(); 4];
    popup.set_quick(ModelRc::new(VecModel::from(long)));
    settle();
    let chips: Vec<_> = ElementHandle::find_by_element_id(&popup, "Popup::chip").collect();
    assert_eq!(chips.len(), 4);
    for chip in chips {
        // The card's right edge, less its padding.
        assert!(chip.absolute_position().x + chip.size().width <= 504.5);
    }
}

#[test]
fn switching_tabs_keeps_unsaved_choices() {
    init();
    let window = settings_window();
    window.set_model_labels(ModelRc::new(VecModel::from(vec!["One".into(), "Two".into(), "Three".into()])));
    window.set_explain_model_index(2);
    click(window.window(), &button(&window, "Explain"));
    let input = ElementHandle::find_by_element_id(&window, "TextArea::input").next().expect("prompt box");
    click(window.window(), &input);
    window.window().dispatch_event(WindowEvent::KeyPressed { text: "x".into() });
    settle();
    let typed = window.get_explain_prompt();
    assert!(typed.contains('x'));
    click(window.window(), &button(&window, "General"));
    click(window.window(), &button(&window, "Explain"));
    assert_eq!(window.get_explain_model_index(), 2);
    assert_eq!(text_areas(&window)[0], typed.as_str());
}

/// Presses Enter right after a result is ready, and reports what it did.
fn enter_after_ready(enter_copies: bool, typed: &str) -> (u32, Vec<String>) {
    let popup = popup("session");
    popup.set_enter_copies(enter_copies);
    let copies = std::rc::Rc::new(std::cell::Cell::new(0));
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let (count, log) = (copies.clone(), sent.clone());
    popup.on_copy(move || count.set(count.get() + 1));
    popup.on_submit(move |text| {
        let send = !text.is_empty();
        if send {
            log.borrow_mut().push(text.to_string());
        }
        send
    });
    popup.invoke_focus_after_ready();
    settle();
    for key in typed.chars().map(slint::SharedString::from).chain([slint::platform::Key::Return.into()]) {
        popup.window().dispatch_event(WindowEvent::KeyPressed { text: key });
        settle();
    }
    assert_eq!(popup.get_result(), "Some text", "typing never changes a result");
    let sent = sent.borrow().clone();
    (copies.get(), sent)
}

#[test]
fn enter_on_an_empty_input_copies_a_draft() {
    init();
    assert_eq!(enter_after_ready(true, ""), (1, vec![]));
    assert_eq!(enter_after_ready(true, "hi"), (0, vec!["hi".to_string()]));
    assert_eq!(enter_after_ready(false, ""), (0, vec![]));
}

#[test]
fn popup_has_resize_grips_on_every_edge_and_corner() {
    init();
    let popup = popup("session");
    let grips = ElementHandle::find_by_accessible_label(&popup, "Resize window").count();
    assert_eq!(grips, 8, "four edges and four corners");
}

#[test]
fn bundled_translation_switches_labels_without_a_restart() {
    init();
    let bar = bar(true);
    let popup = popup("session");
    button(&bar, "Explain");
    button(&popup, CLOSE_TIP);

    slint::select_bundled_translation("vi").unwrap();
    settle();
    for label in ["Soạn", "Giải thích", "Dịch"] {
        button(&bar, label);
    }
    button(&popup, "Đóng cửa sổ này (Esc)");

    slint::select_bundled_translation("en").unwrap();
    settle();
    button(&bar, "Explain");
    button(&popup, CLOSE_TIP);
}

#[test]
fn settings_window_offers_both_interface_languages() {
    use slint::Model;
    init();
    let window = settings_window();
    let labels: Vec<_> = crate::i18n::Language::ALL.iter().map(|l| slint::SharedString::from(l.label())).collect();
    window.set_language_labels(ModelRc::new(VecModel::from(labels)));
    settle();
    assert_eq!(window.get_language_index(), 0);
    assert_eq!(window.get_language_labels().row_count(), 2);
}
