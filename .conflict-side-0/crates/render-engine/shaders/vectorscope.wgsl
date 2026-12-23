fn stereo(in: Plot) -> vec4f {
    if in.span_info.w > 0.0 {
        let len = in.values.x;
        let radius = in.values.y;
        let along = mix(-radius,len+radius,in.local.x);
        let across = (in.local.y*2.0-1.0)*radius;
        let dist = length(vec2f(along-clamp(along,0.0,len),across))/in.values.z;
        let glow = in.span_info.w == 2.0;
        let core = 1.0-smoothstep(0.12,1.25,dist);
        let halo = select(0.0,0.18*exp(-0.24*dist*dist),glow);
        let intensity = 0.06+0.82*in.span_info.y*in.span_info.y;
        let tint = mix(theme_accent(),vec3f(1.0),select(0.0,0.72*core,glow));
        return meter_color(tint,(core*0.82+halo)*intensity*min(len/in.values.z,1.0));
    }
    let r = length(in.local*2.0-1.0);
    let col = select(aqua, theme_accent(), p.options.w >= 4u);
    return meter_color(col,(1.0-smoothstep(0.15,1.0,r))*(0.23+in.values.z*0.7));
}

// Draw the distance to the complete line segment, including its end caps.
// This keeps steep edges continuous when several samples share one pixel.
fn scope(in: Plot) -> vec4f {
    let size = p.size[4].xy;
    let start = vec2f(in.span_info.y,in.values.x);
    let delta = (vec2f(in.span_info.z,in.values.y)-start)*size;
    let offset = (in.uv-start)*size;
    let fraction = saturate(dot(offset,delta)/max(1e-12,dot(delta,delta)));
    let col = select(vec3f(0.39,0.78,1.0), theme_accent(), p.options.w >= 4u);
    return meter_color(col,line(length(offset-fraction*delta)));
}

@fragment
fn fragment(in: Plot) -> @location(0) vec4f {
    let plot = u32(in.span_info.x);
    switch plot {
        case 1u: { return meter_color(spectrogram(in.uv),1.0); }
        case 3u: {
            if in.span_info.w > 0.0 { return meter_color(theme_meter_bg(),1.0); }
            return meter_color(grid(in.uv,plot),1.0);
        }
        case 6u: { return spectrum(in); }
        case 8u: { return waveform(in); }
        case 9u: { return stereo(in); }
        case 10u: { return scope(in); }
        case 11u: { return levels(in); }
        default: { return meter_color(grid(in.uv,plot),1.0); }
    }
}
