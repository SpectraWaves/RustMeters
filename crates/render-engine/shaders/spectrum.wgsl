fn stroke(in: Plot, endpoints: vec2f, size: vec2f) -> f32 {
    let span = max(0.5,(in.span_info.z-in.span_info.y)*size.x);
    let slope = abs(endpoints.y-endpoints.x)*size.y/span;
    let y = mix(endpoints.x,endpoints.y,in.local.x);
    return line((in.uv.y-y)*size.y*inverseSqrt(1.0+slope*slope));
}

fn spectrum(in: Plot) -> vec4f {
    let size = p.size[0].xy;
    let y = mix(in.values.x,in.values.y,in.local.x);
    let edge = stroke(in,in.values.xy,size);
    let fill = (1.0-smoothstep(-1.0,1.0,(in.uv.y-y)*size.y))*(0.08+in.uv.y*0.42);
    var hold = 0.0;
    if p.options.y != 0u {
        hold = 0.83*stroke(in,in.values.zw,size)*step(0.0,mix(in.values.z,in.values.w,in.local.x));
    }
    let line_col = select(aqua, theme_accent(), p.options.w >= 4u);
    let fill_col = select(vec3f(0.13,0.76,0.75), theme_accent() * 0.65, p.options.w >= 4u);
    let color = mix(mix(fill_col,line_col,edge),select(amber, mix(theme_accent(), vec3f(1.0), 0.55), p.options.w >= 4u),hold*(1.0-edge));
    return meter_color(color,max(max(edge,hold),fill));
}
