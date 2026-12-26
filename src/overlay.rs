use crate::{model::*, screen::*};
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::Keycode as Key,
    mouse::MouseButton,
    pixels::PixelFormatEnum,
    render::WindowCanvas,
    video::{Window, WindowPos},
};
pub struct Overlay {
    canvas: WindowCanvas,
    panel: WindowCanvas,
    screen: Screen,
    pub expanded: bool,
    pub restore_requested: bool,
    shown: bool,
    input: String,
    dragging: Option<(i32, i32, i32, i32)>,
    moved: bool,
    anchor: (i32, i32),
    last: std::time::Instant,
    pending: bool,
    check_focus: Option<std::time::Instant>,
    played: u64,
}
impl Overlay {
    pub fn new(video: &sdl2::VideoSubsystem) -> Result<Self, String> {
        let flags = sdl2::sys::SDL_WindowFlags::SDL_WINDOW_HIDDEN as u32
            | sdl2::sys::SDL_WindowFlags::SDL_WINDOW_BORDERLESS as u32
            | sdl2::sys::SDL_WindowFlags::SDL_WINDOW_SKIP_TASKBAR as u32;
        // Keep both overlay windows above fullscreen X11 windows. GNOME suspends updates
        // to the dock input region while a popup-menu window is mapped.
        let overlay_flags = if video.current_video_driver() == "x11" {
            sdl2::sys::SDL_WindowFlags::SDL_WINDOW_TOOLTIP as u32
        } else {
            0
        };
        let build = |title: &str, w, h| -> Result<WindowCanvas, String> {
            let mut builder = video.window(title, w, h);
            builder
                .set_window_flags(flags | overlay_flags)
                .always_on_top();
            builder
                .build()
                .map_err(|e| e.to_string())?
                .into_canvas()
                .software()
                .build()
                .map_err(|e| e.to_string())
        };
        let canvas = build("WaveTerm Mini", 96, 96)?;
        let panel = build("WaveTerm Controls", 340, 184)?;
        if video.current_video_driver() == "x11" {
            circle(canvas.window());
        }
        Ok(Self {
            canvas,
            panel,
            screen: Screen::new(),
            expanded: false,
            restore_requested: false,
            shown: false,
            input: String::new(),
            dragging: None,
            moved: false,
            anchor: (0, 0),
            last: std::time::Instant::now(),
            pending: false,
            check_focus: None,
            played: 0,
        })
    }
    pub fn id(&self) -> u32 {
        self.canvas.window().id()
    }
    fn bounds(&self) -> sdl2::rect::Rect {
        self.canvas
            .window()
            .subsystem()
            .display_usable_bounds(self.canvas.window().display_index().unwrap_or(0))
            .unwrap_or(sdl2::rect::Rect::new(0, 0, 1280, 800))
    }
    fn place(&mut self, (x, y): (i32, i32)) {
        let b = self.bounds();
        let (w, h) = self.canvas.window().size();

        self.canvas.window_mut().set_position(
            WindowPos::Positioned(x.clamp(b.x(), (b.right() - w as i32).max(b.x()))),
            WindowPos::Positioned(y.clamp(b.y(), (b.bottom() - h as i32).max(b.y()))),
        );
    }
    fn position_panel(&mut self) {
        let b = self.bounds();
        let (x, y) = self.canvas.window().position();
        let px = if x + 96 + 8 + 340 <= b.right() {
            x + 104
        } else {
            x - 348
        };
        let py = (y - 44).clamp(b.y(), (b.bottom() - 184).max(b.y()));
        self.panel.window_mut().set_position(
            WindowPos::Positioned(px.max(b.x())),
            WindowPos::Positioned(py),
        );
    }
    fn expand(&mut self, on: bool) {
        if self.expanded == on {
            return;
        }
        self.check_focus = None;
        self.expanded = on;
        if on {
            self.position_panel();
            self.panel.window_mut().show();
            if self.panel.window().subsystem().current_video_driver() == "x11" {
                // An override-redirect panel needs explicit keyboard focus for search.
                unsafe { sdl2::sys::SDL_SetWindowInputFocus(self.panel.window().raw()) };
            } else {
                self.panel.window_mut().raise();
            }
        } else {
            self.panel.window_mut().hide();
        }
        self.last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    }
    fn motion(&mut self, left: bool, pointer: (i32, i32)) {
        if !left {
            self.dragging = None;
            return;
        }
        if let Some((sx, sy, ox, oy)) = self.dragging {
            let (dx, dy) = (pointer.0 - sx, pointer.1 - sy);
            if dx.abs() + dy.abs() > 4 {
                self.moved = true;
            }
            if self.moved {
                self.canvas.window_mut().set_position(
                    WindowPos::Positioned(ox + dx),
                    WindowPos::Positioned(oy + dy),
                );
            }
        }
    }
    pub fn event(&mut self, e: &Event, a: &mut App, _main: &mut Window) -> bool {
        if self.shown && matches!(e, Event::Display { .. }) && self.dragging.is_none() {
            self.place(self.anchor);
        }
        let panel = e.get_window_id() == Some(self.panel.window().id());
        if !panel && e.get_window_id() != Some(self.id()) {
            return false;
        }
        if !self.shown {
            return true;
        }
        match e {
            Event::Window {
                win_event: WindowEvent::FocusGained,
                ..
            } => self.check_focus = None,
            Event::Window {
                win_event: WindowEvent::FocusLost,
                ..
            } => {
                if !panel {
                    self.dragging = None;
                }
                self.check_focus = Some(std::time::Instant::now());
                // Decide after all focus changes between the two windows have arrived.
            }
            Event::Window {
                win_event: WindowEvent::Close,
                ..
            } => {
                self.expand(false);
                if !panel {
                    self.restore_requested = true;
                }
            }
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Left,
                x,
                y,
                clicks,
                ..
            } => {
                if !panel && *clicks == 2 {
                    self.restore_requested = true;
                    return true;
                }
                if !panel {
                    let (wx, wy) = self.canvas.window().position();
                    self.dragging = Some((wx + x, wy + y, wx, wy));
                    self.moved = false;
                } else if self.expanded {
                    if *y >= 56 && *y < 91 && *x >= 175 {
                        self.restore_requested = true;
                    } else if *y >= 158 {
                        a.quick_error.clear();
                    } else if *y >= 94 && *y < 126 {
                        a.act(
                            if *x < 94 {
                                Act::Skip(-1)
                            } else if *x < 214 {
                                Act::Play
                            } else {
                                Act::Skip(1)
                            },
                            0,
                        );
                    } else if *y >= 130 && *y < 151 {
                        a.act(Act::Seek, 735 + ((*x - 12).clamp(0, 316) * 450 / 316));
                    } else if *x > 300 && *y < 30 {
                        self.expand(false);
                    }
                }
            }
            Event::MouseMotion {
                mousestate, x, y, ..
            } if self.dragging.is_some() => {
                // Use desktop coordinates so queued motion events cannot feed a window move back into itself.
                if self.canvas.window().subsystem().current_video_driver() == "x11" {
                    let (mut gx, mut gy) = (0, 0);
                    let buttons = unsafe { sdl2::sys::SDL_GetGlobalMouseState(&mut gx, &mut gy) };
                    if !mousestate.left() || buttons & 1 != 0 {
                        self.motion(mousestate.left(), (gx, gy));
                    }
                } else {
                    let (wx, wy) = self.canvas.window().position();
                    self.motion(mousestate.left(), (wx + x, wy + y));
                }
            }
            Event::MouseButtonUp {
                mouse_btn: MouseButton::Left,
                ..
            } => {
                if self.dragging.take().is_some() {
                    if self.moved {
                        self.place(self.canvas.window().position());
                        self.anchor = self.canvas.window().position();
                        a.save_overlay_position(self.anchor);
                        if self.expanded {
                            self.position_panel();
                        }
                    } else {
                        self.expand(!self.expanded);
                    }
                }
            }
            Event::TextInput { text, .. } if self.expanded => {
                a.quick_error.clear();
                if self.input.len() < 240 {
                    self.input.push_str(text);
                }
            }
            Event::KeyDown {
                keycode: Some(k), ..
            } if self.expanded => match *k {
                Key::ESCAPE => self.expand(false),
                Key::BACKSPACE => {
                    a.quick_error.clear();
                    self.input.pop();
                }
                Key::RETURN => {
                    if !self.input.trim().is_empty() {
                        self.played = a.quick_played;
                        self.pending = true;
                        a.quick_search(self.input.clone());
                    }
                }
                _ => (),
            },
            _ => (),
        }
        true
    }
    pub fn update(&mut self, a: &App, minimized: bool) -> Result<(), String> {
        let show = minimized && a.overlay_enabled;
        if show != self.shown {
            self.shown = show;
            if show {
                let b = self.bounds();
                let (x, y) = if a.overlay_remember {
                    a.overlay_position
                } else {
                    None
                }
                .unwrap_or((b.right() - 116, b.bottom() - 116));
                self.anchor = (x, y);

                self.place(self.anchor);
                self.canvas.window_mut().show();
            } else {
                self.dragging = None;
                self.expand(false);
                self.canvas.window_mut().hide();
            }
        }
        if !show {
            return Ok(());
        }

        if self
            .check_focus
            .is_some_and(|t| t.elapsed().as_millis() >= 350)
            && self.expanded
            && !self.panel.window().has_input_focus()
            && !self.canvas.window().has_input_focus()
            && self.dragging.is_none()
        {
            self.expand(false);
        }
        if self.pending && !a.quick_busy && !a.quick_error.is_empty() {
            self.pending = false;
        }
        if self.pending && !a.quick_busy && (a.quick_played != self.played) {
            self.pending = false;
            self.input.clear();
            self.expand(false);
        }
        if self.last.elapsed().as_millis() < if a.playing { 66 } else { 180 } {
            return Ok(());
        }
        self.last = std::time::Instant::now();
        let s = &mut self.screen;
        s.clear();
        for y in -15i32..=15 {
            for x in -22i32..=22 {
                let fx = x as f32 * 2.;
                let fy = y as f32 * 3.;
                let r = fx.hypot(fy);
                if r > 44. || r < 3. {
                    continue;
                }
                let angle = fy.atan2(fx) - a.spin;
                let ch = if r < 14. {
                    if angle.cos() > 0.3 { '@' } else { '=' }
                } else if angle.sin().abs() < 0.08 {
                    '+'
                } else {
                    b".:-=+#"[(r as usize / 3) % 6] as char
                };
                s.glyph(
                    ch,
                    47 + x * 2,
                    49 + y * 3,
                    5,
                    if r < 14. { ACCENT } else { PAPER },
                );
            }
        }
        present(&mut self.canvas, s)?;
        if self.expanded {
            s.rect(0, 0, 340, 184, BLACK);
            s.rect(0, 0, 340, 1, LINE);
            s.rect(0, 183, 340, 1, LINE);
            s.text(12, 25, 14, WHITE, &cut(name(&a.now), 34));
            s.text(12, 49, 12, DIM, &cut(&artist(&a.now), 38));
            s.text(
                12,
                77,
                11,
                ACCENT,
                if a.playing { "PLAYING" } else { "PAUSED" },
            );
            s.text(302, 23, 13, PAPER, "[-]");
            s.text(193, 77, 13, ACCENT, "[ Open WaveTerm ]");
            s.text(12, 114, 13, PAPER, "[|<<]");
            s.text(
                110,
                114,
                13,
                WHITE,
                if a.playing { "[|| PAUSE]" } else { "[> PLAY ]" },
            );
            s.text(258, 114, 13, PAPER, "[>>|]");
            s.rect(12, 137, 316, 2, DARK);
            let n = (a.pos as f64 / ms(&a.now).max(1) as f64 * 316.).clamp(0., 316.) as i32;
            s.rect(12, 137, n, 2, ACCENT);
            s.text(12, 154, 10, DIM, &fmt(a.pos));
            s.text(286, 154, 10, DIM, &fmt(ms(&a.now)));
            let line = if a.quick_busy {
                "Searching...".into()
            } else if !a.quick_error.is_empty() {
                a.quick_error.clone()
            } else if self.input.is_empty() {
                "[/] Search and play...   [Enter]".into()
            } else {
                format!("> {}_", self.input)
            };
            s.text(
                12,
                177,
                12,
                if a.quick_error.is_empty() {
                    PAPER
                } else {
                    ACCENT
                },
                &cut(&line, 42),
            );
            present(&mut self.panel, s)?;
        }
        Ok(())
    }
    pub fn self_test(&mut self, a: &mut App, main: &mut Window) -> Result<(), String> {
        self.update(a, true)?;
        assert!(self.shown && !self.expanded);
        let id = self.id();
        let (x, y) = self.canvas.window().position();
        self.dragging = Some((x + 48, y + 48, x, y));
        self.motion(false, (x + 80, y + 80));
        assert!(self.dragging.is_none());
        assert_eq!(self.canvas.window().position(), (x, y));
        self.dragging = Some((x + 48, y + 48, x, y));
        self.motion(true, (x + 28, y + 28));
        assert_eq!(self.canvas.window().position(), (x - 20, y - 20));
        self.motion(false, (x + 10, y + 10));
        self.update(a, true)?;
        assert_eq!(self.canvas.window().position(), (x - 20, y - 20));
        self.place((x, y));
        println!("Passed hover, held drag, and missed release checks.");
        for e in [
            Event::MouseButtonDown {
                timestamp: 0,
                window_id: id,
                which: 0,
                mouse_btn: MouseButton::Left,
                clicks: 1,
                x: 48,
                y: 48,
            },
            Event::MouseButtonUp {
                timestamp: 0,
                window_id: id,
                which: 0,
                mouse_btn: MouseButton::Left,
                clicks: 1,
                x: 48,
                y: 48,
            },
        ] {
            assert!(self.event(&e, a, main));
        }
        assert!(self.expanded);
        self.last = std::time::Instant::now() - std::time::Duration::from_secs(1);
        self.update(a, true)?;
        let (w, h) = self.panel.window().size();
        let pixels = self.panel.read_pixels(None, PixelFormatEnum::RGB24)?;
        assert_eq!(pixels.len(), (w * h * 3) as usize);
        a.quick_search("no such demo song".into());
        assert!(!a.quick_error.is_empty());
        let view = a.view;
        a.quick_search("midnight".into());
        assert!(a.quick_error.is_empty() && a.playing);
        assert_eq!(a.view, view);
        self.update(a, false)?;
        assert!(!self.shown);
        println!(
            "Passed floating window, expand, rendering, quick search, playback and restore checks."
        );
        Ok(())
    }
    pub fn typing(&self) -> bool {
        self.shown && self.expanded
    }
}

fn present(canvas: &mut WindowCanvas, s: &Screen) -> Result<(), String> {
    let (w, h) = canvas.window().size();
    let factory = canvas.texture_creator();
    let mut tex = factory
        .create_texture_streaming(PixelFormatEnum::RGB24, w, h)
        .map_err(|e| e.to_string())?;
    tex.update(None, &s.buf, W as usize * 3)
        .map_err(|e| e.to_string())?;
    canvas.copy(&tex, None, None)?;
    canvas.present();
    Ok(())
}

#[cfg(target_os = "linux")]
fn circle(window: &Window) {
    use sdl2::sys;
    #[repr(C)]
    struct Row {
        x: i16,
        y: i16,
        width: u16,
        height: u16,
    }
    #[link(name = "Xext")]
    unsafe extern "C" {
        fn XShapeCombineRectangles(
            display: *mut sys::Display,
            win: sys::Window,
            kind: i32,
            x: i32,
            y: i32,
            rows: *const Row,
            count: i32,
            op: i32,
            ordering: i32,
        );
    }
    let rows: Vec<_> = (-47..=47)
        .map(|y: i16| {
            let r = ((47 * 47 - y * y) as f32).sqrt() as i16;
            Row {
                x: 48 - r,
                y: 48 + y,
                width: (2 * r + 1) as u16,
                height: 1,
            }
        })
        .collect();
    // Only clip the fixed-size X11 surface. SDL retains full control of its position.
    unsafe {
        let mut info: sys::SDL_SysWMinfo = std::mem::zeroed();
        sys::SDL_GetVersion(&mut info.version);
        if sys::SDL_GetWindowWMInfo(window.raw(), &mut info) == sys::SDL_bool::SDL_TRUE
            && info.subsystem == sys::SDL_SYSWM_TYPE::SDL_SYSWM_X11
        {
            let x = info.info.x11;
            const SHAPE_BOUNDING: i32 = 0;
            const SHAPE_INPUT: i32 = 2;
            for kind in [SHAPE_BOUNDING, SHAPE_INPUT] {
                XShapeCombineRectangles(
                    x.display,
                    x.window,
                    kind,
                    0,
                    0,
                    rows.as_ptr(),
                    rows.len() as i32,
                    0,
                    0,
                );
            }
        }
    }
}
