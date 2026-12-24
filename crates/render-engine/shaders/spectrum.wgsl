fn stroke(in: Plot, endpoints: vec2f, size: vec2f) -> f32 {
    let span = max(0.5,(in.span_info.z-in.span_info.y)*size.x);
    let slope = abs(endpoints.y-endpoints.x)*size.y/span;
    let y = mix(endpoints.x,endpoints.y,in.local.x);
    return line((in.uv.y-y)*size.y*inverseSqrt(1.0+slope*slope));
}

fn spectrum(in: Plot) -> vec4f {
    let size = p.size[0].xy;
    let show_side = (p.options.y & 1u) != 0u;
    let spec_mode = (p.options.y >> 1u) & 3u;
    let bar_opacity = f32(p.options.y >> 16u) / 1000.0;
    let y = mix(in.values.x,in.values.y,in.local.x);
    let side_y = mix(in.values.z,in.values.w,in.local.x);

    let energy = saturate(select(y,max(y,side_y),show_side));
    let bar_col = sample_lut(energy);
    // Keep silent frequency bins transparent so the grid stays clear behind the bars.
    let bar_alpha = bar_opacity * smoothstep(0.0,0.92,energy) * (0.35 + 0.65 * energy);
    if spec_mode == 1u {
        return meter_color(bar_col,bar_alpha);
    }

    let edge = stroke(in,in.values.xy,size);
    let fill = (1.0-smoothstep(-1.0,1.0,(in.uv.y-y)*size.y))*(0.08+in.uv.y*0.42);
    var hold = 0.0;
    if show_side {
        hold = 0.83*stroke(in,in.values.zw,size);
    }
    let base_line = select(aqua, theme_accent(), p.options.w >= 4u);
    let fill_col = select(vec3f(0.13,0.76,0.75), theme_accent() * 0.65, p.options.w >= 4u);
    let base_side = select(amber, mix(theme_accent(), vec3f(1.0), 0.55), p.options.w >= 4u);
    if spec_mode == 0u {
        let color = mix(mix(fill_col,base_line,edge),base_side,hold*(1.0-edge));
        return meter_color(color,max(max(edge,hold),fill));
    }

    // Both mode: glowing Color Bars behind high-contrast Mid and Side FFT traces.
    let fill_alpha = fill * 0.35;
    var alpha = bar_alpha + fill_alpha * (1.0 - bar_alpha);
    var color = select(
        fill_col,
        (bar_col * bar_alpha + fill_col * fill_alpha * (1.0 - bar_alpha)) / max(alpha,1e-5),
        bar_alpha > 0.0
    );
    let side_col = mix(base_side,vec3f(1.0),0.15);
    let line_col = mix(base_line,vec3f(1.0),0.30);
    color = mix(color,side_col,hold);
    alpha = max(alpha,hold);
    color = mix(color,line_col,edge);
    alpha = max(alpha,edge);
    return meter_color(color,alpha);
}
