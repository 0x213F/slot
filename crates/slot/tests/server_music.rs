use slot::server::Server;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

const AUTH: &str = "c2xvdDoxMjM0";

fn start() -> (tempfile::TempDir, Server) {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(dir.path().to_path_buf(), 0, "1234".to_string()).unwrap();
    (dir, server)
}

fn call_with(port: u16, method: &str, target: &str, headers: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut raw = format!(
        "{method} {target} HTTP/1.1\r\nHost: x\r\nAuthorization: Basic {AUTH}\r\n{headers}Content-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    raw.extend_from_slice(body);
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(&raw).unwrap();
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    let split = out
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or(out.len());
    let head = String::from_utf8_lossy(&out[..split]).into_owned();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    (status, out.get(split + 4..).unwrap_or_default().to_vec())
}

fn call(port: u16, method: &str, target: &str, body: &[u8]) -> (u16, serde_json::Value) {
    let (status, body) = call_with(port, method, target, "", body);
    let v = serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
    (status, v)
}

fn put(root: &Path, rel: &str, data: &[u8]) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
}

fn files(root: &Path, album: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(root.join("Music").join(album))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn multipart(parts: &[(&str, &[u8])]) -> (String, Vec<u8>) {
    let b = "XyZboundary";
    let mut body = Vec::new();
    for (name, data) in parts {
        body.extend_from_slice(
            format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: audio/mpeg\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(data);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{b}--\r\n").as_bytes());
    (
        format!("Content-Type: multipart/form-data; boundary={b}\r\n"),
        body,
    )
}

#[test]
fn lists_albums_with_tracks_in_order() {
    let (d, server) = start();
    put(d.path(), "Music/Demos/02 Back Together.mp3", b"bb");
    put(d.path(), "Music/Demos/01 710.mp3", b"a");
    put(d.path(), "Music/Demos/cover.png", b"\x89PNG\r\n\x1a\nxx");
    put(
        d.path(),
        "Music/2026 (Jammed)/01 2026-06-10 Improv #1.mp3",
        b"c",
    );
    let (status, v) = call(server.port(), "GET", "/api/music", b"");
    assert_eq!(status, 200, "{v}");
    let albums = v["albums"].as_array().unwrap();
    assert_eq!(albums[0]["name"], "2026 (Jammed)");
    assert_eq!(albums[0]["tracks"][0]["title"], "2026-06-10 Improv #1");
    assert_eq!(albums[1]["name"], "Demos");
    assert_eq!(albums[1]["hasCover"], true);
    assert_eq!(albums[1]["trackCount"], 2);
    assert_eq!(albums[1]["size"], 3);
    assert_eq!(albums[1]["tracks"][0]["title"], "710");
    assert_eq!(albums[1]["tracks"][1]["file"], "02 Back Together.mp3");
    assert_eq!(
        albums[1]["tracks"][1]["url"],
        "/api/music/Demos/tracks/02%20Back%20Together.mp3"
    );
    assert!(albums[1]["coverUrl"]
        .as_str()
        .unwrap()
        .starts_with("/api/music/Demos/cover?v="));
    let (status, cover) = call_with(server.port(), "GET", "/api/music/Demos/cover", "", b"");
    assert_eq!((status, cover.len()), (200, 10));
    server.stop();
}

#[test]
fn create_rename_and_delete_an_album() {
    let (d, server) = start();
    let p = server.port();
    assert_eq!(call(p, "PUT", "/api/music/Jams", b"").0, 201);
    assert!(d.path().join("Music/Jams").is_dir());
    put(d.path(), "Music/Jams/01 a.mp3", b"a");
    let (status, _) = call(
        p,
        "POST",
        "/api/music/Jams/rename?name=2026%20(Jammed)",
        b"",
    );
    assert_eq!(status, 200);
    assert!(!d.path().join("Music/Jams").exists());
    assert_eq!(files(d.path(), "2026 (Jammed)"), ["01 a.mp3"]);
    assert_eq!(call(p, "PUT", "/api/music/Other", b"").0, 201);
    assert_eq!(
        call(
            p,
            "POST",
            "/api/music/Other/rename?name=2026%20(Jammed)",
            b""
        )
        .0,
        409
    );
    assert!(call(p, "PUT", "/api/music/..", b"").0 >= 400);
    assert_eq!(call(p, "PUT", "/api/music/bad%3Aname", b"").0, 400);
    assert_eq!(call(p, "DELETE", "/api/music/2026%20(Jammed)", b"").0, 200);
    assert!(!d.path().join("Music/2026 (Jammed)").exists());
    assert_eq!(call(p, "DELETE", "/api/music/Nope", b"").0, 404);
    server.stop();
}

#[test]
fn uploads_number_new_tracks_after_the_old_ones_and_skip_non_mp3() {
    let (d, server) = start();
    put(d.path(), "Music/Live/01 Sound Check.mp3", b"a");
    let (headers, body) = multipart(&[
        ("Willow.mp3", b"w"),
        ("notes.txt", b"n"),
        ("03 Work Song.mp3", b"ws"),
    ]);
    let (status, raw) = call_with(
        server.port(),
        "POST",
        "/api/music/Live/tracks",
        &headers,
        &body,
    );
    let v: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["added"], 2);
    assert_eq!(v["skipped"][0], "notes.txt");
    assert_eq!(
        files(d.path(), "Live"),
        ["01 Sound Check.mp3", "02 Willow.mp3", "03 Work Song.mp3"]
    );
    // Upload into an album that does not exist yet makes it.
    let (headers, body) = multipart(&[("x.mp3", b"x")]);
    assert_eq!(
        call_with(
            server.port(),
            "POST",
            "/api/music/New/tracks",
            &headers,
            &body
        )
        .0,
        200
    );
    assert_eq!(files(d.path(), "New"), ["01 x.mp3"]);
    server.stop();
}

#[test]
fn reorder_retitle_and_delete_tracks() {
    let (d, server) = start();
    let p = server.port();
    put(d.path(), "Music/A/01 One.mp3", b"1");
    put(d.path(), "Music/A/02 Two.mp3", b"2");
    put(d.path(), "Music/A/03 Three.mp3", b"3");
    let body = br#"{"tracks":["03 Three.mp3","01 One.mp3","02 Two.mp3"]}"#;
    let (status, v) = call(p, "POST", "/api/music/A/order", body);
    assert_eq!(status, 200, "{v}");
    assert_eq!(
        files(d.path(), "A"),
        ["01 Three.mp3", "02 One.mp3", "03 Two.mp3"]
    );
    assert_eq!(
        std::fs::read(d.path().join("Music/A/01 Three.mp3")).unwrap(),
        b"3"
    );
    assert_eq!(
        call(
            p,
            "POST",
            "/api/music/A/order",
            br#"{"tracks":["01 Three.mp3"]}"#
        )
        .0,
        409
    );
    let (status, v) = call(
        p,
        "POST",
        "/api/music/A/tracks/02%20One.mp3/rename?title=Uno%3A%20First",
        b"",
    );
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["file"], "02 Uno- First.mp3");
    assert_eq!(
        call(p, "DELETE", "/api/music/A/tracks/01%20Three.mp3", b"").0,
        200
    );
    assert_eq!(files(d.path(), "A"), ["01 Uno- First.mp3", "02 Two.mp3"]);
    assert_eq!(
        call(p, "DELETE", "/api/music/A/tracks/nope.mp3", b"").0,
        404
    );
    let (status, mp3) = call_with(p, "GET", "/api/music/A/tracks/02%20Two.mp3", "", b"");
    assert_eq!((status, mp3), (200, b"2".to_vec()));
    server.stop();
}

#[test]
fn covers_are_png_or_jpeg_and_replace_each_other() {
    let (d, server) = start();
    let p = server.port();
    put(d.path(), "Music/A/01 One.mp3", b"1");
    assert_eq!(call(p, "POST", "/api/music/A/cover", b"GIF89a").0, 400);
    assert_eq!(
        call(p, "POST", "/api/music/A/cover", b"\x89PNG\r\n\x1a\npng").0,
        200
    );
    assert_eq!(files(d.path(), "A"), ["01 One.mp3", "cover.png"]);
    assert_eq!(
        call(p, "POST", "/api/music/A/cover", b"\xff\xd8\xff\xe0jpg").0,
        200
    );
    assert_eq!(files(d.path(), "A"), ["01 One.mp3", "cover.jpg"]);
    assert_eq!(call(p, "DELETE", "/api/music/A/cover", b"").0, 200);
    assert_eq!(files(d.path(), "A"), ["01 One.mp3"]);
    assert_eq!(call(p, "GET", "/api/music/A/cover", b"").0, 404);
    assert_eq!(
        call(p, "POST", "/api/music/Missing/cover", b"\x89PNG\r\n\x1a\n").0,
        404
    );
    server.stop();
}

#[test]
fn music_needs_the_pin() {
    let (_d, server) = start();
    let mut s = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(b"GET /api/music HTTP/1.1\r\nHost: x\r\n\r\n")
        .unwrap();
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    assert!(String::from_utf8_lossy(&out).starts_with("HTTP/1.1 401"));
    server.stop();
}
