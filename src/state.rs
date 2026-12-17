use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandMode {
    Compact,
    ExpandedHub,
    ExpandedControls,
    ExpandedMusic,
    Notification,
    Call,
    VolumeOsd,
}

#[derive(Debug, Clone, Default)]
pub struct MediaInfo {
    pub bus_name: String,
    pub player_name: String,
    pub title: String,
    pub artist: String,
    pub art_url: String,
    pub playing: bool,
    pub position_us: i64,
    pub length_us: i64,
    pub accent_rgb: Option<[f64; 3]>,
}

#[derive(Debug, Clone)]
pub struct NotificationInfo {
    pub app_name: String,
    pub summary: String,
    pub body: String,
    pub is_call: bool,
    pub received_at: Instant,
}

#[derive(Debug, Clone, Default)]
pub struct SystemStats {
    pub cpu_pct: u8,
    pub ram_pct: u8,
    pub battery_pct: Option<u8>,
    pub battery_charging: bool,
    pub brightness_pct: Option<u8>,
    pub wifi_enabled: bool,
    pub wifi_ssid: Option<String>,
    pub bt_enabled: bool,
    pub bt_device: Option<String>,
    pub power_profile: String,
}

#[derive(Debug, Clone)]
pub enum MediaCommand {
    PlayPause(String),
    Next(String),
    Previous(String),
    Raise(String),
}

#[derive(Debug, Clone)]
pub enum IslandEvent {
    MediaUpdated(Vec<MediaInfo>),
    AlbumArtLoaded {
        url: String,
        rgba: Vec<u8>,
        width: u32,
        height: u32,
        accent_rgb: [f64; 3],
    },
    NotificationReceived(NotificationInfo),
    VolumeChanged {
        percent: u8,
        muted: bool,
    },
    MicActiveChanged(bool),
    SystemStatsUpdated(SystemStats),
}
