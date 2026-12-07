//! Custom first-run installer. The portable `moonpool.exe` you download doubles as
//! its own installer: on first launch (running from outside the install dir) the
//! frontend shows a skinned install card that calls `perform_install`, which copies
//! the exe into place, makes shortcuts, and registers an uninstall entry.
//!
//! Install location is `%USERPROFILE%\.moonpool` on purpose: it's per-user (no UAC),
//! it's the same dir the updater's self-replace targets, AND - the reason it moved
//! here from `%LOCALAPPDATA%\Moonpool` on 2026-09-11 - it is never under
//! `%LOCALAPPDATA%`/`%APPDATA%`. A Windows app distributed as an MSIX/Store package
//! (the Claude desktop app is one) gets a private virtualized AppData overlay for
//! itself AND everything it spawns: any AppData-based install can get silently
//! shadowed, both its data files and the exe itself, so an MCP server Claude spawns
//! from a shadowed exe path can never see a fresh build again. A path outside AppData
//! entirely can't be redirected. There is deliberately no automatic migration of an
//! existing `%LOCALAPPDATA%\Moonpool` install: with essentially no real installed base
//! yet, silently rewriting shortcuts/registry/`~/.claude.json` for near-zero users
//! isn't worth the risk of corrupting `~/.claude.json` (every Claude Code session's
//! config, not just Moonpool's) on the rare machine that does have an old install - see
//! memory `claude-msix-appdata-virtualization` for the full investigation and that
//! decision. Move an existing install by hand if/when it matters.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use tauri::AppHandle;

use crate::platform;

const APP_NAME: &str = "Moonpool";
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Moonpool";

/// The app folder name under the user profile. Debug builds (`cargo tauri dev`, `cargo test`)
/// use their own folder so a dev run never touches the installed app's config, webview profile
/// or logs.
pub const DIR_NAME: &str = if cfg!(debug_assertions) {
    ".moonpool-dev"
} else {
    ".moonpool"
};

/// `%USERPROFILE%\.moonpool` (`.moonpool-dev` in debug builds), the per-user install dir.
/// Deliberately not under `%LOCALAPPDATA%`/`%APPDATA%` - see the module doc comment above.
/// Empirically verified unshadowed by Claude's container on 2026-09-11 (write via the
/// in-container Bash tool, read back via the out-of-container PowerShell tool: identical bytes
/// and mtime both directions, no shadow copy created).
pub fn install_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(DIR_NAME))
}

/// The installed exe path, `<install_dir>\moonpool.exe`.
fn installed_exe() -> Option<PathBuf> {
    install_dir().map(|d| d.join("moonpool.exe"))
}

/// Are we running from inside the install dir (i.e. already installed)?
pub fn is_installed() -> bool {
    match (std::env::current_exe(), install_dir()) {
        (Ok(cur), Some(dir)) => {
            let cur = cur.canonicalize().unwrap_or(cur);
            let dir = dir.canonicalize().unwrap_or(dir);
            cur.starts_with(&dir)
        }
        _ => false,
    }
}

/// Should the app show the install card instead of booting the hub? True only in
/// release builds run from outside the install dir. Dev builds (`cargo tauri dev`)
/// always boot the hub so development isn't interrupted by the installer.
pub fn needs_setup() -> bool {
    // The custom installer (LOCALAPPDATA copy, shortcuts, registry) is Windows-only.
    // On other platforms there's nothing to install into, and returning true would
    // strand a release build on an install card whose `perform_install` fails with
    // "no LOCALAPPDATA" - so non-Windows always boots the hub directly.
    if !cfg!(windows) {
        return false;
    }
    // A portable exe (flag file beside it) boots the hub directly - it deliberately
    // runs from outside the install dir, so `is_installed()` is false there too.
    !cfg!(debug_assertions) && !is_installed() && !crate::portable::is_portable()
}

#[derive(Serialize)]
pub struct SetupState {
    /// Show the install card (release build, not yet installed).
    pub needs_setup: bool,
    /// Running from the install dir already.
    pub installed: bool,
    /// A prior install exists on disk even if this exe is the portable one.
    pub existing: bool,
    pub version: String,
    pub build_date: String,
    pub install_dir: String,
    /// The installed version when it is newer than this exe and this exe is not the
    /// installed copy: the card then offers to open that install instead of downgrading it.
    /// `None` when not newer, when the installed exe is missing, or when the registry can't
    /// say (behaves as before).
    pub newer_installed: Option<String>,
    /// The installed exe, for the card's "Open Moonpool" hand-off.
    pub installed_exe: String,
}

/// Tell the frontend whether to show the install card or boot straight to the hub.
#[tauri::command]
pub fn setup_state() -> SetupState {
    let dir = install_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_default();
    let existing = installed_exe().map(|p| p.exists()).unwrap_or(false);
    let installed = is_installed();
    // Only when the installed exe is really there: a stale uninstall key over a deleted
    // folder must not trade the Install button for an "Open" that launches nothing.
    let newer_installed = if installed || !existing {
        None
    } else {
        newer_than(
            installed_display_version().as_deref(),
            env!("CARGO_PKG_VERSION"),
        )
    };
    SetupState {
        needs_setup: needs_setup(),
        installed,
        existing,
        version: env!("CARGO_PKG_VERSION").to_string(),
        build_date: env!("MOONPOOL_BUILD_DATE").to_string(),
        install_dir: dir,
        newer_installed,
        installed_exe: installed_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
    }
}

/// `installed` when it is a strictly newer semver than `current`. Anything unparseable or
/// missing is `None`: an unknown installed version must not block an install.
fn newer_than(installed: Option<&str>, current: &str) -> Option<String> {
    let inst = installed?.trim();
    let new = semver::Version::parse(inst.trim_start_matches('v')).ok()?;
    let cur = semver::Version::parse(current.trim_start_matches('v')).ok()?;
    (new > cur).then(|| inst.trim_start_matches('v').to_string())
}

/// The installed version as "Installed apps" records it (`DisplayVersion` under the
/// uninstall key, kept current by `update_display_version`). `None` when there is no
/// install or the read fails.
fn installed_display_version() -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let mut c = Command::new("reg");
    c.args(["query", UNINSTALL_KEY, "/v", "DisplayVersion"]);
    platform::hidden(&mut c);
    let out = c.output().ok()?;
    if !out.status.success() {
        return None;
    }
    parse_reg_value(&String::from_utf8_lossy(&out.stdout), "DisplayVersion")
}

/// Pull one `REG_SZ` value out of `reg query` output, whose value lines read
/// `    <name>    REG_SZ    <data>`.
fn parse_reg_value(out: &str, name: &str) -> Option<String> {
    out.lines().find_map(|l| {
        let mut parts = l.split_whitespace();
        (parts.next()? == name && parts.next()? == "REG_SZ")
            .then(|| parts.collect::<Vec<_>>().join(" "))
            .filter(|v| !v.is_empty())
    })
}

/// Copy this exe into the install dir, create shortcuts, and register uninstall.
/// Returns the installed exe path so the frontend can relaunch it.
#[tauri::command]
pub fn perform_install(desktop_shortcut: bool) -> Result<String, String> {
    let dir = install_dir().ok_or("no LOCALAPPDATA")?;
    let target = dir.join("moonpool.exe");
    let src = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;

    std::fs::create_dir_all(&dir).map_err(|e| format!("create install dir: {e}"))?;

    // If we're somehow already the installed copy, don't copy onto ourselves.
    if src.canonicalize().ok() != target.canonicalize().ok() {
        replace_exe(&src, &target)?;
    }

    // Shortcuts are a convenience: a failure here must not stop the install from
    // registering its uninstall entry, or the exe is left in place with no way to
    // remove it from "Installed apps".
    let start_menu = start_menu_dir().map(|d| d.join("Moonpool.lnk"));
    if let Some(lnk) = &start_menu {
        if let Err(e) = create_shortcut(lnk, &target) {
            eprintln!("moonpool: Start Menu shortcut not created ({e})");
        }
    }
    if desktop_shortcut {
        if let Some(desk) = desktop_dir() {
            if let Err(e) = create_shortcut(&desk.join("Moonpool.lnk"), &target) {
                eprintln!("moonpool: Desktop shortcut not created ({e})");
            }
        }
    }

    register_uninstall(&dir, &target)?;
    Ok(target.display().to_string())
}

/// Copy `src` over `target`. An existing `target` may be running (a reinstall while a
/// `moonpool.exe mcp` helper an agent session started is still alive), and a running exe
/// can't be overwritten, so it is renamed aside first with the updater's naming rule
/// (`update::step_aside`; `cleanup_old` sweeps it on a later startup). If the copy then
/// fails, the original is put back so the install is left as it was.
fn replace_exe(src: &Path, target: &Path) -> Result<(), String> {
    let aside = if target.exists() {
        Some(crate::update::step_aside(target).map_err(|e| format!("move old exe aside: {e}"))?)
    } else {
        None
    };
    if let Err(e) = std::fs::copy(src, target) {
        if let Some(aside) = &aside {
            let _ = std::fs::remove_file(target);
            let _ = std::fs::rename(aside, target);
        }
        return Err(format!("copy exe: {e}"));
    }
    Ok(())
}

/// Spawn `exe` and quit this process, handing off cleanly. The child is told to wait
/// for THIS process to exit (`--wait-pid`) before it builds anything, so it doesn't
/// race the per-copy lock (`instance`) we still hold and get routed back into us (which, for
/// the installer, would just re-show the install card instead of booting the copy).
pub fn relaunch_and_exit(app: &AppHandle, exe: &Path) {
    let mut c = Command::new(exe);
    c.arg("--wait-pid").arg(std::process::id().to_string());
    platform::hidden(&mut c);
    crate::set_child_webview2_dir(&mut c);
    let _ = c.spawn();
    app.exit(0);
}

/// Launch the installed exe and quit this (portable) process.
#[tauri::command]
pub fn launch_installed_and_exit(app: AppHandle, exe: String) {
    relaunch_and_exit(&app, Path::new(&exe));
}

/// A download that has not been installed yet shares the installed copy's identity
/// (`instance::copy_id` is `None` for both), so launching it while the installed hub runs
/// would only surface that hub and the install would silently never happen. Say so in a
/// native message box (this runs before Tauri builds any window) and exit.
pub fn exit_close_running_first() -> ! {
    #[cfg(windows)]
    unsafe {
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{
            MessageBoxW, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND,
        };
        MessageBoxW(
            None,
            w!("Close Moonpool, then run the downloaded file again."),
            w!("Moonpool"),
            MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
        );
    }
    std::process::exit(1);
}

/// Quit the app outright. Used by the installer's close button: the installer
/// window is frameless (no OS titlebar), so without this the only way out before
/// installing is Alt+F4 / Task Manager.
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

// --- uninstall -------------------------------------------------------------

/// Handle a `--uninstall` invocation (called from run() before the app builds).
/// Removes shortcuts + registry, then schedules deletion of the install dir via a
/// detached cmd (we can't delete our own running exe directly).
pub fn run_uninstall() {
    // Only the installed copy uninstalls. `--uninstall` on any other copy (a download not
    // yet installed, a portable copy, a dev build) would otherwise tear down the real
    // install's shortcuts, registry entry and folder.
    if !is_installed() {
        eprintln!("moonpool: --uninstall ignored: only the installed copy can uninstall");
        std::process::exit(1);
    }
    remove_shortcuts();
    remove_uninstall_key();

    if let Some(dir) = install_dir() {
        // Detached: wait for THIS exe to exit (so its dir isn't locked), then remove
        // the whole install dir. Done in PowerShell, not `cmd /c "... & rmdir ..."`:
        // `cmd /c` strips the outer quotes it's handed and unbalances the quoted path
        // ("syntax is incorrect"), so the delete silently never ran. PowerShell takes
        // the path as a single-quoted literal and retries until the lock clears, and
        // -Recurse -Force clears the seeded dashboards tree too.
        // Stop any OTHER running installed Moonpool first (a hub left open holds
        // moonpool.exe locked, which is what made the delete fail and left the folder
        // behind - and a leftover folder is exactly what makes Windows' Program
        // Compatibility Assistant claim the uninstall failed). Then retry for ~30s.
        // Only processes whose exe lives in the install dir: a portable Moonpool copy
        // elsewhere is a separate launcher and must keep running.
        let script = uninstall_script(&dir);
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        platform::hidden(&mut c);
        let _ = c.spawn();
    }
    std::process::exit(0);
}

/// `dir` as a single-quoted PowerShell literal body (`'` doubled).
fn ps_quote(dir: &Path) -> String {
    dir.display().to_string().replace('\'', "''")
}

/// PowerShell pipeline that yields every running `moonpool` process whose exe lives inside
/// `dir` (and nothing else: a portable copy elsewhere, or a folder that merely shares `dir`'s
/// name as a prefix, is excluded by the trailing separator).
fn copy_processes_ps(dir: &Path) -> String {
    let dir_s = ps_quote(dir);
    format!(
        "$d='{dir_s}'.TrimEnd('\\')+'\\';\
         Get-Process moonpool -ErrorAction SilentlyContinue|Where-Object {{$_.Path -and $_.Path.StartsWith($d,[System.StringComparison]::OrdinalIgnoreCase)}}"
    )
}

/// The detached uninstall cleanup: stop this install's other processes, then remove `dir`.
fn uninstall_script(dir: &Path) -> String {
    let dir_s = ps_quote(dir);
    format!(
        "{}|Stop-Process -Force -ErrorAction SilentlyContinue;\
         Start-Sleep -Milliseconds 400;\
         for($i=0;$i -lt 60;$i++){{try{{Remove-Item -LiteralPath '{dir_s}' -Recurse -Force -ErrorAction Stop;break}}catch{{Start-Sleep -Milliseconds 500}}}}",
        copy_processes_ps(dir)
    )
}

fn remove_shortcuts() {
    if let Some(d) = start_menu_dir() {
        let _ = std::fs::remove_file(d.join("Moonpool.lnk"));
    }
    if let Some(d) = desktop_dir() {
        let _ = std::fs::remove_file(d.join("Moonpool.lnk"));
    }
}

// --- shortcut + registry helpers ------------------------------------------

fn start_menu_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"))
}

/// The real Desktop via the known-folder API. Not `%USERPROFILE%\Desktop`: OneDrive
/// backup (on by default on Windows 11) moves the Desktop into the OneDrive folder, and
/// a shortcut written to the old path lands somewhere the user never sees.
fn desktop_dir() -> Option<PathBuf> {
    dirs::desktop_dir()
}

/// Create a .lnk via WScript.Shell (PowerShell), matching the codebase's existing
/// pattern of shelling out to PowerShell for Windows-only shell work.
fn create_shortcut(lnk: &Path, target: &Path) -> Result<(), String> {
    let lnk_s = lnk.to_string_lossy().replace('\'', "''");
    let target_s = target.to_string_lossy().replace('\'', "''");
    let workdir_s = target
        .parent()
        .map(|p| p.to_string_lossy().replace('\'', "''"))
        .unwrap_or_default();
    let script = format!(
        "$w = New-Object -ComObject WScript.Shell; \
         $s = $w.CreateShortcut('{lnk_s}'); \
         $s.TargetPath = '{target_s}'; \
         $s.WorkingDirectory = '{workdir_s}'; \
         $s.IconLocation = '{target_s},0'; \
         $s.Description = 'Moonpool'; \
         $s.Save()"
    );
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-Command", &script]);
    platform::hidden(&mut c);
    c.status()
        .map(|s| s.success())
        .map_err(|e| format!("shortcut: {e}"))
        .and_then(|ok| {
            if ok {
                Ok(())
            } else {
                Err("shortcut failed".into())
            }
        })
}

/// Today's date as the `yyyyMMdd` string "Installed apps" expects for `InstallDate`.
/// Done by hand (civil-from-days) rather than pulling in a date crate for one value.
fn install_date_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Howard Hinnant's civil_from_days, shifted to an era starting 0000-03-01.
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = era * 400 + yoe + i64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}")
}

/// Total size of a directory tree in bytes (best effort; unreadable entries skipped).
fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(_) => e.metadata().map(|m| m.len()).unwrap_or(0),
            Err(_) => 0,
        })
        .sum()
}

fn register_uninstall(dir: &Path, exe: &Path) -> Result<(), String> {
    let version = env!("CARGO_PKG_VERSION");
    let exe_s = exe.display().to_string();
    let dir_s = dir.display().to_string();
    let uninstall_cmd = format!("\"{exe_s}\" --uninstall");

    // "Installed apps" shows size and date from these; without them the row lists
    // blank and sorts oddly under "Date installed". EstimatedSize is in KB.
    let size_kb = (dir_size(dir) / 1024).max(1).to_string();
    let install_date = install_date_stamp();

    let values: [(&str, &str, &str); 11] = [
        ("DisplayName", "REG_SZ", APP_NAME),
        ("DisplayVersion", "REG_SZ", version),
        ("Publisher", "REG_SZ", "Justin Keener"),
        ("DisplayIcon", "REG_SZ", &exe_s),
        ("InstallLocation", "REG_SZ", &dir_s),
        ("UninstallString", "REG_SZ", &uninstall_cmd),
        // Same command: the uninstall is already non-interactive.
        ("QuietUninstallString", "REG_SZ", &uninstall_cmd),
        ("EstimatedSize", "REG_DWORD", &size_kb),
        ("InstallDate", "REG_SZ", &install_date),
        ("NoModify", "REG_DWORD", "1"),
        ("NoRepair", "REG_DWORD", "1"),
    ];
    for (name, ty, data) in values {
        let mut c = Command::new("reg");
        c.args(["add", UNINSTALL_KEY, "/v", name, "/t", ty, "/d", data, "/f"]);
        platform::hidden(&mut c);
        let ok = c.status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            return Err(format!("registry write failed for {name}"));
        }
    }
    Ok(())
}

/// Rewrite just the `DisplayVersion` value under the uninstall key, so "Installed
/// apps" tracks the version after a self-update. The updater swaps the exe bytes in
/// place but never re-runs `register_uninstall`, so without this the row stays stuck
/// at whatever version first installed. Best-effort and a no-op when not installed
/// (portable / dev / run-in-place), where the key does not exist and must not be
/// created. `version` is the plain semver, no leading `v`.
#[cfg(windows)]
pub fn update_display_version(version: &str) {
    if !is_installed() {
        return;
    }
    let mut c = Command::new("reg");
    c.args([
        "add",
        UNINSTALL_KEY,
        "/v",
        "DisplayVersion",
        "/t",
        "REG_SZ",
        "/d",
        version,
        "/f",
    ]);
    platform::hidden(&mut c);
    let _ = c.status();
}

fn remove_uninstall_key() {
    let mut c = Command::new("reg");
    c.args(["delete", UNINSTALL_KEY, "/f"]);
    platform::hidden(&mut c);
    let _ = c.status();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty temp folder for one test.
    fn scratch(tag: &str) -> PathBuf {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("moonpool-{tag}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Open `path` the way a running exe image is held: others may read and rename it, but
    /// not write it. `delete: false` also refuses deletion, like an exe still running from
    /// a previous `.old`.
    #[cfg(windows)]
    fn hold(path: &Path, delete: bool) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x1;
        const FILE_SHARE_DELETE: u32 = 0x4;
        let share = if delete {
            FILE_SHARE_READ | FILE_SHARE_DELETE
        } else {
            FILE_SHARE_READ
        };
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(share)
            .open(path)
            .unwrap()
    }

    #[test]
    fn replace_exe_into_an_empty_dir_just_copies() {
        let dir = scratch("inst-fresh");
        let src = dir.join("download.exe");
        let target = dir.join("moonpool.exe");
        std::fs::write(&src, b"new").unwrap();
        replace_exe(&src, &target).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"new");
        assert!(!target.with_extension("old").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_exe_puts_the_original_back_when_the_copy_fails() {
        let dir = scratch("inst-rollback");
        let target = dir.join("moonpool.exe");
        std::fs::write(&target, b"installed").unwrap();
        let err = replace_exe(&dir.join("missing.exe"), &target).unwrap_err();
        assert!(err.starts_with("copy exe:"), "{err}");
        assert_eq!(std::fs::read(&target).unwrap(), b"installed");
        assert!(!target.with_extension("old").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reinstall while the installed exe is in use (an agent's `moonpool.exe mcp`): a plain
    /// copy onto it fails, so it must be renamed to `.old` first.
    #[cfg(windows)]
    #[test]
    fn replace_exe_moves_an_in_use_exe_aside() {
        let dir = scratch("inst-inuse");
        let src = dir.join("download.exe");
        let target = dir.join("moonpool.exe");
        std::fs::write(&src, b"new").unwrap();
        std::fs::write(&target, b"installed").unwrap();
        let running = hold(&target, true);
        assert!(
            std::fs::copy(&src, &target).is_err(),
            "the hold must block a plain copy"
        );
        replace_exe(&src, &target).unwrap();
        drop(running);
        assert_eq!(std::fs::read(&target).unwrap(), b"new");
        assert_eq!(
            std::fs::read(target.with_extension("old")).unwrap(),
            b"installed"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The previous `.old` is itself still running and can't be removed: step aside to
    /// `.old-<pid>` instead, leaving the locked `.old` alone.
    #[cfg(windows)]
    #[test]
    fn replace_exe_uses_a_pid_name_when_old_is_locked() {
        let dir = scratch("inst-oldlocked");
        let src = dir.join("download.exe");
        let target = dir.join("moonpool.exe");
        let old = target.with_extension("old");
        std::fs::write(&src, b"new").unwrap();
        std::fs::write(&target, b"installed").unwrap();
        std::fs::write(&old, b"older").unwrap();
        let older_running = hold(&old, false);
        let running = hold(&target, true);
        replace_exe(&src, &target).unwrap();
        drop(running);
        drop(older_running);
        let pid_old = target.with_extension(format!("old-{}", std::process::id()));
        assert_eq!(std::fs::read(&target).unwrap(), b"new");
        assert_eq!(std::fs::read(&old).unwrap(), b"older");
        assert_eq!(std::fs::read(&pid_old).unwrap(), b"installed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn newer_than_only_reports_a_strictly_newer_install() {
        assert_eq!(
            newer_than(Some("0.4.0"), "0.3.19").as_deref(),
            Some("0.4.0")
        );
        assert_eq!(
            newer_than(Some("v0.3.20"), "0.3.19").as_deref(),
            Some("0.3.20")
        );
        assert_eq!(newer_than(Some("0.3.19"), "0.3.19"), None, "same version");
        assert_eq!(newer_than(Some("0.3.1"), "0.3.19"), None, "older install");
        assert_eq!(newer_than(Some("garbage"), "0.3.19"), None, "unreadable");
        assert_eq!(newer_than(None, "0.3.19"), None, "no install");
    }

    #[test]
    fn parse_reg_value_reads_a_reg_query_line() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Moonpool\r\n    DisplayVersion    REG_SZ    0.3.19\r\n\r\n";
        assert_eq!(
            parse_reg_value(out, "DisplayVersion").as_deref(),
            Some("0.3.19")
        );
        assert_eq!(parse_reg_value(out, "DisplayName"), None);
        let empty = "    DisplayVersion    REG_SZ    \r\n";
        assert_eq!(parse_reg_value(empty, "DisplayVersion"), None);
    }

    #[test]
    fn uninstall_script_stops_only_this_folder_then_deletes_it() {
        let dir = Path::new(r"C:\Users\o'brien\.moonpool");
        let s = uninstall_script(dir);
        // The quote is doubled for the single-quoted literal, in both places it appears.
        assert!(s.starts_with(r"$d='C:\Users\o''brien\.moonpool'.TrimEnd('\')+'\';"));
        assert!(s.contains(r"Remove-Item -LiteralPath 'C:\Users\o''brien\.moonpool'"));
        // Stop-Process only ever sees the path-filtered set, never a bare name match.
        let stop = s.find("|Stop-Process").unwrap();
        assert!(s[..stop].contains("Where-Object {$_.Path -and $_.Path.StartsWith($d,"));
        assert!(!s.contains("Stop-Process -Name"));
        assert_eq!(s.matches("Stop-Process").count(), 1);
    }

    /// Run the real filter against a real process: a renamed copy of `ping.exe` called
    /// `moonpool.exe`, started (and killed) by this test, inside a temp folder. The filter must
    /// select exactly that PID for its own folder, and nothing for a folder whose name is only a
    /// prefix of it (`Mine's` vs `Mine's-other`). Read-only otherwise: nothing is stopped.
    #[cfg(windows)]
    #[test]
    fn process_filter_selects_only_processes_inside_the_folder() {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let base = std::env::temp_dir().join(format!("moonpool-uninst-{}-{n}", std::process::id()));
        let inside = base.join("Mine's");
        let sibling = base.join("Mine's-other");
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::create_dir_all(&sibling).unwrap();
        let sysroot = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let fake = sibling.join("moonpool.exe");
        std::fs::copy(Path::new(&sysroot).join(r"System32\PING.EXE"), &fake).unwrap();
        let mut child = Command::new(&fake)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let select = |dir: &Path| -> String {
            let out = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &format!("{}|ForEach-Object {{$_.Id}}", copy_processes_ps(dir)),
                ])
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        let got_own = select(&sibling);
        let got_prefix = select(&inside);
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(got_own, child.id().to_string());
        assert_eq!(got_prefix, "", "a name-prefix folder must not match");
    }
}
