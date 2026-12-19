//! The order of the listed Accounts: where a row moves to, from a drag or the context menu.

/// `order` with the row at `from` moved to `to`, or `None` when nothing would change: either
/// index is out of range, or they are the same. A `to` past the end moves the row last.
pub(crate) fn moved<T>(mut order: Vec<T>, from: usize, to: usize) -> Option<Vec<T>> {
    let last = order.len().checked_sub(1)?;
    let to = to.min(last);
    if from > last || from == to {
        return None;
    }
    let item = order.remove(from);
    order.insert(to, item);
    Some(order)
}

#[cfg(test)]
mod tests {
    use super::moved;

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn dropping_on_a_slot_takes_its_place() {
        let order = ids(&["a", "b", "c", "d"]);
        assert_eq!(moved(order.clone(), 0, 2), Some(ids(&["b", "c", "a", "d"])));
        assert_eq!(moved(order.clone(), 3, 1), Some(ids(&["a", "d", "b", "c"])));
        assert_eq!(moved(order, 1, 9), Some(ids(&["a", "c", "d", "b"])));
    }

    #[test]
    fn moving_a_row_where_it_is_or_from_nowhere_changes_nothing() {
        let order = ids(&["a", "b", "c"]);
        assert_eq!(moved(order.clone(), 2, 2), None);
        assert_eq!(moved(order.clone(), 2, 9), None, "already last");
        assert_eq!(moved(order, 5, 0), None);
        assert_eq!(moved(Vec::<String>::new(), 0, 0), None);
    }
}
