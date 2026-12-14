use morok_core::{CanvasId, ElementId, ElementTree, IconId, ImageId, Role, Size, VideoId};
use morok_reactive::{Effect, Runtime, Scope, Signal};
use morok_style::States;

use crate::kit_icon::KitIcon;
use crate::view::element_builder::ElementBuilder;
use crate::view::property::Property;
use crate::view::scroll_area::ScrollArea;
use crate::view::surface::Surface;
use crate::view::surface_id::SurfaceId;
use crate::view::surfaces::Surfaces;

/// What a component is given when it is mounted: the signal graph and the surface it builds
/// its elements on. A component creates its signals, builds its elements and returns the
/// outermost of them; whoever mounted it puts that element into the tree.
#[derive(Debug)]
pub struct Mount<'a> {
    pub(crate) runtime: &'a mut Runtime<Surfaces>,
    pub(crate) surface: &'a mut Surface,
    pub(crate) surface_id: SurfaceId,
}

impl<'a> Mount<'a> {
    /// Runs `component` in a new scope that belongs to `owner` and returns that scope with
    /// the element the component built. What the component reads is tracked by nothing.
    pub(crate) fn in_scope(
        runtime: &mut Runtime<Surfaces>,
        surface: &mut Surface,
        surface_id: SurfaceId,
        owner: Scope,
        component: impl FnOnce(&mut Mount<'_>) -> ElementId,
    ) -> (Scope, ElementId) {
        let mut built = None;
        let scope = runtime.scope_in(owner, |runtime| {
            built = Some(runtime.untracked(|runtime| {
                component(&mut Mount {
                    runtime,
                    surface,
                    surface_id,
                })
            }));
        });
        (scope, built.expect("a scope runs what builds it"))
    }

    /// The signal graph of the application.
    pub fn runtime(&mut self) -> &mut Runtime<Surfaces> {
        self.runtime
    }

    /// The tree of the surface, for a component that drives elements itself.
    pub fn tree(&mut self) -> &mut ElementTree {
        &mut self.surface.tree
    }

    /// Whether the surface is an overlay the user opened by the keyboard on the surface under it.
    pub(crate) fn is_opened_from_keyboard(&self) -> bool {
        self.surface.opened_from_keyboard
    }

    /// Creates a box that lays out children and builds on it.
    pub fn element(&mut self) -> ElementBuilder<'_, 'a> {
        let element = self.surface.tree.create(Role::Element);
        self.build(element)
    }

    /// Creates a run of text and builds on it.
    pub fn text(&mut self, text: impl Into<Property<String>>) -> ElementBuilder<'_, 'a> {
        let element = self.surface.tree.create(Role::Text);
        let mut builder = self.build(element);
        builder.bind(text.into(), |tree, element, text| tree.set_text(element, text));
        builder
    }

    /// Creates a box whose content scrolls inside it and builds on it.
    pub fn scroll(&mut self) -> ElementBuilder<'_, 'a> {
        let element = self.surface.tree.create(Role::Scroll);
        self.build(element)
    }

    /// A signal that follows the scroll of a `Scroll` element of the surface from frame to frame.
    pub fn follow_scroll(&mut self, scroller: ElementId) -> Signal<ScrollArea> {
        self.surface.follow_scroll(self.runtime, scroller)
    }

    /// A signal that follows the size of an element of the surface from frame to frame: the size
    /// of its border box as the last layout gave it. It learns it at the start of a frame, before
    /// the effects of the frame run, and holds the size the element had when it was asked for
    /// until then.
    pub fn follow_size(&mut self, element: ElementId) -> Signal<Size> {
        self.surface.follow_size(self.runtime, element)
    }

    /// A signal that follows the states of an element of the surface from frame to frame: those
    /// the input sets, as the focus and the pointer over it, among them. It learns them at the
    /// start of a frame, before the effects of the frame run and the tree is styled.
    pub fn follow_states(&mut self, element: ElementId) -> Signal<States> {
        self.surface.follow_states(self.runtime, element)
    }

    /// Creates one line of text the user edits, which shows `placeholder` while it is empty,
    /// and builds on it.
    pub fn text_input(&mut self, placeholder: impl Into<Property<String>>) -> ElementBuilder<'_, 'a> {
        self.edited_text(Role::TextInput, placeholder.into())
    }

    /// Creates text the user edits in lines, which shows `placeholder` while it is empty, and
    /// builds on it.
    pub fn text_area(&mut self, placeholder: impl Into<Property<String>>) -> ElementBuilder<'_, 'a> {
        self.edited_text(Role::TextArea, placeholder.into())
    }

    fn edited_text(&mut self, role: Role, placeholder: Property<String>) -> ElementBuilder<'_, 'a> {
        let element = self.surface.tree.create(role);
        let mut text = self.build(element);
        text.bind(placeholder, |tree, element, placeholder| {
            tree.set_placeholder(element, placeholder);
        });
        text
    }

    /// Creates an icon of the kit and builds on it.
    pub fn kit_icon(&mut self, icon: KitIcon) -> ElementBuilder<'_, 'a> {
        let element = self.surface.tree.create(Role::Icon);
        self.surface.show_kit_icon(element, icon);
        self.build(element)
    }

    /// Creates an element that shows an icon the application added to the renderer of its host,
    /// and builds on it.
    pub fn icon(&mut self, icon: IconId) -> ElementBuilder<'_, 'a> {
        let element = self.surface.tree.create(Role::Icon);
        self.surface.tree.set_icon(element, icon);
        self.build(element)
    }

    /// Creates an element that shows the picture `image` names and builds on it: the host gives
    /// it the natural size of the picture once it is decoded. Another picture written to
    /// `image` waits for its own size.
    pub fn image(&mut self, image: impl Into<Property<ImageId>>) -> ElementBuilder<'_, 'a> {
        let element = self.surface.tree.create(Role::Image);
        let mut builder = self.build(element);
        builder.bind(image.into(), |tree, element, image| {
            if tree.image(element) != Some(*image) {
                tree.set_image(element, *image, None);
            }
        });
        builder
    }

    /// Creates an element that shows the frames of the stream `video` names and builds on it:
    /// the host gives it the size of the frame it shows, and nothing before the first. Another
    /// stream written to `video` waits for a frame of its own.
    pub fn video(&mut self, video: impl Into<Property<VideoId>>) -> ElementBuilder<'_, 'a> {
        let element = self.surface.tree.create(Role::Video);
        let mut builder = self.build(element);
        builder.bind(video.into(), |tree, element, video| tree.set_video(element, *video));
        builder
    }

    /// Creates a canvas the application draws `canvas` into and builds on it: the kit lays it
    /// out, clips it and hands its content box to the painter of the host in paint order.
    /// Another canvas written to `canvas` is drawn in its place.
    pub fn canvas(&mut self, canvas: impl Into<Property<CanvasId>>) -> ElementBuilder<'_, 'a> {
        let element = self.surface.tree.create(Role::Canvas);
        let mut builder = self.build(element);
        builder.bind(canvas.into(), |tree, element, canvas| tree.set_canvas(element, *canvas));
        builder
    }

    /// Builds on the root of the surface: what a component gives the root holds for the whole
    /// surface.
    pub fn surface_root(&mut self) -> ElementBuilder<'_, 'a> {
        let root = self.surface.tree.root();
        self.build(root)
    }

    /// Builds on an element that exists already.
    pub fn build(&mut self, element: ElementId) -> ElementBuilder<'_, 'a> {
        ElementBuilder { mount: self, element }
    }

    /// An effect that is handed the tree of the surface itself: it reads signals and drives
    /// elements directly, with no property binding in between. It runs in the next flush and
    /// again after a value it read changed.
    pub fn effect(&mut self, mut run: impl FnMut(&mut Runtime<Surfaces>, &mut ElementTree) + 'static) -> Effect {
        let surface = self.surface_id;
        self.runtime.effect(move |runtime, surfaces: &mut Surfaces| {
            run(runtime, &mut surfaces.surface_mut(surface).tree);
        })
    }
}
