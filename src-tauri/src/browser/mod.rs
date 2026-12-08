use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum BrowserKind {
    Edge,
    Opera,
    Chrome,
    Firefox,
    Safari,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct BrowserInfo {
    pub kind: BrowserKind,
    pub supports_private: bool,
}

impl BrowserKind {
    pub fn info(self) -> BrowserInfo {
        BrowserInfo {
            kind: self,
            supports_private: self.private_flag().is_some(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            BrowserKind::Edge => "Edge",
            BrowserKind::Opera => "Opera",
            BrowserKind::Chrome => "Chrome",
            BrowserKind::Firefox => "Firefox",
            BrowserKind::Safari => "Safari",
        }
    }

    /// Command-line flag that opens a private window. Safari has none.
    fn private_flag(self) -> Option<&'static str> {
        match self {
            BrowserKind::Edge => Some("--inprivate"),
            BrowserKind::Opera => Some("--private"),
            BrowserKind::Chrome => Some("--incognito"),
            BrowserKind::Firefox => Some("--private-window"),
            BrowserKind::Safari => None,
        }
    }

    /// Browsers this OS can have. Safari only exists on macOS.
    fn all_for_os() -> Vec<BrowserKind> {
        use BrowserKind::*;
        if cfg!(target_os = "macos") {
            vec![Edge, Opera, Chrome, Firefox, Safari]
        } else {
            vec![Edge, Opera, Chrome, Firefox]
        }
    }

    fn not_installed(self) -> String {
        format!("{} is not installed", self.name())
    }
}

/// Accepts a DNS record name and returns the `https://` URL to open.
pub fn validate_hostname(name: &str) -> Result<String, String> {
    let host = name.trim().trim_end_matches('.').to_ascii_lowercase();
    let valid_label = |label: &str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if !host.is_empty() && host.len() <= 253 && host.split('.').all(valid_label) {
        Ok(format!("https://{host}"))
    } else {
        Err(format!("\"{name}\" can't be opened in a browser"))
    }
}

/// A program and its arguments, run without a shell.
#[derive(Debug, PartialEq)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
}

/// Browsers found on this machine; every browser for the OS if none is detected.
pub fn installed() -> Vec<BrowserKind> {
    let all = BrowserKind::all_for_os();
    let found: Vec<_> = all.iter().copied().filter(|kind| platform::is_installed(*kind)).collect();
    if found.is_empty() {
        all
    } else {
        found
    }
}

/// Opens `https://<hostname>` in the browser. Private mode is ignored for Safari.
pub fn open(kind: BrowserKind, private: bool, hostname: &str) -> Result<(), String> {
    let url = validate_hostname(hostname)?;
    let private = private && kind.private_flag().is_some();
    platform::open(kind, private, &url)
}

#[cfg(target_os = "macos")]
pub fn launch_plan(kind: BrowserKind, private: bool, url: &str) -> Launch {
    let mut args: Vec<String> = Vec::new();
    match kind.private_flag().filter(|_| private) {
        // A new instance is needed for `--args` to reach the browser; Chromium and Firefox
        // hand the URL over to the window that's already open.
        Some(flag) => {
            args.extend(["-n", "-b", platform::bundle_id(kind), "--args", flag, url].map(String::from))
        }
        None => args.extend(["-b", platform::bundle_id(kind), url].map(String::from)),
    }
    Launch { program: "open".into(), args }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{launch_plan, BrowserKind};
    use std::path::PathBuf;
    use std::process::Command;

    pub fn bundle_id(kind: BrowserKind) -> &'static str {
        match kind {
            BrowserKind::Edge => "com.microsoft.edgemac",
            BrowserKind::Opera => "com.operasoftware.Opera",
            BrowserKind::Chrome => "com.google.Chrome",
            BrowserKind::Firefox => "org.mozilla.firefox",
            BrowserKind::Safari => "com.apple.Safari",
        }
    }

    fn app_name(kind: BrowserKind) -> &'static str {
        match kind {
            BrowserKind::Edge => "Microsoft Edge.app",
            BrowserKind::Opera => "Opera.app",
            BrowserKind::Chrome => "Google Chrome.app",
            BrowserKind::Firefox => "Firefox.app",
            BrowserKind::Safari => "Safari.app",
        }
    }

    pub fn is_installed(kind: BrowserKind) -> bool {
        let mut dirs = vec![PathBuf::from("/Applications")];
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join("Applications"));
        }
        dirs.iter().any(|dir| dir.join(app_name(kind)).exists())
    }

    pub fn open(kind: BrowserKind, private: bool, url: &str) -> Result<(), String> {
        let launch = launch_plan(kind, private, url);
        let output = Command::new(&launch.program)
            .args(&launch.args)
            .output()
            .map_err(|e| format!("Failed to open {}: {e}", kind.name()))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(kind.not_installed())
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::BrowserKind;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    fn binaries(kind: BrowserKind) -> &'static [&'static str] {
        match kind {
            BrowserKind::Edge => &["microsoft-edge-stable", "microsoft-edge"],
            BrowserKind::Opera => &["opera"],
            BrowserKind::Chrome => &["google-chrome-stable", "google-chrome"],
            BrowserKind::Firefox => &["firefox"],
            BrowserKind::Safari => &[],
        }
    }

    fn find(kind: BrowserKind) -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        binaries(kind).iter().find_map(|name| {
            std::env::split_paths(&path)
                .map(|dir| dir.join(name))
                .find(|candidate| candidate.is_file())
        })
    }

    pub fn is_installed(kind: BrowserKind) -> bool {
        find(kind).is_some()
    }

    pub fn open(kind: BrowserKind, private: bool, url: &str) -> Result<(), String> {
        let exe = find(kind).ok_or_else(|| kind.not_installed())?;
        let mut command = Command::new(exe);
        if let Some(flag) = kind.private_flag().filter(|_| private) {
            command.arg(flag);
        }
        let mut child = command
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to open {}: {e}", kind.name()))?;
        // Reap the process when it exits (it often exits at once, handing the URL to a running browser).
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

#[cfg(windows)]
mod platform {
    use super::BrowserKind;
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_ANY,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn exe(kind: BrowserKind) -> Option<&'static str> {
        match kind {
            BrowserKind::Edge => Some("msedge.exe"),
            BrowserKind::Opera => Some("opera.exe"),
            BrowserKind::Chrome => Some("chrome.exe"),
            BrowserKind::Firefox => Some("firefox.exe"),
            BrowserKind::Safari => None,
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Browsers register their exe under "App Paths", which is also how `ShellExecuteW` finds them.
    pub fn is_installed(kind: BrowserKind) -> bool {
        let Some(exe) = exe(kind) else {
            return false;
        };
        let key = wide(&format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}"));
        [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].iter().any(|root: &HKEY| {
            // SAFETY: valid NUL-terminated key; no output buffers requested.
            let status = unsafe {
                RegGetValueW(
                    *root,
                    key.as_ptr(),
                    std::ptr::null(),
                    RRF_RT_ANY,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            status == 0
        })
    }

    pub fn open(kind: BrowserKind, private: bool, url: &str) -> Result<(), String> {
        let exe = exe(kind).ok_or_else(|| kind.not_installed())?;
        // `url` comes from validate_hostname: no spaces or quotes, so it is one argument.
        let params = match kind.private_flag().filter(|_| private) {
            Some(flag) => format!("{flag} {url}"),
            None => url.to_string(),
        };
        let (verb, file, params) = (wide("open"), wide(exe), wide(&params));
        // SAFETY: all strings are valid and NUL-terminated for the duration of the call.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                params.as_ptr(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecuteW returns a value greater than 32 on success.
        if result as isize > 32 {
            Ok(())
        } else {
            Err(kind.not_installed())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostname_becomes_https_url() {
        assert_eq!(validate_hostname("dev-app.example.com"), Ok("https://dev-app.example.com".into()));
    }

    #[test]
    fn hostname_is_lowercased() {
        assert_eq!(validate_hostname("Dev-App.Example.COM"), Ok("https://dev-app.example.com".into()));
    }

    #[test]
    fn invalid_hostnames_are_rejected() {
        let long_label = format!("{}.com", "a".repeat(64));
        let long_name = vec!["a".repeat(63); 4].join(".");
        for name in [
            "",
            "a b.com",
            "x.com\";calc",
            "$(calc).com",
            "*.dev.example.com",
            "-bad.example.com",
            "a..b.com",
            long_label.as_str(),
            long_name.as_str(),
        ] {
            assert!(validate_hostname(name).is_err(), "accepted {name:?}");
        }
    }

    #[test]
    fn only_safari_lacks_private_mode() {
        use BrowserKind::*;
        for kind in [Edge, Opera, Chrome, Firefox] {
            assert!(kind.info().supports_private, "{kind:?}");
        }
        assert!(!Safari.info().supports_private);
    }

    #[cfg(target_os = "macos")]
    mod macos {
        use super::super::*;

        fn launch(program: &str, args: &[&str]) -> Launch {
            Launch { program: program.into(), args: args.iter().map(|a| a.to_string()).collect() }
        }

        #[test]
        fn normal_mode_uses_bundle_id() {
            assert_eq!(
                launch_plan(BrowserKind::Chrome, false, "https://x"),
                launch("open", &["-b", "com.google.Chrome", "https://x"])
            );
        }

        #[test]
        fn private_mode_passes_flag_to_new_instance() {
            assert_eq!(
                launch_plan(BrowserKind::Chrome, true, "https://x"),
                launch("open", &["-n", "-b", "com.google.Chrome", "--args", "--incognito", "https://x"])
            );
            assert_eq!(
                launch_plan(BrowserKind::Firefox, true, "https://x"),
                launch("open", &["-n", "-b", "org.mozilla.firefox", "--args", "--private-window", "https://x"])
            );
        }

        #[test]
        fn safari_private_opens_normally() {
            assert_eq!(
                launch_plan(BrowserKind::Safari, true, "https://x"),
                launch_plan(BrowserKind::Safari, false, "https://x")
            );
        }
    }
}
