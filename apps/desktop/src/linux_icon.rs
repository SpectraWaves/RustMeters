//! Runtime window icon for Linux.
//!
//! X11 honors `WindowAttributes::with_window_icon`; Wayland ignores it and
//! resolves the icon by `app_id` from the icon theme, so callers also set
//! `WindowAttributesExtWayland::with_name` / `WindowAttributesExtX11::with_name`
//! to the `.desktop` file's `Icon` name (`rustmeters`).
//!
//! The PNG is the rasterized `packaging/linux/icons/rustmeters.svg`, embedded
//! at build time so no file is needed at runtime.

use winit::window::Icon;

const ICON_PNG: &[u8] = include_bytes!("../../../packaging/linux/icons/rustmeters-256.png");

pub fn window_icon() -> Option<Icon> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    let mut buf = vec![0u8; width as usize * height as usize * 4];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.width != width
        || info.height != height
        || info.color_type != png::ColorType::Rgba
        || info.bit_depth != png::BitDepth::Eight
    {
        return None;
    }
    Icon::from_rgba(buf, width, height).ok()
}
