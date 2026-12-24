//! The root view: navigation, shared state, and the async plumbing that keeps
//! everything fresh without ever blocking the UI thread.
//!
//! Rune edition: `Panel` is plain data. The view is a pure function of it, and
//! every control mutates it through `on_press` / `on_drag` handlers that run
//! between frames. Periodic hardware polling hangs off `AppSpec::poll`, which
//! the runtime calls every frame with the clock — the panel re-reads the
//! keyboard every second and the fan snapshot every three.

use rune::tok::{self, type_};
use rune::{AppHandle, Color, Cx, El, ScrollSpec, TextEdit, Tx, col, el, row, text};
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

/// One saved profile, parsed from a `g5kbd profile list` TSV line:
/// `<name>\t<rrggbb>\t<brightness>\t<on|off>`. The name is the first field
/// and may contain spaces; everything after the first tab is fields, never
/// part of the name passed back to the CLI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub hex: String,
    pub brightness: String,
    pub on: Option<bool>,
}

pub fn parse_profile_line(line: &str) -> Option<Profile> {
    let mut fields = line.split('\t');
    let name = fields.next()?.trim();
    if name.is_empty() {
        return None;
    }
    let mut profile = Profile {
        name: name.to_string(),
        hex: String::new(),
        brightness: String::new(),
        on: None,
    };
    for tok in fields {
        let tok = tok.trim();
        if tok.len() == 6 && tok.chars().all(|c| c.is_ascii_hexdigit()) {
            profile.hex = tok.to_string();
        } else if tok == "on" {
            profile.on = Some(true);
        } else if tok == "off" {
            profile.on = Some(false);
        } else {
            profile.brightness = tok.to_string();
        }
    }
    Some(profile)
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
    pub profiles: Vec<Profile>,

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
    /// Bumped on every curve edit. A save captures the revision (and
    /// points) it sent; on completion `curve_dirty` is cleared only if
    /// nothing was edited while the save was in flight, so an edit made
    /// during the save stays visibly unsaved instead of being hidden.
    pub curve_revision: u64,
    /// Which curve point the pointer is dragging on the graph, if any.
    pub curve_drag: Option<usize>,

    /// transient error from the last action, cleared on the next success
    pub err: Option<String>,

    last_kbd_poll: f64,
    last_fan_poll: f64,
    /// Live app handle so CLI work can run on task threads instead of
    /// blocking the UI thread (pkexec prompts included). `None` in
    /// headless tests, where actions fall back to running inline.
    pub handle: Option<AppHandle<Panel>>,
    fan_poll_inflight: bool,
    fan_poll_seq: u64,
    /// Per-domain mutation gates (see `DomainGate`): keyboard actions
    /// serialise against keyboard actions, fan writes against fan
    /// writes, and neither domain's sequence can suppress the other.
    kbd_gate: DomainGate,
    fan_gate: DomainGate,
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

/// Whether the curve is still dirty after a save completes: only a
/// save whose sent points *and* revision still match the current curve
/// clears the flag. An edit made during the save (revision advanced,
/// points changed) must stay visibly unsaved — the daemon holds the
/// sent curve, not the one on screen.
/// Snapshot max age, mirroring `SNAPSHOT_MAX_AGE` in `g5fan`: a reading
/// older than this is a fossil ("the daemon died"), whatever the
/// published `daemon`/`stale` booleans claim.
pub const SNAPSHOT_MAX_AGE_S: f64 = 45.;

/// Effective staleness of a snapshot, derived at paint/poll time from
/// its age — not from the published booleans alone. The JSON `daemon`
/// field describes whoever published the snapshot, not whether that
/// publisher is still alive; the age is the liveness signal.
pub fn snapshot_is_stale(fan: &RawFanStatus) -> bool {
    fan.stale || fan.age_s > SNAPSHOT_MAX_AGE_S
}

pub fn curve_dirty_after_save(
    sent: &[Point; 5],
    sent_revision: u64,
    current: &[Point; 5],
    current_revision: u64,
) -> bool {
    sent != current || sent_revision != current_revision
}

fn fan_read_cached() -> Result<RawFanStatus, String> {
    let out = backend::run_fan_cli_unprivileged(&["status", "--cached", "--json"])?;
    serde_json::from_str(&out).map_err(|e| format!("could not parse `g5fan status --json`: {e}"))
}

/// Shared slot carrying a run_action completion closure between the UI
/// thread, the task thread and the spawn-failure fallback.
type DoneSlot = std::sync::Arc<
    std::sync::Mutex<Option<Box<dyn Fn(&mut Panel, Result<String, String>) + Send>>>,
>;

/// One queued CLI mutation: the steps to run in order, which CLI they
/// belong to, where to apply the result, and the completion itself.
struct QueuedJob {
    steps: Vec<Vec<String>>,
    fan: bool,
    done: DoneSlot,
    handle: AppHandle<Panel>,
}

struct GateState {
    queue: std::collections::VecDeque<QueuedJob>,
    pumping: bool,
}

/// Serialises CLI mutations within one domain (keyboard or fans) as a
/// FIFO queue drained by a single pump task per domain.
///
/// Task threads race: without serialisation, two writes submitted in
/// order can execute in the opposite order on the hardware. The pump
/// executes jobs strictly in arrival order — distinct actions are
/// never discarded, however long an earlier one takes (a previous
/// last-wins scheme silently dropped a queued "Save and use" entirely
/// when a later manual write superseded it while it waited; the stub
/// pkexec reproduced exactly that).
///
/// No job is ever coalesced away, not even an exact repeat of an
/// earlier one: a distinct job queued in between may change the state
/// the repeat acts on (Apply -> Delete -> Apply of one profile must
/// apply twice; dropping the first apply made the second fail with
/// "profile not found"). The cost is one redundant CLI call for a
/// genuinely repeated action, which is harmless. Every submitted job
/// runs, in arrival order.
#[derive(Clone)]
struct DomainGate {
    inner: std::sync::Arc<std::sync::Mutex<GateState>>,
}

impl DomainGate {
    fn new() -> Self {
        Self {
            inner: std::sync::Arc::new(std::sync::Mutex::new(GateState {
                queue: std::collections::VecDeque::new(),
                pumping: false,
            })),
        }
    }

    /// Enqueue a job. Returns true when the caller must spawn the pump
    /// (no pump is running); false when a running pump will drain it.
    fn enqueue(&self, job: QueuedJob) -> bool {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        state.queue.push_back(job);
        if state.pumping {
            false
        } else {
            state.pumping = true;
            true
        }
    }

    /// Claim the next job to execute: strict FIFO, nothing dropped
    /// (see `DomainGate`). Marks the gate idle when the queue runs dry.
    fn claim_next(&self) -> Option<QueuedJob> {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let job = pop_front(&mut state.queue);
        if job.is_none() {
            state.pumping = false;
        }
        job
    }
}

/// Pop the front item: pure FIFO. An earlier job is never dropped in
/// favour of an identical later one, because the jobs queued between
/// them run first and may change what the earlier job would have done.
fn pop_front<T>(queue: &mut std::collections::VecDeque<T>) -> Option<T> {
    queue.pop_front()
}

impl Panel {
    /// Initial state. Both reads are plain file/process access, done once
    /// synchronously so the sliders seed with the real values.
    pub fn init() -> Self {
        // Both reads are cheap: the keyboard read is file I/O, the fan read is
        // one cached CLI call (~30 ms).
        let kbd = kbd::current_state();
        let fan = fan_read_cached();
        Self::from_parts(kbd, fan)
    }

    /// Initial state without spawning the fan CLI: file reads only.
    /// Headless tests use this and inject their own fan fixture, so a
    /// slow or missing `g5fan` on the test machine cannot stall or
    /// skew them (the real `init` path is exercised by the app).
    pub fn init_offline() -> Self {
        Self::from_parts(
            kbd::current_state(),
            Err("offline panel (tests)".to_string()),
        )
    }

    fn from_parts(kbd: KbState, fan: Result<RawFanStatus, String>) -> Self {
        // Seed the trend from the snapshot, so the first frame already has
        // something to draw rather than a flat line that fills in later.
        let mut history = History::new();
        if let Ok(snapshot) = fan.as_ref()
            && !snapshot_is_stale(snapshot)
        {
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
            // The real mode of the running effect, from its process
            // cmdline — never a guessed "breathe" (see
            // `backend::kbd::running_effect_mode`).
            effect_mode: kbd::running_effect_mode(),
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
            curve_revision: 0,
            curve_drag: None,
            err: None,
            last_kbd_poll: f64::MIN / 2.,
            last_fan_poll: f64::MIN / 2.,
            handle: None,
            fan_poll_inflight: false,
            fan_poll_seq: 0,
            kbd_gate: DomainGate::new(),
            fan_gate: DomainGate::new(),
        }
    }

    /// The runtime calls this every frame with seconds since start (virtual
    /// when headless). Re-read the keyboard every second (plain file reads)
    /// and refresh the fan snapshot every three seconds. The fan refresh
    /// spawns CLIs (including a python process), so it runs on a task
    /// thread and applies its result through the app handle; nothing here
    /// blocks a frame on a process wait any more.
    pub fn poll(s: &mut Panel, t: f64, _tx: &mut Tx) -> bool {
        let mut changed = false;
        if t - s.last_kbd_poll >= 1.0 {
            s.last_kbd_poll = t;
            s.kbd = kbd::current_state();
            changed = true;
            // Keep effect_mode in step with the process that is actually
            // running (started from the CLI, or stopped elsewhere): adopt
            // a detected mode, drop the mode when nothing is running.
            // An alive PID with an unreadable mode leaves the current
            // value alone rather than guessing.
            if let Some(mode) = kbd::running_effect_mode() {
                s.effect_mode = Some(mode);
            } else if !s.kbd.effect_running {
                s.effect_mode = None;
            }
        }
        if t - s.last_fan_poll >= 3.0 {
            s.last_fan_poll = t;
            s.spawn_fan_refresh();
        }
        changed
    }

    /// Read everything the fan refresh needs. Called on a task thread in
    /// the app, inline only when there is no handle (headless tests).
    fn read_fan_snapshot() -> (Result<RawFanStatus, String>, Option<bool>, Vec<Profile>) {
        let status = fan_read_cached();
        let watchdog = Some(backend::fan_watchdog_active());
        let profiles = backend::run_cli(&["profile", "list"])
            .map(|out| out.lines().filter_map(parse_profile_line).collect())
            .unwrap_or_default();
        (status, watchdog, profiles)
    }

    fn apply_fan_snapshot(
        &mut self,
        status: Result<RawFanStatus, String>,
        watchdog: Option<bool>,
        profiles: Vec<Profile>,
    ) {
        match status {
            Ok(status) => {
                // A stale snapshot is a fossil, not a reading: keep it out
                // of the history series and let the view label it as such.
                if !snapshot_is_stale(&status) {
                    self.history.record(&status);
                }
                self.fan = Some(status);
                self.fan_error = None;
            }
            Err(e) => {
                // Refresh failed (daemon stopped, CLI missing): keep the
                // last reading labelled with the error in the Fans view
                // instead of presenting it as live.
                self.fan_error = Some(e);
            }
        }
        self.watchdog = watchdog;
        self.profiles = profiles;
    }

    /// Kick the fan/profile refresh off the UI thread when a handle is
    /// available; run it inline otherwise (headless tests). One refresh
    /// at a time, sequenced so a slow older result cannot overwrite a
    /// newer one.
    pub fn spawn_fan_refresh(&mut self) {
        let Some(handle) = self.handle.clone() else {
            let (status, watchdog, profiles) = Self::read_fan_snapshot();
            self.apply_fan_snapshot(status, watchdog, profiles);
            return;
        };
        if self.fan_poll_inflight {
            return;
        }
        self.fan_poll_inflight = true;
        self.fan_poll_seq = self.fan_poll_seq.wrapping_add(1);
        let seq = self.fan_poll_seq;
        let spawned = rune::task::spawn("fan refresh", move || {
            let (status, watchdog, profiles) = Self::read_fan_snapshot();
            handle.update_if(move |s: &mut Panel, _tx: &mut Tx| {
                if s.fan_poll_seq != seq {
                    return false;
                }
                s.fan_poll_inflight = false;
                s.apply_fan_snapshot(status, watchdog, profiles);
                true
            });
        });
        if spawned.is_err() {
            self.fan_poll_inflight = false;
            let (status, watchdog, profiles) = Self::read_fan_snapshot();
            self.apply_fan_snapshot(status, watchdog, profiles);
        }
    }

    /// Run a CLI action off the UI thread (pkexec for fan writes can wait
    /// seconds at a prompt) and apply `done` when it finishes. Without a
    /// handle — headless tests — the action runs inline and `done` applies
    /// immediately, so the logic is the same code path either way.
    fn exec_cli(args: &[String], fan: bool) -> Result<String, String> {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        if fan {
            backend::run_fan_cli(&refs)
        } else {
            backend::run_cli(&refs)
        }
    }

    /// Execute CLI steps in order, stopping at the first failure. Used
    /// for multi-step operations ("Save and use" = `curve set` then
    /// `custom`) that must run as one unit.
    fn exec_steps(steps: &[Vec<String>], fan: bool) -> Result<String, String> {
        let mut last = Ok(String::new());
        for step in steps {
            last = Ok(Self::exec_cli(step, fan)?);
        }
        last
    }

    fn run_action(
        &mut self,
        args: Vec<String>,
        fan: bool,
        done: impl Fn(&mut Panel, Result<String, String>) + Send + 'static,
    ) {
        self.run_action_steps(vec![args], fan, done);
    }

    /// Drain one domain queue on a task thread: claim jobs in FIFO
    /// order, execute each fully (all its steps) before claiming the
    /// next, and apply each completion through the job's handle before
    /// moving on. One pump per domain means hardware order always
    /// matches submission order.
    fn pump_domain(gate: DomainGate) {
        while let Some(job) = gate.claim_next() {
            let done = job.done.clone();
            let result = Self::exec_steps(&job.steps, job.fan);
            job.handle.update_if(move |s: &mut Panel, _tx: &mut Tx| {
                if let Some(d) = done.lock().ok().and_then(|mut slot| slot.take()) {
                    d(s, result);
                }
                true
            });
        }
    }

    /// Run CLI steps off the UI thread, serialised within their domain
    /// (see `DomainGate`). Without a handle — headless tests — the steps
    /// run inline in submission order, which is already serial.
    fn run_action_steps(
        &mut self,
        steps: Vec<Vec<String>>,
        fan: bool,
        done: impl Fn(&mut Panel, Result<String, String>) + Send + 'static,
    ) {
        let gate = if fan {
            self.fan_gate.clone()
        } else {
            self.kbd_gate.clone()
        };
        let Some(handle) = self.handle.clone() else {
            let result = Self::exec_steps(&steps, fan);
            done(self, result);
            return;
        };
        // The done closure must survive both moves (into the queue, and
        // back out if spawning the pump fails), so it travels in a
        // shared slot.
        let done_slot: DoneSlot = std::sync::Arc::new(std::sync::Mutex::new(Some(Box::new(done))));
        let job = QueuedJob {
            steps,
            fan,
            done: done_slot,
            handle,
        };
        if gate.enqueue(job) {
            let task_gate = gate.clone();
            let spawned = rune::task::spawn("cli queue pump", move || Self::pump_domain(task_gate));
            if spawned.is_err() {
                // No pump could start: drain inline on this thread,
                // applying each completion directly. FIFO order is
                // preserved by the same claim logic.
                while let Some(next) = gate.claim_next() {
                    let result = Self::exec_steps(&next.steps, next.fan);
                    if let Some(d) = next.done.lock().ok().and_then(|mut slot| slot.take()) {
                        d(self, result);
                    }
                }
            }
        }
    }

    fn reload_kbd(&mut self) {
        self.kbd = kbd::current_state();
        self.brightness = self.kbd.brightness as f32;
        self.red = self.kbd.red as f32;
        self.green = self.kbd.green as f32;
        self.blue = self.kbd.blue as f32;
    }

    fn kbd_action(&mut self, args: &[&str]) {
        let owned: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        self.run_action(owned, false, |s, result| match result {
            Ok(_) => {
                s.err = None;
                s.reload_kbd();
            }
            Err(e) => s.err = Some(e),
        });
    }

    fn fan_action(&mut self, args: &[&str]) {
        let owned: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        self.run_action(owned, true, |s, result| match result {
            Ok(_) => {
                s.err = None;
                s.spawn_fan_refresh();
            }
            Err(e) => s.err = Some(e),
        });
    }

    pub fn refresh_now(&mut self) {
        self.kbd = kbd::current_state();
        self.err = None;
        self.spawn_fan_refresh();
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
        self.run_action(args, false, move |s, result| match result {
            Ok(_) => {
                s.err = None;
                s.effect_mode = Some(mode);
            }
            Err(e) => s.err = Some(e),
        });
    }

    pub fn stop_effect(&mut self) {
        self.run_action(
            vec!["effect".into(), "stop".into()],
            false,
            |s, result| match result {
                Ok(_) => {
                    s.err = None;
                    s.effect_mode = None;
                    s.reload_kbd();
                }
                Err(e) => s.err = Some(e),
            },
        );
    }

    pub fn refresh_profiles(&mut self) {
        self.profiles = backend::run_cli(&["profile", "list"])
            .map(|out| out.lines().filter_map(parse_profile_line).collect())
            .unwrap_or_default();
    }

    pub fn save_profile(&mut self) {
        let name = self.profile_name.text.trim().to_string();
        if name.is_empty() {
            self.err = Some("name the profile first".into());
            return;
        }
        self.run_action(
            vec!["profile".into(), "save".into(), name],
            false,
            |s, result| match result {
                Ok(_) => {
                    s.err = None;
                    s.profile_name = TextEdit::new("");
                    s.spawn_fan_refresh();
                }
                Err(e) => s.err = Some(e),
            },
        );
    }

    /// `name` is the profile's name field only — never the whole TSV line.
    pub fn apply_profile(&mut self, name: &str) {
        self.kbd_action(&["profile", "apply", name]);
    }

    pub fn delete_profile(&mut self, name: &str) {
        self.run_action(
            vec!["profile".into(), "delete".into(), name.to_string()],
            false,
            |s, result| match result {
                Ok(_) => {
                    s.err = None;
                    s.spawn_fan_refresh();
                }
                Err(e) => s.err = Some(e),
            },
        );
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

    /// Record a curve edit: bump the revision and mark unsaved. Every
    /// mutation path (drag, arrow keys, preset load) goes through here
    /// so a save in flight can tell whether the curve moved under it.
    pub fn touch_curve(&mut self) {
        self.curve_revision = self.curve_revision.wrapping_add(1);
        self.curve_dirty = true;
    }

    /// Write the edited curve and select custom, mirroring the old panel's
    /// "Save and use" button. Validation mirrors `g5fan curve set`.
    pub fn apply_curve(&mut self) {
        let points: Vec<Point> = self.curve.to_vec();
        if let Some(problem) = backend::fan::curve_problem(&points) {
            self.err = Some(problem);
            return;
        }
        let sent: [Point; 5] = self.curve;
        let sent_revision = self.curve_revision;
        let mut set_args = vec!["curve".to_string(), "set".to_string()];
        set_args.extend(points.iter().map(|p| format!("{}:{}", p[0], p[1])));
        // One gated FIFO operation: `curve set` then `custom` run back
        // to back in the fan domain queue. The completion clears
        // `curve_dirty` only if the curve was not edited during the
        // save (see `curve_dirty_after_save`).
        self.run_action_steps(
            vec![set_args, vec!["custom".to_string()]],
            true,
            move |s, result| match result {
                Ok(_) => {
                    s.err = None;
                    s.curve_dirty =
                        curve_dirty_after_save(&sent, sent_revision, &s.curve, s.curve_revision);
                    s.spawn_fan_refresh();
                }
                Err(e) => s.err = Some(e),
            },
        );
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

    #[test]
    fn fifo_claim_runs_every_job_in_arrival_order() {
        // Distinct actions always run, in arrival order — the old
        // last-wins gate silently dropped a queued curve save when a
        // later manual write superseded it (stub pkexec repro).
        let steps = |v: &str| -> Vec<Vec<String>> { vec![vec![v.to_string()]] };
        type Queue = std::collections::VecDeque<Vec<Vec<String>>>;
        let take = |q: &mut Queue| pop_front(q);
        let mut q: Queue = [steps("manual 13"), steps("manual 87")].into();
        assert_eq!(take(&mut q), Some(steps("manual 13")));
        assert_eq!(take(&mut q), Some(steps("manual 87")));
        assert_eq!(take(&mut q), None);
        // Every job runs, even a repeat of an earlier one: an identical
        // job queued behind a distinct one is not a duplicate to drop,
        // because the distinct job in between may change the state it
        // acts on (Temis' repro: Apply -> Delete -> Apply of one
        // profile must apply twice, not drop the first apply and then
        // fail the second with "profile not found").
        let mut q: Queue = [
            steps("profile apply A"),
            steps("profile delete A"),
            steps("profile apply A"),
        ]
        .into();
        assert_eq!(take(&mut q), Some(steps("profile apply A")));
        assert_eq!(take(&mut q), Some(steps("profile delete A")));
        assert_eq!(take(&mut q), Some(steps("profile apply A")));
        assert_eq!(take(&mut q), None);
        let mut q: Queue = [steps("manual 13"), steps("manual 87"), steps("manual 13")].into();
        assert_eq!(take(&mut q), Some(steps("manual 13")));
        assert_eq!(take(&mut q), Some(steps("manual 87")));
        assert_eq!(take(&mut q), Some(steps("manual 13")));
        assert_eq!(take(&mut q), None);
    }

    #[test]
    fn a_save_only_clears_dirty_when_nothing_was_edited_during_it() {
        // Temis' repro: the CLI saved P5 95:100, but the user dragged it
        // to 94 during the save; the panel must keep showing unsaved.
        let sent: [Point; 5] = [[50, 25], [65, 40], [75, 60], [85, 80], [95, 100]];
        let mut edited = sent;
        edited[4] = [94, 100];
        assert!(curve_dirty_after_save(&sent, 3, &edited, 4));
        // Same points but a later revision still counts as edited
        // (touched and restored): stay dirty rather than guess.
        assert!(curve_dirty_after_save(&sent, 3, &sent, 4));
        // Untouched during the save: cleared.
        assert!(!curve_dirty_after_save(&sent, 3, &sent, 3));
    }

    #[test]
    fn staleness_is_derived_from_age_not_the_published_booleans() {
        // A fossil whose JSON still claims daemon=true / stale=false
        // must read stale from its age alone (g5fan's 45 s threshold).
        let mut fossil = snapshot(50, 2000, 50);
        fossil.daemon = true;
        fossil.stale = false;
        fossil.age_s = SNAPSHOT_MAX_AGE_S + 1.;
        assert!(snapshot_is_stale(&fossil));
        let mut fresh = snapshot(50, 2000, 50);
        fresh.age_s = 5.;
        fresh.stale = false;
        assert!(!snapshot_is_stale(&fresh));
    }

    #[test]
    fn profile_lines_parse_as_tsv_keeping_spaces_in_names() {
        // `g5kbd profile list` prints name<TAB>hex<TAB>brightness<TAB>on|off.
        // The name is field one only; apply/delete must send just that.
        let p = parse_profile_line("my profile\tff0066\t80\toff").expect("tsv line");
        assert_eq!(p.name, "my profile");
        assert_eq!(p.hex, "ff0066");
        assert_eq!(p.brightness, "80");
        assert_eq!(p.on, Some(false));
        let p = parse_profile_line("test\tffffff\t100\ton").expect("tsv line");
        assert_eq!(p.name, "test");
        assert_eq!(p.on, Some(true));
        assert_eq!(parse_profile_line(""), None);
        assert_eq!(parse_profile_line("\tffffff"), None);
    }
}
