use objc2_core_foundation::CFRetained;
use objc2_core_video::CVMetalTextureCache;

/// A cache of Core Video textures that several threads may hold.
#[derive(Debug)]
pub(crate) struct SharedTextureCache(pub(crate) CFRetained<CVMetalTextureCache>);

// SAFETY: Core Video lets any thread use a texture cache; its textures are made and flushed
// under the lock around the video textures that own it.
unsafe impl Send for SharedTextureCache {}
