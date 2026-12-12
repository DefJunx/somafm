//! What the OS says about the listener's preferences.

/// Whether the OS asks for reduced motion (the Svelte `prefers-reduced-motion: reduce`).
/// Asked once at startup; the core applies it only to a first-run settings file.
///
/// Limits: Windows reads "Show animations in Windows"; macOS reads the Accessibility
/// "Reduce motion" default through `defaults` (unverified on a Mac); Linux reads GNOME's
/// `enable-animations` through `gsettings`. Anywhere that cannot be read, it is `false`.
pub fn prefers_reduced_motion() -> bool {
    imp()
}

#[cfg(windows)]
fn imp() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animations: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL (an i32) through pvParam.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animations as *mut i32).cast(),
            0,
        )
    };
    ok != 0 && animations == 0
}

#[cfg(target_os = "macos")]
fn imp() -> bool {
    command_output(
        "defaults",
        &["read", "com.apple.universalaccess", "reduceMotion"],
    )
    .is_some_and(|out| parse_defaults_bool(&out))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn imp() -> bool {
    command_output(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "enable-animations"],
    )
    .is_some_and(|out| parse_gsettings_animations(&out))
}

#[cfg(not(any(windows, unix)))]
fn imp() -> bool {
    false
}

#[cfg(unix)]
fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `defaults read` prints 1 or 0.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
fn parse_defaults_bool(out: &str) -> bool {
    out.trim() == "1"
}

/// `gsettings get ... enable-animations` prints `true` or `false`; reduced motion is `false`.
#[cfg_attr(not(any(test, all(unix, not(target_os = "macos")))), allow(dead_code))]
fn parse_gsettings_animations(out: &str) -> bool {
    out.trim() == "false"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_command_outputs() {
        assert!(parse_defaults_bool("1\n"));
        assert!(!parse_defaults_bool("0"));
        assert!(!parse_defaults_bool(""));
        assert!(parse_gsettings_animations("false\n"));
        assert!(!parse_gsettings_animations("true"));
        assert!(!parse_gsettings_animations(""));
    }

    #[test]
    fn asking_the_os_does_not_panic() {
        let _ = prefers_reduced_motion();
    }
}
