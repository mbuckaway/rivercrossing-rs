// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the native message boxes: the kind mapping, the accept rule and the headless
//! fallback.

use std::cell::RefCell;
use std::rc::Rc;

use craft::dialogs::{
    Answer, FileDialog, Message, MessageButtons, MessageLevel, MessageResult, Request, Wake,
};
use rstest::rstest;

use super::{NativeDialogs, accepts};
use crate::ui::action::spec::{CommandId, NativeDialog};
use crate::ui::state::{NativeTask, PendingNative};

/// Return a pending confirmation of *dialog* that quits the app.
fn pending(dialog: NativeDialog) -> PendingNative {
    PendingNative {
        dialog,
        then: NativeTask::Command(CommandId::AppQuit),
    }
}

#[test]
fn test_ask_queues_the_confirmation_and_returns_its_answer() {
    // Arrange
    let seen: Rc<RefCell<Vec<Request>>> = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&seen);
    let mut native = NativeDialogs::new(Wake::none());
    native.set_override(Some(Box::new(move |request| {
        recorded.borrow_mut().push(request.clone());
        Answer::Message(MessageResult::Ok)
    })));
    native.ask(&pending(NativeDialog::Confirm), "Quit?");

    // Act
    native.show_pending();
    let answers = native.answers();

    // Assert
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0].0.dialog, NativeDialog::Confirm);
    assert!(accepts(&answers[0].1));
    let requests = seen.borrow();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0],
        Request::Message(Message {
            level: MessageLevel::Info,
            title: "Confirm".to_owned(),
            description: "Quit?".to_owned(),
            buttons: MessageButtons::OkCancel,
        })
    );
}

#[test]
fn test_a_danger_box_is_a_warning_level_and_a_prompt_is_information() {
    // Arrange
    let seen: Rc<RefCell<Vec<Request>>> = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&seen);
    let mut native = NativeDialogs::new(Wake::none());
    native.set_override(Some(Box::new(move |request| {
        recorded.borrow_mut().push(request.clone());
        Answer::Message(MessageResult::Cancel)
    })));

    // Act
    native.ask(&pending(NativeDialog::Danger), "Stop the ride?");
    native.show_pending();
    let answers = native.answers();
    native.ask(&pending(NativeDialog::Prompt), "Duplicate?");
    native.show_pending();
    let _ = native.answers();

    // Assert
    assert_eq!(answers.len(), 1);
    assert!(!accepts(&answers[0].1));
    let requests = seen.borrow();
    let levels: Vec<MessageLevel> = requests
        .iter()
        .map(|request| match request {
            Request::Message(message) => message.level,
            Request::File(_) => MessageLevel::Info,
        })
        .collect();
    assert_eq!(levels, vec![MessageLevel::Warning, MessageLevel::Info]);
}

#[test]
fn test_an_error_box_offers_one_button() {
    // Arrange
    let seen: Rc<RefCell<Vec<Request>>> = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&seen);
    let mut native = NativeDialogs::new(Wake::none());
    native.set_override(Some(Box::new(move |request| {
        recorded.borrow_mut().push(request.clone());
        Answer::Message(MessageResult::Ok)
    })));

    // Act
    native.ask(&pending(NativeDialog::Error), "The export failed");
    native.show_pending();
    let _ = native.answers();

    // Assert
    let requests = seen.borrow();
    assert!(matches!(
        requests.first(),
        Some(Request::Message(message))
            if message.level == MessageLevel::Error
                && message.buttons == MessageButtons::Ok
    ));
}

#[rstest]
#[case(Answer::Message(MessageResult::Ok), true)]
#[case(Answer::Message(MessageResult::Yes), true)]
#[case(Answer::Message(MessageResult::Custom("Open".to_owned())), true)]
#[case(Answer::Message(MessageResult::Cancel), false)]
#[case(Answer::Message(MessageResult::No), false)]
#[case(Answer::Cancelled, false)]
#[case(Answer::Paths(Vec::new()), false)]
#[case(Answer::Unavailable("no portal".to_owned()), false)]
fn test_accepts_given_an_answer_reads_its_button(#[case] answer: Answer, #[case] wanted: bool) {
    // Act
    let accepted = accepts(&answer);

    // Assert
    assert_eq!(accepted, wanted);
}

#[test]
fn test_set_unavailable_answers_the_next_box_from_the_override() {
    // Arrange
    let mut native = NativeDialogs::new(Wake::none());
    native.set_unavailable();
    native.ask(&pending(NativeDialog::Confirm), "Quit?");

    // Act
    native.show_pending();
    let answers = native.answers();

    // Assert
    assert!(matches!(
        answers.first(),
        Some((_, Answer::Unavailable(reason)))
            if reason.as_str() == "the host shows no native dialogs"
    ));
}

#[test]
fn test_native_dialogs_debug_reports_open_and_queued() {
    // Arrange
    let native = NativeDialogs::new(Wake::none());

    // Act
    let printed = format!("{native:?}");

    // Assert
    assert!(printed.contains("open: false"), "{printed}");
    assert!(printed.contains("queued: 0"), "{printed}");
}

#[test]
fn test_a_headless_queue_answers_unavailable() {
    // Arrange
    let mut native = NativeDialogs::headless(Wake::none());
    native.ask(&pending(NativeDialog::Confirm), "Quit?");

    // Act
    native.show_pending();
    let answers = native.answers();

    // Assert
    assert_eq!(answers.len(), 1);
    assert!(matches!(&answers[0].1, Answer::Unavailable(reason) if !reason.is_empty()));
    assert!(!accepts(&answers[0].1));
}

/// Return a pending confirmation that runs *then*.
fn task(then: NativeTask) -> PendingNative {
    PendingNative {
        dialog: crate::ui::action::spec::NativeDialog::Confirm,
        then,
    }
}

#[rstest]
#[case(
    task(NativeTask::Command(CommandId::AppQuit)),
    Answer::Message(MessageResult::Ok),
    Some(NativeTask::Command(CommandId::AppQuit))
)]
#[case(
    task(NativeTask::Command(CommandId::AppQuit)),
    Answer::Message(MessageResult::Cancel),
    None
)]
#[case(
    task(NativeTask::OpenPublished { link: "https://example.test/?page_id=7".to_owned() }),
    Answer::Message(MessageResult::Custom("Open".to_owned())),
    Some(NativeTask::OpenPublished { link: "https://example.test/?page_id=7".to_owned() })
)]
#[case(
    task(NativeTask::OpenPublished { link: "https://example.test/?page_id=7".to_owned() }),
    Answer::Message(MessageResult::Ok),
    None
)]
#[case(
    task(NativeTask::OpenPublished { link: "https://example.test/?page_id=7".to_owned() }),
    Answer::Message(MessageResult::Custom("Cancel".to_owned())),
    None
)]
#[case(
    task(NativeTask::RetryPublish),
    Answer::Message(MessageResult::Custom("Retry".to_owned())),
    Some(NativeTask::RetryPublish)
)]
#[case(
    task(NativeTask::RetryPublish),
    Answer::Message(MessageResult::Custom("Cancel".to_owned())),
    None
)]
#[case(
    task(NativeTask::RetryPublish),
    Answer::Message(MessageResult::Ok),
    Some(NativeTask::RetryPublish)
)]
#[case(
    task(NativeTask::ExportFile { kind: crate::ui::state::exports::ExportKind::Html }),
    Answer::Paths(vec![std::path::PathBuf::from("/tmp/results.html")]),
    None
)]
fn test_accepted_task_given_an_answer_returns_the_task_it_runs(
    #[case] pending: PendingNative,
    #[case] answer: Answer,
    #[case] expected: Option<NativeTask>,
) {
    // Act
    let accepted = super::accepted_task(&pending, &answer);

    // Assert
    assert_eq!(accepted, expected);
}

#[test]
fn test_a_retry_box_is_an_error_level() {
    // Act
    let message = super::message_box(
        &task(NativeTask::RetryPublish),
        "Publish",
        "The publish failed. Retry?",
    );

    // Assert
    assert_eq!(message.level, MessageLevel::Error);
    assert_eq!(
        message.buttons,
        MessageButtons::OkCancelCustom("Retry".to_owned(), "Cancel".to_owned())
    );
}

#[test]
fn test_ask_file_queues_the_save_picker_and_returns_its_path() {
    // Arrange
    let wanted = std::path::PathBuf::from("/tmp/results.html");
    let answered = wanted.clone();
    let mut native = NativeDialogs::new(Wake::none());
    native.set_override(Some(Box::new(move |_request| {
        Answer::Paths(vec![answered.clone()])
    })));
    let pending = task(NativeTask::ExportFile {
        kind: crate::ui::state::exports::ExportKind::Html,
    });

    // Act
    native.ask_file(&pending, FileDialog::save().file_name("results.html"));
    native.show_pending();
    let answers = native.answers();

    // Assert
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0].1, Answer::Paths(vec![wanted]));
    assert!(matches!(
        answers[0].0.then,
        NativeTask::ExportFile {
            kind: crate::ui::state::exports::ExportKind::Html
        }
    ));
}

#[test]
fn test_the_publish_outcome_boxes_carry_their_custom_buttons() {
    // Arrange
    let seen: Rc<RefCell<Vec<Request>>> = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&seen);
    let mut native = NativeDialogs::new(Wake::none());
    native.set_override(Some(Box::new(move |request| {
        recorded.borrow_mut().push(request.clone());
        Answer::Message(MessageResult::Ok)
    })));

    // Act
    native.ask(
        &task(NativeTask::OpenPublished {
            link: "https://example.test".to_owned(),
        }),
        "Published to https://example.test",
    );
    native.show_pending();
    let _ = native.answers();
    native.ask(
        &task(NativeTask::RetryPublish),
        "The publish failed. Retry?",
    );
    native.show_pending();
    let _ = native.answers();

    // Assert
    let requests = seen.borrow();
    assert!(matches!(
        requests.first(),
        Some(Request::Message(message))
            if message.buttons
                == MessageButtons::OkCancelCustom("Open".to_owned(), "OK".to_owned())
    ));
    assert!(matches!(
        requests.get(1),
        Some(Request::Message(message))
            if message.buttons
                == MessageButtons::OkCancelCustom("Retry".to_owned(), "Cancel".to_owned())
    ));
}
