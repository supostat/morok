use objc2::runtime::ProtocolObject;
use objc2_metal::MTLTexture;

/// A texture a residency set holds, with whatever must live as long as the GPU may read it.
pub(crate) trait ResidentTexture {
    fn texture(&self) -> &ProtocolObject<dyn MTLTexture>;
}
