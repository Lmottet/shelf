//! Chapters read and minutes listened: each Reading's progress in the unit its
//! Progress entries are in, counted as pages are (the furthest point, and the
//! rest on a finish), but with no page count involved. A finish credits the unit
//! of the Edition's current Format only, since an Edition can have Lengths it
//! isn't read by.

use time::Date;

use super::{Period, pages::past_furthest};
use crate::{
    editions::Format,
    progress::ProgressUnit,
    readings::history::{History, Reading},
};

/// Ebook chapters read in `period`.
pub(super) fn chapters_read(history: &History, period: Period) -> i64 {
    total(history, period, chapters)
}

/// Minutes of audiobook, at 1x speed, listened to in `period`.
pub(super) fn minutes_listened(history: &History, period: Period) -> i64 {
    total(history, period, minutes)
}

/// A position reached and its day, `None` for a finish on an unknown date.
type Point = (Option<Date>, i64);

fn total(history: &History, period: Period, points: fn(&Reading) -> Vec<Point>) -> i64 {
    history
        .readings
        .iter()
        .flat_map(|reading| past_furthest(points(reading)))
        .filter(|(on, _)| period.holds_ended(*on))
        .map(|(_, amount)| amount)
        .sum()
}

/// The point a finish reaches, `all` of the book, if `reading` is finished.
fn finish(reading: &Reading, all: i64) -> Option<Point> {
    reading
        .finished()
        .map(|on| (Some(on), all))
        .or_else(|| reading.finished_on_unknown_date().then_some((None, all)))
}

/// How many chapters are behind after each entry, then all of them on a finish.
/// Without a chapter count, only the entries are proof.
fn chapters(reading: &Reading) -> Vec<Point> {
    let count = reading.length.chapter_count.map(i64::from);
    let mut points: Vec<Point> = reading
        .entries
        .iter()
        .filter(|entry| entry.unit == ProgressUnit::Chapter)
        .map(|entry| {
            // The chapter being read is not behind yet.
            let behind = i64::from(entry.position) - 1;
            let behind = count.map_or(behind, |count| behind.min(count));
            (Some(entry.on), behind)
        })
        .collect();
    if reading.format == Format::Ebook {
        points.extend(count.and_then(|count| finish(reading, count)));
    }
    points
}

/// Minutes listened after each entry, then all of them on a finish. Without a
/// duration they are counted from the first entry's time remaining, which a
/// finish brings to zero.
fn minutes(reading: &Reading) -> Vec<Point> {
    let mut remaining = reading
        .entries
        .iter()
        .filter(|entry| entry.unit == ProgressUnit::RemainingMinutes)
        .map(|entry| (entry.on, i64::from(entry.position)))
        .peekable();
    let duration = reading.length.duration_minutes.map(i64::from);
    let Some(start) = duration.or_else(|| remaining.peek().map(|&(_, left)| left)) else {
        return Vec::new();
    };
    let mut points: Vec<Point> = remaining
        .map(|(on, left)| (Some(on), start - left.min(start)))
        .collect();
    if reading.format == Format::Audio {
        points.extend(finish(reading, start));
    }
    points
}
