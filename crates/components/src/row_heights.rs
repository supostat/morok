use std::collections::HashMap;
use std::hash::Hash;

/// The heights of the rows of a list whose rows differ in height: the height layout gave each
/// key that was measured, and for a key never measured the mean of the measured heights, or the
/// estimate the list was given while none is.
///
/// How far down a row begins is a sum of the heights before it. Two Fenwick trees over the rows
/// in their order hold the measured heights and the number of measured rows of their ranges, so
/// the sum takes O(log n), a new height O(log n), and a new mean nothing at all.
#[derive(Debug)]
pub(crate) struct RowHeights<Key> {
    estimated_height: f32,
    /// Where each key stands among the rows.
    positions: HashMap<Key, usize>,
    measured: HashMap<Key, f32>,
    measured_total: f64,
    /// Node `i`, counted from 1, sums the measured heights of the rows that end at `i` and are
    /// as many as the lowest set bit of `i`.
    measured_sums: Vec<f64>,
    /// The same ranges as `measured_sums`, counting the rows of each that were measured.
    measured_counts: Vec<usize>,
}

impl<Key: Clone + Eq + Hash> RowHeights<Key> {
    /// The heights of no rows, each row counted `estimated_height` high until one is measured.
    pub(crate) fn new(estimated_height: f32) -> Self {
        Self {
            estimated_height,
            positions: HashMap::new(),
            measured: HashMap::new(),
            measured_total: 0.0,
            measured_sums: vec![0.0],
            measured_counts: vec![0],
        }
    }

    /// Takes the keys of the rows in their new order: a key that stays keeps its height, and a
    /// key that went is forgotten.
    ///
    /// # Panics
    ///
    /// When two rows have the same key.
    pub(crate) fn set_keys(&mut self, keys: impl Iterator<Item = Key>) {
        self.positions.clear();
        for (position, key) in keys.enumerate() {
            assert!(
                self.positions.insert(key, position).is_none(),
                "every row of a list has a key of its own"
            );
        }
        let positions = &self.positions;
        self.measured.retain(|key, _| positions.contains_key(key));
        self.measured_total = self.measured.values().copied().map(f64::from).sum();
        self.rebuild_trees();
    }

    /// How many rows there are.
    pub(crate) fn len(&self) -> usize {
        self.positions.len()
    }

    /// Where the row of the key stands among the rows.
    pub(crate) fn position_of(&self, key: &Key) -> Option<usize> {
        self.positions.get(key).copied()
    }

    /// Takes the height layout gave the row of the key. A key that is not among the rows is
    /// left out.
    pub(crate) fn measure(&mut self, key: &Key, height: f32) {
        let Some(position) = self.position_of(key) else {
            return;
        };
        if self
            .measured
            .get(key)
            .is_some_and(|before| before.to_bits() == height.to_bits())
        {
            return;
        }
        let (change, newly_measured) = match self.measured.insert(key.clone(), height) {
            Some(before) => (f64::from(height) - f64::from(before), 0),
            None => (f64::from(height), 1),
        };
        self.measured_total += change;
        let mut node = position + 1;
        while node < self.measured_sums.len() {
            self.measured_sums[node] += change;
            self.measured_counts[node] += newly_measured;
            node += lowest_bit(node);
        }
    }

    /// How high a row never measured counts.
    #[expect(clippy::cast_precision_loss, reason = "a count of rows is far below 2^53")]
    fn estimate(&self) -> f64 {
        if self.measured.is_empty() {
            f64::from(self.estimated_height)
        } else {
            self.measured_total / self.measured.len() as f64
        }
    }

    /// How far below the top of the first row the row at `position` begins; the length of all
    /// the rows at the number of rows.
    pub(crate) fn top_of(&self, position: usize) -> f64 {
        let (mut sum, mut count) = (0.0, 0);
        let mut node = position;
        while node > 0 {
            sum += self.measured_sums[node];
            count += self.measured_counts[node];
            node -= lowest_bit(node);
        }
        sum + self.unmeasured_length(position - count)
    }

    /// The length of all the rows.
    pub(crate) fn total(&self) -> f64 {
        self.top_of(self.len())
    }

    /// The position of the row that reaches below `y`: the number of rows that end at or above
    /// it. The number of rows when all do.
    pub(crate) fn position_below(&self, y: f64) -> usize {
        let mut position = 0;
        let mut length = 0.0;
        let mut step = (self.measured_sums.len() - 1)
            .checked_ilog2()
            .map_or(0, |power| 1 << power);
        while step > 0 {
            let node = position + step;
            if let Some(sum) = self.measured_sums.get(node) {
                let span = sum + self.unmeasured_length(step - self.measured_counts[node]);
                if length + span <= y {
                    position = node;
                    length += span;
                }
            }
            step /= 2;
        }
        position
    }

    #[expect(clippy::cast_precision_loss, reason = "a count of rows is far below 2^53")]
    fn unmeasured_length(&self, rows: usize) -> f64 {
        rows as f64 * self.estimate()
    }

    fn rebuild_trees(&mut self) {
        let nodes = self.positions.len() + 1;
        self.measured_sums.clear();
        self.measured_sums.resize(nodes, 0.0);
        self.measured_counts.clear();
        self.measured_counts.resize(nodes, 0);
        for (key, height) in &self.measured {
            let node = self.positions[key] + 1;
            self.measured_sums[node] = f64::from(*height);
            self.measured_counts[node] = 1;
        }
        for node in 1..nodes {
            let parent = node + lowest_bit(node);
            if parent < nodes {
                self.measured_sums[parent] += self.measured_sums[node];
                self.measured_counts[parent] += self.measured_counts[node];
            }
        }
    }
}

/// The lowest set bit of a node of a Fenwick tree: how many rows the node spans.
fn lowest_bit(node: usize) -> usize {
    node & node.wrapping_neg()
}

#[cfg(test)]
mod tests {
    use super::RowHeights;

    fn heights_of(rows: usize, estimated_height: f32) -> RowHeights<usize> {
        let mut heights = RowHeights::new(estimated_height);
        heights.set_keys(0..rows);
        heights
    }

    #[test]
    fn a_row_never_measured_counts_as_the_estimate_until_one_is_and_then_as_the_mean() {
        let mut heights = heights_of(10, 20.0);
        assert_eq!(heights.top_of(4).to_bits(), 80.0_f64.to_bits());

        heights.measure(&0, 50.0);
        heights.measure(&1, 70.0);

        assert_eq!(heights.top_of(2).to_bits(), 120.0_f64.to_bits());
        assert_eq!(heights.top_of(4).to_bits(), 240.0_f64.to_bits());
        assert_eq!(heights.total().to_bits(), 600.0_f64.to_bits());
    }

    #[test]
    fn a_new_height_of_a_row_moves_the_rows_below_it() {
        let mut heights = heights_of(5, 10.0);
        for key in 0..5 {
            heights.measure(&key, 10.0);
        }

        heights.measure(&2, 110.0);

        assert_eq!(heights.top_of(2).to_bits(), 20.0_f64.to_bits());
        assert_eq!(heights.top_of(3).to_bits(), 130.0_f64.to_bits());
    }

    #[test]
    fn the_row_below_a_length_is_the_first_that_ends_below_it() {
        let mut heights = heights_of(7, 10.0);
        for (key, height) in [10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0].into_iter().enumerate() {
            heights.measure(&key, height);
        }

        assert_eq!(heights.position_below(0.0), 0);
        assert_eq!(heights.position_below(9.0), 0);
        assert_eq!(heights.position_below(10.0), 1);
        assert_eq!(heights.position_below(29.0), 1);
        assert_eq!(heights.position_below(30.0), 2);
        assert_eq!(heights.position_below(279.0), 6);
        assert_eq!(heights.position_below(280.0), 7);
        assert_eq!(heights.position_below(-5.0), 0);
    }

    #[test]
    fn keys_in_a_new_order_keep_their_heights_and_a_key_that_went_is_forgotten() {
        let mut heights = heights_of(3, 10.0);
        heights.measure(&0, 30.0);
        heights.measure(&2, 50.0);

        heights.set_keys([5, 2, 1].into_iter());

        assert_eq!(heights.position_of(&2), Some(1));
        assert_eq!(heights.top_of(1).to_bits(), 50.0_f64.to_bits());
        assert_eq!(heights.total().to_bits(), 150.0_f64.to_bits());
    }

    #[test]
    fn a_key_that_is_not_a_row_is_not_measured() {
        let mut heights = heights_of(2, 10.0);

        heights.measure(&9, 500.0);

        assert_eq!(heights.total().to_bits(), 20.0_f64.to_bits());
    }

    #[test]
    #[should_panic(expected = "every row of a list has a key of its own")]
    fn two_rows_of_one_key_are_refused() {
        heights_of(0, 10.0).set_keys([1, 2, 1].into_iter());
    }
}
