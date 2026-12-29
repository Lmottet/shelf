//! The excerpt of a Post that has none: the start of its body as plain text.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// The longest a derived excerpt is, its ellipsis included.
const MAX_CHARS: usize = 200;

/// The Markdown a body is written in, beyond `CommonMark`.
pub(super) const OPTIONS: Options = Options::ENABLE_TABLES.union(Options::ENABLE_STRIKETHROUGH);

/// The body without its Markdown, on one line, cut at a word boundary.
pub(super) fn from_body(body: &str) -> String {
    cut(&plain_text(body))
}

/// Raw HTML and images, alt text and all, are left out.
fn plain_text(body: &str) -> String {
    let mut text = String::new();
    let mut in_image = 0_u32;
    for event in Parser::new_ext(body, OPTIONS) {
        match event {
            Event::Start(Tag::Image { .. }) => in_image += 1,
            Event::End(TagEnd::Image) => in_image -= 1,
            _ if in_image > 0 => {}
            Event::Text(t) | Event::Code(t) => text.push_str(&t),
            // Breaks, blocks and table cells part words; emphasis and links do not.
            Event::SoftBreak
            | Event::HardBreak
            | Event::Rule
            | Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::CodeBlock
                | TagEnd::BlockQuote(_)
                | TagEnd::TableCell,
            )
            | Event::Start(Tag::List(_) | Tag::CodeBlock(_)) => text.push(' '),
            _ => {}
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cut(text: &str) -> String {
    if text.chars().count() <= MAX_CHARS {
        return text.to_string();
    }
    let mut kept: String = text.chars().take(MAX_CHARS - 1).collect();
    // Ending mid-word: drop the word. A single overlong one stays cut.
    if !text[kept.len()..].starts_with(' ')
        && let Some(space) = kept.rfind(' ')
    {
        kept.truncate(space);
    }
    format!("{}…", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::from_body;

    #[test]
    fn markdown_syntax_is_dropped_and_whitespace_collapsed() {
        let body = "# Titre\n\nUn **très** *bon*\nlivre, [lu](https://example.com) `deux`  fois.\n\n\
                    - a\n- b\n\n> cité\n\n| x | y |\n|---|---|\n| 1 | 2 |\n\n~~non~~ fin";
        assert_eq!(
            from_body(body),
            "Titre Un très bon livre, lu deux fois. a b cité x y 1 2 non fin"
        );
        assert_eq!(from_body("**foo**bar"), "foobar");
    }

    /// The page's renderer runs the same ones (apps/web/src/worker/markdown.test.ts).
    #[test]
    fn a_body_reads_as_the_shared_examples_say() {
        let examples: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../packages/shared/src/rule-examples.json"
        ))
        .expect("rule-examples.json parses");
        for case in examples["blogMarkdown"].as_array().expect("cases") {
            let body = case["markdown"].as_str().expect("markdown");
            assert_eq!(from_body(body), case["text"], "{body}");
        }
    }

    #[test]
    fn image_alt_text_and_html_are_skipped() {
        let body =
            "Avant ![une **carte**](https://x/y.png) après <span>ici</span>\n\n<div>caché</div>";
        assert_eq!(from_body(body), "Avant après ici");
    }

    #[test]
    fn a_long_body_is_cut_at_a_word_within_200_characters() {
        // 6 characters a word and its space: the 200th falls inside the 34th.
        let body = "ééééé ".repeat(50);
        let excerpt = from_body(&body);
        assert_eq!(excerpt, format!("{}ééééé…", "ééééé ".repeat(32)));
        assert!(excerpt.chars().count() <= 200);
    }

    #[test]
    fn a_body_of_200_characters_is_whole() {
        let body = "a".repeat(200);
        assert_eq!(from_body(&body), body);
    }

    #[test]
    fn a_word_ending_at_the_limit_is_kept() {
        let body = format!("{} suite", "a".repeat(199));
        assert_eq!(from_body(&body), format!("{}…", "a".repeat(199)));
    }

    #[test]
    fn a_single_overlong_word_is_cut() {
        assert_eq!(from_body(&"a".repeat(300)), format!("{}…", "a".repeat(199)));
    }
}
