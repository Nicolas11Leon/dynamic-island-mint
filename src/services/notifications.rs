use crate::state::{IslandEvent, NotificationInfo};
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::time::Instant;
use zbus::export::futures_util::StreamExt;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, MessageStream, MessageType};

pub async fn run_notification_monitor(tx: Sender<IslandEvent>) {
    let Ok(conn) = Connection::session().await else {
        return;
    };

    let rules = ["type='method_call',interface='org.freedesktop.Notifications',member='Notify'"];
    if conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus.Monitoring"),
            "BecomeMonitor",
            &(&rules[..], 0u32),
        )
        .await
        .is_err()
    {
        return;
    }

    let mut stream = MessageStream::from(&conn);
    while let Some(Ok(msg)) = stream.next().await {
        if msg.header().message_type() != MessageType::MethodCall {
            continue;
        }
        let body = msg.body();
        if let Ok((app_name, _replaces_id, _app_icon, summary, text_body, _actions, hints, _timeout)) =
            body.deserialize::<(
                String,
                u32,
                String,
                String,
                String,
                Vec<String>,
                HashMap<String, OwnedValue>,
                i32,
            )>()
        {
            if summary.trim().is_empty() && text_body.trim().is_empty() {
                continue;
            }
            let is_call = detect_call(&app_name, &summary, &text_body, &hints);
            let _ = tx.send(IslandEvent::NotificationReceived(NotificationInfo {
                app_name,
                summary,
                body: strip_html_tags(&text_body),
                is_call,
                received_at: Instant::now(),
            }));
        }
    }
}

fn detect_call(
    app: &str,
    summary: &str,
    body: &str,
    hints: &HashMap<String, OwnedValue>,
) -> bool {
    if let Some(cat) = hints.get("category") {
        if let Value::Str(s) = &**cat {
            if s.as_str().contains("call") {
                return true;
            }
        }
    }
    let combined = format!("{} {} {}", app, summary, body).to_lowercase();
    let call_keywords = [
        "incoming call",
        "is calling",
        "llamada entrante",
        "te está llamando",
        "llamando",
        "ringing",
        "voice call",
        "video call",
        "videollamada",
    ];
    call_keywords.iter().any(|kw| combined.contains(kw))
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
}
