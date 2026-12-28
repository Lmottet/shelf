//! A message holding a Trigger's keyword gets that Trigger's reply.

use super::{Action, Heard, links::without_links, markup::without_tags, pick::pick};
use crate::discord::content::fold;

/// Its own draw among those made about one message.
const STREAM: u64 = 1;

/// One of the matching Triggers of the Guild, each as likely.
pub(super) fn trigger(heard: &Heard) -> Option<Action> {
    let text = plain(&words(&heard.text));
    let matching: Vec<_> = heard
        .content
        .triggers
        .iter()
        .filter(|trigger| trigger.shown.in_guild(heard.guild.get()))
        .filter(|trigger| trigger.keywords.iter().any(|k| holds(&text, &plain(k))))
        .collect();
    pick(&matching, heard.message, STREAM).map(|trigger| Action::Reply(trigger.reply.clone()))
}

/// The words of a message, its links already gone: the name of a custom emoji
/// is not one of them.
fn words(text: &str) -> String {
    without_tags(text, |tag| tag.starts_with("<:") || tag.starts_with("<a:"))
}

/// Whether some message could hold this keyword: nothing of it is what a
/// message loses before it is read, and enough of it is left to compare.
pub(crate) fn can_match(keyword: &str) -> bool {
    let compared = plain(keyword);
    plain(&words(&without_links(keyword))) == compared && is_long_enough(&compared)
}

/// One letter left once accents are gone would match far too much.
fn is_long_enough(keyword: &str) -> bool {
    keyword.chars().nth(1).is_some()
}

/// As keywords are compared: no case, no accents, one kind of apostrophe and
/// one space between words.
fn plain(text: &str) -> String {
    let folded = fold(text).replace('’', "'");
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `keyword` is in `text` as whole words.
fn holds(text: &str, keyword: &str) -> bool {
    if !is_long_enough(keyword) {
        return false;
    }
    let mut from = 0;
    while let Some(found) = text[from..].find(keyword) {
        let start = from + found;
        let before = text[..start].chars().next_back();
        let after = text[start + keyword.len()..].chars().next();
        if ![before, after]
            .iter()
            .flatten()
            .any(|c| c.is_alphanumeric())
        {
            return true;
        }
        // The next place may overlap this one.
        from = start + text[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{can_match, holds, plain};

    #[test]
    fn a_keyword_a_message_loses_can_never_match() {
        for keyword in ["chat", "été", ":)", "pain au chocolat", "<@123>"] {
            assert!(can_match(keyword), "{keyword}");
        }
        for keyword in [
            "https://example.test",
            "see http://a.test",
            "<:cat:123>",
            "e\u{301}",
        ] {
            assert!(!can_match(keyword), "{keyword}");
        }
    }

    #[test]
    fn a_keyword_is_whole_words_ignoring_case_and_accents() {
        for (keyword, text) in [
            ("été", "ETE comme hiver"),
            ("ete", "cet été."),
            ("chat", "des chats, un chat !"),
            ("pain au chocolat", "un PAIN  au\nchocolat"),
            ("aujourd'hui", "Aujourd’hui ?"),
            ("ah ah", "bah ah ah"),
            (":)", "bien :)"),
        ] {
            assert!(holds(&plain(text), &plain(keyword)), "{keyword} in {text}");
        }
        for (keyword, text) in [
            ("chat", "des chats"),
            ("chat", "achat"),
            ("pain au chocolat", "pain, au chocolat"),
            ("ete", "été2"),
            ("é", "e"),
        ] {
            assert!(!holds(&plain(text), &plain(keyword)), "{keyword} in {text}");
        }
    }
}
