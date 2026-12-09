/// The rectangle module: WGSL has no `#include`, so the shared shapes come first.
pub(crate) const RECT: &str = concat!(
    include_str!("../shaders/shapes.wgsl"),
    include_str!("../shaders/rect.wgsl")
);

/// The glyph module, the shared shapes first.
pub(crate) const GLYPH: &str = concat!(
    include_str!("../shaders/shapes.wgsl"),
    include_str!("../shaders/glyph.wgsl")
);
