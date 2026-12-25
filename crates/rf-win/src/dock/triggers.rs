//! Keystrokes the dock sends to Windows on the user's behalf: the Windows key (the Start menu) and Win+A (quick settings and
//! the Windows 10 Action Center) and Win+N (the Windows 11 notification centre and calendar).
//!
//! ONLY as the direct answer to the user's click on the element that stands for it. Never at start-up, never from a timer, never to
//! "warm something up": a key that was not asked for is a surprise in whatever window is in front. Each press goes out in ONE
//! `SendInput` call, key down and key up together, with the modifier released at the end, so no other input can slip in between and
//! the Windows key is never left held.

/// One step of a key sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyStep {
    /// Virtual-key code.
    pub vk: u16,
    pub up: bool,
}

pub const VK_LWIN: u16 = 0x5B;
pub const VK_A: u16 = 0x41;
pub const VK_N: u16 = 0x4E;

/// The steps of "hold the Windows key, tap `key`, release the Windows key" (no `key`: the Windows key alone).
pub fn win_chord(key: Option<u16>) -> Vec<KeyStep> {
    let mut v = vec![KeyStep { vk: VK_LWIN, up: false }];
    if let Some(k) = key {
        v.push(KeyStep { vk: k, up: false });
        v.push(KeyStep { vk: k, up: true });
    }
    v.push(KeyStep { vk: VK_LWIN, up: true });
    v
}

/// Whether every key that goes down comes up again, last pressed first released (the sequence leaves nothing held).
pub fn is_balanced(steps: &[KeyStep]) -> bool {
    let mut held: Vec<u16> = Vec::new();
    for s in steps {
        if s.up {
            // a key may be released while a later one is still held (a tap inside a chord), but it has to be held
            match held.iter().rposition(|&k| k == s.vk) {
                Some(i) => {
                    held.remove(i);
                }
                None => return false,
            }
        } else {
            held.push(s.vk);
        }
    }
    held.is_empty()
}

/// The Start menu: a tap of the Windows key.
pub fn start_menu_steps() -> Vec<KeyStep> {
    win_chord(None)
}

/// Quick settings: Win+A. On Windows 10 the same chord opens Action Center and the quick action tiles live there.
pub fn quick_settings_steps() -> Vec<KeyStep> {
    win_chord(Some(VK_A))
}

/// The notification centre and the calendar. Win+N on Windows 11. Win+A on Windows 10 where Win+N does not exist and the
/// letter would fall through to the focused window as text (issue 2903). An unreadable build also sends Win+A because that
/// chord opens a panel on both versions and never types a letter.
pub fn notification_center_steps() -> Vec<KeyStep> {
    notification_center_steps_for_build(crate::osver::build())
}

/// [`notification_center_steps`] for a build number. Pure.
pub fn notification_center_steps_for_build(build: u32) -> Vec<KeyStep> {
    if build >= crate::osver::WIN11_BUILD {
        win_chord(Some(VK_N))
    } else {
        win_chord(Some(VK_A))
    }
}

/// Sends the steps in one `SendInput` call. Whether all of them were accepted (a window of a higher integrity level can block the
/// input; then nothing was sent).
pub fn send(steps: &[KeyStep]) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY};
    if steps.is_empty() || !is_balanced(steps) {
        return false;
    }
    let inputs: Vec<INPUT> = steps
        .iter()
        .map(|s| {
            // the Windows keys are "extended" keys
            let mut flags = if s.vk == VK_LWIN { KEYEVENTF_EXTENDEDKEY.0 } else { 0 };
            if s.up {
                flags |= KEYEVENTF_KEYUP.0;
            }
            INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(s.vk), wScan: 0, dwFlags: KEYBD_EVENT_FLAGS(flags), time: 0, dwExtraInfo: 0 } } }
        })
        .collect();
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) as usize == inputs.len() }
}

/// The user clicked the Windows logo: open the Start menu.
pub fn start_menu() -> bool {
    send(&start_menu_steps())
}

/// Windows' own menu of system tools (what a right click on its Start button gives): Win+X.
pub fn power_user_menu() -> bool {
    send(&win_chord(Some(0x58)))
}

/// The user clicked the network or the volume glyph: open quick settings.
pub fn quick_settings() -> bool {
    send(&quick_settings_steps())
}

/// The user clicked the clock or the bell: open the notification centre.
pub fn notification_center() -> bool {
    send(&notification_center_steps())
}

/// Open-Shell Menu's `StartMenu.exe`: the install folder its installer recorded (`HKLM\SOFTWARE\OpenShell\OpenShell`, value `Path`),
/// else the default `%ProgramFiles%\Open-Shell`. None when neither has a `StartMenu.exe`.
pub fn openshell_exe() -> Option<std::path::PathBuf> {
    let recorded = windows_registry::LOCAL_MACHINE.open(r"SOFTWARE\OpenShell\OpenShell").and_then(|k| k.get_string("Path")).ok();
    let program_files = std::env::var_os("ProgramFiles").map(std::path::PathBuf::from);
    find_openshell_exe(recorded.as_deref(), program_files.as_deref())
}

/// The lookup of [`openshell_exe`], with its inputs as arguments: the folder the installer recorded first, then
/// `<program_files>\Open-Shell`. A folder counts only if its `StartMenu.exe` is there.
pub fn find_openshell_exe(recorded: Option<&str>, program_files: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    if let Some(dir) = recorded.map(str::trim).filter(|d| !d.is_empty()) {
        let exe = std::path::PathBuf::from(dir).join("StartMenu.exe");
        if exe.is_file() {
            return Some(exe);
        }
    }
    let exe = program_files?.join("Open-Shell").join("StartMenu.exe");
    exe.is_file().then_some(exe)
}

/// Whether the dock hands the click or the Windows key to Open-Shell: it must be installed (`exe`) and its hook running.
pub fn should_open_openshell(exe: Option<&std::path::Path>, running: bool) -> bool {
    exe.is_some() && running
}

/// Whether a running Open-Shell Menu has its hook window (class `OpenShellMenu.CStartHookWindow`, created by its hook in Explorer).
/// Only then is `StartMenu.exe -toggle` answered by the running menu: without it that command would start Open-Shell's hooks.
pub fn openshell_running() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows::core::w;
    unsafe { FindWindowW(w!("OpenShellMenu.CStartHookWindow"), w!("StartHookWindow")).is_ok_and(|h| !h.is_invalid()) }
}

/// Opens Open-Shell Menu's own menu (`StartMenu.exe -toggle`) when it is installed and running. False: not installed, not running,
/// or the command could not start; then the caller keeps its own behaviour.
pub fn openshell_toggle() -> bool {
    let exe = openshell_exe();
    if !should_open_openshell(exe.as_deref(), exe.is_some() && openshell_running()) {
        return false;
    }
    exe.is_some_and(|exe| std::process::Command::new(exe).arg("-toggle").spawn().is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(vk: u16, up: bool) -> KeyStep {
        KeyStep { vk, up }
    }

    #[test]
    fn the_start_menu_is_a_tap_of_the_windows_key() {
        assert_eq!(start_menu_steps(), vec![k(VK_LWIN, false), k(VK_LWIN, true)]);
    }

    #[test]
    fn quick_settings_and_notifications_are_win_chords_released_in_reverse() {
        assert_eq!(quick_settings_steps(), vec![k(VK_LWIN, false), k(VK_A, false), k(VK_A, true), k(VK_LWIN, true)]);
        assert_eq!(notification_center_steps_for_build(22631), vec![k(VK_LWIN, false), k(VK_N, false), k(VK_N, true), k(VK_LWIN, true)]);
    }

    #[test]
    fn windows_10_gets_win_a_for_notifications_because_win_n_does_not_exist_there() {
        let win_a = vec![k(VK_LWIN, false), k(VK_A, false), k(VK_A, true), k(VK_LWIN, true)];
        let win_n = vec![k(VK_LWIN, false), k(VK_N, false), k(VK_N, true), k(VK_LWIN, true)];
        assert_eq!(notification_center_steps_for_build(19045), win_a);
        assert_eq!(notification_center_steps_for_build(21999), win_a);
        assert_eq!(notification_center_steps_for_build(0), win_a);
        assert_eq!(notification_center_steps_for_build(22000), win_n);
    }

    #[test]
    fn every_sequence_leaves_nothing_held() {
        for s in [start_menu_steps(), quick_settings_steps(), notification_center_steps(), win_chord(Some(0x41))] {
            assert!(is_balanced(&s), "{s:?}");
        }
    }

    #[test]
    fn unbalanced_sequences_are_recognised_and_never_sent() {
        assert!(!is_balanced(&[k(VK_LWIN, false)]));
        assert!(!is_balanced(&[k(VK_LWIN, true)]));
        assert!(!is_balanced(&[k(VK_LWIN, false), k(VK_A, false), k(VK_LWIN, true)]));
        // `send` refuses before it touches the input stream, so this is safe to run
        assert!(!send(&[]));
        assert!(!send(&[k(VK_LWIN, false)]));
    }

    /// A fresh folder under the temp folder, removed when the test ends (even when it fails).
    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("rf-openshell-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
        /// A folder with a `StartMenu.exe` in it, as an installed Open-Shell has.
        fn install(&self, rel: &str) -> std::path::PathBuf {
            let dir = self.0.join(rel);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("StartMenu.exe"), b"exe").unwrap();
            dir
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn openshell_is_found_in_the_folder_its_installer_recorded() {
        let t = TempDir::new("recorded");
        let recorded = t.install("custom");
        let found = find_openshell_exe(Some(recorded.to_str().unwrap()), None);
        assert_eq!(found, Some(recorded.join("StartMenu.exe")));
    }

    #[test]
    fn the_recorded_folder_wins_over_the_default_one() {
        let t = TempDir::new("both");
        let recorded = t.install("custom");
        let pf = t.0.join("pf");
        std::fs::create_dir_all(pf.join("Open-Shell")).unwrap();
        std::fs::write(pf.join("Open-Shell").join("StartMenu.exe"), b"exe").unwrap();
        // (both exist: the installer's record is the one used)
        let found = find_openshell_exe(Some(recorded.to_str().unwrap()), Some(&pf));
        assert_eq!(found, Some(recorded.join("StartMenu.exe")));
    }

    #[test]
    fn with_no_recorded_folder_the_default_program_files_folder_is_used() {
        let t = TempDir::new("default");
        let pf = t.0.join("pf");
        std::fs::create_dir_all(pf.join("Open-Shell")).unwrap();
        std::fs::write(pf.join("Open-Shell").join("StartMenu.exe"), b"exe").unwrap();
        assert_eq!(find_openshell_exe(None, Some(&pf)), Some(pf.join("Open-Shell").join("StartMenu.exe")));
        assert_eq!(find_openshell_exe(Some("   "), Some(&pf)), Some(pf.join("Open-Shell").join("StartMenu.exe")), "a blank record is no record");
    }

    #[test]
    fn a_recorded_folder_without_the_program_falls_back_to_the_default() {
        let t = TempDir::new("stale");
        let stale = t.0.join("moved-away");
        let pf = t.0.join("pf");
        std::fs::create_dir_all(pf.join("Open-Shell")).unwrap();
        std::fs::write(pf.join("Open-Shell").join("StartMenu.exe"), b"exe").unwrap();
        assert_eq!(find_openshell_exe(Some(stale.to_str().unwrap()), Some(&pf)), Some(pf.join("Open-Shell").join("StartMenu.exe")));
    }

    #[test]
    fn no_open_shell_anywhere_finds_nothing() {
        let t = TempDir::new("none");
        let pf = t.0.join("pf");
        std::fs::create_dir_all(&pf).unwrap();
        assert_eq!(find_openshell_exe(None, Some(&pf)), None);
        assert_eq!(find_openshell_exe(Some(t.0.join("nowhere").to_str().unwrap()), None), None);
        assert_eq!(find_openshell_exe(None, None), None, "no Program Files folder is known");
    }

    #[test]
    fn a_folder_without_start_menu_exe_is_not_open_shell() {
        let t = TempDir::new("wrongfile");
        let dir = t.0.join("dir");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Other.exe"), b"exe").unwrap();
        assert_eq!(find_openshell_exe(Some(dir.to_str().unwrap()), None), None);
    }

    #[test]
    fn the_dock_hands_over_only_when_open_shell_is_installed_and_running() {
        let exe = std::path::Path::new("C:\\Program Files\\Open-Shell\\StartMenu.exe");
        assert!(should_open_openshell(Some(exe), true));
        assert!(!should_open_openshell(Some(exe), false), "installed but not running: keep our own Start");
        assert!(!should_open_openshell(None, true), "running without a file to start: keep our own Start");
        assert!(!should_open_openshell(None, false));
    }
}
