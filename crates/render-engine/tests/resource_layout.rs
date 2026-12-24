use analysis_engine::{Column, Header, Levels, Snapshot};
use render_engine::{Layout, Meters, Palette, Rect, Scale, View};
use wgpu::{Device, Queue, TextureFormat};

const WIDTH: u32 = 384;
const HEIGHT: u32 = 256;

#[test]
fn axes_round_trip_and_match_nyquist() {
    let log = View::default();
    let x = |hz| log.frequency_x(hz, 48_000);
    assert!((x(200.) - x(100.) - (x(400.) - x(200.))).abs() < 1e-6);
    assert_eq!(log.frequency_range(32_000), [20., 16_000.]);
    assert!(x(0.) < 0.);
    let linear = View {
        scale: Scale::Linear,
        ..log
    };
    assert_eq!(linear.frequency_range(96_000), [0., 48_000.]);
    for view in [linear, log] {
        for i in 0..=100 {
            let u = i as f32 / 100.;
            assert!((view.frequency_x(view.frequency_hz(u, 44_100), 44_100) - u).abs() < 1e-5);
        }
    }
    assert!(
        View {
            gain_db: f32::NAN,
            ..log
        }
        .validate()
        .is_err()
    );
    assert!(
        View {
            history_secs: 31.,
            ..log
        }
        .validate()
        .is_err()
    );
    assert!(
        View {
            color_bars_opacity: 1.5,
            ..log
        }
        .validate()
        .is_err()
    );
}

fn read_image(device: &Device, queue: &Queue, format: TextureFormat, meters: &Meters) -> Vec<u8> {
    let image = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Meter test canvas"),
        format,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Test readback"),
        mapped_at_creation: false,
        size: u64::from(WIDTH * HEIGHT * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
    });
    let view = image.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        meters.draw(&mut pass);
    }
    encoder.copy_texture_to_buffer(
        image.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WIDTH * 4),
                rows_per_image: None,
            },
        },
        image.size(),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let pixels = slice.get_mapped_range().unwrap().to_vec();
    buffer.unmap();
    pixels
}

fn pixel(pixels: &[u8], x: usize, y: usize) -> [u8; 4] {
    let index = 4 * (y * WIDTH as usize + x);
    pixels[index..index + 4].try_into().unwrap()
}

fn exercise(device: &Device, queue: &Queue, format: TextureFormat) {
    let mut meters = Meters::new(device, format);
    let layout = Layout {
        spectrum: Rect::new(0., 0., 128., 128.),
        spectrogram: Rect::new(128., 0., 128., 128.),
        waveform: Rect::new(256., 0., 128., 128.),
        stereo: Rect::new(0., 128., 128., 128.),
        scope: Rect::new(128., 128., 128., 128.),
        levels: Rect::new(256., 128., 128., 128.),
    };
    let mut view = View {
        history_secs: 1.,
        multiband: true,
        ..Default::default()
    };
    let mut col = Column {
        header: Header {
            sample_rate: 48000,
            fft_size: 1024,
            hop_size: 1024,
            ..Default::default()
        },
        db: vec![-95.; 513],
    };
    // 47 visible slots. Wrap a 64-column ring, then skip two columns.
    for i in (0..70).chain([72]) {
        col.header.sequence = i;
        col.header.center_sample = 512 + i * 1024;
        col.db.fill(if i == 26 || i == 72 { -6. } else { -95. });
        meters.push_column(device, queue, &view, &col);
    }
    let s = Snapshot {
        header: col.header,
        raw_db: col.db.clone(),
        smoothed_db: vec![-36.; 513],
        peak_db: vec![-12.; 513],
        mid_db: vec![-36.; 513],
        side_db: vec![-42.; 513],
        waveform: vec![[-1., 1.]; 128],
        secondary: vec![],
        waveform_frames: 48_000,
        bands: std::array::from_fn(|_| vec![[-0.7, 0.8]; 128]),
        scope: vec![0.; 128],
        stereo: vec![[0., 0.]; 128],
        levels: Levels {
            peak_db: -1.,
            rms_db: -6.,
            vu: 1.,
            ..Default::default()
        },
    };
    meters.prepare(device, queue, &view, &layout, Some(&s));
    let before = meters.stats();
    assert_eq!(before.gaps, 1);
    assert_eq!(before.history_bytes, 64 * 513 * 2);
    let pixels = read_image(device, queue, format, &meters);
    let rgb = |x, y| pixel(&pixels, x, y);
    assert!(
        rgb(128, 60)[1] > 180,
        "oldest visible slot {:?}",
        rgb(128, 60)
    );
    assert!(rgb(135, 60)[1] < 60);
    assert!(
        rgb(251, 60)[0] > 90 && rgb(251, 60)[1] < 90,
        "gap {:?}",
        rgb(251, 60)
    );
    assert!(rgb(255, 60)[1] > 180, "latest {:?}", rgb(255, 60));
    // Check that every other viewport contains the intended signal.
    assert!(rgb(40, 47)[1] > 100, "spectrum {:?}", rgb(40, 47));
    assert!(rgb(300, 20)[0] > 130, "low band {:?}", rgb(300, 20));
    assert!(rgb(64, 192)[1] > 130, "stereo {:?}", rgb(64, 192));
    assert!(rgb(195, 192)[2] > 150, "scope {:?}", rgb(195, 192));
    assert!(rgb(265, 204)[1] > 110, "levels {:?}", rgb(265, 204));

    meters.prepare(device, queue, &view, &layout, Some(&s));
    assert_eq!(meters.stats().uploaded_bytes, before.uploaded_bytes);
    view.palette = Palette::Ember;
    meters.prepare(device, queue, &view, &layout, Some(&s));
    assert!(meters.stats().uploaded_bytes - before.uploaded_bytes < 512);
    let recolored = read_image(device, queue, format, &meters);
    assert_ne!(pixel(&recolored, 255, 60), rgb(255, 60));

    // Spectrum Color Bars fill vertically above the Mid/Side curves and follow
    // the active Color Map palette with only a uniform update.
    assert!(
        rgb(40, 12)[2] > 40,
        "default Both mode missing color bar above line: {:?}",
        rgb(40, 12)
    );
    let spec_both = rgb(40, 12);
    let spec_upload = meters.stats().uploaded_bytes;
    view.spectrum_mode = render_engine::SpectrumMode::Fft;
    view.palette = Palette::Aurora;
    meters.prepare(device, queue, &view, &layout, Some(&s));
    let spec_fft = read_image(device, queue, format, &meters);
    assert!(
        pixel(&spec_fft, 40, 12)[2] < spec_both[2],
        "FFT mode should not render color bar above line"
    );
    view.spectrum_mode = render_engine::SpectrumMode::ColorBars;
    view.palette = Palette::Inferno;
    meters.prepare(device, queue, &view, &layout, Some(&s));
    let spec_inferno = read_image(device, queue, format, &meters);
    assert_ne!(
        pixel(&spec_inferno, 40, 12),
        spec_both,
        "Color Bars should follow Color Map palette"
    );
    assert!(
        pixel(&spec_inferno, 40, 47)[0] > pixel(&spec_inferno, 40, 47)[2],
        "Inferno Color Bars should be warm at -36 dB: {:?}",
        pixel(&spec_inferno, 40, 47)
    );
    view.color_bars_opacity = 0.0;
    meters.prepare(device, queue, &view, &layout, Some(&s));
    let spec_hidden = read_image(device, queue, format, &meters);
    assert!(
        pixel(&spec_hidden, 40, 12)[0] < 30,
        "zero opacity should hide Color Bars: {:?}",
        pixel(&spec_hidden, 40, 12)
    );
    assert!(meters.stats().uploaded_bytes - spec_upload < 1024);
    view.spectrum_mode = render_engine::SpectrumMode::Both;
    view.color_bars_opacity = 0.85;
    view.palette = Palette::Ember;

    // Switch styles on the same frozen frame. A pure side signal must cross
    // the center horizontally, with a halo only in Glow mode.
    let mut stereo = s.clone();
    stereo.stereo = vec![[0.5, -0.5], [-0.5, 0.5]];
    view.stereo_style = render_engine::StereoStyle::Trace;
    meters.prepare(device, queue, &view, &layout, Some(&stereo));
    let trace = read_image(device, queue, format, &meters);
    assert!(pixel(&trace, 64, 192)[2] > 60);
    assert!(pixel(&trace, 64, 194)[2] < 5);
    view.stereo_style = render_engine::StereoStyle::Glow;
    meters.prepare(device, queue, &view, &layout, Some(&stereo));
    let glow = read_image(device, queue, format, &meters);
    assert!(pixel(&glow, 64, 194)[2] > pixel(&trace, 64, 194)[2]);
    assert!(pixel(&glow, 88, 192)[2] > 60);
    view.stereo_width = 0.5;
    meters.prepare(device, queue, &view, &layout, Some(&stereo));
    let narrow = read_image(device, queue, format, &meters);
    assert!(pixel(&narrow, 88, 192)[2] < 5);
    view.stereo_style = render_engine::StereoStyle::Dots;
    view.stereo_width = 1.;

    let large = Layout {
        spectrogram: Rect::new(0., 0., WIDTH as f32, HEIGHT as f32),
        ..Default::default()
    };
    meters.prepare(device, queue, &view, &large, None);
    let resized = read_image(device, queue, format, &meters);
    assert!(pixel(&resized, 0, 60)[0] > 180, "history lost on resize");
    let tiny = Layout {
        spectrogram: Rect::new(0., 0., 8., 64.),
        ..Default::default()
    };
    meters.prepare(device, queue, &view, &tiny, None);
    let small = read_image(device, queue, format, &meters);
    assert!(
        pixel(&small, 7, 28)[0] > 90 && pixel(&small, 7, 28)[1] < 90,
        "gap marker hidden on minification"
    );
    col.header.epoch += 1;
    meters.push_column(device, queue, &view, &col);
    meters.prepare(device, queue, &view, &layout, Some(&s));
    let reset = read_image(device, queue, format, &meters);
    assert!(pixel(&reset, 128, 60)[0] < 60, "stale history");
    assert!(pixel(&reset, 255, 60)[0] > 180, "new stream");
    assert!(pixel(&reset, 265, 204)[1] < 90, "stale levels");

    // The last bin of the biggest FFT may occupy a second texture row.
    view.scale = Scale::Linear;
    col.header.fft_size = 16384;
    col.header.hop_size = 4096;
    col.db = vec![-120.; 8193];
    col.db[8192] = 0.;
    meters.push_column(device, queue, &view, &col);
    meters.prepare(device, queue, &view, &large, None);
    let high = read_image(device, queue, format, &meters);
    assert!(pixel(&high, 383, 0)[0] > 180);

    // Exercise both an array-layer boundary and a ring wrap in a single
    // discontinuity. A shorter visible span must not reallocate or clear it.
    col.header = Header {
        epoch: col.header.epoch + 1,
        sample_rate: 192000,
        fft_size: 1024,
        hop_size: 128,
        ..Default::default()
    };
    col.db = vec![-6.; 513];
    view.history_secs = 10.;
    for i in [0].into_iter().chain(20_000..20_008) {
        col.header.sequence = i;
        col.header.center_sample = 512 + i * 128;
        meters.push_column(device, queue, &view, &col);
    }
    let stats = meters.stats();
    assert_eq!(stats.gaps, 2);
    assert!(stats.history_bytes <= 32 * 1024 * 1024);
    assert_eq!(stats.history_secs, 10.);
    view.history_secs = 1.;
    meters.prepare(device, queue, &view, &large, None);
    let resumed = read_image(device, queue, format, &meters);
    assert!(pixel(&resumed, 383, 60)[1] > 140, "resumed data missing");
    assert!(
        pixel(&resumed, 370, 60)[1] < 90,
        "gap lost across a texture layer"
    );
    meters.clear();
    meters.prepare(device, queue, &view, &large, None);
    let empty = read_image(device, queue, format, &meters);
    assert!(pixel(&empty, 383, 0)[0] < 80);

    // A floating meter has one contiguous waveform. Color changes at
    // constant amplitude, even when the multi-lane preference is enabled.
    let bar = Layout {
        waveform: Rect::new(0., 0., WIDTH as f32, 80.),
        ..Default::default()
    };
    let mut s = Snapshot {
        header: Header {
            sample_rate: 48000,
            ..Default::default()
        },
        waveform: vec![[-0.75, 0.75]; WIDTH as usize],
        waveform_frames: 48000,
        bands: std::array::from_fn(|_| vec![[0., 0.]; WIDTH as usize]),
        ..Default::default()
    };
    for (i, band) in s.bands.iter_mut().enumerate() {
        band[i * 128..(i + 1) * 128].fill([-0.75, 0.75]);
    }
    view.ribbon = true;
    view.palette = Palette::Aurora;
    meters.prepare(device, queue, &view, &bar, Some(&s));
    let ribbon = read_image(device, queue, format, &meters);
    let low = pixel(&ribbon, 64, 39);
    let mid = pixel(&ribbon, 192, 39);
    let high = pixel(&ribbon, 320, 39);
    assert!(low[0] > 230 && low[1] < 120 && low[2] < 165, "bass {low:?}");
    assert!(mid[2] > 230 && mid[0] > 135 && mid[0] < 210, "mid {mid:?}");
    assert!(
        high[1] > 225 && high[2] > 225 && high[0] < 115,
        "treble {high:?}"
    );
    assert!(pixel(&ribbon, 64, 14)[1] < low[1], "no gradient");
    assert!(
        pixel(&ribbon, 64, 11)[0] > 200,
        "unified full-band envelope missing"
    );
    assert_eq!(
        pixel(&ribbon, 96, 4),
        [5, 7, 10, 255],
        "ribbon background should be unruled"
    );
    let upload = meters.stats().uploaded_bytes;
    for palette in [Palette::Ember, Palette::Ice] {
        view.palette = palette;
        view.gain_db = -6.0206;
        meters.prepare(device, queue, &view, &bar, Some(&s));
        let image = read_image(device, queue, format, &meters);
        assert_ne!(pixel(&image, 192, 39), mid);
        assert_eq!(pixel(&image, 64, 18), [5, 7, 10, 255], "gain not applied");
        assert!(pixel(&image, 64, 26)[0] > 70);
    }
    assert!(meters.stats().uploaded_bytes - upload < 1024);

    view.color_mode = render_engine::WaveformColorMode::ColorMap;
    view.palette = Palette::Grey;
    meters.prepare(device, queue, &view, &bar, Some(&s));
    let grey = read_image(device, queue, format, &meters);
    view.palette = Palette::Plasma;
    meters.prepare(device, queue, &view, &bar, Some(&s));
    let plasma = read_image(device, queue, format, &meters);
    assert_ne!(pixel(&grey, 192, 39), pixel(&plasma, 192, 39));
    view.color_mode = render_engine::WaveformColorMode::MultiBand;

    // HiDPI shader scaling (4K 200% and 8K 400%) renders cleanly with zero layout breakage.
    for dpi in [1.5_f32, 2.0, 4.0] {
        view.dpi_scale = dpi;
        view.palette = Palette::Default;
        view.gain_db = 0.0;
        meters.prepare(device, queue, &view, &bar, Some(&s));
        let hidpi = read_image(device, queue, format, &meters);
        assert!(pixel(&hidpi, 64, 39)[0] > 180, "dpi {dpi} ribbon failed");
    }
}

#[test]
fn gpu_render_readback() {
    for backends in [
        wgpu::Backends::DX12,
        wgpu::Backends::VULKAN,
        wgpu::Backends::METAL,
    ] {
        if !wgpu::Instance::enabled_backend_features().intersects(backends) {
            continue;
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("Skipping {backends:?} GPU test (no adapter)");
            continue;
        };
        eprintln!("Testing {backends:?} on {}", adapter.get_info().name);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        for format in [TextureFormat::Rgba8Unorm, TextureFormat::Rgba8UnormSrgb] {
            exercise(&device, &queue, format);
        }
    }
}
