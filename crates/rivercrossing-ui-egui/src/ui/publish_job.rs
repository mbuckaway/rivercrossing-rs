// SPDX-License-Identifier: GPL-3.0-only

//! The `WordPress` publish job: render the fragment, find the page, create or update it.
//!
//! The job runs on its own thread (R-86), so the blocking HTTP calls never touch the UI thread.
//! Cancel is honoured at every checkpoint: before the lookup, before the publish, and after the
//! publish returns. The writer seam is a trait so the orchestration is unit-tested without a site.

use rivercrossing_htmlexport::error::ExportError;
use rivercrossing_wordpress::{
    BasicAuth, PageDraft, PublishedPage, WordPressError, find_page_by_slug, publish_page,
};

use crate::ui::presenters::export_input;
use crate::ui::presenters::publish_wordpress::PublishKind;
use crate::ui::state::exports::PublishStart;

#[cfg(test)]
mod tests;

/// Why one publish attempt failed.
#[derive(Debug)]
pub(crate) enum PublishError {
    /// The page fragment could not be rendered.
    Render(ExportError),
    /// The site refused one of its two calls.
    Site(WordPressError),
}

impl std::fmt::Display for PublishError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Render(error) => write!(formatter, "{error}"),
            Self::Site(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for PublishError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Render(error) => Some(error),
            Self::Site(error) => Some(error),
        }
    }
}

impl From<WordPressError> for PublishError {
    fn from(error: WordPressError) -> Self {
        Self::Site(error)
    }
}

/// The two network calls the publish makes.
#[cfg_attr(test, mockall::automock)]
#[expect(
    clippy::too_many_arguments,
    reason = "the seam mirrors the crate's own (base, auth, slug|draft) parameter list"
)]
pub(crate) trait PageWriter {
    /// Return the id of the page at `slug`, or `None` when the site has none.
    ///
    /// # Errors
    ///
    /// Return the crate's own error when the lookup fails.
    fn find(
        &self,
        base_url: &str,
        auth: &BasicAuth,
        slug: &str,
    ) -> Result<Option<i64>, WordPressError>;

    /// Create or update the page that `draft` names.
    ///
    /// # Errors
    ///
    /// Return the crate's own error when the publish fails.
    #[expect(
        clippy::elidable_lifetime_names,
        reason = "the trait object's PageDraft borrow names its lifetime for the mockall double"
    )]
    fn publish<'a>(
        &self,
        base_url: &str,
        auth: &BasicAuth,
        draft: &PageDraft<'a>,
    ) -> Result<PublishedPage, WordPressError>;
}

/// The real writer: the `rivercrossing-wordpress` crate over its HTTPS transport.
pub(crate) struct WordPressWriter;

impl PageWriter for WordPressWriter {
    fn find(
        &self,
        base_url: &str,
        auth: &BasicAuth,
        slug: &str,
    ) -> Result<Option<i64>, WordPressError> {
        find_page_by_slug(base_url, auth, slug)
    }

    #[expect(
        clippy::elidable_lifetime_names,
        reason = "the trait object's PageDraft borrow names its lifetime for the mockall double"
    )]
    fn publish<'a>(
        &self,
        base_url: &str,
        auth: &BasicAuth,
        draft: &PageDraft<'a>,
    ) -> Result<PublishedPage, WordPressError> {
        publish_page(base_url, auth, draft)
    }
}

/// How one publish attempt ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PublishOutcome {
    /// The site created or updated the page.
    Published(PublishedPage),
    /// The operator cancelled at a checkpoint; nothing further happened.
    Cancelled,
}

/// The site a publish talks to: its base URL and the account's credentials.
///
/// Every writer call needs both, so they travel together.
struct Site<'a> {
    base_url: &'a str,
    auth: &'a BasicAuth,
}

/// Run one publish attempt, checking the operator's cancel request at each checkpoint.
///
/// # Errors
///
/// Return the render refusal or the site's own error.
pub(crate) fn run_publish(
    writer: &dyn PageWriter,
    start: &PublishStart,
    is_cancelled: &dyn Fn() -> bool,
) -> Result<PublishOutcome, PublishError> {
    let content = if start.form.kind == PublishKind::Podium {
        export_input::render_wordpress_podium(&start.input).map_err(PublishError::Render)?
    } else {
        export_input::render_wordpress_full(&start.input).map_err(PublishError::Render)?
    };
    let auth = BasicAuth::new(start.form.username.as_str(), start.form.password.as_str());
    let site = Site {
        base_url: &start.form.base_url,
        auth: &auth,
    };
    if is_cancelled() {
        return Ok(PublishOutcome::Cancelled);
    }
    let page_id = writer.find(site.base_url, site.auth, &start.form.slug)?;
    if is_cancelled() {
        return Ok(PublishOutcome::Cancelled);
    }
    let parent = resolve_parent(writer, &site, &start.form.parent)?;
    if is_cancelled() {
        return Ok(PublishOutcome::Cancelled);
    }
    let draft = PageDraft {
        title: &start.form.title,
        slug: &start.form.slug,
        content: &content,
        status: start.form.status.as_value(),
        parent,
        page_id,
    };
    let page = writer.publish(site.base_url, site.auth, &draft)?;
    Ok(PublishOutcome::Published(page))
}

/// Return the parent page id that *parent* names.
///
/// A blank parent or `0` is top level (`None`), a numeric value is the page id, and anything else
/// is a slug the site resolves. A slug the site does not hold is top level too, exactly as the
/// Python `_resolve_parent` treats it; a failed lookup is the publish's failure, never a silent
/// top level.
///
/// # Errors
///
/// Return the site's own error when the slug lookup fails.
fn resolve_parent(
    writer: &dyn PageWriter,
    site: &Site<'_>,
    parent: &str,
) -> Result<Option<i64>, WordPressError> {
    let trimmed = parent.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if let Ok(id) = trimmed.parse::<i64>() {
        return Ok((id != 0).then_some(id));
    }
    Ok(writer
        .find(site.base_url, site.auth, trimmed)?
        .filter(|id| *id != 0))
}
