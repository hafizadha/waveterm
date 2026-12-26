use crate::{
    audio::Audio,
    spotify::{self, Reply, Request},
};
use serde_json::{Value as V, json};
use std::{
    collections::HashSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
pub const NAV: [(&str, &str); 6] = [
    ("queue", "Play queue"),
    ("liked", "Liked songs"),
    ("history", "Recently played"),
    ("top", "Top tracks"),
    ("albums", "Albums"),
    ("search", "Search"),
];
pub const TYPES: [&str; 4] = ["tracks", "artists", "albums", "playlists"];
pub fn val<'a>(t: &'a V, k: &str) -> &'a str {
    t[k].as_str().unwrap_or("")
}
pub fn name(t: &V) -> &str {
    val(t, "name")
}
pub fn uri(t: &V) -> &str {
    val(t, "uri")
}
pub fn ms(t: &V) -> u64 {
    t["duration_ms"].as_u64().unwrap_or(0)
}
pub fn fmt(ms: u64) -> String {
    format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
}
pub fn items(v: &V) -> Vec<V> {
    v.as_array().cloned().unwrap_or_default()
}
pub fn artist(t: &V) -> String {
    if let Some(a) = t["artists"].as_array() {
        a.iter().map(name).collect::<Vec<_>>().join(", ")
    } else {
        val(&t["owner"], "display_name").into()
    }
}
fn samples() -> Vec<V> {
    [("Midnight Run","Neon Vector","Night Drive",37500),("Horizon Line","Solar Drift","Afterglow",23000),("Metro Pulse","Circuit Boy","City Lights",25000),("Slow Motion","June Static","Daydreams",27000),("Hyperdrive","Bit Runner","Arcade 86",20000),("Low Orbit","Aster Vale","Outer Worlds",19000)]
 .iter().enumerate().map(|(i,(n,a,b,d))|json!({"id":i.to_string(),"uri":format!("demo:{i}"),"name":n,"artists":[{"name":a}],"album":{"name":b,"id":i.to_string(),"type":"album","artists":[{"name":a}]},"duration_ms":d,"type":"track"})).collect()
}
fn playlists() -> Vec<V> {
    [
        ("Night Drive", vec![0, 1, 2, 4, 3, 5]),
        ("Analog Dreams", vec![1, 5, 0]),
        ("Deep Focus", vec![3, 5, 1]),
        ("Arcade Nights", vec![4, 2, 0]),
        ("After Hours", vec![2, 1, 3, 5]),
    ]
    .iter()
    .enumerate()
    .map(|(i, (n, q))| json!({"id":format!("p{i}"),"name":n,"songs":q}))
    .collect()
}
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Nav(usize),
    Playlist(usize),
    Edit(&'static str),
    Open(&'static str),
    Close,
    Submit,
    Copy,
    Reopen,
    AudioTab,
    Paste,
    Dashboard,
    Logout,
    Select(usize),
    Like(usize),
    Options(usize),
    Enqueue,
    Add(usize),
    Launch,
    Play,
    Skip(i32),
    Seek,
    Volume,
    Shuffle,
    Repeat,
    Wave,
    Crt,
    ToggleOverlay,
    ToggleRemember,
    ResetOverlay,
    Devices,
    Transfer(usize),
    Kind(usize),
    More,
    Scroll(i32),
    Side(i32),
    Refresh,
    Mute,
    Sort(usize),
}
pub const NOW: usize = usize::MAX;
pub struct App {
    pub live: bool,
    pub remembered: bool,
    pub account: String,
    pub audio: Option<Audio>,
    pub playing: bool,
    pub now: V,
    pub pos: u64,
    pub vol: u64,
    pub shuffle: bool,
    pub repeat: usize,
    pub wave: bool,
    pub crt: bool,
    pub overlay_enabled: bool,
    pub overlay_remember: bool,
    pub overlay_position: Option<(i32, i32)>,
    pub quick_query: String,
    pub quick_busy: bool,
    pub quick_played: u64,
    pub quick_error: String,
    pub device: String,
    pub devices: Vec<V>,
    pub lists: Vec<V>,
    pub side: usize,
    pub rows: Vec<V>,
    pub view: &'static str,
    pub title: String,
    pub context: V,
    pub tab: usize,
    pub query: String,
    pub scroll: usize,
    pub cursor: usize,
    pub more: bool,
    pub loading: bool,
    pub liked: HashSet<String>,
    pub modal: &'static str,
    pub input: String,
    pub selected: V,
    pub link: String,
    pub started: Instant,
    pub status: String,
    pub spin: f32,
    pub add_offset: usize,
    pub sort: usize,
    demo: Vec<V>,
    queue: Vec<V>,
    idx: usize,
    recent: Vec<V>,
    known: HashSet<String>,
    muted: u64,
    offset: usize,
    request: u64,
    last_poll: Instant,
    sdk_state_at: Option<Instant>,
    sdk_sequence: u64,
    last_update: Instant,
    poll: bool,
    notice: Instant,
    api: spotify::Worker,
    cancel: Arc<AtomicBool>,
    prefs: Option<std::path::PathBuf>,
    client: String,
    device_id: String,
    pub local_id: String,
    pub audio_hint: String,
    audio_url: String,
    remote: bool,
    pending_play: Option<V>,
}
impl App {
    pub fn new(audio: Option<Audio>, prefs: Option<std::path::PathBuf>) -> Self {
        let demo = samples();
        let cancel = Arc::new(AtomicBool::new(false));
        let saved: V = prefs
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(V::Null);
        let mut a = Self {
            live: false,
            remembered: false,
            account: String::new(),
            audio,
            playing: false,
            now: demo[0].clone(),
            pos: 0,
            vol: 65,
            shuffle: false,
            repeat: 0,
            wave: saved["wave"] == true,
            overlay_enabled: saved["overlay_enabled"] != false,
            overlay_remember: saved["overlay_remember"] != false,
            overlay_position: saved["overlay_position"]
                .as_array()
                .and_then(|v| Some((v.first()?.as_i64()? as i32, v.get(1)?.as_i64()? as i32))),
            quick_query: String::new(),
            quick_busy: false,
            quick_played: 0,
            quick_error: String::new(),
            crt: saved["crt"] != false,
            device: "This computer".into(),
            devices: vec![],
            lists: serde_json::from_value(saved["lists"].clone()).unwrap_or_else(|_| playlists()),
            side: 0,
            rows: demo.clone(),
            view: "queue",
            title: "Play queue".into(),
            context: V::Null,
            tab: 0,
            query: String::new(),
            scroll: 0,
            cursor: 0,
            more: false,
            loading: false,
            liked: serde_json::from_value(saved["liked"].clone())
                .unwrap_or_else(|_| HashSet::from(["demo:0".into(), "demo:3".into()])),
            modal: "",
            input: String::new(),
            selected: V::Null,
            link: String::new(),
            started: Instant::now(),
            status: String::new(),
            spin: 0.,
            add_offset: 0,
            sort: 0,
            queue: demo.clone(),
            demo,
            idx: 0,
            recent: vec![],
            known: HashSet::new(),
            muted: 65,
            offset: 0,
            request: 0,
            last_poll: Instant::now(),
            sdk_state_at: None,
            sdk_sequence: 0,
            last_update: Instant::now(),
            poll: false,
            notice: Instant::now(),
            api: spotify::spawn(cancel.clone()),
            cancel,
            prefs,
            client: std::env::var("SPOTIFY_CLIENT_ID")
                .unwrap_or_else(|_| val(&saved, "client").to_string()),
            device_id: String::new(),
            local_id: String::new(),
            audio_url: String::new(),
            audio_hint: String::new(),
            remote: false,
            pending_play: None,
        };
        a.load("queue", V::Null);
        a
    }
    fn save(&self) {
        if let Some(p) = &self.prefs {
            let mut v: V = std::fs::read(p)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(json!({}));
            v["client"] = json!(self.client);
            v["wave"] = json!(self.wave);
            v["overlay_enabled"] = json!(self.overlay_enabled);
            v["overlay_remember"] = json!(self.overlay_remember);
            v["overlay_position"] = json!(self.overlay_position);
            v["crt"] = json!(self.crt);
            if !self.live {
                v["lists"] = json!(self.lists);
                v["liked"] = json!(self.liked)
            }
            let _ = std::fs::write(p, v.to_string());
        }
    }
    pub fn save_overlay_position(&mut self, p: (i32, i32)) {
        if self.overlay_remember {
            self.overlay_position = Some(p);
            self.save();
        }
    }
    pub fn quick_search(&mut self, q: String) {
        let q = q.trim().to_owned();
        if q.is_empty() {
            return;
        }
        self.quick_query = q.clone();
        self.quick_error.clear();
        if self.live {
            self.quick_busy = true;
            self.send("quick_search", json!({"q":q}));
        } else {
            let demo = samples();
            if let Some(t) = demo.iter().find(|t| {
                format!("{} {}", name(t), artist(t))
                    .to_lowercase()
                    .contains(&q.to_lowercase())
            }) {
                self.queue = vec![t.clone()];
                self.play_demo(0);
                self.quick_played += 1;
            } else {
                self.quick_error = "No matching songs".into();
            }
        }
    }
    pub fn say(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.notice = Instant::now()
    }
    pub fn editing(&self) -> bool {
        matches!(self.modal, "search" | "new" | "login")
    }
    fn send(&self, op: &'static str, args: V) {
        let _ = self.api.tx.send(Request {
            op,
            args,
            generation: self.request,
        });
    }
    pub fn restore(&mut self) {
        if self.client.len() == 32 {
            self.modal = "restore";
            self.send("restore", json!({"client":self.client}))
        }
    }
    fn player(&mut self) {
        if !self.poll {
            self.send("player", json!({}));
            self.poll = true;
            self.last_poll = Instant::now()
        }
    }
    fn call(&mut self, op: &'static str, mut args: V) {
        if self.device_id.is_empty() {
            if args["quick"] == true {
                self.quick_error = "Enable audio in the WaveTerm audio tab, then retry.".into();
            }
            if op == "play" {
                self.pending_play = Some(args);
            }
            self.say("Click Enable audio in the WaveTerm Firefox tab. Press D to reopen it.");
            self.act(Act::Devices, 0);
            return;
        }
        args["sdk"] = json!(!self.remote && self.device_id == self.local_id);
        args["device"] = json!(self.device_id);
        self.send(op, args)
    }
    fn load(&mut self, op: &'static str, obj: V) {
        self.request += 1;
        self.scroll = 0;
        self.cursor = 0;
        self.sort = 0;
        self.offset = 0;
        self.more = false;
        self.view = op;
        if op != "search" {
            self.query.clear()
        }
        self.context = obj;
        self.rows.clear();
        self.title = if op == "search" {
            format!("Search / {}", self.query)
        } else {
            NAV.iter()
                .find(|n| n.0 == op)
                .map(|p| p.1)
                .unwrap_or(name(&self.context))
                .to_string()
        };
        if self.live {
            self.fetch();
            return;
        }
        self.rows = match op {
            "liked" => self
                .demo
                .iter()
                .filter(|t| self.liked.contains(uri(t)))
                .cloned()
                .collect(),
            "history" => self.recent.clone(),
            "top" => [2, 4, 0, 3, 1, 5]
                .iter()
                .map(|&i| self.demo[i].clone())
                .collect(),
            "albums" => self.demo.iter().map(|t| t["album"].clone()).collect(),
            "album" => self
                .demo
                .iter()
                .filter(|t| t["album"]["id"] == self.context["id"])
                .cloned()
                .collect(),
            "playlist" => items(&self.context["songs"])
                .iter()
                .filter_map(|v| self.demo.get(v.as_u64()? as usize).cloned())
                .collect(),
            "search" => self
                .demo
                .iter()
                .filter(|t| {
                    format!("{} {} {}", name(t), artist(t), name(&t["album"]))
                        .to_lowercase()
                        .contains(&self.query.to_lowercase())
                })
                .cloned()
                .collect(),
            _ => self.queue.clone(),
        };
    }
    fn fetch(&mut self) {
        self.loading = true;
        self.send(
            self.view,
            json!({"q":self.query,"id":self.context["id"],"offset":self.offset}),
        )
    }
    pub fn track(&self, i: usize) -> V {
        if i == NOW {
            self.now.clone()
        } else {
            self.rows.get(i).cloned().unwrap_or(V::Null)
        }
    }
    fn sync_audio(&mut self) {
        if let Some(a) = &mut self.audio {
            let i = val(&self.now, "id").parse().unwrap_or(0);
            a.update(i, self.pos, self.vol, self.playing)
        } else if self.playing {
            self.playing = false;
            self.say("No audio output available. Check your sound settings.")
        }
    }
    fn play_demo(&mut self, i: usize) {
        if self.queue.is_empty() {
            return;
        }
        self.idx = i % self.queue.len();
        self.pos = 0;
        self.now = self.queue[self.idx].clone();
        if self.view == "queue" && self.sort == 0 {
            self.cursor = self.idx;
            self.scroll = self.scroll.min(self.idx).max(self.idx.saturating_sub(5));
        }
        if self.recent.first() != Some(&self.now) {
            self.recent.insert(0, self.now.clone());
            self.recent.truncate(50)
        }
        self.playing = true;
        self.sync_audio();
        if self.view == "history" {
            self.rows = self.recent.clone()
        }
    }
    fn skip(&mut self, n: i32, end: bool) {
        if self.live {
            self.call(if n < 0 { "previous" } else { "next" }, json!({}));
            return;
        }
        let len = self.queue.len();
        if len == 0 {
            return;
        }
        if n < 0 && self.pos > 3000 || end && self.repeat == 2 {
            self.play_demo(self.idx)
        } else if self.shuffle && len > 1 {
            self.play_demo((self.idx + 1 + rand::random::<usize>() % (len - 1)) % len)
        } else if end && self.idx + 1 == len && self.repeat == 0 {
            self.pos = 0;
            self.playing = false;
            self.sync_audio()
        } else {
            self.play_demo((self.idx as i32 + n).rem_euclid(len as i32) as usize)
        }
    }
    fn check(&self, songs: &[V]) {
        for batch in songs.chunks(40) {
            let uris: Vec<_> = batch
                .iter()
                .map(uri)
                .filter(|u| u.starts_with("spotify:track:") && !self.known.contains(*u))
                .collect();
            if !uris.is_empty() {
                self.send("check", json!({"uri":uris.join(",")}))
            }
        }
    }
    fn select(&mut self, i: usize) {
        if i >= self.rows.len() {
            return;
        }
        self.cursor = i;
        let row = self.rows[i].clone();
        match val(&row, "type") {
            "album" => return self.load("album", row),
            "artist" => return self.load("artist", row),
            "playlist" => return self.load("playlist", row),
            _ => (),
        }
        if !self.live {
            if self.view != "queue" || self.sort != 0 {
                self.queue = self.rows.clone()
            }
            self.play_demo(i);
            return;
        }
        let source = if matches!(self.view, "playlist" | "album") && self.sort == 0 {
            json!({"context_uri":uri(&self.context),"offset":{"position":row["wave_pos"]}})
        } else {
            let songs: Vec<_> = self.rows[i..].iter().take(80).map(uri).collect();
            json!({"uris":songs})
        };
        self.call("play", json!({"source":source}))
    }
    pub fn close(&mut self) {
        if matches!(self.modal, "waiting" | "exchange" | "restore") {
            self.cancel.store(true, Ordering::Relaxed);
            self.cancel = Arc::new(AtomicBool::new(false));
            self.api = spotify::spawn(self.cancel.clone());
            self.link.clear();
        }
        self.modal = "";
        self.input.clear();
        self.add_offset = 0;
    }
    fn submit(&mut self) {
        let input = self.input.trim().to_string();
        if input.is_empty() {
            return;
        }
        match self.modal {
            "search" => {
                self.tab = 0;
                self.query = input;
                self.close();
                self.load("search", V::Null)
            }
            "new" => {
                self.close();
                if self.live {
                    self.send("create", json!({"name":input}))
                } else {
                    let p = json!({"name":input,"songs":[],"id":format!("p{}",self.lists.len())});
                    self.lists.insert(0, p.clone());
                    self.side = 0;
                    self.save();
                    self.load("playlist", p)
                }
            }
            "login" => {
                if input.len() != 32 || !input.bytes().all(|b| b.is_ascii_hexdigit()) {
                    self.say("Paste the 32-character Client ID.");
                    return;
                }
                self.client = input;
                self.save();
                self.cancel.store(false, Ordering::Relaxed);
                self.modal = "waiting";
                self.started = Instant::now();
                self.status.clear();
                self.send("login", json!({"client":self.client}))
            }
            _ => (),
        }
    }
    pub fn act(&mut self, action: Act, x: i32) {
        use Act::*;
        match action {
            Close => self.close(),
            Submit => self.submit(),
            Edit(k) => {
                self.modal = k;
                self.input = match k {
                    "login" => self.client.clone(),
                    "search" => self.query.clone(),
                    _ => String::new(),
                };
                self.status.clear()
            }
            Open(k) => {
                self.modal = k;
                self.add_offset = 0
            }
            Dashboard => {
                if let Err(e) = spotify::open(spotify::DASH) {
                    self.say(e)
                }
            }
            Logout => {
                self.send("logout", json!({}));
                self.say("Removing the saved Spotify sign-in...");
            }
            Nav(i) => {
                if i == 5 {
                    self.act(Edit("search"), 0)
                } else {
                    self.load(NAV[i].0, V::Null)
                }
            }
            Playlist(i) => {
                if let Some(p) = self.lists.get(i) {
                    self.load("playlist", p.clone())
                }
            }
            Select(i) => self.select(i),
            Like(i) => {
                let t = self.track(i);
                let u = uri(&t);
                if u.is_empty() {
                    return;
                }
                if self.live {
                    self.send(
                        if self.liked.contains(u) {
                            "unlike"
                        } else {
                            "like"
                        },
                        json!({"uri":u}),
                    )
                } else {
                    if !self.liked.remove(u) {
                        self.liked.insert(u.into());
                    }
                    if self.view == "liked" {
                        self.load("liked", V::Null)
                    }
                    self.save()
                }
            }
            Options(i) => {
                self.selected = self.track(i);
                self.modal = "options"
            }
            Add(i) => {
                if i >= self.lists.len() {
                    return;
                }
                self.close();
                if self.live {
                    self.send(
                        "add",
                        json!({"uri":uri(&self.selected),"id":self.lists[i]["id"]}),
                    )
                } else {
                    if let Some(q) = self.lists[i]["songs"].as_array_mut() {
                        q.push(json!(
                            val(&self.selected, "id").parse::<usize>().unwrap_or(0)
                        ))
                    }
                    self.save();
                    self.say("Added to playlist.");
                    if self.context["id"] == self.lists[i]["id"] {
                        self.load("playlist", self.lists[i].clone())
                    }
                }
            }
            Enqueue => {
                self.close();
                if self.live {
                    self.call("enqueue", json!({"uri":uri(&self.selected)}))
                } else {
                    self.queue.push(self.selected.clone());
                    if self.view == "queue" {
                        self.sort = 0;
                        self.rows = self.queue.clone()
                    }
                    self.say("Added to queue.")
                }
            }
            Launch => {
                let id = val(&self.selected, "id");
                if id.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    let _ = spotify::open(&format!("https://open.spotify.com/track/{id}"));
                }
                self.close()
            }
            Play => {
                if self.live {
                    if self.now.is_null() {
                        if self.rows.first().is_some_and(|t| val(t, "type") == "track") {
                            self.select(0)
                        } else {
                            self.say("Select a track first.")
                        }
                    } else {
                        self.call(if self.playing { "pause" } else { "play" }, json!({}))
                    }
                } else if !self.playing && self.pos == 0 {
                    self.play_demo(self.idx)
                } else {
                    self.playing = !self.playing;
                    self.sync_audio()
                }
            }
            Skip(n) => self.skip(n, false),
            Seek => {
                let p = (x - 735).clamp(0, 450) as u64 * ms(&self.now) / 450;
                if self.live {
                    self.call("seek", json!({"value":p}))
                } else {
                    self.pos = p;
                    self.sync_audio()
                }
            }
            Volume | Mute => {
                let v = if action == Mute {
                    if self.vol > 0 {
                        self.muted = self.vol;
                        0
                    } else {
                        self.muted
                    }
                } else {
                    (x - 1085).clamp(0, 110) as u64 * 100 / 110
                };
                if self.live {
                    self.call("volume", json!({"value":v}))
                } else {
                    self.vol = v;
                    self.sync_audio()
                }
            }
            Shuffle => {
                if self.live {
                    self.call("shuffle", json!({"value":(!self.shuffle).to_string()}))
                } else {
                    self.shuffle = !self.shuffle
                }
            }
            Repeat => {
                let r = (self.repeat + 1) % 3;
                if self.live {
                    self.call("repeat", json!({"value":(["off","context","track"][r])}))
                } else {
                    self.repeat = r
                }
            }
            Wave => {
                self.wave = !self.wave;
                self.save()
            }
            ToggleOverlay => {
                self.overlay_enabled = !self.overlay_enabled;
                self.save();
            }
            ToggleRemember => {
                self.overlay_remember = !self.overlay_remember;
                self.save();
            }
            ResetOverlay => {
                self.overlay_position = None;
                self.save();
            }
            Crt => {
                self.crt = !self.crt;
                self.save()
            }
            Devices => {
                self.modal = "devices";
                self.add_offset = 0;
                if self.live {
                    self.send("devices", json!({}))
                }
            }
            Transfer(i) => {
                if let Some(d) = self.devices.get(i) {
                    self.send(
                        "transfer",
                        json!({"device":val(d,"id"),"playing":self.playing}),
                    );
                    self.device_id = val(d, "id").into();
                    self.remote = self.device_id != self.local_id;
                    self.device = name(d).into();
                    self.close()
                }
            }
            Kind(i) => {
                self.tab = i;
                self.load("search", V::Null)
            }
            More => {
                if self.more && !self.loading {
                    self.fetch()
                }
            }
            Scroll(n) => {
                if matches!(self.modal, "add" | "devices") {
                    let len = if self.modal == "add" {
                        self.lists.len()
                    } else {
                        self.devices.len()
                    };
                    self.add_offset = self
                        .add_offset
                        .saturating_add_signed(n as isize)
                        .min(len.saturating_sub(7))
                } else if self.modal.is_empty() {
                    self.scroll = self
                        .scroll
                        .saturating_add_signed(n as isize)
                        .min(self.rows.len().saturating_sub(6));
                    self.cursor = self.cursor.clamp(self.scroll, self.scroll + 5);
                }
            }
            Side(n) => {
                self.side = self
                    .side
                    .saturating_add_signed(n as isize)
                    .min(self.lists.len().saturating_sub(6))
            }
            Refresh => {
                self.close();
                if self.live {
                    self.known.clear();
                    self.liked.clear();
                    self.player();
                    self.send("playlists", json!({"offset":0}))
                }
                self.load(self.view, self.context.clone())
            }
            Sort(by) => {
                self.sort = if self.sort == by { 0 } else { by };
                self.apply_sort()
            }
            AudioTab => {
                if !self.audio_url.is_empty() {
                    if let Err(e) = spotify::open(&self.audio_url) {
                        self.say(e)
                    } else {
                        self.say("Click Enable audio in Firefox, then return to WaveTerm.")
                    }
                }
            }
            Reopen => {
                if !self.link.is_empty() {
                    if spotify::open(&self.link).is_err() {
                        self.say("Browser launch failed. Copy the sign-in link and paste it into Firefox.")
                    } else {
                        self.say("Browser requested. If no tab opens, use Copy sign-in link.")
                    }
                }
            }
            Copy | Paste => (),
        }
    }
    fn apply_sort(&mut self) {
        match self.sort {
            1 => self.rows.sort_by_key(|t| name(t).to_lowercase()),
            2 => self.rows.sort_by_key(|t| artist(t).to_lowercase()),
            _ => {
                if self.live {
                    self.rows.sort_by_key(|t| t["wave_pos"].as_u64())
                } else {
                    self.load(self.view, self.context.clone())
                }
            }
        }
        self.scroll = 0;
        self.cursor = 0
    }

    fn receive(&mut self, reply: Reply) {
        let Request {
            op,
            args,
            generation,
        } = reply.req;
        if op == "login" {
            self.link.clear();
        }
        let page = matches!(
            op,
            "queue"
                | "liked"
                | "history"
                | "top"
                | "playlist"
                | "albums"
                | "artist"
                | "album"
                | "search"
        );
        if page && generation != self.request {
            return;
        }
        if page {
            self.loading = false
        }
        if op == "quick_search" && args["q"] != self.quick_query {
            return;
        }
        if op == "quick_search" {
            self.quick_busy = false;
        }
        if op == "player" {
            self.poll = false
        }
        if op == "restore" {
            self.modal = "";
        }
        let result = match reply.result {
            Ok(v) => v,
            Err(e) => {
                if op == "login" && matches!(self.modal, "waiting" | "exchange") {
                    self.modal = "login"
                }
                if matches!(op, "play" | "next" | "previous") && e.to_lowercase().contains("device")
                {
                    self.act(Act::Devices, 0)
                }
                if op == "quick_search" || args["quick"] == true {
                    self.quick_error = e.clone();
                }
                self.say(e);
                return;
            }
        };
        match op {
            "play" if args["quick"] == true => {
                self.quick_played += 1;
                self.player();
            }
            "quick_search" => {
                if let Some(t) = items(&result["tracks"]["items"])
                    .into_iter()
                    .find(|t| t["is_playable"] != false && !uri(t).is_empty())
                {
                    self.call("play", json!({"source":{"uris":[uri(&t)]},"quick":true}));
                } else {
                    self.quick_error = "No playable matches".into();
                }
            }
            "logout" => {
                let audio = self.audio.take();
                *self = Self::new(audio, self.prefs.clone());
                self.say("Disconnected. Saved sign-in removed.")
            }
            "restore" if result.is_null() => (),
            "login" | "restore" => {
                if self.cancel.load(Ordering::Relaxed) {
                    self.send("logout", json!({}));
                    return;
                }
                if let Some(a) = &mut self.audio {
                    a.update(0, 0, 0, false)
                }
                self.live = true;
                self.remembered = result["saved"] == true;
                self.playing = false;
                self.now = V::Null;
                self.pos = 0;
                self.audio_url = val(&result, "url").to_owned();
                self.device = "Connecting audio".into();
                self.audio_hint = "Connecting to WaveTerm audio in Firefox...".into();
                if op == "restore" && spotify::open(&self.audio_url).is_err() {
                    self.audio_hint = "Press D to reopen the audio tab.".into();
                }
                self.say(self.audio_hint.clone());
                self.side = 0;
                self.lists.clear();
                self.liked.clear();
                self.known.clear();
                self.shuffle = false;
                self.repeat = 0;
                self.modal = "";
                self.close();
                self.send("me", json!({}));
                self.send("playlists", json!({"offset":0}));
                self.player();
                self.load("liked", V::Null);
            }
            "me" => self.account = val(&result, "display_name").to_string(),
            "playlists" => {
                let offset = args["offset"].as_u64().unwrap_or(0);
                if offset == 0 {
                    self.lists.clear();
                    self.side = 0
                }
                let list = items(&result["items"]);
                let count = list.len();
                self.lists.extend(list.into_iter().filter(|p| !p.is_null()));
                if !result["next"].is_null() && count > 0 {
                    self.send("playlists", json!({"offset":offset+count as u64}))
                }
            }
            "devices" => {
                self.devices = items(&result["devices"])
                    .into_iter()
                    .filter(|d| d["is_restricted"] != true && !d["id"].is_null())
                    .collect();
            }
            "player" => {
                if self.sdk_state_current() {
                    return;
                }
                if result.is_null() {
                    self.playing = false;
                    self.pos = 0;
                    self.now = V::Null;
                    return;
                }
                if self.live && !self.remote && val(&result["device"], "id") != self.local_id {
                    self.now = V::Null;
                    self.playing = false;
                    self.pos = 0;
                    return;
                }
                self.pos = result["progress_ms"].as_u64().unwrap_or(0);
                self.playing = result["is_playing"] == true;
                self.shuffle = result["shuffle_state"] == true;
                self.repeat = match val(&result, "repeat_state") {
                    "track" => 2,
                    "context" => 1,
                    _ => 0,
                };
                let d = &result["device"];
                if d["is_restricted"] == true {
                    self.device_id.clear();
                    self.device = "Select device".into();
                    return;
                }
                self.vol = d["volume_percent"].as_u64().unwrap_or(self.vol);
                self.device_id = val(d, "id").into();
                self.device = name(d).into();
                let changed = uri(&self.now) != uri(&result["item"]);
                self.now = result["item"].clone();
                if changed {
                    self.check(std::slice::from_ref(&self.now));
                    if self.view == "queue" {
                        self.load("queue", V::Null)
                    }
                }
            }
            "check" => {
                for (u, v) in val(&args, "uri").split(',').zip(items(&result)) {
                    if self.known.insert(u.into()) && v == true {
                        self.liked.insert(u.into());
                    }
                }
            }
            "like" | "unlike" => {
                let u = val(&args, "uri");
                self.known.insert(u.into());
                if op == "like" {
                    self.liked.insert(u.into());
                } else {
                    self.liked.remove(u);
                }
                if self.view == "liked" {
                    self.load("liked", V::Null)
                }
            }
            "create" => {
                self.lists.insert(0, result.clone());
                self.side = 0;
                self.load("playlist", result)
            }
            "add" => {
                self.say("Added to playlist.");
                if self.context["id"] == args["id"] {
                    self.load("playlist", self.context.clone())
                }
            }
            "enqueue" => {
                self.say("Added to queue.");
                if self.view == "queue" {
                    self.load("queue", V::Null)
                }
            }
            _ if page => {
                let r = if op == "search" {
                    &result[TYPES[self.tab]]
                } else {
                    &result
                };
                let list = if op == "queue" {
                    let mut list = vec![r["currently_playing"].clone()];
                    list.extend(items(&r["queue"]));
                    list
                } else {
                    items(&r["items"])
                };
                self.more = op != "history" && !r["next"].is_null() && !list.is_empty();
                let mut page_rows = Vec::new();
                for entry in list {
                    let index = self.offset;
                    self.offset += 1;
                    let mut t = match op {
                        "playlist" => entry
                            .get("item")
                            .or_else(|| entry.get("track"))
                            .cloned()
                            .unwrap_or(V::Null),
                        "liked" | "history" => entry["track"].clone(),
                        "albums" => entry["album"].clone(),
                        _ => entry,
                    };
                    if t["id"].is_null() || t["is_local"] == true || val(&t, "type") == "episode" {
                        continue;
                    }
                    t["wave_pos"] = json!(index);
                    if op == "album" {
                        t["album"] = self.context.clone()
                    }
                    if op == "liked" {
                        self.liked.insert(uri(&t).into());
                        self.known.insert(uri(&t).into());
                    }
                    page_rows.push(t)
                }
                self.check(&page_rows);
                self.rows.extend(page_rows);
                if self.sort != 0 {
                    self.apply_sort()
                }
            }
            "play" | "pause" | "next" | "previous" | "seek" | "transfer" | "shuffle" | "repeat"
            | "volume" => {
                self.last_poll =
                    Instant::now() - Duration::from_millis(if self.remote { 2600 } else { 5600 });
            }
            _ => (),
        }
    }
    fn sdk_state_current(&self) -> bool {
        !self.remote
            && self
                .sdk_state_at
                .is_some_and(|when| when.elapsed() < Duration::from_secs(6))
    }

    fn sdk_event(&mut self, event: &str) {
        if let Some(id) = event.strip_prefix("ready:") {
            if id.is_empty() || !id.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'-') {
                return;
            }
            if self.local_id != id {
                self.sdk_sequence = 0;
                self.sdk_state_at = None;
            }
            self.local_id = id.into();
            self.device_id = id.into();
            self.device = "WaveTerm".into();
            self.remote = false;
            if self.modal == "devices" {
                self.close()
            }
            self.audio_hint = "WaveTerm audio is ready on this computer.".into();
            self.say(self.audio_hint.clone());
            if let Some(args) = self.pending_play.take() {
                self.call("play", args)
            }
        } else if let Some(id) = event.strip_prefix("offline:") {
            if id == self.local_id {
                self.local_id.clear();
                self.sdk_state_at = None;
                self.sdk_sequence = 0;
                if !self.remote {
                    self.device_id.clear();
                    self.device = "Reopen audio".into();
                    self.now = V::Null;
                    self.playing = false;
                    self.audio_hint = "Audio disconnected. Reopen the WaveTerm tab.".into();
                    self.say("Audio disconnected. Press D to reopen the WaveTerm audio tab.")
                }
            }
        } else if let Some(data) = event.strip_prefix("state:") {
            let Ok(snapshot) = serde_json::from_str::<V>(data) else {
                return;
            };
            if self.remote || self.local_id.is_empty() || snapshot["device"] != self.local_id {
                return;
            }
            let Some(sequence) = snapshot["sequence"].as_u64() else {
                return;
            };
            if sequence <= self.sdk_sequence {
                return;
            }
            self.sdk_sequence = sequence;
            self.sdk_state_at = Some(Instant::now());
            let item = &snapshot["item"];
            let changed = uri(&self.now) != uri(item);
            let playing = snapshot["playing"] == true && !item.is_null();
            let position = snapshot["position"].as_u64().unwrap_or(0).min(ms(item));
            // Ignore small clock differences while playing. Apply seeks and track changes immediately.
            if changed || playing != self.playing || self.pos.abs_diff(position) > 300 || !playing {
                self.pos = position;
            }
            self.now = item.clone();
            self.playing = playing;
            if let Some(shuffle) = snapshot["shuffle"].as_bool() {
                self.shuffle = shuffle;
            }
            if let Some(repeat) = snapshot["repeat"].as_u64().filter(|&mode| mode <= 2) {
                self.repeat = repeat as usize;
            }
            if changed && !item.is_null() {
                self.check(std::slice::from_ref(&self.now));
                if self.view == "queue" {
                    self.load("queue", V::Null);
                }
            }
        } else if let Some(data) = event.strip_prefix("done:") {
            if let Some((id, op)) = data.split_once(':')
                && id == self.device_id
            {
                if let Some(value) = op
                    .strip_prefix("volume:")
                    .and_then(|value| value.parse::<u64>().ok())
                {
                    self.vol = value.min(100);
                }
            }
        } else if let Some(msg) = event.strip_prefix("error:") {
            self.audio_hint = msg.to_owned();
            self.say(msg)
        } else if event == "blocked" {
            self.say("Enable autoplay in the WaveTerm Firefox tab, then press Play.")
        }
    }
    pub fn tick(&mut self) {
        let elapsed = self.last_update.elapsed();
        self.last_update = Instant::now();
        if self.playing {
            self.spin = (self.spin + elapsed.as_secs_f32() * 1.8) % 6283.;
            if self.live {
                self.pos = (self.pos + elapsed.as_millis() as u64).min(ms(&self.now))
            } else if let Some(a) = &mut self.audio {
                let (p, ended) = a.position();
                self.pos = p;
                if ended {
                    self.skip(1, true)
                }
            }
        }
        while let Ok(url) = self.api.progress.try_recv() {
            self.link = url;
            if self.link.is_empty() {
                self.modal = "exchange";
                self.status.clear()
            } else {
                self.act(Act::Reopen, 0)
            }
        }
        if self.live {
            while let Ok(event) = self.api.events.try_recv() {
                self.sdk_event(&event)
            }
        }
        while let Ok(reply) = self.api.rx.try_recv() {
            self.receive(reply)
        }
        let poll_interval = if self.remote { 3 } else { 6 };
        if self.live
            && !self.sdk_state_current()
            && self.last_poll.elapsed() >= Duration::from_secs(poll_interval)
        {
            self.player();
        }
        if self.notice.elapsed().as_secs() >= 6 && self.modal != "login" {
            self.status.clear()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sdk_state_updates_immediately_and_rejects_stale_snapshots() {
        let mut app = App::new(None, None);
        app.live = true;
        app.sdk_event("ready:local");
        let state = |device: &str, sequence, position, playing| {
            format!(
                "state:{}",
                json!({
                    "device":device,"sequence":sequence,"item":{"uri":"spotify:track:sample","name":"Sample","duration_ms":60000},
                    "position":position,"playing":playing
                })
            )
        };
        app.sdk_event(&state("local", 1, 1000, true));
        assert!(app.playing);
        assert_eq!(app.pos, 1000);
        app.sdk_event(&state("local", 3, 15000, false));
        app.sdk_event(&state("local", 2, 2000, true));
        app.sdk_event(&state("other", 5, 3000, true));
        app.receive(Reply {
            req: Request {
                op: "player",
                args: V::Null,
                generation: 0,
            },
            result: Ok(V::Null),
        });
        assert!(!app.playing);
        assert_eq!(app.pos, 15000);
        assert_eq!(name(&app.now), "Sample");
        app.sdk_event(&state("local", 4, 20000, true));
        assert!(app.playing);
        assert_eq!(app.pos, 20000);
    }

    #[test]
    fn restore_without_entry_returns_to_demo() {
        let mut a = App::new(None, None);
        a.modal = "restore";
        a.receive(Reply {
            req: Request {
                op: "restore",
                args: V::Null,
                generation: 0,
            },
            result: Ok(V::Null),
        });
        assert!(!a.live);
        assert!(a.modal.is_empty());
    }
    #[test]
    fn sdk_start_stop() {
        let mut app = App::new(None, None);
        app.live = true;
        app.now = V::Null;
        app.call("play", json!({"source":{"uris":["spotify:track:sample"]}}));
        assert!(app.pending_play.is_some());
        app.sdk_event("ready:abc");
        assert_eq!(app.device_id, "abc");
        assert!(app.pending_play.is_none());
        app.sdk_event("offline:old");
        assert_eq!(app.device_id, "abc");
        app.sdk_event("offline:abc");
        assert!(app.device_id.is_empty());
    }
    #[test]
    fn demo_queue_search_and_like() {
        let mut app = App::new(None, None);
        assert_eq!(app.rows.len(), 6);
        app.act(Act::Like(1), 0);
        app.act(Act::Nav(1), 0);
        assert_eq!(app.rows.len(), 3);
        app.act(Act::Edit("search"), 0);
        app.input = "neon".into();
        app.act(Act::Submit, 0);
        assert_eq!(app.rows.len(), 1);
        app.act(Act::Edit("new"), 0);
        app.input = "Mine".into();
        app.act(Act::Submit, 0);
        app.act(Act::Options(NOW), 0);
        app.act(Act::Add(0), 0);
        assert_eq!(app.rows.len(), 1);
    }
    #[test]
    fn live_paging_and_context() {
        let mut app = App::new(None, None);
        app.live = true;
        app.view = "playlist";
        app.rows.clear();
        let track = json!({"name":"example","id":"t","uri":"spotify:track:t","type":"track"});
        app.receive(Reply {
            req: Request {
                op: "playlist",
                args: json!({}),
                generation: app.request,
            },
            result: Ok(json!({"items":[{"item":null},{"item":track}],"next":"next"})),
        });
        assert!(app.more);
        assert_eq!(app.rows[0]["wave_pos"], 1);
        assert_eq!(app.offset, 2);
        app.remote = true; // user explicitly selected the external speaker
        app.receive(Reply {
            req: Request {
                op: "player",
                args: json!({}),
                generation: app.request,
            },
            result: Ok(
                json!({"is_playing":true,"item":track,"device":{"name":"Speaker","id":"device"}}),
            ),
        });
        assert_eq!(app.device, "Speaker");
        assert_eq!(name(&app.now), "example");
        assert!(app.playing)
    }
}
