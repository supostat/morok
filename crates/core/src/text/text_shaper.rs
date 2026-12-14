use crate::text::caret_lines::CaretLines;
use crate::text::font_metrics::FontMetrics;
use crate::text::font_request::FontRequest;
use crate::text::line_runs::LineRuns;
use crate::text::shaped_text::ShapedText;
use crate::text::text_extent::TextExtent;
use crate::text::text_request::TextRequest;

/// The port through which the tree measures and shapes text. The tree knows nothing of fonts:
/// the platform implements the port with its shaper, and the tree lays the lines out as CSS
/// has it.
///
/// Both questions break lines the same way: a line exactly as wide as the constraint fits,
/// and the width of a line leaves out the white space the line ends with. A line breaks at an
/// ordinary place whenever one fits. Where none does, a word that must stay whole overflows,
/// and one that may break anywhere breaks behind the last character that fits, at least one to
/// a line; a character is a grapheme cluster, so a caret can stand at every break.
///
/// A text is set as one paragraph whatever runs it is cut into: lines break across runs as they
/// break inside one, each character in the font and spacing of its run. The room before a run
/// stays on the line of its first character and the room after it on the line of its last; both
/// count in the width of that line and in where it breaks.
pub trait TextShaper {
    /// The metrics of the first font of the request that the system has.
    fn font_metrics(&mut self, font: &FontRequest<'_>) -> FontMetrics;

    /// How wide the text is and how many lines it takes. A text without characters takes none.
    /// Replaces what `lines` holds with the runs of every line, top to bottom: a line holds a run
    /// when a character of the run, its trailing white space or its line break among them, is
    /// on the line.
    fn measure(&mut self, request: &TextRequest<'_>, lines: &mut Vec<LineRuns>) -> TextExtent;

    /// Replaces what `shaped` holds with the lines of the text, each with the runs of the request
    /// [`measure`](Self::measure) gives its line. A line wider than
    /// `ellipsis_width` is cut to fit it and ends with an ellipsis set in the font of the first
    /// run, which its shaped run names as its source.
    fn shape(&mut self, request: &TextRequest<'_>, ellipsis_width: Option<f32>, shaped: &mut ShapedText);

    /// Replaces what `shaped` holds with the lines of a text that is edited, set as
    /// [`shape`](Self::shape) sets them with no line cut, and what `carets` holds with the same
    /// lines as a caret moves through them: its lines go one for one with the shaped ones.
    /// A text that ends with a line break gets no line after the break, and a text without
    /// characters gets none.
    fn shape_editable(&mut self, request: &TextRequest<'_>, shaped: &mut ShapedText, carets: &mut CaretLines);
}
