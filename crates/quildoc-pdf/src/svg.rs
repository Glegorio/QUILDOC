//! Pure-Rust vector SVG parser and PDF vector primitive emitter.
//!
//! Renders simple SVG graphics (logos, icons, diagrams) as crisp vector paths
//! in PDF content streams using `<rect>`, `<circle>`, `<ellipse>`, `<line>`,
//! `<polygon>`, `<polyline>`, and `<path>`.

use pdf_writer::Content;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use quildoc_ir::Color;

use crate::error::PdfError;

const MAX_SVG_ELEMENTS: usize = 10_000;
const MAX_SVG_BYTES: usize = 4 * 1024 * 1024;
/// Standard cubic Bézier approximation factor for a quarter-circle (`4/3 * (sqrt(2) - 1)`).
const KAPPA: f32 = 0.552_284_8;

/// Renders an SVG document into `content` as PDF vector drawing commands fitted
/// into the rectangle `(x, pdf_y, width, height)` in PDF bottom-up coordinates.
#[allow(clippy::too_many_lines)]
pub(crate) fn render_svg_to_pdf(
    svg_bytes: &[u8],
    x: f32,
    pdf_y: f32,
    width: f32,
    height: f32,
    content: &mut Content,
) -> Result<(), PdfError> {
    if svg_bytes.len() > MAX_SVG_BYTES {
        return Err(PdfError::InvalidImage {
            reason: format!("SVG exceeds maximum size of {MAX_SVG_BYTES} bytes"),
        });
    }

    let mut reader = Reader::from_reader(svg_bytes);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();

    let mut vb_x = 0.0_f32;
    let mut vb_y = 0.0_f32;
    let mut vb_w = width.max(1.0);
    let mut vb_h = height.max(1.0);
    let mut found_svg = false;
    let mut elements = 0usize;

    let mut shapes: Vec<SvgShape> = Vec::new();

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                elements += 1;
                if elements > MAX_SVG_ELEMENTS {
                    return Err(PdfError::InvalidImage {
                        reason: "SVG exceeds maximum element count".to_owned(),
                    });
                }
                let qname = e.name();
                let tag = local_name(qname.as_ref());
                match tag {
                    b"svg" if !found_svg => {
                        found_svg = true;
                        if let Some((vx, vy, vw, vh)) = parse_view_box(&e) {
                            vb_x = vx;
                            vb_y = vy;
                            vb_w = vw;
                            vb_h = vh;
                        } else {
                            if let Some(w) = attr_f32(&e, b"width")
                                && w > 0.0
                            {
                                vb_w = w;
                            }
                            if let Some(h) = attr_f32(&e, b"height")
                                && h > 0.0
                            {
                                vb_h = h;
                            }
                        }
                    }
                    b"rect" => {
                        let rx = attr_f32(&e, b"x").unwrap_or(0.0);
                        let ry = attr_f32(&e, b"y").unwrap_or(0.0);
                        let rw = attr_f32(&e, b"width").unwrap_or(0.0);
                        let rh = attr_f32(&e, b"height").unwrap_or(0.0);
                        if rw > 0.0 && rh > 0.0 {
                            shapes.push(SvgShape {
                                style: parse_style(&e),
                                geom: SvgGeom::Rect {
                                    x: rx,
                                    y: ry,
                                    w: rw,
                                    h: rh,
                                },
                            });
                        }
                    }
                    b"circle" => {
                        let cx = attr_f32(&e, b"cx").unwrap_or(0.0);
                        let cy = attr_f32(&e, b"cy").unwrap_or(0.0);
                        let r = attr_f32(&e, b"r").unwrap_or(0.0);
                        if r > 0.0 {
                            shapes.push(SvgShape {
                                style: parse_style(&e),
                                geom: SvgGeom::Ellipse {
                                    cx,
                                    cy,
                                    rx: r,
                                    ry: r,
                                },
                            });
                        }
                    }
                    b"ellipse" => {
                        let cx = attr_f32(&e, b"cx").unwrap_or(0.0);
                        let cy = attr_f32(&e, b"cy").unwrap_or(0.0);
                        let rx = attr_f32(&e, b"rx").unwrap_or(0.0);
                        let ry = attr_f32(&e, b"ry").unwrap_or(0.0);
                        if rx > 0.0 && ry > 0.0 {
                            shapes.push(SvgShape {
                                style: parse_style(&e),
                                geom: SvgGeom::Ellipse { cx, cy, rx, ry },
                            });
                        }
                    }
                    b"line" => {
                        let x1 = attr_f32(&e, b"x1").unwrap_or(0.0);
                        let y1 = attr_f32(&e, b"y1").unwrap_or(0.0);
                        let x2 = attr_f32(&e, b"x2").unwrap_or(0.0);
                        let y2 = attr_f32(&e, b"y2").unwrap_or(0.0);
                        let mut style = parse_style(&e);
                        style.fill = None;
                        shapes.push(SvgShape {
                            style,
                            geom: SvgGeom::Line { x1, y1, x2, y2 },
                        });
                    }
                    b"polygon" | b"polyline" => {
                        if let Some(pts_str) = attr_str(&e, b"points") {
                            let pts = parse_points(&pts_str);
                            if pts.len() >= 2 {
                                shapes.push(SvgShape {
                                    style: parse_style(&e),
                                    geom: SvgGeom::Poly {
                                        points: pts,
                                        closed: tag == b"polygon",
                                    },
                                });
                            }
                        }
                    }
                    b"path" => {
                        if let Some(d) = attr_str(&e, b"d") {
                            let cmds = parse_path_data(&d);
                            if !cmds.is_empty() {
                                shapes.push(SvgShape {
                                    style: parse_style(&e),
                                    geom: SvgGeom::Path(cmds),
                                });
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(PdfError::InvalidImage {
                    reason: format!("SVG XML parse error: {err}"),
                });
            }
            _ => {}
        }
    }

    if !found_svg {
        return Err(PdfError::InvalidImage {
            reason: "missing <svg> root element".to_owned(),
        });
    }

    let sx = width / vb_w.max(0.001);
    let sy = height / vb_h.max(0.001);

    content.save_state();
    // Clip to target image box.
    content.rect(x, pdf_y, width, height);
    content.clip_nonzero();
    content.end_path();

    // Transform SVG top-down coordinates (vb_x..vb_x+vb_w, vb_y..vb_y+vb_h)
    // into PDF bottom-up coordinates (x..x+width, pdf_y..pdf_y+height).
    let tx = x - vb_x * sx;
    let ty = pdf_y + height + vb_y * sy;
    content.transform([sx, 0.0, 0.0, -sy, tx, ty]);

    for shape in &shapes {
        emit_shape(shape, content);
    }

    content.restore_state();
    Ok(())
}

struct SvgStyle {
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
}

enum SvgGeom {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Ellipse {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Poly {
        points: Vec<(f32, f32)>,
        closed: bool,
    },
    Path(Vec<PathCmd>),
}

enum PathCmd {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

struct SvgShape {
    style: SvgStyle,
    geom: SvgGeom,
}

fn emit_shape(shape: &SvgShape, content: &mut Content) {
    let has_fill = shape.style.fill.is_some();
    let has_stroke = shape.style.stroke.is_some() && shape.style.stroke_width > 0.0;
    if !has_fill && !has_stroke {
        return;
    }

    content.save_state();
    if let Some(fill) = shape.style.fill {
        content.set_fill_rgb(
            f32::from(fill.r) / 255.0,
            f32::from(fill.g) / 255.0,
            f32::from(fill.b) / 255.0,
        );
    }
    if let Some(stroke) = shape.style.stroke {
        content.set_stroke_rgb(
            f32::from(stroke.r) / 255.0,
            f32::from(stroke.g) / 255.0,
            f32::from(stroke.b) / 255.0,
        );
        content.set_line_width(shape.style.stroke_width);
    }

    match &shape.geom {
        SvgGeom::Rect { x, y, w, h } => {
            content.rect(*x, *y, *w, *h);
        }
        SvgGeom::Ellipse { cx, cy, rx, ry } => {
            let kx = rx * KAPPA;
            let ky = ry * KAPPA;
            content.move_to(cx + rx, *cy);
            content.cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, *cx, cy + ry);
            content.cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, *cy);
            content.cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, *cx, cy - ry);
            content.cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, *cy);
            content.close_path();
        }
        SvgGeom::Line { x1, y1, x2, y2 } => {
            content.move_to(*x1, *y1);
            content.line_to(*x2, *y2);
        }
        SvgGeom::Poly { points, closed } => {
            content.move_to(points[0].0, points[0].1);
            for &(px, py) in &points[1..] {
                content.line_to(px, py);
            }
            if *closed {
                content.close_path();
            }
        }
        SvgGeom::Path(cmds) => {
            for cmd in cmds {
                match *cmd {
                    PathCmd::MoveTo(x, y) => {
                        content.move_to(x, y);
                    }
                    PathCmd::LineTo(x, y) => {
                        content.line_to(x, y);
                    }
                    PathCmd::CubicTo(x1, y1, x2, y2, x3, y3) => {
                        content.cubic_to(x1, y1, x2, y2, x3, y3);
                    }
                    PathCmd::Close => {
                        content.close_path();
                    }
                }
            }
        }
    }

    match (has_fill, has_stroke) {
        (true, true) => {
            content.fill_nonzero_and_stroke();
        }
        (true, false) => {
            content.fill_nonzero();
        }
        (false, true) => {
            content.stroke();
        }
        (false, false) => {
            content.end_path();
        }
    }
    content.restore_state();
}

fn local_name(raw: &[u8]) -> &[u8] {
    raw.rsplit(|&b| b == b':').next().unwrap_or(raw)
}

fn attr_str(e: &BytesStart<'_>, name: &[u8]) -> Option<String> {
    for attr in e.attributes().flatten() {
        if local_name(attr.key.as_ref()) == name {
            return String::from_utf8(attr.value.into_owned()).ok();
        }
    }
    None
}

fn attr_f32(e: &BytesStart<'_>, name: &[u8]) -> Option<f32> {
    let raw = attr_str(e, name)?;
    raw.trim()
        .trim_end_matches("px")
        .trim_end_matches("pt")
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

fn parse_view_box(e: &BytesStart<'_>) -> Option<(f32, f32, f32, f32)> {
    let vb = attr_str(e, b"viewBox")?;
    let nums: Vec<f32> = vb
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
        Some((nums[0], nums[1], nums[2], nums[3]))
    } else {
        None
    }
}

fn parse_style(e: &BytesStart<'_>) -> SvgStyle {
    // SVG default fill is black unless explicitly set to "none".
    let fill = match attr_str(e, b"fill") {
        Some(val) => parse_svg_color(&val),
        None => Some(Color::BLACK),
    };
    let stroke = attr_str(e, b"stroke").and_then(|v| parse_svg_color(&v));
    let stroke_width = attr_f32(e, b"stroke-width").unwrap_or(1.0);
    SvgStyle {
        fill,
        stroke,
        stroke_width,
    }
}

fn parse_svg_color(raw: &str) -> Option<Color> {
    let s = raw.trim();
    if s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("transparent") {
        return None;
    }
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 3 {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            return Some(Color::rgb(r, g, b));
        }
        return Color::from_hex(s);
    }
    if let Some(inner) = s.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')) {
        let parts: Vec<u8> = inner
            .split(',')
            .filter_map(|p| p.trim().parse::<u8>().ok())
            .collect();
        if parts.len() == 3 {
            return Some(Color::rgb(parts[0], parts[1], parts[2]));
        }
    }
    match s.to_ascii_lowercase().as_str() {
        "black" => Some(Color::BLACK),
        "white" => Some(Color::WHITE),
        "red" => Some(Color::rgb(255, 0, 0)),
        "green" => Some(Color::rgb(0, 128, 0)),
        "blue" => Some(Color::rgb(0, 0, 255)),
        "gray" | "grey" => Some(Color::rgb(128, 128, 128)),
        "yellow" => Some(Color::rgb(255, 255, 0)),
        "orange" => Some(Color::rgb(255, 165, 0)),
        "purple" => Some(Color::rgb(128, 0, 128)),
        _ => None,
    }
}

fn parse_points(raw: &str) -> Vec<(f32, f32)> {
    let nums: Vec<f32> = raw
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
        .collect();
    nums.chunks_exact(2).map(|c| (c[0], c[1])).collect()
}

#[allow(clippy::too_many_lines)]
fn parse_path_data(d: &str) -> Vec<PathCmd> {
    let mut cmds = Vec::new();
    let tokens = tokenize_path(d);
    let mut i = 0usize;
    let mut cur_x = 0.0_f32;
    let mut cur_y = 0.0_f32;
    let mut start_x = 0.0_f32;
    let mut start_y = 0.0_f32;
    let mut active_cmd = 'M';

    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.len() == 1 && tok.as_bytes()[0].is_ascii_alphabetic() {
            active_cmd = tok.as_bytes()[0] as char;
            i += 1;
            if matches!(active_cmd, 'Z' | 'z') {
                cmds.push(PathCmd::Close);
                cur_x = start_x;
                cur_y = start_y;
            }
            continue;
        }
        match active_cmd {
            'M' | 'm' => {
                if let (Some(x), Some(y)) = (next_f32(&tokens, &mut i), next_f32(&tokens, &mut i)) {
                    let (nx, ny) = if active_cmd == 'm' {
                        (cur_x + x, cur_y + y)
                    } else {
                        (x, y)
                    };
                    cmds.push(PathCmd::MoveTo(nx, ny));
                    cur_x = nx;
                    cur_y = ny;
                    start_x = nx;
                    start_y = ny;
                    active_cmd = if active_cmd == 'm' { 'l' } else { 'L' };
                } else {
                    break;
                }
            }
            'L' | 'l' => {
                if let (Some(x), Some(y)) = (next_f32(&tokens, &mut i), next_f32(&tokens, &mut i)) {
                    let (nx, ny) = if active_cmd == 'l' {
                        (cur_x + x, cur_y + y)
                    } else {
                        (x, y)
                    };
                    cmds.push(PathCmd::LineTo(nx, ny));
                    cur_x = nx;
                    cur_y = ny;
                } else {
                    break;
                }
            }
            'H' | 'h' => {
                if let Some(x) = next_f32(&tokens, &mut i) {
                    let nx = if active_cmd == 'h' { cur_x + x } else { x };
                    cmds.push(PathCmd::LineTo(nx, cur_y));
                    cur_x = nx;
                } else {
                    break;
                }
            }
            'V' | 'v' => {
                if let Some(y) = next_f32(&tokens, &mut i) {
                    let ny = if active_cmd == 'v' { cur_y + y } else { y };
                    cmds.push(PathCmd::LineTo(cur_x, ny));
                    cur_y = ny;
                } else {
                    break;
                }
            }
            'C' | 'c' => {
                if let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x3), Some(y3)) = (
                    next_f32(&tokens, &mut i),
                    next_f32(&tokens, &mut i),
                    next_f32(&tokens, &mut i),
                    next_f32(&tokens, &mut i),
                    next_f32(&tokens, &mut i),
                    next_f32(&tokens, &mut i),
                ) {
                    let (ax1, ay1, ax2, ay2, ax3, ay3) = if active_cmd == 'c' {
                        (
                            cur_x + x1,
                            cur_y + y1,
                            cur_x + x2,
                            cur_y + y2,
                            cur_x + x3,
                            cur_y + y3,
                        )
                    } else {
                        (x1, y1, x2, y2, x3, y3)
                    };
                    cmds.push(PathCmd::CubicTo(ax1, ay1, ax2, ay2, ax3, ay3));
                    cur_x = ax3;
                    cur_y = ay3;
                } else {
                    break;
                }
            }
            'Q' | 'q' => {
                if let (Some(qx), Some(qy), Some(x), Some(y)) = (
                    next_f32(&tokens, &mut i),
                    next_f32(&tokens, &mut i),
                    next_f32(&tokens, &mut i),
                    next_f32(&tokens, &mut i),
                ) {
                    let (aqx, aqy, ax, ay) = if active_cmd == 'q' {
                        (cur_x + qx, cur_y + qy, cur_x + x, cur_y + y)
                    } else {
                        (qx, qy, x, y)
                    };
                    // Elevate quadratic Bézier to exact cubic Bézier.
                    let c1x = cur_x + (2.0 / 3.0) * (aqx - cur_x);
                    let c1y = cur_y + (2.0 / 3.0) * (aqy - cur_y);
                    let c2x = ax + (2.0 / 3.0) * (aqx - ax);
                    let c2y = ay + (2.0 / 3.0) * (aqy - ay);
                    cmds.push(PathCmd::CubicTo(c1x, c1y, c2x, c2y, ax, ay));
                    cur_x = ax;
                    cur_y = ay;
                } else {
                    break;
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    cmds
}

fn next_f32(tokens: &[String], idx: &mut usize) -> Option<f32> {
    let s = tokens.get(*idx)?;
    let v = s.parse::<f32>().ok().filter(|v| v.is_finite())?;
    *idx += 1;
    Some(v)
}

fn tokenize_path(d: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() {
            out.push((b as char).to_string());
            i += 1;
            continue;
        }
        let start = i;
        if b == b'-' || b == b'+' {
            i += 1;
        }
        let mut seen_dot = false;
        while i < bytes.len() {
            let c = bytes[i];
            if c.is_ascii_digit() {
                i += 1;
            } else if c == b'.' && !seen_dot {
                seen_dot = true;
                i += 1;
            } else {
                break;
            }
        }
        if i > start {
            out.push(d[start..i].to_owned());
        } else {
            i += 1;
        }
    }
    out
}
