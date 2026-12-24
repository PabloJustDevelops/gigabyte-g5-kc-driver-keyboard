//! Bespoke widgets the component library does not ship: the card section used
//! by every view, a draggable slider row, the duty/temperature bars, the
//! glowing keyboard preview, and the draggable fan-curve graph.
//!
//! The ready-made rune-kit widgets (Button, Switch, TextInput,
//! SegmentedControl, Card) cover the rest; these are the "custom" half.

use rune::tok::{self, type_};
use rune::{Color, Cx, Drag, El, Phase, Tx, col, el, row, text};

use crate::backend::fan::RawFanStatus;
use crate::panel::{Panel, clamp_curve_point};
use crate::theme;

// ---------------------------------------------------------------------------
// Type scale
// ---------------------------------------------------------------------------
//
// Five sizes, and every piece of text in the panel is one of them.

/// A view title.
pub fn title(s: impl Into<String>) -> El {
    text(s.into()).font(type_::TITLE).color(theme::text())
}

/// A card's group label: small, bold, dim. Uppercase because it is a label,
// not a sentence.
pub fn label(s: impl Into<String>) -> El {
    text(s.into().to_uppercase())
        .font(type_::SECTION)
        .color(theme::faint())
}

/// Prose: help text, warnings, anything the user has to read rather than scan.
pub fn body(s: impl Into<String>) -> El {
    text(s.into()).font(type_::BODY).color(theme::muted())
}

/// A secondary line: what a value means, where it came from.
pub fn meta(s: impl Into<String>) -> El {
    text(s.into()).font(type_::LABEL).color(theme::faint())
}

/// A mono readout: temperatures, duties, hex.
pub fn mono(s: impl Into<String>, c: Color) -> El {
    text(s.into()).font(type_::MONO_CAPTION).color(c)
}

// ---------------------------------------------------------------------------
// Card — the group every control lives in
// ---------------------------------------------------------------------------

pub fn card(title_text: &str, readout_text: String, children: Vec<El>) -> El {
    let t = tok::theme(true);
    let mut inner = col()
        .key("card-body")
        .gap(8.)
        .pt(12.)
        .pr(12.)
        .pb(12.)
        .pl(12.);
    for c in children {
        inner = inner.child(c);
    }
    col()
        .key(format!("card-{title_text}"))
        .gap(0.)
        .fill(t.card)
        .radius(12.)
        .border(1., t.card_border)
        .shadow(0., 1., t.shadow)
        .child(
            row()
                .key("card-head")
                .justify_between()
                .center_y()
                .pl(12.)
                .pr(12.)
                .pt(10.)
                .pb(8.)
                .child(label(title_text.to_string()))
                .child(mono(readout_text, t.text_secondary)),
        )
        .child(el().key("card-rule").h(1.).w_full().fill(t.separator))
        .child(inner)
}

// ---------------------------------------------------------------------------
// Slider — a draggable row copied from Rune's own settings example
// ---------------------------------------------------------------------------

/// A labelled slider with a live value. `value` is the current reading (used
/// to paint the fill and knob); `set` applies a drag position, `commit`
/// persists it on release, and `get` re-reads it for keyboard steps.
#[allow(clippy::too_many_arguments)]
pub fn slider(
    value: f32,
    key: &str,
    label_text: &str,
    min: f32,
    max: f32,
    step: f32,
    valuetext: impl Fn(f32) -> String + 'static,
    get: impl Fn(&Panel) -> f32 + Clone + 'static,
    set: impl Fn(&mut Panel, f32) + Clone + 'static,
    commit: impl Fn(&mut Panel) + Clone + 'static,
) -> El {
    let t = tok::theme(true);
    let k = theme::kit();
    // The bespoke drag slider is replaced by the kit Slider (upstream):
    // same row layout (label, track, live value), but pointer, keyboard
    // arrows/page keys and assistive increment/set-value come from the
    // component, and `done` separates live drag ticks from the release
    // commit exactly like the old Phase::Move/Phase::Up split did.
    let _ = &get; // value is passed in; `get` kept for call-site symmetry
    let set_live = set.clone();
    let commit_live = commit.clone();
    row()
        .key(key.to_string())
        .gap(12.)
        .center_y()
        .child(
            text(label_text.to_string())
                .key("label")
                .w(92.)
                .font(type_::BODY)
                .color(t.text),
        )
        .child(
            rune_kit::Slider::new(key.to_string(), value)
                .range(min..=max)
                .step(step)
                .label(label_text.to_string())
                .hide_label()
                .value_text(valuetext(value))
                .width(220.)
                .on_change_tx(move |s: &mut Panel, v: f32, done: bool, tx: &mut Tx| {
                    set_live(s, v);
                    if done {
                        commit_live(s);
                    } else {
                        tx.instant();
                    }
                })
                .build(k),
        )
        .child(
            text(valuetext(value))
                .key("value")
                .w(64.)
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary)
                .a11y_hidden(),
        )
}

// ---------------------------------------------------------------------------
// Gauge bar — duty, rpm, temperature readouts
// ---------------------------------------------------------------------------

/// A labelled horizontal bar. Fixed 200 pt track; the fill is an
/// absolutely-positioned quad, so no layout measuring is needed.
pub fn bar(label_text: &str, display: String, frac: f32, fill: Color) -> El {
    let t = tok::theme(true);
    let (w, h) = (200.0, 10.0);
    let frac = frac.clamp(0., 1.);
    row()
        .key(format!("bar-{label_text}"))
        .gap(12.)
        .center_y()
        .child(
            text(label_text.to_string())
                .key("label")
                .w(92.)
                .font(type_::BODY)
                .color(t.text),
        )
        .child(
            el().key("track")
                .size(w, h)
                .radius(h / 2.)
                .fill(t.control_track)
                .child(
                    el().key("fill")
                        .size((frac * w).max(if frac > 0. { 6. } else { 0. }), h)
                        .absolute(0., 0.)
                        .radius(h / 2.)
                        .fill(fill)
                        .a11y_hidden(),
                )
                .a11y_hidden(),
        )
        .child(
            text(display)
                .key("value")
                .w(84.)
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary)
                .a11y_hidden(),
        )
}

// ---------------------------------------------------------------------------
// Keyboard preview — a row of keycaps glowing in the live colour
// ---------------------------------------------------------------------------

/// A laptop-style keyboard tinted by the live colour: function row, number
/// row, three letter rows and a bottom row with a wide spacebar, each key a
/// labelled cap. The firmware drives one zone, so every cap shares the same
/// glow: an alpha overlay over the dark cap, so no colour mixing maths is
/// needed — full brightness is the colour itself, zero is the bare cap.
///
/// Rows are left-aligned on a 30 pt unit with a 5 pt gutter, like the real
/// board; the right edge goes ragged by a few points where wide keys land,
/// exactly as on hardware.
/// Ink for key legends over the glow. The perceived brightness of the
/// *rendered* cap is the glow colour at `alpha` over the dark cap, so the
/// flip threshold scales with alpha: white at 100% (luminance 255) gets
/// dark ink, saturated blue (luminance ~76) keeps white ink, unlit caps
/// keep the muted ink. Both Home and Lighting call this same preview, so
/// they cannot disagree — the earlier "white legends in Lighting" snapshot
/// predated this fix and was simply never regenerated.
fn legend_ink(red: u8, green: u8, blue: u8, alpha: f32) -> Color {
    if alpha <= 0.02 {
        return theme::faint();
    }
    let lum = (0.299 * f32::from(red) + 0.587 * f32::from(green) + 0.114 * f32::from(blue)) * alpha;
    if lum > 150. {
        theme::black()
    } else {
        theme::white()
    }
}

pub fn keyboard_preview(red: u8, green: u8, blue: u8, brightness: f32, enabled: bool) -> El {
    let t = tok::theme(true);
    let glow = theme::glow(red, green, blue);
    let alpha = if enabled {
        brightness.clamp(0., 100.) / 100.
    } else {
        0.
    };
    // Cap labels stay legible with or without the glow. Over a bright glow
    // (white at full brightness washed the legends out entirely in the
    // first snapshot pass) the ink flips dark; over a saturated or dim
    // glow and the bare cap it stays light/muted.
    let ink = legend_ink(red, green, blue, alpha);
    let cap = |key: &str, label: &str, w_units: f32, h: f32| {
        let w = w_units * 30.;
        let legend_style = rune::TextStyle::new(if h < 28. { 8.5 } else { 10.5 }, 600.);
        el().key(format!("k-{key}"))
            .size(w, h)
            .radius(6.)
            .fill(theme::panel2())
            .border(1., theme::line())
            .child(
                el().key("glow")
                    .size(w, h)
                    .absolute(0., 0.)
                    .radius(6.)
                    .fill(glow.alpha(alpha * 0.85))
                    .a11y_hidden(),
            )
            .child(
                el().key("legend")
                    .size(w, h)
                    .absolute(0., 0.)
                    .center()
                    .child(
                        text(label.to_string())
                            .font(legend_style)
                            .color(ink)
                            .a11y_hidden(),
                    )
                    .a11y_hidden(),
            )
            .a11y_hidden()
    };
    let fn_row: Vec<(&str, &str, f32)> = vec![
        ("esc", "Esc", 1.25),
        ("f1", "F1", 1.),
        ("f2", "F2", 1.),
        ("f3", "F3", 1.),
        ("f4", "F4", 1.),
        ("f5", "F5", 1.),
        ("f6", "F6", 1.),
        ("f7", "F7", 1.),
        ("f8", "F8", 1.),
        ("f9", "F9", 1.),
        ("f10", "F10", 1.),
        ("f11", "F11", 1.),
        ("f12", "F12", 1.),
        ("del", "Del", 1.75),
    ];
    let num_row: Vec<(&str, &str, f32)> = vec![
        ("grave", "`", 1.),
        ("1", "1", 1.),
        ("2", "2", 1.),
        ("3", "3", 1.),
        ("4", "4", 1.),
        ("5", "5", 1.),
        ("6", "6", 1.),
        ("7", "7", 1.),
        ("8", "8", 1.),
        ("9", "9", 1.),
        ("0", "0", 1.),
        ("minus", "-", 1.),
        ("equal", "=", 1.),
        ("bksp", "Bksp", 2.),
    ];
    let tab_row: Vec<(&str, &str, f32)> = vec![
        ("tab", "Tab", 1.5),
        ("q", "Q", 1.),
        ("w", "W", 1.),
        ("e", "E", 1.),
        ("r", "R", 1.),
        ("t", "T", 1.),
        ("y", "Y", 1.),
        ("u", "U", 1.),
        ("i", "I", 1.),
        ("o", "O", 1.),
        ("p", "P", 1.),
        ("lb", "[", 1.),
        ("rb", "]", 1.5),
    ];
    let caps_row: Vec<(&str, &str, f32)> = vec![
        ("caps", "Caps", 1.75),
        ("a", "A", 1.),
        ("s", "S", 1.),
        ("d", "D", 1.),
        ("f", "F", 1.),
        ("g", "G", 1.),
        ("h", "H", 1.),
        ("j", "J", 1.),
        ("k", "K", 1.),
        ("l", "L", 1.),
        ("semi", ";", 1.),
        ("quot", "'", 1.),
        ("enter", "Enter", 2.25),
    ];
    let shift_row: Vec<(&str, &str, f32)> = vec![
        ("lshift", "Shift", 2.25),
        ("z", "Z", 1.),
        ("x", "X", 1.),
        ("c", "C", 1.),
        ("v", "V", 1.),
        ("b", "B", 1.),
        ("n", "N", 1.),
        ("m", "M", 1.),
        ("comma", ",", 1.),
        ("dot", ".", 1.),
        ("slash", "/", 1.),
        ("rshift", "Shift", 2.75),
    ];
    let bottom_row: Vec<(&str, &str, f32)> = vec![
        ("lctrl", "Ctrl", 1.25),
        ("fn", "Fn", 1.),
        ("sup", "Win", 1.25),
        ("lalt", "Alt", 1.25),
        ("space", "", 5.5),
        ("ralt", "Alt", 1.25),
        ("rctrl", "Ctrl", 1.25),
        ("left", "←", 1.),
        ("up", "↑", 1.),
        ("down", "↓", 1.),
        ("right", "→", 1.),
    ];
    let kb_row = |name: &str, keys: Vec<(&str, &str, f32)>, h: f32| {
        let mut r = row().key(format!("kb-{name}")).gap(5.);
        for (id, legend, wu) in keys {
            r = r.child(cap(id, legend, wu, h));
        }
        r
    };
    col()
        .key("keyboard")
        .role("img")
        .label(format!(
            "Keyboard preview #{}",
            theme::hex_of(red, green, blue)
        ))
        .gap(5.)
        .fill(t.card)
        .radius(12.)
        .border(1., t.card_border)
        .padding(12.)
        .child(kb_row("fn", fn_row, 24.))
        .child(kb_row("num", num_row, 30.))
        .child(kb_row("tab", tab_row, 30.))
        .child(kb_row("caps", caps_row, 30.))
        .child(kb_row("shift", shift_row, 30.))
        .child(kb_row("bottom", bottom_row, 30.))
}

// ---------------------------------------------------------------------------
// Curve graph — five draggable points over the live temperatures
// ---------------------------------------------------------------------------

const GRAPH_PAD: f32 = 10.;

fn graph_x(temp: f32, w: f32) -> f32 {
    // Clamped to the drawn area at any size: a point box must never land
    // outside the graph (seen at 3840px wide, where the graph was sized
    // from the window instead of its capped column).
    (GRAPH_PAD + (temp.clamp(20., 110.) - 20.) / 90. * (w - 2. * GRAPH_PAD).max(0.))
        .clamp(0., w.max(0.))
}

fn graph_y(duty: f32, h: f32) -> f32 {
    (GRAPH_PAD + (1. - duty.clamp(0., 100.) / 100.) * (h - 2. * GRAPH_PAD).max(0.))
        .clamp(0., h.max(0.))
}

/// The curve as a graph of five draggable points, with the live CPU/GPU
/// temperatures marked as vertical rules. Points drag with clamped motion
/// (`clamp_curve_point`), so a drag can never propose an illegal curve.
pub fn curve_graph(s: &Panel, w: f32, h: f32) -> El {
    let mut g = el()
        .key("graph")
        .role("img")
        .label("Fan curve graph. Drag a point to reshape it.")
        .size(w, h)
        .radius(8.)
        .fill(theme::field())
        .border(1., theme::line());
    // Axis captions. Temperature is the X axis (20° left, 110° right, along
    // the bottom); duty % is the Y axis (100% top, 0% bottom, at the left).
    // Earlier the temperature labels sat at the left in vertical order,
    // which read as if temperature were Y. Labels are 10.5pt here, not 8.5.
    let axis = rune::TextStyle::new(10.5, 600.);
    for (caption, ax, ay) in [
        ("100%", 2., 2.),
        ("0%", 2., (h - 30.).max(0.)),
        ("20°", 2., (h - 15.).max(0.)),
        ("110°", (w - 36.).max(0.), (h - 15.).max(0.)),
    ] {
        g = g.child(
            el().key(format!("axis-{caption}"))
                .absolute(ax, ay)
                .child(text(caption.to_string()).font(axis).color(theme::faint()))
                .a11y_hidden(),
        );
    }
    // Gridlines every 20 °C / 25 %.
    for temp in [20., 40., 60., 80., 100., 110.] {
        let x = graph_x(temp, w);
        g = g.child(
            el().key(format!("grid-t{temp}"))
                .size(1., h)
                .absolute(x, 0.)
                .fill(theme::line())
                .a11y_hidden(),
        );
    }
    for duty in [0., 25., 50., 75., 100.] {
        let y = graph_y(duty, h);
        g = g.child(
            el().key(format!("grid-d{duty}"))
                .size(w, 1.)
                .absolute(0., y)
                .fill(theme::line())
                .a11y_hidden(),
        );
    }
    // Segments between neighbours, as thin rotated bars.
    for i in 0..s.curve.len().saturating_sub(1) {
        let (x0, y0) = (
            graph_x(s.curve[i][0] as f32, w),
            graph_y(s.curve[i][1] as f32, h),
        );
        let (x1, y1) = (
            graph_x(s.curve[i + 1][0] as f32, w),
            graph_y(s.curve[i + 1][1] as f32, h),
        );
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = dx.hypot(dy);
        if len < 1. {
            continue;
        }
        g = g.child(
            el().key(format!("seg{i}"))
                .size(len, 2.)
                .absolute((x0 + x1) / 2. - len / 2., (y0 + y1) / 2. - 1.)
                .radius(1.)
                .fill(theme::accent())
                .rotate(dy.atan2(dx))
                .a11y_hidden(),
        );
    }
    // Live temperature rules, identified: CPU amber, GPU blue, each with a
    // text label at the top of its rule so the two lines are not anonymous.
    let axis = rune::TextStyle::new(10.5, 600.);
    for (i, temp, name, color) in [
        (
            0,
            s.fan.as_ref().and_then(|f| f.cpu_temp_c),
            "CPU",
            theme::warn(),
        ),
        (
            1,
            s.fan.as_ref().and_then(|f| f.gpu_temp_c),
            "GPU",
            theme::accent(),
        ),
    ] {
        if let Some(c) = temp {
            let x = graph_x(c as f32, w);
            g = g.child(
                el().key(format!("live-t{i}"))
                    .size(2., h)
                    .absolute(x, 0.)
                    .fill(color)
                    .a11y_hidden(),
            );
            let lx = (x + 4.).clamp(0., (w - 64.).max(0.));
            g = g.child(
                el().key(format!("live-t{i}-label"))
                    .absolute(lx, 18.)
                    .child(text(format!("{name} {c}°")).font(axis).color(color))
                    .a11y_hidden(),
            );
        }
    }
    // The points themselves: 16 pt knobs with a drag gesture each.
    for i in 0..s.curve.len() {
        let (px, py) = (
            graph_x(s.curve[i][0] as f32, w),
            graph_y(s.curve[i][1] as f32, h),
        );
        g = g.child(
            el().key(format!("point{i}"))
                .role("slider")
                .label(format!(
                    "Curve point {}: {} °C, {} %. Arrow keys edit temperature and duty, or drag.",
                    i + 1,
                    s.curve[i][0],
                    s.curve[i][1]
                ))
                .focusable(true)
                // Keyboard path onto the same clamped values the drag uses
                // (GPUI kept five slider pairs below the graph for this;
                // arrow keys on the focused point are the Rune equivalent
                // and cost no vertical space). Shift steps by 5.
                .on_key(move |s: &mut Panel, ev: &rune::KeyEvent, _tx: &mut Tx| {
                    let step = if ev.mods.shift { 5. } else { 1. };
                    let cur = s.curve[i];
                    let next = match ev.key {
                        rune::Key::Right => {
                            clamp_curve_point(&s.curve, i, cur[0] as f32 + step, cur[1] as f32)
                        }
                        rune::Key::Left => {
                            clamp_curve_point(&s.curve, i, cur[0] as f32 - step, cur[1] as f32)
                        }
                        rune::Key::Up => {
                            clamp_curve_point(&s.curve, i, cur[0] as f32, cur[1] as f32 + step)
                        }
                        rune::Key::Down => {
                            clamp_curve_point(&s.curve, i, cur[0] as f32, cur[1] as f32 - step)
                        }
                        _ => return false,
                    };
                    s.curve[i] = next;
                    s.touch_curve();
                    true
                })
                .size(16., 16.)
                // Keep the whole 16pt knob inside the drawn graph at any
                // size, even for a point hard against an edge.
                .absolute(
                    (px - 8.).clamp(0., (w - 16.).max(0.)),
                    (py - 8.).clamp(0., (h - 16.).max(0.)),
                )
                .radius(8.)
                .fill(theme::white())
                .border(3., theme::accent())
                .cursor(rune::Cursor::Pointer)
                .on_drag(
                    move |s: &mut Panel, d: &mut Drag, tx: &mut Tx| match d.phase {
                        Phase::Down => {
                            // Pack temp + duty into the one scratch float (both small).
                            s.curve_drag = Some(i);
                            d.data = s.curve[i][0] as f32 * 256. + s.curve[i][1] as f32;
                        }
                        Phase::Move => {
                            let start_t = (d.data / 256.).floor();
                            let start_d = d.data - start_t * 256.;
                            let nt = start_t + (d.x - d.start_x) / ((w - 2. * GRAPH_PAD) / 90.);
                            let nd = start_d - (d.y - d.start_y) / ((h - 2. * GRAPH_PAD) / 100.);
                            // Read the neighbours' current values, not a stale copy.
                            let cur = s.curve;
                            s.curve[i] = clamp_curve_point(&cur, i, nt, nd);
                            s.touch_curve();
                            tx.instant();
                        }
                        Phase::Up => {
                            s.curve_drag = None;
                            if d.cancelled() {
                                // Put the grabbed point back where the drag found it.
                                let start_t = (d.data / 256.).floor();
                                let start_d = d.data - start_t * 256.;
                                let cur = s.curve;
                                s.curve[i] = clamp_curve_point(&cur, i, start_t, start_d);
                                s.touch_curve();
                            }
                        }
                    },
                ),
        );
    }
    g
}

/// One fan's duty + rpm, as text plus a bar.
pub fn fan_gauge(label_text: &str, duty: Option<f32>, rpm: Option<f32>) -> El {
    col()
        .key(format!("gauge-{label_text}"))
        .gap(4.)
        .child(bar(
            &format!("{label_text} duty"),
            duty.map(|d| format!("{d:.0} %"))
                .unwrap_or_else(|| "—".into()),
            duty.unwrap_or(0.) / 100.,
            theme::accent(),
        ))
        .child(bar(
            &format!("{label_text} speed"),
            rpm.map(|r| format!("{r:.0} rpm"))
                .unwrap_or_else(|| "—".into()),
            (rpm.unwrap_or(0.) / 6000.).clamp(0., 1.),
            theme::ok(),
        ))
}

/// CPU/GPU temperature bars with the daemon ceiling as the scale.
pub fn temp_gauges(fan: &RawFanStatus) -> El {
    let max = fan.ceiling_c.max(100.) as f32;
    let cpu = fan.cpu_temp_c.map(|c| c as f32).unwrap_or(0.);
    let gpu = fan.gpu_temp_c.map(|c| c as f32).unwrap_or(0.);
    col()
        .key("temps")
        .gap(4.)
        .child(bar(
            "CPU",
            fan.cpu_temp_c
                .map(|c| format!("{c} °C"))
                .unwrap_or_else(|| "—".into()),
            cpu / max,
            if cpu >= max {
                theme::danger()
            } else {
                theme::warn()
            },
        ))
        .child(bar(
            "GPU",
            fan.gpu_temp_c
                .map(|c| format!("{c} °C"))
                .unwrap_or_else(|| "—".into()),
            gpu / max,
            if gpu >= max {
                theme::danger()
            } else {
                theme::warn()
            },
        ))
}

/// Sparkline of one history series, as a row of vertical mini-bars.
pub fn sparkline(key: &str, values: &[f32], max: f32, color: Color) -> El {
    let max = max.max(1.);
    let mut r = row().key(key.to_string()).gap(1.).h(28.).a11y_hidden();
    for (i, v) in values.iter().rev().take(48).rev().enumerate() {
        let h = 4. + 24. * (v / max).clamp(0., 1.);
        r = r.child(
            el().key(format!("b{i}"))
                .w(4.)
                .h(h)
                .radius(1.)
                .fill(color)
                .a11y_hidden(),
        );
    }
    r
}

#[allow(dead_code)]
fn _cx_used(cx: &Cx<Panel>) -> bool {
    cx.system_dark()
}

#[cfg(test)]
mod tests {
    use super::{graph_x, graph_y, legend_ink};
    use crate::theme;

    #[test]
    fn graph_coordinates_stay_inside_the_drawn_area() {
        // Extreme values at any graph size map inside [0, w] / [0, h], so a
        // point box can never land outside the graph (3840px regression).
        for w in [300., 600., 1850.] {
            for temp in [-50., 20., 65., 110., 999.] {
                let x = graph_x(temp, w);
                assert!((0. ..=w).contains(&x), "graph_x({temp}, {w}) = {x}");
            }
        }
        for h in [150., 240.] {
            for duty in [-10., 0., 55., 100., 250.] {
                let y = graph_y(duty, h);
                assert!((0. ..=h).contains(&y), "graph_y({duty}, {h}) = {y}");
            }
        }
        assert_eq!(graph_x(110., 500.), 490.);
        assert_eq!(graph_x(20., 500.), 10.);
    }

    #[test]
    fn white_at_full_brightness_gets_dark_legends() {
        // The exact case in the Lighting snapshot defect: #ffffff at 100%.
        assert_eq!(legend_ink(255, 255, 255, 1.0), theme::black());
    }

    #[test]
    fn saturated_and_dim_glows_keep_light_legends() {
        assert_eq!(legend_ink(0, 102, 255, 1.0), theme::white());
        assert_eq!(legend_ink(255, 255, 255, 0.0), theme::faint());
        // White but dimmed to a quarter: rendered cap is dark, light ink wins.
        assert_eq!(legend_ink(255, 255, 255, 0.25), theme::white());
    }
}
