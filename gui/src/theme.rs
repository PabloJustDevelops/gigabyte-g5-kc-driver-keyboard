//! Colour palette, ported 1:1 from the web panel's styles.css so the native
//! app looks like the same product. Neutral near-black chrome; the only
//! saturated accent on screen is the live keyboard colour.
//!
//! Colours are `rune::Color`, built from the same hex strings the CLI accepts.
//! Components themselves (`Button`, `Switch`, `TextInput`, …) never read these
//! directly: they read semantic tokens from a `rune_kit::Kit`, which
//! `kit()` supplies (the OpenCode theme, dark appearance).

use rune::Color;
use rune_kit::Kit;

/// Build a `Color` from `RRGGBB` hex. Panics on invalid input; all call sites
/// use literals, and user input goes through `parse_hex` first.
fn col(hex: &str) -> Color {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    rune::color::hex(&format!("#{hex}")).expect("valid palette hex")
}

pub fn bg() -> Color {
    col("#0b0d10")
}
pub fn panel() -> Color {
    col("#14171c")
}
pub fn panel2() -> Color {
    col("#191d24")
}
pub fn field() -> Color {
    col("#101318")
}
pub fn line() -> Color {
    col("#272b33")
}
pub fn line_strong() -> Color {
    col("#3a3f4a")
}
pub fn text() -> Color {
    col("#eceff4")
}
pub fn muted() -> Color {
    col("#a2aab6")
}
pub fn faint() -> Color {
    col("#858e9d")
}
pub fn ok() -> Color {
    col("#3ddc84")
}
pub fn warn() -> Color {
    col("#ffb454")
}
pub fn danger() -> Color {
    col("#ff5c6c")
}
/// Resting accent (the LED default); the live accent follows the glow.
pub fn accent() -> Color {
    col("#00aaff")
}
pub fn white() -> Color {
    col("#ffffff")
}
pub fn black() -> Color {
    col("#000000")
}

/// The component theme: OpenCode's design tokens, dark appearance. One shared
/// `Kit` per appearance, like the gallery does — components read only this.
pub fn kit() -> &'static Kit {
    rune_theme_opencode::kit(true)
}

/// The live keyboard colour as a `Color`.
pub fn glow(red: u8, green: u8, blue: u8) -> Color {
    col(&hex_of(red, green, blue))
}

/// Rgba from `RRGGBB` hex text, or None. Same shape as the CLI accepts.
pub fn parse_hex(text: &str) -> Option<(u8, u8, u8)> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some(((v >> 16) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8))
}

pub fn hex_of(red: u8, green: u8, blue: u8) -> String {
    format!("{red:02x}{green:02x}{blue:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let (r, g, b) = parse_hex("00aaff").expect("valid hex");
        assert_eq!(hex_of(r, g, b), "00aaff");
        assert!(parse_hex("00aaf").is_none());
        assert!(parse_hex("00aaZZ").is_none());
        assert!(parse_hex("#ff0066").is_some(), "leading # is accepted");
    }
}
