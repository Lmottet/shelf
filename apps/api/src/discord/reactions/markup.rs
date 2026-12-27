//! Discord's `<…>` markup: a mention, a custom emoji or a time.

/// `text` with each piece of markup that `drops` accepts replaced by a space.
pub(super) fn without_tags(text: &str, drops: impl Fn(&str) -> bool) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let (before, tag) = rest.split_at(start);
        kept.push_str(before);
        if let Some(length) = tag_length(tag).filter(|_| drops(tag)) {
            kept.push(' ');
            rest = &tag[length..];
        } else {
            kept.push('<');
            rest = &tag[1..];
        }
    }
    kept.push_str(rest);
    kept
}

/// The length of the Discord markup `text` starts with: a mention of a User, a
/// role, a channel or a command, a custom emoji or a time.
fn tag_length(text: &str) -> Option<usize> {
    let end = text.find('>')?;
    let inside = &text[1..end];
    let named = ["@", "#", ":", "a:", "/"]
        .iter()
        .any(|start| inside.starts_with(start))
        && inside.ends_with(|c: char| c.is_ascii_digit());
    // A time ends with its style.
    let markup = named || inside.starts_with("t:");
    (markup && !inside.contains(['<', '\n'])).then_some(end + 1)
}
