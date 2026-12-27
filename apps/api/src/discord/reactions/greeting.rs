//! A greeting at the start of a message is echoed back.

use super::{Action, Heard};

/// A letter and how many times in a row it may be written, at least and at most.
type Letter = (char, usize, usize);

/// Each letter of these may be written 1 to 5 times.
const WORDS: [&str; 9] = [
    "salut", "coucou", "bonjour", "bijour", "bonsoir", "bonswar", "bonsoer", "hey", "plop",
];
const HELLO: [Letter; 4] = [('h', 1, 5), ('e', 1, 5), ('l', 2, 5), ('o', 1, 5)];
const YO: [Letter; 2] = [('y', 1, 1), ('o', 1, 10)];

pub(super) fn greeting(heard: &Heard) -> Option<Action> {
    echo(&heard.text).map(Action::Reply)
}

/// The reply to a message whose first word is a greeting.
fn echo(text: &str) -> Option<String> {
    let word = text.split_whitespace().next()?.to_lowercase();
    let greets = WORDS
        .iter()
        .any(|known| spells(&word, known.chars().map(|letter| (letter, 1, 5))))
        || spells(&word, HELLO)
        || spells(&word, YO);
    if !greets {
        return None;
    }
    let mut letters = word.chars();
    let first = letters.next()?.to_uppercase();
    Some(format!("{first}{} !", letters.as_str()))
}

/// Whether `word` is these letters, each repeated as allowed. No letter follows
/// itself in a pattern.
fn spells(word: &str, pattern: impl IntoIterator<Item = Letter>) -> bool {
    let mut rest = word.chars().peekable();
    for (letter, least, most) in pattern {
        let mut times = 0;
        while rest.next_if_eq(&letter).is_some() {
            times += 1;
        }
        if times < least || times > most {
            return false;
        }
    }
    rest.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::echo;

    #[test]
    fn greetings_are_echoed_as_written() {
        for (message, reply) in [
            ("salut", "Salut !"),
            ("SALUUUUUT les amis", "Saluuuuut !"),
            ("  Coucou\ntoi", "Coucou !"),
            ("bonjour", "Bonjour !"),
            ("bijour", "Bijour !"),
            ("bonsoir", "Bonsoir !"),
            ("bonswar", "Bonswar !"),
            ("bonsoer", "Bonsoer !"),
            ("heyyyyy", "Heyyyyy !"),
            ("plop", "Plop !"),
            ("hello", "Hello !"),
            ("hhelllllo", "Hhelllllo !"),
            ("yo", "Yo !"),
            ("yoooooooooo", "Yoooooooooo !"),
        ] {
            assert_eq!(echo(message).as_deref(), Some(reply), "{message}");
        }
    }

    #[test]
    fn anything_else_is_not_a_greeting() {
        for message in [
            "",
            "   ",
            "salut!",
            "salutations",
            "salu",
            "saluuuuuut",
            "heeelo",
            "helllllllo",
            "y",
            "yyo",
            "yooooooooooo",
            "ça va, salut",
            "sàlut",
        ] {
            assert_eq!(echo(message), None, "{message}");
        }
    }
}
