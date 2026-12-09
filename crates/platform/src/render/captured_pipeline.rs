/// The pipeline that draws a captured batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturedPipeline {
    /// Rect instances: backgrounds, borders, shadows and gradients.
    Rects,
    /// Glyph instances read from the page at this position of the captured pages.
    Glyphs { page: usize },
}
