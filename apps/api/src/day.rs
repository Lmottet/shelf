//! A calendar date with no time of day, and its one wire shape.

use serde::{Deserialize, Serialize};
use time::{Date, format_description::well_known::Iso8601};

/// A calendar date, `YYYY-MM-DD` on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct Day(pub(crate) Date);

impl Serialize for Day {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let text = self.0.format(&Iso8601::DATE);
        s.serialize_str(&text.map_err(serde::ser::Error::custom)?)
    }
}

impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        // Iso8601::DATE also accepts week and ordinal forms; keep one wire shape.
        let b = s.as_bytes();
        let shaped = b.len() == 10 && b[4] == b'-' && b[7] == b'-';
        let date = shaped
            .then(|| Date::parse(&s, &Iso8601::DATE).ok())
            .flatten();
        date.map(Day)
            .ok_or_else(|| serde::de::Error::custom("must be a date, YYYY-MM-DD"))
    }
}
