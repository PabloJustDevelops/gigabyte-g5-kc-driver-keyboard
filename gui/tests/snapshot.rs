//! Headless tests for the Rune panel: every view builds, navigation flips the
//! state, and a curve point drags through the graph without ever proposing an
//! illegal curve.
//!
//! ```sh
//! cargo test --test snapshot
//! ```
//!
//! Rune renders headless with a fixed virtual clock (`Runtime::frame`), so
//! these need no display and no GPU. The panel reaches the hardware through
//! the `g5kbd`/`g5fan` CLIs; `Panel::init` only does the cheap reads (state
//! file + cached snapshot), and the tests below never press anything that
//! spawns a CLI — navigation and the curve drag mutate state only.

use rune::{Env, Runtime};

use g5kbd_gui::backend::fan::{RawFanReading, RawFanStatus};
use g5kbd_gui::panel::{self, History, Panel, View};

/// A fan status fixture, so the curve tests run on machines without the
/// daemon (CI) instead of returning early.
fn fixture_fan(stale: bool) -> RawFanStatus {
    RawFanStatus {
        mode: "manual".into(),
        backend: "ec".into(),
        driver: true,
        manual_duty: Some(50),
        curve: None,
        custom_curve: vec![[50, 25], [65, 40], [75, 60], [85, 80], [95, 100]],
        presets: Default::default(),
        fans: vec![
            RawFanReading {
                label: "CPU".into(),
                duty_pct: Some(47),
                rpm: Some(2691),
                tacho: None,
            },
            RawFanReading {
                label: "GPU".into(),
                duty_pct: Some(44),
                rpm: Some(2604),
                tacho: None,
            },
        ],
        cpu_temp_c: Some(69),
        gpu_temp_c: Some(44),
        ceiling_c: 100.,
        daemon: !stale,
        generated: 0.,
        age_s: 42.,
        stale,
    }
}

/// Fans runtime with the fixture in place *before* the first frame.
///
/// Injecting after a first frame does not work: `Runtime::frame` does not
/// rerun the view without a dirty flag, so on a machine without the daemon
/// (CI, or `PATH` without the CLIs) the graph never appears and `point2`
/// is missing. The fixture must be part of the initial state, and it
/// overwrites whatever `Panel::init` read from this machine, so the tests
/// are hermetic either way.
fn fans_runtime(size: (f32, f32)) -> Runtime<Panel> {
    runtime_sized_with_fan(View::Fans, size, false)
}

/// One headless panel, already framed once. `size` defaults to the shipped
/// window; pass a taller one when the test drives something below the fold
/// (the content scrolls in the app, the headless driver does not scroll for
/// you). The fan fixture is installed before the first frame, so nothing
/// here depends on a daemon, the CLIs in `PATH`, or the cached snapshot.
fn runtime_sized(view: View, size: (f32, f32)) -> Runtime<Panel> {
    runtime_sized_with_fan(view, size, false)
}

fn runtime_sized_with_fan(view: View, size: (f32, f32), stale: bool) -> Runtime<Panel> {
    runtime_sized_fan(view, size, fixture_fan(stale))
}

fn runtime_sized_fan(view: View, size: (f32, f32), fan: RawFanStatus) -> Runtime<Panel> {
    // `init_offline` spawns nothing: no CLI in these tests at all, so a
    // slow `g5fan` stub on the host cannot stall the suite.
    let mut s = Panel::init_offline();
    s.view = view;
    // Hermetic fan state: fixture reading, curve seeded from it, no
    // machine-dependent history or error left over from `init`.
    let stale = panel::snapshot_is_stale(&fan);
    s.curve = [
        fan.custom_curve[0],
        fan.custom_curve[1],
        fan.custom_curve[2],
        fan.custom_curve[3],
        fan.custom_curve[4],
    ];
    s.duty = fan.manual_duty.unwrap_or(50) as f32;
    s.history = History::new();
    if !stale {
        s.history.record(&fan);
    }
    s.fan = Some(fan);
    s.fan_error = None;
    s.watchdog = Some(true);
    s.curve_dirty = false;
    s.err = None;
    // `Panel::poll` is wired by the app shell, not by `Runtime::new`, so no
    // background CLI spawns here — only the two cheap reads in `init`,
    // whose fan result is overwritten above.
    let mut rt = Runtime::new(s, panel::view, size, Env::new(true, 2.0));
    rt.frame(0.0);
    rt
}

/// One headless panel on the shipped window size, already framed once.
fn runtime(view: View) -> Runtime<Panel> {
    runtime_sized(view, (1040., 680.))
}

fn tap(rt: &mut Runtime<Panel>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key:?}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

#[test]
fn every_view_builds_and_shows_its_nav() {
    for view in View::ALL {
        let rt = runtime(view);
        // The chrome is always there, whatever the page.
        assert!(rt.find("frame").is_some(), "{view:?} has no frame");
        assert!(rt.find("header").is_some(), "{view:?} has no header");
        for v in View::ALL {
            assert!(
                rt.find(v.title()).is_some(),
                "{view:?} is missing the {} tab",
                v.title()
            );
        }
    }
}

#[test]
fn home_lighting_profiles_fans_render_their_cards() {
    let rt = runtime(View::Home);
    assert!(rt.find("card-Keyboard").is_some());
    assert!(rt.find("card-Fans").is_some());

    let rt = runtime(View::Lighting);
    assert!(rt.find("card-Colour").is_some());
    assert!(rt.find("card-Brightness").is_some());
    assert!(rt.find("card-Effects").is_some());

    let rt = runtime(View::Profiles);
    assert!(rt.find("card-Profiles").is_some());

    let rt = runtime(View::Fans);
    // The fixture is always injected (see `runtime_sized`), so the Fans
    // view is fully populated on any machine, CI included.
    assert!(rt.find("card-Mode").is_some());
    assert!(rt.find("card-Curve").is_some());
    assert!(rt.find("graph").is_some());
}

#[test]
fn tapping_a_tab_switches_the_view() {
    let mut rt = runtime(View::Home);
    tap(&mut rt, "Lighting");
    assert_eq!(rt.state.view, View::Lighting);
    assert!(rt.find("card-Colour").is_some());
    tap(&mut rt, "Fans");
    assert_eq!(rt.state.view, View::Fans);
}

#[test]
fn dragging_a_curve_point_stays_legal() {
    let mut rt = fans_runtime((1040., 1400.));
    let before = rt.state.curve;
    let (x, y) = rt.find("point2").expect("curve point 2");
    rt.pointer_down(x, y);
    // Shove it hard: far hotter and far lower duty. The drag clamps to the
    // neighbours, so whatever the pointer does the curve stays valid.
    rt.pointer_move(x + 120.0, y + 60.0);
    rt.frame(1.0 / 60.0);
    rt.pointer_move(x - 120.0, y - 60.0);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x - 120.0, y - 60.0);
    rt.frame(1.0 / 60.0);
    assert_ne!(rt.state.curve, before, "the drag moved the point");
    assert_eq!(
        g5kbd_gui::backend::fan::curve_problem(&rt.state.curve),
        None,
        "the dragged curve is still legal"
    );
    assert!(rt.state.curve_dirty, "a drag marks the curve dirty");
}

#[test]
fn keyboard_input_reaches_the_hex_field() {
    use rune::{Key, KeyEvent, Mods};
    let mut rt = runtime(View::Lighting);
    let Some((x, y)) = rt.find("input") else {
        panic!("no hex field");
    };
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    for ch in ["f", "f", "0", "0", "6", "6"] {
        rt.key(KeyEvent {
            key: Key::Text(ch.into()),
            mods: Mods::default(),
        });
        rt.frame(0.0);
    }
    assert!(
        rt.state.hex_edit.text.contains("ff0066"),
        "typed hex lands in the field, got {:?}",
        rt.state.hex_edit.text
    );
}

#[test]
fn arrow_keys_edit_the_focused_curve_point() {
    use rune::{Key, KeyEvent, Mods};
    let mut rt = fans_runtime((1040., 1400.));
    let before = rt.state.curve[2];
    // Focus point 3 (index 2) with a tap, then drive it with the keyboard:
    // Right = +1C, Up = +1% duty, both through the same clamp as the drag.
    tap(&mut rt, "point2");
    for key in [Key::Right, Key::Up] {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.curve[2], [before[0] + 1, before[1] + 1]);
    assert_eq!(
        g5kbd_gui::backend::fan::curve_problem(&rt.state.curve),
        None,
        "keyboard edits stay legal"
    );
    assert!(
        rt.state.curve_dirty,
        "a keyboard edit marks the curve dirty"
    );
}

#[test]
fn stale_home_reading_is_labelled_with_liveness() {
    // Home shows the same snapshot as Fans: a stale one must carry the
    // same banner there, plus the daemon/watchdog liveness line.
    let rt = runtime_sized_with_fan(View::Home, (1040., 1400.), true);
    assert!(
        rt.find("stale-banner").is_some(),
        "Home labels a stale snapshot instead of presenting it as live"
    );
    assert!(rt.find("fan-liveness").is_some(), "Home shows liveness");
    let rt = runtime_sized_with_fan(View::Home, (1040., 1400.), false);
    assert!(
        rt.find("stale-banner").is_none(),
        "fresh Home has no banner"
    );
    assert!(rt.find("fan-liveness").is_some());
}

#[test]
fn aged_snapshot_is_stale_even_when_the_json_claims_running() {
    // Liveness is derived from the snapshot age at paint time: a fossil
    // whose published booleans say daemon=true, stale=false still gets
    // the stale banner on Home and Fans.
    let mut fossil = fixture_fan(false);
    fossil.daemon = true;
    fossil.stale = false;
    fossil.age_s = 300.;
    for view in [View::Home, View::Fans] {
        let rt = runtime_sized_fan(view, (1040., 1400.), fossil.clone());
        assert!(
            rt.find("stale-banner").is_some(),
            "{view:?} labels an aged snapshot stale regardless of the JSON booleans"
        );
        assert!(rt.find("fan-liveness").is_some());
    }
}

#[test]
fn stale_readings_are_labelled_not_presented_as_live() {
    // Fixture injected before the first frame: no tap needed, no daemon.
    let rt = runtime_sized_with_fan(View::Fans, (1040., 1400.), true);
    assert!(
        rt.find("stale-banner").is_some(),
        "a stale snapshot shows the stale banner instead of live gauges"
    );
}
