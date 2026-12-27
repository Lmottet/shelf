//! The "di" word game: "di" sounds like the French "dis" (say), so the bot
//! says what follows it.

use unicode_normalization::UnicodeNormalization;

use super::{Action, Heard};

/// After these words the whole phrase is said.
const SAY_THE_PHRASE: [&str; 4] = ["dis", "dit", "dites", "dire"];
/// The other words ending in a silent letter that belongs to the sound: the
/// next word is said.
const SILENT_ENDINGS: [&str; 2] = ["dits", "dix"];
/// A longer phrase is cut to its first word.
const PHRASE_WORDS: usize = 12;
/// What Discord takes in one message.
const POST_CHARS: usize = 2000;

pub(super) fn repeater(heard: &Heard) -> Option<Action> {
    say(&heard.text).map(Action::Reply)
}

/// The reply to the first "di" of a message that leaves something to say.
fn say(text: &str) -> Option<String> {
    phrases(text).iter().find_map(|phrase| {
        phrase
            .iter()
            .enumerate()
            .find_map(|(position, word)| after_word(word, &phrase[position + 1..]))
    })
}

/// The reply to the first usable "di" of `word`, which `rest_of_phrase` follows.
fn after_word(word: &str, rest_of_phrase: &[String]) -> Option<String> {
    let letters: Vec<char> = word.chars().collect();
    (0..letters.len())
        .filter(|&at| sounds_di(&letters, at))
        .find_map(|at| {
            let lower = word.to_lowercase();
            if SAY_THE_PHRASE.contains(&lower.as_str()) {
                return reply(phrase_said(rest_of_phrase));
            }
            if SILENT_ENDINGS.contains(&lower.as_str()) {
                return reply(rest_of_phrase.first()?.clone());
            }
            let end = silent_end(&letters, at + 2);
            if end == letters.len() {
                // Not past punctuation, where nothing follows the word.
                return reply(rest_of_phrase.first()?.clone());
            }
            let rest: String = letters[end..].iter().collect();
            reply(
                rest.trim_start_matches(|c: char| !c.is_alphanumeric())
                    .to_owned(),
            )
        })
}

fn phrase_said(words: &[String]) -> String {
    let said = if words.len() > PHRASE_WORDS {
        &words[..1]
    } else {
        words
    };
    said.join(" ")
}

/// What is posted for these words, if they are worth saying.
fn reply(words: String) -> Option<String> {
    if words.chars().filter(|c| c.is_alphabetic()).nth(1).is_none() {
        return None;
    }
    let reply = format!("{} !", words.to_uppercase());
    (reply.chars().count() <= POST_CHARS).then_some(reply)
}

/// Whether the letters at `at` are read "di": `di`, `dî` or `dy`, unless the
/// vowel is a nasal one, as in "dinde".
fn sounds_di(letters: &[char], at: usize) -> bool {
    let lower = |offset: usize| {
        letters
            .get(at + offset)
            .and_then(|c| c.to_lowercase().next())
    };
    let vowel = lower(1);
    if lower(0) != Some('d') || !matches!(vowel, Some('i' | 'î' | 'y')) {
        return false;
    }
    // A circumflex keeps the vowel as it is.
    if vowel == Some('î') {
        return true;
    }
    let after = lower(3);
    match lower(2) {
        Some('n') => after.is_some_and(|c| is_vowel(c) || matches!(c, 'n' | 'h')),
        Some('m') => !matches!(after, Some('b' | 'p')),
        _ => true,
    }
}

fn is_vowel(letter: char) -> bool {
    "aàâäeéèêëiîïoôöuùûüyÿœæ".contains(letter)
}

/// Where the sound ends, once the letters from `at` that are silent are part of
/// it: an "s" before a consonant ("radisque"), and the last letter of "dis",
/// "dit" or "dix" before a hyphen or an apostrophe.
fn silent_end(letters: &[char], at: usize) -> usize {
    let lower = |index: usize| letters.get(index).and_then(|c| c.to_lowercase().next());
    let joined = |index: usize| lower(index).is_some_and(|c| !c.is_alphanumeric());
    match lower(at) {
        Some('s' | 't' | 'x') if joined(at + 1) => at + 1,
        Some('t') if lower(at + 1) == Some('s') && joined(at + 2) => at + 2,
        Some('s') if lower(at + 1).is_some_and(|c| c.is_alphabetic() && !is_vowel(c)) => at + 1,
        _ => at,
    }
}

/// The words of a message, cut where a phrase stops. Mentions, emojis and what
/// surrounds a word are gone; apostrophes and hyphens within it stay.
fn phrases(text: &str) -> Vec<Vec<String>> {
    // Before the cut: the name of a custom emoji stands between two colons.
    let text = without_mentions_and_emojis(text);
    text.split(['.', ',', ';', ':', '!', '?', '…', '\n', '\r'])
        .map(|phrase| {
            phrase
                .split_whitespace()
                .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .collect()
}

/// `text` with each mention (`<@…>`, `<#…>`, `@everyone`) and each emoji,
/// custom ones too, replaced by a space. Letters written with their accents
/// apart are put together.
fn without_mentions_and_emojis(text: &str) -> String {
    let text: String = text.nfc().collect();
    let mut kept = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find('<') {
        let (before, tag) = rest.split_at(start);
        kept.push_str(before);
        if let Some(length) = tag_length(tag) {
            kept.push(' ');
            rest = &tag[length..];
        } else {
            kept.push('<');
            rest = &tag[1..];
        }
    }
    kept.push_str(rest);
    kept.replace("@everyone", " ")
        .replace("@here", " ")
        .replace(is_emoji, " ")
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

/// The blocks emojis are written from, with what joins and varies them.
fn is_emoji(c: char) -> bool {
    matches!(c,
        '\u{200D}' | '\u{20E3}' | '\u{FE0F}'
        | '\u{2300}'..='\u{23FF}'
        | '\u{2600}'..='\u{27BF}'
        | '\u{2B00}'..='\u{2BFF}'
        | '\u{1F000}'..='\u{1FAFF}'
        | '\u{E0020}'..='\u{E007F}')
}

#[cfg(test)]
mod tests {
    use super::say;

    fn check(cases: &[(&str, Option<&str>)]) {
        for (message, reply) in cases {
            assert_eq!(say(message).as_deref(), *reply, "{message}");
        }
    }

    #[test]
    fn the_cases_of_the_spec() {
        check(&[
            ("dimanche", Some("MANCHE !")),
            ("dinosaure", Some("NOSAURE !")),
            ("radisque", Some("QUE !")),
            ("dinde", None),
            ("un dimanche matin", Some("MANCHE !")),
            ("dis bonjour à tous", Some("BONJOUR À TOUS !")),
            ("dis qu'il fait beau", Some("QU'IL FAIT BEAU !")),
            ("jeudi matin on y va", Some("MATIN !")),
        ]);
    }

    #[test]
    fn the_sound_is_di_dy_or_dî_but_not_a_nasal() {
        check(&[
            ("DYNAMO", Some("NAMO !")),
            ("dîner", Some("NER !")),
            // The same, its accent written apart.
            ("di\u{302}ner", Some("NER !")),
            ("jardin fleuri", None),
            ("des jardins fleuris", None),
            ("dimsum", Some("MSUM !")),
            ("dimbo", None),
            ("dimpo", None),
            ("din-don", None),
            ("diamant", Some("AMANT !")),
        ]);
    }

    #[test]
    fn dis_dit_dix_and_their_silent_letters() {
        check(&[
            ("DIT oui", Some("OUI !")),
            ("dites merci", Some("MERCI !")),
            ("dire non", Some("NON !")),
            ("dits anciens", Some("ANCIENS !")),
            ("dix euros", Some("EUROS !")),
            ("dis-moi tout", Some("MOI !")),
            ("dix-sept", Some("SEPT !")),
            ("disait", Some("SAIT !")),
            ("paradis perdu", None),
            // A word only ending in the sound gives the next word alone.
            ("lundi a dit", None),
            ("lundi enfin libre", Some("ENFIN !")),
        ]);
    }

    #[test]
    fn a_phrase_stops_at_punctuation_and_line_breaks() {
        check(&[
            ("dis oui, puis non", Some("OUI !")),
            ("dis c'est peut-être vrai ?", Some("C'EST PEUT-ÊTRE VRAI !")),
            ("dis oui\nnon", Some("OUI !")),
            ("dis... rien", None),
            ("jeudi, matin", None),
            ("dis (bien) « haut » !", Some("BIEN HAUT !")),
        ]);
    }

    #[test]
    fn over_twelve_words_only_the_first_is_said() {
        check(&[
            (
                "dis un deux trois quatre cinq six sept huit neuf dix onze douze",
                // "douze" is the twelfth word.
                Some("UN DEUX TROIS QUATRE CINQ SIX SEPT HUIT NEUF DIX ONZE DOUZE !"),
            ),
            (
                "dis oui deux trois quatre cinq six sept huit neuf dix onze douze treize",
                Some("OUI !"),
            ),
        ]);
    }

    #[test]
    fn a_result_needs_two_letters_or_the_next_di_is_tried() {
        check(&[
            ("dis a", None),
            ("di2 3", None),
            ("dis a, dimanche", Some("MANCHE !")),
            ("dimanche et dinosaure", Some("MANCHE !")),
        ]);
    }

    #[test]
    fn mentions_and_emojis_are_removed_first() {
        check(&[
            (
                "dis <@200000000000000001> <@!2> <@&3> <#4> salut",
                Some("SALUT !"),
            ),
            (
                "dis <:dino:5> <a:dance:6> 🎉 👩‍👩‍👧 ❤️ salut 👍🏽",
                Some("SALUT !"),
            ),
            ("dis @everyone @here salut", Some("SALUT !")),
            ("<3 dimanche", Some("MANCHE !")),
            ("<:dimanche:8> <@9>", None),
        ]);
    }

    #[test]
    fn a_reply_too_long_to_post_is_not_one() {
        let long = format!("di{}", "a".repeat(1999));
        check(&[(&long, None)]);
    }
}
