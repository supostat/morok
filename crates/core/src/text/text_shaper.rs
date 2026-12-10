use crate::text::caret_lines::CaretLines;
use crate::text::font_metrics::FontMetrics;
use crate::text::font_request::FontRequest;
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
pub trait TextShaper {
    /// The metrics of the first font of the request that the system has.
    fn font_metrics(&mut self, font: &FontRequest<'_>) -> FontMetrics;

    /// How wide the text is and how many lines it takes. A text without characters takes none.
    fn measure(&mut self, request: &TextRequest<'_>) -> TextExtent;

    /// Replaces what `shaped` holds with the lines of the text. A line wider than
    /// `ellipsis_width` is cut to fit it and ends with an ellipsis.
    fn shape(&mut self, request: &TextRequest<'_>, ellipsis_width: Option<f32>, shaped: &mut ShapedText);

    /// Replaces what `shaped` holds with the lines of a text that is edited, set as
    /// [`shape`](Self::shape) sets them with no line cut, and what `carets` holds with the same
    /// lines as a caret moves through them: its lines go one for one with the shaped ones.
    /// A text that ends with a line break gets no line after the break, and a text without
    /// characters gets none.
    fn shape_editable(&mut self, request: &TextRequest<'_>, shaped: &mut ShapedText, carets: &mut CaretLines);
}
