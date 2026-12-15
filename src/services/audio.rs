use crate::state::IslandEvent;
use std::process::Stdio;
use std::sync::mpsc::Sender;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

pub async fn run_audio_monitor(tx: Sender<IslandEvent>) {
    let (mut last_vol, mut last_muted) = query_volume().await.unwrap_or((50, false));
    let mut last_mic = query_mic_active().await;

    let _ = tx.send(IslandEvent::MicActiveChanged(last_mic));

    let Ok(mut child) = Command::new("pactl")
        .arg("subscribe")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };

    let Some(stdout) = child.stdout.take() else {
        return;
    };
    let mut reader = BufReader::new(stdout).lines();

    while let Ok(Some(line)) = reader.next_line().await {
        if line.contains("on sink") {
            if let Some((vol, muted)) = query_volume().await {
                if vol != last_vol || muted != last_muted {
                    last_vol = vol;
                    last_muted = muted;
                    let _ = tx.send(IslandEvent::VolumeChanged {
                        percent: vol,
                        muted,
                    });
                }
            }
        } else if line.contains("source-output") {
            let mic = query_mic_active().await;
            if mic != last_mic {
                last_mic = mic;
                let _ = tx.send(IslandEvent::MicActiveChanged(mic));
            }
        }
    }
}

pub async fn query_volume() -> Option<(u8, bool)> {
    let vol_out = Command::new("pactl")
        .args(["get-sink-volume", "@DEFAULT_SINK@"])
        .output()
        .await
        .ok()?;
    let vol_str = String::from_utf8_lossy(&vol_out.stdout);
    let percent = vol_str
        .split('/')
        .nth(1)
        .and_then(|s| s.trim().strip_suffix('%'))
        .and_then(|s| s.trim().parse::<u16>().ok())
        .map(|v| v.min(150) as u8)?;

    let mute_out = Command::new("pactl")
        .args(["get-sink-mute", "@DEFAULT_SINK@"])
        .output()
        .await
        .ok()?;
    let mute_str = String::from_utf8_lossy(&mute_out.stdout);
    let muted = mute_str.contains("yes");

    Some((percent, muted))
}

async fn query_mic_active() -> bool {
    let Ok(out) = Command::new("pactl")
        .args(["list", "source-outputs", "short"])
        .output()
        .await
    else {
        return false;
    };
    !String::from_utf8_lossy(&out.stdout).trim().is_empty()
}

pub fn set_volume_blocking(percent: u8) {
    let arg = format!("{}%", percent.min(100));
    let _ = std::process::Command::new("pactl")
        .args(["set-sink-volume", "@DEFAULT_SINK@", &arg])
        .spawn();
}

pub fn toggle_mute_blocking() {
    let _ = std::process::Command::new("pactl")
        .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
        .spawn();
}
