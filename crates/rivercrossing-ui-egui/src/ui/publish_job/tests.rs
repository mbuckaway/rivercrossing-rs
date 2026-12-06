// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the publish job: the checkpoints, the create/update split and the failures.

use rivercrossing_hands::best_hand;
use rivercrossing_htmlexport::error::ExportError;
use rivercrossing_htmlexport::types::{ExportInput, ExportOptions, RideInfo};
use rivercrossing_ride::EntryId;
use rivercrossing_standings::{EntryResult, Placed, SnapshotKind};
use rivercrossing_wordpress::{PublishedPage, WordPressError};
use time::Month;

use super::{MockPageWriter, PublishError, PublishOutcome, run_publish};
use crate::ui::presenters::export_input;
use crate::ui::presenters::publish_wordpress::{PublishForm, PublishKind, PublishStatus};
use crate::ui::state::exports::PublishStart;

/// Return the job's page payload.
fn payload() -> Result<ExportInput, Box<dyn std::error::Error>> {
    let date = time::Date::from_calendar_date(2026, Month::September, 20)?;
    Ok(ExportInput {
        ride: RideInfo {
            name: "GORBA EPIC 2026".to_owned(),
            event_date: date,
            venue: "Sea to Sky Gondola".to_owned(),
            lap_km: 8.0,
            organizer: "GORBA".to_owned(),
            scorer: "K. Singh".to_owned(),
        },
        placed: Vec::new(),
        options: ExportOptions::default(),
        generated: "Generated 2026-09-20".to_owned(),
        logo_src: None,
        team_logos: std::collections::BTreeMap::new(),
        riders: 0,
        self_test_unverified: false,
        tie_note: None,
    })
}

/// Return one valid publish start with *kind*.
fn start(kind: &str) -> Result<PublishStart, Box<dyn std::error::Error>> {
    Ok(PublishStart {
        form: PublishForm {
            base_url: "https://example.test".to_owned(),
            username: "organizer".to_owned(),
            password: "abcd efgh".to_owned(),
            title: "GORBA EPIC 2026 — Results".to_owned(),
            slug: "gorba-epic-2026-results".to_owned(),
            parent: "0".to_owned(),
            status: PublishStatus::Publish,
            kind: PublishKind::from_text(kind),
        },
        input: Box::new(payload()?),
    })
}

/// Return the base URL every stub exchanges.
const BASE_URL: &str = "https://example.test";

/// Return the slug every full-results publish looks up.
const SLUG: &str = "gorba-epic-2026-results";

#[test]
fn test_publish_start_debug_redacts_the_password() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let start = start("full")?;

    // Act
    let printed = format!("{start:?}");

    // Assert
    assert!(!printed.contains("abcd efgh"), "{printed}");
    assert!(printed.contains("<redacted>"), "{printed}");
    Ok(())
}

#[test]
fn test_publish_error_display_renders_the_render_refusal() {
    // Arrange
    let error = PublishError::Render(ExportError::Template(
        "the page could not be rendered".to_owned(),
    ));

    // Act
    let printed = error.to_string();

    // Assert
    assert_eq!(printed, "template: the page could not be rendered");
}

#[test]
fn test_publish_error_display_renders_the_site_error() {
    // Arrange
    let error = PublishError::Site(WordPressError::Unavailable {
        message: "the site is down".to_owned(),
    });

    // Act
    let printed = error.to_string();

    // Assert
    assert_eq!(printed, "the site is down");
}

#[test]
fn test_publish_error_source_returns_the_render_cause() {
    // Arrange
    let error = PublishError::Render(ExportError::Template(
        "the page could not be rendered".to_owned(),
    ));

    // Act
    let source = std::error::Error::source(&error).map(std::string::ToString::to_string);

    // Assert
    assert_eq!(
        source,
        Some("template: the page could not be rendered".to_owned())
    );
}

#[test]
fn test_publish_error_source_returns_the_site_cause() {
    // Arrange
    let error = PublishError::Site(WordPressError::Unavailable {
        message: "the site is down".to_owned(),
    });

    // Act
    let source = std::error::Error::source(&error).map(std::string::ToString::to_string);

    // Assert
    assert_eq!(source, Some("the site is down".to_owned()));
}

/// Return the page a publish reports.
fn page(created: bool) -> PublishedPage {
    PublishedPage {
        id: 7,
        link: "https://example.test/?page_id=7".to_owned(),
        status: "publish".to_owned(),
        created,
    }
}

#[test]
fn test_run_publish_given_no_existing_page_creates_it() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer
        .expect_find()
        .with(
            mockall::predicate::eq("https://example.test"),
            mockall::predicate::always(),
            mockall::predicate::eq("gorba-epic-2026-results"),
        )
        .times(1)
        .returning(|_, _, _| Ok(None));
    writer
        .expect_publish()
        .withf(|base, _auth, draft| {
            base == "https://example.test" && draft.page_id.is_none() && draft.parent.is_none()
        })
        .times(1)
        .returning(|_, _, _| Ok(page(true)));

    // Act
    let outcome = run_publish(&writer, &start("full")?, &|| false)?;

    // Assert
    assert_eq!(outcome, PublishOutcome::Published(page(true)));
    Ok(())
}

#[test]
fn test_run_publish_given_an_existing_page_updates_it() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a podium start publishes the podium fragment, not the full results page.
    let start = start("podium")?;
    let content = export_input::render_wordpress_podium(&start.input)?;
    let mut writer = MockPageWriter::new();
    writer
        .expect_find()
        .with(
            mockall::predicate::eq(BASE_URL),
            mockall::predicate::always(),
            mockall::predicate::eq(SLUG),
        )
        .times(1)
        .returning(|_, _, _| Ok(Some(7)));
    writer
        .expect_publish()
        .withf(move |_, _, draft| draft.page_id == Some(7) && draft.content == content.as_str())
        .times(1)
        .returning(|_, _, _| Ok(page(false)));

    // Act
    let outcome = run_publish(&writer, &start, &|| false)?;

    // Assert
    assert_eq!(outcome, PublishOutcome::Published(page(false)));
    Ok(())
}

#[test]
fn test_run_publish_given_a_cancel_before_the_lookup_contacts_nothing()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer.expect_find().times(0);
    writer.expect_publish().times(0);

    // Act
    let outcome = run_publish(&writer, &start("full")?, &|| true)?;

    // Assert
    assert_eq!(outcome, PublishOutcome::Cancelled);
    Ok(())
}

#[test]
fn test_run_publish_given_a_cancel_after_the_lookup_does_not_publish()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer
        .expect_find()
        .with(
            mockall::predicate::eq(BASE_URL),
            mockall::predicate::always(),
            mockall::predicate::eq(SLUG),
        )
        .times(1)
        .returning(|_, _, _| Ok(None));
    writer.expect_publish().times(0);
    let polls = std::cell::Cell::new(0_u32);
    let cancel = || {
        let seen = polls.get();
        polls.set(seen + 1);
        seen >= 1
    };

    // Act
    let outcome = run_publish(&writer, &start("full")?, &cancel)?;

    // Assert
    assert_eq!(outcome, PublishOutcome::Cancelled);
    Ok(())
}

#[test]
fn test_run_publish_given_a_failed_lookup_returns_its_sentence()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer.expect_find().times(1).returning(|_, _, _| {
        Err(WordPressError::Unavailable {
            message: "the site refused the login".to_owned(),
        })
    });

    // Act
    let result = run_publish(&writer, &start("full")?, &|| false);

    // Assert
    assert!(matches!(
        result,
        Err(PublishError::Site(WordPressError::Unavailable { message }))
            if message == "the site refused the login"
    ));
    Ok(())
}

#[test]
fn test_run_publish_given_a_failed_publish_returns_its_sentence()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer
        .expect_find()
        .with(
            mockall::predicate::eq(BASE_URL),
            mockall::predicate::always(),
            mockall::predicate::eq(SLUG),
        )
        .times(1)
        .returning(|_, _, _| Ok(None));
    writer.expect_publish().times(1).returning(|_, _, _| {
        Err(WordPressError::Response {
            code: "rest_forbidden".to_owned(),
            message: "the site timed out".to_owned(),
            status: 500,
        })
    });

    // Act
    let result = run_publish(&writer, &start("full")?, &|| false);

    // Assert
    assert!(matches!(
        result,
        Err(PublishError::Site(WordPressError::Response {
            code,
            message,
            status,
        })) if code == "rest_forbidden" && message == "the site timed out" && status == 500
    ));
    Ok(())
}

/// Return one valid publish start whose parent field is *parent*.
fn start_with_parent(parent: &str) -> Result<PublishStart, Box<dyn std::error::Error>> {
    let mut start = start("full")?;
    parent.clone_into(&mut start.form.parent);
    Ok(start)
}

#[test]
fn test_run_publish_given_a_numeric_parent_uses_it_as_the_page_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer
        .expect_find()
        .with(
            mockall::predicate::eq("https://example.test"),
            mockall::predicate::always(),
            mockall::predicate::eq("gorba-epic-2026-results"),
        )
        .times(1)
        .returning(|_, _, _| Ok(None));
    writer
        .expect_publish()
        .withf(|_, _, draft| draft.page_id.is_none() && draft.parent == Some(42))
        .times(1)
        .returning(|_, _, _| Ok(page(true)));

    // Act
    let outcome = run_publish(&writer, &start_with_parent(" 42 ")?, &|| false)?;

    // Assert
    assert_eq!(outcome, PublishOutcome::Published(page(true)));
    Ok(())
}

#[test]
fn test_run_publish_given_a_blank_parent_publishes_at_the_top_level()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer
        .expect_find()
        .with(
            mockall::predicate::eq(BASE_URL),
            mockall::predicate::always(),
            mockall::predicate::eq(SLUG),
        )
        .times(1)
        .returning(|_, _, _| Ok(None));
    writer
        .expect_publish()
        .withf(|_, _, draft| draft.parent.is_none())
        .times(1)
        .returning(|_, _, _| Ok(page(true)));

    // Act
    let outcome = run_publish(&writer, &start_with_parent("   ")?, &|| false)?;

    // Assert
    assert_eq!(outcome, PublishOutcome::Published(page(true)));
    Ok(())
}

#[test]
fn test_run_publish_given_a_slug_parent_resolves_the_page_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer
        .expect_find()
        .with(
            mockall::predicate::eq("https://example.test"),
            mockall::predicate::always(),
            mockall::predicate::eq("gorba-epic-2026-results"),
        )
        .times(1)
        .returning(|_, _, _| Ok(None));
    writer
        .expect_find()
        .with(
            mockall::predicate::eq("https://example.test"),
            mockall::predicate::always(),
            mockall::predicate::eq("results-archive"),
        )
        .times(1)
        .returning(|_, _, _| Ok(Some(9)));
    writer
        .expect_publish()
        .withf(|_, _, draft| draft.parent == Some(9) && draft.page_id.is_none())
        .times(1)
        .returning(|_, _, _| Ok(page(true)));

    // Act
    let outcome = run_publish(&writer, &start_with_parent("results-archive")?, &|| false)?;

    // Assert
    assert_eq!(outcome, PublishOutcome::Published(page(true)));
    Ok(())
}

#[test]
fn test_run_publish_given_a_missing_slug_parent_publishes_at_the_top_level()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer
        .expect_find()
        .with(
            mockall::predicate::always(),
            mockall::predicate::always(),
            mockall::predicate::eq("gorba-epic-2026-results"),
        )
        .times(1)
        .returning(|_, _, _| Ok(None));
    writer
        .expect_find()
        .with(
            mockall::predicate::always(),
            mockall::predicate::always(),
            mockall::predicate::eq("no-such-page"),
        )
        .times(1)
        .returning(|_, _, _| Ok(None));
    writer
        .expect_publish()
        .withf(|_, _, draft| draft.parent.is_none())
        .times(1)
        .returning(|_, _, _| Ok(page(true)));

    // Act
    let outcome = run_publish(&writer, &start_with_parent("no-such-page")?, &|| false)?;

    // Assert
    assert_eq!(outcome, PublishOutcome::Published(page(true)));
    Ok(())
}

#[test]
fn test_run_publish_given_a_failed_parent_lookup_returns_its_sentence()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = MockPageWriter::new();
    writer
        .expect_find()
        .with(
            mockall::predicate::always(),
            mockall::predicate::always(),
            mockall::predicate::eq("gorba-epic-2026-results"),
        )
        .times(1)
        .returning(|_, _, _| Ok(None));
    writer
        .expect_find()
        .with(
            mockall::predicate::always(),
            mockall::predicate::always(),
            mockall::predicate::eq("broken-parent"),
        )
        .times(1)
        .returning(|_, _, _| {
            Err(WordPressError::Unavailable {
                message: "the site refused the parent lookup".to_owned(),
            })
        });
    writer.expect_publish().times(0);

    // Act
    let result = run_publish(&writer, &start_with_parent("broken-parent")?, &|| false);

    // Assert
    assert!(matches!(
        result,
        Err(PublishError::Site(WordPressError::Unavailable { message }))
            if message == "the site refused the parent lookup"
    ));
    Ok(())
}

/// Return one valid publish start whose one placed row has a non-numeric plate.
fn start_with_bad_plate() -> Result<PublishStart, Box<dyn std::error::Error>> {
    let mut start = start("full")?;
    start.input.placed.push(Placed {
        place: Some(1),
        result: EntryResult {
            entry_id: EntryId("key-1".to_owned()),
            plate: "not-a-number".to_owned(),
            name: "Sam Ellis".to_owned(),
            kind: SnapshotKind::Solo,
            laps: 1,
            total_time: 60.0,
            best_lap: 60.0,
            cards: Vec::new(),
            hand: best_hand(&[]),
            dnf: false,
            sex: None,
            tiebreak_card: None,
        },
        tie_note: None,
    });
    Ok(start)
}

#[test]
fn test_run_publish_given_an_unrenderable_row_returns_the_render_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the render fails before any network call.
    let mut writer = MockPageWriter::new();
    writer.expect_find().times(0);
    writer.expect_publish().times(0);

    // Act
    let result = run_publish(&writer, &start_with_bad_plate()?, &|| false);

    // Assert
    assert!(matches!(
        result,
        Err(PublishError::Render(ExportError::PlateNotNumeric { plate }))
            if plate == "not-a-number"
    ));
    Ok(())
}
