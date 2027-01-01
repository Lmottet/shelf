//! What an Admin sends about a Meeting, and what of it is kept.

use serde::Deserialize;
use time::{OffsetDateTime, UtcOffset};
use utoipa::ToSchema;
use uuid::Uuid;

use super::references::MeetingReferenceInput;
use crate::{error::ApiError, extract::Patch, text};

/// The database's CHECKs say the same as these three.
const MAX_PLACE_CHARS: usize = crate::limits::MEETING_PLACE_CHARS;
const MAX_LINK_CHARS: usize = crate::limits::MEETING_LINK_CHARS;
const MAX_DESCRIPTION_CHARS: usize = crate::limits::MEETING_DESCRIPTION_CHARS;

/// An instant as it was sent, in RFC 3339 with any offset.
#[derive(Clone, Copy, Deserialize)]
#[serde(transparent)]
pub(super) struct Instant(#[serde(with = "time::serde::rfc3339")] OffsetDateTime);

impl Instant {
    /// The instant as it is stored and compared: in UTC, to the microsecond
    /// Postgres keeps.
    pub(super) fn of(self, field: &str) -> Result<OffsetDateTime, ApiError> {
        self.0
            .checked_to_offset(UtcOffset::UTC)
            .filter(|utc| (1..=9999).contains(&utc.year()))
            .and_then(|utc| utc.replace_nanosecond(utc.microsecond() * 1_000).ok())
            .ok_or_else(|| ApiError::Validation(format!("{field} must be in the years 1 to 9999")))
    }
}

/// An optional text field as it is stored: trimmed, and not blank.
fn typed(raw: &str, field: &str, max_chars: usize) -> Result<String, ApiError> {
    text::typed(raw, max_chars)
        .ok_or_else(|| ApiError::Validation(format!("{field} must be 1 to {max_chars} characters")))
}

fn place(raw: &str) -> Result<String, ApiError> {
    typed(raw, "place", MAX_PLACE_CHARS)
}

fn description(raw: &str) -> Result<String, ApiError> {
    typed(raw, "description", MAX_DESCRIPTION_CHARS)
}

/// An absolute `http` or `https` URL, stored as typed.
fn link(raw: &str) -> Result<String, ApiError> {
    let link = typed(raw, "link", MAX_LINK_CHARS)?;
    // `Url::parse` forgives what a link must not have: inner blanks, and a
    // missing `//`.
    let lower = link.to_ascii_lowercase();
    let ok = (lower.starts_with("http://") || lower.starts_with("https://"))
        && !link.chars().any(|c| c.is_whitespace() || c.is_control())
        && url::Url::parse(&link).is_ok_and(|u| u.host_str().is_some());
    if !ok {
        return Err(ApiError::Validation(
            "link must be an http or https URL".into(),
        ));
    }
    Ok(link)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewMeeting {
    /// The Book club it is for, which you organise.
    pub(super) club_id: Uuid,
    /// Past instants are accepted.
    #[schema(value_type = String, format = DateTime)]
    starts_at: Instant,
    /// After the start.
    #[schema(value_type = Option<String>, format = DateTime)]
    ends_at: Option<Instant>,
    /// Up to 200 characters.
    place: Option<String>,
    /// An `http` or `https` URL of up to 2000 characters.
    link: Option<String>,
    /// Up to 2000 characters.
    description: Option<String>,
    /// The books it discusses, in order: at most 10, a repeated one kept in its
    /// first place.
    pub(super) references: Option<Vec<MeetingReferenceInput>>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct MeetingChanges {
    #[serde(default)]
    #[schema(value_type = Option<String>, format = DateTime, nullable = false)]
    starts_at: Patch<Instant>,
    /// After the start; `null` clears it.
    #[serde(default)]
    #[schema(value_type = Option<String>, format = DateTime)]
    ends_at: Patch<Instant>,
    /// Up to 200 characters; `null` clears it.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    place: Patch<String>,
    /// An `http` or `https` URL of up to 2000 characters; `null` clears it.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    link: Patch<String>,
    /// Up to 2000 characters; `null` clears it.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    description: Patch<String>,
    /// Replaces the whole list, in order: at most 10, a repeated one kept in
    /// its first place. Absent keeps the list; `null` or `[]` clears it.
    #[serde(default)]
    #[schema(value_type = Option<Vec<MeetingReferenceInput>>)]
    pub(super) references: Patch<Vec<MeetingReferenceInput>>,
}

/// The fields of a Meeting that an Admin sets, each as it is stored.
pub(super) struct Details {
    pub(super) starts_at: OffsetDateTime,
    pub(super) ends_at: Option<OffsetDateTime>,
    pub(super) place: Option<String>,
    pub(super) link: Option<String>,
    pub(super) description: Option<String>,
}

impl Details {
    /// The rule between two fields, checked on what would be stored.
    fn ordered(self) -> Result<Self, ApiError> {
        if self.ends_at.is_some_and(|end| end <= self.starts_at) {
            return Err(ApiError::Validation(
                "ends_at must be after starts_at".into(),
            ));
        }
        Ok(self)
    }
}

impl NewMeeting {
    pub(super) fn checked(self) -> Result<Details, ApiError> {
        Details {
            starts_at: self.starts_at.of("starts_at")?,
            ends_at: self.ends_at.map(|at| at.of("ends_at")).transpose()?,
            place: self.place.as_deref().map(place).transpose()?,
            link: self.link.as_deref().map(link).transpose()?,
            description: self.description.as_deref().map(description).transpose()?,
        }
        .ordered()
    }
}

/// A field of an update, held to the rule of the field.
fn patched<R, T>(
    patch: Patch<R>,
    current: Option<T>,
    check: impl Fn(R) -> Result<T, ApiError>,
) -> Result<Option<T>, ApiError> {
    match patch {
        Patch::Keep => Ok(current),
        Patch::Clear => Ok(None),
        Patch::Set(raw) => check(raw).map(Some),
    }
}

impl MeetingChanges {
    /// What the Meeting holds once these changes are made to `current`.
    pub(super) fn applied_to(self, current: &Details) -> Result<Details, ApiError> {
        let starts_at = match self.starts_at.required("starts_at")? {
            Some(at) => at.of("starts_at")?,
            None => current.starts_at,
        };
        Details {
            starts_at,
            ends_at: patched(self.ends_at, current.ends_at, |at| at.of("ends_at"))?,
            place: patched(self.place, current.place.clone(), |s| place(&s))?,
            link: patched(self.link, current.link.clone(), |s| link(&s))?,
            description: patched(self.description, current.description.clone(), |s| {
                description(&s)
            })?,
        }
        .ordered()
    }
}
