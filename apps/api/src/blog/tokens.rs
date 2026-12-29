//! The image tokens of a stored body. A body never holds where an image is
//! served from, which changes with the image domain: a Markdown image, or a link
//! to one of the images, is stored with a token naming its object, and read
//! back with a URL. Pure text work;
//! [`super::images`] says which images a Post has.

use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Parser, Tag, TagEnd};
use uuid::Uuid;

use super::excerpt;

/// The content types taken, each with the extension of its object's name.
pub(super) const TYPES: [(&str, &str); 3] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/webp", "webp"),
];
/// How an image of the Post is written in its stored body, before the name of
/// its object.
pub(super) const TOKEN: &str = "shelf-image:";

/// `folder` is the URL the Post's images are directly under.
pub(super) fn urls_to_tokens(body: &str, folder: &str, names: &[String]) -> String {
    let name_of = |url: &str| {
        let name = url.strip_prefix(folder)?;
        names.iter().find(|n| *n == name)
    };
    let parser = Parser::new_ext(body, excerpt::OPTIONS);
    // Where each URL to replace is written.
    let mut found: Vec<(Range<usize>, String)> = Vec::new();
    let mut find = |within: Range<usize>, url: &str| {
        if let Some(name) = name_of(url)
            && let Some(at) = body[within.clone()].find(url)
        {
            let start = within.start + at;
            found.push((start..start + url.len(), format!("{TOKEN}{name}")));
        }
    };
    // The images and links open at this point.
    let mut open: Vec<OpenTarget> = Vec::new();
    let mut events = parser.into_offset_iter();
    while let Some((event, range)) = events.next() {
        match event {
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                id,
                ..
            }) => open.push(OpenTarget {
                alt_end: range.start + "![".len(),
                url: dest_url.into_string(),
                link_type,
                label: id.into_string(),
            }),
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                id,
                ..
            }) => open.push(OpenTarget {
                alt_end: range.start + "[".len(),
                url: dest_url.into_string(),
                link_type,
                label: id.into_string(),
            }),
            Event::End(TagEnd::Image | TagEnd::Link) => {
                let Some(OpenTarget {
                    alt_end,
                    url,
                    link_type,
                    label,
                }) = open.pop()
                else {
                    continue;
                };
                // What is inside another's text is part of that text.
                if let Some(outer) = open.last_mut() {
                    outer.alt_end = outer.alt_end.max(range.end);
                }
                if link_type == LinkType::Inline {
                    find(alt_end..range.end, &url);
                } else if let Some(definition) = events.reference_definitions().get(&label) {
                    let span = definition.span.clone();
                    // Past the label, which may hold anything.
                    if let Some(colon) = body[span.clone()].find("]:") {
                        find(span.start + colon..span.end, &url);
                    }
                }
            }
            _ => {
                if let Some(target) = open.last_mut() {
                    target.alt_end = target.alt_end.max(range.end);
                }
            }
        }
    }
    found.sort_by_key(|(at, _)| at.start);
    // One definition may serve several images.
    found.dedup_by_key(|(at, _)| at.start);
    let mut stored = body.to_string();
    for (at, token) in found.into_iter().rev() {
        stored.replace_range(at, &token);
    }
    stored
}

/// An image or a link the parser is inside of.
struct OpenTarget {
    /// Where its alt text, or a link's text, ends, so far.
    alt_end: usize,
    url: String,
    link_type: LinkType,
    label: String,
}

pub(super) fn tokens_to_urls(body: &str, folder: &str) -> String {
    let mut pieces = body.split(TOKEN);
    let mut shown = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        shown.push_str(if starts_with_name(piece) {
            folder
        } else {
            TOKEN
        });
        shown.push_str(piece);
    }
    shown
}

/// Whether `text` starts as `<image id>.<ext>`.
fn starts_with_name(text: &str) -> bool {
    let id = text.get(..36).is_some_and(|id| Uuid::try_parse(id).is_ok());
    id && TYPES.iter().any(|(_, extension)| {
        text[36..]
            .strip_prefix('.')
            .is_some_and(|rest| rest.starts_with(extension))
    })
}

#[cfg(test)]
mod tests {
    use super::{tokens_to_urls, urls_to_tokens};

    const FOLDER: &str = "https://img.example.test/blog/p/";
    const ONE: &str = "01890a5d-ac96-774b-bcce-b302099a8057.png";
    const TWO: &str = "01890a5d-ac96-774b-bcce-b302099a8058.webp";

    fn to_tokens(body: &str) -> String {
        urls_to_tokens(body, FOLDER, &[ONE.to_string(), TWO.to_string()])
    }

    #[test]
    fn markdown_images_and_links_to_them_become_tokens_and_back() {
        let url = format!("{FOLDER}{ONE}");
        let other = format!("{FOLDER}{TWO}");
        for (typed, stored) in [
            (
                format!("é ![a]({url}) b"),
                format!("é ![a](shelf-image:{ONE}) b"),
            ),
            (
                format!("![]( <{url}> \"{url}\")"),
                format!("![]( <shelf-image:{ONE}> \"{url}\")"),
            ),
            (
                format!("![{url}]({url})![y]({other})"),
                format!("![{url}](shelf-image:{ONE})![y](shelf-image:{TWO})"),
            ),
            (
                format!("[![a]({url})]({other})"),
                format!("[![a](shelf-image:{ONE})](shelf-image:{TWO})"),
            ),
            (
                format!("[en **grand**]({url} \"t\") [r][r]\n\n[r]: {other}\n"),
                format!(
                    "[en **grand**](shelf-image:{ONE} \"t\") [r][r]\n\n[r]: shelf-image:{TWO}\n"
                ),
            ),
            (
                format!("![x ![b]({other})]({url})"),
                format!("![x ![b](shelf-image:{TWO})](shelf-image:{ONE})"),
            ),
            (
                format!("![a][r] ![b][r]\n\n[r]: {url}\n"),
                format!("![a][r] ![b][r]\n\n[r]: shelf-image:{ONE}\n"),
            ),
        ] {
            assert_eq!(to_tokens(&typed), stored, "{typed}");
            assert_eq!(tokens_to_urls(&stored, FOLDER), typed, "{stored}");
        }
    }

    #[test]
    fn anything_else_stays_as_typed() {
        for typed in [
            format!("{FOLDER}{ONE} et <{FOLDER}{ONE}>"),
            format!("`![a]({FOLDER}{ONE})`"),
            format!("![a]({FOLDER}{ONE}?w=1)"),
            format!("![a](https://img.example.test/blog/q/{ONE})"),
            format!("![a]({FOLDER}unconfirmed.png)"),
        ] {
            assert_eq!(to_tokens(&typed), typed);
        }
        for stored in ["shelf-image:", "shelf-image:x.png", "le mot shelf-image: é"] {
            assert_eq!(tokens_to_urls(stored, FOLDER), stored);
        }
    }
}
