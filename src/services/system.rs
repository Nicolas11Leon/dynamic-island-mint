use crate::state::{IslandEvent, SystemStats};
use std::fs;
use std::sync::mpsc::Sender;
use std::time::Duration;
use zbus::Connection;

pub async fn run_system_monitor(tx: Sender<IslandEvent>) {
    let conn = Connection::session().await.ok();
    let mut prev_cpu = read_cpu_times();

    loop {
        let cur_cpu = read_cpu_times();
        let cpu_pct = match (prev_cpu, cur_cpu) {
            (Some((idle1, total1)), Some((idle2, total2))) if total2 > total1 => {
                let d_total = (total2 - total1) as f64;
                let d_idle = (idle2 - idle1) as f64;
                (((d_total - d_idle) / d_total) * 100.0).round().clamp(0.0, 100.0) as u8
            }
            _ => 0,
        };
        prev_cpu = cur_cpu;

        let ram_pct = read_ram_percent().unwrap_or(0);
        let (battery_pct, battery_charging) = read_battery();

        let brightness_pct = if let Some(ref c) = conn {
            query_brightness(c).await
        } else {
            None
        };

        let _ = tx.send(IslandEvent::SystemStatsUpdated(SystemStats {
            cpu_pct,
            ram_pct,
            battery_pct,
            battery_charging,
            brightness_pct,
        }));

        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

fn read_cpu_times() -> Option<(u64, u64)> {
    let content = fs::read_to_string("/proc/stat").ok()?;
    let line = content.lines().next()?;
    let nums: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if nums.len() < 4 {
        return None;
    }
    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    let total: u64 = nums.iter().sum();
    Some((idle, total))
}

fn read_ram_percent() -> Option<u8> {
    let content = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kb = 0_u64;
    let mut avail_kb = 0_u64;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next()?.parse().ok()?;
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next()?.parse().ok()?;
        }
    }
    if total_kb == 0 {
        return None;
    }
    let used = total_kb.saturating_sub(avail_kb);
    Some(((used as f64 / total_kb as f64) * 100.0).round().clamp(0.0, 100.0) as u8)
}

fn read_battery() -> (Option<u8>, bool) {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return (None, false);
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with("BAT") {
            let cap = fs::read_to_string(entry.path().join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok());
            let charging = fs::read_to_string(entry.path().join("status"))
                .ok()
                .is_some_and(|s| s.trim() == "Charging");
            return (cap, charging);
        }
    }
    (None, false)
}

async fn query_brightness(conn: &Connection) -> Option<u8> {
    let reply = conn
        .call_method(
            Some("org.cinnamon.SettingsDaemon.Power"),
            "/org/cinnamon/SettingsDaemon/Power",
            Some("org.cinnamon.SettingsDaemon.Power.Screen"),
            "GetPercentage",
            &(),
        )
        .await
        .ok()?;
    let pct: u32 = reply.body().deserialize().ok()?;
    Some(pct.min(100) as u8)
}

pub fn set_brightness_blocking(percent: u8) {
    let pct = percent.clamp(5, 100);
    let _ = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.cinnamon.SettingsDaemon.Power",
            "--object-path",
            "/org/cinnamon/SettingsDaemon/Power",
            "--method",
            "org.cinnamon.SettingsDaemon.Power.Screen.SetPercentage",
            &pct.to_string(),
        ])
        .spawn();
}

pub fn take_area_screenshot() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(260));
        let _ = std::process::Command::new("gnome-screenshot")
            .arg("-a")
            .spawn();
    });
}
