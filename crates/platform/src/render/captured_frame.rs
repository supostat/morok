use std::time::Duration;

use crate::render::atlas_kind::AtlasKind;
use crate::render::atlases::Atlases;
use crate::render::captured_atlas_page::CapturedAtlasPage;
use crate::render::captured_batch::CapturedBatch;
use crate::render::captured_buffer::CapturedBuffer;
use crate::render::draw_times::DrawTimes;
use crate::render::frame_resources::FrameResources;
use crate::render::target_geometry::TargetGeometry;
use crate::render::uncaptured_frame::UncapturedFrame;

/// What the last draw of an offscreen target handed the GPU: the pixel size of the target, the
/// buffers the rect and glyph shaders read, the batches in the order they are drawn, the pages
/// of both glyph atlases, and how long the draw took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedFrame {
    pub width: usize,
    pub height: usize,
    /// One entry per target drawn into: a captured frame draws into the target alone.
    pub uniforms: CapturedBuffer,
    pub rect_instances: CapturedBuffer,
    pub glyph_instances: CapturedBuffer,
    pub gradient_stops: CapturedBuffer,
    pub clips: CapturedBuffer,
    pub transforms: CapturedBuffer,
    pub batches: Vec<CapturedBatch>,
    /// The pages of the mask atlas, then those of the color atlas.
    pub pages: Vec<CapturedAtlasPage>,
    /// From the start of the draw until its instances were written.
    pub instance_writing: Duration,
    /// From then until the commands were handed to the GPU.
    pub command_encoding: Duration,
}

impl CapturedFrame {
    pub(crate) fn read(
        resources: &FrameResources,
        atlases: &Atlases,
        geometry: &TargetGeometry,
        times: DrawTimes,
    ) -> Result<Self, UncapturedFrame> {
        let mask = atlases.atlas(AtlasKind::Mask);
        let color = atlases.atlas(AtlasKind::Color);
        let batches = resources
            .commands
            .iter()
            .map(|command| CapturedBatch::of(command, mask.page_count()))
            .collect::<Result<Vec<_>, _>>()?;
        let pages = (0..mask.page_count())
            .map(|page| mask.capture_page(page))
            .chain((0..color.page_count()).map(|page| color.capture_page(page)))
            .collect();
        Ok(Self {
            width: geometry.pixel_width,
            height: geometry.pixel_height,
            uniforms: CapturedBuffer::of(&resources.uniforms),
            rect_instances: CapturedBuffer::of(&resources.instances),
            glyph_instances: CapturedBuffer::of(&resources.glyph_instances),
            gradient_stops: CapturedBuffer::of(&resources.gradient_stops),
            clips: CapturedBuffer::of(&resources.clips),
            transforms: CapturedBuffer::of(&resources.transforms),
            batches,
            pages,
            instance_writing: times.instance_writing,
            command_encoding: times.command_encoding,
        })
    }
}
