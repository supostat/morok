use morok::core::{ElementId, ElementTree};
use morok_catalog::styles::CLASSES;
use morok_catalog::{Page, PageWork, STREAMED_ANSWER, WINDOW_SIZE, streamed_words, styles};
use morok_platform::Renderer;

use crate::catalog_gallery::catalog_gallery;
use crate::frame_budget::FrameBudget;
use crate::frame_measurements::FrameMeasurements;
use crate::frame_sample::FrameSample;
use crate::surface_pipeline::SurfacePipeline;

/// The page Answer of the catalog as large as a window of the catalog, on a surface that is not
/// on screen: every frame sets its last paragraph to the next prefix of the streamed answer, and
/// the growth starts over from no word once the answer is whole. The answer has fewer words than
/// the warm-up has frames, so every buffer has reached its size before the frames are measured.
#[derive(Debug)]
pub struct StreamedAnswer {
    pipeline: SurfacePipeline,
    /// The text the last paragraph grows in.
    streamed: ElementId,
    /// How many words of the answer the last frame set.
    words: usize,
}

impl StreamedAnswer {
    /// Mounts the page under the light theme of the catalog and runs its first frames.
    pub fn new(renderer: &Renderer) -> Self {
        let gallery = catalog_gallery(renderer);
        let pipeline = SurfacePipeline::new(renderer, styles(), WINDOW_SIZE, None, |mount| {
            Page::Answer.mount(mount, &gallery, &PageWork::detached())
        });
        let streamed = streamed_text(pipeline.tree());
        Self {
            pipeline,
            streamed,
            words: 0,
        }
    }

    /// Runs the warm-up frames of the budget unmeasured, then measures as many frames as the
    /// budget asks for.
    pub fn measure(&mut self, budget: &FrameBudget) -> FrameMeasurements {
        for frame in 1..=budget.warm_up_frames {
            self.run_frame(frame);
        }
        let mut samples = Vec::with_capacity(budget.measured_frames);
        for frame in budget.warm_up_frames + 1..=budget.warm_up_frames + budget.measured_frames {
            samples.push(self.run_frame(frame));
        }
        FrameMeasurements::new(samples)
    }

    /// Runs one frame, which sets the last paragraph to one word more than the frame before, or
    /// to no word after the whole answer.
    fn run_frame(&mut self, frame: usize) -> FrameSample {
        let Self {
            pipeline,
            streamed,
            words,
        } = self;
        let is_whole = streamed_words(*words).len() == STREAMED_ANSWER.len();
        *words = if is_whole { 0 } else { *words + 1 };
        let text = streamed_words(*words);
        pipeline.run_frame(frame, |surface| surface.tree_mut().set_text(*streamed, text))
    }
}

/// The text of the page the answer streams into.
///
/// # Panics
///
/// When the page has no such text.
fn streamed_text(tree: &ElementTree) -> ElementId {
    let mut unvisited = vec![tree.root()];
    while let Some(element) = unvisited.pop() {
        if tree.classes(element).contains(&CLASSES.answer_streamed) {
            return element;
        }
        unvisited.extend(tree.children(element).iter().rev());
    }
    panic!("the page Answer has the text its answer streams into")
}
