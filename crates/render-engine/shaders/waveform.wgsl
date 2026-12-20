// One continuous envelope. Hue comes from low/mid/high shares at the
// same point in audio time. Changing palettes needs only a uniform update.
fn ribbon(in: Plot) -> vec4f {
    let size = p.size[2];
    let ends = in.values.xy;
    let y = in.uv.y;
    let limits = vec2f(min(0.5,ends.x),max(0.5,ends.y));
    let dist = max(limits.x-y,y-limits.y) * size.y;
    let radius = max(size.w,max(0.5-limits.x,limits.y-0.5));
    let center = 1.0-saturate(abs(y-0.5)/radius);
    let weight = in.values.zw;
    let mid_share = max(0.0, 1.0 - weight.x - weight.y);

    var bg = ribbon_bg;
    var hue = vec3f(1.0);
    var core_boost = 0.18;

    if p.options.w == 4u {
        // Authentic MiniMeters Multi-Band Direct look: hot pink/coral bass,
        // vibrant electric sky-blue mids, bright magenta/violet/white highs.
        bg = theme_meter_bg();
        let bass = vec3f(1.00, 0.23, 0.44);
        let mids = vec3f(0.24, 0.65, 1.00);
        let treble = vec3f(0.92, 0.46, 1.00);
        hue = bass * weight.x + mids * mid_share + treble * weight.y;
        // Boost saturation/punch on transients
        hue = saturate(hue * 1.12);
        core_boost = 0.42;
    } else if p.options.w == 5u {
        // Static theme color
        bg = theme_meter_bg();
        hue = theme_accent();
        core_boost = 0.22;
    } else if p.options.w == 6u {
        // Color Map mode: spectral centroid + amplitude mapped through active LUT
        bg = theme_meter_bg();
        let spectral = saturate(0.18 * weight.x + 0.55 * mid_share + 0.95 * weight.y);
        let amp = saturate(radius * 2.0);
        hue = sample_lut(mix(spectral, amp, 0.35));
        core_boost = 0.18;
    } else {
        var bass = vec3f(1.00,0.22,0.43);
        var mids = vec3f(0.59,0.52,1.00);
        var treble = vec3f(0.16,0.95,0.96);
        if p.options.w == 2u {
            bass = vec3f(0.98,0.16,0.34);
            mids = vec3f(1.00,0.48,0.29);
            treble = vec3f(1.00,0.89,0.54);
        } else if p.options.w == 3u {
            bass = vec3f(0.42,0.34,1.00);
            mids = vec3f(0.20,0.72,1.00);
            treble = vec3f(0.61,1.00,0.91);
        }
        hue = bass * weight.x + mids * mid_share + treble * weight.y;
    }

    // A softer fill under one-sided spans keeps bass oscillations easy to
    // follow. The full-strength contour is still the actual min/max signal.
    let d = max(1.0, dpi_scale());
    let contour = 1.0-smoothstep(0.0,2.0*d,max(ends.x-y,y-ends.y)*size.y);
    let core = mix(hue,vec3f(1.0),core_boost*center*center);
    let brightness = 0.06 + 0.94*smoothstep(0.0,1.7*d,(limits.y-limits.x)*size.y);
    let edge = 1.0-smoothstep(-0.48*d,0.68*d,dist);
    let glow = 0.12*(1.0-smoothstep(0.0,2.5*d,dist));
    let coverage = mix(glow,0.52+0.48*contour,edge)*brightness;
    return meter_color(mix(bg,core,coverage),1.0);
}

fn waveform(in: Plot) -> vec4f {
    if p.options.w != 0u { return ribbon(in); }
    let span = in.values.xy;
    let dist = max(span.x - in.uv.y, in.uv.y - span.y)*p.size[2].y;
    var color = aqua;
    if in.span_info.w == 1.0 { color = amber; }
    if in.span_info.w == 3.0 { color = violet; }
    if max(-in.values.z,in.values.w) >= 1.0 && dist >= -2.0 { color = red; }
    let center = 0.5*(span.x+span.y);
    let weight = abs(in.uv.y-center)/max((span.y-span.x)*0.5,p.size[2].w);
    return meter_color(color*(0.80+weight*0.20),1.0-smoothstep(0.0,1.0,dist));
}

fn levels(in: Plot) -> vec4f {
    let bottom = select(-60.0,-24.0,in.span_info.w == 6.0);
    let level = mix(bottom,6.0,in.uv.y);
    let dist = (level - in.values.x)*p.size[5].y/(6.0-bottom);
    let alpha = 1.0-smoothstep(-0.5,0.5,dist);
    var color = mix(aqua,amber,smoothstep(-12.0,-3.0,level));
    color = mix(color,red,smoothstep(-1.0,0.0,level));
    if in.span_info.w >= 3.0 && in.span_info.w <= 5.0 { color = mix(violet,aqua,in.uv.y); }
    if in.values.y > 0.0 && in.uv.y > 0.96 { return meter_color(red,1.0); }
    return meter_color(color,alpha*(0.65+0.32*in.uv.y));
}
