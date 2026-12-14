use crate::paint::item_range::ItemRange;
use crate::text::line_runs::LineRuns;

/// One line of a shaped text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedLine {
    /// The advance of the line without the white space it ends with.
    pub width: f32,
    /// The runs of the line, left to right, in the run buffer it was shaped into.
    pub runs: ItemRange,
    /// The runs of the request the line holds characters of, as measuring gives them: a line
    /// cut to fit an ellipsis keeps the runs it held before the cut.
    pub source_runs: LineRuns,
}
