//! Choices seeded by a message id: the same message always gets the same one,
//! from either bot during a deploy.

/// `SplitMix64`'s step: fixed here, so that it never changes under a new
/// compiler or library.
const fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A number made from a message id, spread over all of `u64`. A message id is a
/// time, so its own low digits are nearly always the same. Each `stream` gives
/// an independent number: one per choice made about a message.
pub(super) const fn seeded(message: u64, stream: u64) -> u64 {
    mix(mix(message) ^ stream)
}

/// One of `choices` for this message; `None` when there is none.
pub(super) fn pick<T>(choices: &[T], message: u64, stream: u64) -> Option<&T> {
    let index = seeded(message, stream).checked_rem(choices.len() as u64)?;
    choices.get(usize::try_from(index).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mixer_is_splitmix64() {
        // The first outputs of the reference implementation.
        assert_eq!(mix(0), 0xE220_A839_7B1D_CDAF);
        assert_eq!(mix(0x9E37_79B9_7F4A_7C15), 0x6E78_9E6A_A1B9_65F4);
    }

    #[test]
    fn ids_alike_in_their_low_bits_spread_over_the_choices() {
        let choices = [0, 1, 2, 3];
        let mut picked = [0_u32; 4];
        for millisecond in 0..4_000_u64 {
            // A snowflake: the time above 22 bits that are mostly zero.
            let id = (378_000_000_000 + millisecond) << 22;
            picked[*pick(&choices, id, 1).unwrap()] += 1;
        }
        assert!(
            picked.iter().all(|&n| (850..1150).contains(&n)),
            "{picked:?}"
        );
        assert_eq!(pick::<u8>(&[], 1, 1), None);
    }
}
