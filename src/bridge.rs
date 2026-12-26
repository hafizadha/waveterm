//! Loopback-only transport for Spotify's protected browser playback runtime.
use serde_json::json;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex, mpsc::Sender},
    time::Duration,
};

type Job = (String, serde_json::Value, std::sync::mpsc::SyncSender<()>);
type Inbox = Arc<Mutex<std::sync::mpsc::Receiver<Job>>>;
pub struct Bridge {
    controls: Sender<Job>,
    pub url: String,
    pub access: Arc<Mutex<String>>,
}
impl Bridge {
    // A rendezvous prevents a delayed browser poll from replaying a Web API fallback.
    pub fn dispatch(&self, id: &str, op: &str, args: &serde_json::Value) -> bool {
        let (ack, received) = std::sync::mpsc::sync_channel(0);
        let cmd = json!({"op":op,"value":args["value"]});
        self.controls.send((id.to_string(), cmd, ack)).is_ok()
            && received.recv_timeout(Duration::from_millis(850)).is_ok()
    }
    pub fn start(events: Sender<String>) -> Result<Self, String> {
        let socket = TcpListener::bind("127.0.0.1:0")
            .map_err(|_| "Could not start the local audio bridge.")?;
        socket.set_nonblocking(true).map_err(|e| e.to_string())?;
        let host = socket.local_addr().unwrap().to_string();
        let key = crate::spotify::nonce();
        let url = format!("http://{host}/#{key}");
        let access = Arc::new(Mutex::new(String::new()));
        let (controls, rx) = std::sync::mpsc::channel::<Job>();
        let inbox = Arc::new(Mutex::new(rx));
        let weak = Arc::downgrade(&access);
        std::thread::spawn(move || {
            while let Some(token) = weak.upgrade() {
                if let Ok((stream, _)) = socket.accept() {
                    let pending = inbox.clone();
                    let (h, k, t, e) = (
                        host.clone(),
                        key.clone(),
                        token.lock().unwrap().clone(),
                        events.clone(),
                    );
                    std::thread::spawn(move || serve(stream, &h, &k, &t, &e, pending));
                } else {
                    std::thread::sleep(Duration::from_millis(60))
                }
            }
        });
        Ok(Self {
            url,
            access,
            controls,
        })
    }
}
fn serve(
    mut stream: TcpStream,
    host: &str,
    key: &str,
    token: &str,
    events: &Sender<String>,
    inbox: Inbox,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let mut buf = [0u8; 8192];
    let mut n = 0;
    while n < buf.len() {
        match stream.read(&mut buf[n..]) {
            Ok(0) | Err(_) => return,
            Ok(sz) => n += sz,
        }
        if buf[..n].windows(4).any(|x| x == b"\r\n\r\n") {
            break;
        }
    }
    let raw = String::from_utf8_lossy(&buf[..n]);
    let header = |name: &str| {
        raw.lines()
            .skip(1)
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim())
            .unwrap_or("")
    };
    let line = raw.lines().next().unwrap_or("");
    let valid = header("Host") == host;
    let auth = valid && header("Origin") == format!("http://{host}") && header("X-WaveTerm") == key;
    let (status, mime, body) = match line {
        "GET / HTTP/1.1" if valid => ("200 OK", "text/html", include_str!("audio.html").into()),
        "GET /audio.js HTTP/1.1" if valid => {
            ("200 OK", "text/javascript", include_str!("audio.js").into())
        }
        "POST /access HTTP/1.1" if auth => (
            "200 OK",
            "application/json",
            json!({"access":token}).to_string(),
        ),
        "POST /controls HTTP/1.1" if auth => {
            let id = header("X-Event");
            let mut result = "null".to_owned();
            if let Ok(rx) = inbox.try_lock() {
                let start = std::time::Instant::now();
                while let Some(left) = Duration::from_secs(3).checked_sub(start.elapsed()) {
                    let Ok((dest, cmd, ack)) = rx.recv_timeout(left) else {
                        break;
                    };
                    if dest == id && ack.send(()).is_ok() {
                        result = cmd.to_string();
                        break;
                    }
                }
            }
            ("200 OK", "application/json", result)
        }
        "POST /state HTTP/1.1" if auth => {
            let snapshot = header("X-Event");
            if !snapshot.is_empty() && snapshot.len() <= 7000 {
                let _ = events.send(format!("state:{snapshot}"));
            }
            ("200 OK", "application/json", "{}".to_string())
        }
        "POST /event HTTP/1.1" if auth => {
            let v = header("X-Event");
            if v.len() < 200 && !v.is_empty() {
                let _ = events.send(v.to_string());
            }
            ("200 OK", "application/json", "{}".to_string())
        }
        _ => ("403 Forbidden", "text/plain", "Forbidden".to_string()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'self'; script-src 'self' https://sdk.scdn.co; style-src 'unsafe-inline'; frame-src https://sdk.scdn.co https://*.spotify.com; connect-src 'self' https://*.spotify.com https://*.scdn.co wss://*.spotify.com; media-src 'self' blob: https://*.scdn.co; frame-ancestors 'none'; base-uri 'none'\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loopback_only() {
        let (tx, rx) = std::sync::mpsc::channel();
        let b = Bridge::start(tx).unwrap();
        let (root, key) = b.url.split_once('#').unwrap();
        *b.access.lock().unwrap() = "test-only".into();
        let c = reqwest::blocking::Client::builder()
            .no_proxy()
            .build()
            .unwrap();
        assert_eq!(c.get(root).send().unwrap().status(), 200);
        let post = || {
            c.post(format!("{root}access"))
                .header("Origin", root.trim_end_matches('/'))
        };
        assert_eq!(post().send().unwrap().status(), 403);
        assert_eq!(
            post()
                .header("X-WaveTerm", key)
                .send()
                .unwrap()
                .json::<serde_json::Value>()
                .unwrap()["access"],
            "test-only"
        );
        assert_eq!(
            c.post(format!("{root}event"))
                .header("Origin", root.trim_end_matches('/'))
                .header("X-WaveTerm", key)
                .header("X-Event", "ready:demo")
                .send()
                .unwrap()
                .status(),
            200
        );
        assert_eq!(rx.recv().unwrap(), "ready:demo");
        let state = || {
            c.post(format!("{root}state"))
                .header("Origin", root.trim_end_matches('/'))
                .header("X-Event", r#"{"device":"demo","sequence":1}"#)
        };
        assert_eq!(state().send().unwrap().status(), 403);
        assert_eq!(
            state().header("X-WaveTerm", key).send().unwrap().status(),
            200
        );
        assert_eq!(
            rx.recv().unwrap(),
            r#"state:{"device":"demo","sequence":1}"#
        );
        let poll = c
            .post(format!("{root}controls"))
            .header("Origin", root.trim_end_matches('/'))
            .header("X-WaveTerm", key)
            .header("X-Event", "demo");
        assert!(!b.dispatch("demo", "next", &json!({})));
        let t =
            std::thread::spawn(move || poll.send().unwrap().json::<serde_json::Value>().unwrap());
        assert!(b.dispatch("demo", "pause", &json!({})));
        assert_eq!(t.join().unwrap()["op"], "pause");
    }
}
