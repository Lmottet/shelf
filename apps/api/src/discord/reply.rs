//! What a Library command says: its language, and a list kept to one short
//! message.

/// The most lines a list shows.
const MOST_LINES: usize = 10;

/// Discord takes 2,000 characters. Ten lines of this, a heading and the last
/// line stay under.
const LONGEST_LINE: usize = 180;

/// Whether the caller's Discord language is French; English otherwise.
pub(super) fn french(locale: Option<&str>) -> bool {
    locale == Some("fr")
}

/// `text` as it is written: nothing in it is read as Discord's formatting.
pub(super) fn plain(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(
            character,
            '\\' | '*' | '_' | '~' | '`' | '|' | '>' | '<' | '[' | ']' | '#'
        ) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// `heading`, then the first lines, then how many more there are. The heading
/// and the lines are already [`plain`].
pub(super) fn list(heading: &str, lines: &[String], french: bool) -> String {
    let mut message = heading.to_owned();
    for line in lines.iter().take(MOST_LINES) {
        message.push('\n');
        message.push_str(&cut(line));
    }
    let more = lines.len().saturating_sub(MOST_LINES);
    if more > 0 {
        let last = if french {
            format!("et {more} de plus, à voir sur le web")
        } else {
            format!("and {more} more, see the web app")
        };
        message.push('\n');
        message.push_str(&last);
    }
    message
}

fn cut(line: &str) -> String {
    if line.chars().count() <= LONGEST_LINE {
        return line.to_owned();
    }
    let kept: String = line.chars().take(LONGEST_LINE - 1).collect();
    // An odd number of backslashes would escape the ellipsis.
    let backslashes = kept.chars().rev().take_while(|&c| c == '\\').count();
    let end = kept.len() - backslashes % 2;
    format!("{}…", &kept[..end])
}
