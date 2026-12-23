fn history_bin(row: vec2u, bin: u32) -> f32 {
    if p.tile.y == 1u {
        return textureLoad(history,vec2i(i32(bin),i32(row.x)),i32(row.y),0).x;
    }
    let y = row.x + bin / p.tile.x;
    return textureLoad(history,vec2i(i32(bin % p.tile.x),i32(y)),i32(row.y),0).x;
}

fn spectrogram(uv: vec2f) -> vec3f {
    let size = p.size[1];
    let age = (1.0-uv.x) * p.ring.visible;
    let span = p.ring.visible * size.z;
    var youngest = u32(age);
    var end_age = youngest + 1u;
    // Minification may cover multiple STFT hops in one pixel. Keep the
    // highest value in the footprint, and give discontinuities priority.
    if span > 1.0 {
        youngest = u32(max(0.0,age-0.5*span));
        end_age = u32(ceil(age+0.5*span));
    }
    if youngest >= p.ring.valid || p.ring.visible == 0.0 {
        return select(base, theme_meter_bg(), p.options.w >= 4u) + vec3f(0.05)*frequency_grid(uv.y,size.y);
    }
    // Peak-preserving vertical reduction avoids missing narrow tones above
    // the log axis midpoint. Do not include DC on a logarithmic scale.
    let lo = select(0.0,1.0,p.axis.x>0.0);
    let first = clamp(ceil(frequency(uv.y-size.w*0.5)*p.axis.z),lo,p.axis.w);
    let upper = frequency(uv.y+size.w*0.5)*p.axis.z;
    // Include the axis endpoint (Nyquist for linear scale).
    let end = min(p.axis.w+1.0,select(ceil(upper),floor(p.axis.y*p.axis.z+0.0005)+1.0,uv.y+size.w>=1.0));
    let center = clamp(frequency(uv.y)*p.axis.z,lo,p.axis.w);
    var db = -512.0;
    for (var j = youngest; j < min(end_age,p.ring.valid); j++) {
        let column = (p.ring.head+p.ring.capacity-1u-j) % p.ring.capacity;
        let row = vec2u((column%p.tile.z)*p.tile.y,column/p.tile.z);
        if history_bin(row,0u) > 512.0 {
            return mix(base,red,0.44+0.16*step(0.5,fract(uv.y*size.y/9.0)));
        }
        if first >= end {
            db = max(db,mix(history_bin(row,u32(center)),history_bin(row,u32(ceil(center))),fract(center)));
        } else {
            for(var i=u32(first); i<u32(end); i++) {
                db = max(db,history_bin(row,i));
            }
        }
    }
    let value = saturate(db_height(db))*5.0;
    let idx = min(4u,u32(value));
    return mix(p.lut[idx].rgb,p.lut[idx+1u].rgb,value-f32(idx));
}
