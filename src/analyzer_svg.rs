use super::analyzer_types::{UiBlock, UiBlockEdge, UiModel, UiRect, UiZone};
use crate::schema::BlockStatus;
use std::collections::BTreeMap;
use std::fmt::Write as _;

const PAD: f64 = 28.0;
const HEADER_H: f64 = 52.0;

#[derive(Clone, Copy)]
struct StatusPal {
    border: &'static str,
    fill: &'static str,
    accent: &'static str,
    badge_bg: &'static str,
}

#[derive(Clone, Copy)]
struct SvgTheme {
    bg: &'static str,
    surface: &'static str,
    header_border: &'static str,
    accent: &'static str,
    green: StatusPal,
    yellow: StatusPal,
    red: StatusPal,
    zone_fill: &'static str,
    zone_stroke: &'static str,
    bus_fill: &'static str,
    bus_stroke: &'static str,
    bus_top_line: &'static str,
    text: &'static str,
    text_muted: &'static str,
    text_subtle: &'static str,
    edge: &'static str,
    edge_muted: &'static str,
    card_border: &'static str,
    port_bg: &'static str,
    port_border: &'static str,
    port_text: &'static str,
    chip_bg: &'static str,
    chip_border: &'static str,
    chip_text: &'static str,
    keep_green_stroke: bool,
}

const fn sp(border: &'static str, fill: &'static str, accent: &'static str, badge_bg: &'static str) -> StatusPal {
    StatusPal { border, fill, accent, badge_bg }
}

fn normalize_theme_key(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "dark" | "obsidian_charcoal" => "dark",
        "nordic_pine" => "nordic_pine",
        "nordic_slate" => "nordic_slate",
        "nordic_blueprint" => "nordic_blueprint",
        "default" | "nordic_paper" => "default",
        "high_contrast" => "high_contrast",
        "colorblind" => "colorblind",
        _ => "dark",
    }
}

fn theme_palette(theme: &str) -> SvgTheme {
    match normalize_theme_key(theme) {
        "nordic_pine" => SvgTheme {
            bg: "#0e1210", surface: "#141a17", header_border: "#29362f", accent: "#e0a458",
            green: sp("#3ea674", "#1c2520", "#86e0b3", "#102a1d"),
            yellow: sp("#e0a458", "#241e14", "#f7d49c", "#2e220d"),
            red: sp("#df6565", "#261818", "#f9a8a8", "#2f1515"),
            zone_fill: "#141a17", zone_stroke: "#29362f", bus_fill: "#17251f", bus_stroke: "#4e7a65", bus_top_line: "#e0a458",
            text: "#f2efe9", text_muted: "#a9b3ab", text_subtle: "#7d8c82",
            edge: "#6c7f74", edge_muted: "#4b5c52", card_border: "#324239",
            port_bg: "#272116", port_border: "#4e7a65", port_text: "#f7d49c",
            chip_bg: "#222e27", chip_border: "#384c41", chip_text: "#d5ddd7", keep_green_stroke: false,
        },
        "nordic_slate" => SvgTheme {
            bg: "#0b0e14", surface: "#11151e", header_border: "#232c3d", accent: "#5ea1ff",
            green: sp("#2f8f6b", "#171d2a", "#6ee7b7", "#0d2920"),
            yellow: sp("#d69e2e", "#211c12", "#fcd34d", "#2b200a"),
            red: sp("#e05263", "#24141a", "#fda4af", "#2e1017"),
            zone_fill: "#11151e", zone_stroke: "#232c3d", bus_fill: "#111c2e", bus_stroke: "#325891", bus_top_line: "#5ea1ff",
            text: "#edf2f7", text_muted: "#9aa7b8", text_subtle: "#738297",
            edge: "#64748b", edge_muted: "#475569", card_border: "#293448",
            port_bg: "#152540", port_border: "#325891", port_text: "#bfdbfe",
            chip_bg: "#1c2436", chip_border: "#33415a", chip_text: "#cbd5e1", keep_green_stroke: false,
        },
        "nordic_blueprint" => SvgTheme {
            bg: "#07101c", surface: "#0b1728", header_border: "#1e3758", accent: "#38bdf8",
            green: sp("#14b8a6", "#12233c", "#5eead4", "#082b2b"),
            yellow: sp("#f59e0b", "#1f1d13", "#fcd34d", "#2e1f06"),
            red: sp("#f43f5e", "#23141f", "#fda4af", "#310d19"),
            zone_fill: "#0b1728", zone_stroke: "#1e3758", bus_fill: "#0c243d", bus_stroke: "#0ea5e9", bus_top_line: "#38bdf8",
            text: "#f0f7ff", text_muted: "#95b2d1", text_subtle: "#6d8fb5",
            edge: "#5882b0", edge_muted: "#35567d", card_border: "#24436b",
            port_bg: "#0e2b4a", port_border: "#0ea5e9", port_text: "#bae6fd",
            chip_bg: "#152b4a", chip_border: "#2a4e7c", chip_text: "#cfe2f7", keep_green_stroke: false,
        },
        "default" => SvgTheme {
            bg: "#f2f0ea", surface: "#faf9f5", header_border: "#d2cec2", accent: "#2558b8",
            green: sp("#1f8a54", "#ffffff", "#145935", "#dcf5e7"),
            yellow: sp("#c47d0e", "#fffdf6", "#854d0e", "#fef3d6"),
            red: sp("#c92a3e", "#fff7f8", "#8f1828", "#fde2e6"),
            zone_fill: "#eceae2", zone_stroke: "#d2cec2", bus_fill: "#e6edf7", bus_stroke: "#6b8ec9", bus_top_line: "#8ba9da",
            text: "#18202c", text_muted: "#546173", text_subtle: "#6e7b8c",
            edge: "#647082", edge_muted: "#98a2b0", card_border: "#d8d4c8",
            port_bg: "#e6edf7", port_border: "#6b8ec9", port_text: "#1c4490",
            chip_bg: "#eceae2", chip_border: "#d2cec2", chip_text: "#334155", keep_green_stroke: false,
        },
        "high_contrast" => SvgTheme {
            bg: "#000000", surface: "#0a0a0a", header_border: "#ffffff", accent: "#38bdf8",
            green: sp("#00e676", "#000000", "#00e676", "#002912"),
            yellow: sp("#ffd600", "#000000", "#ffd600", "#2e2400"),
            red: sp("#ff1744", "#000000", "#ff5252", "#33000a"),
            zone_fill: "#0a0a0a", zone_stroke: "#ffffff", bus_fill: "#001429", bus_stroke: "#38bdf8", bus_top_line: "#7dd3fc",
            text: "#ffffff", text_muted: "#f8fafc", text_subtle: "#e2e8f0",
            edge: "#ffffff", edge_muted: "#cbd5e1", card_border: "#ffffff",
            port_bg: "#001d3d", port_border: "#38bdf8", port_text: "#ffffff",
            chip_bg: "#111827", chip_border: "#ffffff", chip_text: "#ffffff", keep_green_stroke: true,
        },
        "colorblind" => SvgTheme {
            bg: "#f2f0ea", surface: "#faf9f5", header_border: "#cbd5e1", accent: "#1d5fd6",
            green: sp("#0072b2", "#ffffff", "#005a8d", "#dbeafe"),
            yellow: sp("#d97706", "#fffdf5", "#92400e", "#fef3c7"),
            red: sp("#be185d", "#fff5fa", "#9d174d", "#fce7f3"),
            zone_fill: "#f8fafc", zone_stroke: "#cbd5e1", bus_fill: "#edf3fd", bus_stroke: "#6b93e0", bus_top_line: "#93b4f4",
            text: "#152232", text_muted: "#52647a", text_subtle: "#64748b",
            edge: "#64748b", edge_muted: "#94a3b8", card_border: "#cbd5e1",
            port_bg: "#e8f0fe", port_border: "#9bbaf6", port_text: "#1346a8",
            chip_bg: "#eef2f7", chip_border: "#cbd5e1", chip_text: "#334155", keep_green_stroke: true,
        },
        _ => SvgTheme {
            bg: "#111114", surface: "#17171b", header_border: "#2a2a33", accent: "#a78bfa",
            green: sp("#2ea062", "#1f1f26", "#86efac", "#0f291c"),
            yellow: sp("#d99a26", "#231e14", "#fde68a", "#2c2009"),
            red: sp("#e5536b", "#25171c", "#fda4af", "#2f1119"),
            zone_fill: "#17171b", zone_stroke: "#2a2a33", bus_fill: "#1b1829", bus_stroke: "#5b4a99", bus_top_line: "#a78bfa",
            text: "#f4f4f6", text_muted: "#a1a1aa", text_subtle: "#7c7c88",
            edge: "#71717a", edge_muted: "#52525b", card_border: "#32323d",
            port_bg: "#231d38", port_border: "#5b4a99", port_text: "#ddd6fe",
            chip_bg: "#272730", chip_border: "#3f3f4d", chip_text: "#d4d4d8", keep_green_stroke: false,
        },
    }
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars || max_chars < 2 {
        return text.to_string();
    }
    let kept: String = text.chars().take(max_chars - 1).collect();
    format!("{kept}…")
}

fn fmt_f(v: f64) -> String {
    let rounded = (v * 10.0).round() / 10.0;
    let clean = if rounded.abs() < 0.05 { 0.0 } else { rounded };
    if (clean - clean.round()).abs() < 0.01 {
        format!("{}", clean.round() as i64)
    } else {
        format!("{clean:.1}")
    }
}

fn status_pal(theme: &SvgTheme, health: &str) -> StatusPal {
    match health {
        "red" => theme.red,
        "yellow" => theme.yellow,
        _ => theme.green,
    }
}

fn status_symbol(health: &str, status: BlockStatus) -> &'static str {
    if status == BlockStatus::Planned {
        "◇"
    } else {
        match health {
            "red" => "✕",
            "yellow" => "▲",
            _ => "✓",
        }
    }
}

fn compute_bounds(model: &UiModel) -> (f64, f64, f64, f64) {
    let (mut min_x, mut min_y, mut max_x, mut max_y) =
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for r in model.zones.iter().map(|z| z.rect).chain(model.blocks.iter().map(|b| b.rect)) {
        min_x = min_x.min(r.x);
        min_y = min_y.min(r.y);
        max_x = max_x.max(r.x + r.w);
        max_y = max_y.max(r.y + r.h);
    }
    if !min_x.is_finite() {
        return (0.0, 0.0, 720.0, 320.0);
    }
    (min_x, min_y, (max_x - min_x).max(240.0), (max_y - min_y).max(160.0))
}

fn edge_anchors(fb: UiRect, tb: UiRect) -> (f64, f64, f64, f64, bool) {
    let (f_cy, t_cy) = (fb.y + fb.h * 0.5, tb.y + tb.h * 0.5);
    if (f_cy - t_cy).abs() < fb.h.max(tb.h) * 0.9 {
        if fb.x + fb.w <= tb.x {
            return (fb.x + fb.w, f_cy, tb.x, t_cy, true);
        }
        if tb.x + tb.w <= fb.x {
            return (fb.x, f_cy, tb.x + tb.w, t_cy, true);
        }
    }
    if fb.y + fb.h <= tb.y {
        return (fb.x + fb.w * 0.5, fb.y + fb.h, tb.x + tb.w * 0.5, tb.y, false);
    }
    (fb.x + fb.w * 0.5, fb.y, tb.x + tb.w * 0.5, tb.y + tb.h, false)
}

fn arrow_polygon(x1: f64, y1: f64, x2: f64, y2: f64, size: f64) -> String {
    let angle = (y2 - y1).atan2(x2 - x1);
    let spread = std::f64::consts::FRAC_PI_6;
    format!(
        "{},{} {},{} {},{}",
        fmt_f(x2),
        fmt_f(y2),
        fmt_f(x2 - size * (angle - spread).cos()),
        fmt_f(y2 - size * (angle - spread).sin()),
        fmt_f(x2 - size * (angle + spread).cos()),
        fmt_f(y2 - size * (angle + spread).sin())
    )
}

fn write_zone(svg: &mut String, z: &UiZone, ox: f64, oy: f64, pal: &SvgTheme) {
    let (x, y) = (z.rect.x + ox, z.rect.y + oy);
    let fill = if z.is_bus { pal.bus_fill } else { pal.zone_fill };
    let stroke = if z.is_bus { pal.bus_stroke } else { pal.zone_stroke };
    let sw = if z.is_bus { "1.8" } else { "1.3" };
    let _ = writeln!(svg, r#"  <g class="zone" data-zone="{}">"#, xml_escape(&z.id));
    let _ = writeln!(
        svg,
        r#"    <rect x="{}" y="{}" width="{}" height="{}" rx="11" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>"#,
        fmt_f(x), fmt_f(y), fmt_f(z.rect.w), fmt_f(z.rect.h)
    );
    if z.is_bus {
        let _ = writeln!(
            svg,
            r#"    <line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="1.5"/>"#,
            fmt_f(x + 10.0), fmt_f(y + 4.0), fmt_f(x + z.rect.w - 10.0), fmt_f(y + 4.0), pal.bus_top_line
        );
    }
    let lower = z.name.to_lowercase();
    let raw_label = if z.is_bus && !lower.contains("grundplatta") && !lower.contains("foundation") {
        format!("{} · Grundplatta", z.name)
    } else {
        z.name.clone()
    };
    let max_chars = ((z.rect.w - 110.0).max(80.0) / 7.2) as usize;
    let label = xml_escape(&truncate_chars(&raw_label, max_chars));
    let _ = writeln!(
        svg,
        r#"    <text x="{}" y="{}" fill="{}" font-size="13" font-weight="700">{label}</text>"#,
        fmt_f(x + 16.0), fmt_f(y + 26.0), pal.text
    );
    let _ = writeln!(
        svg,
        r#"    <text x="{}" y="{}" fill="{}" font-size="11" font-weight="600" text-anchor="end">L{} · {} k</text>"#,
        fmt_f(x + z.rect.w - 12.0), fmt_f(y + 25.0), pal.text_subtle, z.layer, z.block_count
    );
    svg.push_str("  </g>\n");
}

fn write_edge(svg: &mut String, edge: &UiBlockEdge, fb: &UiBlock, tb: &UiBlock, ox: f64, oy: f64, pal: &SvgTheme) {
    let f_rect = UiRect { x: fb.rect.x + ox, y: fb.rect.y + oy, w: fb.rect.w, h: fb.rect.h };
    let t_rect = UiRect { x: tb.rect.x + ox, y: tb.rect.y + oy, w: tb.rect.w, h: tb.rect.h };
    let (x1, y1, x2, y2, horizontal) = edge_anchors(f_rect, t_rect);
    let color = if edge.has_violation { pal.red.border } else if edge.redundant { pal.edge_muted } else { pal.edge };
    let sw = if edge.has_violation { "2.2" } else { "1.3" };
    let dash = if edge.has_violation { r#" stroke-dasharray="8 3""# } else if edge.redundant { r#" stroke-dasharray="4 4""# } else { "" };
    let (d, arrow_pts) = if horizontal {
        let mx = (x1 + x2) * 0.5;
        let path = format!("M {} {} C {} {} {} {} {} {}", fmt_f(x1), fmt_f(y1), fmt_f(mx), fmt_f(y1), fmt_f(mx), fmt_f(y2), fmt_f(x2), fmt_f(y2));
        (path, arrow_polygon(mx, y2, x2, y2, 7.0))
    } else {
        let my = (y1 + y2) * 0.5;
        let path = format!("M {} {} C {} {} {} {} {} {}", fmt_f(x1), fmt_f(y1), fmt_f(x1), fmt_f(my), fmt_f(x2), fmt_f(my), fmt_f(x2), fmt_f(y2));
        (path, arrow_polygon(x2, my, x2, y2, 7.0))
    };
    let edge_id = xml_escape(&format!("{}->{}", edge.from, edge.to));
    let _ = writeln!(svg, r#"  <g class="edge" data-edge="{edge_id}" opacity="0.82">"#);
    let _ = writeln!(svg, r#"    <path d="{d}" fill="none" stroke="{color}" stroke-width="{sw}"{dash}/>"#);
    let _ = writeln!(svg, r#"    <polygon points="{arrow_pts}" fill="{color}"/>"#);
    if edge.has_violation {
        let (mx, my) = ((x1 + x2) * 0.5, (y1 + y2) * 0.5);
        let _ = writeln!(svg, r#"    <circle cx="{}" cy="{}" r="7" fill="{}" stroke="{}" stroke-width="1.2"/>"#, fmt_f(mx), fmt_f(my), pal.red.badge_bg, pal.red.border);
        let _ = writeln!(svg, r#"    <text x="{}" y="{}" fill="{}" font-size="8.5" font-weight="800" text-anchor="middle">✕</text>"#, fmt_f(mx), fmt_f(my + 3.0), pal.red.accent);
    }
    svg.push_str("  </g>\n");
}

fn write_block(svg: &mut String, b: &UiBlock, max_file_lines: usize, ox: f64, oy: f64, pal: &SvgTheme) {
    let (x, y) = (b.rect.x + ox, b.rect.y + oy);
    let st = status_pal(pal, &b.health);
    let is_calm_green = b.health == "green" && !pal.keep_green_stroke;
    let stroke = if is_calm_green { pal.card_border } else { st.border };
    let sw = if b.health == "red" { "2" } else if b.health == "yellow" { "1.8" } else { "1.3" };
    let dash = if b.status == BlockStatus::Planned { r#" stroke-dasharray="5 3""# } else { "" };
    let sym = status_symbol(&b.health, b.status);
    let _ = writeln!(svg, r#"  <g class="block" data-block="{}">"#, xml_escape(&b.id));
    let _ = writeln!(
        svg,
        r#"    <rect x="{}" y="{}" width="{}" height="{}" rx="8" fill="{}" stroke="{stroke}" stroke-width="{sw}"{dash}/>"#,
        fmt_f(x), fmt_f(y), fmt_f(b.rect.w), fmt_f(b.rect.h), st.fill
    );
    let _ = writeln!(svg, r#"    <rect x="{}" y="{}" width="5" height="{}" rx="2.5" fill="{stroke}"/>"#, fmt_f(x), fmt_f(y), fmt_f(b.rect.h));

    let title = xml_escape(&truncate_chars(&b.id, if b.port_code.is_some() { 14 } else { 19 }));
    let _ = writeln!(svg, r#"    <text x="{}" y="{}" fill="{}" font-size="13" font-weight="700">{title}</text>"#, fmt_f(x + 12.0), fmt_f(y + 22.0), pal.text);

    if let Some(code) = &b.port_code {
        let p_fill = if b.health == "green" { pal.port_bg } else { st.badge_bg };
        let p_stroke = if b.health == "green" { pal.port_border } else { st.border };
        let p_text = if b.health == "green" { pal.port_text } else { st.accent };
        let badge = xml_escape(&format!("{sym} [{code}]"));
        let _ = writeln!(svg, r#"    <rect x="{}" y="{}" width="52" height="18" rx="5" fill="{p_fill}" stroke="{p_stroke}" stroke-width="1"/>"#, fmt_f(x + b.rect.w - 60.0), fmt_f(y + 8.0));
        let _ = writeln!(svg, r#"    <text x="{}" y="{}" fill="{p_text}" font-family="Cascadia Code, Consolas, monospace" font-size="9.5" font-weight="700" text-anchor="middle">{badge}</text>"#, fmt_f(x + b.rect.w - 34.0), fmt_f(y + 20.5));
    } else {
        let _ = writeln!(svg, r#"    <circle cx="{}" cy="{}" r="8" fill="{}"/>"#, fmt_f(x + b.rect.w - 16.0), fmt_f(y + 17.0), st.border);
        let _ = writeln!(svg, r##"    <text x="{}" y="{}" fill="#ffffff" font-size="9" font-weight="800" text-anchor="middle">{sym}</text>"##, fmt_f(x + b.rect.w - 16.0), fmt_f(y + 20.5));
    }

    let over = b.max_file_lines > max_file_lines;
    let warn = !over && b.max_file_lines * 10 >= max_file_lines * 9;
    let info_color = if over { pal.red.accent } else if warn { pal.yellow.accent } else { pal.text_muted };
    let facade_suffix = if b.facade.is_some() { " · 🔒" } else { "" };
    let info = xml_escape(&format!("{} f · {}/{}{facade_suffix}", b.file_count, b.max_file_lines, max_file_lines));
    let _ = writeln!(svg, r#"    <text x="{}" y="{}" fill="{info_color}" font-size="11" font-weight="600">{info}</text>"#, fmt_f(x + 12.0), fmt_f(y + 44.0));

    let (mut px, py) = (x + 12.0, y + 56.0);
    for code in b.bus_ports.iter().take(3) {
        let esc_code = xml_escape(code);
        let _ = writeln!(svg, r#"    <rect x="{}" y="{}" width="26" height="17" rx="4" fill="{}" stroke="{}" stroke-width="1"/>"#, fmt_f(px), fmt_f(py), pal.chip_bg, pal.chip_border);
        let _ = writeln!(svg, r#"    <text x="{}" y="{}" fill="{}" font-family="Cascadia Code, Consolas, monospace" font-size="9.5" font-weight="700" text-anchor="middle">{esc_code}</text>"#, fmt_f(px + 13.0), fmt_f(py + 12.0), pal.chip_text);
        px += 30.0;
    }
    if !b.findings.is_empty() {
        let _ = writeln!(svg, r#"    <text x="{}" y="{}" fill="{}" font-size="10.5" font-weight="700" text-anchor="end">{sym} {}</text>"#, fmt_f(x + b.rect.w - 10.0), fmt_f(py + 12.0), st.accent, b.findings.len());
    }
    svg.push_str("  </g>\n");
}

pub fn render_ui_model_svg(model: &UiModel, theme: &str, hide_detours: bool) -> String {
    let pal = theme_palette(theme);
    let (min_x, min_y, content_w, content_h) = compute_bounds(model);
    let width = (content_w + PAD * 2.0).max(520.0).ceil() as u32;
    let height = (HEADER_H + content_h + PAD * 2.0).max(260.0).ceil() as u32;
    let (ox, oy) = (PAD - min_x, HEADER_H + PAD - min_y);

    let mut svg = String::with_capacity(4096);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" font-family="Segoe UI, system-ui, -apple-system, sans-serif">"#
    );
    let _ = writeln!(svg, r#"  <rect x="0" y="0" width="{width}" height="{height}" fill="{}"/>"#, pal.bg);
    let _ = writeln!(svg, r#"  <rect x="0" y="0" width="{width}" height="{}" fill="{}"/>"#, fmt_f(HEADER_H), pal.surface);
    let _ = writeln!(svg, r#"  <line x1="0" y1="{}" x2="{width}" y2="{}" stroke="{}" stroke-width="1"/>"#, fmt_f(HEADER_H), fmt_f(HEADER_H), pal.header_border);

    let title = xml_escape(&format!("NordArch · {}", model.project));
    let summary = xml_escape(&format!(
        "{} filer · {} klossar · {} röda · {} gula",
        model.file_count, model.block_count, model.red_count, model.yellow_count
    ));
    let summary_color = if model.red_count > 0 { pal.red.accent } else if model.yellow_count > 0 { pal.yellow.accent } else { pal.accent };
    let _ = writeln!(svg, r#"  <text x="20" y="32" fill="{}" font-size="15" font-weight="700">{title}</text>"#, pal.text);
    let _ = writeln!(svg, r#"  <text x="{}" y="31" fill="{summary_color}" font-size="12" font-weight="600" text-anchor="end">{summary}</text>"#, width.saturating_sub(20));

    for z in &model.zones {
        write_zone(&mut svg, z, ox, oy, &pal);
    }
    let blocks_by_id: BTreeMap<&str, &UiBlock> = model.blocks.iter().map(|b| (b.id.as_str(), b)).collect();
    for e in &model.block_edges {
        if (hide_detours && e.redundant && !e.has_violation) || (e.is_bus_edge && !e.has_violation) {
            continue;
        }
        if let (Some(fb), Some(tb)) = (blocks_by_id.get(e.from.as_str()), blocks_by_id.get(e.to.as_str())) {
            write_edge(&mut svg, e, fb, tb, ox, oy, &pal);
        }
    }
    for b in &model.blocks {
        write_block(&mut svg, b, model.max_file_lines, ox, oy, &pal);
    }
    svg.push_str("</svg>");
    svg
}
