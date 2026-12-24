struct Ring {
    head: u32,
    valid: u32,
    capacity: u32,
    visible: f32,             // requested duration in hops including fractional endpoints
}

struct Params {
    size: array<vec4f, 6>,    // physical width and height, then reciprocals
    axis: vec4f,              // Hz endpoints, bins/Hz, final bin
    db: vec4f,                // floor, ceiling, display gain dB, linear gain
    ring: Ring,
    tile: vec4u,              // width, rows per time slice, slices per layer
    options: vec4u,           // [srgb|dpi*1000<<16, side|spec_mode<<1|bar_alpha*1000<<16, multiband, ribbon]
    lut: array<vec4f, 6>,
}

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var history: texture_2d_array<f32>;

struct Plot {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) local: vec2f,
    @location(2) @interpolate(flat) span_info: vec4f,
    @location(3) @interpolate(flat) values: vec4f,
}

const aqua = vec3f(0.37,0.90,0.80);
const amber = vec3f(1.00,0.72,0.32);
const violet = vec3f(0.72,0.63,0.99);
const red = vec3f(1.00,0.33,0.36);
const base = vec3f(0.035,0.067,0.110);
const ribbon_bg = vec3f(5.0,7.0,10.0)/255.0;

fn theme_accent() -> vec3f {
    return vec3f(p.lut[0].w, p.lut[1].w, p.lut[2].w);
}

fn theme_meter_bg() -> vec3f {
    return vec3f(p.lut[3].w, p.lut[4].w, p.lut[5].w);
}

fn sample_lut(t: f32) -> vec3f {
    let value = saturate(t) * 5.0;
    let idx = min(4u, u32(value));
    return mix(p.lut[idx].rgb, p.lut[idx + 1u].rgb, value - f32(idx));
}

fn db_height(db: f32) -> f32 {
    return (db + p.db.z - p.db.x) / (p.db.y - p.db.x);
}

fn dpi_scale() -> f32 {
    let m = p.options.x >> 16u;
    return select(1.0, f32(m) / 1000.0, m > 0u);
}

fn meter_color(rgb: vec3f, alpha: f32) -> vec4f {
    var c = saturate(rgb);
    if (p.options.x & 1u) != 0u {
        c = select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
    }
    return vec4f(c, saturate(alpha));
}

fn frequency(x: f32) -> f32 {
    if p.axis.x > 0.0 {
        return p.axis.x * pow(p.axis.y / p.axis.x, saturate(x));
    }
    return p.axis.y * saturate(x);
}

fn line(distance: f32) -> f32 {
    let d = max(1.0, dpi_scale());
    let inner = 0.32 * d;
    let outer = inner + 1.13 * max(1.0, d * 0.75);
    return 1.0 - smoothstep(inner, outer, abs(distance));
}

@vertex
fn vertex(@builtin(vertex_index) id: u32, @location(0) span_info: vec4f, @location(1) values: vec4f) -> Plot {
    let corners = array<vec2f,6>(vec2f(0,0),vec2f(1,0),vec2f(0,1),vec2f(0,1),vec2f(1,0),vec2f(1,1));
    let local = corners[id];
    var uv = vec2f(mix(span_info.y,span_info.z,local.x),local.y);
    let plot = u32(span_info.x);
    let size = p.size[plot % 6u];
    let d = max(1.0, dpi_scale());
    var data = values;
    if plot == 6u {
        data = (values + p.db.z - p.db.x) / (p.db.y - p.db.x);
        let show_side = (p.options.y & 1u) != 0u;
        let spec_mode = (p.options.y >> 1u) & 3u;
        let high = select(max(data.x,data.y),max(max(data.x,data.y),max(data.z,data.w)),show_side);
        if spec_mode == 0u {
            uv.y *= saturate(high + 2.0 * d * size.w);
        }
    } else if plot == 8u && p.options.w != 0u {
        let ends = saturate(values.xy * (p.db.w * 0.5) + 0.5);
        let lo = min(0.5,ends.x);
        let hi = max(0.5,ends.y);
        uv.y = mix(lo - 2.5*d*size.w,hi + 2.5*d*size.w,local.y);
        data = vec4f(ends,values.zw);
    } else if plot == 8u {
        let lanes = select(1.0,3.0,span_info.w > 0.0);
        let offset = select(0.0,3.0-span_info.w,span_info.w > 0.0);
        let endpoints = (saturate(values.xy * (p.db.w * 0.5) + 0.5) + offset) / lanes;
        uv.y = mix(endpoints.x - d*size.w,endpoints.y + d*size.w,local.y);
        data = vec4f(endpoints,values.xy);
    } else if plot == 9u && span_info.w > 0.0 {
        // Oriented quads bound the anti-aliased line and its halo in physical pixels.
        let factor = vec2f(span_info.z, 1.0) * (0.25 * max(1.0,min(size.x, size.y)-8.0*d));
        let a = vec2f(values.y-values.x, values.x+values.y) * factor;
        let b = vec2f(values.w-values.z, values.z+values.w) * factor;
        let delta = b-a;
        let len = length(delta);
        let axis = select(vec2f(1.0,0.0), delta/max(len,0.0001), len > 0.0001);
        let radius = select(1.6, 4.5, span_info.w == 2.0) * d;
        let along = mix(-radius, len+radius, local.x);
        let across = (local.y*2.0-1.0)*radius;
        uv = vec2f(0.5) + (a + axis*along + vec2f(-axis.y,axis.x)*across)*size.zw;
        data = vec4f(len, radius, d, 0.0);
    } else if plot == 9u {
        let mid_side = vec2f((values.y - values.x)*span_info.z,values.x + values.y) * 0.25;
        uv = vec2f(0.5) + (mid_side * max(1.0,min(size.x,size.y)-8.0*d) + (local-0.5)*(4.0*d)) * size.zw;
    } else if plot == 10u {
        let ends = clamp(values.xy * (p.db.w * 0.5) + 0.5,vec2f(-1),vec2f(2));
        uv.x += (local.x-0.5)*(4.0*d)*size.z;
        uv.y = mix(min(ends.x,ends.y) - 2.0*d*size.w,max(ends.x,ends.y) + 2.0*d*size.w,local.y);
        data = vec4f(ends,0,0);
    }
    return Plot(vec4f(uv*2.0-1.0,0,1),uv,local,span_info,data);
}
