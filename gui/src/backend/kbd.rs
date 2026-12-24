// Keyboard state, read from the same files the CLI itself uses:
// the saved state under /var/lib/g5kbd (written by `g5kbd color` etc.) and
// the per-user effect pid file. Nothing here talks to the EC directly.

use serde::{Deserialize, Serialize};

use super::{default_state_file, runtime_pid_file};

#[derive(Clone, Serialize)]
pub struct KbState {
    pub enabled: bool,
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub brightness: u8,
    pub effect_running: bool,
    pub backend: String,
}

#[derive(Deserialize)]
struct SavedState {
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    rgb: Option<Vec<u16>>,
    #[serde(default)]
    brightness: Option<u16>,
}

fn effect_pid() -> Option<i32> {
    let text = std::fs::read_to_string(runtime_pid_file()).ok()?;
    text.trim().parse::<i32>().ok()
}

fn pid_alive(pid: i32) -> bool {
    // kill(pid, 0) returns 0 if the process is alive, -1 otherwise
    let rc = unsafe { libc::kill(pid, 0) };
    rc == 0
}

pub fn effect_is_running() -> bool {
    effect_pid().is_some_and(pid_alive)
}

/// The mode ("breathe" / "cycle") of the effect process registered in the
/// pid file, read from its own command line (`g5kbd effect <mode> ...`).
///
/// The panel must not guess "breathe" for any live PID: releasing the
/// speed slider reapplies the running effect, and resending the wrong
/// mode (seen with a simulated `cycle` PID, which received
/// `effect breathe --speed 7`) silently replaces the user's effect.
pub fn running_effect_mode() -> Option<&'static str> {
    let pid = effect_pid()?;
    if !pid_alive(pid) {
        return None;
    }
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let tokens: Vec<String> = cmdline
        .split(|b| *b == 0)
        .filter(|t| !t.is_empty())
        .map(|t| String::from_utf8_lossy(t).into_owned())
        .collect();
    effect_mode_from_tokens(&tokens)
}

/// Pure core of `running_effect_mode`, so the parsing is unit-testable
/// without a live effect process.
fn effect_mode_from_tokens(tokens: &[String]) -> Option<&'static str> {
    // Preferred: the token right after `effect`.
    if let Some(pos) = tokens.iter().position(|t| t == "effect")
        && let Some(mode) = tokens.get(pos + 1)
    {
        return match mode.as_str() {
            "breathe" => Some("breathe"),
            "cycle" => Some("cycle"),
            _ => None,
        };
    }
    // Fallback: any exact mode token (e.g. a wrapper argv).
    tokens.iter().find_map(|t| match t.as_str() {
        "breathe" => Some("breathe"),
        "cycle" => Some("cycle"),
        _ => None,
    })
}

pub fn backend_name() -> String {
    if std::path::Path::new("/sys/class/leds/rgb:kbd").exists() {
        "led".into()
    } else {
        "ec".into()
    }
}

/// Read what the keyboard is doing right now. Blocking file reads, cheap —
/// but still call it from the background executor.
pub fn current_state() -> KbState {
    let mut st = KbState {
        enabled: true,
        red: 0,
        green: 0,
        blue: 200,
        brightness: 100,
        effect_running: false,
        backend: backend_name(),
    };

    if let Ok(text) = std::fs::read_to_string(default_state_file())
        && let Ok(saved) = serde_json::from_str::<SavedState>(&text)
    {
        st.enabled = saved.enabled.unwrap_or(true);
        if let Some(rgb) = saved.rgb
            && rgb.len() >= 3
        {
            st.red = (rgb[0] & 0xff) as u8;
            st.green = (rgb[1] & 0xff) as u8;
            st.blue = (rgb[2] & 0xff) as u8;
        }
        st.brightness = (saved.brightness.unwrap_or(100).min(100)) as u8;
    }
    st.effect_running = effect_is_running();
    st
}

#[cfg(test)]
mod tests {
    use super::effect_mode_from_tokens;

    fn toks(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn the_mode_after_effect_wins() {
        // The exact regression: a running cycle must not be read as breathe.
        assert_eq!(
            effect_mode_from_tokens(&toks(&[
                "python3",
                "/usr/bin/g5kbd",
                "effect",
                "cycle",
                "--speed",
                "8"
            ])),
            Some("cycle")
        );
        assert_eq!(
            effect_mode_from_tokens(&toks(&["g5kbd", "effect", "breathe", "--color", "ff0066"])),
            Some("breathe")
        );
    }

    #[test]
    fn non_effect_modes_and_unknown_argv_are_none() {
        assert_eq!(
            effect_mode_from_tokens(&toks(&["g5kbd", "effect", "stop"])),
            None
        );
        assert_eq!(effect_mode_from_tokens(&toks(&["sleep", "600"])), None);
        assert_eq!(effect_mode_from_tokens(&[]), None);
    }
}
