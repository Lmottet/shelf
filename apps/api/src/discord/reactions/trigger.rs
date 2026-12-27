//! A message holding a Trigger's keyword gets that Trigger's reply.

use super::{Action, Heard, pick::pick, repeater::tag_length};
use crate::discord::content::fold;

/// Its own draw among those made about one message.
const STREAM: u64 = 1;

/// One of the matching Triggers of the Guild, each as likely.
pub(super) fn trigger(heard: &Heard) -> Option<Action> {
    let text = plain(&without_custom_emojis(&heard.text));
    let matching: Vec<_> = heard
        .content
        .triggers
        .iter()
        .filter(|trigger| trigger.shown.in_guild(heard.guild.get()))
        .filter(|trigger| trigger.keywords.iter().any(|k| holds(&text, &plain(k))))
        .collect();
    pick(&matching, heard.message, STREAM).map(|trigger| Action::Reply(trigger.reply.clone()))
}

/// `text` with each custom emoji replaced by a space: its name is not a word of
/// the message.
fn without_custom_emojis(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let (before, tag) = rest.split_at(start);
        kept.push_str(before);
        let emoji = tag.starts_with("<:") || tag.starts_with("<a:");
        if let Some(length) = tag_length(tag).filter(|_| emoji) {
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

/// As keywords are compared: no case, no accents, one kind of apostrophe and
/// one space between words.
fn plain(text: &str) -> String {
    let folded = fold(text).replace('’', "'");
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `keyword` is in `text` as whole words.
fn holds(text: &str, keyword: &str) -> bool {
    // One letter left once accents are gone would match far too much.
    if keyword.chars().nth(1).is_none() {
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
    use super::{holds, plain};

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
