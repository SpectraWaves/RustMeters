#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod diagnostics;
mod event_loop;
mod frame_scheduler;
mod gpu;
#[cfg(target_os = "linux")]
mod linux_icon;
mod options;
mod timestamps;

fn main() -> Result<(), String> {
    let options = options::Options::parse(std::env::args().skip(1))?;
    if options.help {
        println!("{}", options::USAGE);
        return Ok(());
    }
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_writer(std::io::stderr)
        .init();
    if options.list {
        for d in audio_capture::Capture::enumerate().map_err(|e| e.to_string())? {
            if let Some(ch) = d.channels {
                println!("[{:?}] {} ({ch}ch)", d.category, d.name);
            } else {
                println!("[{:?}] {}", d.category, d.name);
            }
        }
        return Ok(());
    }
    event_loop::run(options)
}
