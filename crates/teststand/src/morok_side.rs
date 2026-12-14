use std::thread;
use std::time::{Duration, Instant};

use morok_core::{ImageId, ImageStatus};
use morok_platform::{BgraPixels, CoreTextShaper, OffscreenTarget, Renderer, VideoFrame};
use morok_style::ColorScheme;

#[cfg(feature = "frame-capture")]
use crate::captured_case_rendering::CapturedCaseRendering;
use crate::case::Case;
use crate::case_rendering::CaseRendering;
use crate::compiled_suite::CompiledSuite;
use crate::frame_png;
use crate::media_source::ImageSource;
use crate::moment::Moment;
use crate::rendering::{DEVICE_SCALE, Rendering};
use crate::stand_error::StandError;

/// The kit as the stand drives it: the surface of a case runs its frames, its pictures sized
/// and its videos given their frames by the renderer of the kit, which then draws it
/// offscreen.
#[derive(Debug)]
pub struct MorokSide {
    renderer: Renderer,
    text_shaper: CoreTextShaper,
}

impl MorokSide {
    pub fn new() -> Result<Self, StandError> {
        Ok(Self {
            renderer: Renderer::new().map_err(StandError::Renderer)?,
            text_shaper: CoreTextShaper::new(),
        })
    }

    /// Draws the case under both color schemes, at its moment.
    pub fn render_case(&mut self, suite: &CompiledSuite<'_>, case: &Case) -> CaseRendering {
        let (light, ()) = self.render(suite, case, ColorScheme::Light, |_| ());
        let (dark, ()) = self.render(suite, case, ColorScheme::Dark, |_| ());
        CaseRendering { light, dark }
    }

    /// Draws the case as `render_case` does and captures each frame from its target.
    #[cfg(feature = "frame-capture")]
    pub fn render_case_captured(&mut self, suite: &CompiledSuite<'_>, case: &Case) -> CapturedCaseRendering {
        let (light, light_capture) = self.render(suite, case, ColorScheme::Light, OffscreenTarget::capture);
        let (dark, dark_capture) = self.render(suite, case, ColorScheme::Dark, OffscreenTarget::capture);
        CapturedCaseRendering {
            rendering: CaseRendering { light, dark },
            light: light_capture,
            dark: dark_capture,
        }
    }

    /// Draws the case under the color scheme and hands its target, once drawn, to `read`.
    fn render<Read>(
        &mut self,
        suite: &CompiledSuite<'_>,
        case: &Case,
        color_scheme: ColorScheme,
        read: impl FnOnce(&OffscreenTarget) -> Read,
    ) -> (Rendering, Read) {
        let mut scene = suite.scene(case, color_scheme);
        for (element, icon) in scene.icons().to_vec() {
            let id = self
                .renderer
                .add_icon(icon.svg)
                .expect("the icons of a suite are SVG the kit reads");
            scene.tree_mut().set_icon(element, id);
        }
        let mut pictures_of_the_case = Vec::new();
        for (element, image) in scene.images().to_vec() {
            let picture = self.renderer.add_image(image.encoded.to_vec());
            scene.tree_mut().set_image(element, picture.id(), None);
            self.wait_for_decoder(picture.id());
            pictures_of_the_case.push(picture);
        }
        let mut streams_of_the_case = Vec::new();
        for (element, frame) in scene.videos().to_vec() {
            let video = self.renderer.add_video();
            if frame.media_type.is_some() {
                self.renderer.show_video_frame(video, video_frame(frame));
            }
            scene.tree_mut().set_video(element, video);
            streams_of_the_case.push(video);
        }
        scene.frame(
            case.viewport,
            &mut self.text_shaper,
            &self.renderer,
            &self.renderer,
            Duration::ZERO,
        );
        if let Moment::InMotion { change, after } = case.moment {
            change(&mut scene);
            scene.frame(
                case.viewport,
                &mut self.text_shaper,
                &self.renderer,
                &self.renderer,
                Duration::ZERO,
            );
            scene.frame(
                case.viewport,
                &mut self.text_shaper,
                &self.renderer,
                &self.renderer,
                after,
            );
        }
        let mut target = OffscreenTarget::new(&self.renderer, case.viewport, DEVICE_SCALE);
        target.set_canvas_painter(Box::new(scene.take_canvas_painters()));
        let tree = scene.tree();
        let rendering = Rendering {
            image: target.render(tree.display_list(), tree.theme()),
            boxes: scene.element_boxes(
                scene
                    .boxed_elements()
                    .into_iter()
                    .map(|element| tree.surface_box(element)),
            ),
        };
        let read_from_target = read(&target);
        for video in streams_of_the_case {
            self.renderer.release_video(video);
        }
        (rendering, read_from_target)
    }

    /// Waits until the decoder has read the image or found it unreadable: a case is drawn
    /// with its pictures in place.
    fn wait_for_decoder(&self, image: ImageId) {
        let started = Instant::now();
        while self.renderer.image_status(image) == ImageStatus::Decoding {
            assert!(
                started.elapsed() < DECODING_TIMEOUT,
                "an image of a suite decodes in time"
            );
            thread::sleep(DECODING_POLL);
        }
    }
}

/// The one frame of a stream of a case: the picture of its PNG file, which the stand decodes
/// itself and hands the kit as the pixels a player gives.
///
/// # Panics
///
/// When the file is no PNG the stand reads.
fn video_frame(frame: ImageSource) -> VideoFrame {
    let image = frame_png::decode(frame.encoded)
        .unwrap_or_else(|reason| panic!("the frame of a stream of a suite is a PNG the stand reads: {reason}"));
    let (pixels, _) = image.pixels.as_chunks::<4>();
    let blue_green_red_alpha = pixels
        .iter()
        .flat_map(|&[red, green, blue, alpha]| [blue, green, red, alpha])
        .collect();
    VideoFrame::from_pixels(&BgraPixels::new(
        image.width as u32,
        image.height as u32,
        blue_green_red_alpha,
    ))
}

const DECODING_TIMEOUT: Duration = Duration::from_secs(10);
const DECODING_POLL: Duration = Duration::from_millis(2);
