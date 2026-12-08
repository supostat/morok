use std::collections::HashMap;
use std::ptr::{self, NonNull};

use morok_core::{Size, VideoId, VideoStatus};
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::CFRetained;
use objc2_core_video::{CVMetalTextureCache, kCVReturnSuccess};
use objc2_metal::{MTLAllocation, MTLDevice, MTLResidencySet, MTLResidencySetDescriptor};

use crate::media::frame_texture::FrameTexture;
use crate::media::video_frame::VideoFrame;
use crate::render::frame_clocks::FrameClocks;
use crate::render::resident_texture::ResidentTexture;
use crate::render::retired_textures::RetiredTextures;
use crate::render::shared_residency_set::SharedResidencySet;
use crate::render::shared_texture_cache::SharedTextureCache;
use crate::video_statistics::VideoStatistics;

/// One stream of video frames: the frame it shows and whether it runs.
#[derive(Debug)]
struct Stream {
    shown: Option<FrameTexture>,
    /// The frames the stream was given so far.
    serial: u64,
    is_running: bool,
}

/// The streams of video frames of a renderer: each shows the last frame it was given, mapped
/// by Core Video to a texture over the surface of the frame. The textures live in a residency
/// set of their own that every command buffer of the renderer uses; one replaced or released
/// leaves it once the frames that may read it have finished.
#[derive(Debug)]
pub(crate) struct VideoTextures {
    cache: SharedTextureCache,
    residency_set: SharedResidencySet,
    streams: HashMap<VideoId, Stream>,
    retired: RetiredTextures<FrameTexture>,
    next_id: u32,
}

impl VideoTextures {
    pub(crate) fn new(device: &ProtocolObject<dyn MTLDevice>, frame_clocks: FrameClocks) -> Self {
        let mut created: *mut CVMetalTextureCache = ptr::null_mut();
        // SAFETY: no attributes are given, and the cache is written to a local pointer.
        let result = unsafe { CVMetalTextureCache::create(None, None, device, None, NonNull::from(&mut created)) };
        assert!(
            result == kCVReturnSuccess,
            "Core Video makes a texture cache for the device: error {result}"
        );
        let created = NonNull::new(created).expect("Core Video returns the cache it made");
        // SAFETY: a cache Core Video creates is handed over with one reference, which is ours.
        let cache = unsafe { CFRetained::from_raw(created) };
        let residency_set = device
            .newResidencySetWithDescriptor_error(&MTLResidencySetDescriptor::new())
            .unwrap_or_else(|error| panic!("Metal creates a residency set: {}", error.localizedDescription()));
        Self {
            cache: SharedTextureCache(cache),
            residency_set: SharedResidencySet(residency_set),
            streams: HashMap::new(),
            retired: RetiredTextures::new(frame_clocks),
            next_id: 0,
        }
    }

    /// Opens a stream that waits for its first frame, paused.
    pub(crate) fn add(&mut self) -> VideoId {
        let video = VideoId(self.next_id);
        self.next_id += 1;
        self.streams.insert(
            video,
            Stream {
                shown: None,
                serial: 0,
                is_running: false,
            },
        );
        video
    }

    /// Shows the frame in the stream; the frame it showed before retires.
    ///
    /// # Panics
    ///
    /// When the stream is not open.
    pub(crate) fn show(&mut self, video: VideoId, frame: VideoFrame) {
        let stream = self
            .streams
            .get_mut(&video)
            .unwrap_or_else(|| panic!("{video:?} is open when it is given a frame"));
        let texture = FrameTexture::map(&self.cache.0, frame);
        self.residency_set
            .0
            .addAllocation(ProtocolObject::<dyn MTLAllocation>::from_ref(texture.texture()));
        self.residency_set.0.commit();
        stream.serial += 1;
        if let Some(replaced) = stream.shown.replace(texture) {
            let bytes = replaced.bytes();
            self.retired.retire(replaced, bytes);
        }
        self.retired.release_finished(&self.residency_set.0);
    }

    /// # Panics
    ///
    /// When the stream is not open.
    pub(crate) fn set_running(&mut self, video: VideoId, is_running: bool) {
        self.streams
            .get_mut(&video)
            .unwrap_or_else(|| panic!("{video:?} is open when it starts or stops"))
            .is_running = is_running;
    }

    /// Closes the stream: the frame it shows retires.
    pub(crate) fn release(&mut self, video: VideoId) {
        if let Some(shown) = self.streams.remove(&video).and_then(|stream| stream.shown) {
            let bytes = shown.bytes();
            self.retired.retire(shown, bytes);
        }
        self.retired.release_finished(&self.residency_set.0);
    }

    /// What the stream shows, or none for a stream never opened or released.
    pub(crate) fn status(&self, video: VideoId) -> Option<VideoStatus> {
        let stream = self.streams.get(&video)?;
        Some(match &stream.shown {
            None => VideoStatus::Waiting {
                is_running: stream.is_running,
            },
            Some(shown) => VideoStatus::Showing {
                size: Size {
                    width: shown.width() as f32,
                    height: shown.height() as f32,
                },
                serial: stream.serial,
                is_running: stream.is_running,
            },
        })
    }

    /// Whether the stream was opened, released or not.
    pub(crate) fn gave_out(&self, video: VideoId) -> bool {
        video.0 < self.next_id
    }

    /// The frame the stream shows; none before its first frame and once it is released.
    pub(crate) fn frame(&self, video: VideoId) -> Option<&FrameTexture> {
        self.streams.get(&video)?.shown.as_ref()
    }

    /// From here on a frame of a surface reads the frames the streams show. Frames retired
    /// whose readers have finished leave the GPU now, and the cache recycles what it can.
    pub(crate) fn begin_frame(&mut self) {
        self.retired.release_finished(&self.residency_set.0);
        self.cache.0.flush(0);
    }

    /// The set every command buffer that may draw a video uses.
    pub(crate) fn residency_set(&self) -> &ProtocolObject<dyn MTLResidencySet> {
        &self.residency_set.0
    }

    pub(crate) fn statistics(&self) -> VideoStatistics {
        VideoStatistics {
            shown_frames: self.streams.values().filter(|stream| stream.shown.is_some()).count(),
            retired_frames: self.retired.count(),
            resident_textures: self.residency_set.0.allocationCount(),
        }
    }
}
