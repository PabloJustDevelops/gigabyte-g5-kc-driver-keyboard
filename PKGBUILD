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
        # makepkg looks local sources up by the name before "::"
        # relative to this directory, so subdirectory files are written
        # path::path; prepare() then copies the tree into $srcdir
        # (makepkg will not create the subdirectories when linking).
        "Cargo.toml"
        "Cargo.lock"
        "crates/core/Cargo.toml::crates/core/Cargo.toml"
        "crates/core/src/lib.rs::crates/core/src/lib.rs"
        "crates/core/src/cli.rs::crates/core/src/cli.rs"
        "crates/core/src/ec.rs::crates/core/src/ec.rs"
        "crates/core/src/fan.rs::crates/core/src/fan.rs"
        "crates/core/src/state.rs::crates/core/src/state.rs"
        "crates/core/src/units.rs::crates/core/src/units.rs"
        "crates/core/tests/vectors.rs::crates/core/tests/vectors.rs"
        "crates/core/testdata/curve_vectors.json::crates/core/testdata/curve_vectors.json"
        "src/g5kbd.py::src/g5kbd.py"
        "src/g5fan.py::src/g5fan.py"
        "systemd/g5kbd.service::systemd/g5kbd.service"
        "systemd/g5fan-watchdog.service::systemd/g5fan-watchdog.service"
        "systemd/system-sleep/g5kbd::systemd/system-sleep/g5kbd"
        "systemd/g5kbd-ec.conf::systemd/g5kbd-ec.conf"
        "systemd/g5kbd-modules-load.conf::systemd/g5kbd-modules-load.conf"
        "polkit/dev.g5kbd.fan.policy::polkit/dev.g5kbd.fan.policy"
        "kernel/g5kbd.c::kernel/g5kbd.c"
        "kernel/Makefile::kernel/Makefile"
        "kernel/99-g5kbd.rules::kernel/99-g5kbd.rules"
        "gui/Cargo.toml::gui/Cargo.toml"
        "gui/src/lib.rs::gui/src/lib.rs"
        "gui/src/main.rs::gui/src/main.rs"
        "gui/src/panel.rs::gui/src/panel.rs"
        "gui/src/views.rs::gui/src/views.rs"
        "gui/src/widgets.rs::gui/src/widgets.rs"
        "gui/src/theme.rs::gui/src/theme.rs"
        "gui/src/layout.rs::gui/src/layout.rs"
        "gui/src/motion.rs::gui/src/motion.rs"
        "gui/src/backend/mod.rs::gui/src/backend/mod.rs"
        "gui/src/backend/kbd.rs::gui/src/backend/kbd.rs"
        "gui/src/backend/fan.rs::gui/src/backend/fan.rs"
        "gui/tests/snapshot.rs::gui/tests/snapshot.rs"
        "gui/fonts/IBMPlexSans-Regular.ttf::gui/fonts/IBMPlexSans-Regular.ttf"
        "gui/fonts/IBMPlexSans-Bold.ttf::gui/fonts/IBMPlexSans-Bold.ttf"
        "gui/fonts/IBMPlexMono-Regular.ttf::gui/fonts/IBMPlexMono-Regular.ttf"
        "gui/fonts/OFL.txt::gui/fonts/OFL.txt"
        "gui/g5kbd-gui.desktop::gui/g5kbd-gui.desktop"
        "gui/icons/128x128.png::gui/icons/128x128.png"
        "gui/icons/32x32.png::gui/icons/32x32.png"
        "README.md"
        "docs/WINDOWS-RESEARCH.md::docs/WINDOWS-RESEARCH.md"
        "docs/FAN-RESEARCH.md::docs/FAN-RESEARCH.md"
        "docs/ROADMAP.md::docs/ROADMAP.md"
        "docs/VISUAL-REWORK.md::docs/VISUAL-REWORK.md")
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
            'SKIP')

prepare() {
  # Stage the tree at its real paths (see the source note above).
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
  mkdir -p "$srcdir/path/in"
  mkdir -p "$srcdir/polkit"
  mkdir -p "$srcdir/src"
  mkdir -p "$srcdir/systemd"
  mkdir -p "$srcdir/systemd/system-sleep"
  cp "$startdir/crates/core/Cargo.toml" "$srcdir/crates/core/Cargo.toml"
  cp "$startdir/crates/core/src/lib.rs" "$srcdir/crates/core/src/lib.rs"
  cp "$startdir/crates/core/src/cli.rs" "$srcdir/crates/core/src/cli.rs"
  cp "$startdir/crates/core/src/ec.rs" "$srcdir/crates/core/src/ec.rs"
  cp "$startdir/crates/core/src/fan.rs" "$srcdir/crates/core/src/fan.rs"
  cp "$startdir/crates/core/src/state.rs" "$srcdir/crates/core/src/state.rs"
  cp "$startdir/crates/core/src/units.rs" "$srcdir/crates/core/src/units.rs"
  cp "$startdir/crates/core/tests/vectors.rs" "$srcdir/crates/core/tests/vectors.rs"
  cp "$startdir/crates/core/testdata/curve_vectors.json" "$srcdir/crates/core/testdata/curve_vectors.json"
  cp "$startdir/src/g5kbd.py" "$srcdir/src/g5kbd.py"
  cp "$startdir/src/g5fan.py" "$srcdir/src/g5fan.py"
  cp "$startdir/systemd/g5kbd.service" "$srcdir/systemd/g5kbd.service"
  cp "$startdir/systemd/g5fan-watchdog.service" "$srcdir/systemd/g5fan-watchdog.service"
  cp "$startdir/systemd/system-sleep/g5kbd" "$srcdir/systemd/system-sleep/g5kbd"
  cp "$startdir/systemd/g5kbd-ec.conf" "$srcdir/systemd/g5kbd-ec.conf"
  cp "$startdir/systemd/g5kbd-modules-load.conf" "$srcdir/systemd/g5kbd-modules-load.conf"
  cp "$startdir/polkit/dev.g5kbd.fan.policy" "$srcdir/polkit/dev.g5kbd.fan.policy"
  cp "$startdir/kernel/g5kbd.c" "$srcdir/kernel/g5kbd.c"
  cp "$startdir/kernel/Makefile" "$srcdir/kernel/Makefile"
  cp "$startdir/kernel/99-g5kbd.rules" "$srcdir/kernel/99-g5kbd.rules"
  cp "$startdir/gui/Cargo.toml" "$srcdir/gui/Cargo.toml"
  cp "$startdir/gui/src/lib.rs" "$srcdir/gui/src/lib.rs"
  cp "$startdir/gui/src/main.rs" "$srcdir/gui/src/main.rs"
  cp "$startdir/gui/src/panel.rs" "$srcdir/gui/src/panel.rs"
  cp "$startdir/gui/src/views.rs" "$srcdir/gui/src/views.rs"
  cp "$startdir/gui/src/widgets.rs" "$srcdir/gui/src/widgets.rs"
  cp "$startdir/gui/src/theme.rs" "$srcdir/gui/src/theme.rs"
  cp "$startdir/gui/src/layout.rs" "$srcdir/gui/src/layout.rs"
  cp "$startdir/gui/src/motion.rs" "$srcdir/gui/src/motion.rs"
  cp "$startdir/gui/src/backend/mod.rs" "$srcdir/gui/src/backend/mod.rs"
  cp "$startdir/gui/src/backend/kbd.rs" "$srcdir/gui/src/backend/kbd.rs"
  cp "$startdir/gui/src/backend/fan.rs" "$srcdir/gui/src/backend/fan.rs"
  cp "$startdir/gui/tests/snapshot.rs" "$srcdir/gui/tests/snapshot.rs"
  cp "$startdir/gui/fonts/IBMPlexSans-Regular.ttf" "$srcdir/gui/fonts/IBMPlexSans-Regular.ttf"
  cp "$startdir/gui/fonts/IBMPlexSans-Bold.ttf" "$srcdir/gui/fonts/IBMPlexSans-Bold.ttf"
  cp "$startdir/gui/fonts/IBMPlexMono-Regular.ttf" "$srcdir/gui/fonts/IBMPlexMono-Regular.ttf"
  cp "$startdir/gui/fonts/OFL.txt" "$srcdir/gui/fonts/OFL.txt"
  cp "$startdir/gui/g5kbd-gui.desktop" "$srcdir/gui/g5kbd-gui.desktop"
  cp "$startdir/gui/icons/128x128.png" "$srcdir/gui/icons/128x128.png"
  cp "$startdir/gui/icons/32x32.png" "$srcdir/gui/icons/32x32.png"
  cp "$startdir/docs/WINDOWS-RESEARCH.md" "$srcdir/docs/WINDOWS-RESEARCH.md"
  cp "$startdir/docs/FAN-RESEARCH.md" "$srcdir/docs/FAN-RESEARCH.md"
  cp "$startdir/docs/ROADMAP.md" "$srcdir/docs/ROADMAP.md"
  cp "$startdir/docs/VISUAL-REWORK.md" "$srcdir/docs/VISUAL-REWORK.md"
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
