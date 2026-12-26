mod art;
mod audio;
mod bridge;
mod keyring;
mod model;
mod overlay;
mod screen;
mod spotify;
mod ui;

use Act::*;
use model::*;
use screen::*;
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::{Keycode as Key, Mod},
    mouse::{Cursor, MouseButton, SystemCursor},
    pixels::PixelFormatEnum,
    video::FullscreenType,
};
use std::time::{Duration, Instant};
use ui::Ui;

fn command(k: Key, a: &mut App) -> Option<Act> {
    if k == Key::ESCAPE {
        return Some(Close);
    }
    if a.editing() {
        return match k {
            Key::BACKSPACE => {
                a.input.pop();
                None
            }
            Key::RETURN | Key::KP_ENTER => Some(Submit),
            _ => None,
        };
    }
    if !a.modal.is_empty() {
        return match k {
            Key::UP => Some(Scroll(-1)),
            Key::DOWN => Some(Scroll(1)),
            Key::F1 => Some(Close),
            _ => None,
        };
    }
    match k {
        Key::NUM_1 => Some(Nav(0)),
        Key::NUM_2 => Some(Nav(1)),
        Key::NUM_3 => Some(Nav(2)),
        Key::NUM_4 => Some(Nav(3)),
        Key::NUM_5 => Some(Nav(4)),
        Key::SLASH => Some(Edit("search")),
        Key::F1 => Some(Open("help")),
        Key::F5 => Some(Refresh),
        Key::SPACE => Some(Play),
        Key::LEFT => Some(Skip(-1)),
        Key::RIGHT => Some(Skip(1)),
        Key::RETURN | Key::KP_ENTER => Some(Select(a.cursor)),
        Key::UP | Key::DOWN => {
            let down = k == Key::DOWN;
            if down && a.cursor + 1 >= a.rows.len() && a.more {
                return Some(More);
            }
            a.cursor = a
                .cursor
                .saturating_add_signed(if down { 1 } else { -1 })
                .min(a.rows.len().saturating_sub(1));
            a.scroll = a.scroll.min(a.cursor).max(a.cursor.saturating_sub(5));
            None
        }
        Key::PAGEDOWN => Some(Scroll(6)),
        Key::PAGEUP => Some(Scroll(-6)),
        Key::S => Some(Shuffle),
        Key::R => Some(Repeat),
        Key::D => Some(Devices),
        Key::L => Some(Like(NOW)),
        Key::N => Some(Edit("new")),
        Key::V => Some(Wave),
        Key::C => Some(Crt),
        Key::M => Some(Mute),
        _ => None,
    }
}
fn add_text(a: &mut App, text: &str) {
    let n = if a.modal == "login" { 32 } else { 100 };
    a.input.extend(
        text.chars()
            .filter(|c| !c.is_control())
            .take(n - a.input.chars().count().min(n)),
    );
}
fn icon() -> Vec<u8> {
    let mut s = Screen::new();
    s.clear();
    for (i, row) in [
        "  .--.  ",
        " /####\\ ",
        "|##@@##|",
        "|##@@##|",
        " \\####/ ",
        "  '--'  ",
    ]
    .iter()
    .enumerate()
    {
        s.text(2, 11 + i as i32 * 9, 12, WHITE, row);
        if i == 2 || i == 3 {
            s.text(23, 11 + i as i32 * 9, 12, ACCENT, "@@")
        }
    }
    let mut pixels = Vec::new();
    for y in 0..64 {
        let offset = y * W as usize * 3;
        pixels.extend_from_slice(&s.buf[offset..offset + 64 * 3])
    }
    pixels
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    let mut screen = Screen::new();
    let mut ui = Ui::default();
    if args.get(1).is_some_and(|s| s == "--icon") {
        let mut enc = png::Encoder::new(std::fs::File::create(&args[2]).unwrap(), 64, 64);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(&icon())
            .unwrap();
        return Ok(());
    }
    if args.get(1).is_some_and(|s| s == "--preview") {
        let mut a = App::new(None, None);
        match args.get(3).map(|s| s.as_str()) {
            Some("login") => a.act(Edit("login"), 0),
            Some("waiting") => {
                a.modal = "waiting";
                a.link = "preview".into()
            }
            Some("help") => a.act(Open("help"), 0),
            Some("playing") => {
                a.playing = true;
                a.pos = 15000;
                a.spin = 2.4;
            }
            _ => (),
        }
        ui.draw(&mut screen, &a);
        screen.save(&args[2]);
        return Ok(());
    }
    sdl2::hint::set("SDL_MOUSE_FOCUS_CLICKTHROUGH", "1");
    let demo = args.iter().any(|s| s == "--demo");
    let test = args.iter().any(|s| s == "--self-test");
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    video.text_input().stop();
    let bounds = video.display_usable_bounds(0).ok();
    let scale = bounds
        .map(|r| {
            ((r.width() as f32 - 36.) / W as f32)
                .min((r.height() as f32 - 72.) / H as f32)
                .clamp(0.55, 1.)
        })
        .unwrap_or(1.);
    let mut builder = video.window(
        "WaveTerm",
        (W as f32 * scale) as u32,
        (H as f32 * scale) as u32,
    );
    builder.resizable().position_centered();
    if test {
        builder.hidden();
    }
    let mut window = builder.build().map_err(|e| e.to_string())?;
    window
        .set_minimum_size(760, 475)
        .map_err(|e| e.to_string())?;
    let mut pixels = icon();
    let pic =
        sdl2::surface::Surface::from_data(&mut pixels, 64, 64, 64 * 3, PixelFormatEnum::RGB24)?;
    window.set_icon(&pic);
    sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "linear");
    let mut canvas = window
        .into_canvas()
        .software()
        .build()
        .map_err(|e| e.to_string())?;
    canvas
        .set_logical_size(W as u32, H as u32)
        .map_err(|e| e.to_string())?;
    let factory = canvas.texture_creator();
    let mut tex = factory
        .create_texture_streaming(PixelFormatEnum::RGB24, W as u32, H as u32)
        .map_err(|e| e.to_string())?;
    let mut events = sdl.event_pump()?;
    let normal = Cursor::from_system(SystemCursor::Arrow).ok();
    let pointer = Cursor::from_system(SystemCursor::Hand).ok();
    let mut hand = false;
    let prefs = if test || demo {
        None
    } else {
        sdl2::filesystem::pref_path("WaveTerm", "Desktop")
            .ok()
            .map(|p| std::path::PathBuf::from(p).join("settings.json"))
    };
    let mut a = App::new(audio::Audio::new(&sdl).ok(), prefs);
    if !test && args.iter().any(|s| s == "--connect") {
        a.act(Edit("login"), 0);
        if a.input.len() == 32 {
            a.act(Submit, 0)
        }
    } else if !test && !demo {
        a.restore();
    }
    let mut overlay = if test {
        None
    } else {
        overlay::Overlay::new(&video)
            .map_err(|e| eprintln!("Floating player unavailable: {e}"))
            .ok()
    };
    let mut typing = false;
    let mut fullscreen = false;
    let mut dragging = None;
    let mut last = Instant::now() - Duration::from_secs(1);
    let mut redraw = true;
    let draw = |s: &mut Screen,
                ui: &mut Ui,
                a: &App,
                tex: &mut sdl2::render::Texture,
                canvas: &mut sdl2::render::WindowCanvas|
     -> Result<(), String> {
        ui.draw(s, a);
        tex.update(None, &s.buf, W as usize * 3)
            .map_err(|e| e.to_string())?;
        canvas.clear();
        canvas.copy(tex, None, None)?;
        canvas.present();
        Ok(())
    };
    if test {
        draw(&mut screen, &mut ui, &a, &mut tex, &mut canvas)?;
        assert_eq!(ui.target((800, 392)), Some(Play));
        a.act(Play, 0);
        std::thread::sleep(Duration::from_millis(300));
        a.tick();
        assert!(a.playing && a.pos > 0);
        a.act(Seek, 960);
        a.act(Play, 0);
        assert_eq!(a.pos, 18750);
        a.act(Skip(1), 0);
        assert_eq!(name(&a.now), "Horizon Line");
        a.act(Play, 0);
        for k in [
            Key::SLASH,
            Key::RETURN,
            Key::DOWN,
            Key::RETURN,
            Key::F1,
            Key::ESCAPE,
        ] {
            if let Some(act) = command(k, &mut a) {
                a.act(act, 0)
            }
            if k == Key::SLASH {
                add_text(&mut a, "orbit")
            }
            draw(&mut screen, &mut ui, &a, &mut tex, &mut canvas)?;
        }
        assert_eq!(name(&a.now), "Low Orbit");
        a.act(Edit("login"), 0);
        draw(&mut screen, &mut ui, &a, &mut tex, &mut canvas)?;
        assert_eq!(ui.target((870, 363)), Some(Copy));
        overlay::Overlay::new(&video)?.self_test(&mut a, canvas.window_mut())?;
        a.act(Close, 0);
        a.act(Open("help"), 0);
        draw(&mut screen, &mut ui, &a, &mut tex, &mut canvas)?;
        a.act(Close, 0);
        if !a.playing {
            a.act(Play, 0);
        }
        let queue = sdl.event()?;
        queue.push_event(Event::Window {
            timestamp: 0,
            window_id: canvas.window().id(),
            win_event: WindowEvent::Close,
        })?;
    }
    let mut mini_mode = false;
    'running: loop {
        for event in events.poll_iter() {
            if let Event::KeyDown {
                keycode: Some(Key::Q),
                keymod,
                ..
            } = event
            {
                if keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) {
                    break 'running;
                }
            }
            if let Some(o) = &mut overlay {
                if o.event(&event, &mut a, canvas.window_mut()) {
                    continue;
                }
            }
            redraw = true;
            let mut x = 0;
            let action = match event {
                Event::Window {
                    win_event: WindowEvent::Close,
                    ..
                } => break 'running,
                Event::Window {
                    win_event: WindowEvent::Minimized,
                    ..
                } => {
                    mini_mode = true;
                    None
                }
                Event::Window {
                    win_event: WindowEvent::Restored | WindowEvent::Maximized,
                    ..
                } => {
                    mini_mode = false;
                    None
                }
                Event::Quit { .. } => break 'running,
                Event::Window {
                    win_event: WindowEvent::Leave,
                    ..
                } => {
                    screen.mouse = (-1, -1);
                    None
                }
                Event::MouseMotion { x: mx, y, .. } => {
                    screen.mouse = (mx, y);
                    None
                }
                Event::MouseWheel { y, .. } => {
                    if screen.mouse.0 < 282 && a.modal.is_empty() {
                        Some(Side(-y))
                    } else {
                        Some(Scroll(-y))
                    }
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x: mx,
                    y,
                    ..
                } => {
                    x = mx;
                    screen.mouse = (x, y);
                    let target = ui.target((x, y));
                    if matches!(target, Some(Volume | Seek)) {
                        dragging = target;
                        None
                    } else {
                        target
                    }
                }
                Event::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    x: mx,
                    ..
                } => {
                    x = mx;
                    dragging.take()
                }
                Event::TextInput { text, .. } => {
                    if typing && a.editing() {
                        add_text(&mut a, &text)
                    }
                    None
                }
                Event::KeyDown {
                    keycode: Some(k),
                    keymod,
                    repeat,
                    ..
                } => {
                    let ctrl = keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
                    if ctrl && k == Key::Q {
                        break 'running;
                    }
                    if ctrl && a.editing() && k == Key::V {
                        Some(Paste)
                    } else if ctrl && a.editing() && k == Key::A {
                        a.input.clear();
                        None
                    } else if repeat && !matches!(k, Key::BACKSPACE | Key::UP | Key::DOWN) {
                        None
                    } else if k == Key::F11 {
                        fullscreen = !fullscreen;
                        canvas.window_mut().set_fullscreen(if fullscreen {
                            FullscreenType::Desktop
                        } else {
                            FullscreenType::Off
                        })?;
                        None
                    } else {
                        command(k, &mut a)
                    }
                }
                _ => None,
            };
            match action {
                Some(Copy) => {
                    if video
                        .clipboard()
                        .set_clipboard_text(if a.modal == "waiting" {
                            &a.link
                        } else {
                            spotify::REDIRECT
                        })
                        .is_ok()
                    {
                        a.say(if a.modal=="waiting"{"Sign-in link copied. Paste into your browser now. Keep this link private."}else{"Redirect URI copied."})
                    }
                }
                Some(Paste) => {
                    if let Ok(t) = video.clipboard().clipboard_text() {
                        if a.modal == "login" {
                            a.input.clear()
                        }
                        add_text(&mut a, t.trim())
                    }
                }
                Some(act) => a.act(act, x),
                None => (),
            }
        }
        let wants_text = a.editing() || overlay.as_ref().is_some_and(|o| o.typing());
        if typing != wants_text {
            typing = wants_text;
            if typing {
                video.text_input().start()
            } else {
                video.text_input().stop()
            }
        }
        a.tick();
        assert!(!test, "Main window close failed to quit");
        if let Some(o) = &mut overlay {
            if o.restore_requested {
                o.restore_requested = false;
                mini_mode = false;
                canvas.window_mut().restore();
                canvas.window_mut().raise();
            }
            if let Err(error) = o.update(&a, mini_mode) {
                eprintln!("Floating player: {error}");
                overlay = None;
                mini_mode = false;
                canvas.window_mut().restore();
                a.say("Floating player unavailable. Playback is still active.");
            }
        }
        if mini_mode || canvas.window().is_minimized() {
            std::thread::sleep(Duration::from_millis(14));
            continue;
        }
        let active = ui.target(screen.mouse).is_some();
        if hand != active {
            hand = active;
            if let Some(c) = if hand { &pointer } else { &normal } {
                c.set()
            }
        }
        let period = if a.playing {
            66
        } else if a.live || a.modal == "waiting" {
            180
        } else {
            500
        };
        if redraw || last.elapsed() >= Duration::from_millis(period) {
            draw(&mut screen, &mut ui, &a, &mut tex, &mut canvas)?;
            last = Instant::now();
            redraw = false
        }
        std::thread::sleep(Duration::from_millis(14));
    }
    if test {
        println!("Passed playback, rendering and main window close checks.");
    }
    Ok(())
}
