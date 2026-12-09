// What both pipelines share, as `shapes.metal` has it. Each structure keeps the layout of its MSL
// twin byte for byte: the replay holds its size against the stride of the captured buffer.

struct RoundedRect {
    rect: vec4f,
    horizontal_radii: vec4f,
    vertical_radii: vec4f,
}

struct FrameUniforms {
    viewport_size: vec2f,
    scale: f32,
    padding: f32,
    origin: vec2f,
    target_size: vec2f,
}

struct TransformEntry {
    forward_linear: vec4f,
    forward_offset: vec2f,
    padding_forward: vec2f,
    inverse_linear: vec4f,
    inverse_offset: vec2f,
    scale_factor: f32,
    padding_inverse: f32,
}

struct ClipShape {
    shape: RoundedRect,
    transform: u32,
    padding: array<u32, 3>,
}

// The bindings keep the buffer indices of the Metal argument table.
@group(0) @binding(1) var<uniform> frame: FrameUniforms;
@group(0) @binding(3) var<storage, read> clips: array<ClipShape>;
@group(0) @binding(5) var<storage, read> transforms: array<TransformEntry>;

fn transform_point(linear: vec4f, offset: vec2f, point: vec2f) -> vec2f {
    return vec2f(linear.x * point.x + linear.z * point.y + offset.x, linear.y * point.x + linear.w * point.y + offset.y);
}

fn clip_position(surface_point: vec2f, frame: FrameUniforms) -> vec4f {
    let in_target = surface_point * frame.scale - frame.origin;
    let normalized = in_target / frame.target_size * 2.0 - 1.0;
    return vec4f(normalized.x, -normalized.y, 0.0, 1.0);
}

fn surface_point_of(position: vec2f, frame: FrameUniforms) -> vec2f {
    return (position + frame.origin) / frame.scale;
}

fn rounded_rect_distance(surface_point: vec2f, shape: RoundedRect) -> f32 {
    let half_size = shape.rect.zw * 0.5;
    let from_center = surface_point - (shape.rect.xy + half_size);
    let corner = select(select(0u, 1u, from_center.x > 0.0), select(3u, 2u, from_center.x > 0.0), from_center.y > 0.0);
    let radius = vec2f(shape.horizontal_radii[corner], shape.vertical_radii[corner]);
    let from_edges = abs(from_center) - half_size;
    let from_ellipse_center = from_edges + radius;
    if radius.x <= 0.0 || radius.y <= 0.0 || from_ellipse_center.x <= 0.0 || from_ellipse_center.y <= 0.0 {
        return min(max(from_edges.x, from_edges.y), 0.0) + length(max(from_edges, vec2f(0.0)));
    }
    let unit = from_ellipse_center / radius;
    let level = length(unit);
    return (level - 1.0) * level / length(unit / radius);
}

fn edge_coverage(distance_to_edge: f32, scale: f32) -> f32 {
    return saturate(0.5 - distance_to_edge * scale);
}

fn rounded_rect_coverage(surface_point: vec2f, shape: RoundedRect, scale: f32) -> f32 {
    return edge_coverage(rounded_rect_distance(surface_point, shape), scale);
}

fn clip_coverage(surface_point: vec2f, clip: ClipShape, scale: f32) -> f32 {
    let transform = transforms[clip.transform];
    let local_point = transform_point(transform.inverse_linear, transform.inverse_offset, surface_point);
    return rounded_rect_coverage(local_point, clip.shape, scale * transform.scale_factor);
}
