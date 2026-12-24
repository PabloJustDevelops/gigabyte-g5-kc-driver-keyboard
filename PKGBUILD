# Maintainer: PabloJustDevelops
# Build with:  makepkg -si   (inside this repo)
pkgname=g5kbd
pkgver=0.4.0
pkgrel=1
pkgdesc="Keyboard backlight and fan control for Gigabyte G5 (Clevo-ODM) laptops on Linux: kernel driver (CLV0001 -> rgb:kbd), CLIs and Rune panel"
arch=('x86_64')
url=""
license=('MIT' 'GPL2')
# The panel draws itself with Rune: it needs the Vulkan loader (wgpu) and
# the X11/Wayland client libraries it links against. Its fonts travel with
# the binary (embedded in the Rune theme crate), so no system font package
# is required; fontconfig stays for system font fallback. The Wayland
# backend is loaded at runtime, so libwayland-client is a hard dependency
# rather than optional.
depends=('python' 'vulkan-icd-loader' 'libxkbcommon' 'libxkbcommon-x11' 'libxcb' 'wayland' 'fontconfig')
makedepends=('linux-headers' 'rust' 'cargo' 'make' 'gcc' 'clang' 'lld' 'pkgconf' 'wayland' 'libxkbcommon' 'libxcb' 'fontconfig' 'freetype2' 'vulkan-headers')
source=(
        # makepkg stages local sources flat in $srcdir under the name
        # before the rename separator, and looks that name up in this
        # directory. The flat names below are unique (g5src-<path with
        # dashes>) and exist here as symlinks to their real files, so
        # duplicate basenames (two Cargo.toml, two lib.rs, two fan.rs)
        # cannot collide when linking, and a source package extracted
        # elsewhere carries the same flat files. prepare() restores
        # each file to its real path from the staged flat copy.
        # Publish with `makepkg --allsource`, NOT `--source`: --source
        # skips renamed ("name::path") entries, so the extracted
        # package would miss every g5src-* file and fail validation.
        # --allsource includes them and rebuilds cleanly from scratch
        # (verifysource + prepare verified on an extracted copy).
        "Cargo.toml"
        "Cargo.lock"
        "g5src-crates-core-Cargo.toml::crates/core/Cargo.toml"
        "g5src-crates-core-src-lib.rs::crates/core/src/lib.rs"
        "g5src-crates-core-src-cli.rs::crates/core/src/cli.rs"
        "g5src-crates-core-src-ec.rs::crates/core/src/ec.rs"
        "g5src-crates-core-src-fan.rs::crates/core/src/fan.rs"
        "g5src-crates-core-src-state.rs::crates/core/src/state.rs"
        "g5src-crates-core-src-units.rs::crates/core/src/units.rs"
        "g5src-crates-core-tests-vectors.rs::crates/core/tests/vectors.rs"
        "g5src-crates-core-testdata-curve_vectors.json::crates/core/testdata/curve_vectors.json"
        "g5src-src-g5kbd.py::src/g5kbd.py"
        "g5src-src-g5fan.py::src/g5fan.py"
        "g5src-systemd-g5kbd.service::systemd/g5kbd.service"
        "g5src-systemd-g5fan-watchdog.service::systemd/g5fan-watchdog.service"
        "g5src-systemd-system-sleep-g5kbd::systemd/system-sleep/g5kbd"
        "g5src-systemd-g5kbd-ec.conf::systemd/g5kbd-ec.conf"
        "g5src-systemd-g5kbd-modules-load.conf::systemd/g5kbd-modules-load.conf"
        "g5src-polkit-dev.g5kbd.fan.policy::polkit/dev.g5kbd.fan.policy"
        "g5src-kernel-g5kbd.c::kernel/g5kbd.c"
        "g5src-kernel-Makefile::kernel/Makefile"
        "g5src-kernel-99-g5kbd.rules::kernel/99-g5kbd.rules"
        "g5src-gui-Cargo.toml::gui/Cargo.toml"
        "g5src-gui-src-lib.rs::gui/src/lib.rs"
        "g5src-gui-src-main.rs::gui/src/main.rs"
        "g5src-gui-src-panel.rs::gui/src/panel.rs"
        "g5src-gui-src-views.rs::gui/src/views.rs"
        "g5src-gui-src-widgets.rs::gui/src/widgets.rs"
        "g5src-gui-src-theme.rs::gui/src/theme.rs"
        "g5src-gui-src-layout.rs::gui/src/layout.rs"
        "g5src-gui-src-motion.rs::gui/src/motion.rs"
        "g5src-gui-src-backend-mod.rs::gui/src/backend/mod.rs"
        "g5src-gui-src-backend-kbd.rs::gui/src/backend/kbd.rs"
        "g5src-gui-src-backend-fan.rs::gui/src/backend/fan.rs"
        "g5src-gui-tests-snapshot.rs::gui/tests/snapshot.rs"
        "g5src-gui-fonts-IBMPlexSans-Regular.ttf::gui/fonts/IBMPlexSans-Regular.ttf"
        "g5src-gui-fonts-IBMPlexSans-Bold.ttf::gui/fonts/IBMPlexSans-Bold.ttf"
        "g5src-gui-fonts-IBMPlexMono-Regular.ttf::gui/fonts/IBMPlexMono-Regular.ttf"
        "g5src-gui-fonts-OFL.txt::gui/fonts/OFL.txt"
        "g5src-gui-g5kbd-gui.desktop::gui/g5kbd-gui.desktop"
        "g5src-gui-icons-128x128.png::gui/icons/128x128.png"
        "g5src-gui-icons-32x32.png::gui/icons/32x32.png"
        "g5src-gui-icons-256x256.png::gui/icons/256x256.png"
        "g5src-gui-icons-g5kbd.svg::gui/icons/g5kbd.svg"
        "README.md"
        "g5src-docs-WINDOWS-RESEARCH.md::docs/WINDOWS-RESEARCH.md"
        "g5src-docs-FAN-RESEARCH.md::docs/FAN-RESEARCH.md"
        "g5src-docs-ROADMAP.md::docs/ROADMAP.md"
        "g5src-docs-VISUAL-REWORK.md::docs/VISUAL-REWORK.md")
sha256sums=(
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP'
            'SKIP')

prepare() {
  # Restore each staged flat source to its real path. The
  # copies come from $srcdir (where makepkg linked/flattened
  # them), never from $startdir paths: in an extracted source
  # package only the flat names exist.
  mkdir -p "$srcdir/crates/core"
  mkdir -p "$srcdir/crates/core/src"
  mkdir -p "$srcdir/crates/core/testdata"
  mkdir -p "$srcdir/crates/core/tests"
  mkdir -p "$srcdir/docs"
  mkdir -p "$srcdir/gui"
  mkdir -p "$srcdir/gui/fonts"
  mkdir -p "$srcdir/gui/icons"
  mkdir -p "$srcdir/gui/src"
  mkdir -p "$srcdir/gui/src/backend"
  mkdir -p "$srcdir/gui/tests"
  mkdir -p "$srcdir/kernel"
  mkdir -p "$srcdir/polkit"
  mkdir -p "$srcdir/src"
  mkdir -p "$srcdir/systemd"
  mkdir -p "$srcdir/systemd/system-sleep"
  cp "$srcdir/g5src-crates-core-Cargo.toml" "$srcdir/crates/core/Cargo.toml"
  cp "$srcdir/g5src-crates-core-src-lib.rs" "$srcdir/crates/core/src/lib.rs"
  cp "$srcdir/g5src-crates-core-src-cli.rs" "$srcdir/crates/core/src/cli.rs"
  cp "$srcdir/g5src-crates-core-src-ec.rs" "$srcdir/crates/core/src/ec.rs"
  cp "$srcdir/g5src-crates-core-src-fan.rs" "$srcdir/crates/core/src/fan.rs"
  cp "$srcdir/g5src-crates-core-src-state.rs" "$srcdir/crates/core/src/state.rs"
  cp "$srcdir/g5src-crates-core-src-units.rs" "$srcdir/crates/core/src/units.rs"
  cp "$srcdir/g5src-crates-core-tests-vectors.rs" "$srcdir/crates/core/tests/vectors.rs"
  cp "$srcdir/g5src-crates-core-testdata-curve_vectors.json" "$srcdir/crates/core/testdata/curve_vectors.json"
  cp "$srcdir/g5src-src-g5kbd.py" "$srcdir/src/g5kbd.py"
  cp "$srcdir/g5src-src-g5fan.py" "$srcdir/src/g5fan.py"
  cp "$srcdir/g5src-systemd-g5kbd.service" "$srcdir/systemd/g5kbd.service"
  cp "$srcdir/g5src-systemd-g5fan-watchdog.service" "$srcdir/systemd/g5fan-watchdog.service"
  cp "$srcdir/g5src-systemd-system-sleep-g5kbd" "$srcdir/systemd/system-sleep/g5kbd"
  cp "$srcdir/g5src-systemd-g5kbd-ec.conf" "$srcdir/systemd/g5kbd-ec.conf"
  cp "$srcdir/g5src-systemd-g5kbd-modules-load.conf" "$srcdir/systemd/g5kbd-modules-load.conf"
  cp "$srcdir/g5src-polkit-dev.g5kbd.fan.policy" "$srcdir/polkit/dev.g5kbd.fan.policy"
  cp "$srcdir/g5src-kernel-g5kbd.c" "$srcdir/kernel/g5kbd.c"
  cp "$srcdir/g5src-kernel-Makefile" "$srcdir/kernel/Makefile"
  cp "$srcdir/g5src-kernel-99-g5kbd.rules" "$srcdir/kernel/99-g5kbd.rules"
  cp "$srcdir/g5src-gui-Cargo.toml" "$srcdir/gui/Cargo.toml"
  cp "$srcdir/g5src-gui-src-lib.rs" "$srcdir/gui/src/lib.rs"
  cp "$srcdir/g5src-gui-src-main.rs" "$srcdir/gui/src/main.rs"
  cp "$srcdir/g5src-gui-src-panel.rs" "$srcdir/gui/src/panel.rs"
  cp "$srcdir/g5src-gui-src-views.rs" "$srcdir/gui/src/views.rs"
  cp "$srcdir/g5src-gui-src-widgets.rs" "$srcdir/gui/src/widgets.rs"
  cp "$srcdir/g5src-gui-src-theme.rs" "$srcdir/gui/src/theme.rs"
  cp "$srcdir/g5src-gui-src-layout.rs" "$srcdir/gui/src/layout.rs"
  cp "$srcdir/g5src-gui-src-motion.rs" "$srcdir/gui/src/motion.rs"
  cp "$srcdir/g5src-gui-src-backend-mod.rs" "$srcdir/gui/src/backend/mod.rs"
  cp "$srcdir/g5src-gui-src-backend-kbd.rs" "$srcdir/gui/src/backend/kbd.rs"
  cp "$srcdir/g5src-gui-src-backend-fan.rs" "$srcdir/gui/src/backend/fan.rs"
  cp "$srcdir/g5src-gui-tests-snapshot.rs" "$srcdir/gui/tests/snapshot.rs"
  cp "$srcdir/g5src-gui-fonts-IBMPlexSans-Regular.ttf" "$srcdir/gui/fonts/IBMPlexSans-Regular.ttf"
  cp "$srcdir/g5src-gui-fonts-IBMPlexSans-Bold.ttf" "$srcdir/gui/fonts/IBMPlexSans-Bold.ttf"
  cp "$srcdir/g5src-gui-fonts-IBMPlexMono-Regular.ttf" "$srcdir/gui/fonts/IBMPlexMono-Regular.ttf"
  cp "$srcdir/g5src-gui-fonts-OFL.txt" "$srcdir/gui/fonts/OFL.txt"
  cp "$srcdir/g5src-gui-g5kbd-gui.desktop" "$srcdir/gui/g5kbd-gui.desktop"
  cp "$srcdir/g5src-gui-icons-128x128.png" "$srcdir/gui/icons/128x128.png"
  cp "$srcdir/g5src-gui-icons-32x32.png" "$srcdir/gui/icons/32x32.png"
  cp "$srcdir/g5src-gui-icons-256x256.png" "$srcdir/gui/icons/256x256.png"
  cp "$srcdir/g5src-gui-icons-g5kbd.svg" "$srcdir/gui/icons/g5kbd.svg"
  cp "$srcdir/g5src-docs-WINDOWS-RESEARCH.md" "$srcdir/docs/WINDOWS-RESEARCH.md"
  cp "$srcdir/g5src-docs-FAN-RESEARCH.md" "$srcdir/docs/FAN-RESEARCH.md"
  cp "$srcdir/g5src-docs-ROADMAP.md" "$srcdir/docs/ROADMAP.md"
  cp "$srcdir/g5src-docs-VISUAL-REWORK.md" "$srcdir/docs/VISUAL-REWORK.md"
  # Pre-fetch the locked dependencies: build() runs --frozen, which
  # needs the whole graph already in CARGO_HOME (a cold cache fails
  # offline with exit 101).
  cargo fetch --locked --manifest-path "$srcdir/Cargo.toml"
}



build() {
  # --- kernel module against the running kernel's headers ---
  cd "$srcdir/kernel"
  make || make CC=clang LLVM=1
  # --- Rust side: a plain cargo build from the workspace root. Rune is
  # compiled as part of the binary; there is no web frontend and no Node
  # toolchain any more, and the shared core is a member rather than a second
  # copy of the curve maths.
  cd "$srcdir"
  cargo build --frozen --release --workspace
}

package() {
  # --- kernel module (one per running kernel; rebuild needed after updates) ---
  _krel="$(uname -r)"
  install -dm755 "$pkgdir/usr/lib/modules/$_krel/extra"
  install -m644 "$srcdir/kernel/g5kbd.ko" \
    "$pkgdir/usr/lib/modules/$_krel/extra/g5kbd.ko"
  # --- CLI + GUI ---
  install -Dm755 "$srcdir/src/g5kbd.py" "$pkgdir/usr/bin/g5kbd"
  install -Dm755 "$srcdir/src/g5fan.py" "$pkgdir/usr/bin/g5fan"
  # The workspace keeps one target directory at the repository root, so the
  # panel binary is not under gui/ any more.
  install -Dm755 "$srcdir/target/release/g5kbd-gui" \
    "$pkgdir/usr/bin/g5kbd-gui"
  # --- udev + systemd ---
  install -Dm644 "$srcdir/kernel/99-g5kbd.rules" \
    "$pkgdir/usr/lib/udev/rules.d/99-g5kbd.rules"
  install -Dm644 "$srcdir/systemd/g5kbd-ec.conf" \
    "$pkgdir/etc/modprobe.d/g5kbd.conf"
  # g5kbd (driver) and ec_sys (the EC window g5fan reads). install.sh installs
  # this same file to this same path — they used to ship one module each.
  install -Dm644 "$srcdir/systemd/g5kbd-modules-load.conf" \
    "$pkgdir/etc/modules-load.d/g5kbd.conf"
  install -Dm644 "$srcdir/systemd/g5kbd.service" \
    "$pkgdir/usr/lib/systemd/system/g5kbd.service"
  install -Dm755 "$srcdir/systemd/system-sleep/g5kbd" \
    "$pkgdir/usr/lib/systemd/system-sleep/g5kbd"
  install -Dm644 "$srcdir/systemd/g5fan-watchdog.service" \
    "$pkgdir/usr/lib/systemd/system/g5fan-watchdog.service"
  # Fan control is root-only (the EC is not group-writable), so the GUI goes
  # through polkit instead of sudo to get an authentication prompt.
  install -Dm644 "$srcdir/polkit/dev.g5kbd.fan.policy" \
    "$pkgdir/usr/share/polkit-1/actions/dev.g5kbd.fan.policy"
  # 0755, not 0700: the daemon writes as root, but `g5fan profile list` and
  # the state file are world-readable on purpose (see FAN-RESEARCH 4.1), so a
  # desktop user can look without elevating. install.sh uses the same mode.
  install -dm755 "$pkgdir/var/lib/g5fan"
  install -dm755 "$pkgdir/var/lib/g5kbd"
  # non-root control needs a group-writeable state dir (udev rule grants
  # the LED node itself to wheel)
  chgrp -R wheel "$pkgdir/var/lib/g5kbd"
  chmod 2775 "$pkgdir/var/lib/g5kbd"
  # --- docs ---
  install -Dm644 "$srcdir/README.md" "$pkgdir/usr/share/doc/g5kbd/README.md"
  install -Dm644 "$srcdir/docs/WINDOWS-RESEARCH.md" \
    "$pkgdir/usr/share/doc/g5kbd/WINDOWS-RESEARCH.md"
  install -Dm644 "$srcdir/docs/FAN-RESEARCH.md" \
    "$pkgdir/usr/share/doc/g5kbd/FAN-RESEARCH.md"
  install -Dm644 "$srcdir/docs/ROADMAP.md" \
    "$pkgdir/usr/share/doc/g5kbd/ROADMAP.md"
  install -Dm644 "$srcdir/docs/VISUAL-REWORK.md" \
    "$pkgdir/usr/share/doc/g5kbd/VISUAL-REWORK.md"
  # The bundled IBM Plex faces are compiled into the binary; the SIL OFL 1.1
  # requires the licence to be distributed with them.
  install -Dm644 "$srcdir/gui/fonts/OFL.txt" \
    "$pkgdir/usr/share/doc/g5kbd/fonts-OFL.txt"
}
