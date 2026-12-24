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
    text(s.into().to_uppercase()).font(type_::SECTION).color(theme::faint())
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
    let mut inner = col().key("card-body").gap(8.).pt(12.).pr(12.).pb(12.).pl(12.);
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
    let (w, h, k, bar) = (220.0, 22.0, 16.0, 4.0);
    let travel = w - k;
    let frac = ((value - min) / (max - min)).clamp(0., 1.);
    let to_value = move |x: f32| ((x - k / 2.0) / travel).clamp(min, max);

    let get2 = get.clone();
    let set2 = set.clone();
    let commit2 = commit.clone();
    let commit3 = commit.clone();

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
            el()
                .key("slider")
                .role("slider")
                .label(label_text.to_string())
                .range_value(f64::from(value), f64::from(min), f64::from(max))
                .range_step(f64::from(step))
                .on_step(move |s: &mut Panel, steps: i32, _: &mut Tx| {
                    let v = get2(s);
                    let nv = (v + steps as f32 * step).clamp(min, max);
                    set2(s, nv);
                    commit2(s);
                })
                .size(w, h)
                .motion(tok::motion::SNAPPY)
                .on_drag(move |s: &mut Panel, d: &mut Drag, tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        d.data = get(s);
                        let knob = k / 2.0 + (d.data - min) / (max - min) * travel;
                        if (d.x - knob).abs() > k / 2.0 + 2.0 {
                            // Clicked the track: jump there.
                            set(s, to_value(d.x));
                        }
                    }
                    Phase::Move => {
                        let start_knob =
                            k / 2.0 + (d.data - min) / (max - min) * travel;
                        let grab = if (d.start_x - start_knob).abs() <= k / 2.0 + 2.0 {
                            d.start_x - start_knob
                        } else {
                            0.0
                        };
                        set(s, to_value(d.x - grab));
                        tx.instant();
                    }
                    Phase::Up => {
                        if d.cancelled() {
                            set(s, d.data);
                        } else {
                            commit3(s);
                        }
                    }
                })
                .child(
                    el()
                        .key("track")
                        .size(w, bar)
                        .absolute(0.0, (h - bar) / 2.0)
                        .radius(bar / 2.0)
                        .fill(t.control_off)
                        .a11y_hidden(),
                )
                .child(
                    el()
                        .key("fill")
                        .size(k / 2.0 + frac * travel, bar)
                        .absolute(0.0, (h - bar) / 2.0)
                        .radius(bar / 2.0)
                        .fill(theme::accent())
                        .a11y_hidden(),
                )
                .child(
                    el()
                        .key("knob")
                        .size(k, k)
                        .absolute(frac * travel, (h - k) / 2.0)
                        .radius(k / 2.0)
                        .fill(t.knob)
                        .shadow(1.0, 3.0, t.knob_shadow)
                        .a11y_hidden(),
                ),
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
            el()
                .key("track")
                .size(w, h)
                .radius(h / 2.)
                .fill(t.control_track)
                .child(
                    el()
                        .key("fill")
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
pub fn keyboard_preview(red: u8, green: u8, blue: u8, brightness: f32, enabled: bool) -> El {
    let t = tok::theme(true);
    let glow = theme::glow(red, green, blue);
    let alpha = if enabled { brightness.clamp(0., 100.) / 100. } else { 0. };
    let lit = alpha > 0.02;
    // Cap labels stay legible with or without the glow: bright ink over the
    // colour, muted ink over the bare cap.
    let ink = if lit { theme::white() } else { theme::faint() };
    let cap = |key: &str, label: &str, w_units: f32, h: f32| {
        let w = w_units * 30.;
        let legend_style =
            rune::TextStyle::new(if h < 28. { 8.5 } else { 10.5 }, 600.);
        el()
            .key(format!("k-{key}"))
            .size(w, h)
            .radius(6.)
            .fill(theme::panel2())
            .border(1., theme::line())
            .child(
                el()
                    .key("glow")
                    .size(w, h)
                    .absolute(0., 0.)
                    .radius(6.)
                    .fill(glow.alpha(alpha * 0.85))
                    .a11y_hidden(),
            )
            .child(
                el()
                    .key("legend")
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
        .label(format!("Keyboard preview #{}", theme::hex_of(red, green, blue)))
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

const GRAPH_W: f32 = 460.;
const GRAPH_H: f32 = 180.;
const GRAPH_PAD: f32 = 10.;

fn graph_x(temp: f32) -> f32 {
    GRAPH_PAD + (temp.clamp(20., 110.) - 20.) / 90. * (GRAPH_W - 2. * GRAPH_PAD)
}

fn graph_y(duty: f32) -> f32 {
    GRAPH_PAD + (1. - duty.clamp(0., 100.) / 100.) * (GRAPH_H - 2. * GRAPH_PAD)
}

/// The curve as a graph of five draggable points, with the live CPU/GPU
/// temperatures marked as vertical rules. Points drag with clamped motion
/// (`clamp_curve_point`), so a drag can never propose an illegal curve.
pub fn curve_graph(s: &Panel) -> El {
    let mut g = el()
        .key("graph")
        .role("img")
        .label("Fan curve graph. Drag a point to reshape it.")
        .size(GRAPH_W, GRAPH_H)
        .radius(8.)
        .fill(theme::field())
        .border(1., theme::line());
    // Axis captions: temperatures down the left, duties up the right.
    let axis = rune::TextStyle::new(8.5, 600.);
    for (caption, ax, ay) in [
        ("110°", 2., 0.),
        ("20°", 2., GRAPH_H - 11.),
        ("100%", GRAPH_W - 30., 0.),
        ("0%", GRAPH_W - 20., GRAPH_H - 11.),
    ] {
        g = g.child(
            el()
                .key(format!("axis-{caption}"))
                .absolute(ax, ay)
                .child(text(caption.to_string()).font(axis).color(theme::faint()))
                .a11y_hidden(),
        );
    }
    // Gridlines every 20 °C / 25 %.
    for temp in [20., 40., 60., 80., 100., 110.] {
        let x = graph_x(temp);
        g = g.child(
            el()
                .key(format!("grid-t{temp}"))
                .size(1., GRAPH_H)
                .absolute(x, 0.)
                .fill(theme::line())
                .a11y_hidden(),
        );
    }
    for duty in [0., 25., 50., 75., 100.] {
        let y = graph_y(duty);
        g = g.child(
            el()
                .key(format!("grid-d{duty}"))
                .size(GRAPH_W, 1.)
                .absolute(0., y)
                .fill(theme::line())
                .a11y_hidden(),
        );
    }
    // Segments between neighbours, as thin rotated bars.
    for i in 0..s.curve.len().saturating_sub(1) {
        let (x0, y0) = (graph_x(s.curve[i][0] as f32), graph_y(s.curve[i][1] as f32));
        let (x1, y1) = (graph_x(s.curve[i + 1][0] as f32), graph_y(s.curve[i + 1][1] as f32));
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = dx.hypot(dy);
        if len < 1. {
            continue;
        }
        g = g.child(
            el()
                .key(format!("seg{i}"))
                .size(len, 2.)
                .absolute((x0 + x1) / 2. - len / 2., (y0 + y1) / 2. - 1.)
                .radius(1.)
                .fill(theme::accent())
                .rotate(dy.atan2(dx))
                .a11y_hidden(),
        );
    }
    // Live temperature rules.
    for (i, temp) in [s.fan.as_ref().and_then(|f| f.cpu_temp_c), s.fan.as_ref().and_then(|f| f.gpu_temp_c)]
        .into_iter()
        .enumerate()
    {
        if let Some(c) = temp {
            let x = graph_x(c as f32);
            g = g.child(
                el()
                    .key(format!("live-t{i}"))
                    .size(1., GRAPH_H)
                    .absolute(x, 0.)
                    .fill(theme::warn())
                    .a11y_hidden(),
            );
        }
    }
    // The points themselves: 16 pt knobs with a drag gesture each.
    for i in 0..s.curve.len() {
        let (px, py) = (graph_x(s.curve[i][0] as f32), graph_y(s.curve[i][1] as f32));
        g = g.child(
            el()
                .key(format!("point{i}"))
                .role("slider")
                .label(format!("Curve point {}: {} °C, {} %", i + 1, s.curve[i][0], s.curve[i][1]))
                .focusable(true)
                .size(16., 16.)
                .absolute(px - 8., py - 8.)
                .radius(8.)
                .fill(theme::white())
                .border(3., theme::accent())
                .cursor(rune::Cursor::Pointer)
                .on_drag(move |s: &mut Panel, d: &mut Drag, tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        // Pack temp + duty into the one scratch float (both small).
                        s.curve_drag = Some(i);
                        d.data = s.curve[i][0] as f32 * 256. + s.curve[i][1] as f32;
                    }
                    Phase::Move => {
                        let start_t = (d.data / 256.).floor();
                        let start_d = d.data - start_t * 256.;
                        let nt = start_t + (d.x - d.start_x) / ((GRAPH_W - 2. * GRAPH_PAD) / 90.);
                        let nd = start_d - (d.y - d.start_y) / ((GRAPH_H - 2. * GRAPH_PAD) / 100.);
                        // Read the neighbours' current values, not a stale copy.
                        let cur = s.curve;
                        s.curve[i] = clamp_curve_point(&cur, i, nt, nd);
                        s.curve_dirty = true;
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
                        }
                    }
                }),
        );
    }
    g
}

/// One fan's duty + rpm, as text plus a bar.
pub fn fan_gauge(label_text: &str, duty: Option<f32>, rpm: Option<f32>) -> El {
    col().key(format!("gauge-{label_text}")).gap(4.).child(bar(
        &format!("{label_text} duty"),
        duty.map(|d| format!("{d:.0} %")).unwrap_or_else(|| "—".into()),
        duty.unwrap_or(0.) / 100.,
        theme::accent(),
    ))
    .child(bar(
        &format!("{label_text} speed"),
        rpm.map(|r| format!("{r:.0} rpm")).unwrap_or_else(|| "—".into()),
        (rpm.unwrap_or(0.) / 6000.).clamp(0., 1.),
        theme::ok(),
    ))
}

/// CPU/GPU temperature bars with the daemon ceiling as the scale.
pub fn temp_gauges(fan: &RawFanStatus) -> El {
    let max = fan.ceiling_c.max(100.) as f32;
    let cpu = fan.cpu_temp_c.map(|c| c as f32).unwrap_or(0.);
    let gpu = fan.gpu_temp_c.map(|c| c as f32).unwrap_or(0.);
    col().key("temps").gap(4.).child(bar(
        "CPU",
        fan.cpu_temp_c.map(|c| format!("{c} °C")).unwrap_or_else(|| "—".into()),
        cpu / max,
        if cpu >= max { theme::danger() } else { theme::warn() },
    ))
    .child(bar(
        "GPU",
        fan.gpu_temp_c.map(|c| format!("{c} °C")).unwrap_or_else(|| "—".into()),
        gpu / max,
        if gpu >= max { theme::danger() } else { theme::warn() },
    ))
}

/// Sparkline of one history series, as a row of vertical mini-bars.
pub fn sparkline(key: &str, values: &[f32], max: f32, color: Color) -> El {
    let max = max.max(1.);
    let mut r = row().key(key.to_string()).gap(1.).h(28.).a11y_hidden();
    for (i, v) in values.iter().rev().take(48).rev().enumerate() {
        let h = 4. + 24. * (v / max).clamp(0., 1.);
        r = r.child(
            el()
                .key(format!("b{i}"))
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
