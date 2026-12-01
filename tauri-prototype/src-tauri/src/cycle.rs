//! Which channel should "next"/"previous" go to? Pure logic, easy to test.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Next,
    Prev,
}

/// `current` is where the user is now (or believes to be, see `intended` handling in actions).
/// If `current` isn't in the list, Next goes to the first channel and Prev to the last.
pub fn target<'a>(ids: &'a [String], current: Option<&str>, dir: Direction) -> Option<&'a str> {
    if ids.is_empty() {
        return None;
    }
    let pos = current.and_then(|c| ids.iter().position(|i| i == c));
    let idx = match (dir, pos) {
        (Direction::Next, Some(i)) => (i + 1) % ids.len(),
        (Direction::Next, None) => 0,
        (Direction::Prev, Some(i)) => (i + ids.len() - 1) % ids.len(),
        (Direction::Prev, None) => ids.len() - 1,
    };
    Some(ids[idx].as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Vec<String> {
        ["a", "b", "c"].map(String::from).to_vec()
    }

    #[test]
    fn next_and_prev_wrap_around() {
        let l = ids();
        assert_eq!(target(&l, Some("a"), Direction::Next), Some("b"));
        assert_eq!(target(&l, Some("c"), Direction::Next), Some("a"));
        assert_eq!(target(&l, Some("a"), Direction::Prev), Some("c"));
        assert_eq!(target(&l, Some("c"), Direction::Prev), Some("b"));
    }

    #[test]
    fn outside_the_list_enters_at_the_ends() {
        let l = ids();
        assert_eq!(target(&l, Some("zzz"), Direction::Next), Some("a"));
        assert_eq!(target(&l, Some("zzz"), Direction::Prev), Some("c"));
        assert_eq!(target(&l, None, Direction::Next), Some("a"));
        assert_eq!(target(&l, None, Direction::Prev), Some("c"));
    }

    #[test]
    fn single_and_empty_lists() {
        let one = vec!["only".to_string()];
        assert_eq!(target(&one, Some("only"), Direction::Next), Some("only"));
        assert_eq!(target(&[], Some("x"), Direction::Next), None);
    }
}
