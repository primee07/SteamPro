
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod applog;
mod crackproxy;
mod discord;
mod error54;
mod http;
mod images;
mod net;
mod paws_config;
mod selfupdate;
mod sevenzip;
mod sha256;
mod sls_build;
mod steam;
mod steam_local;
mod store;
mod theme;
mod tickets;
mod ui;
mod vdf;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rust_glass::headless::Headless;
use rust_glass::input::Event;
use rust_glass::prelude::*;

use crate::app::{DetailState, ImageSlot, SteamBro};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--shots") {
        let dir = args
            .get(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("shots"));
        if let Err(e) = run_shots(dir) {
            eprintln!("shots failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    let icon = ui::widgets::decode_taskbar_icon()
        .map(|(width, height, rgba)| rust_glass::WindowIcon { width, height, rgba });

    let options = Options {
        title: "SteamBro".into(),
        size: (1360.0, 860.0),
        min_size: (980.0, 640.0),
        visible: false,
        title_bar_follows_theme: false,
        title_bar_colors: None,
        icon,
        ..Options::default()
    };
    if let Err(e) = rust_glass::run(options, SteamBro::new()) {
        let log_dir = crate::store::data_dir().join("logs");
        let _ = std::fs::create_dir_all(&log_dir);
        let _ = std::fs::write(log_dir.join("startup-error.log"), format!("{e}\n"));
        show_startup_error(&e);
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn show_startup_error(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let text: Vec<u16> = format!("SteamBro could not start:\n\n{msg}\0")
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "SteamBro Startup Error\0".encode_utf16().collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn show_startup_error(msg: &str) {
    eprintln!("SteamBro failed to start: {msg}");
}


const SHOT_W: u32 = 1360;
const SHOT_H: u32 = 860;

fn run_shots(dir: PathBuf) -> Result<(), String> {
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut host = Headless::new(SHOT_W, SHOT_H, 1.0)?;
    host.set_full_redraw(true);
    let mut app = SteamBro::new();
    app.setup(&mut host.ctx);
    host.step(&mut app, 1.0 / 60.0, &[]);

    wait_home(&mut host, &mut app, 30.0);
    wait_avatar(&mut host, &mut app, 6.0);
    wait_images(&mut host, &mut app, 30.0);
    settle(&mut host, &mut app, 60);
    write_png(&host, &dir.join("01-home.png"))?;
    println!("wrote 01-home.png");

    app.query = "hades".into();
    app.submit_search("hades");
    wait_search(&mut host, &mut app, 25.0);
    wait_images(&mut host, &mut app, 25.0);
    settle(&mut host, &mut app, 50);
    write_png(&host, &dir.join("02-results.png"))?;
    println!("wrote 02-results.png");

    app.open_detail(1245620, "ELDEN RING");
    wait_detail(&mut host, &mut app, 1245620, 25.0);
    wait_images(&mut host, &mut app, 30.0);
    settle(&mut host, &mut app, 60);
    write_png(&host, &dir.join("03-detail.png"))?;
    println!("wrote 03-detail.png");

    host.step(&mut app, 1.0 / 60.0, &[Event::PointerMoved(vec2(700.0, 500.0))]);
    for _ in 0..8 {
        host.step(&mut app, 1.0 / 60.0, &[Event::Scroll(vec2(0.0, -240.0))]);
    }
    host.step(&mut app, 1.0 / 60.0, &[Event::PointerLeft]);
    settle(&mut host, &mut app, 60);
    write_png(&host, &dir.join("04-detail-scrolled.png"))?;
    println!("wrote 04-detail-scrolled.png");

    app.return_home();
    app.menu_open = true;
    settle(&mut host, &mut app, 45);
    write_png(&host, &dir.join("05-menu.png"))?;
    println!("wrote 05-menu.png");

    app.menu_open = false;
    app.profile_menu_open = true;
    settle(&mut host, &mut app, 45);
    write_png(&host, &dir.join("07-profile-menu.png"))?;
    println!("wrote 07-profile-menu.png");

    app.profile_menu_open = false;
    app.cracksteam_open = true;
    settle(&mut host, &mut app, 45);
    write_png(&host, &dir.join("08-cracksteam.png"))?;
    println!("wrote 08-cracksteam.png");
    app.cracksteam_open = false;

    app.open_settings();
    settle(&mut host, &mut app, 45);
    write_png(&host, &dir.join("09-settings.png"))?;
    println!("wrote 09-settings.png");
    app.settings_open = false;

    app.open_detail(1245620, "ELDEN RING");
    wait_detail(&mut host, &mut app, 1245620, 20.0);
    app.open_lightbox(1245620, 0);
    wait_images(&mut host, &mut app, 25.0);
    settle(&mut host, &mut app, 45);
    write_png(&host, &dir.join("06-lightbox.png"))?;
    println!("wrote 06-lightbox.png");

    Ok(())
}

fn step(host: &mut Headless, app: &mut SteamBro) {
    host.step(app, 1.0 / 60.0, &[]);
}

fn settle(host: &mut Headless, app: &mut SteamBro, frames: usize) {
    for _ in 0..frames {
        step(host, app);
    }
}

fn wait_home(host: &mut Headless, app: &mut SteamBro, max_secs: f32) {
    let start = Instant::now();
    loop {
        step(host, app);
        if (!app.spotlight_loading && !app.feed_loading)
            || start.elapsed().as_secs_f32() > max_secs
        {
            eprintln!(
                "wait_home done: spotlight={} (loading={}), feed={} (loading={}, err={:?})",
                app.spotlight_items.len(),
                app.spotlight_loading,
                app.feed_items.len(),
                app.feed_loading,
                app.feed_err
            );
            break;
        }
        std::thread::sleep(Duration::from_millis(12));
    }
}

fn wait_search(host: &mut Headless, app: &mut SteamBro, max_secs: f32) {
    let start = Instant::now();
    loop {
        step(host, app);
        if !app.search_loading || start.elapsed().as_secs_f32() > max_secs {
            break;
        }
        std::thread::sleep(Duration::from_millis(12));
    }
}

fn wait_detail(host: &mut Headless, app: &mut SteamBro, appid: u64, max_secs: f32) {
    let start = Instant::now();
    loop {
        step(host, app);
        let done = matches!(
            app.details.get(&appid).map(|e| &e.state),
            Some(DetailState::Loaded(_)) | Some(DetailState::Failed(_)) | Some(DetailState::NotFound)
        );
        if done || start.elapsed().as_secs_f32() > max_secs {
            break;
        }
        std::thread::sleep(Duration::from_millis(12));
    }
}

fn wait_avatar(host: &mut Headless, app: &mut SteamBro, max_secs: f32) {
    let start = Instant::now();
    loop {
        step(host, app);
        let pending_img = app.images.values().any(|s| matches!(s, ImageSlot::Loading));
        let resolved = match app.active_steamid.as_ref() {
            Some(id) => {
                app.local_avatar_urls.contains_key(id)
                    || matches!(app.profile_avatar_urls.get(id), Some(Some(_)))
            }
            None => true,
        };
        if (resolved && !pending_img) || start.elapsed().as_secs_f32() > max_secs {
            eprintln!(
                "wait_avatar done: resolved={resolved}, pending_img={pending_img}, elapsed={:.2}s",
                start.elapsed().as_secs_f32()
            );
            break;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    settle(host, app, 15);
}

fn wait_images(host: &mut Headless, app: &mut SteamBro, max_secs: f32) {
    let start = Instant::now();
    let pending = |a: &SteamBro| a.images.values().any(|s| matches!(s, ImageSlot::Loading));
    loop {
        step(host, app);
        if !pending(app) {
            for _ in 0..6 {
                step(host, app);
            }
            if !pending(app) {
                break;
            }
        }
        if start.elapsed().as_secs_f32() > max_secs {
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

fn write_png(host: &Headless, path: &Path) -> Result<(), String> {
    let pixels = host.pixels();
    let expect = (SHOT_W * SHOT_H * 4) as usize;
    if pixels.len() != expect {
        return Err(format!("unexpected pixel buffer size {} (wanted {expect})", pixels.len()));
    }
    let file = fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), SHOT_W, SHOT_H);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&pixels).map_err(|e| e.to_string())?;
    Ok(())
}
