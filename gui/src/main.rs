// g5kbd-gui — native panel for the Gigabyte G5 keyboard backlight and fans,
// rendered with Rune (GPU-accelerated, no web view, no Node toolchain).
//
// Every hardware change is delegated to the `g5kbd`/`g5fan` CLIs exactly as
// before — they remain the single source of truth for the protocol, state
// persistence, the fan daemon and the polkit scope:
//
//   Rune app  --std::process::Command-->  g5kbd / g5fan CLI
//                (LED node / EC)          (root via pkexec only for fan writes)

use rune::{AppSpec, Cx, El};

use g5kbd_gui::panel::{self, Panel};

fn view(s: &Panel, cx: &mut Cx<Panel>) -> El {
    panel::view(s, cx)
}

fn main() {
    // 1040×680 is the shipped window: wide enough for the curve graph next to
    // the gauges, small enough for a laptop screen. The runtime polls the
    // keyboard every second and the fan snapshot every three (see
    // `Panel::poll`), so nothing here ever blocks a frame on the hardware.
    rune::run(AppSpec::<Panel> {
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        min_size: Some((720., 600.)),
        scenes: &[
            ("home", |_| {}),
            ("lighting", |s: &mut Panel| {
                s.view = g5kbd_gui::panel::View::Lighting
            }),
            ("profiles", |s: &mut Panel| {
                s.view = g5kbd_gui::panel::View::Profiles
            }),
            ("fans", |s: &mut Panel| {
                s.view = g5kbd_gui::panel::View::Fans
            }),
        ],
        poll: Some(Panel::poll),
        ..AppSpec::new("g5kbd — Gigabyte G5", (1040., 680.), Panel::init, view)
    });
}
