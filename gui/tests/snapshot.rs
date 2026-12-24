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

use g5kbd_gui::panel::{self, Panel, View};

/// One headless panel, already framed once. `size` defaults to the shipped
/// window; pass a taller one when the test drives something below the fold
/// (the content scrolls in the app, the headless driver does not scroll for
/// you).
fn runtime_sized(view: View, size: (f32, f32)) -> Runtime<Panel> {
    let mut s = Panel::init();
    s.view = view;
    // `Panel::poll` is wired by the app shell, not by `Runtime::new`, so no
    // background CLI spawns here — only the two cheap reads in `init`.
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
    // Without the daemon there is no reading, and the view says so instead
    // of drawing gauges from stale numbers.
    if rt.state.fan.is_some() {
        assert!(rt.find("card-Mode").is_some());
        assert!(rt.find("card-Curve").is_some());
        assert!(rt.find("graph").is_some());
    } else {
        assert!(rt.find("card-Fans").is_some());
    }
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
    let mut rt = runtime_sized(View::Fans, (1040., 1400.));
    if rt.state.fan.is_none() {
        // The graph only exists with a reading; without hardware there is
        // nothing to drag.
        return;
    }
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
