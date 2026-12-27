//! Now and then a message gets a Random reply, whatever it says. Tried last.

use super::{
    Action, Heard,
    pick::{pick, seeded},
};

/// One message in this many gets one.
const ONE_IN: u64 = 50;
/// Their own streams among those of one message: whether it gets one, and
/// which. One stream for both would tie the choice to the draw.
const DRAW: u64 = 2;
const WHICH: u64 = 3;

fn drawn(message: u64) -> bool {
    seeded(message, DRAW).is_multiple_of(ONE_IN)
}

/// One of the Random replies of the Guild, each as likely.
pub(super) fn random_reply(heard: &Heard) -> Option<Action> {
    // A message that is only a link gets nothing, and nor does one without text.
    if heard.text.trim().is_empty() || !drawn(heard.message) {
        return None;
    }
    let shown: Vec<_> = heard
        .content
        .random_replies
        .iter()
        .filter(|reply| reply.shown.in_guild(heard.guild.get()))
        .collect();
    pick(&shown, heard.message, WHICH).map(|reply| Action::Reply(reply.reply.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_message_in_50_draws_and_each_reply_is_as_likely_then() {
        // Snowflakes a millisecond apart.
        let drawn: Vec<u64> = (0..200_000_u64)
            .map(|millisecond| (378_000_000_000 + millisecond) << 22)
            .filter(|&id| drawn(id))
            .collect();
        assert!((3700..4300).contains(&drawn.len()), "{}", drawn.len());

        let first = drawn
            .iter()
            .filter(|&&id| pick(&[0, 1], id, WHICH) == Some(&0))
            .count();
        let half = drawn.len() / 2;
        assert!(first.abs_diff(half) < 150, "{first} of {}", drawn.len());
    }
}
