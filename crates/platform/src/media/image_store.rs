use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use morok_core::ImageId;

use crate::media::bgra_pixels::BgraPixels;
use crate::media::image_decoder::decode;

/// What the store knows of one image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImageState {
    /// The decoder has not finished.
    Decoding,
    /// The data is not an image the system reads.
    Unreadable,
    Decoded(Arc<BgraPixels>),
}

/// The images of a renderer: handed in encoded and decoded on a thread of their own, or handed
/// in decoded, and kept decoded for the GPU to take until they are released. Any thread may ask
/// about an image.
#[derive(Debug, Default)]
pub(crate) struct ImageStore {
    images: Arc<Mutex<HashMap<ImageId, ImageState>>>,
    next_id: u32,
}

impl ImageStore {
    /// Takes the encoded bytes and starts decoding them; the image is `Decoding` until then.
    pub(crate) fn add(&mut self, encoded: Vec<u8>) -> ImageId {
        let id = self.add_state(ImageState::Decoding);
        let images = Arc::clone(&self.images);
        thread::Builder::new()
            .name(format!("morok image {}", id.0))
            .spawn(move || {
                let state =
                    decode(&encoded).map_or(ImageState::Unreadable, |decoded| ImageState::Decoded(Arc::new(decoded)));
                let mut images = images.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(still_held) = images.get_mut(&id) {
                    *still_held = state;
                }
            })
            .expect("a thread decodes the image");
        id
    }

    /// Takes pixels decoded already.
    pub(crate) fn add_decoded(&mut self, pixels: BgraPixels) -> ImageId {
        self.add_state(ImageState::Decoded(Arc::new(pixels)))
    }

    /// Forgets the image; a decoder that finishes later drops what it decoded.
    pub(crate) fn release(&mut self, image: ImageId) {
        self.lock().remove(&image);
    }

    /// The state of the image, or none for an id the store never gave out or released.
    pub(crate) fn state(&self, image: ImageId) -> Option<ImageState> {
        self.lock().get(&image).cloned()
    }

    /// Whether the store gave the id out, released or not.
    pub(crate) fn gave_out(&self, image: ImageId) -> bool {
        image.0 < self.next_id
    }

    fn add_state(&mut self, state: ImageState) -> ImageId {
        let id = ImageId(self.next_id);
        self.next_id += 1;
        self.lock().insert(id, state);
        id
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<ImageId, ImageState>> {
        self.images.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
