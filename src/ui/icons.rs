use gdk::prelude::GdkContextExt;
use gtk::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static ICON_CACHE: RefCell<HashMap<(String, i32, u8, u8, u8), gdk_pixbuf::Pixbuf>> =
        RefCell::new(HashMap::new());
}

/// Draws a crisp symbolic icon from the active GTK system icon theme,
/// tinted to `rgba` and cached by `(name, size, r, g, b)`.
pub fn draw_system_icon(
    cr: &cairo::Context,
    name: &str,
    x: f64,
    y: f64,
    size: i32,
    rgba: [f64; 4],
) {
    let rq = (rgba[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let gq = (rgba[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let bq = (rgba[2].clamp(0.0, 1.0) * 255.0).round() as u8;

    let pixbuf = ICON_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        let key = (name.to_string(), size, rq, gq, bq);
        if let Some(pb) = map.get(&key) {
            return Some(pb.clone());
        }

        let theme = gtk::IconTheme::default()?;
        let info = theme.lookup_icon(name, size, gtk::IconLookupFlags::FORCE_SYMBOLIC)?;
        let gdk_color = gdk::RGBA::new(
            rq as f64 / 255.0,
            gq as f64 / 255.0,
            bq as f64 / 255.0,
            1.0,
        );
        let (pb, _) = info.load_symbolic(&gdk_color, None, None, None).ok()?;
        if map.len() > 128 {
            map.clear();
        }
        map.insert(key, pb.clone());
        Some(pb)
    });

    if let Some(pb) = pixbuf {
        let _ = cr.save();
        cr.set_source_pixbuf(&pb, x.round(), y.round());
        let _ = cr.paint_with_alpha(rgba[3].clamp(0.0, 1.0));
        let _ = cr.restore();
    }
}

pub fn draw_system_icon_centered(
    cr: &cairo::Context,
    name: &str,
    box_x: f64,
    box_y: f64,
    box_w: f64,
    box_h: f64,
    icon_size: i32,
    rgba: [f64; 4],
) {
    let ix = box_x + (box_w - icon_size as f64) * 0.5;
    let iy = box_y + (box_h - icon_size as f64) * 0.5;
    draw_system_icon(cr, name, ix, iy, icon_size, rgba);
}
