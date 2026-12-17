use crate::state::{IslandEvent, MediaCommand, MediaInfo};
use image::imageops::FilterType;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;
use zbus::zvariant::{OwnedValue, Value};
use zbus::Connection;

pub async fn run_mpris_service(
    tx: Sender<IslandEvent>,
    mut cmd_rx: UnboundedReceiver<MediaCommand>,
) {
    let Ok(conn) = Connection::session().await else {
        return;
    };

    let mut fetched_art_urls: HashSet<String> = HashSet::new();

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            execute_media_command(&conn, cmd).await;
        }

        let players = fetch_all_players(&conn).await;
        for info in &players {
            if !info.art_url.is_empty() && !fetched_art_urls.contains(&info.art_url) {
                fetched_art_urls.insert(info.art_url.clone());
                if fetched_art_urls.len() > 30 {
                    fetched_art_urls.clear();
                    fetched_art_urls.insert(info.art_url.clone());
                }
                let url = info.art_url.clone();
                let tx_art = tx.clone();
                tokio::task::spawn_blocking(move || {
                    if let Some((rgba, w, h, accent)) = load_album_art_bgra(&url) {
                        let _ = tx_art.send(IslandEvent::AlbumArtLoaded {
                            url,
                            rgba,
                            width: w,
                            height: h,
                            accent_rgb: accent,
                        });
                    }
                });
            }
        }

        let _ = tx.send(IslandEvent::MediaUpdated(players));

        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(800)) => {}
            Some(cmd) = cmd_rx.recv() => {
                execute_media_command(&conn, cmd).await;
            }
        }
    }
}

async fn execute_media_command(conn: &Connection, cmd: MediaCommand) {
    match cmd {
        MediaCommand::Raise(bus) if !bus.is_empty() => {
            let _ = conn
                .call_method(
                    Some(bus.as_str()),
                    "/org/mpris/MediaPlayer2",
                    Some("org.mpris.MediaPlayer2"),
                    "Raise",
                    &(),
                )
                .await;
            raise_x11_window(conn, &bus).await;
        }
        MediaCommand::PlayPause(b) if !b.is_empty() => {
            let _ = conn
                .call_method(
                    Some(b.as_str()),
                    "/org/mpris/MediaPlayer2",
                    Some("org.mpris.MediaPlayer2.Player"),
                    "PlayPause",
                    &(),
                )
                .await;
        }
        MediaCommand::Next(b) if !b.is_empty() => {
            let _ = conn
                .call_method(
                    Some(b.as_str()),
                    "/org/mpris/MediaPlayer2",
                    Some("org.mpris.MediaPlayer2.Player"),
                    "Next",
                    &(),
                )
                .await;
        }
        MediaCommand::Previous(b) if !b.is_empty() => {
            let _ = conn
                .call_method(
                    Some(b.as_str()),
                    "/org/mpris/MediaPlayer2",
                    Some("org.mpris.MediaPlayer2.Player"),
                    "Previous",
                    &(),
                )
                .await;
        }
        _ => {}
    }
}

async fn raise_x11_window(conn: &Connection, bus: &str) {
    let pid: Option<u32> = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetConnectionUnixProcessID",
            &(bus,),
        )
        .await
        .ok()
        .and_then(|r| r.body().deserialize().ok());

    let app_key = bus
        .strip_prefix("org.mpris.MediaPlayer2.")
        .unwrap_or(bus)
        .split('.')
        .next()
        .unwrap_or("")
        .to_lowercase();

    let _ = tokio::task::spawn_blocking(move || {
        // 1) Try exact PID match via wmctrl -lp
        if let Some(target_pid) = pid {
            if let Ok(out) = std::process::Command::new("wmctrl").arg("-lp").output() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    let mut parts = line.split_whitespace();
                    let Some(win_id) = parts.next() else { continue };
                    let _desktop = parts.next();
                    let Some(win_pid) = parts.next().and_then(|p| p.parse::<u32>().ok()) else {
                        continue;
                    };
                    if win_pid == target_pid {
                        let _ = std::process::Command::new("wmctrl")
                            .args(["-i", "-a", win_id])
                            .spawn();
                        return;
                    }
                }
            }
        }

        // 2) Fallback: match WM_CLASS via wmctrl -lx (e.g., brave, firefox, spotify, vlc)
        if !app_key.is_empty() {
            if let Ok(out) = std::process::Command::new("wmctrl").arg("-lx").output() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    let mut parts = line.split_whitespace();
                    let Some(win_id) = parts.next() else { continue };
                    let _desktop = parts.next();
                    let Some(wm_class) = parts.next() else { continue };
                    if wm_class.to_lowercase().contains(&app_key) {
                        let _ = std::process::Command::new("wmctrl")
                            .args(["-i", "-a", win_id])
                            .spawn();
                        return;
                    }
                }
            }
        }
    })
    .await;
}

async fn fetch_all_players(conn: &Connection) -> Vec<MediaInfo> {
    let Ok(reply) = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ListNames",
            &(),
        )
        .await
    else {
        return Vec::new();
    };

    let Ok(names) = reply.body().deserialize::<Vec<String>>() else {
        return Vec::new();
    };

    let mut buses: Vec<String> = names
        .into_iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .collect();
    buses.sort();

    let mut players = Vec::new();
    for bus in buses {
        if let Some(info) = query_player(conn, &bus).await {
            players.push(info);
        }
    }

    // Playing sources first, then paused, preserving stable order
    players.sort_by(|a, b| b.playing.cmp(&a.playing));
    players
}

async fn query_player(conn: &Connection, bus: &str) -> Option<MediaInfo> {
    let status = get_prop::<String>(conn, bus, "org.mpris.MediaPlayer2.Player", "PlaybackStatus")
        .await
        .unwrap_or_else(|| "Stopped".to_string());
    if status == "Stopped" {
        return None;
    }

    let position_us = get_prop::<i64>(conn, bus, "org.mpris.MediaPlayer2.Player", "Position")
        .await
        .unwrap_or(0);

    let meta_reply = conn
        .call_method(
            Some(bus),
            "/org/mpris/MediaPlayer2",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.mpris.MediaPlayer2.Player", "Metadata"),
        )
        .await
        .ok()?;

    let meta_val: OwnedValue = meta_reply.body().deserialize().ok()?;
    let meta_dict: HashMap<String, OwnedValue> = meta_val.try_into().ok()?;

    let title = extract_str(&meta_dict, "xesam:title").unwrap_or_default();
    if title.is_empty() {
        return None;
    }

    let identity = get_prop::<String>(conn, bus, "org.mpris.MediaPlayer2", "Identity").await;
    let player_name = friendly_player_name(bus, identity.as_deref());
    let artist = extract_artist(&meta_dict).unwrap_or_default();
    let art_url = extract_str(&meta_dict, "mpris:artUrl").unwrap_or_default();
    let length_us = extract_i64(&meta_dict, "mpris:length").unwrap_or(0);

    Some(MediaInfo {
        bus_name: bus.to_string(),
        player_name,
        title,
        artist,
        art_url,
        playing: status == "Playing",
        position_us,
        length_us,
        accent_rgb: None,
    })
}

fn friendly_player_name(bus: &str, identity: Option<&str>) -> String {
    if let Some(id) = identity {
        let trimmed = id.trim();
        if !trimmed.is_empty() {
            return trimmed
                .split_whitespace()
                .next()
                .unwrap_or(trimmed)
                .to_string();
        }
    }
    let raw = bus
        .strip_prefix("org.mpris.MediaPlayer2.")
        .unwrap_or(bus)
        .split('.')
        .next()
        .unwrap_or("Audio");
    let mut chars = raw.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Audio".to_string(),
    }
}

async fn get_prop<T>(conn: &Connection, bus: &str, iface: &str, prop: &str) -> Option<T>
where
    T: TryFrom<OwnedValue>,
{
    let reply = conn
        .call_method(
            Some(bus),
            "/org/mpris/MediaPlayer2",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(iface, prop),
        )
        .await
        .ok()?;
    let val: OwnedValue = reply.body().deserialize().ok()?;
    T::try_from(val).ok()
}

fn extract_str(dict: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    let v = dict.get(key)?;
    if let Value::Str(s) = &**v {
        Some(s.as_str().to_string())
    } else {
        None
    }
}

fn extract_artist(dict: &HashMap<String, OwnedValue>) -> Option<String> {
    let v = dict.get("xesam:artist")?;
    match &**v {
        Value::Array(arr) => {
            let parts: Vec<String> = arr
                .iter()
                .filter_map(|item| {
                    if let Value::Str(s) = item {
                        Some(s.as_str().to_string())
                    } else {
                        None
                    }
                })
                .collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(", "))
            }
        }
        Value::Str(s) => Some(s.as_str().to_string()),
        _ => None,
    }
}

fn extract_i64(dict: &HashMap<String, OwnedValue>, key: &str) -> Option<i64> {
    let v = dict.get(key)?;
    match &**v {
        Value::I64(n) => Some(*n),
        Value::U64(n) => Some(*n as i64),
        Value::I32(n) => Some(*n as i64),
        Value::U32(n) => Some(*n as i64),
        _ => None,
    }
}

/// Loads album art from `file://` or `http(s)://`, resizes to 128x128,
/// and converts to premultiplied BGRA (native Cairo ARgb32 on little-endian).
fn load_album_art_bgra(url: &str) -> Option<(Vec<u8>, u32, u32, [f64; 3])> {
    let bytes = if let Some(path) = url.strip_prefix("file://") {
        std::fs::read(path).ok()?
    } else if url.starts_with("http://") || url.starts_with("https://") {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .ok()?
            .get(url)
            .send()
            .ok()?
            .bytes()
            .ok()?
            .to_vec()
    } else {
        return None;
    };

    let img = image::load_from_memory(&bytes).ok()?;
    let thumb = img.resize_to_fill(128, 128, FilterType::Triangle).to_rgba8();
    let (w, h) = thumb.dimensions();

    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    let mut r_sum = 0.0_f64;
    let mut g_sum = 0.0_f64;
    let mut b_sum = 0.0_f64;
    let mut count = 0.0_f64;

    for px in thumb.pixels() {
        let [r, g, b, a] = px.0;
        let af = a as f64 / 255.0;
        let pr = (r as f64 * af) as u8;
        let pg = (g as f64 * af) as u8;
        let pb = (b as f64 * af) as u8;
        bgra.push(pb);
        bgra.push(pg);
        bgra.push(pr);
        bgra.push(a);

        let max_c = r.max(g).max(b) as f64;
        let min_c = r.min(g).min(b) as f64;
        let sat = if max_c > 0.0 { (max_c - min_c) / max_c } else { 0.0 };
        let weight = 0.2 + sat * 2.0;
        r_sum += (r as f64 / 255.0) * weight;
        g_sum += (g as f64 / 255.0) * weight;
        b_sum += (b as f64 / 255.0) * weight;
        count += weight;
    }

    let accent = if count > 0.0 {
        [
            (r_sum / count).clamp(0.15, 0.95),
            (g_sum / count).clamp(0.15, 0.95),
            (b_sum / count).clamp(0.15, 0.95),
        ]
    } else {
        [0.38, 0.68, 1.0]
    };

    Some((bgra, w, h, accent))
}
