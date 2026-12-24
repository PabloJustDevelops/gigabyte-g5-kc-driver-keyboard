//! The four views. Each renders from `Panel` state; actions call back into
//! Panel methods, which own the backend access.
//!
//! Everything is rune-kit components (`Button`, `Switch`, `TextInput`,
//! `SegmentedControl`) plus the bespoke widgets in `crate::widgets`.

use rune::tok::{self, type_};
use rune::{Cx, El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, SegmentedControl, SegmentedLook, Switch, TextInput};

use crate::backend::fan::FanMode;
use crate::panel::{Panel, View};
use crate::theme;
use crate::widgets::{self, bar, card};

// ---------------------------------------------------------------------------
// Shared pieces
// ---------------------------------------------------------------------------

/// Colour presets, as hex. The firmware takes one colour for the whole
/// keyboard, so there is no per-zone editor — just these plus hex entry.
const PRESETS: &[(&str, &str)] = &[
    ("red", "ff0000"),
    ("green", "00ff00"),
    ("blue", "0066ff"),
    ("white", "ffffff"),
    ("orange", "ff6600"),
    ("yellow", "ffe600"),
    ("purple", "9900ff"),
    ("pink", "ff0066"),
    ("cyan", "00ffee"),
];

fn preset_dots(s: &Panel) -> El {
    let mut r = row().key("presets").gap(8.).center_y();
    for (name, hex) in PRESETS {
        let selected = theme::hex_of(s.red as u8, s.green as u8, s.blue as u8) == *hex;
        let hex = *hex;
        r = r.child(
            el().key(format!("preset-{name}"))
                .role("radio")
                .label(format!("Preset {name}"))
                .checked(selected)
                .focusable(true)
                .size(24., 24.)
                .radius(12.)
                .fill(theme::glow(
                    u8::from_str_radix(&hex[0..2], 16).unwrap_or(0),
                    u8::from_str_radix(&hex[2..4], 16).unwrap_or(0),
                    u8::from_str_radix(&hex[4..6], 16).unwrap_or(0),
                ))
                .border(if selected { 2. } else { 1. }, theme::line_strong())
                .on_press(move |s: &mut Panel| s.apply_preset(hex)),
        );
    }
    r
}

fn action_row(label_text: &str, actions: Vec<El>) -> El {
    let mut r = row().key(format!("row-{label_text}")).gap(8.).center_y();
    for a in actions {
        r = r.child(a);
    }
    r
}

/// The stale-snapshot banner, shared by Home and Fans so a fossil reading
/// is labelled the same way on both views instead of looking live.
fn stale_banner(fan: &crate::backend::fan::RawFanStatus) -> El {
    row()
        .key("stale-banner")
        .gap(8.)
        .center_y()
        .child(
            el().key("stale-dot")
                .size(8., 8.)
                .radius(4.)
                .fill(theme::warn())
                .a11y_hidden(),
        )
        .child(widgets::body(format!(
            "stale reading — the daemon last wrote this {:.0}s ago; values below are not live",
            fan.age_s
        )))
}

/// Daemon/watchdog liveness line, shared by Home and Fans.
///
/// The daemon state is *derived at paint time*, never read from the
/// published JSON `daemon` bool (that field records who published the
/// snapshot, not whether it is still alive): a fresh snapshot means
/// the publisher was alive seconds ago, an aged one reads
/// stopped/stale even when the JSON says running. The watchdog state
/// is the live `systemctl is-active` result from the last poll.
fn fan_liveness(s: &Panel, fan: &crate::backend::fan::RawFanStatus) -> El {
    let daemon = if crate::panel::snapshot_is_stale(fan) {
        "stopped (stale snapshot)"
    } else {
        "running"
    };
    row().key("fan-liveness").child(widgets::meta(format!(
        "daemon: {} · snapshot {:.0}s old · watchdog: {}",
        daemon,
        fan.age_s,
        match s.watchdog {
            Some(true) => "running".to_string(),
            Some(false) => "not running — curves are not driven".to_string(),
            None => "unknown".to_string(),
        }
    )))
}

// ---------------------------------------------------------------------------
// Home — keyboard state at a glance
// ---------------------------------------------------------------------------

pub fn home(s: &Panel, _cx: &mut Cx<Panel>, bp: crate::layout::Breakpoint) -> El {
    let t = tok::theme(true);
    let k = theme::kit();
    let hex = theme::hex_of(s.red as u8, s.green as u8, s.blue as u8);
    let kbd_card = card(
        "Keyboard",
        if s.kbd.enabled {
            "on".into()
        } else {
            "off".into()
        },
        vec![
            row()
                .key("kbd-preview-row")
                .w_full()
                .justify_center()
                .child(widgets::keyboard_preview(
                    s.red as u8,
                    s.green as u8,
                    s.blue as u8,
                    s.brightness,
                    s.kbd.enabled,
                )),
            row()
                .key("kbd-meta")
                .gap(16.)
                .child(widgets::mono(
                    format!("#{hex}"),
                    theme::glow(s.red as u8, s.green as u8, s.blue as u8),
                ))
                .child(widgets::mono(
                    format!("{} %", s.kbd.brightness),
                    t.text_secondary,
                ))
                .child(widgets::meta(format!("backend: {}", s.kbd.backend))),
            action_row(
                "kbd-goto",
                vec![
                    Button::new("Lighting")
                        .variant(ButtonVariant::Contrast)
                        .on_press(|s: &mut Panel| s.view = View::Lighting)
                        .build(k),
                    Button::new("Profiles")
                        .variant(ButtonVariant::Ghost)
                        .on_press(|s: &mut Panel| s.view = View::Profiles)
                        .build(k),
                ],
            ),
        ],
    );

    let fan_card = match &s.fan {
        Some(fan) => {
            // Same stale labelling as Fans: Home telemetry is a snapshot
            // too, and must not present a fossil as live.
            let mut rows: Vec<El> = Vec::new();
            if crate::panel::snapshot_is_stale(fan) {
                rows.push(stale_banner(fan));
            }
            if let Some(e) = &s.fan_error {
                rows.push(widgets::meta(format!(
                    "refresh failed: {e} — showing the last reading"
                )));
            }
            rows.extend(fan.fans.iter().map(|f| {
                widgets::bar(
                    &f.label,
                    f.duty_pct
                        .map(|d| format!("{d}%"))
                        .unwrap_or_else(|| "—".into()),
                    f.duty_pct.unwrap_or(0) as f32 / 100.,
                    theme::accent(),
                )
            }));
            rows.push(fan_liveness(s, fan));
            rows.push(widgets::meta(format!(
                "CPU {} °C · GPU {} °C",
                fan.cpu_temp_c
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "—".into()),
                fan.gpu_temp_c
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "—".into()),
            )));
            rows.push(action_row(
                "fan-goto",
                vec![
                    Button::new("Fans")
                        .variant(ButtonVariant::Contrast)
                        .on_press(|s: &mut Panel| s.view = View::Fans)
                        .build(k),
                ],
            ));
            card("Fans", fan.mode.clone(), rows)
        }
        None => card(
            "Fans",
            "unavailable".into(),
            vec![
                widgets::body(
                    s.fan_error
                        .clone()
                        .unwrap_or_else(|| "no reading yet".into()),
                ),
                action_row(
                    "fan-goto",
                    vec![
                        Button::new("Fans")
                            .variant(ButtonVariant::Ghost)
                            .on_press(|s: &mut Panel| s.view = View::Fans)
                            .build(k),
                    ],
                ),
            ],
        ),
    };

    if bp.lanes() == 2 {
        // Wide windows: Keyboard and Fans side by side (GPUI two-lane
        // behaviour, restored). Cards keep their keys either way.
        row()
            .key("home")
            .gap(bp.gap())
            .child(kbd_card.grow(1.))
            .child(fan_card.grow(1.))
    } else {
        col()
            .key("home")
            .gap(bp.gap())
            .child(kbd_card)
            .child(fan_card)
    }
}

// ---------------------------------------------------------------------------
// Lighting — colour · brightness · effects
// ---------------------------------------------------------------------------

pub fn lighting(s: &Panel, cx: &mut Cx<Panel>) -> El {
    let t = tok::theme(true);
    let k = theme::kit();
    let speed = s.effect_speed;
    col()
        .key("lighting")
        .gap(12.)
        .child(card(
            "Colour",
            format!("#{}", theme::hex_of(s.red as u8, s.green as u8, s.blue as u8)),
            {
                let preview = widgets::keyboard_preview(
                    s.red as u8,
                    s.green as u8,
                    s.blue as u8,
                    s.brightness,
                    s.kbd.enabled,
                );
                let controls: Vec<El> = vec![
                    preset_dots(s),
                    row()
                        .key("hex-row")
                        .gap(8.)
                        .center_y()
                        .child(
                            TextInput::new(&s.hex_edit)
                                .placeholder("rrggbb")
                                .label("Hex colour")
                                .width(Some(160.))
                                .on_edit(|s: &mut Panel| &mut s.hex_edit)
                                .on_key(|s: &mut Panel, ev: &rune::KeyEvent, _: &mut rune::Tx| {
                                    if ev.key == rune::Key::Enter {
                                        s.apply_hex();
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .build(k),
                        )
                        .child(
                            Button::new("Apply")
                                .variant(ButtonVariant::Contrast)
                                .on_press(|s: &mut Panel| s.apply_hex())
                                .build(k),
                        ),
                    widgets::slider(
                        s.red, "red", "Red", 0., 255., 1.,
                        |v| format!("{v:.0}"),
                        |s: &Panel| s.red,
                        |s: &mut Panel, v| s.set_channel_live(0, v),
                        |s: &mut Panel| s.commit_color(),
                    ),
                    widgets::slider(
                        s.green, "green", "Green", 0., 255., 1.,
                        |v| format!("{v:.0}"),
                        |s: &Panel| s.green,
                        |s: &mut Panel, v| s.set_channel_live(1, v),
                        |s: &mut Panel| s.commit_color(),
                    ),
                    widgets::slider(
                        s.blue, "blue", "Blue", 0., 255., 1.,
                        |v| format!("{v:.0}"),
                        |s: &Panel| s.blue,
                        |s: &mut Panel, v| s.set_channel_live(2, v),
                        |s: &mut Panel| s.commit_color(),
                    ),
                ];
                let bp = crate::layout::Breakpoint::of(cx.window_size().0);
                if bp != crate::layout::Breakpoint::Wide {
                    // Below wide the preview (~577pt) plus the slider rows
                    // (~400pt) do not fit side by side: at 800px the red
                    // slider was measured clipped at x=944. Stack instead,
                    // preview centred, controls full width below it.
                    let centred = row()
                        .key("kbd-preview-row")
                        .w_full()
                        .justify_center()
                        .child(preview);
                    let mut v = vec![centred];
                    v.extend(controls);
                    v
                } else {
                    // The preview is ~577pt wide; at the shipped 1040 width
                    // the RGB controls fit to its right, so the card's
                    // right half is no longer empty.
                    let mut right = col().key("colour-controls").gap(12.).grow(1.);
                    for c in controls {
                        right = right.child(c);
                    }
                    vec![row()
                        .key("colour-row")
                        .gap(16.)
                        .child(preview)
                        .child(right)]
                }
            },
        ))
        .child(card(
            "Brightness",
            format!("{} %", s.brightness as u8),
            vec![widgets::slider(
                s.brightness,
                "brightness",
                "Brightness",
                0.,
                100.,
                1.,
                |v| format!("{v:.0} %"),
                |s: &Panel| s.brightness,
                |s: &mut Panel, v| s.set_brightness_live(v),
                |s: &mut Panel| s.commit_brightness(),
            )],
        ))
        .child(card(
            "Effects",
            s.effect_mode.unwrap_or("static").into(),
            vec![
                widgets::body(
                    "Host-driven animations: the firmware has no effect modes, so the panel streams them.",
                ),
                action_row(
                    "effects",
                    vec![
                        Button::new("Breathe")
                            .variant(if s.effect_mode == Some("breathe") {
                                ButtonVariant::Contrast
                            } else {
                                ButtonVariant::Ghost
                            })
                            .on_press(|s: &mut Panel| s.start_effect("breathe"))
                            .build(k),
                        Button::new("Cycle")
                            .variant(if s.effect_mode == Some("cycle") {
                                ButtonVariant::Contrast
                            } else {
                                ButtonVariant::Ghost
                            })
                            .on_press(|s: &mut Panel| s.start_effect("cycle"))
                            .build(k),
                        Button::new("Stop")
                            .variant(ButtonVariant::Outline)
                            .on_press(|s: &mut Panel| s.stop_effect())
                            .build(k),
                    ],
                ),
                widgets::slider(
                    speed,
                    "speed",
                    "Speed",
                    1.,
                    10.,
                    1.,
                    |v| format!("{v:.0}"),
                    |s: &Panel| s.effect_speed,
                    |s: &mut Panel, v| s.effect_speed = v.clamp(1., 10.),
                    // GPUI reapplies the running effect on release
                    // (0589e46 panel.rs): the speed only matters to the
                    // host-driven effect once it is re-sent.
                    |s: &mut Panel| {
                        if let Some(m) = s.effect_mode {
                            s.start_effect(m);
                        }
                    },
                ),
            ],
        ))
        .child(
            row()
                .key("power-card-row")
                .gap(8.)
                .center_y()
                .child(
                    Switch::new(s.kbd.enabled)
                        .label("Keyboard enabled")
                        .on_toggle(|s: &mut Panel| s.toggle_power())
                        .build(k),
                )
                .child(
                    text(if s.kbd.enabled { "Enabled" } else { "Disabled" }.to_string())
                        .font(type_::BODY)
                        .color(t.text),
                ),
        )
}

// ---------------------------------------------------------------------------
// Profiles — saved colour sets
// ---------------------------------------------------------------------------

pub fn profiles(s: &Panel, _cx: &mut Cx<Panel>) -> El {
    let k = theme::kit();
    let mut children = vec![
        row()
            .key("save-row")
            .gap(8.)
            .center_y()
            .child(
                TextInput::new(&s.profile_name)
                    .placeholder("name")
                    .label("Profile name")
                    .width(Some(200.))
                    .on_edit(|s: &mut Panel| &mut s.profile_name)
                    .build(k),
            )
            .child(
                Button::new("Save current")
                    .variant(ButtonVariant::Contrast)
                    .on_press(|s: &mut Panel| s.save_profile())
                    .build(k),
            ),
    ];
    if s.profiles.is_empty() {
        children.push(widgets::body(
            "No saved profiles yet — name the current colour above.",
        ));
    }
    for profile in &s.profiles {
        let apply = profile.name.clone();
        let delete = profile.name.clone();
        // Fields come from the one TSV parse in panel::parse_profile_line;
        // the name may contain spaces and is passed back to the CLI alone.
        let mut fields = row()
            .key(format!("profile-fields-{}", profile.name))
            .gap(12.)
            .center_y()
            .child(widgets::mono(profile.name.clone(), theme::text()));
        if let Some((r, g, b)) = theme::parse_hex(&profile.hex) {
            fields = fields
                .child(
                    el().key("profile-swatch")
                        .size(12., 12.)
                        .radius(3.)
                        .fill(theme::glow(r, g, b))
                        .border(1., theme::line_strong())
                        .a11y_hidden(),
                )
                .child(widgets::mono(format!("#{}", profile.hex), theme::text()));
        }
        if !profile.brightness.is_empty() {
            fields = fields.child(widgets::mono(profile.brightness.clone(), theme::muted()));
        }
        if let Some(on) = profile.on {
            fields = fields.child(widgets::meta(if on {
                "on".to_string()
            } else {
                "off".to_string()
            }));
        }
        children.push(
            row()
                .key(format!("profile-{}", profile.name))
                .gap(8.)
                .center_y()
                .justify_between()
                .w_full()
                .child(fields)
                .child(
                    row()
                        .key("profile-actions")
                        .gap(8.)
                        .child(
                            Button::new("Apply")
                                .variant(ButtonVariant::Contrast)
                                .on_press(move |s: &mut Panel| s.apply_profile(&apply))
                                .build(k),
                        )
                        .child(
                            Button::new("Delete")
                                .variant(ButtonVariant::Ghost)
                                .on_press(move |s: &mut Panel| s.delete_profile(&delete))
                                .build(k),
                        ),
                ),
        );
    }
    col().key("profiles").gap(12.).child(card(
        "Profiles",
        format!("{} saved", s.profiles.len()),
        children,
    ))
}

// ---------------------------------------------------------------------------
// Fans — modes, duty and curve
// ---------------------------------------------------------------------------

pub fn fans(s: &Panel, cx: &mut Cx<Panel>) -> El {
    let t = tok::theme(true);
    let k = theme::kit();
    let Some(fan) = &s.fan else {
        return col().key("fans").gap(12.).child(card(
            "Fans",
            "unavailable".into(),
            vec![widgets::body(s.fan_error.clone().unwrap_or_else(|| {
                "no reading yet — is g5fan installed?".into()
            }))],
        ));
    };

    let current = FanMode::from_status(&fan.mode);
    let labels: Vec<String> = FanMode::UI_MODES
        .iter()
        .map(|m| m.label().to_string())
        .collect();
    let selected = current.and_then(|c| FanMode::UI_MODES.iter().position(|m| *m == c));
    // Setpoint vs reading: the slider is what *you* ask for; the Live card
    // below is what the daemon reports. When the live mode is Manual (not
    // one of the five selector modes) say so next to the slider, and seed
    // already reflects the daemon's manual_duty (Panel::init).
    let reading: Vec<String> = fan
        .fans
        .iter()
        .map(|f| match f.duty_pct {
            Some(d) => format!("{} {}%", f.label, d),
            None => format!("{} —", f.label),
        })
        .collect();
    let mut mode_children = vec![
        SegmentedControl::new(&labels, selected)
            .label("Fan mode")
            // New upstream look (#11577): recessed groove, lifted pill.
            .look(SegmentedLook::recessed(k))
            .width(None)
            .on_pick(|s: &mut Panel, i: usize, _: &mut rune::Tx| {
                let m = FanMode::UI_MODES[i];
                s.set_fan_mode(m);
            })
            .build(k),
        widgets::meta(
            "Auto and turbo write the duty once; silent, maxq and custom are curves the watchdog drives.",
        ),
        widgets::slider(
            s.duty,
            "duty",
            "Manual duty",
            0.,
            100.,
            1.,
            |v| format!("{v:.0} %"),
            |s: &Panel| s.duty,
            |s: &mut Panel, v| s.duty = v.clamp(0., 100.),
            |s: &mut Panel| s.apply_manual(),
        ),
        widgets::meta(format!(
            "setpoint {} % · reading now: {}",
            s.duty as u8,
            reading.join(" · ")
        )),
    ];
    if selected.is_none() {
        mode_children.push(widgets::meta(format!(
            "current mode '{}' is not in the selector above — the slider is its setpoint.",
            fan.mode
        )));
    }
    let mode_card = card(
        "Mode",
        current
            .map(|m| m.label().into())
            .unwrap_or_else(|| fan.mode.clone()),
        mode_children,
    );

    let mut gauges: Vec<El> = Vec::new();
    if crate::panel::snapshot_is_stale(fan) {
        gauges.push(stale_banner(fan));
    }
    if let Some(e) = &s.fan_error {
        gauges.push(widgets::meta(format!(
            "refresh failed: {e} — showing the last reading"
        )));
    }
    gauges.push(fan_liveness(s, fan));
    for (i, f) in fan.fans.iter().enumerate() {
        gauges.push(widgets::fan_gauge(
            &f.label,
            f.duty_pct.map(|d| d as f32),
            f.rpm.map(|r| r as f32),
        ));
        // Sparkline only once there is a trend to show (>= 6 samples at the
        // 3 s poll), and aligned under the gauge bars (label 92 + gap 12).
        // With one seeded sample it read as two stray green ticks.
        let series = s.history.rpm(i);
        if series.len() >= 6 {
            gauges.push(
                row()
                    .key(format!("spark-row-{i}"))
                    .gap(12.)
                    .child(el().key("spark-spacer").w(104.).a11y_hidden())
                    .child(widgets::sparkline(
                        &format!("spark-{i}"),
                        &series,
                        6000.,
                        theme::ok(),
                    )),
            );
        }
    }
    gauges.push(widgets::temp_gauges(fan));
    gauges.push(bar(
        "daemon duty",
        fan.fans
            .first()
            .and_then(|f| f.duty_pct)
            .map(|d| format!("{d} %"))
            .unwrap_or_else(|| "—".into()),
        fan.fans.first().and_then(|f| f.duty_pct).unwrap_or(0) as f32 / 100.,
        theme::accent(),
    ));
    let live = card("Live", "duty · rpm · temp".into(), gauges);

    // Layout by size. Short window (the shipped 1040x680): Live and Curve
    // side by side so the whole curve editor incl. "Save and use" fits
    // without scrolling. Tall window: stacked, and the graph takes the
    // full content width instead of 460 of ~984px.
    let (win_w, win_h) = cx.window_size();
    let bp = crate::layout::Breakpoint::of(win_w);
    // The content column is capped on wide windows (`content_max_w` in
    // panel::view), so the usable width is the cap, not the window: at
    // 3840px the uncapped width sized the graph at ~1850pt inside a
    // ~600pt lane and point 5 landed at x≈2003, outside the drawn area.
    let outer_w = bp.content_max_w().map_or(win_w, |cap| cap.min(win_w));
    let content_w = (outer_w - 2. * bp.gutter() - 24.).max(320.);
    // Side by side only when both cards genuinely fit: at 720px wide the
    // two half cards (and the curve inside) overflowed the window edge.
    let parallel = win_h < 950. && win_w >= 1000.;
    // The graph must fit its card's inner width (card padding 12pt a side)
    // in both layouts, at any window size.
    let (graph_w, graph_h) = if parallel {
        (((content_w - 12.) / 2. - 24.).max(300.), 150.)
    } else {
        ((content_w - 24.).max(300.), 240.)
    };
    let readout =
        row()
            .key("curve-readout")
            .gap(8.)
            .children(s.curve.iter().enumerate().map(|(i, p)| {
                widgets::mono(format!("P{} {}°C {}%", i + 1, p[0], p[1]), t.text_secondary)
            }));
    let mut curve_children = vec![
        widgets::curve_graph(s, graph_w, if parallel { 150. } else { graph_h }),
        readout,
        widgets::meta(
            "vertical rules: CPU (amber) and GPU (blue) live temperatures; X = °C, Y = duty %.",
        ),
    ];
    if !fan.presets.is_empty() {
        let mut presets = row().key("curve-presets").gap(8.).center_y();
        presets = presets.child(widgets::meta("load:"));
        for name in fan.presets.keys() {
            let load = name.clone();
            presets = presets.child(
                Button::new(load.clone())
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |s: &mut Panel| {
                        if let Some(points) =
                            s.fan.as_ref().and_then(|f| f.presets.get(&load)).cloned()
                        {
                            for (i, p) in points.iter().take(5).enumerate() {
                                s.curve[i] = [p[0].min(110), p[1].min(100)];
                            }
                            s.touch_curve();
                            s.err = None;
                        }
                    })
                    .build(k),
            );
        }
        curve_children.push(presets);
    }
    if s.curve_dirty {
        curve_children.push(widgets::meta(
            "unsaved changes — apply writes them to the daemon.",
        ));
    }
    curve_children.push(action_row(
        "curve-apply",
        vec![
            Button::new("Save and use")
                .variant(ButtonVariant::Contrast)
                .on_press(|s: &mut Panel| s.apply_curve())
                .build(k),
        ],
    ));
    let curve_card = card("Curve", "temp °C → duty %".into(), curve_children);

    if parallel {
        col().key("fans").gap(12.).child(mode_card).child(
            row()
                .key("fans-row")
                .gap(12.)
                .child(live.grow(1.))
                .child(curve_card.grow(1.)),
        )
    } else {
        col()
            .key("fans")
            .gap(12.)
            .child(mode_card)
            .child(live)
            .child(curve_card)
    }
}
