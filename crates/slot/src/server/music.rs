//! Josh's build: `/api/music`, managing the albums the Music screen plays (crate::music).
//! Albums are folders under `Music/`; tracks are `NN Title.mp3`, so order and titles live in
//! the file names. Every change here is a rename, an upload or a delete inside `Music/`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use slot_store::atomic_write;

use super::files::{boundary, upload, Failure};
use super::games::modified_ms;
use super::paths::{card_name, resolve, Refused};
use super::{Body, Reply, Request};
use crate::music::{self, Album, Track, DIR};

const MAX_COVER: usize = 8 * 1024 * 1024;
const MAX_JSON: usize = 64 * 1024;
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_MAGIC: &[u8] = b"\xff\xd8\xff";

fn refused(r: Refused) -> Reply {
    Reply::error(r.status, &r.message)
}

fn ok() -> Reply {
    Reply::json(json!({ "ok": true }))
}

fn take_body(req: &mut Request) -> Body {
    std::mem::replace(&mut req.body, Body::from_bytes(Vec::new()))
}

fn drain(req: &mut Request) {
    let _ = io::copy(&mut req.body, &mut io::sink());
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn album_name(name: &str) -> Result<(), Refused> {
    card_name(name)?;
    if name.starts_with('.') {
        return Err(Refused::new(400, "album names can't start with a dot"));
    }
    Ok(())
}

fn album_dir(root: &Path, name: &str) -> Result<PathBuf, Refused> {
    album_name(name)?;
    resolve(root, &[DIR.to_string(), name.to_string()])
}

fn existing(root: &Path, name: &str) -> Result<PathBuf, Refused> {
    let dir = album_dir(root, name)?;
    if !dir.is_dir() {
        return Err(Refused::new(404, "album not found"));
    }
    Ok(dir)
}

fn track_json(album: &str, t: &Track) -> Value {
    json!({
        "file": t.file,
        "title": t.title,
        "number": t.number,
        "size": fs::metadata(&t.path).map(|m| m.len()).unwrap_or(0),
        "url": format!("/api/music/{}/tracks/{}", enc(album), enc(&t.file)),
    })
}

fn album_json(a: &Album) -> Value {
    let size: u64 = a
        .tracks
        .iter()
        .map(|t| fs::metadata(&t.path).map(|m| m.len()).unwrap_or(0))
        .sum();
    json!({
        "name": a.name,
        "hasCover": a.cover.is_some(),
        "coverUrl": a.cover.as_ref().map(|c| format!("/api/music/{}/cover?v={}", enc(&a.name), modified_ms(c))),
        "trackCount": a.tracks.len(),
        "size": size,
        "tracks": a.tracks.iter().map(|t| track_json(&a.name, t)).collect::<Vec<_>>(),
    })
}

pub fn music(root: &Path, mut req: Request) -> Reply {
    let segs: Vec<String> = req.path[2..].to_vec();
    let m = req.method.clone();
    let get = m == "GET" || m == "HEAD";
    match (
        m.as_str(),
        segs.iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
    ) {
        (_, []) if get => {
            let albums: Vec<Value> = music::scan(root).iter().map(album_json).collect();
            Reply::json(json!({ "folder": DIR, "albums": albums }))
        }
        (_, [album]) if get => match existing(root, album) {
            Ok(dir) => Reply::json(album_json(&music::album_at(&dir))),
            Err(r) => refused(r),
        },
        ("PUT", [album]) => create(root, album),
        ("DELETE", [album]) => match existing(root, album) {
            Ok(dir) => match fs::remove_dir_all(dir) {
                Ok(()) => ok(),
                Err(_) => Reply::error(500, "delete failed"),
            },
            Err(r) => refused(r),
        },
        ("POST", [album, "rename"]) => {
            let to = req.query.get("name").cloned().unwrap_or_default();
            rename_album(root, album, to.trim())
        }
        (_, [album, "cover"]) => {
            let album = album.to_string();
            cover(root, &album, &mut req)
        }
        ("POST", [album, "tracks"]) => {
            let album = album.to_string();
            upload_tracks(root, &album, &mut req)
        }
        ("POST", [album, "order"]) => {
            let album = album.to_string();
            let files: Vec<String> = take_body(&mut req)
                .read_all(MAX_JSON)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .and_then(|v| v.get("tracks").and_then(|t| t.as_array().cloned()))
                .map(|a| {
                    a.iter()
                        .filter_map(|s| s.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            reorder(root, &album, &files)
        }
        (_, [album, "tracks", file]) if get => match track(root, album, file) {
            Ok((_, t)) => Reply::file(t.path),
            Err(r) => refused(r),
        },
        ("DELETE", [album, "tracks", file]) => match track(root, album, file) {
            Ok((dir, t)) => match fs::remove_file(&t.path) {
                Ok(()) => {
                    let _ = renumber(&dir);
                    ok()
                }
                Err(_) => Reply::error(500, "delete failed"),
            },
            Err(r) => refused(r),
        },
        ("POST", [album, "tracks", file, "rename"]) => {
            let title = req.query.get("title").cloned().unwrap_or_default();
            retitle(root, album, file, title.trim())
        }
        _ if segs.is_empty() || get => Reply::error(404, "not found"),
        _ => {
            drain(&mut req);
            Reply::error(405, "method not allowed")
        }
    }
}

fn create(root: &Path, album: &str) -> Reply {
    let dir = match album_dir(root, album) {
        Ok(d) => d,
        Err(r) => return refused(r),
    };
    if dir.is_dir() {
        return Reply::json(json!({ "ok": true, "existed": true }));
    }
    if dir.exists() {
        return Reply::error(409, "a file with that name exists");
    }
    match fs::create_dir_all(&dir) {
        Ok(()) => Reply::Json(201, json!({ "ok": true }).to_string()),
        Err(_) => Reply::error(500, "mkdir failed"),
    }
}

fn rename_album(root: &Path, from: &str, to: &str) -> Reply {
    if to.is_empty() {
        return Reply::error(400, "missing name");
    }
    let src = match existing(root, from) {
        Ok(d) => d,
        Err(r) => return refused(r),
    };
    let dst = match album_dir(root, to) {
        Ok(d) => d,
        Err(r) => return refused(r),
    };
    if dst.exists() && !super::files::same_inode(&src, &dst) {
        return Reply::error(409, "an album with that name exists");
    }
    match super::move_path(&src, &dst) {
        Ok(()) => ok(),
        Err(_) => Reply::error(500, "rename failed"),
    }
}

fn track(root: &Path, album: &str, file: &str) -> Result<(PathBuf, Track), Refused> {
    let dir = existing(root, album)?;
    music::tracks_in(&dir)
        .into_iter()
        .find(|t| t.file == file)
        .map(|t| (dir, t))
        .ok_or_else(|| Refused::new(404, "track not found"))
}

/// Rename `dir`'s tracks to `01 ...`, `02 ...` in `order` (every current track, each once).
fn apply_order(dir: &Path, order: &[Track]) -> io::Result<()> {
    let wanted: Vec<String> = order
        .iter()
        .enumerate()
        .map(|(i, t)| music::numbered(i + 1, &t.title, &music::extension(&t.file)))
        .collect();
    if order.iter().zip(&wanted).all(|(t, w)| t.file == *w) {
        return Ok(());
    }
    let stamp = std::process::id();
    let temps: Vec<PathBuf> = (0..order.len())
        .map(|i| dir.join(format!(".slot-order-{stamp}-{i}")))
        .collect();
    for (t, tmp) in order.iter().zip(&temps) {
        fs::rename(&t.path, tmp)?;
    }
    for (tmp, name) in temps.iter().zip(&wanted) {
        fs::rename(tmp, dir.join(name))?;
    }
    Ok(())
}

fn renumber(dir: &Path) -> io::Result<()> {
    apply_order(dir, &music::tracks_in(dir))
}

fn reorder(root: &Path, album: &str, files: &[String]) -> Reply {
    let dir = match existing(root, album) {
        Ok(d) => d,
        Err(r) => return refused(r),
    };
    let tracks = music::tracks_in(&dir);
    let mut order = Vec::with_capacity(files.len());
    for f in files {
        match tracks.iter().find(|t| &t.file == f) {
            Some(t) if !order.iter().any(|o: &Track| o.file == t.file) => order.push(t.clone()),
            _ => return Reply::error(409, "the track list has changed, reload and try again"),
        }
    }
    if order.len() != tracks.len() {
        return Reply::error(409, "the track list has changed, reload and try again");
    }
    match apply_order(&dir, &order) {
        Ok(()) => Reply::json(album_json(&music::album_at(&dir))),
        Err(_) => Reply::error(500, "reorder failed"),
    }
}

fn retitle(root: &Path, album: &str, file: &str, title: &str) -> Reply {
    let clean = music::clean_title(title);
    if clean.is_empty() {
        return Reply::error(400, "missing title");
    }
    let (dir, t) = match track(root, album, file) {
        Ok(x) => x,
        Err(r) => return refused(r),
    };
    let position = music::tracks_in(&dir)
        .iter()
        .position(|x| x.file == t.file)
        .unwrap_or(0);
    let name = music::numbered(position + 1, &clean, &music::extension(&t.file));
    if let Err(r) = card_name(&name) {
        return refused(r);
    }
    let dst = dir.join(&name);
    if dst.exists() && !super::files::same_inode(&t.path, &dst) {
        return Reply::error(409, "a track with that name exists");
    }
    match super::move_path(&t.path, &dst) {
        Ok(()) => Reply::json(json!({ "ok": true, "file": name })),
        Err(_) => Reply::error(500, "rename failed"),
    }
}

fn upload_tracks(root: &Path, album: &str, req: &mut Request) -> Reply {
    let dir = match album_dir(root, album) {
        Ok(d) => d,
        Err(r) => {
            drain(req);
            return refused(r);
        }
    };
    let ctype = req.headers.get("content-type").cloned().unwrap_or_default();
    let Some(boundary) = boundary(&ctype) else {
        drain(req);
        return Reply::error(400, "multipart upload required");
    };
    let before: Vec<String> = music::tracks_in(&dir).into_iter().map(|t| t.file).collect();
    let segs = [DIR.to_string(), album.to_string()];
    let names = match upload(root, &segs, &mut req.body, &boundary) {
        Ok(n) if n.is_empty() => return Reply::error(400, "no file in upload"),
        Ok(n) => n,
        Err(Failure::Refused(r)) => {
            drain(req);
            return refused(r);
        }
        Err(Failure::Io) => return Reply::error(500, "upload failed"),
    };
    let mut skipped = Vec::new();
    for n in &names {
        if !music::is_track(n) {
            let _ = fs::remove_file(dir.join(n));
            skipped.push(n.clone());
        }
    }
    // New tracks go after the ones already there, in the order they were sent, keeping a
    // number they came with only to sort among themselves.
    let all = music::tracks_in(&dir);
    let mut order: Vec<Track> = before
        .iter()
        .filter_map(|f| all.iter().find(|t| &t.file == f).cloned())
        .collect();
    for n in &names {
        if let Some(t) = all.iter().find(|t| &t.file == n) {
            if !order.iter().any(|o| o.file == t.file) {
                order.push(t.clone());
            }
        }
    }
    for t in &all {
        if !order.iter().any(|o| o.file == t.file) {
            order.push(t.clone());
        }
    }
    if apply_order(&dir, &order).is_err() {
        return Reply::error(500, "numbering the tracks failed");
    }
    let added = names.len() - skipped.len();
    let mut out = album_json(&music::album_at(&dir));
    out["ok"] = json!(true);
    out["added"] = json!(added);
    out["skipped"] = json!(skipped);
    Reply::json(out)
}

fn cover(root: &Path, album: &str, req: &mut Request) -> Reply {
    let dir = match existing(root, album) {
        Ok(d) => d,
        Err(r) => {
            drain(req);
            return refused(r);
        }
    };
    match req.method.as_str() {
        "GET" | "HEAD" => match music::cover_of(&dir) {
            Some(c) => Reply::file(c).with_header("Cache-Control", super::games::IMMUTABLE),
            None => Reply::error(404, "no cover"),
        },
        "POST" | "PUT" => {
            let bytes = match take_body(req).read_all(MAX_COVER) {
                Ok(b) => b,
                Err(_) => return Reply::error(413, "image too large"),
            };
            let name = if bytes.starts_with(PNG_MAGIC) {
                "cover.png"
            } else if bytes.starts_with(JPEG_MAGIC) {
                "cover.jpg"
            } else {
                return Reply::error(400, "cover must be a png or jpeg");
            };
            let dest = dir.join(name);
            match atomic_write(&dest, &bytes) {
                Ok(()) => {
                    remove_other_covers(&dir, name);
                    ok()
                }
                Err(_) => Reply::error(500, "upload failed"),
            }
        }
        "DELETE" => {
            let Some(c) = music::cover_of(&dir) else {
                return Reply::error(404, "no cover");
            };
            match fs::remove_file(c) {
                Ok(()) => ok(),
                Err(_) => Reply::error(500, "delete failed"),
            }
        }
        _ => Reply::error(405, "method not allowed"),
    }
}

fn remove_other_covers(dir: &Path, keep: &str) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name != keep
            && music::COVER_NAMES
                .iter()
                .any(|c| c.eq_ignore_ascii_case(&name))
        {
            let _ = fs::remove_file(e.path());
        }
    }
}
