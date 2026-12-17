use crate::config::Config;
use crate::state::{IslandMode, MediaInfo, NotificationInfo, SystemStats};
use crate::ui::icons::{draw_system_icon, draw_system_icon_centered};
use chrono::Local;
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitAction {
    PrevTrack,
    PlayPause,
    NextTrack,
    FocusMediaSource,
    SelectPlayer(usize),
    SwitchToHub,
    SwitchToMusic,
    SwitchToControls,
    ToggleWifi,
    OpenWifiSettings,
    ToggleBluetooth,
    OpenBluetoothSettings,
    CyclePowerProfile,
    LockScreen,
    OpenSystemSettings,
    DismissNotification,
    OpenSettings,
    ToggleDnd,
    TakeScreenshot,
    ToggleMute,
    SetVolume(f64),     // 0.0..=1.0
    SetBrightness(f64), // 0.0..=1.0
    ToggleExpand,
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub action: HitAction,
}

impl HitRegion {
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[allow(dead_code)]
pub struct RenderContext<'a> {
    pub canvas_w: f64,
    pub canvas_h: f64,
    pub pill_w: f64,
    pub pill_h: f64,
    pub corner_r: f64,
    pub mode: &'a IslandMode,
    pub config: &'a Config,
    pub media: Option<&'a MediaInfo>,
    pub players: &'a [MediaInfo],
    pub selected_player_idx: usize,
    pub art_surface: Option<&'a cairo::ImageSurface>,
    pub notification: Option<&'a NotificationInfo>,
    pub volume_percent: u8,
    pub volume_muted: bool,
    pub mic_active: bool,
    pub dnd_active: bool,
    pub sys_stats: &'a SystemStats,
    pub anim_time: f64,
    pub content_alpha: f64,
}

pub fn target_dimensions(
    mode: &IslandMode,
    media: Option<&MediaInfo>,
    player_count: usize,
    mic_active: bool,
    dnd_active: bool,
    config: &Config,
) -> (f64, f64, f64) {
    match mode {
        IslandMode::Compact => {
            let mut w: f64 = if config.clock_show_seconds {
                122.0
            } else {
                96.0
            };
            if !config.clock_24h {
                w += 22.0;
            }
            if config.enable_music && media.is_some() {
                w += 64.0;
            }
            if config.enable_mic_indicator && mic_active {
                w += 18.0;
            }
            if dnd_active {
                w += 16.0;
            }
            (w.clamp(96.0, 270.0), 36.0, 18.0)
        }
        IslandMode::VolumeOsd => (240.0, 46.0, 23.0),
        IslandMode::Notification => (370.0, 88.0, 28.0),
        IslandMode::Call => (380.0, 92.0, 30.0),
        IslandMode::ExpandedMusic => {
            let h = if player_count > 1 { 174.0 } else { 148.0 };
            (404.0, h, 34.0)
        }
        IslandMode::ExpandedHub => (404.0, 200.0, 34.0),
        IslandMode::ExpandedControls => (404.0, 212.0, 34.0),
    }
}

pub fn draw_island(cr: &cairo::Context, ctx: &RenderContext) -> Vec<HitRegion> {
    let mut hits = Vec::new();
    let palette = ctx.config.resolved_palette();

    let x = (ctx.canvas_w - ctx.pill_w) * 0.5;
    let y = 10.0; // Top shadow padding inside transparent window
    let w = ctx.pill_w;
    let h = ctx.pill_h;
    let r = ctx.corner_r.min(h * 0.5).min(w * 0.5);

    // 1. Soft multi-layered drop shadow
    for (spread, alpha) in [(8.0, 0.14), (4.0, 0.18), (1.5, 0.22)] {
        rounded_rect(cr, x - spread * 0.3, y + spread * 0.5, w + spread * 0.6, h + spread * 0.6, r + spread * 0.3);
        cr.set_source_rgba(0.0, 0.0, 0.0, alpha);
        let _ = cr.fill();
    }

    // 2. Adaptive ambient glow (album art or call pulse)
    let glow_rgb = if *ctx.mode == IslandMode::Call {
        Some([0.20, 0.88, 0.45])
    } else if ctx.config.adaptive_album_glow {
        ctx.media.and_then(|m| m.accent_rgb)
    } else {
        None
    };

    if let Some([gr, gg, gb]) = glow_rgb {
        let pulse = if *ctx.mode == IslandMode::Call {
            0.16 + 0.10 * (ctx.anim_time * 4.5).sin()
        } else {
            0.12
        };
        rounded_rect(cr, x - 3.0, y - 1.0, w + 6.0, h + 4.0, r + 3.0);
        cr.set_source_rgba(gr, gg, gb, pulse);
        let _ = cr.fill();
    }

    // 3. Glass body background
    rounded_rect(cr, x, y, w, h, r);
    let grad = cairo::LinearGradient::new(x, y, x, y + h);
    let [br, bg, bb, ba] = palette.bg;
    grad.add_color_stop_rgba(0.0, (br + 0.05).min(1.0), (bg + 0.05).min(1.0), (bb + 0.07).min(1.0), ba);
    grad.add_color_stop_rgba(0.5, br, bg, bb, ba);
    grad.add_color_stop_rgba(1.0, (br * 0.85).max(0.0), (bg * 0.85).max(0.0), (bb * 0.90).max(0.0), (ba + 0.06).min(1.0));
    let _ = cr.set_source(&grad);
    let _ = cr.fill_preserve();

    // Inner liquid tint sheen
    let [ir, ig, ib, ia] = palette.inner_tint;
    let sheen = cairo::RadialGradient::new(x + w * 0.3, y + h * 0.15, 4.0, x + w * 0.4, y + h * 0.3, w * 0.8);
    sheen.add_color_stop_rgba(0.0, ir, ig, ib, ia * 1.8);
    sheen.add_color_stop_rgba(1.0, ir, ig, ib, 0.0);
    let _ = cr.set_source(&sheen);
    let _ = cr.fill_preserve();

    // Specular Liquid Glass rim stroke
    let rim = cairo::LinearGradient::new(x, y, x, y + h);
    let [st_r, st_g, st_b, st_a] = palette.specular_top;
    let [sb_r, sb_g, sb_b, sb_a] = palette.specular_bottom;
    rim.add_color_stop_rgba(0.0, st_r, st_g, st_b, st_a);
    rim.add_color_stop_rgba(0.35, st_r, st_g, st_b, st_a * 0.25);
    rim.add_color_stop_rgba(1.0, sb_r, sb_g, sb_b, sb_a);
    let _ = cr.set_source(&rim);
    cr.set_line_width(1.15);
    let _ = cr.stroke();

    // Clip content inside pill
    cr.save().ok();
    rounded_rect(cr, x + 1.0, y + 1.0, (w - 2.0).max(1.0), (h - 2.0).max(1.0), (r - 1.0).max(1.0));
    cr.clip();

    match ctx.mode {
        IslandMode::Compact => draw_compact(cr, ctx, x, y, w, h, &palette),
        IslandMode::VolumeOsd => draw_volume_osd(cr, ctx, x, y, w, h, &palette),
        IslandMode::Notification => draw_notification(cr, ctx, x, y, w, h, &palette, &mut hits),
        IslandMode::Call => draw_call(cr, ctx, x, y, w, h, &palette, &mut hits),
        IslandMode::ExpandedMusic => draw_expanded_music(cr, ctx, x, y, w, h, &palette, &mut hits),
        IslandMode::ExpandedHub => draw_expanded_hub(cr, ctx, x, y, w, h, &palette, &mut hits),
        IslandMode::ExpandedControls => draw_expanded_controls(cr, ctx, x, y, w, h, &palette, &mut hits),
    }

    cr.restore().ok();

    // Fallback toggle region for clicking the pill itself
    hits.push(HitRegion {
        x,
        y,
        w,
        h,
        action: HitAction::ToggleExpand,
    });

    hits
}

fn draw_compact(
    cr: &cairo::Context,
    ctx: &RenderContext,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    palette: &crate::config::ThemePalette,
) {
    let clock_str = format_clock(ctx.config);
    let mut left_cursor = x + 14.0;

    // Optional mini album art on left
    if ctx.config.enable_music && ctx.media.is_some() {
        let art_sz = 22.0;
        let ay = y + (h - art_sz) * 0.5;
        draw_mini_art(cr, ctx.art_surface, left_cursor, ay, art_sz, 6.0, palette.accent);
        left_cursor += art_sz + 8.0;
    }

    // Always-visible Clock
    let [tr, tg, tb, ta] = palette.text_primary;
    cr.set_source_rgba(tr, tg, tb, ta * ctx.content_alpha);
    draw_text_aligned(cr, &clock_str, left_cursor, y, w - (left_cursor - x) - 12.0, h, "Sans Bold 10.5", pango::Alignment::Left, true);

    let mut right_cursor = x + w - 14.0;

    // Mic active privacy dot
    if ctx.config.enable_mic_indicator && ctx.mic_active {
        let pulse = 0.7 + 0.3 * (ctx.anim_time * 5.0).sin();
        cr.set_source_rgba(1.0, 0.56, 0.14, pulse * ctx.content_alpha);
        cr.arc(right_cursor - 4.0, y + h * 0.5, 4.0, 0.0, 2.0 * PI);
        let _ = cr.fill();
        right_cursor -= 16.0;
    }

    // Live audio bars when music is active
    if ctx.config.enable_music {
        if let Some(media) = ctx.media {
            let [ar, ag, ab] = media.accent_rgb.unwrap_or(palette.accent);
            let bar_w = 2.6;
            let gap = 2.4;
            let total_bw = 4.0 * bar_w + 3.0 * gap;
            let bx0 = right_cursor - total_bw;
            for i in 0..4 {
                let bh = if media.playing {
                    let phase = ctx.anim_time * 7.5 + i as f64 * 1.35;
                    5.0 + 9.0 * (0.5 + 0.5 * phase.sin())
                } else {
                    4.0
                };
                let by = y + (h - bh) * 0.5;
                rounded_rect(cr, bx0 + i as f64 * (bar_w + gap), by, bar_w, bh, 1.3);
                cr.set_source_rgba(ar, ag, ab, 0.95 * ctx.content_alpha);
                let _ = cr.fill();
            }
            right_cursor = bx0 - 8.0;
        }
    }

    // DND indicator dot if active
    if ctx.dnd_active {
        cr.set_source_rgba(0.68, 0.48, 1.0, 0.92 * ctx.content_alpha);
        cr.arc(right_cursor - 4.0, y + h * 0.5, 4.0, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }
}

fn draw_volume_osd(
    cr: &cairo::Context,
    ctx: &RenderContext,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    palette: &crate::config::ThemePalette,
) {
    let [tr, tg, tb, ta] = palette.text_primary;
    let [ar, ag, ab] = palette.accent;
    let label = if ctx.volume_muted {
        "Muted".to_string()
    } else {
        format!("Vol {}%", ctx.volume_percent)
    };
    cr.set_source_rgba(tr, tg, tb, ta * ctx.content_alpha);
    draw_text_aligned(cr, &label, x + 16.0, y, 76.0, h, "Sans Bold 9.5", pango::Alignment::Left, true);

    let bar_x = x + 92.0;
    let bar_w = w - 108.0;
    let bar_h = 7.0;
    let bar_y = y + (h - bar_h) * 0.5;

    rounded_rect(cr, bar_x, bar_y, bar_w, bar_h, 3.5);
    cr.set_source_rgba(tr, tg, tb, 0.16 * ctx.content_alpha);
    let _ = cr.fill();

    let fill_frac = if ctx.volume_muted {
        0.0
    } else {
        (ctx.volume_percent as f64 / 100.0).clamp(0.0, 1.0)
    };
    if fill_frac > 0.01 {
        rounded_rect(cr, bar_x, bar_y, (bar_w * fill_frac).max(7.0), bar_h, 3.5);
        cr.set_source_rgba(ar, ag, ab, 0.95 * ctx.content_alpha);
        let _ = cr.fill();
    }
}

fn draw_notification(
    cr: &cairo::Context,
    ctx: &RenderContext,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    palette: &crate::config::ThemePalette,
    hits: &mut Vec<HitRegion>,
) {
    let Some(n) = ctx.notification else { return };
    let [tr, tg, tb, ta] = palette.text_primary;
    let [sr, sg, sb, sa] = palette.text_secondary;
    let [ar, ag, ab] = palette.accent;

    // App badge circle
    let badge_r = 18.0;
    let cx = x + 32.0;
    let cy = y + h * 0.5;
    cr.set_source_rgba(ar, ag, ab, 0.22 * ctx.content_alpha);
    cr.arc(cx, cy, badge_r, 0.0, 2.0 * PI);
    let _ = cr.fill();

    let initial = n.app_name.chars().next().unwrap_or('N').to_uppercase().to_string();
    cr.set_source_rgba(ar, ag, ab, ctx.content_alpha);
    draw_text_aligned(cr, &initial, cx - badge_r, cy - badge_r, badge_r * 2.0, badge_r * 2.0, "Sans Bold 13", pango::Alignment::Center, true);

    let text_x = x + 60.0;
    let text_w = w - 98.0;
    cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
    draw_text_aligned(cr, &n.app_name, text_x, y + 12.0, text_w, 16.0, "Sans Bold 8.5", pango::Alignment::Left, false);

    cr.set_source_rgba(tr, tg, tb, ta * ctx.content_alpha);
    draw_text_aligned(cr, &n.summary, text_x, y + 29.0, text_w, 20.0, "Sans Bold 10.5", pango::Alignment::Left, false);

    cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
    draw_text_aligned(cr, &n.body, text_x, y + 51.0, text_w, 22.0, "Sans 9.5", pango::Alignment::Left, false);

    // Close button
    let close_x = x + w - 34.0;
    let close_y = y + 12.0;
    draw_system_icon_centered(
        cr,
        "window-close-symbolic",
        close_x,
        close_y,
        22.0,
        22.0,
        14,
        [sr, sg, sb, 0.80 * ctx.content_alpha],
    );
    hits.push(HitRegion {
        x: close_x - 4.0,
        y: close_y - 4.0,
        w: 30.0,
        h: 30.0,
        action: HitAction::DismissNotification,
    });
}

fn draw_call(
    cr: &cairo::Context,
    ctx: &RenderContext,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    palette: &crate::config::ThemePalette,
    hits: &mut Vec<HitRegion>,
) {
    let Some(n) = ctx.notification else { return };
    let [tr, tg, tb, ta] = palette.text_primary;
    let [sr, sg, sb, sa] = palette.text_secondary;

    let pulse = 0.5 + 0.5 * (ctx.anim_time * 5.0).sin();
    let cx = x + 34.0;
    let cy = y + h * 0.5;
    cr.set_source_rgba(0.18, 0.85, 0.45, (0.25 + 0.25 * pulse) * ctx.content_alpha);
    cr.arc(cx, cy, 20.0 + 3.0 * pulse, 0.0, 2.0 * PI);
    let _ = cr.fill();

    cr.set_source_rgba(0.18, 0.88, 0.48, 0.95 * ctx.content_alpha);
    cr.arc(cx, cy, 16.0, 0.0, 2.0 * PI);
    let _ = cr.fill();

    draw_system_icon_centered(
        cr,
        "call-start-symbolic",
        cx - 16.0,
        cy - 16.0,
        32.0,
        32.0,
        16,
        [1.0, 1.0, 1.0, ctx.content_alpha],
    );

    let elapsed = n.received_at.elapsed().as_secs();
    let timer_label = format!("{} · {:02}:{:02}", n.app_name, elapsed / 60, elapsed % 60);
    cr.set_source_rgba(0.32, 0.92, 0.56, ctx.content_alpha);
    draw_text_aligned(cr, &timer_label, x + 64.0, y + 16.0, w - 140.0, 18.0, "Sans Bold 9", pango::Alignment::Left, false);

    cr.set_source_rgba(tr, tg, tb, ta * ctx.content_alpha);
    draw_text_aligned(cr, &n.summary, x + 64.0, y + 36.0, w - 140.0, 22.0, "Sans Bold 11", pango::Alignment::Left, false);

    cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
    draw_text_aligned(cr, &n.body, x + 64.0, y + 58.0, w - 140.0, 18.0, "Sans 9", pango::Alignment::Left, false);

    // Dismiss call pill button
    let btn_x = x + w - 66.0;
    let btn_y = y + (h - 34.0) * 0.5;
    rounded_rect(cr, btn_x, btn_y, 50.0, 34.0, 17.0);
    cr.set_source_rgba(0.95, 0.25, 0.28, 0.90 * ctx.content_alpha);
    let _ = cr.fill();

    draw_system_icon_centered(
        cr,
        "window-close-symbolic",
        btn_x,
        btn_y,
        50.0,
        34.0,
        15,
        [1.0, 1.0, 1.0, ctx.content_alpha],
    );
    hits.push(HitRegion {
        x: btn_x,
        y: btn_y,
        w: 50.0,
        h: 34.0,
        action: HitAction::DismissNotification,
    });
}

fn draw_expanded_music(
    cr: &cairo::Context,
    ctx: &RenderContext,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    palette: &crate::config::ThemePalette,
    hits: &mut Vec<HitRegion>,
) {
    let [tr, tg, tb, ta] = palette.text_primary;
    let [sr, sg, sb, sa] = palette.text_secondary;
    let accent = ctx.media.and_then(|m| m.accent_rgb).unwrap_or(palette.accent);

    let multi = ctx.players.len() > 1;
    let content_top = if multi { y + 34.0 } else { y };

    // Multi-player source selector chips
    if multi {
        let mut chip_x = x + 16.0;
        let chip_y = y + 10.0;
        let chip_h = 22.0;
        let max_chip_x = x + w - 115.0;

        for (idx, p) in ctx.players.iter().enumerate() {
            let chip_w = (p.player_name.chars().count() as f64 * 7.2 + 26.0).clamp(62.0, 110.0);
            if chip_x + chip_w > max_chip_x {
                break;
            }
            let selected = idx == ctx.selected_player_idx;
            rounded_rect(cr, chip_x, chip_y, chip_w, chip_h, 11.0);
            if selected {
                cr.set_source_rgba(accent[0], accent[1], accent[2], 0.28 * ctx.content_alpha);
            } else {
                cr.set_source_rgba(tr, tg, tb, 0.08 * ctx.content_alpha);
            }
            let _ = cr.fill();

            // Playing indicator dot
            if p.playing {
                cr.set_source_rgba(0.24, 0.90, 0.52, 0.95 * ctx.content_alpha);
            } else {
                cr.set_source_rgba(sr, sg, sb, 0.45 * ctx.content_alpha);
            }
            cr.arc(chip_x + 10.0, chip_y + chip_h * 0.5, 3.0, 0.0, 2.0 * PI);
            let _ = cr.fill();

            if selected {
                cr.set_source_rgba(tr, tg, tb, ta * ctx.content_alpha);
            } else {
                cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
            }
            draw_text_aligned(
                cr,
                &p.player_name,
                chip_x + 16.0,
                chip_y,
                chip_w - 20.0,
                chip_h,
                "Sans Bold 8",
                pango::Alignment::Left,
                true,
            );

            hits.push(HitRegion {
                x: chip_x,
                y: chip_y - 2.0,
                w: chip_w,
                h: chip_h + 4.0,
                action: HitAction::SelectPlayer(idx),
            });

            chip_x += chip_w + 6.0;
        }
    }

    // Album art
    let art_sz = 64.0;
    draw_mini_art(cr, ctx.art_surface, x + 18.0, content_top + 16.0, art_sz, 14.0, accent);

    // Clock & settings gear at top right
    let clock_str = format_clock(ctx.config);
    cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
    draw_text_aligned(cr, &clock_str, x + w - 110.0, y + 12.0, 68.0, 18.0, "Sans Bold 9", pango::Alignment::Right, true);

    let gear_x = x + w - 36.0;
    let gear_y = y + 10.0;
    draw_system_icon_centered(
        cr,
        "emblem-system-symbolic",
        gear_x,
        gear_y,
        22.0,
        22.0,
        14,
        [sr, sg, sb, sa * ctx.content_alpha],
    );
    hits.push(HitRegion {
        x: gear_x - 4.0,
        y: gear_y - 4.0,
        w: 30.0,
        h: 30.0,
        action: HitAction::OpenSettings,
    });

    if let Some(media) = ctx.media {
        let tx = x + 94.0;
        let tw = if multi { w - 114.0 } else { w - 150.0 };
        cr.set_source_rgba(tr, tg, tb, ta * ctx.content_alpha);
        draw_text_aligned(cr, &media.title, tx, content_top + 20.0, tw, 24.0, "Sans Bold 11.5", pango::Alignment::Left, false);

        cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
        let artist = if media.artist.is_empty() { &media.player_name } else { &media.artist };
        draw_text_aligned(cr, artist, tx, content_top + 46.0, tw, 20.0, "Sans 9.5", pango::Alignment::Left, false);

        // Clicking specifically on the album art + track info box raises the source app
        hits.push(HitRegion {
            x: x + 14.0,
            y: content_top + 12.0,
            w: (tx + tw) - (x + 14.0),
            h: 72.0,
            action: HitAction::FocusMediaSource,
        });

        // Progress bar
        let bar_x = x + 18.0;
        let bar_y = content_top + 92.0;
        let bar_w = w - 36.0;
        rounded_rect(cr, bar_x, bar_y, bar_w, 4.5, 2.25);
        cr.set_source_rgba(tr, tg, tb, 0.16 * ctx.content_alpha);
        let _ = cr.fill();

        let frac = if media.length_us > 0 {
            (media.position_us as f64 / media.length_us as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if frac > 0.01 {
            rounded_rect(cr, bar_x, bar_y, (bar_w * frac).max(5.0), 4.5, 2.25);
            cr.set_source_rgba(accent[0], accent[1], accent[2], 0.95 * ctx.content_alpha);
            let _ = cr.fill();
        }

        // Media buttons: Prev, Play/Pause, Next
        let btn_y = y + h - 40.0;
        let center_x = x + w * 0.5;
        let play_icon = if media.playing {
            "media-playback-pause-symbolic"
        } else {
            "media-playback-start-symbolic"
        };

        let buttons = [
            (center_x - 68.0, "media-skip-backward-symbolic", HitAction::PrevTrack, false),
            (center_x - 18.0, play_icon, HitAction::PlayPause, true),
            (center_x + 32.0, "media-skip-forward-symbolic", HitAction::NextTrack, false),
        ];

        for (bx, icon_name, action, primary) in buttons {
            if primary {
                rounded_rect(cr, bx, btn_y, 36.0, 32.0, 16.0);
                cr.set_source_rgba(tr, tg, tb, 0.14 * ctx.content_alpha);
                let _ = cr.fill();
            }
            draw_system_icon_centered(
                cr,
                icon_name,
                bx,
                btn_y,
                36.0,
                32.0,
                16,
                [tr, tg, tb, ta * ctx.content_alpha],
            );
            hits.push(HitRegion {
                x: bx - 4.0,
                y: btn_y - 2.0,
                w: 44.0,
                h: 36.0,
                action,
            });
        }

        // Page dots (Music active | Hub | Controls) on bottom-left
        cr.set_source_rgba(tr, tg, tb, 0.90 * ctx.content_alpha);
        cr.arc(x + 24.0, btn_y + 16.0, 3.0, 0.0, 2.0 * PI);
        let _ = cr.fill();
        cr.set_source_rgba(sr, sg, sb, 0.35 * ctx.content_alpha);
        cr.arc(x + 33.0, btn_y + 16.0, 2.6, 0.0, 2.0 * PI);
        let _ = cr.fill();
        cr.arc(x + 42.0, btn_y + 16.0, 2.6, 0.0, 2.0 * PI);
        let _ = cr.fill();

        // Quick switch pill to System Hub
        let hub_w = 78.0;
        let hub_x = x + w - hub_w - 16.0;
        let hub_y = btn_y + 3.0;
        rounded_rect(cr, hub_x, hub_y, hub_w, 26.0, 13.0);
        cr.set_source_rgba(tr, tg, tb, 0.10 * ctx.content_alpha);
        let _ = cr.fill();
        draw_system_icon(
            cr,
            "view-grid-symbolic",
            hub_x + 11.0,
            hub_y + 6.0,
            14,
            [sr, sg, sb, sa * ctx.content_alpha],
        );
        cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
        draw_text_aligned(cr, "Hub", hub_x + 27.0, hub_y, hub_w - 33.0, 26.0, "Sans Bold 8.5", pango::Alignment::Left, true);
        hits.push(HitRegion {
            x: hub_x,
            y: hub_y - 2.0,
            w: hub_w,
            h: 30.0,
            action: HitAction::SwitchToHub,
        });
    }
}

fn draw_expanded_hub(
    cr: &cairo::Context,
    ctx: &RenderContext,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    palette: &crate::config::ThemePalette,
    hits: &mut Vec<HitRegion>,
) {
    let [tr, tg, tb, ta] = palette.text_primary;
    let [sr, sg, sb, sa] = palette.text_secondary;
    let [ar, ag, ab] = palette.accent;

    let now = Local::now();
    let big_clock = if ctx.config.clock_24h {
        now.format("%H:%M:%S").to_string()
    } else {
        now.format("%I:%M:%S %p").to_string()
    };
    let date_str = now.format("%A, %d %b").to_string();

    cr.set_source_rgba(tr, tg, tb, ta * ctx.content_alpha);
    draw_text_aligned(cr, &big_clock, x + 22.0, y + 14.0, 210.0, 30.0, "Sans Bold 16", pango::Alignment::Left, true);

    cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
    draw_text_aligned(cr, &date_str, x + 22.0, y + 46.0, 140.0, 18.0, "Sans 9.5", pango::Alignment::Left, false);

    if let Some(bat) = ctx.sys_stats.battery_pct {
        let bat_icon = if ctx.sys_stats.battery_charging {
            "battery-good-charging-symbolic"
        } else {
            "battery-good-symbolic"
        };
        draw_system_icon(cr, bat_icon, x + 158.0, y + 47.0, 14, [sr, sg, sb, sa * ctx.content_alpha]);
        cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
        draw_text_aligned(cr, &format!("{}%", bat), x + 175.0, y + 46.0, 44.0, 18.0, "Sans Bold 9", pango::Alignment::Left, false);
    }

    // Quick switch to Music (if active) and Controls (Toggles)
    let mut right_btn_x = x + w - 18.0;

    // Settings gear
    let gear_w = 28.0;
    right_btn_x -= gear_w;
    let set_y = y + 18.0;
    rounded_rect(cr, right_btn_x, set_y, gear_w, 28.0, 14.0);
    cr.set_source_rgba(tr, tg, tb, 0.10 * ctx.content_alpha);
    let _ = cr.fill();
    draw_system_icon_centered(
        cr,
        "emblem-system-symbolic",
        right_btn_x,
        set_y,
        gear_w,
        28.0,
        14,
        [tr, tg, tb, ta * ctx.content_alpha],
    );
    hits.push(HitRegion {
        x: right_btn_x,
        y: set_y,
        w: gear_w,
        h: 28.0,
        action: HitAction::OpenSettings,
    });

    // Toggles / Control Center button
    right_btn_x -= 82.0;
    rounded_rect(cr, right_btn_x, set_y, 76.0, 28.0, 14.0);
    cr.set_source_rgba(ar, ag, ab, 0.22 * ctx.content_alpha);
    let _ = cr.fill();
    draw_system_icon(cr, "view-grid-symbolic", right_btn_x + 10.0, set_y + 7.0, 14, [ar, ag, ab, ctx.content_alpha]);
    cr.set_source_rgba(ar, ag, ab, ctx.content_alpha);
    draw_text_aligned(cr, "Panel", right_btn_x + 26.0, set_y, 44.0, 28.0, "Sans Bold 8.5", pango::Alignment::Left, true);
    hits.push(HitRegion {
        x: right_btn_x,
        y: set_y,
        w: 76.0,
        h: 28.0,
        action: HitAction::SwitchToControls,
    });

    if !ctx.players.is_empty() {
        right_btn_x -= 48.0;
        rounded_rect(cr, right_btn_x, set_y, 42.0, 28.0, 14.0);
        cr.set_source_rgba(tr, tg, tb, 0.10 * ctx.content_alpha);
        let _ = cr.fill();
        draw_system_icon_centered(
            cr,
            "audio-x-generic-symbolic",
            right_btn_x,
            set_y,
            42.0,
            28.0,
            14,
            [tr, tg, tb, ta * ctx.content_alpha],
        );
        hits.push(HitRegion {
            x: right_btn_x,
            y: set_y,
            w: 42.0,
            h: 28.0,
            action: HitAction::SwitchToMusic,
        });
    }

    // Interactive Volume row
    let vol_y = y + 74.0;
    let mute_x = x + 22.0;
    let vol_icon = if ctx.volume_muted || ctx.volume_percent == 0 {
        "audio-volume-muted-symbolic"
    } else {
        "audio-volume-high-symbolic"
    };
    draw_system_icon_centered(
        cr,
        vol_icon,
        mute_x,
        vol_y,
        24.0,
        24.0,
        15,
        [tr, tg, tb, ta * ctx.content_alpha],
    );
    hits.push(HitRegion {
        x: mute_x - 4.0,
        y: vol_y - 4.0,
        w: 32.0,
        h: 32.0,
        action: HitAction::ToggleMute,
    });

    let bar_x = x + 52.0;
    let bar_w = w - 122.0;
    let bar_h = 7.0;
    let bar_y = vol_y + 8.5;
    rounded_rect(cr, bar_x, bar_y, bar_w, bar_h, 3.5);
    cr.set_source_rgba(tr, tg, tb, 0.14 * ctx.content_alpha);
    let _ = cr.fill();

    let fill_frac = if ctx.volume_muted { 0.0 } else { (ctx.volume_percent as f64 / 100.0).clamp(0.0, 1.0) };
    if fill_frac > 0.01 {
        rounded_rect(cr, bar_x, bar_y, (bar_w * fill_frac).max(7.0), bar_h, 3.5);
        cr.set_source_rgba(ar, ag, ab, 0.95 * ctx.content_alpha);
        let _ = cr.fill();
    }
    hits.push(HitRegion {
        x: bar_x,
        y: vol_y - 3.0,
        w: bar_w,
        h: 28.0,
        action: HitAction::SetVolume(0.0),
    });

    cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
    draw_text_aligned(cr, &format!("{}%", ctx.volume_percent), x + w - 62.0, vol_y, 40.0, 24.0, "Sans Bold 9", pango::Alignment::Right, true);

    // Interactive Brightness row
    let bri_y = y + 108.0;
    let bri_pct = ctx.sys_stats.brightness_pct.unwrap_or(80);
    draw_system_icon_centered(
        cr,
        "display-brightness-symbolic",
        mute_x,
        bri_y,
        24.0,
        24.0,
        15,
        [tr, tg, tb, ta * ctx.content_alpha],
    );

    let bri_bar_y = bri_y + 8.5;
    rounded_rect(cr, bar_x, bri_bar_y, bar_w, bar_h, 3.5);
    cr.set_source_rgba(tr, tg, tb, 0.14 * ctx.content_alpha);
    let _ = cr.fill();

    let bri_frac = (bri_pct as f64 / 100.0).clamp(0.05, 1.0);
    rounded_rect(cr, bar_x, bri_bar_y, (bar_w * bri_frac).max(7.0), bar_h, 3.5);
    cr.set_source_rgba(1.0, 0.80, 0.30, 0.92 * ctx.content_alpha);
    let _ = cr.fill();
    hits.push(HitRegion {
        x: bar_x,
        y: bri_y - 3.0,
        w: bar_w,
        h: 28.0,
        action: HitAction::SetBrightness(0.0),
    });

    cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
    draw_text_aligned(cr, &format!("{}%", bri_pct), x + w - 62.0, bri_y, 40.0, 24.0, "Sans Bold 9", pango::Alignment::Right, true);

    // Bottom utility bar: CPU/RAM live stats + DND toggle + Area Screenshot
    let bot_y = y + h - 42.0;

    // CPU & RAM pill
    let stats_w = 138.0;
    rounded_rect(cr, x + 20.0, bot_y, stats_w, 28.0, 14.0);
    cr.set_source_rgba(tr, tg, tb, 0.08 * ctx.content_alpha);
    let _ = cr.fill();
    cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
    let stats_str = format!("CPU {}% · RAM {}%", ctx.sys_stats.cpu_pct, ctx.sys_stats.ram_pct);
    draw_text_aligned(cr, &stats_str, x + 20.0, bot_y, stats_w, 28.0, "Sans Bold 8.5", pango::Alignment::Center, true);

    // Do Not Disturb (DND) button
    let dnd_x = x + 166.0;
    let dnd_w = 100.0;
    rounded_rect(cr, dnd_x, bot_y, dnd_w, 28.0, 14.0);
    if ctx.dnd_active {
        cr.set_source_rgba(0.62, 0.42, 1.0, 0.28 * ctx.content_alpha);
    } else {
        cr.set_source_rgba(tr, tg, tb, 0.10 * ctx.content_alpha);
    }
    let _ = cr.fill();
    let dnd_col = if ctx.dnd_active {
        [0.84, 0.72, 1.0, ctx.content_alpha]
    } else {
        [tr, tg, tb, ta * ctx.content_alpha]
    };
    draw_system_icon(cr, "notifications-disabled-symbolic", dnd_x + 12.0, bot_y + 7.0, 14, dnd_col);
    cr.set_source_rgba(dnd_col[0], dnd_col[1], dnd_col[2], dnd_col[3]);
    let dnd_lbl = if ctx.dnd_active { "DND On" } else { "DND" };
    draw_text_aligned(cr, dnd_lbl, dnd_x + 30.0, bot_y, dnd_w - 36.0, 28.0, "Sans Bold 8.5", pango::Alignment::Left, true);
    hits.push(HitRegion {
        x: dnd_x,
        y: bot_y,
        w: dnd_w,
        h: 28.0,
        action: HitAction::ToggleDnd,
    });

    // Quick Area Screenshot button
    let shot_x = x + 274.0;
    let shot_w = w - 294.0;
    rounded_rect(cr, shot_x, bot_y, shot_w, 28.0, 14.0);
    cr.set_source_rgba(ar, ag, ab, 0.20 * ctx.content_alpha);
    let _ = cr.fill();
    draw_system_icon(cr, "applets-screenshooter-symbolic", shot_x + 12.0, bot_y + 7.0, 14, [ar, ag, ab, ctx.content_alpha]);
    cr.set_source_rgba(ar, ag, ab, ctx.content_alpha);
    draw_text_aligned(cr, "Captura", shot_x + 30.0, bot_y, shot_w - 36.0, 28.0, "Sans Bold 8.5", pango::Alignment::Left, true);
    hits.push(HitRegion {
        x: shot_x,
        y: bot_y,
        w: shot_w,
        h: 28.0,
        action: HitAction::TakeScreenshot,
    });
}

fn draw_expanded_controls(
    cr: &cairo::Context,
    ctx: &RenderContext,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    palette: &crate::config::ThemePalette,
    hits: &mut Vec<HitRegion>,
) {
    let [tr, tg, tb, ta] = palette.text_primary;
    let [sr, sg, sb, sa] = palette.text_secondary;
    let [ar, ag, ab] = palette.accent;

    // Header: Back to Hub + Title + Battery + Settings
    let back_x = x + 18.0;
    let top_y = y + 14.0;
    rounded_rect(cr, back_x, top_y, 68.0, 26.0, 13.0);
    cr.set_source_rgba(tr, tg, tb, 0.10 * ctx.content_alpha);
    let _ = cr.fill();
    draw_system_icon(cr, "go-previous-symbolic", back_x + 8.0, top_y + 6.0, 14, [tr, tg, tb, ta * ctx.content_alpha]);
    cr.set_source_rgba(tr, tg, tb, ta * ctx.content_alpha);
    draw_text_aligned(cr, "Hub", back_x + 24.0, top_y, 38.0, 26.0, "Sans Bold 8.5", pango::Alignment::Left, true);
    hits.push(HitRegion {
        x: back_x,
        y: top_y,
        w: 68.0,
        h: 26.0,
        action: HitAction::SwitchToHub,
    });

    cr.set_source_rgba(tr, tg, tb, ta * ctx.content_alpha);
    draw_text_aligned(cr, "Control Center", x + 94.0, top_y, 160.0, 26.0, "Sans Bold 10.5", pango::Alignment::Left, true);

    if let Some(bat) = ctx.sys_stats.battery_pct {
        let bat_icon = if ctx.sys_stats.battery_charging {
            "battery-good-charging-symbolic"
        } else {
            "battery-good-symbolic"
        };
        draw_system_icon(cr, bat_icon, x + w - 102.0, top_y + 6.0, 14, [sr, sg, sb, sa * ctx.content_alpha]);
        cr.set_source_rgba(sr, sg, sb, sa * ctx.content_alpha);
        draw_text_aligned(cr, &format!("{}%", bat), x + w - 85.0, top_y, 34.0, 26.0, "Sans Bold 9", pango::Alignment::Left, true);
    }

    let gear_x = x + w - 48.0;
    rounded_rect(cr, gear_x, top_y, 30.0, 26.0, 13.0);
    cr.set_source_rgba(tr, tg, tb, 0.10 * ctx.content_alpha);
    let _ = cr.fill();
    draw_system_icon_centered(
        cr,
        "emblem-system-symbolic",
        gear_x,
        top_y,
        30.0,
        26.0,
        14,
        [tr, tg, tb, ta * ctx.content_alpha],
    );
    hits.push(HitRegion {
        x: gear_x,
        y: top_y,
        w: 30.0,
        h: 26.0,
        action: HitAction::OpenSettings,
    });

    // 2x2 Smartphone Glass Control Tiles
    let tile_gap = 10.0;
    let tile_w = (w - 36.0 - tile_gap) * 0.5;
    let tile_h = 54.0;
    let col1_x = x + 18.0;
    let col2_x = col1_x + tile_w + tile_gap;
    let row1_y = y + 50.0;
    let row2_y = row1_y + tile_h + 8.0;

    // 1) Wi-Fi Tile
    let wifi_icon = if ctx.sys_stats.wifi_enabled {
        "network-wireless-symbolic"
    } else {
        "network-wireless-offline-symbolic"
    };
    let wifi_sub = if !ctx.sys_stats.wifi_enabled {
        "Apagado"
    } else {
        ctx.sys_stats.wifi_ssid.as_deref().unwrap_or("Sin conexión")
    };
    draw_control_tile(
        cr,
        col1_x,
        row1_y,
        tile_w,
        tile_h,
        ctx.sys_stats.wifi_enabled,
        [0.22, 0.58, 1.0],
        wifi_icon,
        "Wi-Fi",
        wifi_sub,
        true,
        palette,
        ctx.content_alpha,
        hits,
        HitAction::ToggleWifi,
        Some(HitAction::OpenWifiSettings),
    );

    // 2) Bluetooth Tile
    let bt_icon = if ctx.sys_stats.bt_enabled {
        "bluetooth-active-symbolic"
    } else {
        "bluetooth-disabled-symbolic"
    };
    let bt_sub = if !ctx.sys_stats.bt_enabled {
        "Apagado"
    } else {
        ctx.sys_stats.bt_device.as_deref().unwrap_or("Activado")
    };
    draw_control_tile(
        cr,
        col2_x,
        row1_y,
        tile_w,
        tile_h,
        ctx.sys_stats.bt_enabled,
        [0.28, 0.52, 1.0],
        bt_icon,
        "Bluetooth",
        bt_sub,
        true,
        palette,
        ctx.content_alpha,
        hits,
        HitAction::ToggleBluetooth,
        Some(HitAction::OpenBluetoothSettings),
    );

    // 3) Power Profile & Battery Tile
    let (pwr_label, pwr_icon, pwr_rgb) = match ctx.sys_stats.power_profile.as_str() {
        "performance" => ("Rendimiento", "power-profile-performance-symbolic", [1.0, 0.42, 0.28]),
        "power-saver" => ("Ahorro", "power-profile-power-saver-symbolic", [0.24, 0.85, 0.48]),
        _ => ("Balanceado", "power-profile-balanced-symbolic", [ar, ag, ab]),
    };
    draw_control_tile(
        cr,
        col1_x,
        row2_y,
        tile_w,
        tile_h,
        true,
        pwr_rgb,
        pwr_icon,
        "Energía",
        pwr_label,
        false,
        palette,
        ctx.content_alpha,
        hits,
        HitAction::CyclePowerProfile,
        None,
    );

    // 4) Do Not Disturb Tile
    let dnd_sub = if ctx.dnd_active { "Silenciado" } else { "Desactivado" };
    draw_control_tile(
        cr,
        col2_x,
        row2_y,
        tile_w,
        tile_h,
        ctx.dnd_active,
        [0.64, 0.44, 1.0],
        "notifications-disabled-symbolic",
        "No Molestar",
        dnd_sub,
        false,
        palette,
        ctx.content_alpha,
        hits,
        HitAction::ToggleDnd,
        None,
    );

    // Bottom Quick Actions: Screenshot, Lock Screen, System Settings
    let bot_y = y + h - 38.0;
    let btn_gap = 8.0;
    let btn_w = (w - 36.0 - 2.0 * btn_gap) / 3.0;

    let actions = [
        ("applets-screenshooter-symbolic", "Captura", HitAction::TakeScreenshot, false),
        ("system-lock-screen-symbolic", "Bloquear", HitAction::LockScreen, false),
        ("preferences-system-symbolic", "Sistema", HitAction::OpenSystemSettings, true),
    ];

    for (i, (icon_name, label, act, accent_bg)) in actions.iter().enumerate() {
        let bx = x + 18.0 + i as f64 * (btn_w + btn_gap);
        rounded_rect(cr, bx, bot_y, btn_w, 26.0, 13.0);
        if *accent_bg {
            cr.set_source_rgba(ar, ag, ab, 0.20 * ctx.content_alpha);
        } else {
            cr.set_source_rgba(tr, tg, tb, 0.10 * ctx.content_alpha);
        }
        let _ = cr.fill();

        let fg = if *accent_bg {
            [ar, ag, ab, ctx.content_alpha]
        } else {
            [tr, tg, tb, ta * ctx.content_alpha]
        };
        draw_system_icon(cr, icon_name, bx + 12.0, bot_y + 6.0, 14, fg);
        cr.set_source_rgba(fg[0], fg[1], fg[2], fg[3]);
        draw_text_aligned(cr, label, bx + 30.0, bot_y, btn_w - 36.0, 26.0, "Sans Bold 8.5", pango::Alignment::Left, true);
        hits.push(HitRegion {
            x: bx,
            y: bot_y,
            w: btn_w,
            h: 26.0,
            action: *act,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_control_tile(
    cr: &cairo::Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    active: bool,
    active_rgb: [f64; 3],
    icon: &str,
    title: &str,
    subtitle: &str,
    has_sub_settings: bool,
    palette: &crate::config::ThemePalette,
    alpha: f64,
    hits: &mut Vec<HitRegion>,
    main_action: HitAction,
    sub_action: Option<HitAction>,
) {
    let [tr, tg, tb, ta] = palette.text_primary;
    let [sr, sg, sb, sa] = palette.text_secondary;
    let [ar, ag, ab] = active_rgb;

    rounded_rect(cr, x, y, w, h, 16.0);
    if active {
        cr.set_source_rgba(ar, ag, ab, 0.18 * alpha);
    } else {
        cr.set_source_rgba(tr, tg, tb, 0.07 * alpha);
    }
    let _ = cr.fill_preserve();

    cr.set_source_rgba(
        if active { ar } else { tr },
        if active { ag } else { tg },
        if active { ab } else { tb },
        if active { 0.35 * alpha } else { 0.10 * alpha },
    );
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    // Icon circle
    let cx = x + 22.0;
    let cy = y + h * 0.5;
    cr.set_source_rgba(
        if active { ar } else { tr },
        if active { ag } else { tg },
        if active { ab } else { tb },
        if active { 0.90 * alpha } else { 0.14 * alpha },
    );
    cr.arc(cx, cy, 15.0, 0.0, 2.0 * PI);
    let _ = cr.fill();

    draw_system_icon_centered(
        cr,
        icon,
        cx - 15.0,
        cy - 15.0,
        30.0,
        30.0,
        16,
        [1.0, 1.0, 1.0, if active { alpha } else { 0.78 * alpha }],
    );

    let text_x = x + 44.0;
    let text_w = if has_sub_settings { w - 72.0 } else { w - 52.0 };
    cr.set_source_rgba(tr, tg, tb, ta * alpha);
    draw_text_aligned(cr, title, text_x, y + 10.0, text_w, 18.0, "Sans Bold 9.5", pango::Alignment::Left, false);

    cr.set_source_rgba(sr, sg, sb, sa * alpha);
    draw_text_aligned(cr, subtitle, text_x, y + 29.0, text_w, 16.0, "Sans 8", pango::Alignment::Left, false);

    // Optional sub-settings chevron button on right of tile
    if let (true, Some(sub_act)) = (has_sub_settings, sub_action) {
        let sx = x + w - 26.0;
        let sy = y + (h - 22.0) * 0.5;
        rounded_rect(cr, sx, sy, 20.0, 22.0, 10.0);
        cr.set_source_rgba(tr, tg, tb, 0.10 * alpha);
        let _ = cr.fill();
        draw_system_icon_centered(cr, "go-next-symbolic", sx, sy, 20.0, 22.0, 12, [sr, sg, sb, sa * alpha]);
        hits.push(HitRegion {
            x: sx - 2.0,
            y,
            w: 28.0,
            h,
            action: sub_act,
        });
    }

    hits.push(HitRegion {
        x,
        y,
        w: if has_sub_settings { w - 28.0 } else { w },
        h,
        action: main_action,
    });
}

fn draw_mini_art(
    cr: &cairo::Context,
    art: Option<&cairo::ImageSurface>,
    x: f64,
    y: f64,
    size: f64,
    radius: f64,
    accent: [f64; 3],
) {
    cr.save().ok();
    rounded_rect(cr, x, y, size, size, radius);
    cr.clip();

    if let Some(surf) = art {
        let sw = surf.width() as f64;
        let sh = surf.height() as f64;
        if sw > 0.0 && sh > 0.0 {
            cr.translate(x, y);
            cr.scale(size / sw, size / sh);
            let _ = cr.set_source_surface(surf, 0.0, 0.0);
            cr.paint().ok();
        }
    } else {
        cr.set_source_rgba(accent[0], accent[1], accent[2], 0.35);
        cr.paint().ok();
    }
    cr.restore().ok();
}

fn format_clock(config: &Config) -> String {
    let now = Local::now();
    match (config.clock_24h, config.clock_show_seconds) {
        (true, true) => now.format("%H:%M:%S").to_string(),
        (true, false) => now.format("%H:%M").to_string(),
        (false, true) => now.format("%I:%M:%S %p").to_string(),
        (false, false) => now.format("%I:%M %p").to_string(),
    }
}

pub fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI * 0.5, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI * 0.5);
    cr.arc(x + r, y + h - r, r, PI * 0.5, PI);
    cr.arc(x + r, y + r, r, PI, PI * 1.5);
    cr.close_path();
}

fn draw_text_aligned(
    cr: &cairo::Context,
    text: &str,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    font_desc: &str,
    align: pango::Alignment,
    v_center: bool,
) {
    let layout = pangocairo::functions::create_layout(cr);
    let desc = pango::FontDescription::from_string(font_desc);
    layout.set_font_description(Some(&desc));
    layout.set_text(text);
    layout.set_width((w.max(1.0) * pango::SCALE as f64) as i32);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    layout.set_alignment(align);

    let (_, text_h) = layout.pixel_size();
    let ty = if v_center {
        y + (h - text_h as f64) * 0.5
    } else {
        y
    };

    cr.move_to(x, ty);
    pangocairo::functions::show_layout(cr, &layout);
}
