//! Add pictures and songs (2026-12-23). A tiny web page served by the game **for this computer only** (since
//! 2027-01-01): it listens on 127.0.0.1:8151, so open http://localhost:8151 in a browser on the same computer. The
//! PICTURES screen, the MUSIC dropdown and the Options hints show that address. Other devices on the network can't
//! reach it, and a request must name this computer in Host (and Origin, when sent), so a web page open in a browser
//! here can't post to it either. The phone QR codes were dropped: uploads stay local to the machine.
//!
//! The page shrinks the photo to 256x256 in the browser (so HEIC/huge photos never reach the game, any format the
//! browser can show works) and sends raw RGBA; the game runs it through the auto 16-bit engine (pixelize.rs). Songs go
//! up as the MP3 file itself. A folder drop (pictures/inbox, music/) works too.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

pub const PORT: u16 = 8151;
const MAX_SONG: usize = 60 << 20;
/// At most this many connections are served at once (a phone needs one; anything past it gets 503 at once), so a
/// misbehaving device on the LAN cannot pile up threads and 60 MB buffers.
const MAX_CONN: usize = 4;
static CONNS: AtomicUsize = AtomicUsize::new(0);
/// Saving is one at a time: two uploads at once must not pick the same file or picture name.
pub static SAVE: Mutex<()> = Mutex::new(());

/// Bumped on every upload, so screens reload what they list.
pub static CHANGES: AtomicU32 = AtomicU32::new(0);

pub fn start() {
    std::thread::spawn(|| {
        let Ok(l) = TcpListener::bind(("127.0.0.1", PORT)) else {
            eprintln!("fourtris: upload page: port {} busy", PORT);
            return;
        };
        for mut c in l.incoming().flatten() {
            if CONNS.fetch_add(1, Ordering::SeqCst) >= MAX_CONN {
                CONNS.fetch_sub(1, Ordering::SeqCst);
                let _ = reply(&mut c, "503 Service Unavailable", "text/plain", b"busy, try again");
                continue;
            }
            std::thread::spawn(move || {
                let _ = serve(c);
                CONNS.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
}

/// The page's address, for the screens that point to it (this computer only).
pub fn url() -> String {
    format!("http://localhost:{}", PORT)
}

/// A request must name this computer: Host (and Origin, when the browser sends one) = localhost or 127.0.0.1 on our
/// port. Stops DNS-rebinding tricks and cross-site posts from a web page open in a browser here.
pub fn allowed(host: &str, origin: &str) -> bool {
    let here = |h: &str| h == format!("localhost:{}", PORT) || h == format!("127.0.0.1:{}", PORT);
    here(host) && (origin.is_empty() || origin.strip_prefix("http://").is_some_and(here))
}

fn reply(c: &mut TcpStream, code: &str, ctype: &str, body: &[u8]) -> std::io::Result<()> {
    write!(c, "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", code, ctype, body.len())?;
    c.write_all(body)
}

fn query(path: &str, key: &str) -> String {
    let q = path.split_once('?').map(|x| x.1).unwrap_or("");
    q.split('&').filter_map(|kv| kv.split_once('=')).find(|(k, _)| *k == key).map(|(_, v)| unescape(v)).unwrap_or_default()
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            x => out.push(x),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Song file name from what the phone sent: keeps letters, digits, space, - _ ( ) ' and ends in .mp3.
pub fn song_name(s: &str) -> String {
    let stem = s.rsplit(['/', '\\']).next().unwrap_or(s);
    let stem = stem.strip_suffix(".mp3").or_else(|| stem.strip_suffix(".MP3")).unwrap_or(stem);
    let clean: String = stem.chars().filter(|c| c.is_alphanumeric() || " -_()'".contains(*c)).take(60).collect();
    let clean = clean.trim();
    format!("{}.mp3", if clean.is_empty() { "song" } else { clean })
}

fn serve(mut c: TcpStream) -> std::io::Result<()> {
    c.set_read_timeout(Some(std::time::Duration::from_secs(60)))?;
    let mut r = BufReader::new(c.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/").to_string());
    let (mut len, mut host, mut origin) = (0usize, String::new(), String::new());
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("host") {
                host = v.trim().to_ascii_lowercase();
            } else if k.eq_ignore_ascii_case("origin") {
                origin = v.trim().to_ascii_lowercase();
            }
        }
    }
    // this computer only (2027-01-01): a loopback peer, and Host/Origin naming this computer
    if !c.peer_addr().map(|a| a.ip().is_loopback()).unwrap_or(false) || !allowed(&host, &origin) {
        return reply(&mut c, "403 Forbidden", "text/plain", b"local only: open http://localhost:8151 on this computer");
    }
    let route = path.split('?').next().unwrap_or("/");
    match (method, route) {
        ("GET", "/") => reply(&mut c, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        ("POST", "/picture") => {
            let (w, h) = (query(&path, "w").parse::<usize>().unwrap_or(0), query(&path, "h").parse::<usize>().unwrap_or(0));
            if w == 0 || h == 0 || w > 512 || h > 512 || len != w * h * 4 {
                return reply(&mut c, "400 Bad Request", "text/plain", b"bad picture");
            }
            let mut body = vec![0u8; len];
            r.read_exact(&mut body)?;
            match crate::custom::add_picture(&body, w, h, &query(&path, "name")) {
                Some(n) => {
                    CHANGES.fetch_add(1, Ordering::Relaxed);
                    reply(&mut c, "200 OK", "text/plain", format!("Added {}", n).as_bytes())
                }
                None => reply(&mut c, "400 Bad Request", "text/plain", b"nothing in that picture"),
            }
        }
        ("POST", "/song") => {
            if len == 0 || len > MAX_SONG {
                return reply(&mut c, "400 Bad Request", "text/plain", b"song too big (60 MB max)");
            }
            let mut body = vec![0u8; len];
            r.read_exact(&mut body)?;
            if !looks_mp3(&body) {
                return reply(&mut c, "400 Bad Request", "text/plain", b"not an MP3");
            }
            let Some(d) = crate::music::dir() else { return reply(&mut c, "500 Error", "text/plain", b"no folder") };
            let _ = std::fs::create_dir_all(&d);
            let name = {
                let _g = SAVE.lock().unwrap_or_else(|e| e.into_inner());
                // a song with the same name is kept: this one becomes "NAME 2.mp3" (3, 4, ...)
                let name = free_name(&song_name(&query(&path, "name")), |n| d.join(n).exists());
                std::fs::write(d.join(&name), &body)?;
                name
            };
            CHANGES.fetch_add(1, Ordering::Relaxed);
            reply(&mut c, "200 OK", "text/plain", format!("Added {}", name).as_bytes())
        }
        _ => reply(&mut c, "404 Not Found", "text/plain", b"not here"),
    }
}

/// `name` ("x.mp3"), or "x 2.mp3", "x 3.mp3", ... the first one `taken` says is free.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let mut out = name.to_string();
    let mut k = 2;
    while taken(&out) {
        out = if ext.is_empty() { format!("{} {}", stem, k) } else { format!("{} {}.{}", stem, k, ext) };
        k += 1;
    }
    out
}

/// ID3 tag or an MPEG audio frame sync at the start.
pub fn looks_mp3(b: &[u8]) -> bool {
    b.starts_with(b"ID3") || (b.len() > 1 && b[0] == 0xFF && b[1] & 0xE0 == 0xE0)
}

const PAGE: &str = r#"<!DOCTYPE html><html><head><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Fourtris: add pictures and songs</title><style>
body{background:#0c0428;color:#fff;font:18px system-ui,sans-serif;margin:0;padding:20px;max-width:520px}
h1{color:#ff29a0;font-size:26px}h2{color:#00e5ff;margin-top:28px}label{display:block;margin:10px 0 4px}
input[type=text]{font-size:18px;padding:8px;width:100%;box-sizing:border-box;text-transform:uppercase}
button{font-size:20px;padding:12px 18px;margin-top:12px;background:#ff29a0;color:#fff;border:0;border-radius:8px}
#prev{image-rendering:pixelated;width:128px;height:128px;background:#222;margin-top:10px}.msg{color:#ffe63c;margin-top:10px}
</style></head><body><h1>FOURTRIS</h1>
<h2>Add a picture</h2><p>Any photo: a face, a pet, a thing. Fourtris turns it into a 16-bit player icon.</p>
<input type="file" id="pic" accept="image/*"><canvas id="prev" width="256" height="256"></canvas>
<label>Name (up to 16 letters)</label><input type="text" id="pname" maxlength="16">
<button onclick="sendPic()">Add picture</button><div class="msg" id="pmsg"></div>
<h2>Add a song</h2><p>An MP3 file. Pick it in Options &gt; MUSIC (or RANDOM).</p>
<input type="file" id="song" accept="audio/mpeg,.mp3"><button onclick="sendSong()">Add song</button>
<div class="msg" id="smsg"></div>
<script>
const cv=document.getElementById('prev'),cx=cv.getContext('2d');let ok=false;
document.getElementById('pic').onchange=e=>{const f=e.target.files[0];if(!f)return;
 const n=document.getElementById('pname');if(!n.value)n.value=f.name.replace(/\.[^.]+$/,'').slice(0,16);
 const img=new Image();img.onload=()=>{const s=Math.min(img.width,img.height);cx.clearRect(0,0,256,256);
 cx.drawImage(img,(img.width-s)/2,(img.height-s)/2,s,s,0,0,256,256);ok=true;};img.src=URL.createObjectURL(f);};
async function sendPic(){const m=document.getElementById('pmsg');if(!ok){m.textContent='Pick a picture first';return;}
 m.textContent='Sending...';const d=cx.getImageData(0,0,256,256).data;
 const name=encodeURIComponent(document.getElementById('pname').value||'PICTURE');
 const r=await fetch('/picture?w=256&h=256&name='+name,{method:'POST',body:d});m.textContent=await r.text();}
async function sendSong(){const m=document.getElementById('smsg');const f=document.getElementById('song').files[0];
 if(!f){m.textContent='Pick a song first';return;}m.textContent='Sending...';
 const r=await fetch('/song?name='+encodeURIComponent(f.name),{method:'POST',body:f});m.textContent=await r.text();}
</script></body></html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(query("/picture?w=256&name=Big%20Dog+2", "name"), "Big Dog 2");
        assert_eq!(query("/picture?w=256", "w"), "256");
        assert_eq!(song_name("../../etc/passwd"), "passwd.mp3");
        assert_eq!(song_name("My Song (Live).MP3"), "My Song (Live).mp3");
        assert_eq!(song_name("???"), "song.mp3");
        assert!(looks_mp3(b"ID3\x04"));
        assert!(looks_mp3(&[0xFF, 0xFB, 0x90]));
        assert!(!looks_mp3(b"<html>"));
        let have = ["A.mp3", "A 2.mp3"];
        assert_eq!(free_name("A.mp3", |n| have.contains(&n)), "A 3.mp3");
        assert_eq!(free_name("B.mp3", |n| have.contains(&n)), "B.mp3");
    }

    #[test]
    fn this_computer_only() {
        assert_eq!(url(), "http://localhost:8151");
        assert!(allowed("localhost:8151", ""));
        assert!(allowed("127.0.0.1:8151", "http://localhost:8151"));
        assert!(!allowed("192.168.8.120:8151", ""));
        assert!(!allowed("evil.example:8151", ""));
        assert!(!allowed("localhost:8151", "http://evil.example"));
        assert!(!allowed("localhost:8151", "https://localhost:8151"));
        assert!(!allowed("", ""));
    }
}
