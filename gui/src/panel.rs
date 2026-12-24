//! The root view: navigation, shared state, and the async plumbing that keeps
//! everything fresh without ever blocking the UI thread.
//!
//! Rune edition: `Panel` is plain data. The view is a pure function of it, and
//! every control mutates it through `on_press` / `on_drag` handlers that run
//! between frames. Periodic hardware polling hangs off `AppSpec::poll`, which
//! the runtime calls every frame with the clock — the panel re-reads the
//! keyboard every second and the fan snapshot every three.

use rune::tok::{self, type_};
use rune::{Color, Cx, El, ScrollSpec, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Switch};

use crate::backend::{
    self,
    fan::{FanMode, RawFanStatus},
    kbd::{self, KbState},
};
use crate::layout::Breakpoint;
use crate::motion;
use crate::theme;
use crate::views;

// The curve type is the daemon's own (`[temperature °C, duty %]`), not a panel
// invention: the editor hands the same values to `g5fan curve set` that the
// validator in `g5core` checked.
use g5core::Point;

// ---------------------------------------------------------------------------
// History — the readings behind the gauges
// ---------------------------------------------------------------------------

/// One poll's worth of readings.
#[derive(Clone, Debug, Default)]
pub struct Sample {
    /// duty %, one per fan, in the order `g5fan` reports them
    pub duty: Vec<f32>,
    pub rpm: Vec<f32>,
    pub cpu_c: Option<f32>,
    pub gpu_c: Option<f32>,
}

/// A short ring of recent samples.
///
/// The panel polls the fan daemon every three seconds, so a gauge that shows
/// only the current number steps like a clock. With a ring behind it the same
/// number reads as a trend, and the sparkline costs nothing but this buffer.
#[derive(Debug)]
pub struct History {
    samples: std::collections::VecDeque<Sample>,
    cap: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

impl History {
    /// 48 samples is two and a half minutes at the poll interval: long enough
    /// to see a curve, short enough that the sparkline still reads as "now".
    pub const CAP: usize = 48;

    pub fn new() -> Self {
        Self {
            samples: std::collections::VecDeque::with_capacity(Self::CAP),
            cap: Self::CAP,
        }
    }

    pub fn record(&mut self, fan: &RawFanStatus) {
        let sample = Sample {
            duty: fan
                .fans
                .iter()
                .map(|f| f.duty_pct.unwrap_or(0) as f32)
                .collect(),
            rpm: fan.fans.iter().map(|f| f.rpm.unwrap_or(0) as f32).collect(),
            cpu_c: fan.cpu_temp_c.map(|t| t as f32),
            gpu_c: fan.gpu_temp_c.map(|t| t as f32),
        };
        if self.samples.len() == self.cap {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// One series out of the ring, oldest first. `f` picks which reading of
    /// each sample; samples where it is missing are dropped, so a temperature
    /// that the daemon did not report does not become a zero on the graph.
    pub fn series<T>(&self, f: impl Fn(&Sample) -> Option<T>) -> Vec<T> {
        self.samples.iter().filter_map(f).collect()
    }

    /// Fan `index`'s rpm over time.
    pub fn rpm(&self, index: usize) -> Vec<f32> {
        self.series(|s| s.rpm.get(index).copied())
    }

    /// Temperature `index` (0 = CPU, 1 = GPU) over time.
    pub fn temp(&self, index: usize) -> Vec<f32> {
        self.series(|s| if index == 0 { s.cpu_c } else { s.gpu_c })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panel is expensive to build in a unit test (it reads the hardware), so
    /// the clamping is tested as the free function it is.
    use super::clamp_curve_point as clamp;

    #[test]
    fn a_point_cannot_be_dragged_past_its_neighbours() {
        let curve = [[50, 25], [65, 40], [75, 60], [85, 80], [95, 100]];
        // Dragging the middle point far to the left stops one degree above its
        // predecessor; the same drag upward stops at the duty of the point to
        // its right, because duty may not fall as the curve heats — the two
        // bounds belong to the same drag, not to two different ones.
        assert_eq!(clamp(&curve, 2, 10., 90.), [66, 80]);
        // And the other way: one degree below its successor's temperature, no
        // lower than its predecessor's duty.
        assert_eq!(clamp(&curve, 2, 200., 10.), [84, 40]);
    }

    #[test]
    fn duty_never_falls_as_the_curve_heats() {
        let curve = [[50, 25], [65, 40], [75, 60], [85, 80], [95, 100]];
        // Pulling the last point's duty down stops at its predecessor's.
        assert_eq!(clamp(&curve, 4, 95., 0.), [95, 80]);
        // The first point has no predecessor, so only the absolute bounds apply.
        assert_eq!(clamp(&curve, 0, -50., -50.), [20, 0]);
        assert_eq!(clamp(&curve, 4, 500., 500.), [110, 100]);
    }

    #[test]
    fn every_clamped_point_survives_the_validators() {
        let mut curve = [[50, 25], [65, 40], [75, 60], [85, 80], [95, 100]];
        // Drag each point hard in each direction: whatever the pointer does, the
        // curve the CLI would be handed has to stay legal.
        for i in 0..curve.len() {
            for (temp, duty) in [(0., 0.), (200., 100.), (10., 90.), (200., 0.)] {
                curve[i] = clamp(&curve, i, temp, duty);
                assert_eq!(
                    crate::backend::fan::curve_problem(&curve),
                    None,
                    "point {i} dragged to {temp}/{duty} broke the curve"
                );
            }
        }
    }

    fn snapshot(duty: u8, rpm: u32, cpu: i32) -> RawFanStatus {
        serde_json::from_str(&format!(
            r#"{{"mode":"auto","backend":"ec","driver":true,"manual_duty":null,
                 "curve":null,"custom_curve":[],"presets":{{}},
                 "fans":[{{"label":"CPU","duty_pct":{duty},"rpm":{rpm}}},
                         {{"label":"GPU","duty_pct":{duty},"rpm":{rpm}}}],
                 "cpu_temp_c":{cpu},"gpu_temp_c":40,"ceiling_c":100,
                 "daemon":true,"age_s":1,"stale":false}}"#
        ))
        .expect("snapshot parses")
    }

    #[test]
    fn the_ring_keeps_only_the_last_window() {
        let mut history = History::new();
        for i in 0..History::CAP + 10 {
            history.record(&snapshot(50, 1000 + i as u32, 50));
        }
        assert_eq!(history.len(), History::CAP);
        // Oldest first: the ring dropped the first ten readings.
        assert_eq!(history.rpm(0).first().copied(), Some((1000 + 10) as f32));
        assert_eq!(
            history.rpm(0).last().copied(),
            Some((1000 + History::CAP + 9) as f32)
        );
    }

    #[test]
    fn every_fan_gets_its_own_series() {
        let mut history = History::new();
        history.record(&snapshot(30, 1200, 45));
        history.record(&snapshot(80, 4800, 61));
        assert_eq!(history.rpm(0), vec![1200., 4800.]);
        assert_eq!(history.temp(0), vec![45., 61.]);
        assert_eq!(history.temp(1), vec![40., 40.]);
    }
}

// ---------------------------------------------------------------------------
// Views
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Home,
    Lighting,
    Profiles,
    Fans,
}

impl View {
    pub fn title(self) -> &'static str {
        match self {
            View::Home => "Overview",
            View::Lighting => "Lighting",
            View::Profiles => "Profiles",
            View::Fans => "Fans",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            View::Home => "keyboard state at a glance",
            View::Lighting => "colour · brightness · effects",
            View::Profiles => "saved colour sets",
            View::Fans => "fan modes, duty and curve",
        }
    }

    pub const ALL: [View; 4] = [View::Home, View::Lighting, View::Profiles, View::Fans];
}

// ---------------------------------------------------------------------------
// Panel state
// ---------------------------------------------------------------------------

pub struct Panel {
    pub view: View,

    // keyboard state (polled every second)
    pub kbd: KbState,
    pub brightness: f32,
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub effect_speed: f32,
    /// the effect the panel started ("breathe" / "cycle"), if running
    pub effect_mode: Option<&'static str>,

    // hex + profile entries
    pub hex_edit: TextEdit,
    pub profile_name: TextEdit,
    pub profiles: Vec<String>,

    // fans
    pub fan: Option<RawFanStatus>,
    pub fan_error: Option<String>,
    pub watchdog: Option<bool>,
    /// Readings behind the gauges, fed by the same poll that sets `fan`.
    pub history: History,
    pub duty: f32,
    /// curve editor points, 5 × (temp °C, duty %)
    pub curve: [Point; 5],
    pub curve_dirty: bool,
    /// Which curve point the pointer is dragging on the graph, if any.
    pub curve_drag: Option<usize>,

    /// transient error from the last action, cleared on the next success
    pub err: Option<String>,

    last_kbd_poll: f64,
    last_fan_poll: f64,
}

/// Clamp a proposed curve point so the result still passes `curve_problem`.
///
/// Temperatures must strictly rise and duty must never fall as it heats, or
/// `g5fan curve set` refuses the result and the editor is left showing
/// something the daemon will not accept. Clamping to the neighbours is what
/// stops a drag from walking a point through the one beside it.
pub fn clamp_curve_point(curve: &[Point], i: usize, temp: f32, duty: f32) -> Point {
    let mut t = temp.clamp(20., 110.);
    let mut d = duty.clamp(0., 100.);
    if i > 0 {
        t = t.max(curve[i - 1][0] as f32 + 1.);
        d = d.max(curve[i - 1][1] as f32);
    }
    if i + 1 < curve.len() {
        t = t.min(curve[i + 1][0] as f32 - 1.);
        d = d.min(curve[i + 1][1] as f32);
    }
    [t.round() as i32, d.round() as i32]
}

fn fan_read_cached() -> Result<RawFanStatus, String> {
    let out = backend::run_fan_cli_unprivileged(&["status", "--cached", "--json"])?;
    serde_json::from_str(&out).map_err(|e| format!("could not parse `g5fan status --json`: {e}"))
}

impl Panel {
    /// Initial state. Both reads are plain file/process access, done once
    /// synchronously so the sliders seed with the real values.
    pub fn init() -> Self {
        // Both reads are cheap: the keyboard read is file I/O, the fan read is
        // one cached CLI call (~30 ms).
        let kbd = kbd::current_state();
        let fan = fan_read_cached();

        // Seed the trend from the snapshot, so the first frame already has
        // something to draw rather than a flat line that fills in later.
        let mut history = History::new();
        if let Ok(snapshot) = fan.as_ref() {
            history.record(snapshot);
        }

        let custom = fan
            .as_ref()
            .ok()
            .map(|f| f.custom_curve.clone())
            .unwrap_or_else(|| vec![[50, 25], [65, 40], [75, 60], [85, 80], [95, 100]]);
        // Seed the manual slider with the daemon's own setpoint when it is
        // in manual mode; the fixed 50 it had before disagreed with the
        // 83% reading the Live card showed.
        let duty_seed = fan
            .as_ref()
            .ok()
            .and_then(|f| f.manual_duty)
            .map(f32::from)
            .unwrap_or(50.);
        let mut curve: [Point; 5] = [[50, 25], [65, 40], [75, 60], [85, 80], [95, 100]];
        for (i, point) in custom.iter().take(5).enumerate() {
            curve[i] = [point[0].min(110), point[1].min(100)];
        }

        Panel {
            view: View::Home,
            brightness: kbd.brightness as f32,
            red: kbd.red as f32,
            green: kbd.green as f32,
            blue: kbd.blue as f32,
            effect_speed: 5.,
            effect_mode: kbd.effect_running.then_some("breathe"),
            kbd,
            hex_edit: TextEdit::new(""),
            profile_name: TextEdit::new(""),
            profiles: Vec::new(),
            fan: fan.ok(),
            fan_error: None,
            watchdog: None,
            history,
            duty: duty_seed,
            curve,
            curve_dirty: false,
            curve_drag: None,
            err: None,
            last_kbd_poll: f64::MIN / 2.,
            last_fan_poll: f64::MIN / 2.,
        }
    }

    /// The runtime calls this every frame with seconds since start (virtual
    /// when headless). Re-read the hardware on a slow cadence; true when
    /// something changed, so the view re-runs.
    pub fn poll(s: &mut Panel, t: f64, _tx: &mut Tx) -> bool {
        let mut changed = false;
        if t - s.last_kbd_poll >= 1.0 {
            s.last_kbd_poll = t;
            let kbd = kbd::current_state();
            // Keep slider positions the user is not touching in sync with the
            // hardware (effects animate it underneath us).
            s.kbd = kbd;
            changed = true;
        }
        if t - s.last_fan_poll >= 3.0 {
            s.last_fan_poll = t;
            match fan_read_cached() {
                Ok(status) => {
                    s.history.record(&status);
                    s.fan = Some(status);
                    s.fan_error = None;
                }
                Err(e) => {
                    // The daemon publishes nothing while stopped; the Fans view
                    // says so instead of showing a stale reading as live.
                    s.fan_error = Some(e);
                }
            }
            s.watchdog = Some(backend::fan_watchdog_active());
            s.refresh_profiles();
            changed = true;
        }
        changed
    }

    fn kbd_action(&mut self, args: &[&str]) {
        match backend::run_cli(args) {
            Ok(_) => {
                self.err = None;
                self.kbd = kbd::current_state();
                self.brightness = self.kbd.brightness as f32;
                self.red = self.kbd.red as f32;
                self.green = self.kbd.green as f32;
                self.blue = self.kbd.blue as f32;
            }
            Err(e) => self.err = Some(e),
        }
    }

    fn fan_action(&mut self, args: &[&str]) {
        match backend::run_fan_cli(args) {
            Ok(_) => {
                self.err = None;
                self.last_fan_poll = f64::MIN / 2.;
            }
            Err(e) => self.err = Some(e),
        }
    }

    pub fn refresh_now(&mut self) {
        self.kbd = kbd::current_state();
        match fan_read_cached() {
            Ok(status) => {
                self.history.record(&status);
                self.fan = Some(status);
                self.fan_error = None;
            }
            Err(e) => self.fan_error = Some(e),
        }
        self.refresh_profiles();
        self.err = None;
    }

    pub fn set_brightness_live(&mut self, v: f32) {
        self.brightness = v.clamp(0., 100.);
        // Live write while dragging: a single sysfs file write the udev rule
        // allows, instead of a CLI spawn per tick. Release persists it.
        let _ = backend::brightness_raw(self.brightness as u8);
    }

    pub fn commit_brightness(&mut self) {
        let v = self.brightness as u8;
        self.kbd_action(&["brightness", &v.to_string()]);
    }

    pub fn set_channel_live(&mut self, ch: usize, v: f32) {
        let v = v.clamp(0., 255.);
        match ch {
            0 => self.red = v,
            1 => self.green = v,
            _ => self.blue = v,
        }
        let _ = backend::color_raw(self.red as u8, self.green as u8, self.blue as u8);
    }

    pub fn commit_color(&mut self) {
        let hex = theme::hex_of(self.red as u8, self.green as u8, self.blue as u8);
        self.kbd_action(&["color", &hex]);
    }

    pub fn apply_hex(&mut self) {
        let raw = self.hex_edit.text.trim().to_string();
        match theme::parse_hex(&raw) {
            Some((r, g, b)) => {
                self.red = r as f32;
                self.green = g as f32;
                self.blue = b as f32;
                self.kbd_action(&["color", &theme::hex_of(r, g, b)]);
            }
            None => self.err = Some(format!("`{raw}` is not RRGGBB hex")),
        }
    }

    pub fn apply_preset(&mut self, hex: &str) {
        if let Some((r, g, b)) = theme::parse_hex(hex) {
            self.red = r as f32;
            self.green = g as f32;
            self.blue = b as f32;
            self.kbd_action(&["color", hex]);
        }
    }

    pub fn toggle_power(&mut self) {
        if self.kbd.enabled {
            self.kbd_action(&["off"]);
        } else {
            self.kbd_action(&["on"]);
        }
    }

    pub fn start_effect(&mut self, mode: &'static str) {
        let hex = theme::hex_of(self.red as u8, self.green as u8, self.blue as u8);
        let speed = (self.effect_speed as u8).clamp(1, 10).to_string();
        let args: Vec<String> = if mode == "breathe" {
            vec![
                "effect".into(),
                "breathe".into(),
                "--color".into(),
                hex,
                "--speed".into(),
                speed,
                "--bg".into(),
            ]
        } else {
            vec![
                "effect".into(),
                "cycle".into(),
                "--speed".into(),
                speed,
                "--bg".into(),
            ]
        };
        let owned: Vec<String> = args;
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        match backend::run_cli(&refs) {
            Ok(_) => {
                self.err = None;
                self.effect_mode = Some(mode);
            }
            Err(e) => self.err = Some(e),
        }
    }

    pub fn stop_effect(&mut self) {
        match backend::run_cli(&["effect", "stop"]) {
            Ok(_) => {
                self.err = None;
                self.effect_mode = None;
                self.kbd = kbd::current_state();
            }
            Err(e) => self.err = Some(e),
        }
    }

    pub fn refresh_profiles(&mut self) {
        self.profiles = backend::run_cli(&["profile", "list"])
            .map(|out| out.lines().map(str::to_string).collect())
            .unwrap_or_default();
    }

    pub fn save_profile(&mut self) {
        let name = self.profile_name.text.trim().to_string();
        if name.is_empty() {
            self.err = Some("name the profile first".into());
            return;
        }
        match backend::run_cli(&["profile", "save", &name]) {
            Ok(_) => {
                self.err = None;
                self.profile_name = TextEdit::new("");
                self.refresh_profiles();
            }
            Err(e) => self.err = Some(e),
        }
    }

    pub fn apply_profile(&mut self, name: &str) {
        self.kbd_action(&["profile", name]);
    }

    pub fn delete_profile(&mut self, name: &str) {
        match backend::run_cli(&["profile", "delete", name]) {
            Ok(_) => {
                self.err = None;
                self.refresh_profiles();
            }
            Err(e) => self.err = Some(e),
        }
    }

    pub fn set_fan_mode(&mut self, mode: FanMode) {
        self.fan_action(&[mode.as_cli_arg()]);
        // Curve modes show the editor; direct modes apply at once.
        if mode == FanMode::Custom {
            self.curve_dirty = false;
        }
    }

    pub fn apply_manual(&mut self) {
        let duty = (self.duty as u8).clamp(0, 100).to_string();
        self.fan_action(&["manual", &duty]);
    }

    /// Write the edited curve and select custom, mirroring the old panel's
    /// "Save and use" button. Validation mirrors `g5fan curve set`.
    pub fn apply_curve(&mut self) {
        let points: Vec<Point> = self.curve.to_vec();
        if let Some(problem) = backend::fan::curve_problem(&points) {
            self.err = Some(problem);
            return;
        }
        let set: Vec<String> = points
            .iter()
            .map(|p| format!("{}:{}", p[0], p[1]))
            .collect();
        let set_refs: Vec<&str> = set.iter().map(String::as_str).collect();
        let mut args = vec!["curve", "set"];
        args.extend(set_refs);
        match backend::run_fan_cli(&args) {
            Ok(_) => {
                self.err = None;
                self.curve_dirty = false;
                self.fan_action(&["custom"]);
            }
            Err(e) => self.err = Some(e),
        }
    }

    pub fn current_fan_mode(&self) -> Option<FanMode> {
        self.fan
            .as_ref()
            .and_then(|f| FanMode::from_status(&f.mode))
    }
}

// ---------------------------------------------------------------------------
// Root view: sidebar + content + error toast
// ---------------------------------------------------------------------------

/// The view function the runtime calls. Pure: everything comes from `Panel`.
pub fn view(s: &Panel, cx: &mut Cx<Panel>) -> El {
    // Width-driven layout (restored from the GPUI panel): the breakpoints
    // decide rail subtitles, gutter and the wide content cap per frame.
    let bp = Breakpoint::of(cx.window_size().0);
    let dark = cx.system_dark();
    let t = tok::theme(dark);
    let k = theme::kit();

    let mut overlays = Vec::new();
    if let Some(err) = &s.err {
        overlays.push(
            el().key("toast")
                .absolute(12., 12.)
                .fill(theme::danger())
                .radius(8.)
                .padding(12.)
                .child(text(err.clone()).color(theme::white())),
        );
    }

    let rail = row()
        .key("nav")
        .role("tablist")
        .label("Views")
        .gap(4.)
        .children(View::ALL.iter().map(|v| {
            let active = *v == s.view;
            let accent = active && *v == View::Lighting;
            el().key(v.title())
                .role("tab")
                .label(v.title().to_string())
                .checked(active)
                .focusable(true)
                .h(40.)
                .grow(1.)
                .center()
                .radius(8.)
                .fill(if active {
                    t.indicator
                } else {
                    Color::TRANSPARENT
                })
                .hover(if active { t.indicator } else { t.hover })
                .press(t.press)
                .motion(motion::feedback())
                .child(
                    {
                        let mut c = col().gap(2.).center().child(
                            text(v.title().to_string())
                                .font(type_::LABEL)
                                .color(if active { t.text } else { t.text_secondary }),
                        );
                        if bp.rail_subtitles() {
                            c = c.child(
                                text(v.subtitle().to_string())
                                    .font(type_::LABEL)
                                    .color(if accent {
                                        theme::glow(s.red as u8, s.green as u8, s.blue as u8)
                                    } else {
                                        t.text_secondary
                                    })
                                    .a11y_hidden(),
                            );
                        }
                        c
                    }
                    .a11y_hidden(),
                )
                .on_press({
                    let v = *v;
                    move |s: &mut Panel| s.view = v
                })
        }));

    let content = match s.view {
        View::Home => views::home(s, cx, bp),
        View::Lighting => views::lighting(s, cx),
        View::Profiles => views::profiles(s, cx),
        View::Fans => views::fans(s, cx),
    };

    let header = row()
        .key("header")
        .h(52.)
        .w_full()
        .center_y()
        .justify_between()
        .px(16.)
        .child(
            row()
                .gap(10.)
                .center_y()
                .child(text("g5kbd".to_string()).font(type_::TITLE).color(t.text))
                .child(
                    text(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        )
        .child(
            Button::new("Refresh")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut Panel| s.refresh_now())
                .build(k),
        );

    let power = row()
        .key("power-row")
        .gap(8.)
        .center_y()
        .child(
            Switch::new(s.kbd.enabled)
                .label("Keyboard power")
                .on_toggle(|s: &mut Panel| s.toggle_power())
                .build(k),
        )
        .child(
            text(if s.kbd.enabled { "On" } else { "Off" }.to_string())
                .font(type_::BODY)
                .color(t.text),
        );

    let body = col()
        .key("frame")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(header)
        .child(rail)
        .child({
            let mut c = col()
                .key("content")
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .px(bp.gutter())
                .pt(8.)
                .pb(16.)
                .gap(bp.gap())
                .motion(motion::switch())
                .clip_fade(0., 8., 0., 16.)
                .child(power);
            if let Some(max_w) = bp.content_max_w() {
                // Wide windows: cap the column instead of stretching
                // cards to the far corners (GPUI behaviour, restored).
                c = c.max_w(max_w);
            }
            c.child(content)
        });

    rune_kit::root(body, overlays)
}
