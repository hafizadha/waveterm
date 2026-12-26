use crate::{art, model::*, screen::*, spotify};
use Act::*;
type Hit = (i32, i32, i32, i32, Act);
#[derive(Default)]
pub struct Ui {
    hits: Vec<Hit>,
}
impl Ui {
    pub fn target(&self, (x, y): (i32, i32)) -> Option<Act> {
        self.hits
            .iter()
            .rev()
            .find(|(a, b, w, h, _)| x >= *a && x < a + w && y >= *b && y < b + h)
            .map(|h| h.4.clone())
    }
    fn hit(&mut self, s: &mut Screen, x: i32, y: i32, w: i32, h: i32, act: Act) -> bool {
        self.hits.push((x, y, w, h, act));
        let (a, b) = s.mouse;
        a >= x && a < x + w && b >= y && b < y + h
    }
    fn button(&mut self, s: &mut Screen, x: i32, y: i32, label: &str, c: Color, act: Act) {
        let w = label.chars().count() as i32 * 10;
        let over = self.hit(s, x - 4, y - 21, w + 8, 30, act);
        if over {
            s.rect(x - 4, y - 21, w + 8, 30, HOVER)
        }
        s.txt(x, y, if over { PAPER } else { c }, label)
    }
    fn solid(&mut self, s: &mut Screen, x: i32, y: i32, label: &str, c: Color, act: Act) {
        let w = label.chars().count() as i32 * 10 + 20;
        let over = self.hit(s, x, y - 23, w, 34, act);
        s.rect(x, y - 23, w, 34, if over { PAPER } else { c });
        s.txt(x + 10, y, BLACK, label)
    }
    fn side(&mut self, s: &mut Screen, a: &App) {
        s.panel(20, 112, 26, 31, "LIBRARY");
        for (i, &(op, label)) in NAV.iter().enumerate() {
            let y = 151 + 35 * i as i32;
            let active = op == a.view;
            let over = self.hit(s, 35, y - 22, 230, 32, Nav(i));
            if active || over {
                s.rect(35, y - 22, 230, 32, if active { WHITE } else { HOVER })
            }
            s.txt(
                45,
                y,
                if active { BLACK } else { DIM },
                &format!(
                    "[{}]",
                    if i == 5 {
                        "/".into()
                    } else {
                        (i + 1).to_string()
                    }
                ),
            );
            s.txt(87, y, if active { BLACK } else { PAPER }, label);
            if active {
                s.txt(245, y, BLACK, ">")
            }
        }
        s.rule(20, 357, 26, LINE, false);
        s.rect(40, 341, 130, 19, BLACK);
        s.txt(40, 357, WHITE, "[ PLAYLISTS ]");
        self.button(s, 218, 357, "[+]", ACCENT, Edit("new"));
        if a.lists.is_empty() {
            s.txt(45, 393, DIM, "No playlists yet")
        }
        for (i, p) in a.lists.iter().enumerate().skip(a.side).take(6) {
            let y = 393 + (i - a.side) as i32 * 32;
            let selected = a.view == "playlist" && a.context["id"] == p["id"];
            let over = self.hit(s, 35, y - 21, 230, 31, Playlist(i));
            if over || selected {
                s.rect(35, y - 21, 230, 31, if selected { DARK } else { HOVER })
            }
            s.txt(
                45,
                y,
                if selected { ACCENT } else { LINE },
                if selected {
                    "|->"
                } else if i + 1 == a.lists.len() {
                    "'--"
                } else {
                    "|--"
                },
            );
            s.txt(
                85,
                y,
                if selected { WHITE } else { PAPER },
                &cut(name(p), 17),
            );
        }
        if a.lists.len() > 6 {
            self.button(s, 45, 579, "[-]", DIM, Side(-6));
            s.txt(
                90,
                579,
                DIM,
                &format!("{:02}-{:02} / {}", a.side + 1, a.side + 6, a.lists.len()),
            );
            self.button(s, 222, 579, "[+]", DIM, Side(6))
        }
        art::tape(s, a.spin);
    }
    fn player(&mut self, s: &mut Screen, a: &App) {
        s.panel(290, 112, 97, 16, "NOW PLAYING");
        art::record(s, a.spin);
        let now = &a.now;
        let title = if now.is_null() {
            "Standby".into()
        } else {
            name(now).to_uppercase()
        };
        let size = if title.chars().count() <= 16 {
            67
        } else if title.chars().count() < 23 {
            49
        } else {
            37
        };
        s.text(
            671,
            176,
            -size,
            BRIGHT,
            &cut(&title, (449. / (size as f32 * 0.4)) as usize),
        );
        s.text(
            674,
            208,
            21,
            PAPER,
            &if now.is_null() {
                "Choose a track".into()
            } else {
                cut(&artist(now), 40)
            },
        );
        s.txt(675, 234, DIM, &cut(name(&now["album"]), 49));
        if !now.is_null() {
            let liked = a.liked.contains(uri(now));
            self.button(
                s,
                1135,
                158,
                if liked { "[*] Liked" } else { "[ ] Like " },
                if liked { ACCENT } else { DIM },
                Like(NOW),
            );
            self.button(s, 1185, 202, "[...]", DIM, Options(NOW))
        }
        art::spectrum(s, a.spin, a.wave);
        self.hit(s, 674, 245, 566, 65, Wave);
        let total = ms(now);
        s.txt(675, 344, PAPER, &fmt(a.pos));
        s.txt(
            if total >= 600000 { 1199 } else { 1204 },
            344,
            PAPER,
            &fmt(total),
        );
        let count = (a.pos * 45 / total.max(1)).min(44) as usize;
        s.txt(726, 344, LINE, &format!("[{}]", "-".repeat(45)));
        s.txt(736, 344, WHITE, &"=".repeat(count));
        s.txt(736 + 10 * count as i32, 344, ACCENT, "#");
        self.hit(s, 732, 323, 460, 31, Seek);
        self.button(s, 675, 393, "[|<<]", BRIGHT, Skip(-1));
        self.solid(
            s,
            739,
            393,
            if a.playing { "|| PAUSE" } else { " > PLAY " },
            WHITE,
            Play,
        );
        self.button(s, 855, 393, "[>>|]", BRIGHT, Skip(1));
        self.button(
            s,
            923,
            393,
            "[S]",
            if a.shuffle { ACCENT } else { DIM },
            Shuffle,
        );
        self.button(
            s,
            965,
            393,
            if a.repeat == 2 { "[1]" } else { "[R]" },
            if a.repeat > 0 { ACCENT } else { DIM },
            Repeat,
        );
        self.button(
            s,
            1027,
            393,
            if a.vol > 0 { "VOL" } else { "MUT" },
            PAPER,
            Mute,
        );
        s.txt(1070, 393, LINE, "[...........]");
        s.txt(
            1080,
            393,
            BRIGHT,
            &"#".repeat(((a.vol * 11 + 50) / 100) as usize),
        );
        s.txt(1200, 393, PAPER, &format!("{:>3}%", a.vol));
        self.hit(s, 1070, 370, 130, 33, Volume);
    }
    fn list(&mut self, s: &mut Screen, a: &App) {
        let search = a.live && a.view == "search";
        let title = cut(&a.title.to_uppercase(), if search { 19 } else { 42 });
        s.panel(290, 472, 97, 13, &title);
        if search {
            s.rect(555, 455, 419, 23, BLACK);
            let mut x = 558;
            for (i, label) in TYPES.iter().enumerate() {
                self.button(
                    s,
                    x,
                    472,
                    &format!("[{label}]"),
                    if i == a.tab { ACCENT } else { DIM },
                    Kind(i),
                );
                x += (label.len() as i32 + 3) * 10
            }
        }
        if a.more {
            s.rect(1000, 456, 89, 20, BLACK);
            self.button(s, 1002, 472, "[+ More]", ACCENT, More);
        }
        let len = a.rows.len();
        let count = if len > 6 {
            format!("{}-{} / {len}", a.scroll + 1, a.scroll + 6)
        } else if len == 1 {
            "1 item".into()
        } else {
            format!("{len} items")
        };
        let end = 1230 - count.len() as i32 * 10;
        s.rect(end - 10, 456, 1240 - end + 10, 20, BLACK);
        s.txt(end, 472, DIM, &count);
        s.txt(315, 505, DIM, "#");
        self.button(
            s,
            370,
            505,
            if a.sort == 1 { "TITLE ^" } else { "TITLE" },
            DIM,
            Sort(1),
        );
        s.txt(
            689,
            505,
            DIM,
            if a.sort == 2 { "ARTIST ^" } else { "ARTIST" },
        );
        self.hit(s, 687, 484, 110, 27, Sort(2));
        s.txt(922, 505, DIM, "ALBUM");
        s.txt(1132, 505, DIM, "TIME");
        s.txt(310, 522, LINE, &"-".repeat(93));
        if len == 0 {
            s.txt(
                335,
                575,
                DIM,
                if a.loading {
                    "Loading..."
                } else if a.view == "history" {
                    "Play a song to start your history."
                } else if a.view == "search" {
                    "No results found."
                } else {
                    "No tracks yet."
                },
            )
        }
        for (i, t) in a.rows.iter().enumerate().skip(a.scroll).take(6) {
            let y = 548 + 32 * (i - a.scroll) as i32;
            let active = !uri(t).is_empty() && uri(t) == uri(&a.now);
            let over = self.hit(s, 305, y - 21, 933, 30, Select(i));
            if over || active {
                s.rect(305, y - 21, 933, 30, if over { HOVER } else { DARK })
            }
            let c = if active { WHITE } else { PAPER };
            if i == a.cursor {
                s.txt(306, y, ACCENT, ">")
            }
            s.txt(
                322,
                y,
                if active { ACCENT } else { DIM },
                &format!("{:02}", i + 1),
            );
            s.txt(370, y, c, &cut(name(t), 29));
            s.txt(
                689,
                y,
                if active { BRIGHT } else { DIM },
                &cut(&artist(t), 21),
            );
            if val(t, "type") == "track" {
                s.txt(922, y, DIM, &cut(name(&t["album"]), 18));
                s.txt(1132, y, c, &fmt(ms(t)));
                let liked = a.liked.contains(uri(t));
                self.button(
                    s,
                    1190,
                    y,
                    if liked { "*" } else { "-" },
                    if liked { ACCENT } else { LINE },
                    Like(i),
                );
                self.button(s, 1212, y, "...", DIM, Options(i));
            } else {
                s.txt(922, y, DIM, &format!("[{}]", val(t, "type")))
            }
        }
        if len > 6 {
            let j = (a.scroll * 158 / (len - 6)) as i32;
            s.txt(1250, 548 + j, WHITE, "#");
        }
    }
    pub fn draw(&mut self, s: &mut Screen, a: &App) {
        self.hits.clear();
        s.clear();
        art::masthead(s);
        let over = self.hit(s, 462, 22, 468, 48, Edit("search"));
        let color = if over { BRIGHT } else { DIM };
        s.rule(463, 33, 46, LINE, false);
        s.rule(463, 74, 46, LINE, false);
        s.txt(463, 54, color, "|");
        s.txt(913, 54, color, "|");
        s.txt(484, 54, WHITE, "[/]");
        s.txt(
            533,
            54,
            color,
            &if a.query.is_empty() {
                "Search tracks, artists, albums".into()
            } else {
                cut(&a.query, 36)
            },
        );
        if a.live {
            self.button(
                s,
                984,
                55,
                &format!("[ Spotify / {} ]", cut(&a.account, 12)),
                PAPER,
                Open("account"),
            );
        } else {
            self.solid(s, 1000, 54, "[ Connect Spotify ]", PAPER, Edit("login"));
        }
        self.side(s, a);
        self.player(s, a);
        self.list(s, a);
        if !a.modal.is_empty() {
            self.modal(s, a)
        }
        if !a.status.is_empty() {
            s.rect(20, 746, 1240, 40, DARK);
            s.txt(35, 773, ACCENT, &cut(&a.status, 118))
        } else if a.modal.is_empty() {
            s.txt(
                24,
                774,
                ACCENT,
                if a.live { "SPOTIFY" } else { "DEMO MODE" },
            );
            self.button(s, 173, 774, "[Space] Play/Pause", DIM, Play);
            self.button(
                s,
                393,
                774,
                "[S] Shuffle",
                if a.shuffle { ACCENT } else { DIM },
                Shuffle,
            );
            self.button(
                s,
                541,
                774,
                ["[R] Repeat", "[R] All", "[R] One"][a.repeat],
                if a.repeat > 0 { ACCENT } else { DIM },
                Repeat,
            );
            self.button(
                s,
                695,
                774,
                &format!("[D] {}", cut(&a.device, 21)),
                DIM,
                Devices,
            );
            self.button(s, 994, 774, "[F1] Help", BRIGHT, Open("help"));
            s.txt(
                1165,
                774,
                WHITE,
                &chrono::Local::now().format("%H:%M:%S").to_string(),
            );
        }
        s.finish(a.crt)
    }

    fn modal(&mut self, s: &mut Screen, a: &App) {
        s.dim();
        self.hits.clear();
        s.rect(306, 191, 668, 465, BLACK);
        let title = match a.modal {
            "login" => "CONNECT SPOTIFY",
            "waiting" | "exchange" | "restore" => "SPOTIFY SIGN-IN",
            "search" => "SEARCH",
            "new" => "NEW PLAYLIST",
            "add" => "ADD TO PLAYLIST",
            "devices" => "PLAYBACK DEVICES",
            "options" => "TRACK OPTIONS",
            "account" => "SPOTIFY ACCOUNT",
            _ => "KEYBOARD & DISPLAY",
        };
        s.panel(310, 210, 66, 21, title);
        s.rect(867, 192, 80, 25, BLACK);
        self.button(s, 880, 210, "[Esc]", DIM, Close);
        match a.modal {
            "search" | "new" | "login" => {
                if a.modal == "login" {
                    s.txt(
                        345,
                        253,
                        PAPER,
                        "1. Create a personal Web API app with Spotify Premium.",
                    );
                    self.button(s, 375, 286, "[ Open Spotify Dashboard ]", BRIGHT, Dashboard);
                    s.txt(345, 331, PAPER, "2. Register this redirect URI and save.");
                    s.txt(375, 363, DIM, spotify::REDIRECT);
                    self.button(s, 808, 363, "[Copy]", BRIGHT, Copy);
                    s.txt(
                        345,
                        410,
                        PAPER,
                        "3. Paste the public Client ID. Never paste a secret.",
                    );
                } else {
                    s.text(
                        344,
                        310,
                        -41,
                        BRIGHT,
                        if a.modal == "new" {
                            "Playlist name"
                        } else {
                            "Search"
                        },
                    );
                    s.txt(
                        345,
                        360,
                        DIM,
                        if a.modal == "search" && a.live {
                            "Tracks, artists, albums and playlists"
                        } else if a.modal == "search" {
                            "Search the local demo tracks"
                        } else if a.live {
                            "Create a private playlist on Spotify"
                        } else {
                            "Create a local demo playlist"
                        },
                    )
                }
                s.rect(345, 430, 590, 45, DARK);
                s.txt(356, 458, WHITE, ">");
                let input: String = a
                    .input
                    .chars()
                    .skip(a.input.chars().count().saturating_sub(45))
                    .collect();
                s.txt(383, 458, PAPER, &format!("{input}_"));
                self.button(s, 848, 458, "[Paste]", BRIGHT, Paste);
                self.solid(
                    s,
                    345,
                    530,
                    match a.modal {
                        "new" => "[ Create playlist ]",
                        "search" => "[ Search ]",
                        _ => "[ Sign in with Spotify ]",
                    },
                    PAPER,
                    Submit,
                );
                self.button(s, 825, 530, "[ Cancel ]", DIM, Close)
            }
            "restore" => {
                s.txt(
                    345,
                    310,
                    PAPER,
                    "Restoring Spotify from your desktop keyring...",
                );
                self.button(s, 345, 535, "[ Cancel ]", DIM, Close)
            }
            "exchange" => {
                s.txt(
                    345,
                    310,
                    PAPER,
                    "Spotify replied. Connecting to your account...",
                );
                self.button(s, 345, 535, "[ Cancel ]", DIM, Close)
            }
            "waiting" => {
                let left = 300u64.saturating_sub(a.started.elapsed().as_secs());
                s.txt(
                    345,
                    263,
                    PAPER,
                    "Approve WaveTerm, then click Enable audio in Firefox.",
                );
                s.txt(
                    345,
                    299,
                    DIM,
                    "No tab? Copy the sign-in link and paste it in Firefox.",
                );
                if !a.link.is_empty() {
                    self.solid(s, 345, 358, "[ Open browser ]", WHITE, Reopen);
                    self.button(s, 570, 358, "[ Copy sign-in link ]", ACCENT, Copy);
                }
                s.txt(
                    345,
                    421,
                    DIM,
                    "If Spotify reports an invalid redirect URI, register",
                );
                s.txt(345, 451, BRIGHT, spotify::REDIRECT);
                s.txt(345, 481, DIM, "in your Spotify app settings and try again.");
                self.button(s, 345, 547, "[ Cancel ]", DIM, Close);
                s.txt(
                    691,
                    547,
                    ACCENT,
                    &format!("Link expires in {}:{:02}", left / 60, left % 60),
                )
            }
            "options" => {
                s.text(345, 286, -38, BRIGHT, &cut(name(&a.selected), 35));
                s.txt(345, 322, PAPER, &cut(&artist(&a.selected), 54));
                self.button(s, 345, 388, "[ Add to queue ]", BRIGHT, Enqueue);
                self.button(s, 345, 436, "[ Add to playlist ]", BRIGHT, Open("add"));
                if a.live {
                    self.button(s, 345, 484, "[ Open in Spotify ]", BRIGHT, Launch)
                }
            }
            "account" => {
                s.txt(
                    345,
                    295,
                    PAPER,
                    &format!("Signed in as {}", cut(&a.account, 40)),
                );
                s.txt(
                    345,
                    333,
                    DIM,
                    if a.remembered {
                        "Automatic sign-in is on. Disconnect to forget this account."
                    } else {
                        "Session only. Unlock your keyring and reconnect to save."
                    },
                );
                self.button(s, 345, 390, "[ Select device ]", WHITE, Devices);
                self.button(s, 345, 461, "[ Disconnect Spotify ]", ACCENT, Logout)
            }
            "devices" if !a.live => {
                s.txt(345, 294, PAPER, "Demo tracks play on this computer.");
                s.txt(
                    345,
                    348,
                    DIM,
                    "Spotify audio uses the WaveTerm tab in Firefox.",
                );
                self.solid(s, 345, 490, "[ Connect Spotify ]", PAPER, Edit("login"))
            }
            "devices" | "add" => {
                let devices = a.modal == "devices";
                let data = if devices { &a.devices } else { &a.lists };
                if data.is_empty() {
                    s.txt(
                        345,
                        303,
                        PAPER,
                        if devices {
                            "Enable audio in the WaveTerm Firefox tab."
                        } else {
                            "Create a playlist first with the [+] button."
                        },
                    );
                    if devices {
                        s.txt(345, 354, DIM, &cut(&a.audio_hint, 55))
                    }
                }
                for (i, d) in data.iter().enumerate().skip(a.add_offset).take(7) {
                    let y = 263 + (i - a.add_offset) as i32 * 36;
                    self.button(
                        s,
                        345,
                        y,
                        &format!("[{:02}] {}", i + 1, cut(name(d), 48)),
                        if d["is_active"] == true {
                            ACCENT
                        } else {
                            BRIGHT
                        },
                        if devices { Transfer(i) } else { Add(i) },
                    )
                }
                if devices {
                    self.button(s, 345, 550, "[ Refresh ]", DIM, Devices);
                    self.button(s, 481, 550, "[ Reopen audio tab ]", ACCENT, AudioTab)
                }
                if data.len() > 7 {
                    self.button(s, 712, 550, "[ Prev ]", DIM, Scroll(-7));
                    self.button(s, 830, 550, "[ Next ]", DIM, Scroll(7))
                }
            }
            _ => {
                for (i, (k, v)) in [
                    ("Space", "Play / pause"),
                    ("Left / Right", "Previous / next track"),
                    ("Up / Down, Enter", "Select and play a row"),
                    ("1 - 5, /", "Library views and search"),
                    ("S, R, M", "Shuffle, repeat, mute"),
                    ("D, L, N", "Devices, like current song, new playlist"),
                    ("F5, F11", "Refresh library, fullscreen"),
                    ("V, C", "Switch display, toggle CRT scanlines"),
                    ("Mouse wheel", "Scroll lists and playlists"),
                    ("Ctrl+Q", "Quit WaveTerm and end audio session"),
                ]
                .iter()
                .enumerate()
                {
                    let y = 249 + i as i32 * 28;
                    s.txt(345, y, ACCENT, k);
                    s.txt(542, y, PAPER, v)
                }
                self.button(
                    s,
                    345,
                    552,
                    if a.crt { "[ CRT on ]" } else { "[ CRT off ]" },
                    WHITE,
                    Crt,
                );
                self.button(
                    s,
                    486,
                    552,
                    if a.wave {
                        "[ Waveform ]"
                    } else {
                        "[ Spectrum ]"
                    },
                    BRIGHT,
                    Wave,
                );
                s.txt(646, 552, ACCENT, "X quits app");
                self.button(s, 824, 552, "[ Refresh ]", DIM, Refresh);
                self.button(
                    s,
                    345,
                    592,
                    if a.overlay_enabled {
                        "[ Overlay ON ]"
                    } else {
                        "[ Overlay OFF ]"
                    },
                    ACCENT,
                    ToggleOverlay,
                );
                self.button(
                    s,
                    530,
                    592,
                    if a.overlay_remember {
                        "[ Remember ON ]"
                    } else {
                        "[ Remember OFF ]"
                    },
                    PAPER,
                    ToggleRemember,
                );
                self.button(s, 760, 592, "[ Reset position ]", DIM, ResetOverlay)
            }
        }
    }
}
