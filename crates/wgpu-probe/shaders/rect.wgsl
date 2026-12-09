
// The rectangles of `rect.metal`, function by function.

struct RectInstance {
    bounds: vec4f,
    outer: RoundedRect,
    inner: RoundedRect,
    colors: array<vec4f, 4>,
    parameters: vec4f,
    kind: u32,
    gradient_stops_start: u32,
    gradient_stops_count: u32,
    clips_start: u32,
    clips_count: u32,
    transform: u32,
    padding: array<u32, 2>,
}

struct GradientStop {
    color: vec4f,
    offset: f32,
    padding: array<f32, 3>,
}

const KIND_FILL: u32 = 0u;
const KIND_LINEAR_GRADIENT: u32 = 1u;
const KIND_RADIAL_GRADIENT: u32 = 2u;
const KIND_BORDER: u32 = 3u;
const KIND_SHADOW: u32 = 4u;
const KIND_INSET_SHADOW: u32 = 5u;
const KIND_BOX: u32 = 6u;
const KIND_RING_SECTOR: u32 = 7u;

const MINIMUM_BLUR_DEVIATION: f32 = 0.01;
const BLUR_ROW_SAMPLES: u32 = 6u;
const PI: f32 = 3.14159265358979;
const SQRT1_2: f32 = 0.70710678118654752;

@group(0) @binding(0) var<storage, read> instances: array<RectInstance>;
@group(0) @binding(2) var<storage, read> gradient_stops: array<GradientStop>;

struct RectVaryings {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) instance: u32,
}

@vertex
fn rect_vertex(@builtin(vertex_index) vertex_id: u32, @builtin(instance_index) instance_id: u32) -> RectVaryings {
    let instance = instances[instance_id];
    let transform = transforms[instance.transform];
    let corner = vec2f(f32(vertex_id & 1u), f32(vertex_id >> 1u));
    let local_point = instance.bounds.xy + corner * instance.bounds.zw;
    let surface_point = transform_point(transform.forward_linear, transform.forward_offset, local_point);

    var varyings: RectVaryings;
    varyings.position = clip_position(surface_point, frame);
    varyings.instance = instance_id;
    return varyings;
}

fn gradient_color(along: f32, start: u32, count: u32) -> vec4f {
    var color = gradient_stops[start].color;
    var previous_offset = gradient_stops[start].offset;
    if along <= previous_offset {
        return color;
    }
    for (var index = 1u; index < count; index++) {
        let stop = gradient_stops[start + index];
        if along < stop.offset {
            return mix(color, stop.color, (along - previous_offset) / (stop.offset - previous_offset));
        }
        color = stop.color;
        previous_offset = stop.offset;
    }
    return color;
}

fn point_in_tile(surface_point: vec2f, tile: vec4f) -> vec2f {
    return surface_point - tile.zw * floor((surface_point - tile.xy) / tile.zw);
}

fn linear_gradient_position(tile_point: vec2f, tile: vec4f, parameters: vec4f) -> f32 {
    let from_center = tile_point - (tile.xy + tile.zw * 0.5);
    return dot(from_center, parameters.xy) / parameters.z + 0.5;
}

fn radial_gradient_position(tile_point: vec2f, parameters: vec4f) -> f32 {
    return length((tile_point - parameters.xy) / max(parameters.zw, vec2f(1e-6)));
}

// WGSL has no infinity: where `rect.metal` starts both depths at infinity, a count of the sides
// measured tells the first and the second side apart.
fn border_side_color(surface_point: vec2f, instance: RectInstance, scale: f32) -> vec4f {
    let top = instance.colors[0];
    if all(top == instance.colors[1]) && all(top == instance.colors[2]) && all(top == instance.colors[3]) {
        return top;
    }
    let outer = instance.outer.rect;
    let inner = instance.inner.rect;
    let widths = vec4f(
        inner.y - outer.y,
        outer.x + outer.z - inner.x - inner.z,
        outer.y + outer.w - inner.y - inner.w,
        inner.x - outer.x,
    );
    let depths = vec4f(
        surface_point.y - outer.y,
        outer.x + outer.z - surface_point.x,
        outer.y + outer.w - surface_point.y,
        surface_point.x - outer.x,
    );
    var inward = array<vec2f, 4>(vec2f(0.0, 1.0), vec2f(-1.0, 0.0), vec2f(0.0, -1.0), vec2f(1.0, 0.0));

    var nearest = 0u;
    var second = 0u;
    var nearest_depth = 0.0;
    var second_depth = 0.0;
    var sides_measured = 0u;
    for (var side = 0u; side < 4u; side++) {
        if widths[side] <= 0.0 {
            continue;
        }
        let depth = depths[side] / widths[side];
        if sides_measured == 0u || depth < nearest_depth {
            second = nearest;
            second_depth = nearest_depth;
            nearest = side;
            nearest_depth = depth;
        } else if sides_measured == 1u || depth < second_depth {
            second = side;
            second_depth = depth;
        }
        sides_measured++;
    }
    if sides_measured < 2u {
        return instance.colors[nearest];
    }
    let slope = inward[second] / widths[second] - inward[nearest] / widths[nearest];
    let distance_to_meeting_line = (second_depth - nearest_depth) / length(slope);
    return mix(instance.colors[second], instance.colors[nearest], saturate(0.5 + distance_to_meeting_line * scale));
}

fn gaussian(from_mean: f32, deviation: f32) -> f32 {
    return exp(-(from_mean * from_mean) / (2.0 * deviation * deviation)) / (sqrt(2.0 * PI) * deviation);
}

fn error_function(value: vec2f) -> vec2f {
    let magnitude = abs(value);
    var denominator = 1.0 + (0.278393 + (0.230389 + 0.078108 * (magnitude * magnitude)) * magnitude) * magnitude;
    denominator *= denominator;
    return sign(value) * (1.0 - 1.0 / (denominator * denominator));
}

fn blurred_row_coverage(horizontal: f32, row: f32, deviation: f32, half_size: vec2f, radii: vec4f) -> f32 {
    let radius = select(radii.wz, radii.xy, row < 0.0);
    let into_corner = min(half_size.y - radius - abs(row), vec2f(0.0));
    let half_width = half_size.x - radius + sqrt(max(radius * radius - into_corner * into_corner, vec2f(0.0)));
    let integral = 0.5 + 0.5 * error_function(
        (horizontal + vec2f(-half_width.y, half_width.x)) * (SQRT1_2 / deviation)
    );
    return integral.y - integral.x;
}

fn blurred_rounded_rect_coverage(surface_point: vec2f, shape: RoundedRect, deviation: f32, scale: f32) -> f32 {
    if deviation < MINIMUM_BLUR_DEVIATION {
        return rounded_rect_coverage(surface_point, shape, scale);
    }
    let half_size = shape.rect.zw * 0.5;
    let from_center = surface_point - (shape.rect.xy + half_size);
    let reach = 3.0 * deviation;
    let first_row = clamp(-reach, from_center.y - half_size.y, from_center.y + half_size.y);
    let last_row = clamp(reach, from_center.y - half_size.y, from_center.y + half_size.y);
    let row_step = (last_row - first_row) / f32(BLUR_ROW_SAMPLES);
    var offset = first_row + row_step * 0.5;
    var coverage = 0.0;
    for (var row_sample = 0u; row_sample < BLUR_ROW_SAMPLES; row_sample++) {
        coverage += blurred_row_coverage(from_center.x, from_center.y - offset, deviation, half_size, shape.horizontal_radii)
            * gaussian(offset, deviation) * row_step;
        offset += row_step;
    }
    return saturate(coverage);
}

fn ring_sector_distance(surface_point: vec2f, center: vec2f, ring: vec4f) -> f32 {
    let offset = surface_point - center;
    let radius = length(offset);
    let from_ring = max(radius - ring.y, ring.x - radius);
    let half_span = (ring.w - ring.z) * 0.5;
    if half_span >= PI {
        return from_ring;
    }
    let middle = (ring.z + ring.w) * 0.5;
    let in_wedge = vec2f(
        abs(offset.x * sin(middle) - offset.y * cos(middle)),
        offset.x * cos(middle) + offset.y * sin(middle),
    );
    let edge = vec2f(sin(half_span), cos(half_span));
    let to_edge = length(in_wedge - edge * max(dot(in_wedge, edge), 0.0));
    let beyond_edge = edge.y * in_wedge.x - edge.x * in_wedge.y;
    let from_wedge = select(-to_edge, to_edge, beyond_edge > 0.0);
    return max(from_ring, from_wedge);
}

@fragment
fn rect_fragment(varyings: RectVaryings) -> @location(0) vec4f {
    let instance = instances[varyings.instance];
    let transform = transforms[instance.transform];
    let on_surface = surface_point_of(varyings.position.xy, frame);
    let scale = frame.scale * transform.scale_factor;
    let surface_point = transform_point(transform.inverse_linear, transform.inverse_offset, on_surface);

    var color: vec4f;
    switch instance.kind {
        case KIND_FILL: {
            color = instance.colors[0] * rounded_rect_coverage(surface_point, instance.outer, scale);
        }
        case KIND_LINEAR_GRADIENT, KIND_RADIAL_GRADIENT: {
            let tile = instance.inner.rect;
            let tile_point = point_in_tile(surface_point, tile);
            var along: f32;
            if instance.kind == KIND_LINEAR_GRADIENT {
                along = linear_gradient_position(tile_point, tile, instance.parameters);
            } else {
                along = radial_gradient_position(tile_point, instance.parameters);
            }
            color = gradient_color(along, instance.gradient_stops_start, instance.gradient_stops_count)
                * rounded_rect_coverage(surface_point, instance.outer, scale);
        }
        case KIND_BORDER: {
            let ring = min(
                rounded_rect_coverage(surface_point, instance.outer, scale),
                1.0 - rounded_rect_coverage(surface_point, instance.inner, scale),
            );
            color = border_side_color(surface_point, instance, scale) * ring;
        }
        case KIND_BOX: {
            let outer = rounded_rect_coverage(surface_point, instance.outer, scale);
            let ring = min(outer, 1.0 - rounded_rect_coverage(surface_point, instance.inner, scale));
            let fill = instance.parameters * outer;
            let border = border_side_color(surface_point, instance, scale) * ring;
            color = border + fill * (1.0 - border.a);
        }
        case KIND_SHADOW: {
            let shadow = blurred_rounded_rect_coverage(surface_point, instance.outer, instance.parameters.x, scale);
            color = instance.colors[0] * shadow * (1.0 - rounded_rect_coverage(surface_point, instance.inner, scale));
        }
        case KIND_INSET_SHADOW: {
            let light = blurred_rounded_rect_coverage(surface_point, instance.outer, instance.parameters.x, scale);
            color = instance.colors[0] * (1.0 - light) * rounded_rect_coverage(surface_point, instance.inner, scale);
        }
        case KIND_RING_SECTOR: {
            let center = instance.outer.rect.xy + instance.outer.rect.zw * 0.5;
            color = instance.colors[0] * edge_coverage(ring_sector_distance(surface_point, center, instance.parameters), scale);
        }
        default: {
            color = vec4f(0.0);
        }
    }

    for (var index = 0u; index < instance.clips_count; index++) {
        color *= clip_coverage(on_surface, clips[instance.clips_start + index], frame.scale);
    }
    return color;
}
