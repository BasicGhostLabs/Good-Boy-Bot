//! Simple bar charts for /stats: messages per day and the busiest hours, as a 900×360 PNG.

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The chart as SVG. `bars` are (label under the bar, value); only every few labels are written when there are many.
pub fn bars_svg(title: &str, subtitle: &str, bars: &[(String, i64)], color: &str) -> String {
    let (w, h, left, right, top, bottom) = (900.0, 360.0, 56.0, 24.0, 70.0, 40.0);
    let max = bars.iter().map(|b| b.1).max().unwrap_or(0).max(1) as f64;
    let n = bars.len().max(1) as f64;
    let slot = (w - left - right) / n;
    let bar_w = (slot * 0.72).max(2.0);
    let every = (bars.len() / 10).max(1);
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" rx="18" fill="#151a26"/>"##
    );
    s.push_str(&format!(r##"<text x="{left}" y="36" font-family="'GB Display 700', sans-serif" font-size="22" fill="#f8fafc">{}</text><text x="{}" y="36" font-family="'GB Figtree 600', sans-serif" font-size="14" fill="#94a3b8" text-anchor="end">{}</text>"##, esc(title), w - right, esc(subtitle)));
    let plot_h = h - top - bottom;
    for k in 0..=4 {
        let y = top + plot_h * (k as f64) / 4.0;
        let v = (max * (4 - k) as f64 / 4.0).round() as i64;
        s.push_str(&format!(r##"<line x1="{left}" x2="{}" y1="{y}" y2="{y}" stroke="#243047" stroke-width="1"/><text x="{}" y="{}" font-family="'GB Figtree 600', sans-serif" font-size="12" fill="#64748b" text-anchor="end">{v}</text>"##, w - right, left - 8.0, y + 4.0));
    }
    for (i, (label, v)) in bars.iter().enumerate() {
        let bh = plot_h * (*v as f64) / max;
        let x = left + slot * i as f64 + (slot - bar_w) / 2.0;
        s.push_str(&format!(
            r##"<rect x="{x:.1}" y="{:.1}" width="{bar_w:.1}" height="{bh:.1}" rx="3" fill="{color}"/>"##,
            top + plot_h - bh
        ));
        if i % every == 0 {
            s.push_str(&format!(r##"<text x="{:.1}" y="{}" font-family="'GB Figtree 600', sans-serif" font-size="12" fill="#94a3b8" text-anchor="middle">{}</text>"##, x + bar_w / 2.0, h - bottom + 20.0, esc(label)));
        }
    }
    s.push_str("</svg>");
    s
}
pub fn bars(title: &str, subtitle: &str, bars: &[(String, i64)], color: &str) -> Option<Vec<u8>> {
    crate::png(&bars_svg(title, subtitle, bars, color))
}
