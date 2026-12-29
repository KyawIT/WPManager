//! Playlist ordering.

/// Index of the item that follows `current`. `random` is any number; it is only used for shuffle.
/// Shuffle never repeats the current item unless it is the only one.
pub fn next_index(len: usize, current: Option<usize>, shuffle: bool, random: u64) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let Some(cur) = current.filter(|c| *c < len) else {
        return Some(if shuffle { (random % len as u64) as usize } else { 0 });
    };
    if len == 1 {
        return Some(0);
    }
    Some(if shuffle {
        (cur + 1 + (random % (len as u64 - 1)) as usize) % len
    } else {
        (cur + 1) % len
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequential_wraps() {
        assert_eq!(next_index(3, None, false, 9), Some(0));
        assert_eq!(next_index(3, Some(0), false, 9), Some(1));
        assert_eq!(next_index(3, Some(2), false, 9), Some(0));
    }

    #[test]
    fn empty_single_and_stale() {
        assert_eq!(next_index(0, Some(1), true, 5), None);
        assert_eq!(next_index(1, Some(0), true, 5), Some(0));
        assert_eq!(next_index(2, Some(7), false, 5), Some(0));
    }

    #[test]
    fn shuffle_never_repeats_current() {
        for r in 0..50 {
            for cur in 0..5 {
                let n = next_index(5, Some(cur), true, r).unwrap();
                assert!(n < 5 && n != cur);
            }
        }
    }
}
