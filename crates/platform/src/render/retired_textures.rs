use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLAllocation, MTLResidencySet};

use crate::render::awaited_frame::AwaitedFrame;
use crate::render::frame_clocks::FrameClocks;
use crate::render::resident_texture::ResidentTexture;

/// A texture let go while frames handed to the GPU may still read it.
#[derive(Debug)]
struct RetiredTexture<Texture> {
    texture: Texture,
    bytes: usize,
    awaited: Vec<AwaitedFrame>,
}

/// The textures a renderer let go: those of pictures and those of the frames of videos. Each
/// leaves its residency set once every frame renderer alive when it was let go has finished the
/// frames it had handed to the GPU by then: with several surfaces, a count of frames alone says
/// nothing of the frames of another surface.
#[derive(Debug)]
pub(crate) struct RetiredTextures<Texture> {
    frame_clocks: FrameClocks,
    textures: Vec<RetiredTexture<Texture>>,
    bytes: usize,
}

impl<Texture: ResidentTexture> RetiredTextures<Texture> {
    pub(crate) fn new(frame_clocks: FrameClocks) -> Self {
        Self {
            frame_clocks,
            textures: Vec::new(),
            bytes: 0,
        }
    }

    /// Keeps the texture until the frames in flight now have finished. A frame that reads it
    /// is handed to the GPU before the texture is let go: the caller holds the lock every frame
    /// holds from encoding to submission.
    pub(crate) fn retire(&mut self, texture: Texture, bytes: usize) {
        self.bytes += bytes;
        self.textures.push(RetiredTexture {
            texture,
            bytes,
            awaited: self.frame_clocks.frames_in_flight(),
        });
    }

    /// Takes the textures whose frames have finished out of the residency set and lets them go.
    pub(crate) fn release_finished(&mut self, residency_set: &ProtocolObject<dyn MTLResidencySet>) {
        let mut released = false;
        self.textures.retain(|retired| {
            let is_read = retired.awaited.iter().any(|awaited| !awaited.has_finished());
            if !is_read {
                residency_set
                    .removeAllocation(ProtocolObject::<dyn MTLAllocation>::from_ref(retired.texture.texture()));
                self.bytes -= retired.bytes;
                released = true;
            }
            is_read
        });
        if released {
            residency_set.commit();
        }
    }

    /// The textures let go that frames in flight may still read.
    pub(crate) fn count(&self) -> usize {
        self.textures.len()
    }

    /// The bytes of the textures let go that frames in flight may still read.
    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }
}
