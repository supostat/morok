use std::fmt::{self, Debug, Formatter};
use std::sync::Arc;

use morok_core::ImageId;

use crate::render::renderer::Renderer;

/// A picture the renderer holds for as long as a handle to it lives. A clone is another handle
/// to the same picture; when the last one is dropped the renderer lets the picture go, and an
/// element that still shows its id draws no picture from its next frame on.
#[derive(Clone)]
pub struct Picture {
    owner: Arc<PictureOwner>,
}

impl Picture {
    pub(crate) fn new(renderer: Renderer, image: ImageId) -> Self {
        Self {
            owner: Arc::new(PictureOwner { renderer, image }),
        }
    }

    /// The id an element shows the picture by: an `ImageId` is `Copy`, so any number of
    /// elements in any surface of the renderer show one picture.
    pub fn id(&self) -> ImageId {
        self.owner.image
    }
}

/// Two handles are equal when they hold the same picture.
impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for Picture {}

impl Debug for Picture {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Picture").field(&self.id()).finish()
    }
}

/// What the handles of one picture share: its release.
struct PictureOwner {
    renderer: Renderer,
    image: ImageId,
}

impl Drop for PictureOwner {
    fn drop(&mut self) {
        self.renderer.release_image(self.image);
    }
}
