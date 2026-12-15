mod config;
mod physics;
mod services;
mod state;
mod ui;

use gtk::prelude::*;
use services::audio::run_audio_monitor;
use services::mpris::run_mpris_service;
use services::notifications::run_notification_monitor;
use services::system::run_system_monitor;
use state::{IslandEvent, MediaCommand};
use std::sync::mpsc;
use tokio::sync::mpsc as tokio_mpsc;

fn main() {
    let (ev_tx, ev_rx) = mpsc::channel::<IslandEvent>();
    let (cmd_tx, cmd_rx) = tokio_mpsc::unbounded_channel::<MediaCommand>();

    // Background async runtime for D-Bus (MPRIS + Notifications) and Audio (pactl)
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("Failed to create Tokio runtime");

        rt.block_on(async move {
            let mpris_tx = ev_tx.clone();
            let notif_tx = ev_tx.clone();
            let audio_tx = ev_tx.clone();
            let sys_tx = ev_tx;

            tokio::join!(
                run_mpris_service(mpris_tx, cmd_rx),
                run_notification_monitor(notif_tx),
                run_audio_monitor(audio_tx),
                run_system_monitor(sys_tx),
            );
        });
    });

    let app = gtk::Application::new(
        Some("io.github.nicomania11.LiquidIsland"),
        gtk::gio::ApplicationFlags::FLAGS_NONE,
    );

    let rx_cell = std::cell::RefCell::new(Some(ev_rx));
    let cmd_cell = std::cell::RefCell::new(Some(cmd_tx));

    app.connect_activate(move |app| {
        if let (Some(rx), Some(cmd)) = (rx_cell.borrow_mut().take(), cmd_cell.borrow_mut().take()) {
            ui::window::build_and_run_ui(app, rx, cmd);
        }
    });

    app.run();
}
