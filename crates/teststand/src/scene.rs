use std::mem;
use std::time::Duration;

use morok_components::view::{Mount, SurfaceFrame, SurfaceId, Surfaces};
use morok_core::{
    CanvasId, ElementId, ElementTree, ImageId, ImageStatuses, Offset, Rect, Role, Size, StaticSelection, TextPlace,
    TextSelection, TextShaper, TreeFrame, Unobserved, VideoId, VideoStatuses,
};
use morok_platform::CanvasPainter;
use morok_reactive::Runtime;
use morok_style::{Display, States, StyleSheet, Theme};

use crate::canvas_painters::CanvasPainters;
use crate::canvas_shape::CanvasShape;
use crate::element_box::ElementBox;
use crate::media_source::{IconSource, ImageSource};
use crate::rendering::DEVICE_SCALE;

const ROOT_NODE: &str = "root";
const TEXT_NODE: &str = "text";

/// The element tree of a case under one theme, on a surface with a signal graph of its own. A
/// case builds it through the methods that add elements and mount components; both sides of
/// the stand then read the same tree.
#[derive(Debug)]
pub struct Scene {
    runtime: Runtime<Surfaces>,
    surfaces: Surfaces,
    surface: SurfaceId,
    style_sheet: StyleSheet,
    /// The icons of the scene with the elements that show them.
    icons: Vec<(ElementId, IconSource)>,
    /// The images of the scene with the elements that show them.
    images: Vec<(ElementId, ImageSource)>,
    /// The pictures a case hands components, at the position the id of each names.
    pictures: Vec<ImageSource>,
    /// The videos of the scene with the frame each shows.
    videos: Vec<(ElementId, ImageSource)>,
    /// The streams a case hands components, at the position the id of each names: the frame
    /// each shows.
    streams: Vec<ImageSource>,
    /// The `Scroll` elements the case scrolls, with the offsets it asks for.
    scroll_offsets: Vec<(ElementId, Offset)>,
    /// The canvases of the scene with the shapes Chrome fills them with.
    canvases: Vec<(CanvasId, Vec<CanvasShape>)>,
    /// What the kit draws the canvases of the scene with.
    canvas_painters: CanvasPainters,
}

impl Scene {
    pub(crate) fn new(style_sheet: StyleSheet, theme: Theme) -> Self {
        let mut runtime = Runtime::new();
        let mut surfaces = Surfaces::new();
        let surface = surfaces.open(&mut runtime, style_sheet.clone(), theme);
        Self {
            runtime,
            surfaces,
            surface,
            style_sheet,
            icons: Vec::new(),
            images: Vec::new(),
            pictures: Vec::new(),
            videos: Vec::new(),
            streams: Vec::new(),
            scroll_offsets: Vec::new(),
            canvases: Vec::new(),
            canvas_painters: CanvasPainters::default(),
        }
    }

    pub fn root(&self) -> ElementId {
        self.tree().root()
    }

    /// Mounts a component of the kit as the last child of `parent` and returns the element
    /// it built. Both sides draw the icons of the kit it shows from their SVG, and the
    /// pictures of [`picture`](Self::picture) and the frames of [`video`](Self::video) it shows
    /// from their files.
    pub fn mount(&mut self, parent: ElementId, component: impl FnOnce(&mut Mount<'_>) -> ElementId) -> ElementId {
        let mounted = self.surfaces.mount(&mut self.runtime, self.surface, parent, component);
        // What the component shows by its signals — rows of a list among them — is built in
        // the flush.
        self.flush();
        let surface = self.surfaces.surface(self.surface);
        let mut unvisited = vec![mounted];
        while let Some(element) = unvisited.pop() {
            if let Some(icon) = surface.kit_icon_of(element) {
                self.icons.push((element, IconSource { svg: icon.svg() }));
            }
            if let Some(picture) = surface.tree().image(element) {
                self.images.push((element, self.pictures[picture.0 as usize]));
            }
            if let Some(stream) = surface.tree().video(element) {
                self.videos.push((element, self.streams[stream.0 as usize]));
            }
            unvisited.extend(surface.tree().children(element));
        }
        mounted
    }

    /// Selects the bytes of an edited text from `anchor` to `head`; with both at one place
    /// it puts the caret there.
    pub fn select_text(&mut self, element: ElementId, anchor: usize, head: usize) {
        self.tree_mut()
            .set_text_selection(element, TextSelection { anchor, head });
    }

    /// Selects static text from `anchor` to `head`, both bytes of the texts they name.
    pub fn select_static_text(&mut self, anchor: TextPlace, head: TextPlace) {
        self.tree_mut().set_static_selection(StaticSelection { anchor, head });
    }

    /// Adds a box with the given classes as the last child of `parent`.
    ///
    /// # Panics
    ///
    /// When the stylesheets of the suite name no such class.
    pub fn add(&mut self, parent: ElementId, class_names: &[&str]) -> ElementId {
        self.add_with_role(parent, Role::Element, class_names)
    }

    /// Adds a text with the given classes as the last child of `parent`.
    ///
    /// # Panics
    ///
    /// When the stylesheets of the suite name no such class.
    pub fn add_text(&mut self, parent: ElementId, class_names: &[&str], text: &str) -> ElementId {
        let element = self.add_with_role(parent, Role::Text, class_names);
        self.tree_mut().set_text(element, text);
        element
    }

    /// Adds an icon with the given classes as the last child of `parent`; both sides draw the
    /// same SVG.
    ///
    /// # Panics
    ///
    /// When the stylesheets of the suite name no such class.
    pub fn add_icon(&mut self, parent: ElementId, class_names: &[&str], icon: IconSource) -> ElementId {
        let element = self.add_with_role(parent, Role::Icon, class_names);
        self.icons.push((element, icon));
        element
    }

    /// Adds an image with the given classes as the last child of `parent`; both sides show the
    /// same encoded picture.
    ///
    /// # Panics
    ///
    /// When the stylesheets of the suite name no such class.
    pub fn add_image(&mut self, parent: ElementId, class_names: &[&str], image: ImageSource) -> ElementId {
        let element = self.add_with_role(parent, Role::Image, class_names);
        self.images.push((element, image));
        element
    }

    /// The id a component of the case shows the picture by; both sides show the same encoded
    /// file.
    pub fn picture(&mut self, image: ImageSource) -> ImageId {
        let id = ImageId(u32::try_from(self.pictures.len()).expect("a case shows fewer than 2^32 pictures"));
        self.pictures.push(image);
        id
    }

    /// Adds a video with the given classes as the last child of `parent`, whose stream shows the
    /// picture of `frame` as its one frame; both sides show the same encoded file. A file no
    /// decoder reads stands for a stream that waits for its first frame.
    ///
    /// # Panics
    ///
    /// When the stylesheets of the suite name no such class.
    pub fn add_video(&mut self, parent: ElementId, class_names: &[&str], frame: ImageSource) -> ElementId {
        let element = self.add_with_role(parent, Role::Video, class_names);
        self.videos.push((element, frame));
        element
    }

    /// The id a component of the case shows a stream by, whose one frame is the picture of
    /// `frame`; a file no decoder reads stands for a stream that waits for its first frame.
    pub fn video(&mut self, frame: ImageSource) -> VideoId {
        let id = VideoId(u32::try_from(self.streams.len()).expect("a case shows fewer than 2^32 streams"));
        self.streams.push(frame);
        id
    }

    /// Fills the canvas in every element that hands the application this canvas: Chrome fills
    /// it with the shapes, in their order, and the kit draws it with `painter`, which the stand
    /// holds against that independent drawing of the same shapes.
    pub fn draw_canvas(&mut self, canvas: CanvasId, shapes: Vec<CanvasShape>, painter: impl CanvasPainter + 'static) {
        self.canvases.retain(|(drawn, _)| *drawn != canvas);
        self.canvases.push((canvas, shapes));
        self.canvas_painters.set(canvas, Box::new(painter));
    }

    /// Hands over what the kit draws the canvases of the scene with.
    pub(crate) fn take_canvas_painters(&mut self) -> CanvasPainters {
        mem::take(&mut self.canvas_painters)
    }

    /// The shapes the canvas of the element is filled with; none for a canvas the case leaves
    /// empty.
    pub(crate) fn canvas_shapes_of(&self, element: ElementId) -> &[CanvasShape] {
        let canvas = self.tree().canvas(element);
        self.canvases
            .iter()
            .find(|(drawn, _)| Some(*drawn) == canvas)
            .map_or(&[], |(_, shapes)| shapes.as_slice())
    }

    /// Scrolls a `Scroll` element to the offset; both sides keep it within the limits of the
    /// content.
    pub fn scroll_to(&mut self, element: ElementId, offset: Offset) {
        self.scroll_offsets.retain(|(scrolled, _)| *scrolled != element);
        self.scroll_offsets.push((element, offset));
        self.tree_mut().scroll_to(element, offset);
    }

    /// The offset the case asked a `Scroll` element to be scrolled to; none asked is the start.
    pub(crate) fn scroll_offset_asked(&self, element: ElementId) -> Offset {
        self.scroll_offsets
            .iter()
            .find(|(scrolled, _)| *scrolled == element)
            .map_or(Offset::default(), |(_, offset)| *offset)
    }

    /// Puts the element in the given states.
    pub fn set_state(&mut self, element: ElementId, states: States) {
        self.tree_mut().set_state(element, states, true);
    }

    /// Gives the element a class a component gives it only while the user does something.
    ///
    /// # Panics
    ///
    /// When the stylesheets of the suite name no such class.
    pub fn add_class(&mut self, element: ElementId, class_name: &str) {
        let class = self
            .style_sheet
            .class_named(class_name)
            .unwrap_or_else(|| panic!("the stylesheets of the suite name no class `{class_name}`"));
        self.tree_mut().add_class(element, class);
    }

    /// The elements that have the class, in document order.
    pub fn elements_with_class(&self, class_name: &str) -> Vec<ElementId> {
        let class = self
            .style_sheet
            .class_named(class_name)
            .unwrap_or_else(|| panic!("the stylesheets of the suite name no class `{class_name}`"));
        self.elements()
            .into_iter()
            .filter(|element| self.tree().classes(*element).contains(&class))
            .collect()
    }

    pub(crate) fn icons(&self) -> &[(ElementId, IconSource)] {
        &self.icons
    }

    pub(crate) fn images(&self) -> &[(ElementId, ImageSource)] {
        &self.images
    }

    pub(crate) fn videos(&self) -> &[(ElementId, ImageSource)] {
        &self.videos
    }

    pub(crate) fn tree_mut(&mut self) -> &mut ElementTree {
        self.surfaces.surface_mut(self.surface).tree_mut()
    }

    /// The icon of the element, when it shows one.
    pub(crate) fn icon_of(&self, element: ElementId) -> Option<IconSource> {
        self.icons
            .iter()
            .find(|(shown_by, _)| *shown_by == element)
            .map(|(_, icon)| *icon)
    }

    /// The image of the element, when it shows one.
    pub(crate) fn image_of(&self, element: ElementId) -> Option<ImageSource> {
        self.images
            .iter()
            .find(|(shown_by, _)| *shown_by == element)
            .map(|(_, image)| *image)
    }

    /// The frame of the video of the element, when it is a video.
    pub(crate) fn video_frame_of(&self, element: ElementId) -> Option<ImageSource> {
        self.videos
            .iter()
            .find(|(shown_by, _)| *shown_by == element)
            .map(|(_, frame)| *frame)
    }

    pub(crate) fn tree(&self) -> &ElementTree {
        self.surfaces.surface(self.surface).tree()
    }

    /// The names of the classes of the element, in the order it was given them.
    pub(crate) fn class_names(&self, element: ElementId) -> impl Iterator<Item = &str> {
        self.tree()
            .classes(element)
            .iter()
            .map(|class| self.style_sheet.class_style(*class).name.as_ref())
    }

    /// Runs the effects that wait: what the components bound to signals reaches the tree.
    ///
    /// # Panics
    ///
    /// When an effect of a component keeps waking itself.
    pub(crate) fn flush(&mut self) {
        if let Err(cycle) = self.runtime.flush(&mut self.surfaces) {
            panic!("{cycle}");
        }
    }

    /// Resolves the style of every element as the first frame of the surface does, and nothing
    /// after it: the page Chrome lays out is written from what the cascade gives the tree.
    pub(crate) fn resolve_styles(&mut self) {
        self.tree_mut().resolve_styles(Duration::ZERO);
    }

    /// Runs the frame of the surface at `now`, counted from the first frame, on a viewport of
    /// `viewport` at the scale of the stand, its pictures sized by what `images` tells of them
    /// and its videos given the frames `videos` shows.
    ///
    /// # Panics
    ///
    /// When an effect of a component keeps waking itself, or closes the surface of the scene.
    pub(crate) fn frame(
        &mut self,
        viewport: Size,
        text_shaper: &mut dyn TextShaper,
        images: &dyn ImageStatuses,
        videos: &dyn VideoStatuses,
        now: Duration,
    ) {
        let frame = TreeFrame {
            viewport,
            scale: DEVICE_SCALE,
            now,
            text_shaper,
            images,
            videos,
        };
        match self
            .surfaces
            .run_frame(&mut self.runtime, self.surface, frame, &mut Unobserved)
        {
            Ok(SurfaceFrame::Ran(_)) => {}
            Ok(SurfaceFrame::Closed) => panic!("a case closed the surface of its scene"),
            Err(cycle) => panic!("{cycle}"),
        }
    }

    /// The elements in document order: every element before its children, the children in
    /// their order.
    pub(crate) fn elements(&self) -> Vec<ElementId> {
        let mut elements = Vec::new();
        let tree = self.tree();
        let mut unvisited = vec![tree.root()];
        while let Some(element) = unvisited.pop() {
            elements.push(element);
            unvisited.extend(tree.children(element).iter().rev());
        }
        elements
    }

    /// A name for every element in document order: its position, then its classes, or what it
    /// is when it has none.
    pub(crate) fn node_names(&self) -> Vec<String> {
        self.elements()
            .into_iter()
            .enumerate()
            .map(|(position, element)| {
                let mut classes = String::new();
                for name in self.class_names(element) {
                    classes.push('.');
                    classes.push_str(name);
                }
                let description = match (classes.is_empty(), self.tree().role(element)) {
                    (false, _) => classes.as_str(),
                    (true, Role::Text) => TEXT_NODE,
                    (true, Role::Icon) => "icon",
                    (true, Role::Image) => "image",
                    (true, Role::Video) => "video",
                    (true, Role::Canvas) => "canvas",
                    (true, _) if element == self.root() => ROOT_NODE,
                    (true, _) => "element",
                };
                format!("#{position} {description}")
            })
            .collect()
    }

    /// Whether the element lies on the lines of its block, as the last style stage resolved it.
    pub(crate) fn is_inline_level(&self, element: ElementId) -> bool {
        self.tree().style(element).layout.display == Display::Inline
    }

    /// The elements that have a box of their own, in document order: every element but those
    /// that lie on the lines of a block, whose pieces the pixels of their block show.
    pub(crate) fn boxed_elements(&self) -> Vec<ElementId> {
        let mut elements = self.elements();
        elements.retain(|element| !self.is_inline_level(*element));
        elements
    }

    /// The boxes of the boxed elements in document order, as the last frame laid them out;
    /// `boxes` are their rectangles in the same order.
    pub(crate) fn element_boxes(&self, boxes: impl IntoIterator<Item = Rect>) -> Vec<ElementBox> {
        self.elements()
            .into_iter()
            .zip(self.node_names())
            .filter(|(element, _)| !self.is_inline_level(*element))
            .map(|(_, node)| node)
            .zip(boxes)
            .map(|(node, rect)| ElementBox::new(node, rect))
            .collect()
    }

    fn add_with_role(&mut self, parent: ElementId, role: Role, class_names: &[&str]) -> ElementId {
        let classes: Vec<_> = class_names
            .iter()
            .map(|name| {
                self.style_sheet
                    .class_named(name)
                    .unwrap_or_else(|| panic!("the stylesheets of the suite name no class `{name}`"))
            })
            .collect();
        let tree = self.tree_mut();
        let element = tree.create(role);
        for class in classes {
            tree.add_class(element, class);
        }
        tree.append_child(parent, element);
        element
    }
}
