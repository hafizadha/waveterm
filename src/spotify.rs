// The UI can request specific operations only. All authenticated requests go to Spotify.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Method;
use reqwest::blocking::Client;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};
use url::Url;

fn build(http: &Client, op: &str, data: &Value) -> Option<reqwest::blocking::RequestBuilder> {
    let str_arg = |key: &str| data[key].as_str().unwrap_or_default();
    let number = |key: &str| data[key].as_u64().unwrap_or_default().min(u32::MAX as u64);
    let id = str_arg("id");
    let path_id =
        || (!id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric())).then_some(id);
    let uri = str_arg("uri");
    let offset = number("offset");
    let mut method = Method::GET;
    let mut query = Vec::new();
    let mut body = None;
    let path = match op {
        "me" => "me".into(),
        "playlists" | "liked" | "top" | "playlist" | "albums" | "album" | "artist" => {
            query.extend([("offset", offset.to_string()), ("limit", "40".into())]);
            match op {
                "playlists" => "me/playlists".into(),
                "liked" => "me/tracks".into(),
                "top" => "me/top/tracks".into(),
                "albums" => "me/albums".into(),
                "artist" => format!("artists/{}/albums", path_id()?),
                "album" => format!("albums/{}/tracks", path_id()?),
                _ => format!("playlists/{}/items", path_id()?),
            }
        }
        "history" => "me/player/recently-played?limit=50".into(),
        "quick_search" => {
            query.extend([
                ("q", str_arg("q").into()),
                ("type", "track".into()),
                ("limit", "10".into()),
            ]);
            "search".into()
        }
        "search" => {
            query.extend([
                ("q", str_arg("q").into()),
                ("type", "track,artist,album,playlist".into()),
                ("limit", "10".into()),
                ("offset", offset.to_string()),
            ]);
            "search".into()
        }
        "create" => {
            method = Method::POST;
            body = Some(json!({"name":str_arg("name"),"public":false}));
            "me/playlists".into()
        }
        "add" => {
            method = Method::POST;
            body = Some(json!({"uris":[uri]}));
            format!("playlists/{}/items", path_id()?)
        }
        "check" | "like" | "unlike" => {
            query.push(("uris", uri.into()));
            match op {
                "like" => method = Method::PUT,
                "unlike" => method = Method::DELETE,
                _ => (),
            }
            if op == "check" {
                "me/library/contains".into()
            } else {
                "me/library".into()
            }
        }
        "player" => "me/player".into(),
        "devices" => "me/player/devices".into(),
        "queue" => "me/player/queue".into(),
        "transfer" => {
            method = Method::PUT;
            body = Some(json!({"device_ids":[str_arg("device")],"play":data["playing"]==true}));
            "me/player".into()
        }
        "play" | "pause" | "previous" | "next" | "volume" | "seek" | "repeat" | "shuffle"
        | "enqueue" => {
            if !str_arg("device").is_empty() {
                query.push(("device_id", str_arg("device").into()))
            }
            method = Method::PUT;
            match op {
                "play" if !data["source"].is_null() => body = Some(data["source"].clone()),
                "previous" | "next" => method = Method::POST,
                "enqueue" => {
                    method = Method::POST;
                    query.push(("uri", uri.into()))
                }
                "volume" => query.push(("volume_percent", number("value").min(100).to_string())),
                "seek" => query.push(("position_ms", number("value").to_string())),
                "repeat" | "shuffle" => query.push(("state", str_arg("value").into())),
                _ => (),
            }
            format!("me/player/{}", if op == "enqueue" { "queue" } else { op })
        }
        _ => return None,
    };
    let empty_write = method != Method::GET && body.is_none();
    let mut req = http
        .request(method, format!("https://api.spotify.com/v1/{path}"))
        .query(&query);
    if empty_write {
        req = req
            .header(reqwest::header::CONTENT_LENGTH, "0")
            .body(Vec::<u8>::new());
    }
    if let Some(body) = body {
        req = req.json(&body)
    }
    Some(req)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_path() {
        assert!(build(&Client::new(), "playlist", &json!({"id":"../me"})).is_none());
        assert!(build(&Client::new(), "https://example.com", &Value::Null).is_none())
    }
    #[test]
    fn transport_requests() {
        let http = Client::new();
        for op in [
            "play", "next", "previous", "pause", "enqueue", "volume", "seek", "shuffle", "repeat",
            "like", "unlike",
        ] {
            let r = build(
                &http,
                op,
                &json!({"device":"speaker","uri":"spotify:track:ABC"}),
            )
            .unwrap()
            .build()
            .unwrap();
            assert_eq!(r.headers()["content-length"], "0");
            if op == "enqueue" {
                assert_eq!(r.method(), Method::POST);
                assert_eq!(
                    r.url().query(),
                    Some("device_id=speaker&uri=spotify%3Atrack%3AABC")
                );
            }
        }
        let play = build(
            &http,
            "play",
            &json!({"source":{"uris":["spotify:track:ABC"]}}),
        )
        .unwrap()
        .build()
        .unwrap();
        assert_eq!(play.headers()["content-type"], "application/json");
        assert!(!play.headers().contains_key("content-length"));
    }
    #[test]
    fn current_endpoints() {
        let c = Client::new();
        for (op, method, path) in [
            ("playlist", "GET", "playlists/ABC/items"),
            ("add", "POST", "playlists/ABC/items"),
            ("like", "PUT", "me/library"),
            ("enqueue", "POST", "me/player/queue"),
            ("create", "POST", "me/playlists"),
            ("play", "PUT", "me/player/play"),
        ] {
            let r = build(&c, op, &json!({"id":"ABC"}))
                .unwrap()
                .build()
                .unwrap();
            assert_eq!(r.method(), method);
            assert_eq!(r.url().path(), format!("/v1/{path}"));
        }
    }
}

pub const REDIRECT: &str = "http://127.0.0.1:8787/callback";
pub const DASH: &str = "https://developer.spotify.com/dashboard";
const SCOPE: &str = "streaming user-read-email user-read-private user-read-playback-state user-modify-playback-state user-library-read user-library-modify user-read-recently-played user-top-read playlist-read-private playlist-read-collaborative playlist-modify-private playlist-modify-public";
type Outcome = Result<Value, String>;
#[derive(Debug)]
pub struct Request {
    pub op: &'static str,
    pub args: Value,
    pub generation: u64,
}
pub struct Reply {
    pub req: Request,
    pub result: Outcome,
}
pub struct Worker {
    pub events: Receiver<String>,
    pub progress: Receiver<String>,
    pub tx: Sender<Request>,
    pub rx: Receiver<Reply>,
}
struct Auth {
    remembered: bool,
    bridge: Option<crate::bridge::Bridge>,
    events: Sender<String>,
    client: String,
    refresh: String,
    token: String,
    expires: Instant,
}
pub(crate) fn nonce() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}
fn challenge(v: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(v.as_bytes()))
}
pub fn open(url: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};
    // Ask the desktop session to open the default browser. In particular,
    // a Snap browser may not start as a child process of a restricted app.
    let started = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--timeout",
            "3",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.OpenURI.OpenURI",
            "",
            url,
            "{}",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if started {
        return Ok(());
    }
    let mut child = Command::new("xdg-open")
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not open your browser.".to_string())?;
    for _ in 0..10 {
        if let Ok(Some(status)) = child.try_wait() {
            return if status.success() {
                Ok(())
            } else {
                Err("Browser launch failed.".into())
            };
        }
        std::thread::sleep(Duration::from_millis(35));
    }
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
fn read_code(line: &str, state: &str) -> Option<Result<String, String>> {
    let path = line.strip_prefix("GET ")?.split(' ').next()?;
    if !path.starts_with("/callback?") {
        return None;
    }
    let uri = Url::parse(&format!("http://127.0.0.1{path}")).ok()?;
    let arg = |key: &str| {
        uri.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.to_string())
    };
    if arg("state")?.as_str() != state {
        return None;
    }
    Some(arg("code").ok_or_else(|| "Spotify sign-in was cancelled.".into()))
}
fn authorize(
    destination: &str,
    progress: &Sender<String>,
    client: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(String, String), String> {
    if client.len() != 32 || !client.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Enter the 32-character Client ID.".into());
    }
    let listener = TcpListener::bind("127.0.0.1:8787")
        .map_err(|_| "Port 8787 is in use. Close the other instance and try again.")?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let state = nonce();
    let verifier = nonce();
    let mut url = Url::parse("https://accounts.spotify.com/authorize").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("client_id", client),
        ("scope", SCOPE),
        ("response_type", "code"),
        ("redirect_uri", REDIRECT),
        ("state", &state),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge(&verifier)),
    ]);
    let _ = progress.send(url.to_string());
    let now = Instant::now();
    while now.elapsed().as_secs() < 300 {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Sign-in cancelled.".into());
        }
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 8192];
            let mut n = 0;
            while n < buf.len() {
                match stream.read(&mut buf[n..]) {
                    Ok(0) | Err(_) => break,
                    Ok(size) => n += size,
                }
                if buf[..n].windows(4).any(|v| v == b"\r\n\r\n") {
                    break;
                }
            }
            let line = String::from_utf8_lossy(&buf[..n]);
            if let Some(code) = read_code(&line, &state) {
                if code.is_ok() {
                    let _ = write!(
                        stream,
                        "HTTP/1.1 303 See Other\r\nLocation: {destination}\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
                    );
                } else {
                    let _=stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nSign-in cancelled. You can close this tab.");
                }
                return Ok((code?, verifier));
            }
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
        }
        std::thread::sleep(Duration::from_millis(70));
    }
    Err("Sign-in timed out. Please reconnect.".into())
}
impl Auth {
    fn exchange(&mut self, http: &Client, params: &[(&str, &str)]) -> Result<(), String> {
        let mut form = params.to_vec();
        form.push(("client_id", &self.client));
        let response = http
            .post("https://accounts.spotify.com/api/token")
            .form(&form)
            .send()
            .map_err(|_| "Cannot reach Spotify. Check your connection and reopen WaveTerm.")?;
        let status = response.status();
        let t = response
            .json::<Value>()
            .map_err(|_| "Unexpected Spotify response. Try again.")?;
        if !status.is_success() {
            if t["error"] == "invalid_grant" && params.contains(&("grant_type", "refresh_token")) {
                crate::keyring::clear()?;
                self.remembered = false;
                return Err("Spotify sign-in expired or revoked. Connect Spotify again.".into());
            }
            return Err(format!(
                "Spotify sign-in failed ({}). Check your app settings or retry later.",
                status.as_u16()
            ));
        }
        self.token = t["access_token"]
            .as_str()
            .ok_or("Missing access token.")?
            .into();
        if let Some(b) = &self.bridge {
            *b.access.lock().unwrap() = self.token.clone()
        }
        if let Some(r) = t["refresh_token"].as_str().filter(|r| !r.is_empty()) {
            if self.refresh != r {
                self.remembered = false
            }
            self.refresh = r.into();
        }
        if !self.remembered && !self.refresh.is_empty() {
            let value = json!({"client":self.client,"refresh":self.refresh}).to_string();
            self.remembered = crate::keyring::save(&value).is_ok();
            if !self.remembered {
                let _ = self
                    .events
                    .send("error:Keyring locked. Sign-in works for this session only.".into());
            }
        }
        self.expires = Instant::now()
            + Duration::from_secs(t["expires_in"].as_u64().unwrap_or(3600).saturating_sub(90));
        Ok(())
    }
    fn run(
        &mut self,
        progress: &Sender<String>,
        req: &Request,
        http: &Client,
        blocked: &mut Instant,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Outcome {
        let op = req.op;
        let data = &req.args;
        if op == "restore" {
            let Some(saved) = crate::keyring::load()? else {
                return Ok(Value::Null);
            };
            let v: Value = serde_json::from_str(&saved)
                .map_err(|_| "Saved sign-in unavailable. Reconnect Spotify.")?;
            let (Some(client), Some(refresh)) = (v["client"].as_str(), v["refresh"].as_str())
            else {
                return Err("Reconnect Spotify.".into());
            };
            if client != data["client"].as_str().unwrap_or("") {
                return Ok(Value::Null);
            }
            self.client = client.into();
            self.refresh = refresh.into();
            self.remembered = true;
            self.bridge = Some(crate::bridge::Bridge::start(self.events.clone())?);
            self.exchange(
                http,
                &[("grant_type", "refresh_token"), ("refresh_token", refresh)],
            )?;
            return Ok(json!({"url":self.bridge.as_ref().unwrap().url,"saved":self.remembered}));
        }
        if op == "logout" {
            crate::keyring::clear()?;
            self.remembered = false;
            self.bridge = None;
            self.client.clear();
            self.refresh.clear();
            self.token.clear();
            return Ok(Value::Null);
        }
        if op == "login" {
            let id = data["client"].as_str().unwrap_or("");
            let bridge = crate::bridge::Bridge::start(self.events.clone())?;
            let (code, verifier) = authorize(&bridge.url, progress, id, cancel)?;
            self.bridge = Some(bridge);
            let _ = progress.send(String::new());
            self.client = id.to_owned();
            self.refresh.clear();
            self.remembered = false;
            self.exchange(
                http,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("code_verifier", &verifier),
                    ("redirect_uri", REDIRECT),
                ],
            )?;
            return Ok(json!({"url":self.bridge.as_ref().unwrap().url,"saved":self.remembered}));
        }
        if self.token.is_empty() {
            return Err("Connect Spotify first.".into());
        }
        if data["sdk"] == true
            && data["source"].is_null()
            && matches!(
                op,
                "play" | "pause" | "next" | "previous" | "seek" | "volume"
            )
            && let Some(bridge) = &self.bridge
            && bridge.dispatch(data["device"].as_str().unwrap_or(""), op, data)
        {
            return Ok(Value::Null);
        }
        if *blocked > Instant::now() {
            return Err(format!(
                "Spotify rate limit. Retry in {}s.",
                blocked.saturating_duration_since(Instant::now()).as_secs() + 1
            ));
        }
        if Instant::now() >= self.expires {
            let refresh = self.refresh.clone();
            self.exchange(
                http,
                &[("grant_type", "refresh_token"), ("refresh_token", &refresh)],
            )?;
        }
        let res = build(http, op, data)
            .ok_or("Unknown Spotify request.")?
            .bearer_auth(&self.token)
            .send()
            .map_err(|_| "Could not reach Spotify. Check the network.")?;
        if res.status().as_u16() == 429 {
            let s = res
                .headers()
                .get("retry-after")
                .and_then(|h| h.to_str().ok()?.parse::<u32>().ok())
                .unwrap_or(60);
            *blocked = Instant::now() + Duration::from_secs(s as u64);
            return Err(format!("Spotify rate limit. Retry in {s}s."));
        }
        let status = res.status();
        let v = res.json::<Value>().unwrap_or(Value::Null);
        if status.is_success() {
            Ok(v)
        } else if status.as_u16() == 401 {
            Err("Session expired. Disconnect and reconnect Spotify.".into())
        } else {
            let msg = v["error"]["message"]
                .as_str()
                .or_else(|| v["error"]["reason"].as_str())
                .or_else(|| v["message"].as_str())
                .or_else(|| v["error"].as_str())
                .unwrap_or_else(|| status.canonical_reason().unwrap_or("Unknown error"));
            Err(format!("Spotify {op} (HTTP {}): {msg}", status.as_u16()))
        }
    }
}
pub fn spawn(cancel: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Worker {
    let (out, events) = mpsc::channel();
    let (updates, progress) = mpsc::channel();
    let (tx, requests) = mpsc::channel::<Request>();
    let (replies, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let mut auth = Auth {
            remembered: false,
            events: out,
            bridge: None,
            client: String::new(),
            refresh: String::new(),
            token: String::new(),
            expires: Instant::now(),
        };
        let mut blocked = Instant::now();
        while let Ok(req) = requests.recv() {
            let result = auth.run(&updates, &req, &http, &mut blocked, &cancel);
            if result.is_err() && matches!(req.op, "restore" | "login") {
                auth.bridge = None;
            }
            if replies.send(Reply { req, result }).is_err() {
                break;
            }
        }
    });
    Worker {
        tx,
        rx,
        progress,
        events,
    }
}
#[cfg(test)]
mod oauth_tests {
    use super::*;
    #[test]
    fn pkce() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
    #[test]
    fn reject_foreign_callbacks() {
        assert!(read_code("GET /callback?code=a&state=no HTTP/1.1", "ok").is_none());
        assert_eq!(
            read_code("GET /callback?code=a&state=ok HTTP/1.1", "ok")
                .unwrap()
                .unwrap(),
            "a"
        );
        assert!(
            read_code("GET /callback?error=denied&state=ok HTTP/1.1", "ok")
                .unwrap()
                .is_err()
        )
    }
}
