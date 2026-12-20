fn grid_line(position: f32, period: f32) -> f32 {
    let thickness = max(1.0, dpi_scale() * 0.85);
    return max(0.0,1.0-abs(position - round(position))*(period / thickness));
}

fn frequency_grid(x: f32, pixels: f32) -> f32 {
    if p.axis.x == 0.0 {
        return grid_line(x*8.0,pixels*0.125);
    }
    let decades = log2(p.axis.y/p.axis.x) / log2(10.0);
    let phase = log2(frequency(x)) / log2(10.0);
    let scale = pixels / decades;
    let major = grid_line(phase,scale);
    let minor = max(grid_line(phase-0.30103,scale),grid_line(phase-0.69897,scale));
    return max(major,minor*0.5);
}

fn grid(uv: vec2f, plot: u32) -> vec3f {
    if plot == 2u && p.options.w != 0u {
        return select(ribbon_bg, theme_meter_bg(), p.options.w >= 4u);
    }
    let strip_mode = p.options.w >= 4u;
    let size = p.size[plot].xy;
    var vertical = grid_line(uv.x*8.0,size.x/8.0);
    var horizontal = grid_line(uv.y*4.0,size.y/4.0);
    if plot == 0u {
        vertical = frequency_grid(uv.x,size.x);
        let amplitude = mix(p.db.x,p.db.y,uv.y);
        horizontal = grid_line(amplitude/12.0,12.0*size.y/(p.db.y-p.db.x));
    } else if plot == 3u {
        let point = (uv-0.5)*size;
        let radius = max(1.0,min(size.x,size.y)*0.5-4.0*max(1.0,dpi_scale()));
        let distance = abs(point.x)+abs(point.y);
        let inside = 1.0-smoothstep(radius,radius+1.0,distance);
        vertical = line(min(abs(point.x),abs(point.y)))*inside;
        horizontal = line(abs(point.x)-abs(point.y))*0.35*inside;
        horizontal += line((distance-radius)*0.70710678);
    } else if plot == 5u {
        let bottom = select(-60.0,-24.0,uv.x >= 6.0/7.0);
        let level = mix(bottom,6.0,uv.y);
        horizontal = grid_line(level/6.0,6.0*size.y/(6.0-bottom));
        vertical = grid_line(uv.x*7.0,size.x/7.0);
    } else {
        let rows = select(1.0,3.0,plot == 2u && p.options.z != 0u);
        horizontal = max(grid_line(uv.y*rows, size.y/rows),1.45*grid_line(uv.y*rows-0.5,size.y/rows));
    }
    if strip_mode {
        return theme_meter_bg() + theme_accent() * 0.13 * max(vertical, horizontal) * 0.7;
    }
    return base + vec3f(0.015,0.024,0.035)*uv.y + vec3f(0.085,0.115,0.145)*max(vertical,horizontal);
}
