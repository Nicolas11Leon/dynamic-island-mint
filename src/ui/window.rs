use crate::config::Config;
use crate::physics::Spring;
use crate::services::audio::{set_volume_blocking, toggle_mute_blocking};
use crate::services::system::{
    lock_screen_blocking, open_cinnamon_settings, set_brightness_blocking,
    set_power_profile_blocking, take_area_screenshot, toggle_bluetooth_blocking,
    toggle_wifi_blocking,
};
use crate::state::{IslandEvent, IslandMode, MediaCommand, MediaInfo, NotificationInfo, SystemStats};
use crate::ui::renderer::{draw_island, target_dimensions, HitAction, HitRegion, RenderContext};
use crate::ui::settings::open_settings_window;
use gdk::prelude::*;
use gtk::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

const CANVAS_W: i32 = 440;
const CANVAS_H: i32 = 240;

struct AppState {
    config: Rc<RefCell<Config>>,
    mode: IslandMode,
    players: Vec<MediaInfo>,
    selected_bus: Option<String>,
    art_cache: HashMap<String, (cairo::ImageSurface, [f64; 3])>,
    notification: Option<NotificationInfo>,
    volume_percent: u8,
    volume_muted: bool,
    mic_active: bool,
    dnd_active: bool,
    sys_stats: SystemStats,
    transient_until: Option<Instant>,

    w_spring: Spring,
    h_spring: Spring,
    r_spring: Spring,
    anim_time: f64,
    last_frame: Instant,
    last_shape: (i32, i32),
    drag_start: Option<(f64, f64, Option<(HitAction, f64, f64)>)>,
    hit_regions: Vec<HitRegion>,
}

impl AppState {
    fn new(config: Config) -> Self {
        let (tw, th, tr) = target_dimensions(&IslandMode::Compact, None, 0, false, false, &config);
        Self {
            config: Rc::new(RefCell::new(config)),
            mode: IslandMode::Compact,
            players: Vec::new(),
            selected_bus: None,
            art_cache: HashMap::new(),
            notification: None,
            volume_percent: 50,
            volume_muted: false,
            mic_active: false,
            dnd_active: false,
            sys_stats: SystemStats::default(),
            transient_until: None,

            w_spring: Spring::new(tw),
            h_spring: Spring::new(th),
            r_spring: Spring::new(tr),
            anim_time: 0.0,
            last_frame: Instant::now(),
            last_shape: (0, 0),
            drag_start: None,
            hit_regions: Vec::new(),
        }
    }

    fn selected_player_index(&self) -> usize {
        if let Some(ref bus) = self.selected_bus {
            if let Some(pos) = self.players.iter().position(|p| &p.bus_name == bus) {
                return pos;
            }
        }
        0
    }

    fn active_media(&self) -> Option<&MediaInfo> {
        if self.players.is_empty() {
            None
        } else {
            self.players.get(self.selected_player_index())
        }
    }

    fn active_art_surface(&self) -> Option<&cairo::ImageSurface> {
        let media = self.active_media()?;
        if media.art_url.is_empty() {
            return None;
        }
        self.art_cache.get(&media.art_url).map(|(surf, _)| surf)
    }

    fn update_targets(&mut self) {
        let cfg = self.config.borrow();
        let active = self.active_media();
        let (tw, th, tr) = target_dimensions(
            &self.mode,
            active,
            self.players.len(),
            self.mic_active,
            self.dnd_active,
            &cfg,
        );
        self.w_spring.set_target(tw);
        self.h_spring.set_target(th);
        self.r_spring.set_target(tr);
    }
}

pub fn build_and_run_ui(
    app: &gtk::Application,
    rx: Receiver<IslandEvent>,
    media_cmd_tx: UnboundedSender<MediaCommand>,
) {
    let config = Config::load();
    let state = Rc::new(RefCell::new(AppState::new(config)));

    let window = gtk::ApplicationWindow::new(app);
    window.set_title("Liquid Island");
    window.set_decorated(false);
    window.set_resizable(false);
    window.set_app_paintable(true);
    window.set_skip_taskbar_hint(true);
    window.set_skip_pager_hint(true);
    window.set_keep_above(true);
    window.set_accept_focus(false);
    window.set_type_hint(gdk::WindowTypeHint::Dock);
    window.stick();
    window.set_default_size(CANVAS_W, CANVAS_H);

    if let Some(screen) = gtk::prelude::WidgetExt::screen(&window) {
        if let Some(visual) = screen.rgba_visual() {
            window.set_visual(Some(&visual));
        }
    }

    let drawing_area = gtk::DrawingArea::new();
    drawing_area.set_size_request(CANVAS_W, CANVAS_H);
    drawing_area.add_events(
        gdk::EventMask::BUTTON_PRESS_MASK
            | gdk::EventMask::BUTTON_RELEASE_MASK
            | gdk::EventMask::POINTER_MOTION_MASK
            | gdk::EventMask::ENTER_NOTIFY_MASK
            | gdk::EventMask::LEAVE_NOTIFY_MASK
            | gdk::EventMask::SCROLL_MASK,
    );
    window.add(&drawing_area);

    position_window(&window, &state.borrow().config.borrow());

    // Draw callback
    {
        let st = state.clone();
        let win_ref = window.clone();
        drawing_area.connect_draw(move |_, cr| {
            cr.set_operator(cairo::Operator::Clear);
            let _ = cr.paint();
            cr.set_operator(cairo::Operator::Over);

            let mut s = st.borrow_mut();
            let cfg = s.config.borrow().clone();
            let sel_idx = s.selected_player_index();
            let active_media = s.active_media().cloned();
            let art_surf = s.active_art_surface();

            let ctx = RenderContext {
                canvas_w: CANVAS_W as f64,
                canvas_h: CANVAS_H as f64,
                pill_w: s.w_spring.value,
                pill_h: s.h_spring.value,
                corner_r: s.r_spring.value,
                mode: &s.mode,
                config: &cfg,
                media: active_media.as_ref(),
                players: &s.players,
                selected_player_idx: sel_idx,
                art_surface: art_surf,
                notification: s.notification.as_ref(),
                volume_percent: s.volume_percent,
                volume_muted: s.volume_muted,
                mic_active: s.mic_active,
                dnd_active: s.dnd_active,
                sys_stats: &s.sys_stats,
                anim_time: s.anim_time,
                content_alpha: 1.0,
            };

            let hits = draw_island(cr, &ctx);
            let shape_dims = (s.w_spring.value.ceil() as i32, s.h_spring.value.ceil() as i32);
            if shape_dims != s.last_shape {
                update_input_shape(&win_ref, s.w_spring.value, s.h_spring.value);
                s.last_shape = shape_dims;
            }
            s.hit_regions = hits;

            glib::Propagation::Stop
        });
    }

    // Mouse press: start swipe/slider tracking
    {
        let st = state.clone();
        let da = drawing_area.clone();
        drawing_area.connect_button_press_event(move |_, ev| {
            let (px, py) = ev.position();
            let mut s = st.borrow_mut();
            let hit = s
                .hit_regions
                .iter()
                .find(|r| r.contains(px, py))
                .map(|r| (r.action, r.x, r.w));

            if let Some((HitAction::SetVolume(_), rx_x, rx_w)) = hit {
                let frac = ((px - rx_x) / rx_w.max(1.0)).clamp(0.0, 1.0);
                let pct = (frac * 100.0).round() as u8;
                s.volume_percent = pct;
                s.volume_muted = false;
                set_volume_blocking(pct);
                da.queue_draw();
            } else if let Some((HitAction::SetBrightness(_), rx_x, rx_w)) = hit {
                let frac = ((px - rx_x) / rx_w.max(1.0)).clamp(0.05, 1.0);
                let pct = (frac * 100.0).round() as u8;
                s.sys_stats.brightness_pct = Some(pct);
                set_brightness_blocking(pct);
                da.queue_draw();
            }

            s.drag_start = Some((px, py, hit));
            glib::Propagation::Stop
        });
    }

    // Mouse drag: smooth slider scrubbing
    {
        let st = state.clone();
        let da = drawing_area.clone();
        drawing_area.connect_motion_notify_event(move |_, ev| {
            let (px, _) = ev.position();
            let mut s = st.borrow_mut();
            if let Some((_, _, Some((act, rx_x, rx_w)))) = s.drag_start {
                match act {
                    HitAction::SetVolume(_) => {
                        let frac = ((px - rx_x) / rx_w.max(1.0)).clamp(0.0, 1.0);
                        let pct = (frac * 100.0).round() as u8;
                        if pct != s.volume_percent {
                            s.volume_percent = pct;
                            s.volume_muted = false;
                            set_volume_blocking(pct);
                            da.queue_draw();
                        }
                    }
                    HitAction::SetBrightness(_) => {
                        let frac = ((px - rx_x) / rx_w.max(1.0)).clamp(0.05, 1.0);
                        let pct = (frac * 100.0).round() as u8;
                        if s.sys_stats.brightness_pct != Some(pct) {
                            s.sys_stats.brightness_pct = Some(pct);
                            set_brightness_blocking(pct);
                            da.queue_draw();
                        }
                    }
                    _ => {}
                }
            }
            glib::Propagation::Stop
        });
    }

    // Mouse release: horizontal swipe switches ExpandedMusic <-> ExpandedHub, otherwise normal click
    {
        let st = state.clone();
        let da = drawing_area.clone();
        let win_ref = window.clone();
        let cmd_tx = media_cmd_tx.clone();
        drawing_area.connect_button_release_event(move |_, ev| {
            let (px, py) = ev.position();
            let mut s = st.borrow_mut();
            let Some((start_x, _start_y, press_hit)) = s.drag_start.take() else {
                return glib::Propagation::Stop;
            };

            let is_slider = matches!(
                press_hit,
                Some((HitAction::SetVolume(_) | HitAction::SetBrightness(_), _, _))
            );
            let dx = px - start_x;

            if !is_slider
                && dx.abs() > 26.0
                && matches!(
                    s.mode,
                    IslandMode::ExpandedMusic | IslandMode::ExpandedHub | IslandMode::ExpandedControls
                )
            {
                let forward = dx < 0.0; // swipe left = next page, swipe right = previous page
                s.mode = cycle_expanded_page(s.mode, forward, !s.players.is_empty());
                s.update_targets();
                da.queue_draw();
                return glib::Propagation::Stop;
            }

            if is_slider {
                return glib::Propagation::Stop;
            }

            let action = s
                .hit_regions
                .iter()
                .find(|r| r.contains(px, py))
                .map(|r| r.action);

            if let Some(act) = action {
                let target_bus = s
                    .active_media()
                    .map(|m| m.bus_name.clone())
                    .unwrap_or_default();

                match act {
                    HitAction::PrevTrack => {
                        if !target_bus.is_empty() {
                            let _ = cmd_tx.send(MediaCommand::Previous(target_bus));
                        }
                    }
                    HitAction::PlayPause => {
                        if !target_bus.is_empty() {
                            let _ = cmd_tx.send(MediaCommand::PlayPause(target_bus));
                        }
                    }
                    HitAction::NextTrack => {
                        if !target_bus.is_empty() {
                            let _ = cmd_tx.send(MediaCommand::Next(target_bus));
                        }
                    }
                    HitAction::FocusMediaSource => {
                        if !target_bus.is_empty() {
                            let _ = cmd_tx.send(MediaCommand::Raise(target_bus));
                        }
                        s.mode = IslandMode::Compact;
                        s.update_targets();
                    }
                    HitAction::SelectPlayer(idx) => {
                        if let Some(p) = s.players.get(idx) {
                            s.selected_bus = Some(p.bus_name.clone());
                            s.update_targets();
                        }
                    }
                    HitAction::SwitchToHub => {
                        s.mode = IslandMode::ExpandedHub;
                        s.update_targets();
                    }
                    HitAction::SwitchToMusic => {
                        if !s.players.is_empty() {
                            s.mode = IslandMode::ExpandedMusic;
                            s.update_targets();
                        }
                    }
                    HitAction::SwitchToControls => {
                        s.mode = IslandMode::ExpandedControls;
                        s.update_targets();
                    }
                    HitAction::ToggleWifi => {
                        let next = !s.sys_stats.wifi_enabled;
                        s.sys_stats.wifi_enabled = next;
                        if !next {
                            s.sys_stats.wifi_ssid = None;
                        }
                        toggle_wifi_blocking(next);
                    }
                    HitAction::OpenWifiSettings => {
                        s.mode = IslandMode::Compact;
                        s.update_targets();
                        open_cinnamon_settings("network");
                    }
                    HitAction::ToggleBluetooth => {
                        let next = !s.sys_stats.bt_enabled;
                        s.sys_stats.bt_enabled = next;
                        if !next {
                            s.sys_stats.bt_device = None;
                        }
                        toggle_bluetooth_blocking(next);
                    }
                    HitAction::OpenBluetoothSettings => {
                        s.mode = IslandMode::Compact;
                        s.update_targets();
                        open_cinnamon_settings("bluetooth");
                    }
                    HitAction::CyclePowerProfile => {
                        let next = match s.sys_stats.power_profile.as_str() {
                            "balanced" => "performance",
                            "performance" => "power-saver",
                            _ => "balanced",
                        };
                        s.sys_stats.power_profile = next.to_string();
                        set_power_profile_blocking(next);
                    }
                    HitAction::LockScreen => {
                        s.mode = IslandMode::Compact;
                        s.update_targets();
                        lock_screen_blocking();
                    }
                    HitAction::OpenSystemSettings => {
                        s.mode = IslandMode::Compact;
                        s.update_targets();
                        open_cinnamon_settings("");
                    }
                    HitAction::DismissNotification => {
                        s.notification = None;
                        s.transient_until = None;
                        s.mode = IslandMode::Compact;
                        s.update_targets();
                    }
                    HitAction::ToggleMute => {
                        toggle_mute_blocking();
                    }
                    HitAction::SetVolume(_) | HitAction::SetBrightness(_) => {}
                    HitAction::ToggleDnd => {
                        s.dnd_active = !s.dnd_active;
                        s.update_targets();
                    }
                    HitAction::TakeScreenshot => {
                        s.mode = IslandMode::Compact;
                        s.update_targets();
                        take_area_screenshot();
                    }
                    HitAction::OpenSettings => {
                        let cfg_rc = s.config.clone();
                        let st_cb = st.clone();
                        let da_cb = da.clone();
                        let win_cb = win_ref.clone();
                        drop(s);
                        open_settings_window(
                            cfg_rc,
                            Rc::new(move || {
                                let mut s2 = st_cb.borrow_mut();
                                position_window(&win_cb, &s2.config.borrow());
                                s2.update_targets();
                                da_cb.queue_draw();
                            }),
                        );
                        return glib::Propagation::Stop;
                    }
                    HitAction::ToggleExpand => {
                        s.transient_until = None;
                        s.mode = match s.mode {
                            IslandMode::Compact => {
                                if s.config.borrow().enable_music && !s.players.is_empty() {
                                    IslandMode::ExpandedMusic
                                } else {
                                    IslandMode::ExpandedHub
                                }
                            }
                            _ => IslandMode::Compact,
                        };
                        s.update_targets();
                    }
                }
                da.queue_draw();
            }
            glib::Propagation::Stop
        });
    }

    // Scroll on pill adjusts volume (vertical) or switches expanded pages (horizontal)
    {
        let st = state.clone();
        let da = drawing_area.clone();
        drawing_area.connect_scroll_event(move |_, ev| {
            let mut s = st.borrow_mut();
            match ev.direction() {
                gdk::ScrollDirection::Left | gdk::ScrollDirection::Right => {
                    if matches!(
                        s.mode,
                        IslandMode::ExpandedMusic | IslandMode::ExpandedHub | IslandMode::ExpandedControls
                    ) {
                        let forward = ev.direction() == gdk::ScrollDirection::Right;
                        s.mode = cycle_expanded_page(s.mode, forward, !s.players.is_empty());
                        s.update_targets();
                        da.queue_draw();
                    }
                }
                gdk::ScrollDirection::Up | gdk::ScrollDirection::Down => {
                    let delta = if ev.direction() == gdk::ScrollDirection::Up {
                        5
                    } else {
                        -5
                    };
                    let next = (s.volume_percent as i32 + delta).clamp(0, 100) as u8;
                    s.volume_percent = next;
                    s.volume_muted = false;
                    set_volume_blocking(next);
                    da.queue_draw();
                }
                _ => {}
            }
            glib::Propagation::Stop
        });
    }

    // 60 FPS animation + D-Bus event polling loop
    {
        let st = state.clone();
        let da = drawing_area.clone();
        let mut last_clock_sec = chrono::Local::now().timestamp();

        glib::timeout_add_local(Duration::from_millis(16), move || {
            let mut s = st.borrow_mut();
            let mut needs_redraw = false;

            while let Ok(ev) = rx.try_recv() {
                match ev {
                    IslandEvent::MediaUpdated(mut new_players) => {
                        // Detect if a player just started playing so we can smart-focus it
                        let newly_playing = new_players
                            .iter()
                            .find(|np| {
                                np.playing
                                    && s.players
                                        .iter()
                                        .find(|op| op.bus_name == np.bus_name)
                                        .is_none_or(|op| !op.playing)
                            })
                            .map(|p| p.bus_name.clone());

                        // Apply cached accent colors
                        for p in &mut new_players {
                            if let Some((_, accent)) = s.art_cache.get(&p.art_url) {
                                p.accent_rgb = Some(*accent);
                            }
                        }

                        s.players = new_players;

                        if let Some(bus) = newly_playing {
                            s.selected_bus = Some(bus);
                        } else if let Some(ref cur) = s.selected_bus {
                            if !s.players.iter().any(|p| &p.bus_name == cur) {
                                s.selected_bus = s.players.first().map(|p| p.bus_name.clone());
                            }
                        } else {
                            s.selected_bus = s.players.first().map(|p| p.bus_name.clone());
                        }

                        if s.players.is_empty() && s.mode == IslandMode::ExpandedMusic {
                            s.mode = IslandMode::Compact;
                        }
                        s.update_targets();
                        needs_redraw = true;
                    }
                    IslandEvent::AlbumArtLoaded {
                        url,
                        mut rgba,
                        width,
                        height,
                        accent_rgb,
                    } => {
                        let stride = (width * 4) as i32;
                        if let Ok(surf) = cairo::ImageSurface::create_for_data(
                            rgba.drain(..).collect::<Vec<u8>>(),
                            cairo::Format::ARgb32,
                            width as i32,
                            height as i32,
                            stride,
                        ) {
                            if s.art_cache.len() > 24 {
                                s.art_cache.clear();
                            }
                            s.art_cache.insert(url.clone(), (surf, accent_rgb));
                            for p in &mut s.players {
                                if p.art_url == url {
                                    p.accent_rgb = Some(accent_rgb);
                                }
                            }
                            needs_redraw = true;
                        }
                    }
                    IslandEvent::NotificationReceived(notif) => {
                        let cfg = s.config.borrow().clone();
                        if notif.is_call && cfg.enable_calls {
                            s.notification = Some(notif);
                            s.mode = IslandMode::Call;
                            s.transient_until = None;
                            s.update_targets();
                            needs_redraw = true;
                        } else if !notif.is_call && cfg.enable_notifications && !s.dnd_active {
                            s.notification = Some(notif);
                            s.mode = IslandMode::Notification;
                            s.transient_until = Some(
                                Instant::now()
                                    + Duration::from_secs(cfg.notification_timeout_secs),
                            );
                            s.update_targets();
                            needs_redraw = true;
                        }
                    }
                    IslandEvent::VolumeChanged { percent, muted } => {
                        s.volume_percent = percent;
                        s.volume_muted = muted;
                        if s.config.borrow().enable_volume_osd && s.mode == IslandMode::Compact {
                            s.mode = IslandMode::VolumeOsd;
                            s.transient_until = Some(Instant::now() + Duration::from_secs(2));
                            s.update_targets();
                        } else if s.mode == IslandMode::VolumeOsd {
                            s.transient_until = Some(Instant::now() + Duration::from_secs(2));
                        }
                        needs_redraw = true;
                    }
                    IslandEvent::MicActiveChanged(active) => {
                        s.mic_active = active;
                        s.update_targets();
                        needs_redraw = true;
                    }
                    IslandEvent::SystemStatsUpdated(stats) => {
                        s.sys_stats = stats;
                        needs_redraw = true;
                    }
                }
            }

            if let Some(until) = s.transient_until {
                if Instant::now() >= until {
                    s.transient_until = None;
                    s.notification = None;
                    s.mode = IslandMode::Compact;
                    s.update_targets();
                    needs_redraw = true;
                }
            }

            let now = Instant::now();
            let dt = (now - s.last_frame).as_secs_f64();
            s.last_frame = now;
            s.anim_time += dt;

            let (stiff, damp) = {
                let c = s.config.borrow();
                (c.spring_stiffness, c.spring_damping)
            };
            let moving_w = s.w_spring.step(dt, stiff, damp);
            let moving_h = s.h_spring.step(dt, stiff, damp);
            let moving_r = s.r_spring.step(dt, stiff, damp);

            if moving_w || moving_h || moving_r {
                needs_redraw = true;
            }

            let continuous_anim = s.active_media().is_some_and(|m| m.playing)
                || s.mode == IslandMode::Call
                || s.mic_active;

            let sec_now = chrono::Local::now().timestamp();
            if sec_now != last_clock_sec {
                last_clock_sec = sec_now;
                needs_redraw = true;
            }

            if needs_redraw || continuous_anim {
                da.queue_draw();
            }

            glib::ControlFlow::Continue
        });
    }

    window.show_all();
    let s = state.borrow();
    update_input_shape(&window, s.w_spring.value, s.h_spring.value);
}

fn cycle_expanded_page(current: IslandMode, forward: bool, has_music: bool) -> IslandMode {
    match (current, forward, has_music) {
        (IslandMode::ExpandedMusic, true, _) => IslandMode::ExpandedHub,
        (IslandMode::ExpandedMusic, false, _) => IslandMode::ExpandedControls,
        (IslandMode::ExpandedHub, true, _) => IslandMode::ExpandedControls,
        (IslandMode::ExpandedHub, false, true) => IslandMode::ExpandedMusic,
        (IslandMode::ExpandedHub, false, false) => IslandMode::ExpandedControls,
        (IslandMode::ExpandedControls, true, true) => IslandMode::ExpandedMusic,
        (IslandMode::ExpandedControls, true, false) => IslandMode::ExpandedHub,
        (IslandMode::ExpandedControls, false, _) => IslandMode::ExpandedHub,
        (other, _, _) => other,
    }
}

fn position_window(window: &gtk::ApplicationWindow, config: &Config) {
    if let Some(display) = gdk::Display::default() {
        if let Some(monitor) = display.primary_monitor().or_else(|| display.monitor(0)) {
            let geom = monitor.geometry();
            let x = geom.x() + (geom.width() - CANVAS_W) / 2 + config.horizontal_offset;
            let y = geom.y() + config.top_margin - 10;
            window.move_(x, y);
        }
    }
}

fn update_input_shape(window: &gtk::ApplicationWindow, pill_w: f64, pill_h: f64) {
    if let Some(gdk_win) = window.window() {
        let x = ((CANVAS_W as f64 - pill_w) * 0.5).floor() as i32;
        let y = 10;
        let rect = cairo::RectangleInt::new(x, y, pill_w.ceil() as i32, pill_h.ceil() as i32);
        let region = cairo::Region::create_rectangle(&rect);
        gdk_win.input_shape_combine_region(&region, 0, 0);
    }
}
