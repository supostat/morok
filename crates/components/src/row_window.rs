use std::hash::Hash;

use crate::row_heights::RowHeights;

/// How long a stretch of rows the window holds while the viewport is not measured yet.
const UNMEASURED_STRETCH: f64 = 1_200.0;

/// The rows of a [`RowStack`](crate::RowStack) that have elements: those from `first` up to
/// `end`, not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowWindow {
    pub(crate) first: usize,
    pub(crate) end: usize,
}

impl RowWindow {
    /// The rows that meet the stretch from half a viewport above the top of a view scrolled to
    /// `offset` to half a viewport below its bottom, by the heights given. While the viewport is
    /// not measured, a height of zero, those that fill 1 200 px from `offset` on.
    pub(crate) fn around<Key: Clone + Eq + Hash>(heights: &RowHeights<Key>, offset: f64, viewport_height: f32) -> Self {
        let viewport = f64::from(viewport_height);
        let (top, bottom) = if viewport > 0.0 {
            (offset - viewport / 2.0, offset + viewport * 1.5)
        } else {
            (offset, offset + UNMEASURED_STRETCH)
        };
        let first = heights.position_below(top);
        let end = (heights.position_below(bottom) + 1).min(heights.len()).max(first);
        Self { first, end }
    }

    /// The rows that fill the last 1 200 px of the rows: what a viewport not measured yet shows
    /// of a list that stands at its end.
    pub(crate) fn at_end<Key: Clone + Eq + Hash>(heights: &RowHeights<Key>) -> Self {
        Self::around(heights, (heights.total() - UNMEASURED_STRETCH).max(0.0), 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::RowWindow;
    use crate::row_heights::RowHeights;

    fn rows_of_ten(rows: usize) -> RowHeights<usize> {
        let mut heights = RowHeights::new(10.0);
        heights.set_keys(0..rows);
        heights
    }

    #[test]
    fn a_window_reaches_half_a_viewport_beyond_each_edge_of_the_view() {
        let window = RowWindow::around(&rows_of_ten(1_000), 500.0, 100.0);

        assert_eq!(window, RowWindow { first: 45, end: 66 });
    }

    #[test]
    fn a_window_stops_at_the_ends_of_the_rows() {
        let heights = rows_of_ten(20);

        assert_eq!(RowWindow::around(&heights, 0.0, 100.0), RowWindow { first: 0, end: 16 });
        assert_eq!(
            RowWindow::around(&heights, 150.0, 100.0),
            RowWindow { first: 10, end: 20 }
        );
    }

    #[test]
    fn before_the_viewport_is_measured_a_window_holds_1200_pixels_of_rows_from_the_start_or_the_end() {
        let heights = rows_of_ten(1_000);

        assert_eq!(RowWindow::around(&heights, 0.0, 0.0), RowWindow { first: 0, end: 121 });
        assert_eq!(RowWindow::at_end(&heights), RowWindow { first: 880, end: 1_000 });
        assert_eq!(RowWindow::at_end(&rows_of_ten(30)), RowWindow { first: 0, end: 30 });
    }
}
