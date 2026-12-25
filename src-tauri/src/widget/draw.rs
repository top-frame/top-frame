//! AppKit drawing for the menu bar widgets (macOS only). The layout types and the tray image
//! struct live in `widget.rs`; this file turns them into pixels.

use super::*;
use objc2::{rc::Retained, runtime::AnyObject, AnyThread};
use objc2_app_kit::{
    NSBezierPath, NSBitmapImageRep, NSColor, NSCompositingOperation, NSDeviceRGBColorSpace, NSFont, NSFontAttributeName,
    NSFontWeightMedium, NSFontWeightSemibold, NSForegroundColorAttributeName, NSGraphicsContext, NSImage, NSKernAttributeName,
    NSLineCapStyle, NSLineJoinStyle, NSStringDrawing,
};
use objc2_foundation::{NSDictionary, NSNumber, NSPoint, NSRect, NSSize, NSString};

/// Pixels per point.
const S: f64 = 2.0;
/// 18 pt at 2x: the height macOS draws status item images at.
pub const H: u32 = 36;
const GAP: f64 = 5.0 * S;
const CHART_W: f64 = 18.0 * S;

// ------------------------------------------------------------------ fonts and text

/// A font with its text attributes, built once: AppKit attribute dictionaries are costly to make
/// and every measured or drawn string used to build its own.
struct Style {
    attrs: Retained<NSDictionary<NSString, AnyObject>>,
    kern: f64,
    cap: f64,
    descender: f64,
    widths: std::cell::RefCell<std::collections::HashMap<String, f64>>,
}

impl Style {
    fn new(font: Retained<NSFont>, kern: f64) -> Self {
        let black = NSColor::blackColor();
        let num = NSNumber::new_f64(kern);
        let cap = font.capHeight();
        let descender = font.descender();
        // SAFETY: the keys are AppKit's attribute-name constants and the values are the matching types.
        let attrs = unsafe {
            NSDictionary::from_slices(
                &[NSFontAttributeName, NSForegroundColorAttributeName, NSKernAttributeName],
                &[font.as_ref(), (*black).as_ref(), (*num).as_ref()],
            )
        };
        Self { attrs, kern, cap, descender, widths: std::cell::RefCell::new(std::collections::HashMap::with_capacity(64)) }
    }

    fn cap(&self) -> f64 {
        self.cap
    }

    fn width(&self, s: &str) -> f64 {
        if let Some(&w) = self.widths.borrow().get(s) {
            return w;
        }
        // SAFETY: plain measurement call.
        let w = unsafe { NSString::from_str(s).sizeWithAttributes(Some(&self.attrs)).width + self.kern };
        let mut cache = self.widths.borrow_mut();
        if cache.len() >= 256 {
            cache.clear();
        }
        cache.insert(s.to_owned(), w);
        w
    }

    /// Draws `s` with its baseline at `baseline` (pixels from the bottom) and left edge at `x`.
    fn draw(&self, s: &str, x: f64, baseline: f64) {
        // `drawAtPoint` puts the bottom of the line box (descender included) at the point.
        let origin = NSPoint::new(x, baseline + self.descender);
        // SAFETY: drawing into the current bitmap context set up by `render`.
        unsafe { NSString::from_str(s).drawAtPoint_withAttributes(origin, Some(&self.attrs)) };
    }
}

struct Fonts {
    label: Style,
    value: Style,
    single: Style,
    row: Style,
}

const LABEL_KERN: f64 = 0.55 * S;

fn fonts() -> Fonts {
    // SAFETY: reading AppKit's global weight constants.
    let (semibold, medium) = unsafe { (NSFontWeightSemibold, NSFontWeightMedium) };
    Fonts {
        label: Style::new(NSFont::systemFontOfSize_weight(6.6 * S, semibold), LABEL_KERN),
        value: Style::new(NSFont::monospacedDigitSystemFontOfSize_weight(10.6 * S, semibold), 0.0),
        single: Style::new(NSFont::monospacedDigitSystemFontOfSize_weight(11.2 * S, semibold), 0.0),
        row: Style::new(NSFont::monospacedDigitSystemFontOfSize_weight(8.7 * S, medium), 0.0),
    }
}

thread_local! {
    // Widgets are drawn on the main thread only (AppKit); tests draw on their own threads.
    static FONTS: Fonts = fonts();
}

// ------------------------------------------------------------------ shapes

fn ink(alpha: f64) -> Retained<NSColor> {
    NSColor::colorWithWhite_alpha(0.0, alpha)
}

/// A box with squircle corners, the shape the dashboard and the website use (`--sq` in ui/style.css):
/// a quarter of |x|^4 + |y|^4 = 1 per corner, 1.8 times as long as a round one that looks as round.
fn rrect(x: f64, y: f64, w: f64, h: f64, r: f64) -> Retained<NSBezierPath> {
    let r = (r * 1.8).min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * 0.09; // how far the curve's handles stay off the corner
    let (x1, y1) = (x + w, y + h);
    let pt = NSPoint::new;
    let p = NSBezierPath::bezierPath();
    p.moveToPoint(pt(x + r, y));
    p.lineToPoint(pt(x1 - r, y));
    p.curveToPoint_controlPoint1_controlPoint2(pt(x1, y + r), pt(x1 - k, y), pt(x1, y + k));
    p.lineToPoint(pt(x1, y1 - r));
    p.curveToPoint_controlPoint1_controlPoint2(pt(x1 - r, y1), pt(x1, y1 - k), pt(x1 - k, y1));
    p.lineToPoint(pt(x + r, y1));
    p.curveToPoint_controlPoint1_controlPoint2(pt(x, y1 - r), pt(x + k, y1), pt(x, y1 - k));
    p.lineToPoint(pt(x, y + r));
    p.curveToPoint_controlPoint1_controlPoint2(pt(x + r, y), pt(x, y + k), pt(x + k, y));
    p.closePath();
    p
}

fn fill_rrect(x: f64, y: f64, w: f64, h: f64, r: f64, alpha: f64) {
    ink(alpha).setFill();
    rrect(x, y, w, h, r.min(w / 2.0).min(h / 2.0)).fill();
}

fn disc(cx: f64, cy: f64, r: f64, alpha: f64) {
    ink(alpha).setFill();
    NSBezierPath::bezierPathWithOvalInRect(NSRect::new(NSPoint::new(cx - r, cy - r), NSSize::new(2.0 * r, 2.0 * r))).fill();
}

fn stroke(path: &NSBezierPath, width: f64, alpha: f64) {
    ink(alpha).setStroke();
    path.setLineWidth(width);
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    path.stroke();
}

fn polyline(points: &[(f64, f64)]) -> Retained<NSBezierPath> {
    let p = NSBezierPath::bezierPath();
    for (i, (x, y)) in points.iter().enumerate() {
        let pt = NSPoint::new(*x, *y);
        if i == 0 {
            p.moveToPoint(pt);
        } else {
            p.lineToPoint(pt);
        }
    }
    p
}

/// Scale a 0..=1 value into the chart's height; empty history draws a flat line.
fn level(v: f32, max: f32) -> f64 {
    let max = if max.is_finite() && max > 0.0 { max } else { 1.0 };
    let v = if v.is_finite() { v } else { 0.0 };
    (v / max).clamp(0.0, 1.0) as f64
}

fn newest(vals: &[f32], n: usize) -> &[f32] {
    &vals[vals.len().saturating_sub(n)..]
}

// ------------------------------------------------------------------ parts

fn part_width(p: &Part, f: &Fonts) -> f64 {
    match p {
        Part::Mini { label, value, reserve } => f.label.width(label).max(f.value.width(value)).max(f.value.width(reserve)).ceil(),
        Part::Value { text, reserve } => f.single.width(text).max(f.single.width(reserve)).ceil(),
        Part::Rows { up, down } => {
            let arrow = f.row.width("↓");
            (arrow + 2.0 * S + f.row.width(up).max(f.row.width(down)).max(f.row.width("999M"))).ceil()
        }
        // Three points per column, as the default twelve columns always were (36 points = CHART_W).
        Part::Bars { cols, .. } | Part::Line { cols, .. } => *cols as f64 * 3.0,
        Part::Capsule(_) => CHART_W,
        Part::Ring(_) | Part::Pie(_) => 15.0 * S,
        Part::Status { .. } => 16.0 * S,
        Part::Rule(_) => 1.0 * S,
        Part::Battery { .. } => 21.0 * S,
        Part::Signal(_) => 15.0 * S,
        Part::Glyph { .. } => 18.0 * S,
        Part::Icon { .. } => 18.0 * S,
        Part::Separator => 1.0 * S,
    }
}

fn draw_part(p: &Part, x: f64, f: &Fonts) {
    let mid = H as f64 / 2.0;
    match p {
        Part::Mini { label, value, .. } => {
            f.label.draw(label, x, H as f64 - 3.0 * S / 2.0 - f.label.cap());
            f.value.draw(value, x, 4.0);
        }
        Part::Value { text: t, .. } => f.single.draw(t, x, (H as f64 - f.single.cap()) / 2.0),
        Part::Rows { up, down } => {
            let cap = f.row.cap();
            let arrow_w = f.row.width("↓");
            f.row.draw("↑", x, H as f64 - 3.0 - cap);
            f.row.draw(up, x + arrow_w + 2.0 * S, H as f64 - 3.0 - cap);
            f.row.draw("↓", x, 3.5);
            f.row.draw(down, x + arrow_w + 2.0 * S, 3.5);
        }
        Part::Bars { vals, max, cols } => {
            let shown = newest(vals, *cols);
            let first = cols - shown.len();
            let (base, tall) = (5.0, 26.0);
            for i in 0..*cols {
                // A lost sample (NaN) leaves an empty column instead of a stub at the baseline.
                let Some(sample) = i.checked_sub(first).map(|j| shown[j]).filter(|v| v.is_finite()) else { continue };
                let (bx, v) = (x + i as f64 * 3.0, level(sample, *max));
                let alpha = 0.40 + 0.60 * i as f64 / (*cols - 1).max(1) as f64;
                fill_rrect(bx, base, 2.0, (tall * v).max(3.0), 1.0, alpha);
            }
        }
        Part::Line { vals, max, cols } => {
            let shown = newest(vals, cols * 2);
            let n = shown.len().max(2);
            let (base, tall, w) = (6.0, 22.0, *cols as f64 * 3.0 - 4.0);
            // Lost samples (NaN) split the line into runs, so a gap shows instead of a dip to zero.
            let runs: Vec<Vec<(f64, f64)>> = if shown.is_empty() {
                vec![vec![(x + 2.0, base), (x + 2.0 + w, base)]]
            } else {
                let mut runs: Vec<Vec<(f64, f64)>> = vec![vec![]];
                for (i, v) in shown.iter().enumerate() {
                    if !v.is_finite() {
                        runs.push(vec![]);
                        continue;
                    }
                    // The newest sample sits at the right edge, also when there is only one (#311).
                    let col = (i + n - shown.len()) as f64;
                    runs.last_mut().expect("one run").push((x + 2.0 + w * col / (n - 1) as f64, base + tall * level(*v, *max)));
                }
                runs.retain(|r| !r.is_empty());
                runs
            };
            // area under each run, then the line, then a dot on the newest sample
            for pts in &runs {
                let area = polyline(pts);
                let (last, first_pt) = (pts[pts.len() - 1], pts[0]);
                area.lineToPoint(NSPoint::new(last.0, base - 1.0));
                area.lineToPoint(NSPoint::new(first_pt.0, base - 1.0));
                area.closePath();
                ink(0.22).setFill();
                area.fill();
                stroke(&polyline(pts), 2.2, 1.0);
            }
            if let (Some(last), true) = (runs.last().and_then(|r| r.last()), shown.last().is_some_and(|v| v.is_finite())) {
                disc(last.0, last.1, 2.2, 1.0);
            }
        }
        Part::Ring(frac) => {
            let (cx, r, lw) = (x + 7.5 * S, 6.2 * S, 3.0);
            let frac = level(*frac, 1.0);
            let track = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(NSPoint::new(cx - r, mid - r), NSSize::new(2.0 * r, 2.0 * r)));
            stroke(&track, lw, 0.26);
            if frac >= 0.995 {
                stroke(&track, lw, 1.0);
            } else if frac > 0.0 {
                let arc = NSBezierPath::bezierPath();
                arc.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle_clockwise(
                    NSPoint::new(cx, mid),
                    r,
                    90.0,
                    90.0 - 360.0 * frac,
                    true,
                );
                stroke(&arc, lw, 1.0);
            }
        }
        Part::Pie(frac) => {
            let (cx, r) = (x + 7.5 * S, 6.6 * S);
            let frac = level(*frac, 1.0);
            let rim = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(NSPoint::new(cx - r, mid - r), NSSize::new(2.0 * r, 2.0 * r)));
            stroke(&rim, 1.6, 0.9);
            if frac >= 0.995 {
                disc(cx, mid, r, 1.0);
            } else if frac > 0.0 {
                let wedge = NSBezierPath::bezierPath();
                wedge.moveToPoint(NSPoint::new(cx, mid));
                wedge.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle_clockwise(
                    NSPoint::new(cx, mid),
                    r,
                    90.0,
                    90.0 - 360.0 * frac,
                    true,
                );
                wedge.closePath();
                ink(1.0).setFill();
                wedge.fill();
            }
        }
        Part::Status { lat, loss } => {
            // PingBar's palette: green, yellow, orange, red; purple for a portal, grey offline.
            let rgb = |c: (f64, f64, f64)| NSColor::colorWithSRGBRed_green_blue_alpha(c.0, c.1, c.2, 1.0);
            let (green, yellow, orange, red, purple, grey) =
                ((0.20, 0.78, 0.35), (1.0, 0.80, 0.0), (1.0, 0.58, 0.0), (1.0, 0.23, 0.19), (0.69, 0.32, 0.87), (0.56, 0.56, 0.58));
            let centre = [green, yellow, orange, red, purple, grey][usize::from((*lat).min(5))];
            let ring = [green, yellow, red, grey][usize::from((*loss).min(3))];
            let (cx, r) = (x + 8.0 * S, 7.0 * S);
            let o = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(NSPoint::new(cx - r, mid - r), NSSize::new(2.0 * r, 2.0 * r)));
            o.setLineWidth(2.0 * S);
            rgb(ring).setStroke();
            o.stroke();
            let ri = 4.0 * S;
            rgb(centre).setFill();
            NSBezierPath::bezierPathWithOvalInRect(NSRect::new(NSPoint::new(cx - ri, mid - ri), NSSize::new(2.0 * ri, 2.0 * ri))).fill();
        }
        Part::Rule(pct) => fill_rrect(x, mid - 5.0 * S, 1.0, 10.0 * S, 0.5, f64::from((*pct).clamp(10, 100)) / 100.0),
        Part::Capsule(frac) => {
            let (h, y) = (4.6 * S, mid - 2.3 * S);
            let frac = level(*frac, 1.0);
            fill_rrect(x, y, CHART_W, h, h / 2.0, 0.26);
            if frac > 0.0 {
                fill_rrect(x, y, (CHART_W * frac).max(h), h, h / 2.0, 1.0);
            }
        }
        Part::Battery { frac, charging } => {
            let frac = level(*frac, 1.0);
            let (bw, bh) = (18.0 * S, 9.0 * S);
            let (bx, by) = (x + 0.6, mid - bh / 2.0);
            stroke(&rrect(bx + 0.6, by + 0.6, bw - 1.2, bh - 1.2, 2.6 * S / 2.0 + 1.0), 1.5, 0.9);
            fill_rrect(bx + bw + 0.4, mid - 1.8 * S, 1.5 * S, 3.6 * S, 1.0, 0.9);
            let inner = bw - 2.0 * 2.6;
            if frac > 0.0 {
                fill_rrect(bx + 2.6, by + 2.6, (inner * frac).round().max(1.0), bh - 5.2, 1.6, 1.0);
            }
            if *charging {
                let bolt = polyline(&[
                    (bx + 11.4, by + bh - 1.6),
                    (bx + 6.2, by + 4.9),
                    (bx + 9.6, by + 4.9),
                    (bx + 8.2, by + 1.6),
                    (bx + 13.6, by + 7.6),
                    (bx + 10.0, by + 7.6),
                ]);
                bolt.closePath();
                if let Some(ctx) = NSGraphicsContext::currentContext() {
                    ctx.setCompositingOperation(NSCompositingOperation::DestinationOut);
                    bolt.setLineWidth(3.0);
                    bolt.setLineJoinStyle(NSLineJoinStyle::Round);
                    ink(1.0).setStroke();
                    bolt.stroke();
                    bolt.fill();
                    ctx.setCompositingOperation(NSCompositingOperation::SourceOver);
                }
                ink(1.0).setFill();
                bolt.fill();
            }
        }
        Part::Signal(bars) => {
            for i in 0..4usize {
                let h = (4.5 + 3.0 * i as f64) * S;
                fill_rrect(x + i as f64 * 4.0 * S, mid - 7.5 * S, 3.0 * S, h, 1.2, if (i as u8) < *bars { 1.0 } else { 0.26 });
            }
        }
        Part::Glyph { style, open } => {
            let flip = |px: f64| if *open { 18.0 * S - px } else { px };
            let pt = |px: f64, py: f64| NSPoint::new(x + flip(px * S), py * S);
            match style.as_str() {
                // One flat, wide chevron.
                "wide" => {
                    let c = NSBezierPath::bezierPath();
                    c.moveToPoint(pt(12.0, 15.0));
                    c.lineToPoint(pt(6.0, 9.0));
                    c.lineToPoint(pt(12.0, 3.0));
                    stroke(&c, 3.4, 1.0);
                }
                // A dot that opens into a ring.
                "dot" | "smalldot" => {
                    let r = if style == "dot" { 3.4 } else { 2.1 };
                    if *open {
                        let at = NSPoint::new(x + (9.0 - r) * S, mid - r * S);
                        stroke(&NSBezierPath::bezierPathWithOvalInRect(NSRect::new(at, NSSize::new(2.0 * r * S, 2.0 * r * S))), 2.0, 1.0);
                    } else {
                        disc(x + 9.0 * S, mid, r * S, 1.0);
                    }
                }
                "arrow" => {
                    let line = polyline(&[(x + flip(3.0 * S), mid), (x + flip(15.0 * S), mid)]);
                    stroke(&line, 2.6, 1.0);
                    let head = NSBezierPath::bezierPath();
                    head.moveToPoint(pt(7.0, 13.5));
                    head.lineToPoint(pt(3.0, 9.0));
                    head.lineToPoint(pt(7.0, 4.5));
                    stroke(&head, 2.6, 1.0);
                }
                "dots" => {
                    for (i, cx) in [4.5, 9.0, 13.5].into_iter().enumerate() {
                        let big = if *open { i == 2 } else { i == 0 };
                        disc(x + cx * S, mid, if big { 2.1 * S } else { 1.5 * S }, if big { 1.0 } else { 0.55 });
                    }
                }
                "cup" => {
                    // Keep-awake mug: outlined when off, filled with steam when on.
                    let body = rrect(x + 2.5 * S, mid - 6.0 * S, 10.0 * S, 10.5 * S, 2.2 * S);
                    if *open {
                        ink(1.0).setFill();
                        body.fill();
                        for sx in [5.0, 9.0] {
                            stroke(&polyline(&[(x + sx * S, mid + 6.0 * S), (x + (sx + 1.0) * S, mid + 8.5 * S)]), 1.6, 0.8);
                        }
                    } else {
                        stroke(&body, 2.0, 1.0);
                    }
                    let handle = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
                        NSPoint::new(x + 10.5 * S, mid - 3.5 * S),
                        NSSize::new(5.5 * S, 6.0 * S),
                    ));
                    stroke(&handle, 1.9, 1.0);
                }
                "line" => {
                    // A slim bar that leans when revealed.
                    let (top, bottom) = if *open { (12.5, 5.5) } else { (9.0, 9.0) };
                    // x of the two ends: both 9 when closed (a vertical bar); 12.5 top / 5.5 bottom
                    // when revealed, so the bar actually leans instead of translating (Astra F61/F31).
                    stroke(&polyline(&[(x + top * S, 15.0 * S), (x + bottom * S, 3.0 * S)]), 2.6, 1.0);
                }
                "circle" => {
                    let ring = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
                        NSPoint::new(x + 3.0 * S, mid - 6.0 * S),
                        NSSize::new(12.0 * S, 12.0 * S),
                    ));
                    if *open {
                        stroke(&ring, 2.2, 1.0);
                    } else {
                        disc(x + 9.0 * S, mid, 6.0 * S, 1.0);
                    }
                }
                "grid" => {
                    // Four squares; revealed, the top-right one lifts away.
                    for (gx, gy) in [(4.0, 4.5), (10.0, 4.5), (4.0, 10.5), (10.0, 10.5)] {
                        let lift = *open && gx > 5.0 && gy > 5.0;
                        fill_rrect(
                            x + flip(gx * S) - if *open { 4.0 * S } else { 0.0 },
                            gy * S,
                            4.0 * S,
                            4.0 * S,
                            1.0 * S,
                            if lift { 0.4 } else { 1.0 },
                        );
                    }
                }
                "panel" => {
                    // A window with a sidebar that fills in when revealed.
                    stroke(&rrect(x + 2.5 * S, mid - 6.0 * S, 13.0 * S, 12.0 * S, 2.5 * S), 2.0, 1.0);
                    if *open {
                        fill_rrect(x + 2.5 * S, mid - 6.0 * S, 5.0 * S, 12.0 * S, 2.5 * S, 1.0);
                    } else {
                        stroke(&polyline(&[(x + 7.5 * S, mid - 6.0 * S), (x + 7.5 * S, mid + 6.0 * S)]), 1.6, 1.0);
                    }
                }
                "twodots" => {
                    for (i, cx) in [6.0, 12.0].into_iter().enumerate() {
                        let big = if *open { i == 1 } else { i == 0 };
                        disc(x + cx * S, mid, if big { 2.6 * S } else { 1.9 * S }, if big { 1.0 } else { 0.5 });
                    }
                }
                "eye" => {
                    let eye = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
                        NSPoint::new(x + 2.0 * S, mid - 4.4 * S),
                        NSSize::new(14.0 * S, 8.8 * S),
                    ));
                    stroke(&eye, 2.4, 1.0);
                    disc(x + 9.0 * S, mid, 2.3 * S, 1.0);
                    if !*open {
                        stroke(&polyline(&[(x + 3.0 * S, mid - 7.0 * S), (x + 15.0 * S, mid + 7.0 * S)]), 2.6, 1.0);
                    }
                }
                _ => {
                    for off in [0.0, 5.0] {
                        let c = NSBezierPath::bezierPath();
                        c.moveToPoint(pt(8.0 + off - 1.5, 13.5));
                        c.lineToPoint(pt(3.5 + off - 1.5, 9.0));
                        c.lineToPoint(pt(8.0 + off - 1.5, 4.5));
                        stroke(&c, 3.0, if off == 0.0 { 1.0 } else { 0.55 });
                    }
                }
            }
        }
        Part::Separator => fill_rrect(x, mid - 5.0 * S, 1.0, 10.0 * S, 0.5, 0.28),
        Part::Icon { text, symbol } => {
            let size = 14.0 * S;
            let origin = NSPoint::new(x + (18.0 * S - size) / 2.0, mid - size / 2.0);
            // AppKit looks the symbol up by name; nil for a name it does not know.
            let image =
                symbol.then(|| NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(text), None)).flatten();
            if let Some(img) = image {
                img.setSize(NSSize::new(size, size));
                let to = NSRect::new(origin, NSSize::new(size, size));
                let all = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
                // SAFETY: drawing a live NSImage into the current bitmap context.
                unsafe {
                    let _: () = objc2::msg_send![&*img, drawInRect: to, fromRect: all, operation: NSCompositingOperation::SourceOver, fraction: 1.0f64];
                }
            } else if *symbol {
                // A name AppKit does not know: a plain rounded square, so the item is never blank.
                stroke(&rrect(origin.x, origin.y, size, size, 2.5 * S), 2.0, 0.7);
            } else {
                f.single.draw(text, origin.x, mid - f.single.cap() / 2.0);
            }
        }
    }
}

/// An empty 8-bit RGBA bitmap that owns its buffer.
fn rgba_rep(w: usize, h: usize) -> Option<Retained<NSBitmapImageRep>> {
    // SAFETY: standard RGBA bitmap, the buffer is allocated by AppKit.
    unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            w as isize,
            h as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }
}

/// An app's icon as a `px` × `px` PNG (for the layout editor). `icon` is an `NSImage`.
pub fn icon_png(icon: &AnyObject, px: usize) -> Option<Vec<u8>> {
    use objc2::msg_send;
    // SAFETY: standard RGBA bitmap rep; the NSImage draw call and the PNG export are documented
    // AppKit messages on live objects; the NSData bytes are copied before it is released.
    unsafe {
        let rep = rgba_rep(px, px)?;
        let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&ctx));
        let to = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(px as f64, px as f64));
        let all = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
        let _: () = msg_send![icon, drawInRect: to, fromRect: all, operation: NSCompositingOperation::SourceOver, fraction: 1.0f64];
        ctx.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        let props = NSDictionary::<NSString, AnyObject>::new();
        let data: *mut AnyObject = msg_send![&*rep, representationUsingType: 4usize, properties: &*props]; // NSBitmapImageFileTypePNG
        if data.is_null() {
            return None;
        }
        let len: usize = msg_send![data, length];
        let bytes: *const u8 = msg_send![data, bytes];
        (!bytes.is_null() && len > 0).then(|| std::slice::from_raw_parts(bytes, len).to_vec())
    }
}

/// Lays the parts out left to right and draws them into one template image.
pub fn compose(parts: &[Part]) -> Img {
    FONTS.with(|f| compose_with(parts, f))
}

/// Whether a part has colours of its own, so its picture cannot be a template macOS tints.
fn coloured(p: &Part) -> bool {
    matches!(p, Part::Status { .. } | Part::Icon { symbol: false, .. })
}

/// Whether `parts` put a coloured part next to ink, so the picture depends on how dark the menu bar is.
pub fn mixed(parts: &[Part]) -> bool {
    parts.iter().any(coloured)
}

/// `compose` for a menu bar that is dark or not. Next to a coloured part macOS cannot tint the ink, and black text
/// is unreadable on a dark bar: there it turns white. A template stays as it is.
pub fn compose_on(parts: &[Part], dark: bool) -> Img {
    let mut img = compose(parts);
    if img.template || !dark {
        return img;
    }
    let (w, spans) = FONTS.with(|f| layout(parts, f));
    for (p, (x, width)) in parts.iter().zip(spans) {
        // Two pixels of room for a glyph that leans out; the gaps are wider than that.
        let (from, to) = ((x - 2.0).max(0.0) as usize, ((x + width + 2.0).ceil() as usize).min(w));
        let row = |y: usize| (y * w + from) * 4..(y * w + to) * 4;
        // An icon that is text can be an emoji or a plain sign such as "★". A plain one is all black.
        let plain = |i: &Img| (0..H as usize).all(|y| i.rgba[row(y)].as_chunks::<4>().0.iter().all(|px| px[..3] == [0; 3]));
        if coloured(p) && !plain(&img) {
            continue;
        }
        for y in 0..H as usize {
            for px in img.rgba[row(y)].as_chunks_mut::<4>().0 {
                *px = [px[3]; 4]; // white, with the alpha multiplied in as AppKit stores it
            }
        }
    }
    img
}

/// The width of the picture, and the left edge and width of every part.
fn layout(parts: &[Part], f: &Fonts) -> (usize, Vec<(f64, f64)>) {
    let gaps = |i: usize| {
        if i == 0 {
            0.0
        } else if matches!(parts[i], Part::Separator) || matches!(parts[i - 1], Part::Separator) {
            GAP * 0.8
        } else {
            GAP
        }
    };
    let mut x = 0.0;
    let spans = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (left, width) = (x + gaps(i), part_width(p, f));
            x = left + width;
            (left, width)
        })
        .collect();
    (x.ceil().max(2.0) as usize, spans)
}

fn compose_with(parts: &[Part], f: &Fonts) -> Img {
    let (w, spans) = layout(parts, f);
    render(w, mixed(parts), |_| {
        for (p, (x, _)) in parts.iter().zip(&spans) {
            draw_part(p, *x, f);
        }
    })
}

/// The template image for `img`, built straight from its pixels.
/// Handing tray-icon an RGBA image PNG-encodes and decodes it on every update, about 1 ms each.
pub fn to_nsimage(img: &Img) -> Option<Retained<NSImage>> {
    let (w, h) = (img.w as usize, img.h as usize);
    if img.rgba.len() != w * h * 4 {
        return None;
    }
    let rep = rgba_rep(w, h)?;
    let stride = rep.bytesPerRow() as usize;
    // SAFETY: `bitmapData` points at `stride * h` writable bytes owned by `rep`; each row copy
    // stays inside its row (`w * 4 <= stride`). The ink is black, so straight and premultiplied
    // alpha are the same pixels.
    unsafe {
        let dst = std::slice::from_raw_parts_mut(rep.bitmapData(), stride * h);
        for (y, row) in img.rgba.chunks_exact(w * 4).enumerate() {
            dst[y * stride..y * stride + w * 4].copy_from_slice(row);
        }
    }
    // Same size as tray-icon's path gave it (pixels as points, capped at the 22 pt bar height),
    // so the menu bar looks exactly as before.
    let k = (22.0 / h as f64).min(1.0);
    let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(w as f64 * k, h as f64 * k));
    image.addRepresentation(&rep);
    image.setTemplate(img.template);
    Some(image)
}

thread_local! {
    static BITMAPS: std::cell::RefCell<Vec<(usize, Retained<NSBitmapImageRep>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn render(w: usize, colour: bool, draw: impl FnOnce(&NSGraphicsContext)) -> Img {
    let h = H as usize;
    let rep = BITMAPS.with(|bitmaps| {
        let mut bitmaps = bitmaps.borrow_mut();
        if let Some((_, bitmap)) = bitmaps.iter().find(|(width, _)| *width == w) {
            return Some(bitmap.clone());
        }
        let bitmap = rgba_rep(w, h)?;
        if bitmaps.len() == 12 {
            bitmaps.remove(0);
        }
        bitmaps.push((w, bitmap.clone()));
        Some(bitmap)
    });
    let Some(rep) = rep else { return Img { w: w as u32, h: H, rgba: vec![0; w * h * 4], template: !colour } };
    let stride = rep.bytesPerRow() as usize;
    // SAFETY: `bitmapData` points at `stride * h` bytes owned by `rep`.
    unsafe { std::ptr::write_bytes(rep.bitmapData(), 0, stride * h) };
    if let Some(ctx) = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep) {
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&ctx));
        draw(&ctx);
        ctx.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
    }
    // AppKit's rows are top-down; copy the alpha channel and keep the ink black (a template), or
    // every channel for a coloured picture.
    let mut rgba = vec![0u8; w * h * 4];
    // SAFETY: reading the bytes written above, row by row within `stride`.
    let src = unsafe { std::slice::from_raw_parts(rep.bitmapData(), stride * h) };
    for y in 0..h {
        if colour {
            rgba[y * w * 4..(y + 1) * w * 4].copy_from_slice(&src[y * stride..y * stride + w * 4]);
            continue;
        }
        let (row, _) = src[y * stride..y * stride + w * 4].as_chunks::<4>();
        let (out, _) = rgba[y * w * 4..(y + 1) * w * 4].as_chunks_mut::<4>();
        for (out, ink) in out.iter_mut().zip(row) {
            out[3] = ink[3];
        }
    }
    Img { w: w as u32, h: H, rgba, template: !colour }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha_sum(i: &Img) -> u64 {
        i.rgba.chunks(4).map(|p| p[3] as u64).sum()
    }

    fn mini(value: &str) -> Part {
        Part::Mini { label: "CPU".into(), value: value.into(), reserve: "99%".into() }
    }

    #[test]
    fn native_image_keeps_size_and_is_a_template() {
        let img = compose(&[mini("42%")]);
        let ns = to_nsimage(&img).expect("image");
        assert!(ns.isTemplate());
        assert_eq!(ns.size().height, 22.0);
        assert!((ns.size().width - img.w as f64 * 22.0 / img.h as f64).abs() < 1e-9);
    }

    #[test]
    fn width_is_stable_across_values() {
        // The reserve string keeps the widget from changing width as the value changes.
        let widths: Vec<u32> = ["5%", "42%", "99%", "100"].iter().map(|v| compose(&[mini(v)]).w).collect();
        assert!(widths.windows(2).all(|w| w[0] == w[1]), "{widths:?}");
        assert_eq!(compose(&[mini("7%")]).h, H);
    }

    #[test]
    fn every_part_draws_something() {
        let parts = vec![
            mini("42%"),
            Part::Value { text: "14ms".into(), reserve: "99ms".into() },
            Part::Rows { up: "30K".into(), down: "1.2M".into() },
            Part::Bars { vals: std::sync::Arc::from([10.0, 50.0, 90.0]), max: 100.0, cols: 12 },
            Part::Line { vals: std::sync::Arc::from([10.0, 50.0, 20.0, 90.0]), max: 100.0, cols: 12 },
            Part::Ring(0.5),
            Part::Capsule(0.4),
            Part::Battery { frac: 0.7, charging: true },
            Part::Signal(3),
            Part::Glyph { style: "chevron".into(), open: false },
            Part::Glyph { style: "eye".into(), open: true },
            Part::Icon { text: "bolt.fill".into(), symbol: true },
            Part::Icon { text: "🔥".into(), symbol: false },
            Part::Separator,
            Part::Pie(0.3),
            Part::Rule(60),
            Part::Status { lat: 0, loss: 1 },
        ];
        for p in &parts {
            let img = compose(std::slice::from_ref(p));
            assert!(alpha_sum(&img) > 0, "{p:?} drew nothing");
            assert!(img.w >= 2 && img.rgba.len() == (img.w * img.h * 4) as usize);
        }
    }

    #[test]
    fn one_sample_and_low_charge_draw_their_value() {
        let line = |v: f32| alpha_sum(&compose(&[Part::Line { vals: std::sync::Arc::from([v]), max: 100.0, cols: 12 }]));
        assert!(line(90.0) > line(10.0), "one sample is drawn at its height");
        let battery = |frac: f32| alpha_sum(&compose(&[Part::Battery { frac, charging: false }]));
        assert_ne!(battery(0.01), battery(0.09), "1 and 9 percent fill differently");
        assert!(battery(0.01) > battery(0.0), "any charge shows some fill");
    }

    #[test]
    fn lost_samples_draw_no_bars_or_line() {
        // NaN is a lost probe (#117): nothing at the baseline, unlike the 0 ms it used to plot.
        let nan = std::sync::Arc::<[f32]>::from([f32::NAN, f32::NAN, f32::NAN]);
        assert_eq!(alpha_sum(&compose(&[Part::Bars { vals: nan.clone(), max: 100.0, cols: 12 }])), 0);
        assert_eq!(alpha_sum(&compose(&[Part::Line { vals: nan, max: 100.0, cols: 12 }])), 0);
        let holed = std::sync::Arc::<[f32]>::from([10.0, f32::NAN, 90.0]);
        assert!(alpha_sum(&compose(&[Part::Line { vals: holed, max: 100.0, cols: 12 }])) > 0, "the surviving points still draw");
    }

    #[test]
    fn status_dot_is_in_colour_and_the_rest_is_a_template() {
        let good = compose(&[Part::Status { lat: 0, loss: 0 }]);
        let bad = compose(&[Part::Status { lat: 3, loss: 2 }]);
        assert!(!good.template && compose(&[Part::Pie(0.5)]).template);
        assert!(!to_nsimage(&good).expect("image").isTemplate());
        // green centre vs red centre: the middle pixel's red channel tells them apart
        let mid = |i: &Img| i.rgba[((i.h / 2 * i.w + 16) * 4) as usize];
        assert!(mid(&bad) > mid(&good) + 60, "{} vs {}", mid(&bad), mid(&good));
        assert!(alpha_sum(&compose(&[Part::Pie(0.9)])) > alpha_sum(&compose(&[Part::Pie(0.1)])));
        assert!(alpha_sum(&compose(&[Part::Rule(100)])) > alpha_sum(&compose(&[Part::Rule(10)])));
    }

    #[test]
    fn ink_next_to_a_coloured_part_follows_the_menu_bar() {
        let dot = Part::Status { lat: 3, loss: 2 };
        let parts = [mini("42%"), Part::Separator, dot.clone(), Part::Separator, mini("97%")];
        let (light, dark) = (compose_on(&parts, false), compose_on(&parts, true));
        assert!(!light.template && !dark.template);
        assert_eq!((light.w, alpha_sum(&light)), (dark.w, alpha_sum(&dark)), "the same picture, only the ink differs");
        let (w, spans) = FONTS.with(|f| layout(&parts, f));
        // The brightest channel per part: what is ink, and what keeps its colour.
        let part = |img: &Img, i: usize| -> Vec<[u8; 4]> {
            let (from, to) = (spans[i].0 as usize, (spans[i].0 + spans[i].1) as usize);
            (0..H as usize).flat_map(|y| img.rgba[(y * w + from) * 4..(y * w + to) * 4].as_chunks::<4>().0.to_vec()).collect()
        };
        for i in [0, 1, 3, 4] {
            assert!(part(&light, i).iter().all(|p| p[..3] == [0; 3]), "black ink on a light bar");
            assert!(part(&dark, i).iter().all(|p| p[..3] == [p[3]; 3]), "white ink on a dark bar");
            assert!(part(&dark, i).iter().any(|p| p[3] > 0));
        }
        assert_eq!(part(&light, 2), part(&dark, 2), "the dot keeps its colours");
        // A template is left to macOS, an emoji keeps its colours, and a plain sign is ink.
        assert!(compose_on(&[mini("42%")], true).template);
        let icon = |t: &str| [Part::Icon { text: t.into(), symbol: false }];
        assert_eq!(compose_on(&icon("🔥"), true).rgba, compose(&icon("🔥")).rgba);
        assert_ne!(compose_on(&icon("★"), true).rgba, compose(&icon("★")).rgba);
    }

    #[test]
    fn rings_and_capsules_track_their_value() {
        assert!(alpha_sum(&compose(&[Part::Ring(0.9)])) > alpha_sum(&compose(&[Part::Ring(0.1)])));
        assert!(alpha_sum(&compose(&[Part::Capsule(1.0)])) > alpha_sum(&compose(&[Part::Capsule(0.1)])));
        // garbage in, picture out
        assert!(
            alpha_sum(&compose(&[Part::Ring(f32::NAN), Part::Bars { vals: std::sync::Arc::from([f32::NAN]), max: 0.0, cols: 12 }])) > 0
        );
    }

    #[test]
    fn icon_is_a_template_for_symbols_and_coloured_for_emoji() {
        let symbol = compose(&[Part::Icon { text: "bolt.fill".into(), symbol: true }]);
        assert!(symbol.template, "an SF Symbol stays a black template macOS tints");
        assert!(alpha_sum(&symbol) > 0);
        let emoji = compose(&[Part::Icon { text: "🔥".into(), symbol: false }]);
        assert!(!emoji.template, "an emoji keeps its colour");
        assert!(alpha_sum(&emoji) > 0);
        // An unknown symbol name still draws (the fallback square), so the item is never blank.
        assert!(alpha_sum(&compose(&[Part::Icon { text: "no.such.symbol.xyz".into(), symbol: true }])) > 0);
    }

    #[test]
    fn glyph_changes_with_state() {
        for s in ["chevron", "arrow", "dots", "eye", "line", "circle", "cup", "grid", "panel", "twodots"] {
            let (a, b) =
                (compose(&[Part::Glyph { style: s.into(), open: false }]), compose(&[Part::Glyph { style: s.into(), open: true }]));
            assert_ne!(a.rgba, b.rgba, "{s}");
        }
    }

    /// `cargo test -- --ignored --nocapture bench_compose`: per-call time of `compose`.
    #[test]
    #[ignore]
    fn bench_compose() {
        let hist: Vec<f32> = (0..20).map(|i| 30.0 + i as f32).collect();
        let cases: Vec<(&str, Vec<Part>)> = vec![
            ("cpu bars", vec![mini("42%"), Part::Bars { vals: std::sync::Arc::from(hist.clone()), max: 100.0, cols: 12 }]),
            ("separator only", vec![Part::Separator]),
            ("value text", vec![Part::Value { text: "42%".into(), reserve: "99%".into() }]),
            ("bars only", vec![Part::Bars { vals: std::sync::Arc::from(hist.clone()), max: 100.0, cols: 12 }]),
            ("net rows", vec![Part::Rows { up: "30K".into(), down: "1.2M".into() }]),
            (
                "combined 3",
                vec![
                    mini("42%"),
                    Part::Bars { vals: std::sync::Arc::from(hist.clone()), max: 100.0, cols: 12 },
                    Part::Separator,
                    mini("63%"),
                    Part::Capsule(0.6),
                    Part::Separator,
                    Part::Rows { up: "30K".into(), down: "1.2M".into() },
                ],
            ),
        ];
        for (name, parts) in &cases {
            (0..50).for_each(|_| drop(compose(parts)));
            let mut t: Vec<f64> = (0..500)
                .map(|_| {
                    let t0 = std::time::Instant::now();
                    std::hint::black_box(compose(parts));
                    t0.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            t.sort_by(f64::total_cmp);
            println!("compose {name}: mean {:.3} ms, median {:.3} ms", t.iter().sum::<f64>() / t.len() as f64, t[t.len() / 2]);
        }
    }
}
