use crate::render::atlas_kind::AtlasKind;
use crate::render::captured_pipeline::CapturedPipeline;
use crate::render::captured_scissor::CapturedScissor;
use crate::render::draw_batch::{BatchSource, PictureSource};
use crate::render::frame_command::FrameCommand;
use crate::render::uncaptured_frame::UncapturedFrame;

/// Consecutive instances of one buffer drawn by one call under one scissor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapturedBatch {
    pub pipeline: CapturedPipeline,
    pub scissor: CapturedScissor,
    pub first_instance: usize,
    pub instance_count: usize,
}

impl CapturedBatch {
    /// The batch a command of the frame draws. The captured pages are the `mask_pages` pages
    /// of the mask atlas, then those of the color atlas.
    pub(crate) fn of(command: &FrameCommand, mask_pages: usize) -> Result<Self, UncapturedFrame> {
        let batch = match command {
            FrameCommand::Draw(batch) => batch,
            FrameCommand::BeginGroup(_) | FrameCommand::EndGroup(_) => return Err(UncapturedFrame::Group),
            FrameCommand::Canvas { .. } => return Err(UncapturedFrame::Canvas),
        };
        let pipeline = match batch.source {
            BatchSource::Rects => CapturedPipeline::Rects,
            BatchSource::Glyphs {
                atlas: AtlasKind::Mask,
                page,
            } => CapturedPipeline::Glyphs { page },
            BatchSource::Glyphs {
                atlas: AtlasKind::Color,
                page,
            } => CapturedPipeline::Glyphs {
                page: mask_pages + page,
            },
            BatchSource::Images(PictureSource::VideoTexture(_)) => return Err(UncapturedFrame::Video),
            BatchSource::Images(PictureSource::AtlasPage { .. } | PictureSource::ImageTexture(_)) => {
                return Err(UncapturedFrame::Picture);
            }
        };
        Ok(Self {
            pipeline,
            scissor: CapturedScissor::of(batch.scissor),
            first_instance: batch.first_instance,
            instance_count: batch.instance_count,
        })
    }
}
