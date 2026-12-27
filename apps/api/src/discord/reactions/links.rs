//! Links are invisible to Reactions.

/// `text` with each web address replaced by a space, `<…>` around it included.
pub(super) fn without_links(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = next_link(rest) {
        let (before, link) = rest.split_at(start);
        // Discord takes `<address>` for a link without a preview.
        let bracketed = before.strip_suffix('<');
        kept.push_str(bracketed.unwrap_or(before));
        kept.push(' ');
        let end = link
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(link.len());
        rest = &link[end..];
        if bracketed.is_some() {
            rest = rest.strip_prefix('>').unwrap_or(rest);
        }
    }
    kept.push_str(rest);
    kept
}

/// Where the next address starts.
fn next_link(text: &str) -> Option<usize> {
    // Only ASCII changes case, so the positions are those of `text`.
    let lower = text.to_ascii_lowercase();
    ["http://", "https://"]
        .iter()
        .filter_map(|scheme| lower.find(scheme))
        .min()
}

#[cfg(test)]
mod tests {
    use super::without_links;

    #[test]
    fn addresses_go_and_the_words_stay_apart() {
        for (text, kept) in [
            ("no link\nhere", "no link\nhere"),
            ("https://example.test/a?b=c", " "),
            ("see HTTP://example.test now", "see   now"),
            ("<https://example.test> salut", "  salut"),
            ("ah<https://example.test>oh", "ah oh"),
            ("é http://a.test é https://b.test", "é   é  "),
        ] {
            assert_eq!(without_links(text), kept, "{text}");
        }
    }
}
