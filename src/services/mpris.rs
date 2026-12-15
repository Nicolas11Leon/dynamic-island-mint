use crate::state::{IslandEvent, MediaCommand, MediaInfo};
use image::imageops::FilterType;
use std::collections::HashMap;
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

    let mut last_art_url = String::new();
    let mut active_bus = String::new();

    loop {
        // Process any pending media control commands immediately
        while let Ok(cmd) = cmd_rx.try_recv() {
            if !active_bus.is_empty() {
                let method = match cmd {
                    MediaCommand::PlayPause => "PlayPause",
                    MediaCommand::Next => "Next",
                    MediaCommand::Previous => "Previous",
                };
                let _ = conn
                    .call_method(
                        Some(active_bus.as_str()),
                        "/org/mpris/MediaPlayer2",
                        Some("org.mpris.MediaPlayer2.Player"),
                        method,
                        &(),
                    )
                    .await;
            }
        }

        let media = fetch_best_player(&conn).await;
        if let Some(ref info) = media {
            active_bus = info.bus_name.clone();
            if !info.art_url.is_empty() && info.art_url != last_art_url {
                last_art_url = info.art_url.clone();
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
        } else {
            active_bus.clear();
            last_art_url.clear();
        }

        let _ = tx.send(IslandEvent::MediaUpdated(media));

        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(800)) => {}
            Some(cmd) = cmd_rx.recv() => {
                if !active_bus.is_empty() {
                    let method = match cmd {
                        MediaCommand::PlayPause => "PlayPause",
                        MediaCommand::Next => "Next",
                        MediaCommand::Previous => "Previous",
                    };
                    let _ = conn
                        .call_method(
                            Some(active_bus.as_str()),
                            "/org/mpris/MediaPlayer2",
                            Some("org.mpris.MediaPlayer2.Player"),
                            method,
                            &(),
                        )
                        .await;
                }
            }
        }
    }
}

async fn fetch_best_player(conn: &Connection) -> Option<MediaInfo> {
    let reply = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ListNames",
            &(),
        )
        .await
        .ok()?;

    let names: Vec<String> = reply.body().deserialize().ok()?;
    let players: Vec<String> = names
        .into_iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .collect();

    if players.is_empty() {
        return None;
    }

    let mut fallback: Option<MediaInfo> = None;

    for bus in players {
        if let Some(info) = query_player(conn, &bus).await {
            if info.playing {
                return Some(info);
            }
            if fallback.is_none() && !info.title.is_empty() {
                fallback = Some(info);
            }
        }
    }

    fallback
}

async fn query_player(conn: &Connection, bus: &str) -> Option<MediaInfo> {
    let status = get_prop::<String>(conn, bus, "PlaybackStatus")
        .await
        .unwrap_or_else(|| "Stopped".to_string());
    if status == "Stopped" {
        return None;
    }

    let position_us = get_prop::<i64>(conn, bus, "Position").await.unwrap_or(0);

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

    let artist = extract_artist(&meta_dict).unwrap_or_default();
    let art_url = extract_str(&meta_dict, "mpris:artUrl").unwrap_or_default();
    let length_us = extract_i64(&meta_dict, "mpris:length").unwrap_or(0);

    Some(MediaInfo {
        bus_name: bus.to_string(),
        title,
        artist,
        art_url,
        playing: status == "Playing",
        position_us,
        length_us,
        accent_rgb: None,
    })
}

async fn get_prop<T>(conn: &Connection, bus: &str, prop: &str) -> Option<T>
where
    T: TryFrom<OwnedValue>,
{
    let reply = conn
        .call_method(
            Some(bus),
            "/org/mpris/MediaPlayer2",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.mpris.MediaPlayer2.Player", prop),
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

        // Weight vibrant pixels higher for adaptive Liquid Glass glow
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
