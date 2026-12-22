//! The fewest moves that turn one order into another.

/// Marks the items that can stay where they are.
///
/// `previous` gives, for each item in its new position, the position it had
/// before, or `None` if it is new. The items that stay are a longest
/// increasing run of old positions, so every other order would move at least
/// as many. O(n log n), and O(n) when nothing moved.
pub(crate) fn staying(previous: &[Option<usize>]) -> Vec<bool> {
    // `tails[n]`: where the best run of length `n + 1` ends, best meaning
    // lowest old position. `links`: what each item follows in its run.
    let mut tails: Vec<(usize, usize)> = Vec::new();
    let mut links = vec![None; previous.len()];
    for (index, old) in previous.iter().enumerate() {
        let Some(old) = *old else { continue };
        let length = match tails.last() {
            Some(&(tail, _)) if tail < old => tails.len(),
            _ => tails.partition_point(|&(tail, _)| tail < old),
        };
        links[index] = length.checked_sub(1).map(|shorter| tails[shorter].1);
        match tails.get_mut(length) {
            Some(tail) => *tail = (old, index),
            None => tails.push((old, index)),
        }
    }

    let mut stays = vec![false; previous.len()];
    let mut next = tails.last().map(|&(_, index)| index);
    while let Some(index) = next {
        stays[index] = true;
        next = links[index];
    }
    stays
}

#[cfg(test)]
mod tests {
    use super::staying;

    fn moves(previous: &[Option<usize>]) -> usize {
        staying(previous).iter().filter(|stays| !**stays).count()
    }

    #[test]
    fn only_what_must_move_moves() {
        assert_eq!(moves(&[]), 0);
        assert_eq!(moves(&[Some(0), Some(1), Some(2)]), 0);
        // Survivors of a removal keep their order.
        assert_eq!(moves(&[Some(1), Some(5), Some(9)]), 0);
        // First to last.
        assert_eq!(moves(&[Some(1), Some(2), Some(3), Some(0)]), 1);
        // Last to first.
        assert_eq!(moves(&[Some(3), Some(0), Some(1), Some(2)]), 1);
        // Reversed: one can stay.
        assert_eq!(moves(&[Some(3), Some(2), Some(1), Some(0)]), 3);
        // The new one is placed, the others are not.
        assert_eq!(moves(&[Some(0), None, Some(1)]), 1);
    }
}
