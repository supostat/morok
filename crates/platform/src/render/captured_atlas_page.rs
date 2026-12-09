use crate::render::captured_texel_format::CapturedTexelFormat;

/// A page of a glyph atlas: `side` rows of `side` texels, rows from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedAtlasPage {
    pub format: CapturedTexelFormat,
    pub side: usize,
    pub pixels: Vec<u8>,
}
