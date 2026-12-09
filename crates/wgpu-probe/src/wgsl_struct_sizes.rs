use std::collections::HashMap;

use wgpu::naga::TypeInner;
use wgpu::naga::front::wgsl;

use crate::shader_sources;

/// The size in bytes of every structure the shaders declare, as naga lays it out for the GPU.
#[derive(Debug)]
pub(crate) struct WgslStructSizes {
    sizes: HashMap<String, usize>,
}

impl WgslStructSizes {
    /// # Panics
    ///
    /// When a shader is not WGSL naga reads.
    pub(crate) fn of_shaders() -> Self {
        let mut sizes = HashMap::new();
        for source in [shader_sources::RECT, shader_sources::GLYPH] {
            let module = wgsl::parse_str(source)
                .unwrap_or_else(|error| panic!("the shaders of the probe are WGSL naga reads: {error}"));
            for (_, declared) in module.types.iter() {
                if let (Some(name), TypeInner::Struct { span, .. }) = (&declared.name, &declared.inner) {
                    sizes.insert(name.clone(), *span as usize);
                }
            }
        }
        Self { sizes }
    }

    /// # Panics
    ///
    /// When no shader declares the structure.
    pub(crate) fn of(&self, name: &str) -> usize {
        *self
            .sizes
            .get(name)
            .unwrap_or_else(|| panic!("a shader of the probe declares the structure {name}"))
    }
}
