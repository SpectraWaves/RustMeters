fn stereo(in: Plot) -> vec4f {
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
        case 6u: { return spectrum(in); }
        case 8u: { return waveform(in); }
        case 9u: { return stereo(in); }
        case 10u: { return scope(in); }
        case 11u: { return levels(in); }
        default: { return meter_color(grid(in.uv,plot),1.0); }
    }
}
