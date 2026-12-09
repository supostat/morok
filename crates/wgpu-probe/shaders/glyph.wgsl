
// The glyphs of `glyph.metal`, function by function.

struct GlyphInstance {
    bounds: vec4f,
    color: vec4f,
    atlas_origin: vec2f,
    clips_start: u32,
    clips_count: u32,
    is_color: u32,
    transform: u32,
    padding: array<u32, 2>,
}

struct GlyphVaryings {
    @builtin(position) position: vec4f,
    @location(0) texel: vec2f,
    @location(1) @interpolate(flat) instance: u32,
}

@group(0) @binding(4) var<storage, read> instances: array<GlyphInstance>;
@group(1) @binding(0) var atlas: texture_2d<f32>;

@vertex
fn glyph_vertex(@builtin(vertex_index) vertex_id: u32, @builtin(instance_index) instance_id: u32) -> GlyphVaryings {
    let instance = instances[instance_id];
    let transform = transforms[instance.transform];
    let corner = vec2f(f32(vertex_id & 1u), f32(vertex_id >> 1u));
    let local_point = instance.bounds.xy + corner * instance.bounds.zw;
    let surface_point = transform_point(transform.forward_linear, transform.forward_offset, local_point);

    var varyings: GlyphVaryings;
    varyings.position = clip_position(surface_point, frame);
    varyings.texel = instance.atlas_origin + corner * instance.bounds.zw * frame.scale;
    varyings.instance = instance_id;
    return varyings;
}

@fragment
fn glyph_fragment(varyings: GlyphVaryings) -> @location(0) vec4f {
    let instance = instances[varyings.instance];
    let stored = textureLoad(atlas, vec2u(floor(varyings.texel)), 0);
    var color = select(instance.color * stored.r, stored * instance.color.a, instance.is_color != 0u);
    let on_surface = surface_point_of(varyings.position.xy, frame);
    for (var index = 0u; index < instance.clips_count; index++) {
        color *= clip_coverage(on_surface, clips[instance.clips_start + index], frame.scale);
    }
    return color;
}
