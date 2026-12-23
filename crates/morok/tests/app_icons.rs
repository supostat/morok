mod support;

use std::borrow::Cow;
use std::process::ExitCode;
use std::time::Duration;

use morok::components::tokens::TOKENS;
use morok::components::view::Mount;
use morok::core::{ElementId, IconId, Size};
use morok::style::{Color, ColorValue, Declaration, LengthPercentage, LengthPercentageAuto, Pixels};
use morok::{Appearance, Application, FrameImage, RendererError, Styles, TitleBar, Window, WindowOptions};
use objc2::MainThreadMarker;
use support::{EventSource, Expectations, raise_without_activating};

/// An icon of one vertical band stroked in `currentColor` through its middle.
const STROKED: &str = include_str!("icons/stroke.svg");
/// A red square with a blue stripe along its top: colors of its own and no `currentColor`.
const BADGE: &str = include_str!("icons/badge.svg");
const NO_SVG: &str = "this text is no SVG";
/// The red the badge is filled with under its stripe.
const BADGE_RED: [u8; 3] = [0xD2, 0x3C, 0x32];
const ICON_SIDE: f32 = 40.0;
const CONTENT_SIZE: Size = Size {
    width: 200.0,
    height: 100.0,
};
/// How far a channel of a pixel may stray from the color it is drawn in.
const COLOR_TOLERANCE: u8 = 2;
/// Long enough for a window to come on screen, and for a change of the theme to be drawn.
const SETTLING: Duration = Duration::from_millis(1500);

/// What the root component of the window built.
#[derive(Clone, Copy, Debug)]
struct Built {
    stroked: ElementId,
    badge: ElementId,
}

struct Stage {
    application: Application,
    window: Window,
    expectations: Expectations,
    built: Built,
    styles: Styles,
}

impl Stage {
    /// Opens a window under the light appearance on the two icons of the application, both in
    /// the color of the text of the kit, and raises it without taking the front.
    fn open(main_thread: MainThreadMarker) -> Self {
        let styles = Styles::of_kit();
        let application = Application::new(styles.clone()).expect("this Mac runs Metal 4");
        application.set_appearance(Appearance::Light);
        let stroked = application.add_icon(STROKED).expect("the stroked icon is SVG");
        let badge = application.add_icon(BADGE).expect("the badge is SVG");
        let options = WindowOptions {
            title: String::from("morok: icons of the application"),
            content_size: CONTENT_SIZE,
            blur_behind: false,
            title_bar: TitleBar::Standard,
        };
        let mut built = None;
        let window = application.open_window(&options, |mount| {
            mount
                .element()
                .children(|mount| {
                    let stroked = text_colored_icon(mount, stroked);
                    let badge = text_colored_icon(mount, badge);
                    built = Some(Built { stroked, badge });
                    [stroked, badge]
                })
                .id()
        });
        raise_without_activating(EventSource::for_the_window(main_thread, CONTENT_SIZE).window());
        application.run_for(SETTLING);
        Self {
            application,
            window,
            expectations: Expectations::default(),
            built: built.expect("the window mounted its root component"),
            styles,
        }
    }

    /// The color of the pixel at the middle of the box of the element in the frame the window
    /// drew last.
    fn color_in_the_middle_of(&self, frame: &FrameImage, element: ElementId) -> [u8; 3] {
        let border_box = self.window.with_tree(|tree| tree.border_box(element));
        let scale = frame.width as f32 / CONTENT_SIZE.width;
        let x = ((border_box.x + border_box.width / 2.0) * scale) as usize;
        let y = ((border_box.y + border_box.height / 2.0) * scale) as usize;
        let [red, green, blue, _] = frame.pixel(x, y);
        [red, green, blue]
    }

    fn an_icon_in_current_color_takes_the_color_of_its_element(&mut self) {
        let statistics = self.window.frame_statistics();
        self.expectations.expect(
            statistics.presented_frames >= 1,
            "the window presents a first frame; is the display on?",
            &format!("{statistics:?}"),
        );
        let text = channels(*self.styles.light.resolve(TOKENS.color_text));
        let shown = self.color_in_the_middle_of(&self.window.frame_image(), self.built.stroked);
        self.expectations.expect(
            is_close_to(shown, text),
            "an icon stroked in currentColor is drawn in the color of its element under the light theme",
            &format!("{shown:?}, the color of the text is {text:?}"),
        );
    }

    fn an_icon_with_colors_of_its_own_keeps_them(&mut self, theme: &str) {
        let shown = self.color_in_the_middle_of(&self.window.frame_image(), self.built.badge);
        self.expectations.expect(
            is_close_to(shown, BADGE_RED),
            &format!("an icon with colors of its own keeps them under the {theme} theme"),
            &format!("{shown:?}"),
        );
    }

    fn the_icon_follows_the_color_of_its_element_into_the_dark_theme(&mut self) {
        self.application.set_appearance(Appearance::Dark);
        self.application.run_for(SETTLING);
        let text = channels(*self.styles.dark.resolve(TOKENS.color_text));
        let shown = self.color_in_the_middle_of(&self.window.frame_image(), self.built.stroked);
        self.expectations.expect(
            is_close_to(shown, text),
            "an icon stroked in currentColor is drawn in the color of its element under the dark theme",
            &format!("{shown:?}, the color of the text is {text:?}"),
        );
    }

    fn a_text_that_is_no_svg_is_an_error(&mut self) {
        let added = self.application.add_icon(NO_SVG);
        self.expectations.expect(
            matches!(added, Err(RendererError::UnreadableIcon(_))),
            "a text that is no SVG is not an icon",
            &format!("{added:?}"),
        );
    }
}

/// An element of the icon, a square in the color of the text of the kit.
fn text_colored_icon(mount: &mut Mount<'_>, icon: IconId) -> ElementId {
    mount
        .icon(icon)
        .inline(Declaration::Width(pixels(ICON_SIDE)))
        .inline(Declaration::Height(pixels(ICON_SIDE)))
        .inline(Declaration::Color(ColorValue::Token(TOKENS.color_text)))
        .id()
}

fn pixels(length: f32) -> LengthPercentageAuto {
    LengthPercentageAuto::LengthPercentage(LengthPercentage {
        pixels: Pixels(length),
        fraction: None,
        tokens: Cow::Borrowed(&[]),
    })
}

fn channels(color: Color) -> [u8; 3] {
    [color.red, color.green, color.blue]
}

fn is_close_to(shown: [u8; 3], expected: [u8; 3]) -> bool {
    shown
        .iter()
        .zip(expected)
        .all(|(shown, expected)| shown.abs_diff(expected) <= COLOR_TOLERANCE)
}

fn main() -> ExitCode {
    let main_thread = MainThreadMarker::new().expect("the test runs on the main thread");
    let mut stage = Stage::open(main_thread);

    stage.an_icon_in_current_color_takes_the_color_of_its_element();
    stage.an_icon_with_colors_of_its_own_keeps_them("light");
    stage.the_icon_follows_the_color_of_its_element_into_the_dark_theme();
    stage.an_icon_with_colors_of_its_own_keeps_them("dark");
    stage.a_text_that_is_no_svg_is_an_error();

    stage.expectations.report("app_icons")
}
