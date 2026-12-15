use crate::config::{Config, ThemePreset};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub fn open_settings_window(
    config: Rc<RefCell<Config>>,
    on_change: Rc<dyn Fn()>,
) {
    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title("Liquid Island — Configuracion");
    win.set_default_size(400, 440);
    win.set_resizable(false);
    win.set_position(gtk::WindowPosition::Center);
    win.set_keep_above(true);

    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 12);
    vbox.set_margin_top(18);
    vbox.set_margin_bottom(18);
    vbox.set_margin_start(20);
    vbox.set_margin_end(20);

    let cfg_snapshot = config.borrow().clone();

    // Theme selector
    let theme_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let theme_lbl = gtk::Label::new(Some("Estilo visual:"));
    theme_lbl.set_halign(gtk::Align::Start);
    theme_lbl.set_hexpand(true);
    let theme_combo = gtk::ComboBoxText::new();
    theme_combo.append_text("Liquid Glass");
    theme_combo.append_text("Obsidian OLED");
    theme_combo.append_text("Frosted Light");
    theme_combo.append_text("Custom");
    theme_combo.set_active(Some(cfg_snapshot.theme.to_index() as u32));
    theme_row.pack_start(&theme_lbl, true, true, 0);
    theme_row.pack_start(&theme_combo, false, false, 0);
    vbox.pack_start(&theme_row, false, false, 0);

    // Glass opacity slider
    let op_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let op_lbl = gtk::Label::new(Some("Opacidad del cristal:"));
    op_lbl.set_halign(gtk::Align::Start);
    let op_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.35, 0.96, 0.02);
    op_scale.set_value(cfg_snapshot.glass_opacity);
    op_scale.set_hexpand(true);
    op_row.pack_start(&op_lbl, false, false, 0);
    op_row.pack_start(&op_scale, true, true, 0);
    vbox.pack_start(&op_row, false, false, 0);

    // Top margin slider
    let margin_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let margin_lbl = gtk::Label::new(Some("Margen superior (px):"));
    margin_lbl.set_halign(gtk::Align::Start);
    let margin_spin = gtk::SpinButton::with_range(0.0, 60.0, 1.0);
    margin_spin.set_value(cfg_snapshot.top_margin as f64);
    margin_row.pack_start(&margin_lbl, true, true, 0);
    margin_row.pack_start(&margin_spin, false, false, 0);
    vbox.pack_start(&margin_row, false, false, 0);

    // Toggles
    let cb_24h = gtk::CheckButton::with_label("Reloj formato 24 horas");
    cb_24h.set_active(cfg_snapshot.clock_24h);
    vbox.pack_start(&cb_24h, false, false, 0);

    let cb_secs = gtk::CheckButton::with_label("Mostrar segundos en la pildora");
    cb_secs.set_active(cfg_snapshot.clock_show_seconds);
    vbox.pack_start(&cb_secs, false, false, 0);

    let cb_glow = gtk::CheckButton::with_label("Brillo adaptativo segun caratula");
    cb_glow.set_active(cfg_snapshot.adaptive_album_glow);
    vbox.pack_start(&cb_glow, false, false, 0);

    let cb_music = gtk::CheckButton::with_label("Modulo de Musica (MPRIS)");
    cb_music.set_active(cfg_snapshot.enable_music);
    vbox.pack_start(&cb_music, false, false, 0);

    let cb_notif = gtk::CheckButton::with_label("Notificaciones del sistema");
    cb_notif.set_active(cfg_snapshot.enable_notifications);
    vbox.pack_start(&cb_notif, false, false, 0);

    let cb_calls = gtk::CheckButton::with_label("Alertas de llamadas entrantes");
    cb_calls.set_active(cfg_snapshot.enable_calls);
    vbox.pack_start(&cb_calls, false, false, 0);

    let cb_vol = gtk::CheckButton::with_label("OSD de Volumen y punto de Microfono");
    cb_vol.set_active(cfg_snapshot.enable_volume_osd);
    vbox.pack_start(&cb_vol, false, false, 0);

    let info = gtk::Label::new(Some(&format!(
        "Config guardada en:\n{}",
        Config::config_path().display()
    )));
    info.set_halign(gtk::Align::Start);
    info.set_opacity(0.65);
    vbox.pack_start(&info, false, false, 6);

    // Wire live updates
    {
        let cfg = config.clone();
        let cb = on_change.clone();
        theme_combo.connect_changed(move |combo| {
            if let Some(idx) = combo.active() {
                let mut c = cfg.borrow_mut();
                c.theme = ThemePreset::from_index(idx as usize);
                let _ = c.save();
                drop(c);
                cb();
            }
        });
    }
    {
        let cfg = config.clone();
        let cb = on_change.clone();
        op_scale.connect_value_changed(move |s| {
            let mut c = cfg.borrow_mut();
            c.glass_opacity = s.value();
            let _ = c.save();
            drop(c);
            cb();
        });
    }
    {
        let cfg = config.clone();
        let cb = on_change.clone();
        margin_spin.connect_value_changed(move |s| {
            let mut c = cfg.borrow_mut();
            c.top_margin = s.value() as i32;
            let _ = c.save();
            drop(c);
            cb();
        });
    }

    macro_rules! bind_toggle {
        ($widget:expr, $field:ident) => {{
            let cfg = config.clone();
            let cb = on_change.clone();
            $widget.connect_toggled(move |w| {
                let mut c = cfg.borrow_mut();
                c.$field = w.is_active();
                let _ = c.save();
                drop(c);
                cb();
            });
        }};
    }

    bind_toggle!(cb_24h, clock_24h);
    bind_toggle!(cb_secs, clock_show_seconds);
    bind_toggle!(cb_glow, adaptive_album_glow);
    bind_toggle!(cb_music, enable_music);
    bind_toggle!(cb_notif, enable_notifications);
    bind_toggle!(cb_calls, enable_calls);

    {
        let cfg = config.clone();
        let cb = on_change.clone();
        cb_vol.connect_toggled(move |w| {
            let mut c = cfg.borrow_mut();
            c.enable_volume_osd = w.is_active();
            c.enable_mic_indicator = w.is_active();
            let _ = c.save();
            drop(c);
            cb();
        });
    }

    win.add(&vbox);
    win.show_all();
}
