//! What a Library command says: its language, and a list kept to one short
//! message.

/// The most lines a list shows.
pub(super) const MOST_LINES: usize = 10;

/// Discord takes 2,000 characters. Ten lines of this, a heading and the last
/// line stay under.
const LONGEST_LINE: usize = 180;

/// What the lines of a message may take, its last line aside.
const LONGEST_MESSAGE: usize = 1900;

/// What is kept of a book's name, however much is said of it.
const SHORTEST_BOOK: usize = 60;

/// Whether the caller's Discord language is French; English otherwise.
pub(super) fn french(locale: Option<&str>) -> bool {
    locale == Some("fr")
}

/// `text` as it is written, on one line: nothing in it is read as Discord's
/// formatting, starts a list or makes a link.
pub(super) fn plain(text: &str) -> String {
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    let parts = text.split(breaks).map(str::trim);
    let line: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    let line = line.join(" ");
    let marker = list_marker(&line);
    let mut escaped = String::with_capacity(line.len());
    for (at, character) in line.char_indices() {
        // Discord links an address with or without its scheme, and no escape
        // stops it: a zero-width space before each slash does.
        if character == '/' {
            escaped.push('\u{200b}');
        }
        if marker == Some(at)
            || matches!(
                character,
                '\\' | '*' | '_' | '~' | '`' | '|' | '>' | '<' | '[' | ']' | '#'
            )
        {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// Where `line` would be read as starting a list: its bullet, or the dot after
/// its number.
fn list_marker(line: &str) -> Option<usize> {
    if line.starts_with(['-', '+']) {
        return Some(0);
    }
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0 && line[digits..].starts_with('.')).then_some(digits)
}

/// `heading`, then the first lines, then how many more there are. The heading
/// and the lines are already [`plain`].
pub(super) fn list(heading: &str, lines: &[String], french: bool) -> String {
    let cut_lines = lines.iter().map(|line| cut(line, LONGEST_LINE));
    message(Some(heading), cut_lines, lines.len(), french)
}

/// A line per book and what is said of it, then how many more of `total` there
/// are. A long book is cut so that what is said of it stays. Both are already
/// [`plain`].
pub(super) fn entries(entries: &[(String, String)], total: usize, french: bool) -> String {
    let colon = if french { "\u{202f}: " } else { ": " };
    let lines = entries.iter().map(|(book, said)| {
        let room = LONGEST_LINE.saturating_sub(said.chars().count() + colon.chars().count());
        let line = format!("{}{colon}{said}", cut(book, room.max(SHORTEST_BOOK)));
        cut(&line, LONGEST_MESSAGE)
    });
    message(None, lines, total, french)
}

/// The most lines that fit, of `total`, and how many are left out.
fn message(
    heading: Option<&str>,
    lines: impl Iterator<Item = String>,
    total: usize,
    french: bool,
) -> String {
    let mut said: Vec<String> = heading.map(str::to_owned).into_iter().collect();
    let mut length: usize = said.iter().map(|line| line.chars().count() + 1).sum();
    let mut shown = 0;
    for line in lines.take(MOST_LINES) {
        length += line.chars().count() + 1;
        if shown > 0 && length > LONGEST_MESSAGE {
            break;
        }
        said.push(line);
        shown += 1;
    }
    let more = total - shown;
    if more > 0 {
        said.push(if french {
            format!("et {more} de plus, à voir sur le web")
        } else {
            format!("and {more} more, see the web app")
        });
    }
    said.join("\n")
}

fn cut(line: &str, longest: usize) -> String {
    if line.chars().count() <= longest {
        return line.to_owned();
    }
    let kept: String = line.chars().take(longest - 1).collect();
    // An odd number of backslashes would escape the ellipsis.
    let backslashes = kept.chars().rev().take_while(|&c| c == '\\').count();
    let end = kept.len() - backslashes % 2;
    format!("{}…", &kept[..end])
}
