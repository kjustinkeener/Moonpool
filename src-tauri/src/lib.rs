// Moonpool - a tray launcher hub for local apps.
//
// The backend does four things:
//   1. Serves the app manifest (apps.json) to the frontend.
//   2. Launches an app's existing launch script inside a real PTY (ConPTY on
//      Windows) and streams its bytes to the frontend as `term://output` events,
//      so the embedded xterm.js terminal behaves like a real console.
//   3. Feeds keystrokes back into the PTY (`term_input`) and resizes it
//      (`term_resize`), so the terminal is interactive, not read-only.
//   4. Polls status (TCP port health-check for web apps, process-name check for
//      desktop apps) and emits `status://update`.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
#[cfg(not(windows))]
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use portable_pty::{native_pty_system, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use sysinfo::{Process, System};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

// Agent control surface: a named pipe on Windows, a Unix socket on Linux/macOS. Only the
// `screenshot` verb (hwnd capture via the `windows` crate) is Windows-only.
mod autostart;
mod control;
mod dashboards;
mod help;
mod i18n;
mod install;
mod instance;
mod manifest;
mod mcp;
mod persistence;
mod platform;
mod portable;
#[cfg(windows)]
mod screenshot;
mod snap;
mod stats;
mod update;
mod winstate;

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
struct AppEntry {
    id: String,
    name: String,
    group: String,
    #[serde(rename = "type")]
    app_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(
        default,
        rename = "processName",
        skip_serializing_if = "Option::is_none"
    )]
    process_name: Option<String>,
    /// Optional wildcard pattern (`*` any run, `?` one char; case-insensitive, whole name)
    /// for the process name of this app's MCP server, for servers whose exe is not
    /// `processName` (`mog.exe mcp` for an app watching another exe) or a renamed copy
    /// (`destiny-mcp-2706210170.exe mcp`). See `mcp_pattern_matches`.
    #[serde(
        default,
        rename = "mcpProcessName",
        skip_serializing_if = "Option::is_none"
    )]
    mcp_process_name: Option<String>,
    /// How `stop`/`restart` finds and kills whatever this app left running, beyond the
    /// PTY subtree Moonpool itself spawned and already tree-kills unconditionally. One
    /// of: "processName" (kill by exe name, via `processName`), "port" (kill whatever
    /// owns `port` - dangerous for a published Docker port on Windows, see below),
    /// "command" (run `stopCommand` in `cwd`), or "none" (do nothing further - right for
    /// an app whose lifecycle Moonpool doesn't own beyond its own launcher script, e.g. a
    /// Docker Compose app where the real server lives in a container and `command` is
    /// already an idempotent recreate). Unset defaults to today's per-type behavior:
    /// "processName" for `desktop`, "port" for `web`, "none" otherwise - so existing
    /// configs are unaffected.
    ///
    /// "port" is dangerous for anything backed by Docker on Windows: Docker Desktop
    /// proxies every container's published port through one shared backend process, so
    /// "whatever owns the port" is that shared process, not a process scoped to this
    /// app - killing it takes down Docker Desktop for every container, not just this one.
    #[serde(default, rename = "killMode", skip_serializing_if = "Option::is_none")]
    kill_mode: Option<String>,
    /// Command to run in `cwd` when `killMode` is "command" (e.g. `docker compose stop
    /// app`). Run via `cmd /c` like `command`, and awaited to completion before restart
    /// proceeds to relaunch.
    #[serde(
        default,
        rename = "stopCommand",
        skip_serializing_if = "Option::is_none"
    )]
    stop_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(default, rename = "openBrowser")]
    open_browser: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    /// Extra environment variables injected into the launch command (e.g. PORT).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    env: Option<HashMap<String, String>>,
    /// Launch this app when Moonpool itself starts at login (the `--hidden` start).
    /// Apps start in manifest order, each after its own `startDelay`.
    /// Launch this app every N minutes while Moonpool is running (skipped if it is
    /// still running from the last time).
    #[serde(default, rename = "runEvery", skip_serializing_if = "Option::is_none")]
    run_every: Option<u32>,
    /// Launch this app daily at these local times, comma separated (`08:30, 17:00`).
    #[serde(default, rename = "runAt", skip_serializing_if = "Option::is_none")]
    run_at: Option<String>,
    /// Run once at startup when a scheduled run came due while Moonpool was not running.
    #[serde(
        default,
        rename = "runMissed",
        skip_serializing_if = "std::ops::Not::not"
    )]
    run_missed: bool,
    /// Show a desktop notification when this app crashes, is restarted by its health
    /// check, or is given up on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    notify: bool,
    #[serde(
        default,
        rename = "startAtLogin",
        skip_serializing_if = "std::ops::Not::not"
    )]
    start_at_login: bool,
    /// Seconds to wait after Moonpool starts before launching this app at login.
    #[serde(
        default,
        rename = "startDelay",
        skip_serializing_if = "Option::is_none"
    )]
    start_delay: Option<u32>,
    /// What to do when the app exits by itself (not via Stop): "never" (default),
    /// "on-failure" (non-zero exit only) or "always".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    restart: Option<String>,
    /// Seconds to wait before an automatic restart (default 3).
    #[serde(
        default,
        rename = "restartDelay",
        skip_serializing_if = "Option::is_none"
    )]
    restart_delay: Option<u32>,
    /// Give up after this many restarts in a row (default 5; 0 = never give up). A run that
    /// stays up for a minute resets the count.
    #[serde(
        default,
        rename = "maxRestarts",
        skip_serializing_if = "Option::is_none"
    )]
    max_restarts: Option<u32>,
    /// URL polled while the app runs; a response below 400 is healthy.
    #[serde(default, rename = "healthUrl", skip_serializing_if = "Option::is_none")]
    health_url: Option<String>,
    /// Seconds between health checks (default 30).
    #[serde(
        default,
        rename = "healthInterval",
        skip_serializing_if = "Option::is_none"
    )]
    health_interval: Option<u32>,
    /// Failed checks in a row before the app is restarted (default 3).
    #[serde(
        default,
        rename = "healthFailures",
        skip_serializing_if = "Option::is_none"
    )]
    health_failures: Option<u32>,
}

#[derive(Clone, Serialize)]
struct AppStatus {
    id: String,
    running: bool,
    managed: bool,
    /// Whether an MCP server (`<processName> mcp`, or a process named by `mcpProcessName`) is
    /// currently attached for this app - a short-lived MCP client bridge, not
    /// the app itself. Shown as a sub-item, not folded into `running`.
    #[serde(rename = "mcpRunning")]
    mcp_running: bool,
    /// Whether an MCP shim has EVER been observed for this app (persisted in
    /// `mcp_seen.json`, see `load_mcp_seen`), so the sidebar sub-row survives the
    /// shim exiting instead of vanishing the instant `mcp_running` goes false -
    /// a killed/dead shim should stay visible as evidence it existed, even though
    /// nothing in Moonpool can bring it back (the MCP host owns its lifecycle).
    #[serde(rename = "mcpSeen")]
    mcp_seen: bool,
}

/// Outcome record for one control command the caller tagged with a ticket.
/// Published in state.json so a script/agent that fired `launch <id> --ticket K`
/// can read back whether it worked without any stdout reply channel.
#[derive(Clone, Serialize)]
struct Ticket {
    ticket: String,
    action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    arg: Option<String>,
    /// "pending" while the UI is acting, then "ok" or "error".
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    /// Unix millis when this record last changed.
    ts: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Settings {
    #[serde(default, rename = "debugLogging")]
    debug_logging: bool,
    /// Hide to the tray (leave the taskbar) when the window is closed.
    #[serde(default, rename = "closeToTray")]
    close_to_tray: bool,
    /// Hide to the tray (leave the taskbar) when the window is minimized.
    #[serde(default = "default_true", rename = "minimizeToTray")]
    minimize_to_tray: bool,
    /// Check GitHub Releases for a newer version once, on app startup.
    #[serde(default = "default_true", rename = "checkOnStartup")]
    check_on_startup: bool,
    /// Background transparency, 0 (opaque) to 90 (percent see-through).
    #[serde(default = "default_transparency", rename = "transparency")]
    transparency: u8,
    /// Keep the hub (and its detached windows) above other windows.
    #[serde(default, rename = "alwaysOnTop")]
    always_on_top: bool,
    /// Start Moonpool, hidden in the tray, when the user logs in.
    #[serde(default, rename = "launchAtLogin")]
    launch_at_login: bool,
    /// Show the tray icon. Locked together with `show_in_taskbar` in the UI so
    /// the two can never both go off (that would leave no way back in).
    #[serde(default = "default_true", rename = "showInTray")]
    show_in_tray: bool,
    /// Show the main window in the taskbar.
    #[serde(default = "default_true", rename = "showInTaskbar")]
    show_in_taskbar: bool,
    /// Show the CPU/memory status bar at the bottom of the main window.
    #[serde(default = "default_true", rename = "showStatusbar")]
    show_statusbar: bool,
    /// Show a running app's MCP shim (see `AppStatus::mcp_running`) as a
    /// sub-item in the sidebar.
    #[serde(default = "default_true", rename = "showMcpProcesses")]
    show_mcp_processes: bool,
    /// UI zoom factor set by Ctrl+wheel, 0.5 to 3.0. View state rather than a
    /// settings field: there is no control for it, it just has to survive a
    /// restart alongside the rest of the config.
    #[serde(default = "default_ui_scale", rename = "uiScale")]
    ui_scale: f64,
    /// UI language. The user's *choice*: "auto" follows the OS, otherwise a tag
    /// from `LOCALES` in `src/lib/i18n.svelte.ts` ("en", "pt-BR", ...).
    #[serde(default = "default_locale", rename = "locale")]
    locale: String,
    /// Cap, in MB, on the combined size of a single app's on-disk CLI logs under
    /// `cli-output/` (see `prune_old_logs`). Only past runs' log files count
    /// against it - the current run's file is never truncated or deleted.
    #[serde(default = "default_log_retention_mb", rename = "logRetentionMb")]
    log_retention_mb: u32,
    /// Scrollback lines kept per terminal tab; applies to terminals opened afterwards.
    #[serde(default = "default_terminal_scrollback", rename = "terminalScrollback")]
    terminal_scrollback: u32,
    /// Whether to keep *previous* hub sessions' CLI logs under `cli-output/`
    /// once this one ends (see `open_run_log`). The running session's log is
    /// always written either way; this only governs history. Separate from
    /// `debug_logging` (the hub's own `moonpool.log`); off by default.
    #[serde(default, rename = "cliLogging")]
    cli_logging: bool,
    /// What "auto" last resolved to. The webview resolves the OS language and
    /// writes it back; Rust needs a concrete tag to label the tray at startup,
    /// before any window exists to ask. See `i18n::tray_strings`.
    #[serde(default = "default_locale_resolved", rename = "localeResolved")]
    locale_resolved: String,
}

fn default_true() -> bool {
    true
}
fn default_transparency() -> u8 {
    0
}
fn default_ui_scale() -> f64 {
    1.0
}
fn default_locale() -> String {
    "auto".into()
}
fn default_locale_resolved() -> String {
    "en".into()
}
fn default_log_retention_mb() -> u32 {
    10
}
fn default_terminal_scrollback() -> u32 {
    10_000
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            debug_logging: false,
            close_to_tray: false,
            minimize_to_tray: true,
            check_on_startup: true,
            transparency: default_transparency(),
            always_on_top: false,
            launch_at_login: false,
            show_in_tray: true,
            show_in_taskbar: true,
            show_statusbar: true,
            show_mcp_processes: true,
            ui_scale: default_ui_scale(),
            locale: default_locale(),
            locale_resolved: default_locale_resolved(),
            log_retention_mb: default_log_retention_mb(),
            terminal_scrollback: default_terminal_scrollback(),
            cli_logging: false,
        }
    }
}

#[cfg(test)]
mod settings_deserialize_tests {
    use super::Settings;

    #[test]
    fn a_settings_json_written_before_cli_logging_existed_deserializes_with_it_off() {
        // Real pre-existing settings.json shape (no "cliLogging" key at all).
        let old_json = r#"{"debugLogging":true,"closeToTray":false,"minimizeToTray":true,
            "checkOnStartup":true,"logRetentionMb":10}"#;
        let settings: Settings = serde_json::from_str(old_json).unwrap();
        assert!(
            !settings.cli_logging,
            "missing key must default to off, not panic or default-on"
        );
    }

    #[test]
    fn an_explicit_true_in_settings_json_round_trips() {
        let json = r#"{"cliLogging":true}"#;
        let settings: Settings = serde_json::from_str(json).unwrap();
        assert!(settings.cli_logging);
    }
}

#[derive(Clone, Serialize)]
struct TermOutput {
    id: String,
    /// PTY bytes, base64-encoded (far cheaper over IPC than a JSON number array).
    data: String,
    /// Byte offset in this app's session log just past this chunk, when it was logged. Lets a
    /// tab that backfills the log after subscribing drop the part of a live chunk the log
    /// read already contained.
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<u64>,
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

struct RunningApp {
    /// Behind its own Arc<Mutex> so `term_input` can write to the PTY without holding
    /// the whole `apps` map locked across the write (a big paste would otherwise block
    /// every other lifecycle op - launch/stop/status - for its duration).
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Box<dyn MasterPty + Send>,
    // The spawned PTY child: killed on stop_app, reaped by the poller's try_wait,
    // and waited on by the reader thread.
    child: Box<dyn portable_pty::Child + Send + Sync>,
    /// Signals the reader thread to exit (best-effort; honored after its next read).
    stop: Arc<AtomicBool>,
    /// Owns the child and its whole descendant tree (a Job Object on Windows). Killing
    /// this reliably takes down grandchildren that re-parented or outlived the top
    /// process - which a snapshot `taskkill /T` by PID would miss.
    group: platform::ProcessGroup,
    /// When this run was spawned (a long run clears the restart count).
    started: Instant,
    /// Monotonic id for THIS run of THIS app id. The reader thread captures its own
    /// generation and only tears the slot down if it still matches - otherwise a slow
    /// exit-cleanup from a prior run could evict/kill a fresh relaunch that reused the
    /// same id.
    generation: u64,
}

struct HubState {
    apps: Mutex<HashMap<String, RunningApp>>,
    /// Hands out the per-run generation stamped on each `RunningApp` (see its field).
    next_generation: AtomicU64,
    /// Per-id "a stop was requested" marker. `launch_app` snapshots its id's value
    /// before spawning and re-checks it after winning the slot; if it advanced, a
    /// `stop_app` for this id landed in the spawn->insert window, so the freshly
    /// spawned child is torn down instead of being registered as running. Without
    /// this, Stop-during-launch silently no-ops (the id isn't in `apps` yet) and the
    /// app runs on anyway. Complements `generation`, which guards the opposite race
    /// (a stale exit evicting a newer run). Map is keyed by app id (bounded); never
    /// cleaned, which is fine - one small entry per app that was ever stopped.
    stop_epoch: Mutex<HashMap<String, u64>>,
    /// Hands out the monotonic value written into `stop_epoch` on each stop.
    stop_seq: AtomicU64,
    manifest: Mutex<Vec<AppEntry>>,
    /// Every group name in display order, including groups that hold no apps.
    groups: Mutex<Vec<String>>,
    /// Set when an existing apps.json cannot be loaded. The file is preserved
    /// and the frontend receives this recovery error instead of example data.
    manifest_error: Mutex<Option<String>>,
    /// Whether any list has loaded this run (startup, reload, or a save). False only when
    /// apps.json was already broken at launch, so the in-memory list is empty rather than
    /// "the last good one"; the sidebar banner and the `list` verb word it differently.
    manifest_loaded: AtomicBool,
    settings: Mutex<Settings>,
    /// Set when settings.json is malformed. Mutations are refused so the user's
    /// file remains available for repair.
    settings_error: Mutex<Option<String>>,
    /// Recent control-command outcomes, newest last; capped to avoid growth.
    tickets: Mutex<Vec<Ticket>>,
    /// Last status snapshot the poller computed, so an out-of-band state.json
    /// flush (after a ticket update) still writes accurate running/managed flags.
    last_statuses: Mutex<Vec<AppStatus>>,
    /// Serializes complete state snapshot capture and replacement.
    state_write: Mutex<()>,
    /// When this hub process started, used as the shared timestamp in every app's
    /// CLI log filename this run (see `run_log_path`). One file per app per hub
    /// session: stopping and relaunching an app re-opens (appends to) the same
    /// file instead of starting a new one, and only a fresh hub process rolls to
    /// a new one.
    session_started_ms: u64,
    /// Last non-degenerate physical window size (w, h). Used to re-assert a sane
    /// size when a Win+D restore of the borderless window brings it back as the
    /// ~215x26 minimized-placeholder sliver.
    last_good_size: Mutex<Option<(u32, u32)>>,
    /// Wakers for pipe-originated UI-owned actions (`launch`/`stop`/`restart`/`reload`/
    /// `refresh-icons`), keyed by ticket. `control::run_ui_action` registers one before
    /// emitting `control://command`; `record_ticket` fires it the moment that ticket's status
    /// leaves "pending" (i.e. when the frontend calls `report_outcome`), so the pipe reply
    /// returns immediately instead of polling state.json.
    pipe_waiters: Mutex<HashMap<String, tokio::sync::oneshot::Sender<()>>>,
    /// Set once by the `frontend_ready` command, which App.svelte calls from `onMount`. A
    /// UI-owned pipe action (`launch`/`stop`/`restart`/`reload`/`refresh-icons`) checks this
    /// before waiting on `report_outcome`, so a broken/unloaded frontend (e.g. a binary wired to
    /// a devUrl with no dev server behind it - see the 2026-09-15 incident) fails immediately
    /// with a clear error instead of hanging for the full 45s action timeout looking like a
    /// pipe/backend bug.
    frontend_ready: std::sync::atomic::AtomicBool,
    /// App ids for which an MCP shim has EVER been observed running, persisted to
    /// `mcp_seen.json` so the sidebar's MCP sub-row survives a shim exiting (and a
    /// Moonpool restart). Write-through: `spawn_status_poller` persists on first
    /// sight of a given id, never removes one (a stopped shim is still "seen").
    mcp_seen: Mutex<HashSet<String>>,
    /// Lets a launch/stop/exit cut the status poller's sleep short, so the sidebar icon
    /// flips as soon as the process does instead of on the next 2s tick. See `wake_poller`.
    poll_wake: Mutex<PollWake>,
    poll_cv: Condvar,
}

#[derive(Default)]
struct PollWake {
    /// A wake arrived since the poller last looked; tick now.
    kick: bool,
    /// Poll at `POLL_FAST` until this instant, to catch a process that exits (or a port
    /// that binds/frees) a beat after the action that woke us.
    fast_until: Option<Instant>,
}

const POLL_SLOW: Duration = Duration::from_millis(2000);
const POLL_FAST: Duration = Duration::from_millis(50);
const POLL_FAST_FOR: Duration = Duration::from_secs(6);

/// Tick the status poller now and keep it polling fast for `POLL_FAST_FOR`.
fn wake_poller(state: &HubState) {
    let mut w = lock(&state.poll_wake);
    w.kick = true;
    w.fast_until = Some(Instant::now() + POLL_FAST_FOR);
    state.poll_cv.notify_one();
}

// R1 poison policy
// ----------------
// A thread that panics while holding a mutex leaves it poisoned. For every piece
// of HubState that is *pure data* - the manifest, settings, tickets, cached
// statuses, the state.json write guard, terminal-log ring, and last-good window
// size - a poisoned lock carries no torn invariant we cannot simply read past, so
// we recover the inner value rather than propagating the panic and taking the
// whole hub down. Recovering is strictly better than a second panic here: the data
// is still structurally valid, and refusing to serve it would only turn one
// thread's crash into a dead UI.
//
// The one exception is the `apps` process-ownership map: see `lock_apps`.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

// Fail-closed lock for the `apps` map. Unlike the pure-data fields above, `apps`
// tracks live child processes and PTY handles; a panic mid-mutation can leave a
// half-inserted or half-torn-down entry, so recovering the inner value could kill
// or leak the wrong process. Refuse instead. Fail-closed until R3 introduces
// per-app controllers that can reason about a single app's state in isolation.
fn lock_apps(state: &HubState) -> Result<MutexGuard<'_, HashMap<String, RunningApp>>, String> {
    state.apps.lock().map_err(|_| {
        "Moonpool must be restarted: an earlier error left internal process state inconsistent"
            .into()
    })
}

/// Guaranteed observation floor: a completed (ok/error) outcome is never dropped
/// to satisfy the soft cap until it is at least this old, so a caller polling
/// state.json always gets a window to observe its command's result. Pending records
/// are never evicted, even when many requests are active.
const TICKET_OBSERVE_MS: u64 = 5 * 60 * 1000;
/// Soft cap on retained tickets. Applies only to completed outcomes past the
/// observation floor; pending and fresh-completed records may temporarily exceed it.
const MAX_TICKETS: usize = 50;
/// Absolute expiry: a completed outcome older than this is dropped regardless of
/// the cap, so stale records cannot linger indefinitely on a quiet hub.
const TICKET_TTL_MS: u64 = 24 * 60 * 60 * 1000;

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Example manifest seeded into the config dir on first run. Every entry runs as-is
/// (Notepad, a shell, the bundled dashboards, a Python web server) and uses `{MP_HOME}`
/// so it also works from a moved portable bundle.
const EXAMPLE_MANIFEST_WINDOWS: &str = include_str!("../resources/apps.example.json");
const EXAMPLE_MANIFEST_LINUX: &str = include_str!("../resources/apps.example.linux.json");

/// The example manifest to seed on this platform.
fn example_manifest() -> &'static str {
    if cfg!(windows) {
        EXAMPLE_MANIFEST_WINDOWS
    } else {
        EXAMPLE_MANIFEST_LINUX
    }
}
/// AI configuration guide, seeded next to the manifest so agents can read it.
const AI_README: &str = include_str!("../../AI-README.md");

/// Directory for persistent per-app CLI output logs.
fn cli_output_dir(app: &AppHandle) -> Option<PathBuf> {
    moonpool_dir(app).map(|d| d.join("cli-output"))
}

/// Filesystem-safe stem for an app id.
fn safe_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The one log file this app id writes to for the lifetime of this hub process:
/// `cli-output/<slug>/<hub-session-start-ms>.log`. Each app gets its own folder so pruning one
/// app can never touch another's files, whatever their slugs look like. Deterministic (no lookup
/// table needed) so a UI click can open it even before the app has ever run this session - it
/// just doesn't exist on disk yet. Stopping and relaunching the app re-opens (appends to) this
/// same path; only a fresh hub process gets a new one.
fn run_log_path(app: &AppHandle, state: &HubState, id: &str) -> Option<PathBuf> {
    cli_output_dir(app).map(|dir| {
        dir.join(safe_id(id))
            .join(format!("{}.log", state.session_started_ms))
    })
}

/// Delete the oldest CLI logs from PAST hub sessions in `dir` (one app's own folder, see
/// `run_log_path`) until their combined size - including `keep`, this session's own file, which
/// always survives - is under `retention_bytes`. Best-effort: an IO error just stops pruning
/// early rather than blocking the launch that triggered it.
fn prune_old_logs(dir: &Path, keep: &Path, retention_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, u64, String)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.to_string();
            if name.ends_with(".log") {
                let len = e.metadata().ok()?.len();
                Some((path, len, name))
            } else {
                None
            }
        })
        .collect();
    // The names are fixed-width millisecond timestamps, so a plain name sort is chronological.
    files.sort_by(|a, b| a.2.cmp(&b.2));
    let mut total: u64 = files.iter().map(|(_, len, _)| *len).sum();
    for (path, len, _) in files {
        if total <= retention_bytes {
            break;
        }
        if path == keep {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

/// How many bytes of *previous* sessions' logs to keep for an app, given the
/// `cliLogging` setting: the full MB cap when it's on, 0 (discard immediately)
/// when it's off. Extracted so this decision is testable without an
/// AppHandle/HubState.
fn retention_bytes_for(cli_logging: bool, retention_mb: u64) -> u64 {
    if cli_logging {
        retention_mb * 1024 * 1024
    } else {
        0
    }
}

/// Open this run's log file (create-if-missing, append-only - satisfies "the
/// current output file is never truncated"), pruning older sessions' logs for
/// this id first so its total on-disk size stays under the configured retention.
///
/// The current session's file is always written, regardless of `cli_logging` -
/// that setting only controls whether *previous* sessions' logs are kept around
/// (capped at `log_retention_mb`) or discarded immediately (capped at 0). This
/// keeps tab-reopen scrollback working for the running session either way; only
/// history from earlier hub sessions is affected by the toggle.
fn open_run_log(app: &AppHandle, state: &HubState, id: &str) -> Option<(PathBuf, std::fs::File)> {
    let (retention_mb, cli_logging) = {
        let settings = lock(&state.settings);
        (settings.log_retention_mb as u64, settings.cli_logging)
    };
    let path = run_log_path(app, state, id)?;
    let dir = path.parent()?.to_path_buf();
    std::fs::create_dir_all(&dir).ok()?;
    let retention_bytes = retention_bytes_for(cli_logging, retention_mb);
    prune_old_logs(&dir, &path, retention_bytes);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok()?;
    Some((path, file))
}

/// Moonpool's config directory. Installed: `%USERPROFILE%\.moonpool\moonpool-config`.
/// Portable: `{exe dir}\moonpool-config` (see `portable`), so all data travels with
/// the folder.
fn moonpool_dir(app: &AppHandle) -> Option<PathBuf> {
    let _ = app;
    portable::data_dir()
}

/// Location of the user-editable manifest: <config>/Moonpool/apps.json.
fn manifest_path(app: &AppHandle) -> Option<PathBuf> {
    moonpool_dir(app).map(|d| d.join("apps.json"))
}

/// User icon directory: <config>/Moonpool/icons.
fn icons_dir(app: &AppHandle) -> Option<PathBuf> {
    moonpool_dir(app).map(|d| d.join("icons"))
}

/// Read an image file and encode it as a data: URI (mime guessed from extension).
fn file_to_data_uri(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .as_deref()
    {
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("ico") => "image/x-icon",
        Some("webp") => "image/webp",
        _ => "image/png",
    };
    Some(format!(
        "data:{};base64,{}",
        mime,
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Whether process name `n` matches `name`, with or without a `.exe` suffix
/// (case-insensitive).
fn name_matches(n: &str, name: &str) -> bool {
    let target = name.to_lowercase();
    let n = n.to_lowercase();
    n == target || n == format!("{target}.exe")
}

/// Whether process `p`'s name matches `name`, with or without a `.exe` suffix
/// (case-insensitive). Shared by the exe lookup and the status poller.
fn matches_process_name(p: &Process, name: &str) -> bool {
    name_matches(p.name(), name)
}

/// Whole-string wildcard match: `*` is any run of characters (including none), `?` is
/// exactly one. Both sides are expected pre-lowercased by the caller.
fn wildcard_match(pattern: &[char], text: &[char]) -> bool {
    let (mut p, mut t) = (0, 0);
    // Most recent `*`: the pattern index after it, and the text index it has absorbed up to.
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some((p + 1, t));
            p += 1;
        } else if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if let Some((sp, st)) = star {
            p = sp;
            t = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}

/// Whether process name `name` matches the `mcpProcessName` wildcard `pattern`: anchored to
/// the whole name, case-insensitive, and (like `matches_process_name`) a pattern with no
/// `.exe` also matches `<pattern>.exe`. An empty pattern matches nothing (counts as unset).
fn mcp_pattern_matches(pattern: &str, name: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    let pat = pattern.to_lowercase();
    let text: Vec<char> = name.to_lowercase().chars().collect();
    let chars: Vec<char> = pat.chars().collect();
    if wildcard_match(&chars, &text) {
        return true;
    }
    if !pat.contains(".exe") {
        let with_exe: Vec<char> = format!("{pat}.exe").chars().collect();
        return wildcard_match(&with_exe, &text);
    }
    false
}

/// The `mcpProcessName` pattern when set to something non-empty.
fn mcp_pattern(e: &AppEntry) -> Option<&str> {
    e.mcp_process_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Whether a process named `name` with first argument `arg1` is the MCP server of an app
/// with `process_name` / `mcp_pattern`. Pure so it can be unit-tested.
///
/// - Pattern set and matching: it is the MCP server, with no `mcp` argument required,
///   unless the pattern also matches the app's own `processName` (then the real app would
///   qualify, so the `mcp` argument is still required).
/// - Otherwise (unset, or a name the pattern misses): the original rule, a process named
///   `processName` with `mcp` as its first argument.
fn is_mcp_server_of(
    name: &str,
    arg1: Option<&str>,
    process_name: Option<&str>,
    mcp_pattern: Option<&str>,
) -> bool {
    let has_mcp_arg = arg1.is_some_and(|a| a.eq_ignore_ascii_case("mcp"));
    if let Some(pat) = mcp_pattern {
        if mcp_pattern_matches(pat, name) {
            let overlaps_app = process_name.is_some_and(|pn| mcp_pattern_matches(pat, pn));
            if !overlaps_app || has_mcp_arg {
                return true;
            }
        }
    }
    process_name.is_some_and(|pn| name_matches(name, pn)) && has_mcp_arg
}

/// `is_mcp_server_of` for a live process. An `<exe> mcp` shim (see `moonpool-mcp-server.md`)
/// is a short-lived stdio bridge an MCP session spawns, sharing the app's exe with `mcp` as
/// its first argument; counting it as "the app is running" was a false positive (mistaken
/// for Destiny-AMP/FasterDB/TidyStax actually running on 2026-09-16).
fn is_mcp_server(p: &Process, e: &AppEntry) -> bool {
    is_mcp_server_of(
        p.name(),
        p.cmd().get(1).map(String::as_str),
        e.process_name.as_deref(),
        mcp_pattern(e),
    )
}

/// Path of the running process whose name matches `pn` (with or without .exe).
fn running_exe_path(pn: &str) -> Option<PathBuf> {
    let mut sys = System::new();
    sys.refresh_processes();
    sys.processes().values().find_map(|p| {
        if matches_process_name(p, pn) {
            match p.exe() {
                Some(path) if !path.as_os_str().is_empty() => Some(path.to_path_buf()),
                _ => None,
            }
        } else {
            None
        }
    })
}

/// Common icon locations inside an app's project folder, most-preferred first.
const PROJECT_ICON_CANDIDATES: &[&str] = &[
    "src-tauri/icons/128x128@2x.png", // Tauri
    "src-tauri/icons/128x128.png",
    "src-tauri/icons/icon.png",
    "build/icon.png", // Electron
    "build/icon.ico",
    "public/logo.png", // web
    "public/icon.png",
    "public/favicon.png",
    "public/favicon.svg",
    "public/favicon.ico",
    "static/favicon.png",
    "static/favicon.ico",
    "assets/icon.png",
    "resources/icon.png",
    "icon.png",
    "logo.png",
    "favicon.png",
    "favicon.svg",
    "favicon.ico",
    "src-tauri/icons/icon.ico",
];

/// Hex digit value of one ASCII byte, or `None` if it isn't `0-9a-fA-F`.
fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Decode `%XX` escapes in a percent-encoded string. Decodes to bytes first so
/// multi-byte UTF-8 escapes (e.g. `%C3%A9`) round-trip; a stray/invalid `%` is left
/// as-is. Replaces the old `%20`-only substitution so paths like `%23`/accented
/// folders resolve.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Directories to scan for an app's own icon: its cwd, plus a file:// url's folder.
fn app_dirs(entry: &AppEntry) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(cwd) = entry.cwd.as_deref().filter(|c| !c.is_empty()) {
        dirs.push(PathBuf::from(cwd));
    }
    if let Some(url) = &entry.url {
        if let Some(rest) = url.strip_prefix("file:///") {
            let decoded = percent_decode(rest);
            if let Some(parent) = PathBuf::from(decoded).parent() {
                dirs.push(parent.to_path_buf());
            }
        }
    }
    dirs
}

/// Last-modified time of a file, if available.
fn file_mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).ok()?.modified().ok()
}

/// Append a unique query param so the WebView refetches a remote icon URL instead
/// of serving a cached (stale) copy. No-op unless `refresh` is set.
fn cache_bust(url: &str, refresh: bool) -> String {
    if !refresh {
        return url.to_string();
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}mp_icon={nonce}")
}

/// The first existing candidate icon file inside `dir`.
fn find_project_icon(dir: &Path) -> Option<PathBuf> {
    PROJECT_ICON_CANDIDATES
        .iter()
        .map(|rel| dir.join(rel))
        .find(|p| p.is_file())
}

/// Locate a desktop app's built exe (even when it isn't running) for icon extraction.
fn located_exe(entry: &AppEntry) -> Option<PathBuf> {
    let cwd = entry.cwd.as_deref()?;
    let pn = entry.process_name.as_deref()?;
    let base = PathBuf::from(cwd);
    let ext = platform::exe_suffix();
    [
        format!("src-tauri/target/release/{pn}{ext}"),
        format!("src-tauri/target/debug/{pn}{ext}"),
        format!("target/release/{pn}{ext}"),
        format!("target/debug/{pn}{ext}"),
        format!("{pn}{ext}"),
    ]
    .iter()
    .map(|rel| base.join(rel))
    .find(|p| p.is_file())
}

/// The port to health-check for a LOCAL http(s) url (explicit, or the scheme default).
/// Returns None for non-local hosts (we can't meaningfully TCP-probe those here).
fn local_port(url: &str) -> Option<u16> {
    let (scheme, rest) = if let Some(r) = url.strip_prefix("http://") {
        ("http", r)
    } else {
        let r = url.strip_prefix("https://")?;
        ("https", r)
    };
    let authority = rest.split('/').next().unwrap_or(rest);
    let (host, port) = if authority.starts_with('[') {
        // Bracketed IPv6 authority (e.g. [::1] or [::1]:8080): the host is the
        // bracketed part, and any :port follows the closing ]. Splitting on the
        // last ':' naively would break inside the address.
        match authority.find(']') {
            Some(end) => {
                let host = &authority[..=end];
                let port = authority[end + 1..]
                    .strip_prefix(':')
                    .and_then(|p| p.parse::<u16>().ok());
                (host, port)
            }
            None => (authority, None),
        }
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h, p.parse::<u16>().ok()),
            None => (authority, None),
        }
    };
    if matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
        Some(port.unwrap_or(if scheme == "https" { 443 } else { 80 }))
    } else {
        None
    }
}

/// scheme://host[:port] for an http(s) URL; None for file:// etc.
fn http_origin(url: &str) -> Option<String> {
    let (scheme, rest) = if let Some(r) = url.strip_prefix("http://") {
        ("http", r)
    } else {
        let r = url.strip_prefix("https://")?;
        ("https", r)
    };
    let host = rest.split('/').next().unwrap_or(rest);
    if host.is_empty() {
        None
    } else {
        Some(format!("{scheme}://{host}"))
    }
}

/// Write the AI guide next to the manifest (refreshed each launch to track the app).
fn seed_ai_readme(app: &AppHandle) {
    if let Some(dir) = moonpool_dir(app) {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("AI-README.md"), AI_README);
    }
}

fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    moonpool_dir(app).map(|d| d.join("settings.json"))
}

fn log_path(app: &AppHandle) -> Option<PathBuf> {
    moonpool_dir(app).map(|d| d.join("moonpool.log"))
}

fn mcp_seen_path(app: &AppHandle) -> Option<PathBuf> {
    moonpool_dir(app).map(|d| d.join("mcp_seen.json"))
}

/// Best-effort load of app ids that have ever had an MCP shim observed. Unlike
/// settings/manifest this is disposable UI state (worst case a row that should
/// still show as "seen" doesn't, until the shim is next seen) - missing/corrupt
/// file just means an empty set, no recovery-error surfaced to the user.
fn load_mcp_seen(app: &AppHandle) -> HashSet<String> {
    mcp_seen_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_mcp_seen(app: &AppHandle, seen: &HashSet<String>) {
    if let Some(path) = mcp_seen_path(app) {
        if let Ok(text) = serde_json::to_string_pretty(seen) {
            let _ = std::fs::write(path, text);
        }
    }
}

fn load_settings(app: &AppHandle) -> Result<Settings, String> {
    let path = settings_path(app).ok_or("no config directory")?;
    if !path.exists() {
        return Ok(Settings::default());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}; file preserved", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("invalid {}: {e}; file preserved", path.display()))
}

fn save_settings(app: &AppHandle, s: &Settings) -> Result<(), String> {
    let path = settings_path(app).ok_or("no config directory")?;
    if path.exists() {
        let existing = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}; file preserved", path.display()))?;
        serde_json::from_str::<Settings>(&existing)
            .map_err(|e| format!("invalid {}: {e}; file preserved", path.display()))?;
    }
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    persistence::atomic_write(&path, json.as_bytes()).map_err(|e| e.to_string())
}

fn persist_then_commit<T, F>(current: &mut T, candidate: T, persist: F) -> Result<(), String>
where
    F: FnOnce(&T) -> Result<(), String>,
{
    persist(&candidate)?;
    *current = candidate;
    Ok(())
}

fn update_settings<F>(
    app: &AppHandle,
    state: &State<HubState>,
    update: F,
) -> Result<Settings, String>
where
    F: FnOnce(&mut Settings),
{
    if let Some(error) = lock(&state.settings_error).clone() {
        return Err(format!(
            "{error}. Repair settings.json and restart Moonpool before changing settings"
        ));
    }
    let mut current = lock(&state.settings);
    let mut candidate = current.clone();
    update(&mut candidate);
    persist_then_commit(&mut *current, candidate.clone(), |value| {
        save_settings(app, value)
    })?;
    *lock(&state.settings_error) = None;
    Ok(candidate)
}

/// Append a line to moonpool.log when debug logging is enabled.
pub(crate) fn log_line(app: &AppHandle, msg: &str) {
    let enabled = app
        .try_state::<HubState>()
        .map(|s| lock(&s.settings).debug_logging)
        .unwrap_or(false);
    if !enabled {
        return;
    }
    if let Some(path) = log_path(app) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = writeln!(f, "[{ts}] {msg}");
        }
    }
}

fn valid_manifest_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn validate_manifest(entries: &[AppEntry]) -> Result<(), String> {
    let mut ids = HashSet::new();
    for (index, entry) in entries.iter().enumerate() {
        let label = format!("apps.json entry {}", index + 1);
        if !valid_manifest_id(&entry.id) {
            return Err(format!(
                "{label} has invalid id {:?}; use letters, digits, '.', '_', and '-' without a leading '-'",
                entry.id
            ));
        }
        if !ids.insert(entry.id.as_str()) {
            return Err(format!("duplicate app id {:?}", entry.id));
        }
        if entry.name.trim().is_empty() {
            return Err(format!("{label} ({}) has an empty name", entry.id));
        }
        if entry.group.trim().is_empty() {
            return Err(format!("{label} ({}) has an empty group", entry.id));
        }
        if !matches!(
            entry.app_type.as_str(),
            "desktop" | "web" | "static" | "cli"
        ) {
            return Err(format!(
                "{label} ({}) has unknown type {:?}",
                entry.id, entry.app_type
            ));
        }
        if entry.port == Some(0) {
            return Err(format!("{label} ({}) has invalid port 0", entry.id));
        }
        let has_command = entry
            .command
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty());
        let has_url = entry
            .url
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty());
        if entry.app_type == "static" {
            if !has_url {
                return Err(format!("{label} ({}) requires a url", entry.id));
            }
        } else if !has_command {
            return Err(format!("{label} ({}) requires a command", entry.id));
        }
    }
    Ok(())
}

fn parse_manifest_text(text: &str) -> Result<manifest::Layout, String> {
    let layout = manifest::parse(text)?;
    validate_manifest(&layout.apps)?;
    Ok(layout)
}

/// Read and validate the manifest, seeding examples only when no file exists.
/// A malformed existing file is left untouched for repair.
fn load_manifest(app: &AppHandle) -> Result<manifest::Layout, String> {
    let Some(path) = manifest_path(app) else {
        return Err("no config directory".into());
    };
    if !path.exists() {
        persistence::atomic_write(&path, example_manifest().as_bytes())
            .map_err(|e| format!("cannot seed {}: {e}", path.display()))?;
        log_line(
            app,
            &format!("seeded example manifest at {}", path.display()),
        );
    }
    // Read with retry: a dev launch can momentarily lock the file, and we must NOT
    // fall back to the example just because a transient read failed.
    let mut text = None;
    let mut last_err = String::new();
    for _ in 0..10 {
        match std::fs::read_to_string(&path) {
            Ok(t) => {
                text = Some(t);
                break;
            }
            Err(e) => {
                last_err = e.to_string();
                std::thread::sleep(Duration::from_millis(120));
            }
        }
    }
    let text = text.ok_or_else(|| format!("cannot read {}: {last_err}", path.display()))?;
    let layout = parse_manifest_text(&text)
        .map_err(|e| format!("invalid {}: {e}; file preserved", path.display()))?;
    // An older flat file is rewritten in the current layout; the original is kept beside it.
    if manifest::is_legacy(&text) {
        let backup = path.with_file_name("apps.json.pre-groups");
        if !backup.exists() {
            let _ = std::fs::write(&backup, &text);
        }
        match manifest::to_text(&layout.apps, &layout.groups) {
            Ok(nested) => match persistence::atomic_write(&path, nested.as_bytes()) {
                Ok(()) => log_line(app, "rewrote apps.json with apps nested under their groups"),
                Err(e) => log_line(app, &format!("cannot rewrite apps.json: {e}")),
            },
            Err(e) => log_line(app, &format!("cannot rewrite apps.json: {e}")),
        }
    }
    log_line(
        app,
        &format!("loaded {} apps from {}", layout.apps.len(), path.display()),
    );
    Ok(layout)
}

/// The in-memory list. While `manifest_error` is set this is the last list that loaded (or
/// empty if the file was broken at launch); `manifest_status` says which.
#[tauri::command]
fn get_apps(state: State<HubState>) -> Vec<AppEntry> {
    lock(&state.manifest).clone()
}

/// Group names in display order, including groups with no apps.
#[tauri::command]
fn get_groups(state: State<HubState>) -> Vec<String> {
    lock(&state.groups).clone()
}

/// Whether apps.json currently fails to load, for the sidebar banner.
#[derive(Clone, Serialize)]
struct ManifestStatus {
    /// The load error while apps.json is broken; `None` once a reload succeeds.
    error: Option<String>,
    /// False when no list has loaded this run (broken at launch), so the list is empty.
    loaded: bool,
}

fn manifest_status_of(state: &HubState) -> ManifestStatus {
    ManifestStatus {
        error: lock(&state.manifest_error).clone(),
        loaded: state.manifest_loaded.load(Ordering::Relaxed),
    }
}

#[tauri::command]
fn manifest_status(state: State<HubState>) -> ManifestStatus {
    manifest_status_of(&state)
}

/// Record a successfully loaded or saved list: clears the error, marks a list as loaded.
fn set_manifest_good(state: &HubState, layout: manifest::Layout) {
    *lock(&state.manifest) = layout.apps;
    *lock(&state.groups) = layout.groups;
    *lock(&state.manifest_error) = None;
    state.manifest_loaded.store(true, Ordering::Relaxed);
}

/// Re-read the manifest from disk into state and return it.
#[tauri::command]
fn reload_manifest(app: AppHandle, state: State<HubState>) -> Result<Vec<AppEntry>, String> {
    let layout = match load_manifest(&app) {
        Ok(layout) => layout,
        Err(error) => {
            *lock(&state.manifest_error) = Some(error.clone());
            return Err(error);
        }
    };
    let m = layout.apps.clone();
    let pretty = manifest::to_text(&layout.apps, &layout.groups);
    set_manifest_good(&state, layout);
    // Capture a known-good snapshot of what we just loaded, so a hand-edit made
    // outside the app (then reloaded) enters the rollback ring too. Dedup in
    // snapshot_known_good keeps an unchanged reload from churning it.
    if let Ok(pretty) = pretty {
        snapshot_known_good(&app, &pretty);
    }
    Ok(m)
}

/// Open the manifest file in the user's default editor.
#[tauri::command]
fn open_manifest(app: AppHandle) -> Result<(), String> {
    let path = manifest_path(&app).ok_or("no config directory")?;
    if !path.exists() {
        persistence::atomic_write(&path, example_manifest().as_bytes())
            .map_err(|e| format!("cannot seed {}: {e}", path.display()))?;
    }
    // On Linux the manifest's application/json MIME often has no handler and
    // xdg-open lands in a browser; open the text editor explicitly there.
    if platform::open_text_file(&path) {
        return Ok(());
    }
    app.opener()
        .open_path(path.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(state: State<HubState>) -> Result<Settings, String> {
    if let Some(error) = lock(&state.settings_error).clone() {
        return Err(error);
    }
    Ok(lock(&state.settings).clone())
}

/// Records why the frontend is about to resize the window (debug logging only).
#[tauri::command]
fn log_window_change(app: AppHandle, reason: String) {
    log_line(&app, &format!("win ui: {reason}"));
}

#[tauri::command]
fn set_debug_logging(enabled: bool, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    update_settings(&app, &state, |settings| settings.debug_logging = enabled)?;
    if enabled {
        log_line(&app, "--- debug logging enabled ---");
    }
    Ok(())
}

#[tauri::command]
fn set_cli_logging(enabled: bool, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    update_settings(&app, &state, |settings| settings.cli_logging = enabled).map(|_| ())
}

#[tauri::command]
fn set_close_to_tray(enabled: bool, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    update_settings(&app, &state, |settings| settings.close_to_tray = enabled).map(|_| ())
}

#[tauri::command]
fn set_minimize_to_tray(
    enabled: bool,
    app: AppHandle,
    state: State<HubState>,
) -> Result<(), String> {
    update_settings(&app, &state, |settings| settings.minimize_to_tray = enabled).map(|_| ())
}

#[tauri::command]
fn set_check_on_startup(
    enabled: bool,
    app: AppHandle,
    state: State<HubState>,
) -> Result<(), String> {
    update_settings(&app, &state, |settings| settings.check_on_startup = enabled).map(|_| ())
}

#[tauri::command]
fn set_launch_at_login(
    enabled: bool,
    app: AppHandle,
    state: State<HubState>,
) -> Result<(), String> {
    autostart::sync(enabled)?;
    update_settings(&app, &state, |settings| settings.launch_at_login = enabled).map(|_| ())
}

/// Every window this app opens. Always-on-top is applied to all of them so the
/// detached Settings/About windows stay in the same z-band as the hub; otherwise
/// turning the setting on sinks the Settings window (the one you're using) behind
/// the hub, where it's hard to move or close.
pub(crate) const ALL_WINDOWS: [&str; 7] = [
    "main",
    "settings",
    "about",
    "installer",
    "editor",
    "help",
    "themes",
];

fn apply_always_on_top(app: &AppHandle, on: bool) {
    for label in ALL_WINDOWS {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_always_on_top(on);
        }
    }
}

#[tauri::command]
fn set_always_on_top(enabled: bool, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    update_settings(&app, &state, |settings| settings.always_on_top = enabled)?;
    apply_always_on_top(&app, enabled);
    Ok(())
}

fn apply_tray_visible(app: &AppHandle, on: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_visible(on);
    }
}

fn apply_taskbar_visible(app: &AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_skip_taskbar(!on);
    }
}

#[tauri::command]
fn set_show_in_tray(enabled: bool, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    update_settings(&app, &state, |settings| settings.show_in_tray = enabled)?;
    apply_tray_visible(&app, enabled);
    Ok(())
}

#[tauri::command]
fn set_show_in_taskbar(
    enabled: bool,
    app: AppHandle,
    state: State<HubState>,
) -> Result<(), String> {
    update_settings(&app, &state, |settings| settings.show_in_taskbar = enabled)?;
    apply_taskbar_visible(&app, enabled);
    Ok(())
}

#[tauri::command]
fn set_show_statusbar(enabled: bool, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    update_settings(&app, &state, |settings| settings.show_statusbar = enabled).map(|_| ())
}

#[tauri::command]
fn set_show_mcp_processes(
    enabled: bool,
    app: AppHandle,
    state: State<HubState>,
) -> Result<(), String> {
    update_settings(&app, &state, |settings| {
        settings.show_mcp_processes = enabled
    })
    .map(|_| ())
}

/// Read this app's persistent CLI log for the hub session (raw bytes, base64 -
/// same transport as `term://output` so the frontend can `term.write()` it
/// directly, ANSI codes included). Empty string if the app hasn't produced any
/// output yet this session (the file doesn't exist).
#[tauri::command]
fn run_log_bytes(id: String, app: AppHandle, state: State<HubState>) -> Result<String, String> {
    let Some(path) = run_log_path(&app, &state, &id) else {
        return Err("no config directory".into());
    };
    match std::fs::read(&path) {
        Ok(bytes) => Ok(base64::engine::general_purpose::STANDARD.encode(bytes)),
        Err(ref e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

#[tauri::command]
fn set_terminal_scrollback(
    value: u32,
    app: AppHandle,
    state: State<HubState>,
) -> Result<(), String> {
    update_settings(&app, &state, |settings| {
        settings.terminal_scrollback = value.max(1)
    })
    .map(|_| ())
}

#[tauri::command]
fn set_log_retention_mb(value: u32, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    update_settings(&app, &state, |settings| {
        settings.log_retention_mb = value.max(1)
    })
    .map(|_| ())
}

/// Kill app `id`'s attached MCP shim process(es) (see `is_mcp_server_of`), leaving the
/// app itself untouched. Only the shim - not the whole exe by name - is signaled,
/// so this can't take down a real running instance that shares the same image.
#[tauri::command]
fn stop_mcp_shim(id: String, state: State<HubState>) -> Result<(), String> {
    kill_mcp_shim(&state, &id)
}

/// Shared body of `stop_mcp_shim`, taking a plain `&HubState` rather than Tauri's
/// injected `State` wrapper so `control.rs`'s pipe verb can call it too
/// without going through a `#[tauri::command]`.
/// Clear the sticky "ever seen" record for one app's MCP shim (or, with `id` omitted, every
/// app's) and persist the change. Exists for test repeatability: `mcp_seen` is deliberately
/// never cleared by normal operation (see `AppStatus.mcp_seen`), so a test run that wants to
/// re-observe the sidebar's "not yet seen" state needs an explicit way back to it.
pub(crate) fn reset_mcp_seen(app: &AppHandle, state: &HubState, id: Option<&str>) -> String {
    let mut seen = lock(&state.mcp_seen);
    let msg = match id {
        Some(id) => {
            let removed = seen.remove(id);
            format!(
                "{id}: {}",
                if removed {
                    "cleared"
                } else {
                    "was not marked seen"
                }
            )
        }
        None => {
            let n = seen.len();
            seen.clear();
            format!("cleared {n} entr{}", if n == 1 { "y" } else { "ies" })
        }
    };
    save_mcp_seen(app, &seen);
    msg
}

pub(crate) fn kill_mcp_shim(state: &HubState, id: &str) -> Result<(), String> {
    let entry = lock(&state.manifest).iter().find(|e| e.id == id).cloned();
    let Some(entry) = entry else {
        return Err(format!("unknown app id: {id}"));
    };
    if entry.process_name.is_none() && mcp_pattern(&entry).is_none() {
        return Ok(());
    }
    let mut sys = System::new();
    // Bare refresh_processes() leaves cmd() empty on Windows (sysinfo 0.30 gotcha, see
    // moonpool-conpty-process-testing memory) - is_mcp_server needs cmd(), so ask for it.
    sys.refresh_processes_specifics(sysinfo::ProcessRefreshKind::everything());
    for p in sys.processes().values() {
        if is_mcp_server(p, &entry) {
            p.kill();
        }
    }
    wake_poller(state);
    Ok(())
}

/// Change the UI language.
///
/// `locale` is the user's choice and may be "auto"; `resolved` is the concrete
/// tag the frontend picked for it. Both are persisted: the choice so the picker
/// still reads "Auto", the resolved tag so `setup()` can label the tray in the
/// right language on the next launch, before a webview exists to ask.
#[tauri::command]
fn set_locale(
    locale: String,
    resolved: String,
    app: AppHandle,
    state: State<HubState>,
) -> Result<(), String> {
    update_settings(&app, &state, |settings| {
        settings.locale = locale;
        settings.locale_resolved = resolved.clone();
    })?;
    retranslate_tray(&app, &resolved);
    Ok(())
}

#[tauri::command]
fn set_transparency(value: u8, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    update_settings(&app, &state, |settings| {
        settings.transparency = value.min(90)
    })
    .map(|_| ())
}

/// Persist the Ctrl+wheel zoom factor. Clamped here as well as in the webview,
/// since the value is read back at launch and applied without further checking.
#[tauri::command]
fn set_ui_scale(scale: f64, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    update_settings(&app, &state, |settings| {
        settings.ui_scale = scale.clamp(0.5, 3.0)
    })
    .map(|_| ())
}

/// Open the log file in the default app.
#[tauri::command]
fn open_log(app: AppHandle) -> Result<(), String> {
    let path = log_path(&app).ok_or("no config directory")?;
    if !path.exists() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, "");
    }
    app.opener()
        .open_path(path.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Reveal the log file in the OS file manager, pre-selected where the platform
/// supports it (see `platform::reveal_in_folder`), instead of opening it in
/// whatever app is registered for `.log` files.
#[tauri::command]
fn reveal_log(app: AppHandle) -> Result<(), String> {
    let path = log_path(&app).ok_or("no config directory")?;
    if !path.exists() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, "");
    }
    platform::reveal_in_folder(&path);
    Ok(())
}

/// Absolute path of Moonpool's config directory (holds apps.json + AI-README.md).
#[tauri::command]
fn manifest_dir(app: AppHandle) -> Result<String, String> {
    moonpool_dir(&app)
        .map(|d| d.to_string_lossy().to_string())
        .ok_or_else(|| "no config directory".to_string())
}

/// Absolute path of the `cli-output/` directory (per-app CLI logs), for the
/// Settings UI's CLI-logging path display. It's a whole directory rather than
/// one file - each app gets its own `<slug>/<session>.log` inside it - so
/// there's no single file to reveal-and-select the way `reveal_log` does.
#[tauri::command]
fn cli_output_dir_str(app: AppHandle) -> Result<String, String> {
    cli_output_dir(&app)
        .map(|d| d.to_string_lossy().to_string())
        .ok_or_else(|| "no config directory".to_string())
}

/// Open the `cli-output/` directory itself in the OS file manager (creating it
/// first if no app has logged anything yet this session).
#[tauri::command]
fn reveal_cli_output_dir(app: AppHandle) -> Result<(), String> {
    let dir = cli_output_dir(&app).ok_or("no config directory")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Resolve an app's icon to an <img> src. Snapshots the manifest entry under the lock,
/// then runs the blocking resolution (a PowerShell exe-icon extract in step 4, a TCP
/// liveness probe in step 5) on a blocking thread so the frontend's parallel icon
/// fetches can interleave instead of serializing on the command worker.
#[tauri::command]
async fn app_icon(
    id: String,
    refresh: Option<bool>,
    app: AppHandle,
    state: State<'_, HubState>,
) -> Result<Option<String>, ()> {
    let refresh = refresh.unwrap_or(false);
    let entry = {
        let m = lock(&state.manifest);
        m.iter().find(|e| e.id == id).cloned()
    };
    let Some(entry) = entry else { return Ok(None) };
    Ok(
        tauri::async_runtime::spawn_blocking(move || resolve_icon(entry, id, app, refresh))
            .await
            .unwrap_or(None),
    )
}

/// Resolve `entry`'s icon to an <img> src: manifest icon -> icons/<id>.* -> desktop exe
/// icon -> web favicon -> None (frontend shows a glyph). Blocking; call off the async
/// command worker (see `app_icon`).
fn resolve_icon(mut entry: AppEntry, id: String, app: AppHandle, refresh: bool) -> Option<String> {
    // Resolve {MP_HOME}/{MP_DATA} tokens and ./-anchored paths so icon lookup (cwd,
    // file:// url, explicit icon path) works for portable bundles.
    entry.cwd = entry
        .cwd
        .as_deref()
        .map(|c| portable::resolve_path(c, &app));
    entry.url = entry
        .url
        .as_deref()
        .map(|u| portable::resolve_tokens(u, &app));
    entry.icon = entry
        .icon
        .as_deref()
        .map(|i| portable::resolve_path(i, &app));

    // `id` is used as a filename below (icons/<id>.<ext> and moonpool-icon-<id>.png).
    // A hand-edited apps.json could set id to something like `..\..\x`; refuse to
    // build a cache path from an id carrying a path separator or `..`.
    let id_is_safe_filename = !(id.contains('/') || id.contains('\\') || id.contains(".."));

    // 1. Explicit icon in the manifest (url / data URI passed through; path -> data URI).
    if let Some(icon) = entry
        .icon
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if icon.starts_with("data:") {
            return Some(icon.to_string());
        }
        if icon.starts_with("http://") || icon.starts_with("https://") {
            return Some(cache_bust(icon, refresh));
        }
        let p = PathBuf::from(icon);
        if p.is_file() {
            if let Some(u) = file_to_data_uri(&p) {
                return Some(u);
            }
        }
    }

    // 2. icons/<id>.<ext> in the config dir.
    if id_is_safe_filename {
        if let Some(dir) = icons_dir(&app) {
            for ext in ["png", "ico", "svg", "jpg", "jpeg", "webp"] {
                let p = dir.join(format!("{id}.{ext}"));
                if p.is_file() {
                    if let Some(u) = file_to_data_uri(&p) {
                        return Some(u);
                    }
                }
            }
        }
    }

    // 3. The app's OWN icon in its project folder (Tauri/Electron/web) - proactive,
    // works without the app running and without any config.
    for dir in app_dirs(&entry) {
        if let Some(p) = find_project_icon(&dir) {
            if let Some(u) = file_to_data_uri(&p) {
                return Some(u);
            }
        }
    }

    // 4. Desktop: extract from the built exe (cheap on-disk lookup) or, failing that,
    // the running process (a full process scan, so tried last). Cached in temp keyed
    // by the exe's mtime so we don't re-spawn PowerShell on every fetch.
    if entry.app_type == "desktop" {
        let exe = located_exe(&entry)
            .or_else(|| entry.process_name.as_deref().and_then(running_exe_path));
        if let (true, Some(exe)) = (id_is_safe_filename, exe) {
            // Per copy: two Moonpools can register the same app id for different exes.
            let out = std::env::temp_dir().join(format!(
                "{}-icon{}-{id}.png",
                instance::BASE,
                instance::suffix()
            ));
            let cached_fresh = !refresh
                && file_mtime(&out)
                    .zip(file_mtime(&exe))
                    .map(|(o, e)| o >= e)
                    .unwrap_or(false);
            if (cached_fresh || platform::extract_exe_icon(&exe, &out)) && out.is_file() {
                if let Some(u) = file_to_data_uri(&out) {
                    return Some(u);
                }
            }
        }
    }

    // 5. Web/static: the site's favicon, loaded live by the WebView, only when the
    // server is actually up (so it doesn't flash a broken image).
    if matches!(entry.app_type.as_str(), "web" | "static") {
        if let Some(url) = entry.url.as_deref() {
            if let Some(origin) = http_origin(url) {
                // Verify liveness for a local port (explicit or derived); let remote
                // hosts through (the WebView loads it, falling back to a glyph on 404).
                let up = match entry.port.or_else(|| local_port(url)) {
                    Some(p) => tcp_alive(p),
                    None => true,
                };
                if up {
                    return Some(cache_bust(&format!("{origin}/favicon.ico"), refresh));
                }
            }
        }
    }

    None
}

/// Write the full manifest to disk (used by the in-app editor).
#[tauri::command]
fn save_manifest(
    app: AppHandle,
    entries: Vec<AppEntry>,
    groups: Vec<String>,
    state: State<HubState>,
) -> Result<(), String> {
    if let Some(error) = lock(&state.manifest_error).clone() {
        return Err(format!(
            "{error}. Repair apps.json and reload it before saving from Moonpool"
        ));
    }
    let path = manifest_path(&app).ok_or("no config directory")?;
    validate_manifest(&entries)?;
    let json = manifest::to_text(&entries, &groups)?;
    persistence::atomic_write(&path, json.as_bytes()).map_err(|e| e.to_string())?;
    let groups = manifest::group_order(&groups, &entries);
    set_manifest_good(
        &state,
        manifest::Layout {
            apps: entries,
            groups,
        },
    );
    snapshot_known_good(&app, &json);
    Ok(())
}

/// Written to an app's session log when it launches again after an earlier run (dim grey),
/// stamped with local date and time.
fn restart_divider() -> Vec<u8> {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    format!("\r\n\x1b[90m---------- restarted {now} ----------\x1b[0m\r\n").into_bytes()
}

/// `WEBVIEW2_USER_DATA_FOLDER` as it was before `run()` pointed it at Moonpool's own profile.
static ORIG_WEBVIEW2_DIR: std::sync::OnceLock<Option<std::ffi::OsString>> =
    std::sync::OnceLock::new();

/// What a child process should see for `WEBVIEW2_USER_DATA_FOLDER`: the user's own value if they
/// had one, else unset. Never Moonpool's profile, which a child WebView2 app would share and can
/// hang on. If `run()` never overrode it, the current value is the user's own and passes through.
pub(crate) fn child_webview2_dir() -> Option<std::ffi::OsString> {
    ORIG_WEBVIEW2_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| std::env::var_os("WEBVIEW2_USER_DATA_FOLDER"))
}

/// Give `c` the `child_webview2_dir` value. Self-relaunches need it too, or the new copy takes
/// Moonpool's profile for the user's value and hands it to every app it launches.
pub(crate) fn set_child_webview2_dir(c: &mut std::process::Command) {
    match child_webview2_dir() {
        Some(v) => c.env("WEBVIEW2_USER_DATA_FOLDER", v),
        None => c.env_remove("WEBVIEW2_USER_DATA_FOLDER"),
    };
}

/// The inherited value, unless it is `own` profile: that came from a Moonpool that started this
/// one without restoring the environment, not from the user.
fn users_webview2_dir(
    inherited: Option<std::ffi::OsString>,
    own: &std::path::Path,
) -> Option<std::ffi::OsString> {
    inherited.filter(|v| std::path::Path::new(v) != own)
}

/// One line in an app's run history, kept in `history.json` across restarts.
#[derive(Clone, Serialize, Deserialize)]
struct HistoryEvent {
    /// Unix milliseconds.
    at: u64,
    /// "start", "stop", "exit", "restart", "gave-up" or "health".
    kind: String,
    detail: String,
}

const HISTORY_KEEP: usize = 100;
static HISTORY: std::sync::OnceLock<Mutex<HashMap<String, Vec<HistoryEvent>>>> =
    std::sync::OnceLock::new();

fn record_history(id: &str, kind: &'static str, detail: impl Into<String>) {
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut m = lock(HISTORY.get_or_init(Default::default));
    let v = m.entry(id.to_string()).or_default();
    v.push(HistoryEvent {
        at,
        kind: kind.to_string(),
        detail: detail.into(),
    });
    if v.len() > HISTORY_KEEP {
        v.remove(0);
    }
    if let Some(path) = history_file() {
        if let Ok(text) = serde_json::to_string(&*m) {
            let _ = std::fs::write(path, text);
        }
    }
}

fn history_file() -> Option<PathBuf> {
    portable::data_dir().map(|d| d.join("history.json"))
}

/// Load the saved history at startup; a missing or unreadable file means none.
fn load_history() {
    let loaded: HashMap<String, Vec<HistoryEvent>> = history_file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    *lock(HISTORY.get_or_init(Default::default)) = loaded;
}

/// When the scheduler last ticked, in unix ms (`schedule.json`): what "while Moonpool was
/// not running" is measured against.
fn schedule_file() -> Option<PathBuf> {
    portable::data_dir().map(|d| d.join("schedule.json"))
}

fn load_last_alive() -> Option<u64> {
    let text = std::fs::read_to_string(schedule_file()?).ok()?;
    serde_json::from_str::<serde_json::Value>(&text).ok()?["lastAlive"].as_u64()
}

fn save_last_alive(ms: u64) {
    if let Some(p) = schedule_file() {
        let _ = std::fs::write(p, format!("{{\"lastAlive\":{ms}}}"));
    }
}

/// Whether a `runAt` time fell between `prev_alive` and `now` (local wall clock).
fn missed_run_at(
    times: &[u32],
    now: chrono::NaiveDateTime,
    prev_alive: chrono::NaiveDateTime,
) -> bool {
    use chrono::Duration as D;
    [now.date(), now.date() - D::days(1)].iter().any(|day| {
        times.iter().any(|m| {
            day.and_hms_opt(m / 60, m % 60, 0)
                .is_some_and(|t| t > prev_alive && t <= now)
        })
    })
}

/// An app's run history as plain text for the control channel, oldest first.
pub(crate) fn history_text(id: &str) -> String {
    let events = get_app_history(id.to_string());
    if events.is_empty() {
        return format!("(no history for '{id}' this session)");
    }
    events
        .iter()
        .map(|e| {
            let secs = (e.at / 1000) as i64;
            let when = chrono::DateTime::from_timestamp(secs, 0)
                .map(|t| {
                    t.with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M:%S")
                        .to_string()
                })
                .unwrap_or_default();
            format!("{when}  {:<8} {}", e.kind, e.detail)
        })
        .collect::<Vec<_>>()
        .join(
            "
",
        )
}

/// Supervision state for `list`: consecutive automatic restarts, whether Moonpool gave up
/// restarting, and the last health-check failure note (if any).
pub(crate) fn supervision_of(id: &str) -> serde_json::Value {
    let restarts = lock(restarts()).get(id).copied().unwrap_or(0);
    let hist = get_app_history(id.to_string());
    let gave_up = hist.last().is_some_and(|e| e.kind == "gave-up");
    let health = hist
        .iter()
        .rev()
        .find(|e| e.kind == "health")
        .map(|e| e.detail.clone());
    serde_json::json!({ "restarts": restarts, "gaveUp": gave_up, "lastHealth": health })
}

#[tauri::command]
fn get_app_history(id: String) -> Vec<HistoryEvent> {
    lock(HISTORY.get_or_init(Default::default))
        .get(&id)
        .cloned()
        .unwrap_or_default()
}

/// Consecutive automatic restarts per app, and the apps whose next launch is one of them
/// (a manual launch is any launch not flagged here, and resets the count).
static RESTARTS: std::sync::OnceLock<Mutex<HashMap<String, u32>>> = std::sync::OnceLock::new();
static AUTO_LAUNCH: std::sync::OnceLock<Mutex<HashSet<String>>> = std::sync::OnceLock::new();
fn restarts() -> &'static Mutex<HashMap<String, u32>> {
    RESTARTS.get_or_init(Default::default)
}
fn auto_launch() -> &'static Mutex<HashSet<String>> {
    AUTO_LAUNCH.get_or_init(Default::default)
}
/// A run that lasted this long counts as healthy and clears the restart count.
const RESTART_HEALTHY_SECS: u64 = 60;

/// Desktop notification for an app that asked for them (`notify`).
fn notify_app(app: &AppHandle, id: &str, what: &str) {
    use tauri_plugin_notification::NotificationExt;
    let Some(state) = app.try_state::<HubState>() else {
        return;
    };
    let Some(name) = lock(&state.manifest)
        .iter()
        .find(|e| e.id == id && e.notify)
        .map(|e| e.name.clone())
    else {
        return;
    };
    let _ = app.notification().builder().title(name).body(what).show();
}

fn exit_text(ok: bool, lived: Duration) -> String {
    format!(
        "exited {} after {}s",
        if ok { "cleanly" } else { "with an error" },
        lived.as_secs()
    )
}

/// Whether an app that exited on its own should be relaunched, given its policy.
fn restart_wanted(policy: Option<&str>, success: bool) -> bool {
    match policy {
        Some("always") => true,
        Some("on-failure") => !success,
        _ => false,
    }
}

/// Called when an app's process ended without a Stop: relaunches it per its restart policy.
fn maybe_restart(app: &AppHandle, id: &str, success: bool, lived: Duration) {
    let Some(state) = app.try_state::<HubState>() else {
        return;
    };
    let Some(entry) = lock(&state.manifest).iter().find(|e| e.id == id).cloned() else {
        return;
    };
    if !restart_wanted(entry.restart.as_deref(), success) {
        return;
    }
    let count = {
        let mut m = lock(restarts());
        let c = m.entry(id.to_string()).or_insert(0);
        if lived >= Duration::from_secs(RESTART_HEALTHY_SECS) {
            *c = 0;
        }
        let max = entry.max_restarts.unwrap_or(5);
        if max > 0 && *c >= max {
            drop(m);
            log_line(app, &format!("restart {id}: gave up after {max} restarts"));
            record_history(id, "gave-up", format!("gave up after {max} restarts"));
            notify_app(app, id, "Keeps failing; Moonpool stopped restarting it.");
            return;
        }
        *c += 1;
        *c
    };
    let delay = entry.restart_delay.unwrap_or(3) as u64;
    log_line(app, &format!("restart {id}: attempt {count} in {delay}s"));
    record_history(id, "restart", format!("restart {count} in {delay}s"));
    let epoch = lock(&state.stop_epoch).get(id).copied().unwrap_or(0);
    let app = app.clone();
    let id = id.to_string();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(delay));
        let Some(state) = app.try_state::<HubState>() else {
            return;
        };
        // The user stopped or relaunched it while we waited: leave it alone.
        let stopped = lock(&state.stop_epoch).get(&id).copied().unwrap_or(0) != epoch;
        let running = state.apps.lock().map_or(true, |a| a.contains_key(&id));
        if stopped || running {
            return;
        }
        lock(auto_launch()).insert(id.clone());
        let _ = app.emit(
            "control://command",
            ControlCommand {
                action: "launch".into(),
                arg: Some(id),
                ticket: None,
            },
        );
    });
}

/// Parses `08:30, 17:00` into minutes since midnight; bad entries are skipped.
fn parse_run_times(text: &str) -> Vec<u32> {
    text.split(',')
        .filter_map(|part| {
            let (h, m) = part.trim().split_once(':')?;
            let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
            (h < 24 && m < 60).then_some(h * 60 + m)
        })
        .collect()
}

/// Launches apps on their `runEvery` / `runAt` schedules. Runs only while Moonpool does.
fn spawn_scheduler(app: AppHandle) {
    use chrono::Timelike;
    std::thread::spawn(move || {
        let begun = Instant::now();
        let mut last_every: HashMap<String, Instant> = HashMap::new();
        // Which calendar minute each app last fired for `runAt`, so a 20s tick fires once.
        let mut last_at: HashMap<String, (chrono::NaiveDate, u32)> = HashMap::new();
        // Read once: when Moonpool last ticked before this run, for catching up missed runs.
        let prev_alive = load_last_alive();
        let mut caught_up = false;
        loop {
            std::thread::sleep(Duration::from_secs(20));
            let Some(state) = app.try_state::<HubState>() else {
                return;
            };
            let entries: Vec<AppEntry> = lock(&state.manifest)
                .iter()
                .filter(|e| e.run_every.is_some() || e.run_at.is_some())
                .cloned()
                .collect();
            let now = chrono::Local::now();
            let now_ms = now.timestamp_millis().max(0) as u64;
            let minute = now.hour() * 60 + now.minute();
            let catch_up = !caught_up;
            caught_up = true;
            save_last_alive(now_ms);
            for e in entries {
                let mut due = false;
                if catch_up && e.run_missed {
                    if let Some(prev) = prev_alive {
                        let prev_local = chrono::DateTime::from_timestamp_millis(prev as i64)
                            .map(|t| t.with_timezone(&chrono::Local).naive_local());
                        if let Some(prev_local) = prev_local {
                            let at = e.run_at.as_deref().map(parse_run_times).unwrap_or_default();
                            let every_due = e.run_every.filter(|m| *m > 0).is_some_and(|m| {
                                get_app_history(e.id.clone())
                                    .iter()
                                    .rev()
                                    .find(|h| h.kind == "start")
                                    .is_some_and(|h| {
                                        let due_at = h.at + m as u64 * 60_000;
                                        due_at > prev && due_at <= now_ms
                                    })
                            });
                            if every_due || missed_run_at(&at, now.naive_local(), prev_local) {
                                log_line(&app, &format!("scheduled catch-up: {}", e.id));
                                due = true;
                            }
                        }
                    }
                }
                if let Some(mins) = e.run_every.filter(|m| *m > 0) {
                    let since = last_every.get(&e.id).copied().unwrap_or(begun);
                    if since.elapsed() >= Duration::from_secs(mins as u64 * 60) {
                        last_every.insert(e.id.clone(), Instant::now());
                        due = true;
                    }
                }
                if let Some(text) = &e.run_at {
                    let key = (now.date_naive(), minute);
                    if parse_run_times(text).contains(&minute) && last_at.get(&e.id) != Some(&key) {
                        last_at.insert(e.id.clone(), key);
                        due = true;
                    }
                }
                let running = state.apps.lock().map_or(true, |a| a.contains_key(&e.id));
                if due && !running {
                    log_line(&app, &format!("scheduled start: {}", e.id));
                    let _ = app.emit(
                        "control://command",
                        ControlCommand {
                            action: "launch".into(),
                            arg: Some(e.id.clone()),
                            ticket: None,
                        },
                    );
                }
            }
        }
    });
}

/// Polls each running app's `healthUrl` and restarts it after enough failures in a row.
fn spawn_health_checker(app: AppHandle) {
    std::thread::spawn(move || {
        // Per app: when it was last checked and how many checks failed in a row.
        let mut seen: HashMap<String, (Instant, u32)> = HashMap::new();
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let Some(state) = app.try_state::<HubState>() else {
                return;
            };
            let entries: Vec<AppEntry> = lock(&state.manifest)
                .iter()
                .filter(|e| e.health_url.is_some())
                .cloned()
                .collect();
            let running: HashMap<String, Duration> = match state.apps.lock() {
                Ok(a) => a
                    .iter()
                    .map(|(k, v)| (k.clone(), v.started.elapsed()))
                    .collect(),
                Err(_) => continue,
            };
            seen.retain(|id, _| running.contains_key(id));
            for e in entries {
                let Some(up) = running.get(&e.id) else {
                    continue;
                };
                let interval = Duration::from_secs(e.health_interval.unwrap_or(30).max(1) as u64);
                // Give a fresh start one interval before the first check.
                if *up < interval {
                    continue;
                }
                let slot = seen
                    .entry(e.id.clone())
                    .or_insert((Instant::now() - interval, 0));
                if slot.0.elapsed() < interval {
                    continue;
                }
                slot.0 = Instant::now();
                let url = e.health_url.as_deref().unwrap_or_default();
                let ok = ureq::get(url)
                    .timeout(Duration::from_secs(5))
                    .call()
                    .is_ok();
                if ok {
                    slot.1 = 0;
                    continue;
                }
                slot.1 += 1;
                let limit = e.health_failures.unwrap_or(3).max(1);
                if slot.1 >= limit {
                    log_line(
                        &app,
                        &format!("health {}: {} failed checks, restarting", e.id, slot.1),
                    );
                    record_history(
                        &e.id,
                        "health",
                        format!("{} failed checks in a row", slot.1),
                    );
                    notify_app(&app, &e.id, "Failed its health check; restarting.");
                    seen.remove(&e.id);
                    let _ = app.emit(
                        "control://command",
                        ControlCommand {
                            action: "restart".into(),
                            arg: Some(e.id.clone()),
                            ticket: None,
                        },
                    );
                }
            }
        }
    });
}

/// Launches every app marked `startAtLogin`, through the same event the control channel
/// uses so the UI creates the terminal. Waits first for the webview to be listening.
fn spawn_login_launches(app: AppHandle) {
    std::thread::spawn(move || {
        const UI_READY_SECS: u64 = 4;
        let mut plan: Vec<(String, u32)> = match app.try_state::<HubState>() {
            Some(st) => lock(&st.manifest)
                .iter()
                .filter(|e| e.start_at_login)
                .map(|e| (e.id.clone(), e.start_delay.unwrap_or(0)))
                .collect(),
            None => return,
        };
        // Stable by delay so a short delay is not stuck behind a long one.
        plan.sort_by_key(|(_, d)| *d);
        let mut elapsed = 0u64;
        std::thread::sleep(std::time::Duration::from_secs(UI_READY_SECS));
        for (id, delay) in plan {
            let wait = (delay as u64).saturating_sub(elapsed);
            std::thread::sleep(std::time::Duration::from_secs(wait));
            elapsed += wait;
            log_line(&app, &format!("login start: {id}"));
            let _ = app.emit(
                "control://command",
                ControlCommand {
                    action: "launch".into(),
                    arg: Some(id),
                    ticket: None,
                },
            );
        }
    });
}

#[tauri::command]
fn launch_app(
    id: String,
    cols: u16,
    rows: u16,
    app: AppHandle,
    state: State<HubState>,
) -> Result<(), String> {
    let entry = {
        let m = lock(&state.manifest);
        m.iter().find(|e| e.id == id).cloned()
    }
    .ok_or_else(|| format!("unknown app: {id}"))?;

    {
        let apps = lock_apps(&state)?;
        if apps.contains_key(&id) {
            return Err("already running".into());
        }
    }

    // Snapshot this id's stop epoch before spawning. If a stop_app for this id lands
    // while we're mid-launch (after the spawn below, before we win the slot), the
    // epoch will have advanced and we abort - see the Entry::Vacant arm.
    let stop_epoch_at_start = lock(&state.stop_epoch).get(&id).copied().unwrap_or(0);

    // Expand {MP_HOME}/{MP_DATA} tokens and anchor ./ paths so a portable bundle's
    // entries resolve against the folder rather than the process cwd.
    let command = entry
        .command
        .as_deref()
        .map(|c| portable::resolve_tokens(c, &app))
        .ok_or_else(|| "app has no launch command".to_string())?;
    let cwd = entry
        .cwd
        .as_deref()
        .map(|c| portable::resolve_path(c, &app))
        .unwrap_or_else(|| ".".to_string());

    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;

    // Run every launch line through the platform shell (cmd /c on Windows, sh -c
    // on Unix) so any command works with a single code path.
    let mut cmd = platform::shell_command(&command);
    cmd.cwd(&cwd);
    // Launched apps must not inherit the WebView2 profile Moonpool set for its own window (see
    // `child_webview2_dir`). Applied before the entry's own env so a config can still override it.
    match child_webview2_dir() {
        Some(v) => cmd.env("WEBVIEW2_USER_DATA_FOLDER", v),
        None => cmd.env_remove("WEBVIEW2_USER_DATA_FOLDER"),
    }
    if let Some(env) = &entry.env {
        for (k, v) in env {
            cmd.env(k, v);
        }
    }

    let mut child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let writer = Arc::new(Mutex::new(writer));
    let stop = Arc::new(AtomicBool::new(false));
    // Take ownership of the child's whole tree at spawn (before it can spawn deep
    // descendants) so Stop and exit-cleanup can kill the group reliably.
    let group = platform::ProcessGroup::own(child.process_id());

    // Reserve the slot under the lock BEFORE spawning the reader thread. The
    // "already running" guard above dropped the lock, so a concurrent launch of
    // the same id could reach here too. Re-check with the Entry API: if the id is
    // already present, tear down the app we just spawned (stop flag + kill) and
    // return, instead of overwriting/leaking the existing RunningApp. Spawning the
    // reader thread only after we win the slot also keeps a losing launch's reader
    // from later removing the winner's entry on cleanup.
    let generation = {
        use std::collections::hash_map::Entry;
        let mut apps = lock_apps(&state)?;
        match apps.entry(id.clone()) {
            Entry::Occupied(_) => {
                drop(apps);
                stop.store(true, Ordering::Relaxed);
                let _ = child.kill();
                group.kill();
                return Err("already running".into());
            }
            Entry::Vacant(slot) => {
                // Honor a stop that raced our spawn: if this id's stop epoch advanced
                // since we snapshotted it (a stop_app ran while we were spawning, found
                // no slot to remove, and returned), tear down the child we just spawned
                // instead of registering it - the user asked for it stopped.
                let stop_epoch_now = lock(&state.stop_epoch).get(&id).copied().unwrap_or(0);
                if stop_epoch_now != stop_epoch_at_start {
                    drop(apps);
                    stop.store(true, Ordering::Relaxed);
                    let _ = child.kill();
                    group.kill();
                    return Err("stopped during launch".into());
                }
                let generation = state.next_generation.fetch_add(1, Ordering::Relaxed);
                slot.insert(RunningApp {
                    writer,
                    master: pair.master,
                    child,
                    stop: stop.clone(),
                    group,
                    generation,
                    started: Instant::now(),
                });
                generation
            }
        }
    };

    // Open (or re-open/append to) this id's one log file for the hub session.
    // Best-effort: a failure here (e.g. disk full) loses persistent logging for
    // this run but must not block the launch itself.
    let run_log = open_run_log(&app, &state, &id).map(|(path, mut file)| {
        // A non-empty log means an earlier run this session: mark where this one starts, in
        // the file itself, so the tab's backfill shows the boundary after a restart.
        if file.metadata().is_ok_and(|m| m.len() > 0) {
            let _ = file.write_all(&restart_divider());
        }
        (path, file)
    });

    log_line(&app, &format!("launch {id}: {command} (cwd {cwd})"));
    let automatic = lock(auto_launch()).remove(&id);
    if !automatic {
        lock(restarts()).remove(&id);
    }
    record_history(
        &id,
        "start",
        if automatic {
            "started (automatic restart)"
        } else {
            "started"
        },
    );
    wake_poller(&state);

    // Reader thread: pump PTY bytes to the frontend until EOF/stop, then clean up.
    let app2 = app.clone();
    let id2 = id.clone();
    let stop2 = stop.clone();
    std::thread::spawn(move || {
        let mut run_log = run_log;
        // The log is append-only and shared by relaunches, so this run starts at its current length.
        let mut log_pos: u64 = run_log
            .as_ref()
            .and_then(|(_, f)| f.metadata().ok())
            .map_or(0, |m| m.len());
        let mut buf = [0u8; 8192];
        loop {
            if stop2.load(Ordering::Relaxed) {
                break;
            }
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let mut end = None;
                    if let Some((_, file)) = run_log.as_mut() {
                        if file.write_all(&buf[..n]).is_ok() {
                            log_pos += n as u64;
                            end = Some(log_pos);
                        }
                    }
                    let _ = app2.emit(
                        "term://output",
                        TermOutput {
                            id: id2.clone(),
                            data: base64::engine::general_purpose::STANDARD.encode(&buf[..n]),
                            end,
                        },
                    );
                }
                Err(_) => break,
            }
        }
        // Drop the running entry so status reflects the exit - but only if the slot is
        // still THIS run. A relaunch that reused the same id after we started exiting
        // owns a newer generation; removing/killing it here would take down the fresh
        // instance the user just started.
        let mut this_run_exited = true;
        let mut exit_ok = false;
        let mut lived = Duration::ZERO;
        if let Some(state) = app2.try_state::<HubState>() {
            // fail-closed until R3 per-app controllers: on a poisoned apps lock,
            // skip cleanup rather than act on possibly half-torn-down state.
            match state.apps.lock() {
                Ok(mut apps) => {
                    if apps.get(&id2).map(|a| a.generation) == Some(generation) {
                        if let Some(mut a) = apps.remove(&id2) {
                            // Kill the whole group, not just the top: on EOF a grandchild
                            // may still be alive (and is what held the PTY open).
                            a.group.kill();
                            exit_ok = a.child.wait().is_ok_and(|s| s.success());
                            lived = a.started.elapsed();
                            if !stop2.load(Ordering::Relaxed) {
                                record_history(&id2, "exit", exit_text(exit_ok, lived));
                                if !exit_ok {
                                    notify_app(&app2, &id2, "Exited with an error.");
                                }
                            }
                        }
                    } else {
                        // A newer run owns the slot (relaunch); this exit is stale.
                        this_run_exited = false;
                    }
                }
                Err(_) => log_line(&app2, "apps lock poisoned; skipping exit cleanup"),
            }
        }
        // Only tell the terminal the process exited if it was still ours - a relaunch
        // that reused this id has a live process the frontend shouldn't mark exited.
        if this_run_exited {
            let _ = app2.emit("term://exit", id2.clone());
        }
        if let Some(state) = app2.try_state::<HubState>() {
            wake_poller(&state);
        }
        if this_run_exited && !stop2.load(Ordering::Relaxed) {
            maybe_restart(&app2, &id2, exit_ok, lived);
        }
    });

    Ok(())
}

#[tauri::command]
fn term_input(id: String, data: String, state: State<HubState>) -> Result<(), String> {
    // Clone out just this app's writer handle and release the apps map lock before the
    // write, so a large paste blocks only this terminal's writer - not every launch /
    // stop / status op that also needs the map.
    let writer = {
        let apps = lock_apps(&state)?;
        apps.get(&id).map(|a| a.writer.clone())
    };
    if let Some(writer) = writer {
        let mut w = lock(&writer);
        w.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
        let _ = w.flush();
    }
    Ok(())
}

#[tauri::command]
fn term_resize(id: String, cols: u16, rows: u16, state: State<HubState>) -> Result<(), String> {
    let apps = lock_apps(&state)?;
    if let Some(a) = apps.get(&id) {
        a.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Explicit `killMode` wins; otherwise fall back to today's per-type default so
/// existing configs (no killMode set) behave exactly as before.
fn resolve_kill_mode<'a>(kill_mode: Option<&'a str>, app_type: &str) -> &'a str {
    kill_mode.unwrap_or(match app_type {
        "desktop" => "processName",
        "web" => "port",
        _ => "none",
    })
}

// `async`: runs on the runtime's thread pool instead of the main thread, because a stop command
// or port kill is awaited below and must not freeze the hub window while it runs.
#[tauri::command(async)]
fn stop_app(id: String, app: AppHandle, state: State<HubState>) -> Result<(), String> {
    record_history(&id, "stop", "stopped");
    // Advance this id's stop epoch first, in its own short-lived lock (released before
    // we touch `apps`). A launch mid-spawn snapshots this value and re-checks it under
    // the apps lock; bumping it here makes such a launch abort instead of registering a
    // child we're trying to stop. Done before-and-outside the apps lock so the ordering
    // stays one-lock-at-a-time (launch takes apps then epoch; stop never holds both),
    // which rules out an apps<->epoch deadlock.
    {
        let seq = state.stop_seq.fetch_add(1, Ordering::Relaxed);
        lock(&state.stop_epoch).insert(id.clone(), seq);
    }

    let entry = {
        let m = lock(&state.manifest);
        m.iter().find(|e| e.id == id).cloned()
    };

    // Kill the PTY subtree we own. child.kill() ends cmd.exe, but the launch
    // scripts spawn deep trees (cmd -> pwsh -> npm -> node/cargo -> app), so
    // tree-kill the whole subtree by PID.
    if let Some(mut a) = lock_apps(&state)?.remove(&id) {
        a.stop.store(true, Ordering::Relaxed);
        let _ = a.child.kill();
        // Kill the owned group: TerminateJobObject takes down every descendant by job
        // membership (re-parented grandchildren included), which a snapshot taskkill /T
        // by PID can miss. Falls back to kill_tree(pid) when there is no job.
        a.group.kill();
    }

    if let Some(e) = entry {
        let kill_mode = resolve_kill_mode(e.kill_mode.as_deref(), &e.app_type);
        match kill_mode {
            // A desktop app may outlive the PTY tree (the window detaches from the
            // dev server), so also kill it by name.
            "processName" => {
                if let Some(pn) = &e.process_name {
                    platform::kill_by_name(pn);
                }
            }
            // A web server subprocess can linger holding the port; free it. Dangerous
            // for a Docker-published port on Windows (see AppEntry::kill_mode) - such
            // apps should set killMode "command" or "none" instead.
            "port" => {
                if let Some(port) = e.port {
                    let out = platform::free_port(port);
                    if !out.is_empty() {
                        log_line(&app, &out);
                    }
                }
            }
            // Run a caller-supplied stop command (e.g. `docker compose stop app`) and
            // wait for it, so a subsequent restart's relaunch doesn't race it.
            "command" => {
                if let Some(cmd) = &e.stop_command {
                    // Same {MP_HOME}/{MP_DATA} and ./ expansion launch_app applies.
                    let cmd = portable::resolve_tokens(cmd, &app);
                    let cwd = e.cwd.as_deref().map(|c| portable::resolve_path(c, &app));
                    platform::run_stop_command(&cmd, cwd.as_deref(), e.env.as_ref());
                }
            }
            // Nothing further to do - this app's lifecycle beyond the PTY tree isn't
            // Moonpool's to manage (e.g. a Docker Compose app: the container keeps
            // running regardless, and `command` is already an idempotent recreate).
            _ => {}
        }
    }
    wake_poller(&state);
    Ok(())
}

/// Whether a resolved url may be handed to the OS opener: web links, `mailto:` and `file://`.
/// `file://` is deliberately allowed with no extension check: static dashboards and local pages
/// (.html, .php, ...) are a documented use, and anyone who can write `apps.json` can already
/// run any program through an app's `command`, so filtering file types here would protect
/// nothing. Script-ish and opaque schemes (`javascript:`, `vbscript:`, `data:`, ...) stay refused.
fn is_openable_url(url: &str) -> bool {
    let u = url.trim_start().to_ascii_lowercase();
    u.starts_with("http://")
        || u.starts_with("https://")
        || u.starts_with("mailto:")
        || u.starts_with("file://")
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    let url = portable::resolve_tokens(&url, &app);
    if !is_openable_url(&url) {
        return Err(format!("refusing to open non-web url: {url}"));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn tcp_alive(port: u16) -> bool {
    platform::port_listening(port)
}

#[cfg(not(windows))]
fn tcp_alive(port: u16) -> bool {
    // Probe both loopback stacks: a dev server may bind IPv4 (127.0.0.1) or be
    // IPv6-only ([::1]). local_port() collapses localhost/127.0.0.1/[::1] to just the
    // port, so without the v6 attempt an IPv6-only app would always read as "down".
    // On loopback a closed port refuses immediately, so the second probe only costs
    // real time in the rare case something filters loopback.
    for ip in [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ] {
        let addr = SocketAddr::new(ip, port);
        if TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok() {
            return true;
        }
    }
    false
}

fn process_running(sys: &System, e: &AppEntry) -> bool {
    let Some(pn) = &e.process_name else {
        return false;
    };
    sys.processes()
        .values()
        .any(|p| matches_process_name(p, pn) && !is_mcp_server(p, e))
}

/// Whether an MCP server for app `e` is currently attached (see `is_mcp_server_of`).
fn mcp_shim_running(sys: &System, e: &AppEntry) -> bool {
    sys.processes().values().any(|p| is_mcp_server(p, e))
}

/// Background poller: emits `status://update` every ~2s, or every 250ms for a few
/// seconds after `wake_poller`.
fn spawn_status_poller(app: AppHandle) {
    std::thread::spawn(move || {
        let mut sys = System::new();
        let mut sampler = stats::StatsSampler::new();
        let mut last_stats: Option<Instant> = None;
        // Apps we've already auto-opened a browser for this run (once per launch).
        let mut opened: HashSet<String> = HashSet::new();
        loop {
            let tick_start = Instant::now();
            let entries = {
                match app.try_state::<HubState>() {
                    Some(s) => lock(&s.manifest).clone(),
                    None => break,
                }
            };
            // Bare refresh_processes() leaves cmd() empty on Windows (sysinfo 0.30 gotcha, see
            // moonpool-conpty-process-testing memory) - process_running/mcp_shim_running need
            // cmd() to tell a real app apart from its own `<exe> mcp` shim, so ask for it.
            sys.refresh_processes_specifics(sysinfo::ProcessRefreshKind::everything());

            // Reap exited PTY children. The reader thread clears the map on EOF, but a
            // lingering grandchild can hold the PTY open so EOF never fires - which would
            // leave the app stuck "managed" (permanent amber). try_wait() on the top
            // process is the reliable liveness signal.
            let managed: HashSet<String> = match app.try_state::<HubState>() {
                // fail-closed until R3 per-app controllers: never recover a poisoned
                // apps lock. Skip this reap tick and treat nothing as managed.
                Some(state) => match state.apps.lock() {
                    Ok(mut apps) => {
                        let dead: Vec<(String, bool, Duration)> = apps
                            .iter_mut()
                            .filter_map(|(id, a)| match a.child.try_wait() {
                                Ok(Some(status)) => {
                                    a.stop.store(true, Ordering::Relaxed);
                                    Some((id.clone(), status.success(), a.started.elapsed()))
                                }
                                _ => None,
                            })
                            .collect();
                        for (id, _, _) in &dead {
                            // Reap the whole group: try_wait only saw the TOP process
                            // exit; a re-parented grandchild can still be alive (this is
                            // the leak the job ownership closes). Killing by job membership
                            // is safe here even though the top PID is dead+recyclable.
                            if let Some(a) = apps.remove(id) {
                                a.group.kill();
                            }
                            let _ = app.emit("term://exit", id.clone());
                        }
                        let alive: HashSet<String> = apps.keys().cloned().collect();
                        drop(apps);
                        for (id, ok, lived) in dead {
                            record_history(&id, "exit", exit_text(ok, lived));
                            if !ok {
                                notify_app(&app, &id, "Exited with an error.");
                            }
                            maybe_restart(&app, &id, ok, lived);
                        }
                        alive
                    }
                    Err(_) => {
                        log_line(&app, "apps lock poisoned; skipping status reap this tick");
                        HashSet::new()
                    }
                },
                None => break,
            };

            let hub_state = app.try_state::<HubState>();
            let mut statuses = Vec::with_capacity(entries.len());
            for e in &entries {
                let is_managed = managed.contains(&e.id);
                let mut detected = false;
                let mut mcp_running = false;
                if e.process_name.is_some() {
                    detected = process_running(&sys, e);
                }
                if e.process_name.is_some() || mcp_pattern(e).is_some() {
                    mcp_running = mcp_shim_running(&sys, e);
                }
                // A shim that has EVER been observed stays "seen" even after it exits -
                // see `AppStatus::mcp_seen`. Only a newly-seen id triggers a disk write.
                let mcp_seen = match &hub_state {
                    Some(state) => {
                        if mcp_running {
                            let mut seen = lock(&state.mcp_seen);
                            if seen.insert(e.id.clone()) {
                                save_mcp_seen(&app, &seen);
                            }
                            true
                        } else {
                            lock(&state.mcp_seen).contains(&e.id)
                        }
                    }
                    None => mcp_running,
                };
                if !detected {
                    if let Some(port) = e.port {
                        detected = tcp_alive(port);
                    }
                }
                // A CLI/shell tab has neither port nor process marker; treat the
                // owned PTY as its "running" signal.
                let running =
                    detected || (is_managed && e.port.is_none() && e.process_name.is_none());

                // Open the browser once, when a web app we launched first goes green.
                if detected && is_managed && e.open_browser && !opened.contains(&e.id) {
                    if let Some(url) = &e.url {
                        let url = portable::resolve_tokens(url, &app);
                        if is_openable_url(&url) {
                            let _ = app.opener().open_url(url, None::<&str>);
                        }
                        // Mark as handled either way so a rejected url isn't retried
                        // every poll tick.
                        opened.insert(e.id.clone());
                    }
                }
                if !detected {
                    opened.remove(&e.id);
                }

                statuses.push(AppStatus {
                    id: e.id.clone(),
                    running,
                    managed: is_managed,
                    mcp_running,
                    mcp_seen,
                });
            }
            if let Some(state) = app.try_state::<HubState>() {
                *lock(&state.last_statuses) = statuses.clone();
            }
            write_state(&app);
            let _ = app.emit("status://update", statuses);
            // Only sample + emit system stats when the status bar is on, so the
            // extra sysinfo refresh costs nothing for users who keep it hidden. Held to
            // the slow cadence: fast ticks are for status, and CPU% needs a real interval.
            let show_statusbar = app
                .try_state::<HubState>()
                .map(|s| lock(&s.settings).show_statusbar)
                .unwrap_or(true);
            if show_statusbar && last_stats.is_none_or(|t| t.elapsed() >= POLL_SLOW) {
                let _ = app.emit("sysstats", sampler.sample());
                last_stats = Some(Instant::now());
            }
            let tick = tick_start.elapsed();
            if tick >= POLL_FAST {
                log_line(&app, &format!("status tick took {}ms", tick.as_millis()));
            }

            let Some(state) = app.try_state::<HubState>() else {
                break;
            };
            let mut w = lock(&state.poll_wake);
            if !w.kick {
                let fast = w.fast_until.is_some_and(|t| Instant::now() < t);
                let wait = if fast { POLL_FAST } else { POLL_SLOW };
                w = state
                    .poll_cv
                    .wait_timeout_while(w, wait, |w| !w.kick)
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
            w.kick = false;
        }
    });
}

// ---------------------------------------------------------------------------
// External control channel (argv forwarded from a second launch of this copy)
// ---------------------------------------------------------------------------

/// A command forwarded to the UI, mirroring a user action so the terminal tab,
/// icons, and status all stay consistent. `arg` is the app id where relevant.
#[derive(Clone, serde::Serialize)]
struct ControlCommand {
    action: String,
    arg: Option<String>,
    /// Caller-supplied correlation key. When present, the UI reports the command's
    /// outcome back under this key in state.json (see `report_outcome`).
    ticket: Option<String>,
}

/// Block until the process `pid` has exited (or a ~10s safety timeout). Used by the
/// `--wait-pid` relaunch handshake so a freshly-spawned copy doesn't collide with the
/// per-copy lock (see `instance`) still held by the process that spawned it.
fn wait_for_pid_exit(pid: u32) {
    use sysinfo::{Pid, System};
    let target = Pid::from_u32(pid);
    let mut sys = System::new();
    for _ in 0..200 {
        if !sys.refresh_process(target) {
            return; // process is gone
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Every action word `dispatch_control` understands on the argv path. `mcp.rs` checks each of
/// these (and every control-channel verb) against its hub-process scan's `NON_HUB_TOKENS` in a
/// test, so a new verb added here must be listed too.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const ARGV_VERBS: &[&str] = &[
    "launch",
    "stop",
    "restart",
    "reload",
    "refresh-icons",
    "help",
    "show",
    "quit",
    "dump",
    "paths",
    "read-config",
    "write-config",
    "restore-config",
];

/// Split `argv` (exe path first) into its positional words and the optional `--ticket <key>`.
fn split_ticket(argv: &[String]) -> (Vec<&str>, Option<String>) {
    let raw: Vec<&str> = argv.iter().skip(1).map(String::as_str).collect();
    let mut positional: Vec<&str> = Vec::new();
    let mut ticket: Option<String> = None;
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == "--ticket" {
            ticket = raw.get(i + 1).map(|s| s.to_string());
            i += 2;
        } else {
            positional.push(raw[i]);
            i += 1;
        }
    }
    (positional, ticket)
}

/// Handle a second launch of this copy, forwarded over the control channel's `argv` verb
/// (see `instance::forward`). `argv[0]` is the exe path (a placeholder when forwarded); the
/// rest is the command, e.g. `moonpool.exe launch my-app`.
pub(crate) fn dispatch_control(app: &AppHandle, argv: &[String]) {
    // Pull an optional `--ticket <key>` correlation flag out of the args; the rest
    // are positional (action + app id) exactly as before.
    let (positional, ticket) = split_ticket(argv);

    // A login entry firing while the hub already runs must not surface the window.
    if positional
        .first()
        .is_some_and(|a| *a == autostart::HIDDEN_FLAG)
    {
        return;
    }
    let action = match positional.first() {
        Some(a) => a.to_lowercase(),
        None => {
            // A bare second launch just means "come back" - surface the window.
            show_main(app);
            return;
        }
    };
    let arg = positional.get(1).map(|s| s.to_string());

    // `show` acts on the window directly; everything else is handled by the UI,
    // which owns launching/stopping/reloading/icon refresh.
    if action == "show" {
        show_main(app);
        return;
    }
    // `quit` shuts the hub down, same as the tray Quit item. Answered here so the
    // MCP `moonpool_shutdown_launcher` tool can boot the hub back down; the caller
    // confirms by watching the process leave, so no ticket flush is needed first.
    if action == "quit" {
        log_line(app, "control: quit");
        app.exit(0);
        return;
    }
    // `dump` is answered entirely here: the output ring lives in Rust, so there is
    // no need to round-trip through the UI. Writes the app's recent console output
    // to a file and reports the path back through the ticket detail.
    if action == "dump" {
        let (status, detail) = dump_term_log(app, arg.as_deref(), &positional);
        log_line(app, &format!("control: dump -> {status}: {detail}"));
        if let Some(t) = &ticket {
            record_ticket(app, t, &action, arg.clone(), status, Some(detail));
        }
        return;
    }
    // `paths` is answered entirely here, like `dump`: report every filesystem
    // location the *hub* process resolves (config dir, apps.json, state.json, log,
    // dumps, icons) plus whether it is portable and which exe is running. Lets an
    // agent confirm exactly which apps.json this resident instance reads, instead
    // of guessing when an edit "doesn't take".
    if action == "paths" {
        let detail = hub_paths_report(app);
        log_line(app, "control: paths");
        if let Some(t) = &ticket {
            record_ticket(app, t, &action, None, "ok", Some(detail));
        }
        return;
    }
    // `read-config` is answered here like `dump`: write the current on-disk manifest
    // plus a version token to a file and report its path. The token feeds the
    // compare-and-swap in `write-config`, so an agent reads then writes without ever
    // clobbering a concurrent edit - and never has to touch apps.json directly.
    if action == "read-config" {
        let (status, detail) = read_config_cmd(app);
        log_line(app, &format!("control: read-config -> {status}"));
        if let Some(t) = &ticket {
            record_ticket(app, t, &action, None, status, Some(detail));
        }
        return;
    }
    // `write-config <src-file> [expected-token]` replaces apps.json with the validated
    // JSON in <src-file>, but only if the current file still matches [expected-token]
    // (compare-and-swap) AND the new manifest validates. An invalid manifest is rejected
    // with the exact error and the file is left untouched. Returns the new token.
    if action == "write-config" {
        let (status, detail) = write_config_cmd(app, &positional);
        log_line(app, &format!("control: write-config -> {status}: {detail}"));
        if let Some(t) = &ticket {
            record_ticket(
                app,
                t,
                &action,
                positional.get(1).map(|s| s.to_string()),
                status,
                Some(detail),
            );
        }
        return;
    }
    // `restore-config [selector]` rolls apps.json back to a known-good snapshot from the
    // history ring. With no selector it writes the ring listing to a file (like
    // read-config) so the agent can choose; with an index or filename it validates that
    // snapshot and commits it. Answered here like the other config verbs.
    if action == "restore-config" {
        let (status, detail) = restore_config_cmd(app, &positional);
        log_line(
            app,
            &format!("control: restore-config -> {status}: {detail}"),
        );
        if let Some(t) = &ticket {
            record_ticket(
                app,
                t,
                &action,
                positional.get(1).map(|s| s.to_string()),
                status,
                Some(detail),
            );
        }
        return;
    }
    if !matches!(
        action.as_str(),
        "launch" | "stop" | "restart" | "reload" | "refresh-icons" | "help"
    ) {
        log_line(
            app,
            &format!("control: ignoring unknown command '{action}'"),
        );
        if let Some(t) = &ticket {
            record_ticket(
                app,
                t,
                &action,
                arg.clone(),
                "error",
                Some("unknown command".into()),
            );
        }
        return;
    }
    log_line(
        app,
        &format!(
            "control: {action}{}",
            arg.as_deref().map(|a| format!(" {a}")).unwrap_or_default()
        ),
    );
    // Record a pending outcome up front so a caller polling state.json sees the
    // command was received even before the UI finishes acting on it.
    if let Some(t) = &ticket {
        record_ticket(app, t, &action, arg.clone(), "pending", None);
    }
    let _ = app.emit(
        "control://command",
        ControlCommand {
            action,
            arg,
            ticket,
        },
    );
}

/// Strip ANSI/VT escape sequences so a dumped log reads as plain text. Handles
/// CSI (`ESC [ ... final`), OSC (`ESC ] ... BEL or ST`) and short two-byte
/// escapes; anything else is passed through.
pub(crate) fn strip_ansi(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let src: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < src.len() {
        if src[i] != '\u{1b}' {
            // Drop carriage returns: the PTY pairs one with every newline, and
            // progress redraws would otherwise leave garbled overwritten lines.
            if src[i] != '\r' {
                out.push(src[i]);
            }
            i += 1;
            continue;
        }
        match src.get(i + 1) {
            Some('[') => {
                i += 2;
                while i < src.len() && !matches!(src[i], '@'..='~') {
                    i += 1;
                }
                i += 1;
            }
            Some(']') => {
                i += 2;
                while i < src.len() {
                    if src[i] == '\u{7}' {
                        i += 1;
                        break;
                    }
                    if src[i] == '\u{1b}' && src.get(i + 1) == Some(&'\\') {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
            }
            Some(_) => i += 2,
            None => i += 1,
        }
    }
    out
}

/// Back the `dump <app-id> [out-path]` control command. With no `out-path`, just
/// hands back this app's one persistent log for the hub session (see
/// `run_log_path`) - no copy, no rewrite, so "current output file is never
/// truncated" holds. With an `out-path`, copies the log out as ANSI-stripped
/// plain text to that caller-chosen destination (a one-shot export, distinct
/// from the growing log itself).
fn dump_term_log(app: &AppHandle, id: Option<&str>, positional: &[&str]) -> (&'static str, String) {
    let Some(id) = id else {
        return ("error", "dump needs an app id".into());
    };
    let Some(state) = app.try_state::<HubState>() else {
        return ("error", "hub state unavailable".into());
    };
    let Some(log_path) = run_log_path(app, &state, id) else {
        return ("error", "no config directory".into());
    };
    if !log_path.is_file() {
        return (
            "error",
            format!("no console output recorded for '{id}' (not launched this session)"),
        );
    }
    match positional.get(2) {
        None => ("ok", log_path.display().to_string()),
        Some(out) => {
            let bytes = match std::fs::read(&log_path) {
                Ok(b) => b,
                Err(e) => return ("error", format!("cannot read {}: {e}", log_path.display())),
            };
            let text = strip_ansi(&bytes);
            let out_path = PathBuf::from(out);
            match std::fs::write(&out_path, &text) {
                Ok(()) => ("ok", out_path.display().to_string()),
                Err(e) => ("error", format!("cannot write {}: {e}", out_path.display())),
            }
        }
    }
}

/// FNV-1a 64-bit content hash of the manifest bytes, hex. A dependency-free, stable
/// version token for the read/write-config compare-and-swap: `write-config` commits
/// only if the current file still hashes to the token the caller read. The hub only
/// ever hashes the one real file, so this is immune to the sandbox path-shadow issue.
fn manifest_token(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Back the `read-config` control command: write the current on-disk manifest, its
/// version token, and its validity to a JSON file and return (status, path). Reads the
/// raw bytes (not the in-memory copy) so the token matches exactly what `write-config`'s
/// compare-and-swap will check.
fn read_config_cmd(app: &AppHandle) -> (&'static str, String) {
    let Some(path) = manifest_path(app) else {
        return ("error", "no config directory".into());
    };
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(ref e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return ("error", format!("cannot read {}: {e}", path.display())),
    };
    let token = if bytes.is_empty() {
        "none".to_string()
    } else {
        manifest_token(&bytes)
    };
    let text = String::from_utf8_lossy(&bytes).to_string();
    // Validate for the caller's benefit; this does NOT block reading a broken file.
    let (valid, error) = match parse_manifest_text(&text) {
        Ok(_) => (true, serde_json::Value::Null),
        Err(e) => (false, serde_json::Value::String(e)),
    };
    let payload = serde_json::json!({
        "token": token,
        "valid": valid,
        "error": error,
        "path": path.display().to_string(),
        "manifest_text": text,
    });
    let Some(dir) = moonpool_dir(app).map(|d| d.join("dumps")) else {
        return ("error", "no config directory".into());
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return ("error", format!("cannot create {}: {e}", dir.display()));
    }
    let out = dir.join("read-config.json");
    match std::fs::write(&out, payload.to_string()) {
        Ok(()) => ("ok", out.display().to_string()),
        Err(e) => ("error", format!("cannot write {}: {e}", out.display())),
    }
}

/// Decide the outcome of a write-config request WITHOUT touching the filesystem:
/// compare-and-swap the token against `current`, then parse+validate `new_text`.
/// Returns the normalized pretty JSON to write on success, or the exact rejection
/// reason. Split out so both guard branches are unit-testable without a live hub.
fn plan_config_write(
    current: &[u8],
    expected_token: Option<&str>,
    new_text: &str,
) -> Result<String, String> {
    let current_token = if current.is_empty() {
        "none".to_string()
    } else {
        manifest_token(current)
    };
    if let Some(expected) = expected_token {
        if expected != current_token {
            return Err(format!(
                "stale token: apps.json changed since it was read (you have {expected}, current is {current_token}); re-read and reapply your edit"
            ));
        }
    }
    let layout =
        parse_manifest_text(new_text).map_err(|e| format!("rejected invalid manifest: {e}"))?;
    manifest::to_text(&layout.apps, &layout.groups)
}

/// How many known-good manifests to retain in the rollback ring.
const KNOWN_GOOD_KEEP: usize = 10;

/// Keep a ring of the last [`KNOWN_GOOD_KEEP`] VALIDATED manifests under
/// `apps.json.history\` so a bad edit can be rolled back. `pretty` must be the
/// normalized, already-validated manifest JSON. No-ops (no new file) when it matches
/// the newest snapshot, so an unchanged reload never churns the ring. Best-effort:
/// any IO error is logged-by-omission and never blocks the write that triggered it.
fn snapshot_known_good(app: &AppHandle, pretty: &str) {
    let Some(dir) = moonpool_dir(app).map(|d| d.join("apps.json.history")) else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    // Existing snapshots, oldest-first: the fixed-width millis name prefix sorts
    // lexically in time order.
    let mut snaps: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    snaps.sort();
    // Dedup against the newest snapshot so a reload that pulled no change is a no-op.
    if let Some(newest) = snaps.last() {
        if std::fs::read_to_string(newest).ok().as_deref() == Some(pretty) {
            return;
        }
    }
    let token = manifest_token(pretty.as_bytes());
    let name = format!("{}-{}.json", now_millis(), &token[..8]);
    let path = dir.join(&name);
    if std::fs::write(&path, pretty).is_err() {
        return;
    }
    snaps.push(path);
    // Prune the oldest beyond the keep count.
    if snaps.len() > KNOWN_GOOD_KEEP {
        for old in &snaps[..snaps.len() - KNOWN_GOOD_KEEP] {
            let _ = std::fs::remove_file(old);
        }
    }
    log_line(app, &format!("known-good manifest snapshot -> {name}"));
}

/// Back the `write-config <src-file> [expected-token]` control command. Replaces
/// apps.json with the JSON in `src-file` after two guards (see `plan_config_write`):
/// a compare-and-swap on `expected-token` and full validation. On success writes
/// atomically, hot-swaps the in-memory manifest, nudges the UI to refresh, and returns
/// the new token; on either guard failing, the file is left untouched.
fn write_config_cmd(app: &AppHandle, positional: &[&str]) -> (&'static str, String) {
    let Some(src) = positional.get(1) else {
        return ("error", "write-config needs a source file path".into());
    };
    let Some(path) = manifest_path(app) else {
        return ("error", "no config directory".into());
    };
    let current = std::fs::read(&path).unwrap_or_default();
    let new_text = match std::fs::read_to_string(src) {
        Ok(t) => t,
        Err(e) => return ("error", format!("cannot read source {src}: {e}")),
    };
    let json = match plan_config_write(&current, positional.get(2).copied(), &new_text) {
        Ok(j) => j,
        Err(e) => return ("error", e),
    };
    if let Err(e) = commit_manifest_json(app, &path, &json) {
        return ("error", e);
    }
    ("ok", manifest_token(json.as_bytes()))
}

/// Commit already-validated, normalized manifest JSON: atomic write to `path`, hot-swap
/// the in-memory manifest, ring-snapshot it, and nudge the UI to re-pull. Shared by
/// write-config and restore-config so the two commit paths cannot drift. `json` MUST have
/// come from `plan_config_write` (i.e. validated), so the re-parse here cannot fail.
fn commit_manifest_json(app: &AppHandle, path: &Path, json: &str) -> Result<(), String> {
    persistence::atomic_write(path, json.as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    if let (Some(state), Ok(layout)) = (app.try_state::<HubState>(), manifest::parse(json)) {
        set_manifest_good(&state, layout);
    }
    snapshot_known_good(app, json);
    // Nudge the UI to re-pull so the grid reflects the change (mirrors a `reload`).
    let _ = app.emit(
        "control://command",
        ControlCommand {
            action: "reload".to_string(),
            arg: None,
            ticket: None,
        },
    );
    Ok(())
}

/// Snapshot files in the known-good ring, NEWEST-FIRST (index 1 = most recent). The
/// fixed-width millis name prefix sorts lexically in time order, so a sort + reverse
/// gives newest-first without parsing timestamps.
fn known_good_snapshots(app: &AppHandle) -> Vec<PathBuf> {
    let Some(dir) = moonpool_dir(app).map(|d| d.join("apps.json.history")) else {
        return Vec::new();
    };
    let mut snaps: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    snaps.sort();
    snaps.reverse();
    snaps
}

/// Resolve a restore selector against the newest-first snapshot `names`: a 1-based index
/// (1 = newest) or an exact filename. Returns the index into `names`, or an explanatory
/// error. Pure, so both the index and filename paths are unit-testable without a hub.
fn resolve_snapshot(names: &[String], selector: &str) -> Result<usize, String> {
    if let Ok(n) = selector.parse::<usize>() {
        if n >= 1 && n <= names.len() {
            return Ok(n - 1);
        }
        return Err(format!(
            "no snapshot #{n}: there {} (call moonpool_restore_config with no argument to list them)",
            match names.len() {
                0 => "are none".to_string(),
                1 => "is 1".to_string(),
                k => format!("are {k}"),
            }
        ));
    }
    names.iter().position(|f| f == selector).ok_or_else(|| {
        format!(
            "no snapshot named '{selector}': list them with moonpool_restore_config (no argument)"
        )
    })
}

/// Back the `restore-config [selector]` control command. With no selector, write the
/// ring listing (newest-first, with index/filename/timestamp/app-count/validity) to a
/// file and return its path, mirroring `read-config`. With a selector (index or
/// filename), validate that snapshot and, only if it is a valid manifest, commit it as
/// the new apps.json - a corrupt snapshot is refused so a restore can never brick the
/// launcher. No compare-and-swap: a restore is a deliberate overwrite of whatever is
/// current with a chosen past-good version.
fn restore_config_cmd(app: &AppHandle, positional: &[&str]) -> (&'static str, String) {
    let snaps = known_good_snapshots(app);
    let names: Vec<String> = snaps
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
        .collect();

    // List mode: no selector.
    let Some(selector) = positional.get(1) else {
        let items: Vec<serde_json::Value> = snaps
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let name = names.get(i).cloned().unwrap_or_default();
                let text = std::fs::read_to_string(p).unwrap_or_default();
                let (app_count, valid) = match parse_manifest_text(&text) {
                    Ok(v) => (v.apps.len() as i64, true),
                    Err(_) => (-1, false),
                };
                // The millis timestamp is the filename prefix before the first '-'.
                let millis: u64 = name
                    .split('-')
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                serde_json::json!({
                    "index": i + 1,
                    "filename": name,
                    "millis": millis,
                    "app_count": app_count,
                    "valid": valid,
                })
            })
            .collect();
        let payload = serde_json::json!({ "count": items.len(), "snapshots": items });
        let Some(dir) = moonpool_dir(app).map(|d| d.join("dumps")) else {
            return ("error", "no config directory".into());
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return ("error", format!("cannot create {}: {e}", dir.display()));
        }
        let out = dir.join("restore-config.json");
        return match std::fs::write(&out, payload.to_string()) {
            Ok(()) => ("ok", out.display().to_string()),
            Err(e) => ("error", format!("cannot write {}: {e}", out.display())),
        };
    };

    // Restore mode: resolve, read, validate, commit.
    if snaps.is_empty() {
        return (
            "error",
            "no known-good snapshots yet: the ring fills as validated manifest changes are made"
                .into(),
        );
    }
    let idx = match resolve_snapshot(&names, selector) {
        Ok(i) => i,
        Err(e) => return ("error", e),
    };
    let text = match std::fs::read_to_string(&snaps[idx]) {
        Ok(t) => t,
        Err(e) => return ("error", format!("cannot read snapshot {}: {e}", names[idx])),
    };
    let Some(path) = manifest_path(app) else {
        return ("error", "no config directory".into());
    };
    // Validate the snapshot before committing (a corrupt one must not brick apps.json).
    // No expected-token: restore intentionally overwrites the current file.
    let json = match plan_config_write(&[], None, &text) {
        Ok(j) => j,
        Err(e) => {
            return (
                "error",
                format!(
                    "snapshot {} is not a valid manifest, not restoring: {e}",
                    names[idx]
                ),
            )
        }
    };
    if let Err(e) = commit_manifest_json(app, &path, &json) {
        return ("error", e);
    }
    let count = manifest::parse(&json).map(|v| v.apps.len()).unwrap_or(0);
    (
        "ok",
        format!(
            "restored {} ({count} apps); new version token {}",
            names[idx],
            manifest_token(json.as_bytes())
        ),
    )
}

/// Milliseconds since the Unix epoch (0 if the clock is somehow before it).
fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Write a machine-readable snapshot (apps + live status + recent control-command
/// outcomes) to <config>/Moonpool/state.json. Refreshed every status tick and
/// again immediately whenever a ticket's outcome changes, so a script/agent can
/// read back what's registered, what's running, and whether its tagged command
/// succeeded - all without a stdout reply channel.
fn write_state(app: &AppHandle) {
    let Some(path) = moonpool_dir(app).map(|d| d.join("state.json")) else {
        return;
    };
    let Some(state) = app.try_state::<HubState>() else {
        return;
    };
    let _writer = lock(&state.state_write);
    let entries = lock(&state.manifest).clone();
    let statuses = lock(&state.last_statuses).clone();
    let tickets = {
        // Expire stale records even when no new command arrives.
        let mut tickets = lock(&state.tickets);
        prune_tickets(&mut tickets, now_millis());
        tickets.clone()
    };
    let snapshot = serde_json::json!({
        "apps": entries,
        "statuses": statuses,
        "tickets": tickets,
    });
    if let Ok(text) = serde_json::to_string_pretty(&snapshot) {
        let _ = persistence::atomic_write(&path, text.as_bytes());
    }
}

fn prune_tickets(tickets: &mut Vec<Ticket>, now: u64) {
    let age = |t: &Ticket| now.saturating_sub(t.ts);
    let completed = |t: &Ticket| t.status == "ok" || t.status == "error";

    // Absolute expiry: a completed outcome past the TTL goes even under the cap.
    // Pending is never removed by age.
    tickets.retain(|t| !(completed(t) && age(t) >= TICKET_TTL_MS));

    // Soft cap. Only completed outcomes past the observation floor are eligible to
    // be dropped; pending records and fresh-completed outcomes may push the list
    // past MAX_TICKETS until they either complete or age past the floor.
    if tickets.len() <= MAX_TICKETS {
        return;
    }
    let mut excess = tickets.len() - MAX_TICKETS;
    // Oldest cap-eligible first (largest age == smallest ts).
    let mut eligible: Vec<usize> = tickets
        .iter()
        .enumerate()
        .filter(|(_, t)| completed(t) && age(t) >= TICKET_OBSERVE_MS)
        .map(|(i, _)| i)
        .collect();
    eligible.sort_by_key(|&i| tickets[i].ts);
    let mut drop_idx: std::collections::HashSet<usize> = std::collections::HashSet::new();
    for &i in eligible.iter() {
        if excess == 0 {
            break;
        }
        drop_idx.insert(i);
        excess -= 1;
    }
    if drop_idx.is_empty() {
        return;
    }
    let mut i = 0usize;
    tickets.retain(|_| {
        let keep = !drop_idx.contains(&i);
        i += 1;
        keep
    });
}

/// Insert or update a ticket record, then flush state.json so a poller on the
/// caller's side sees the change within one read rather than waiting ~2s.
/// A newline-separated list of every filesystem path the resident (hub) process
/// resolves. Answered by the `paths` control command so an agent can confirm which
/// apps.json this instance actually reads/writes - the MCP `moonpool_launcher_paths` tool
/// pairs this with the paths the MCP process resolves so a mismatch is obvious.
fn hub_paths_report(app: &AppHandle) -> String {
    let dir = moonpool_dir(app);
    let show = |p: Option<PathBuf>| {
        p.map(|d| d.display().to_string())
            .unwrap_or_else(|| "<unresolved>".into())
    };
    let sub = |name: &str| show(dir.clone().map(|d| d.join(name)));
    format!(
        "hub config dir: {}\n\
         hub apps.json:  {}\n\
         hub state.json: {}\n\
         hub log:        {}\n\
         hub dumps dir:  {}\n\
         hub icons dir:  {}\n\
         hub portable:   {}\n\
         hub exe:        {}\n\
         hub copy:       {}\n\
         hub channel:    {}",
        show(dir.clone()),
        sub("apps.json"),
        sub("state.json"),
        sub("moonpool.log"),
        sub("dumps"),
        sub("icons"),
        portable::is_portable(),
        std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "<unknown>".into()),
        instance::label(),
        control::default_endpoint().display(),
    )
}

fn record_ticket(
    app: &AppHandle,
    ticket: &str,
    action: &str,
    arg: Option<String>,
    status: &str,
    detail: Option<String>,
) {
    if let Some(state) = app.try_state::<HubState>() {
        let mut tickets = lock(&state.tickets);
        let now = now_millis();
        prune_tickets(&mut tickets, now);
        let rec = Ticket {
            ticket: ticket.to_string(),
            action: action.to_string(),
            arg,
            status: status.to_string(),
            detail,
            ts: now,
        };
        match tickets.iter_mut().find(|t| t.ticket == ticket) {
            Some(existing) => *existing = rec,
            None => tickets.push(rec),
        }
        // Wake a pipe caller waiting on this ticket the moment it settles. Pending
        // updates (the initial record written before the UI acts) must NOT wake it -
        // only the final ok/error report should.
        if status != "pending" {
            if let Some(tx) = lock(&state.pipe_waiters).remove(ticket) {
                let _ = tx.send(());
            }
        }
    }
    write_state(app);
}

/// Called once by App.svelte's `onMount`, marking that the real frontend has loaded and is
/// listening for `control://command`. See `HubState::frontend_ready` for why this exists.
#[tauri::command]
fn frontend_ready(state: State<HubState>) {
    state
        .frontend_ready
        .store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Called by the UI once it has acted on a ticketed control command, reporting
/// the final outcome ("ok" / "error") so it lands in state.json for the caller.
#[tauri::command]
fn report_outcome(
    ticket: String,
    action: String,
    arg: Option<String>,
    status: String,
    detail: Option<String>,
    app: AppHandle,
) {
    record_ticket(&app, &ticket, &action, arg, &status, detail);
}

// ---------------------------------------------------------------------------
// Tray
// ---------------------------------------------------------------------------

fn show_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = app.emit("hub:visibility", true);
        winstate::log(
            &win,
            format!(
                "show: size={:?} pos={:?}",
                win.inner_size().ok(),
                win.outer_position().ok()
            ),
        );
        // If the window was hidden while collapsed to the borderless minimize
        // sliver (~215x26), showing it would bring back that sliver. Re-assert the
        // last good size so Show always restores a usable window.
        if let Ok(sz) = win.inner_size() {
            // Height-only: the sliver is short (~26px). A narrow but full-height
            // window (CLI pane collapsed to the sidebar) is a valid state to show.
            // The sliver also sits off-screen, so put the saved position back and
            // only center when there is none.
            if sz.height < 300 && !winstate::restore(&win) {
                let last = app
                    .try_state::<HubState>()
                    .and_then(|s| *lock(&s.last_good_size));
                if let Some((w, h)) = last {
                    let _ = win.set_size(tauri::PhysicalSize::new(w, h));
                    winstate::log(&win, "show: no saved position, centering".into());
                    let _ = win.center();
                }
            } else if !winstate::is_on_screen(&win) {
                winstate::log(&win, "show: off screen, restoring".into());
                winstate::restore(&win);
            }
        }
        let _ = win.set_focus();
    }
}

/// Build the tray menu in the given locale. Split out from `build_tray` because
/// a language change has to rebuild the menu in place - the tray outlives every
/// window, so it cannot just re-render.
fn tray_menu(app: &AppHandle, locale: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let s = i18n::tray_strings(locale);
    let show = MenuItem::with_id(app, "show", s.show, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", s.quit, true, None::<&str>)?;
    Menu::with_items(app, &[&show, &quit])
}

/// Swap the tray menu to a new language. No-op before the tray exists.
fn retranslate_tray(app: &AppHandle, locale: &str) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), tray_menu(app, locale)) {
        let _ = tray.set_menu(Some(menu));
    }
}

const TRAY_ID: &str = "moonpool-tray";

fn build_tray(app: &AppHandle, locale: &str) -> tauri::Result<()> {
    let menu = tray_menu(app, locale)?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        // Names the copy, so an installed Moonpool and portable ones are told apart in the tray.
        .tooltip(instance::label())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// A process-startup mode selected *only* by the first argument (`argv[1]`).
///
/// These modes divert `run()` before the Tauri builder, so they must never be
/// selectable by a value that crosses a trust boundary. In particular the MCP
/// bridge forwards a caller-supplied `app_id` as a positional token
/// (`moonpool.exe launch <app_id> --ticket ..`); scanning the whole argv for
/// `--uninstall`/`--wait-pid` (as earlier revisions did) let an `app_id` of
/// `"--uninstall"` trigger a headless uninstall. Keying strictly on `argv[1]`
/// closes that: a control action always occupies `argv[1]`, so a flag appearing
/// in any later position is inert here and is dealt with by `dispatch_control`.
#[derive(Debug, PartialEq, Eq)]
enum StartupMode {
    /// Normal tray-hub boot, or a forwarded control invocation (`launch`, `stop`, ..).
    Normal,
    /// `moonpool.exe mcp` - serve the stdio MCP bridge.
    Mcp,
    /// `moonpool.exe --uninstall` - headless teardown.
    Uninstall,
    /// `moonpool.exe --wait-pid <pid>` - block until <pid> exits, then boot.
    WaitForPid(u32),
}

fn startup_mode(args: &[String]) -> StartupMode {
    match args.get(1).map(String::as_str) {
        Some("mcp") => StartupMode::Mcp,
        Some("--uninstall") => StartupMode::Uninstall,
        // A malformed/missing pid is treated as a normal boot rather than a panic
        // or a silent skip that would leave the relaunch racing the per-copy
        // lock; the caller controls this argument, so this is only defensive.
        Some("--wait-pid") => args
            .get(2)
            .and_then(|p| p.parse::<u32>().ok())
            .map(StartupMode::WaitForPid)
            .unwrap_or(StartupMode::Normal),
        _ => StartupMode::Normal,
    }
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    match startup_mode(&args) {
        // MCP server entry point (`moonpool.exe mcp`, run by an agent client over
        // stdio). Must come before the per-copy lock below, which would otherwise
        // forward this argv to the resident hub and exit, leaving the client talking
        // to a process that is gone.
        StartupMode::Mcp => {
            mcp::serve();
            return;
        }
        // Uninstall entry point (Add/Remove Programs calls `moonpool.exe --uninstall`).
        // Handled before any window/tray so it's a clean, headless teardown.
        StartupMode::Uninstall => {
            install::run_uninstall();
            return;
        }
        // A relaunch we spawned (install / portable / update) passes `--wait-pid <pid>`:
        // wait for that parent (the installer or previous instance) to fully exit BEFORE
        // we take the per-copy lock below. Otherwise we would find the lock still held
        // and forward straight back into the still-alive parent - which, for a bare
        // relaunch, just re-surfaces the parent's window (the installer) instead of
        // letting this fresh copy boot the hub.
        StartupMode::WaitForPid(pid) => wait_for_pid_exit(pid),
        StartupMode::Normal => {}
    }

    // One Moonpool per folder (see `instance`): take this copy's lock, or hand our argv to
    // the copy's running hub over its control channel and exit. Other copies (the installed
    // one, other portable folders) have their own lock and channel and are not affected.
    let relaunch = matches!(startup_mode(&args), StartupMode::WaitForPid(_));
    let patience = if relaunch {
        Duration::from_secs(5)
    } else {
        Duration::ZERO
    };
    let _instance_lock = match instance::acquire(patience) {
        Ok(instance::Acquire::Owned(lock)) => Some(lock),
        Ok(instance::Acquire::HeldElsewhere) => {
            // A bare launch of a not-yet-installed download while Moonpool runs: tell the
            // user to close it first instead of just surfacing the running hub. Installed
            // copies, Start Menu launches, relaunches and CLI verbs keep forwarding.
            if !relaunch && args.len() <= 1 && install::needs_setup() {
                install::exit_close_running_first();
            }
            // A `--wait-pid` relaunch that still finds a hub only wants it surfaced.
            let forwarded: &[String] = if relaunch {
                &[]
            } else {
                args.get(1..).unwrap_or(&[])
            };
            let ok = instance::forward(forwarded);
            std::process::exit(if ok { 0 } else { 1 });
        }
        // Could not create the lock at all (no data dir, odd filesystem): boot anyway rather
        // than refuse to start. The control channel's exclusive bind still keeps a second hub
        // of this copy from taking over the channel.
        Err(e) => {
            eprintln!("moonpool: per-copy lock unavailable ({e}); starting without it");
            None
        }
    };

    // Remove a leftover `moonpool.old` from a prior self-update.
    update::cleanup_old();

    // Keep WebView2's browser profile inside the .moonpool folder (portable: beside the
    // exe; installed: ~/.moonpool\moonpool-config\webview) so nothing lands in AppData.
    // WebView2 reads WEBVIEW2_USER_DATA_FOLDER when it creates its environment, so this
    // must be set before any window is built. Otherwise it defaults to
    // %LOCALAPPDATA%\<identifier>\EBWebView.
    if let Some(dir) = portable::webview_data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let inherited = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER");
        let _ = ORIG_WEBVIEW2_DIR.set(users_webview2_dir(inherited, &dir));
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &dir);
    }

    tauri::Builder::default()
        // Window size/position persistence is hand-rolled (see `winstate`): restored
        // in setup, saved eagerly on Resized/Moved below. We roll our own instead of
        // tauri-plugin-window-state so the state file lives in `moonpool_dir` (next to
        // apps.json) in both modes - nothing leaks outside a portable bundle, and there
        // is no stray %APPDATA%\<id> directory. Installer mode never touches it (the
        // window is the install-card size and setup/save are both skipped there).
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        // Serve the embedded/updatable help site from {MP_HOME}/help over a custom
        // `help` scheme so the docs work fully offline (Windows reaches it at
        // http://help.localhost/).
        .register_uri_scheme_protocol("help", |ctx, request| {
            help::handle_request(ctx.app_handle(), request)
        })
        .manage(HubState {
            apps: Mutex::new(HashMap::new()),
            next_generation: AtomicU64::new(1),
            stop_epoch: Mutex::new(HashMap::new()),
            stop_seq: AtomicU64::new(1),
            manifest: Mutex::new(Vec::new()),
            groups: Mutex::new(Vec::new()),
            manifest_error: Mutex::new(None),
            manifest_loaded: AtomicBool::new(false),
            settings: Mutex::new(Settings::default()),
            settings_error: Mutex::new(None),
            tickets: Mutex::new(Vec::new()),
            last_statuses: Mutex::new(Vec::new()),
            state_write: Mutex::new(()),
            session_started_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
            last_good_size: Mutex::new(None),
            pipe_waiters: Mutex::new(HashMap::new()),
            frontend_ready: std::sync::atomic::AtomicBool::new(false),
            // Populated from disk in `.setup()`, once an AppHandle exists to resolve
            // the config dir - see `load_mcp_seen`.
            mcp_seen: Mutex::new(HashSet::new()),
            poll_wake: Mutex::new(PollWake::default()),
            poll_cv: Condvar::new(),
        })
        .setup(|app| {
            let handle = app.handle().clone();
            // First-run install mode: the portable exe is running from outside the
            // install dir. Show only the install card (the frontend routes to it via
            // setup_state) - no tray, no status poller, and shrink the window to the
            // card size. The hub proper boots on the next launch from the install dir.
            if install::needs_setup() {
                if let Some(win) = handle.get_webview_window("main") {
                    let _ = win.set_decorations(false);
                    let _ = win.set_resizable(false);
                    let _ = win.set_size(tauri::LogicalSize::new(452.0, 432.0));
                    let _ = win.center();
                    let _ = win.show();
                }
                return Ok(());
            }
            // Load settings first so logging (if enabled) captures the manifest load.
            let (settings, settings_error) = match load_settings(&handle) {
                Ok(settings) => (settings, None),
                Err(error) => (Settings::default(), Some(error)),
            };
            let always_on_top = settings.always_on_top;
            let show_in_tray = settings.show_in_tray;
            let show_in_taskbar = settings.show_in_taskbar;
            let launch_at_login = settings.launch_at_login;
            let locale = settings.locale_resolved.clone();
            *lock(&handle.state::<HubState>().settings) = settings;
            *lock(&handle.state::<HubState>().settings_error) = settings_error;
            *lock(&handle.state::<HubState>().mcp_seen) = load_mcp_seen(&handle);
            log_line(&handle, "=== Moonpool starting ===");
            // Load the user-editable manifest (seeded from the example on first run).
            match load_manifest(&handle) {
                Ok(layout) => set_manifest_good(&handle.state::<HubState>(), layout),
                Err(error) => {
                    log_line(&handle, &error);
                    *lock(&handle.state::<HubState>().manifest) = Vec::new();
                    *lock(&handle.state::<HubState>().groups) = Vec::new();
                    *lock(&handle.state::<HubState>().manifest_error) = Some(error);
                }
            }
            seed_ai_readme(&handle);
            // Write the embedded example dashboards to {MP_HOME}/dashboards/examples
            // (app-owned: replaced when this build differs from the stamped one).
            dashboards::seed(&handle);
            // Write the embedded help site to {MP_HOME}/help (version-gated: rewritten
            // only when this build's help version differs from the stamped one).
            help::seed(&handle);
            build_tray(&handle, &locale)?;
            apply_tray_visible(&handle, show_in_tray);
            // Belt-and-braces: strip the native title bar on the main window even if
            // the config value didn't take (the frontend draws its own title bar).
            if let Some(win) = handle.get_webview_window("main") {
                let _ = win.set_decorations(false);
                // Taskbar / Alt+Tab name: says which copy this is when it is a portable one.
                let _ = win.set_title(instance::label());
                let _ = win.set_always_on_top(always_on_top);
                let _ = win.set_skip_taskbar(!show_in_taskbar);
                // Restore the saved geometry (no-op -> config default on a missing or
                // corrupt file). Do this before seeding last-good size below.
                winstate::restore(&win);
                winstate::install_drag_snap(&win);
                // Seed the last-good size from the initial (restored) window size so
                // a Win+D before any user resize still has something to re-assert to
                // (otherwise a fresh-launch minimize leaves the collapsed sliver).
                if let Ok(sz) = win.inner_size() {
                    if sz.width >= 300 && sz.height >= 300 {
                        if let Some(s) = handle.try_state::<HubState>() {
                            *lock(&s.last_good_size) = Some((sz.width, sz.height));
                        }
                    }
                }
            }
            // Re-register the login entry so a moved or updated exe keeps working.
            if launch_at_login {
                if let Err(e) = autostart::sync(true) {
                    log_line(&handle, &format!("launch at login: {e}"));
                }
            }
            // Started by the login entry: stay in the tray. Only when a tray icon exists,
            // or a hidden window would have no way back.
            if show_in_tray && std::env::args().any(|a| a == autostart::HIDDEN_FLAG) {
                if let Some(win) = handle.get_webview_window("main") {
                    let _ = win.hide();
                }
            }
            control::spawn(handle.clone());
            if std::env::args().any(|a| a == autostart::HIDDEN_FLAG) {
                spawn_login_launches(handle.clone());
            }
            load_history();
            spawn_health_checker(handle.clone());
            spawn_scheduler(handle.clone());
            spawn_status_poller(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Installer mode has no tray: the minimize-to-tray / hide handlers below
            // would hide the window with no way to bring it back (Win+M makes it
            // vanish). Skip all of them and let the OS handle minimize normally.
            if install::needs_setup() {
                return;
            }
            let (close_to_tray, minimize_to_tray) = window
                .app_handle()
                .try_state::<HubState>()
                .map(|s| {
                    let g = lock(&s.settings);
                    (g.close_to_tray, g.minimize_to_tray)
                })
                .unwrap_or((true, true));
            if window.label() == "main" {
                if let tauri::WindowEvent::Moved(p) = event {
                    let mini = window.is_minimized().unwrap_or(false);
                    log_line(
                        window.app_handle(),
                        &format!("win Moved: {},{} minimized={mini}", p.x, p.y),
                    );
                }
            }
            // Trace window geometry events to diagnose the borderless minimize-all
            // collapse (window restoring to a title-bar-height sliver). No-op unless
            // Debug logging is on.
            if window.label() == "main" {
                if let tauri::WindowEvent::Resized(sz) = event {
                    let mini = window.is_minimized().unwrap_or(false);
                    let scale = window.scale_factor().unwrap_or(1.0);
                    log_line(
                        window.app_handle(),
                        &format!(
                            "win Resized: {}x{} phys (scale {:.2}), minimized={}",
                            sz.width, sz.height, scale, mini
                        ),
                    );
                }
            }
            match event {
                // With "close to tray" on, closing hides to the tray instead of
                // quitting (Quit in the tray menu is the only real exit, so
                // Moonpool stays resident). With it off, the close proceeds and
                // the app exits normally.
                tauri::WindowEvent::CloseRequested { api, .. }
                    if close_to_tray && window.label() == "main" =>
                {
                    let _ = window.hide();
                    let _ = window.app_handle().emit("hub:visibility", false);
                    api.prevent_close();
                }
                // With "minimize to tray" on, minimizing hides to the tray too,
                // so Moonpool leaves the taskbar. Tauri has no Minimized event, so
                // detect it on Resized. But a RESTORE animation also fires transient
                // minimized=true frames (verified via trace) - hiding on those made
                // the window animate back full and then vanish. So debounce: wait a
                // beat and only hide if it's STILL minimized (a real minimize stays
                // that way; a restore's stray frame is immediately followed by a
                // full-size frame). Also unminimize the hidden window so the next
                // Show restores cleanly without a native minimize animation.
                tauri::WindowEvent::Resized(_)
                    if minimize_to_tray
                        && window.label() == "main"
                        && window.is_minimized().unwrap_or(false) =>
                {
                    let w = window.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        if w.is_minimized().unwrap_or(false) {
                            log_line(w.app_handle(), "win minimize to tray");
                            let _ = w.hide();
                            let _ = w.unminimize();
                            let _ = w.app_handle().emit("hub:visibility", false);
                        }
                    });
                }
                // Persist size/position eagerly: a tray Quit can kill the process
                // before any save-on-exit could fire. Skip while minimized so we
                // don't record the collapsed geometry.
                //
                // The is_minimized() guard alone isn't enough: on a Win+D restore of
                // a borderless window, Windows fires a Resized where is_minimized() is
                // already false but the size is still the ~215x26 minimized placeholder
                // (verified via trace). Saving that persisted a title-bar sliver that
                // came back on next launch. So also reject any geometry below a sane
                // floor - a real window is never this small.
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_)
                    if window.label() == "main" && !window.is_minimized().unwrap_or(false) =>
                {
                    const MIN_SAVE_W: u32 = 300;
                    const MIN_SAVE_H: u32 = 300;
                    if let Ok(sz) = window.inner_size() {
                        if sz.width < MIN_SAVE_W || sz.height < MIN_SAVE_H {
                            log_line(
                                window.app_handle(),
                                &format!(
                                    "win skip degenerate save: {}x{} phys (below floor)",
                                    sz.width, sz.height
                                ),
                            );
                            // Re-assert the last good size so the live window doesn't
                            // stay collapsed as the minimize sliver. Gate this on a
                            // degenerate HEIGHT only: the sliver is ~215x26 (short),
                            // whereas collapsing the CLI pane leaves a deliberately
                            // narrow but full-height window - that one is legitimate
                            // and must not be snapped back open.
                            if sz.height < MIN_SAVE_H {
                                let last = window
                                    .app_handle()
                                    .try_state::<HubState>()
                                    .and_then(|s| *lock(&s.last_good_size));
                                if let Some((w, h)) = last {
                                    log_line(
                                        window.app_handle(),
                                        &format!("win re-assert size {w}x{h}"),
                                    );
                                    let _ = window.set_size(tauri::PhysicalSize::new(w, h));
                                }
                            }
                        } else {
                            // Remember this as the last good size so the tray "show"
                            // path can restore it if a Win+D brings the window back
                            // collapsed.
                            if let Some(s) = window.app_handle().try_state::<HubState>() {
                                *lock(&s.last_good_size) = Some((sz.width, sz.height));
                            }
                            log_line(
                                window.app_handle(),
                                &format!(
                                    "win eager-save geometry: {}x{} phys",
                                    sz.width, sz.height
                                ),
                            );
                            if let Some(wv) = window.app_handle().get_webview_window("main") {
                                winstate::save(&wv);
                                winstate::watch(&wv, matches!(event, tauri::WindowEvent::Moved(_)));
                            }
                        }
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_apps,
            get_groups,
            manifest_status,
            reload_manifest,
            open_manifest,
            manifest_dir,
            cli_output_dir_str,
            reveal_cli_output_dir,
            save_manifest,
            app_icon,
            get_settings,
            set_debug_logging,
            log_window_change,
            set_cli_logging,
            set_close_to_tray,
            set_minimize_to_tray,
            set_check_on_startup,
            set_launch_at_login,
            get_app_history,
            set_always_on_top,
            set_show_in_tray,
            set_show_in_taskbar,
            set_show_statusbar,
            set_show_mcp_processes,
            set_log_retention_mb,
            set_terminal_scrollback,
            reveal_log,
            run_log_bytes,
            stop_mcp_shim,
            set_locale,
            set_transparency,
            set_ui_scale,
            open_log,
            launch_app,
            term_input,
            term_resize,
            stop_app,
            open_url,
            report_outcome,
            frontend_ready,
            install::setup_state,
            install::perform_install,
            install::launch_installed_and_exit,
            install::quit_app,
            portable::portable_state,
            portable::establish_portable,
            portable::establish_portable_at,
            portable::export_portable,
            portable::reveal_path,
            update::update_check,
            update::update_apply
        ])
        .build(tauri::generate_context!())
        .expect("error while building Moonpool")
        .run(|_app, event| {
            // Drop the Unix control socket file on a clean exit (no-op on Windows, where the
            // pipe vanishes with the process). A crash leaves it behind; the next hub's bind
            // detects and removes a dead one.
            if let tauri::RunEvent::Exit = event {
                control::cleanup();
            }
        });
}

#[cfg(test)]
mod url_tests {
    use super::{is_openable_url, percent_decode};

    #[test]
    fn only_web_mailto_and_file_schemes_open() {
        for ok in [
            "http://x",
            "https://x/y",
            "HTTPS://X",
            "  https://x",
            "mailto:a@b",
            "file:///c:/x/index.html",
            "FILE:///home/u/page.php",
        ] {
            assert!(is_openable_url(ok), "{ok:?} should be openable");
        }
        for bad in [
            "file:/c:/x",
            "javascript:alert(1)",
            "vbscript:msgbox",
            "data:text/html,x",
            "ftp://x",
            "",
            "c:/x",
        ] {
            assert!(!is_openable_url(bad), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn percent_decode_handles_multibyte_and_stray_percent() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("a%23b"), "a#b");
        assert_eq!(percent_decode("caf%C3%A9"), "café");
        assert_eq!(percent_decode("100%done"), "100%done");
        assert_eq!(percent_decode("trailing%2"), "trailing%2");
    }
}

#[cfg(test)]
mod config_token_tests {
    use super::{manifest_token, plan_config_write, resolve_snapshot};

    #[test]
    fn token_is_deterministic_and_change_sensitive() {
        let a = br#"[{"id":"x","name":"X","type":"cli","command":"echo hi"}]"#;
        // Same bytes -> same token (the compare-and-swap "unchanged" case).
        assert_eq!(manifest_token(a), manifest_token(a));
        // A one-byte change flips the token (so a concurrent edit is caught).
        let b = br#"[{"id":"x","name":"Y","type":"cli","command":"echo hi"}]"#;
        assert_ne!(manifest_token(a), manifest_token(b));
        // Empty is distinct from the "none" sentinel the verbs use for a missing file.
        assert_ne!(manifest_token(b""), "none");
    }

    const GOOD: &str = r#"[{"id":"x","name":"X","group":"Dev","type":"cli","command":"echo hi"}]"#;

    #[test]
    fn write_plan_commits_when_token_matches() {
        let cur = GOOD.as_bytes();
        let token = manifest_token(cur);
        let json = plan_config_write(cur, Some(&token), GOOD).expect("matching token commits");
        // Output is normalized pretty JSON that still parses back to one app.
        assert!(json.contains("\"id\": \"x\""));
    }

    #[test]
    fn write_plan_rejects_a_stale_token() {
        let err = plan_config_write(GOOD.as_bytes(), Some("deadbeefdeadbeef"), GOOD)
            .expect_err("stale token must be rejected");
        assert!(err.starts_with("stale token:"), "got: {err}");
    }

    #[test]
    fn write_plan_rejects_an_invalid_manifest_even_with_a_matching_token() {
        let cur = GOOD.as_bytes();
        let token = manifest_token(cur);
        // A `cli` app with no command fails validate_manifest.
        let bad = r#"[{"id":"x","name":"X","group":"Dev","type":"cli"}]"#;
        let err = plan_config_write(cur, Some(&token), bad)
            .expect_err("invalid manifest must be rejected");
        assert!(err.starts_with("rejected invalid manifest:"), "got: {err}");
    }

    #[test]
    fn write_plan_skips_cas_when_no_token_given() {
        // First-write / force case: no expected token -> only validation gates.
        plan_config_write(b"", None, GOOD).expect("no-token write validates and commits");
    }

    // Newest-first, as known_good_snapshots returns them.
    fn ring() -> Vec<String> {
        vec![
            "1700000003000-cccccccc.json".to_string(),
            "1700000002000-bbbbbbbb.json".to_string(),
            "1700000001000-aaaaaaaa.json".to_string(),
        ]
    }

    #[test]
    fn restore_selector_index_is_one_based_newest_first() {
        let r = ring();
        assert_eq!(resolve_snapshot(&r, "1").unwrap(), 0); // newest
        assert_eq!(resolve_snapshot(&r, "3").unwrap(), 2); // oldest
    }

    #[test]
    fn restore_selector_rejects_out_of_range_and_zero() {
        let r = ring();
        assert!(resolve_snapshot(&r, "0").is_err());
        assert!(resolve_snapshot(&r, "4").is_err());
        assert!(resolve_snapshot(&[], "1").is_err());
    }

    #[test]
    fn restore_selector_matches_an_exact_filename() {
        let r = ring();
        assert_eq!(
            resolve_snapshot(&r, "1700000002000-bbbbbbbb.json").unwrap(),
            1
        );
        assert!(resolve_snapshot(&r, "nope.json").is_err());
    }
}

#[cfg(test)]
mod startup_tests {
    use super::{
        lock, parse_manifest_text, persist_then_commit, prune_tickets, startup_mode, StartupMode,
        Ticket, MAX_TICKETS, TICKET_OBSERVE_MS, TICKET_TTL_MS,
    };

    fn argv(rest: &[&str]) -> Vec<String> {
        std::iter::once("moonpool.exe")
            .chain(rest.iter().copied())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn recognizes_startup_modes_in_argv1() {
        assert_eq!(startup_mode(&argv(&[])), StartupMode::Normal);
        assert_eq!(startup_mode(&argv(&["mcp"])), StartupMode::Mcp);
        assert_eq!(
            startup_mode(&argv(&["--uninstall"])),
            StartupMode::Uninstall
        );
        assert_eq!(
            startup_mode(&argv(&["--wait-pid", "42"])),
            StartupMode::WaitForPid(42)
        );
    }

    #[test]
    fn wait_pid_without_valid_number_is_normal_not_a_panic() {
        assert_eq!(startup_mode(&argv(&["--wait-pid"])), StartupMode::Normal);
        assert_eq!(
            startup_mode(&argv(&["--wait-pid", "nope"])),
            StartupMode::Normal
        );
    }

    // The injection regression: an `app_id` forwarded by the MCP bridge lands in
    // argv[2+], never argv[1], so it can never select a teardown/wait mode even if
    // it is literally a launcher flag. (mcp::valid_app_id rejects these too - this
    // is the second, independent layer.)
    #[test]
    fn forwarded_app_id_flag_cannot_select_a_startup_mode() {
        assert_eq!(
            startup_mode(&argv(&["launch", "--uninstall"])),
            StartupMode::Normal
        );
        assert_eq!(
            startup_mode(&argv(&["launch", "--uninstall", "--ticket", "k"])),
            StartupMode::Normal
        );
        assert_eq!(
            startup_mode(&argv(&["stop", "--wait-pid", "1"])),
            StartupMode::Normal
        );
        assert_eq!(
            startup_mode(&argv(&["restart", "mcp"])),
            StartupMode::Normal
        );
    }

    fn manifest(port: &str) -> String {
        format!(
            r#"[{{"id":"web","name":"Web","group":"Apps","type":"web","command":"run"{port}}}]"#
        )
    }

    #[test]
    fn manifest_ports_must_be_whole_and_in_range() {
        assert!(parse_manifest_text(&manifest(r#", "port": 1"#)).is_ok());
        assert!(parse_manifest_text(&manifest(r#", "port": 65535"#)).is_ok());
        for port in [
            r#", "port": 0"#,
            r#", "port": 1.5"#,
            r#", "port": 65536"#,
            r#", "port": "3000""#,
        ] {
            assert!(
                parse_manifest_text(&manifest(port)).is_err(),
                "accepted {port}"
            );
        }
    }

    #[test]
    fn manifest_rejects_duplicate_ids_and_missing_type_requirements() {
        let duplicate = r#"[
            {"id":"same","name":"One","group":"Apps","type":"web","command":"run"},
            {"id":"same","name":"Two","group":"Apps","type":"cli","command":"run"}
        ]"#;
        assert!(parse_manifest_text(duplicate).is_err());
        assert!(parse_manifest_text(
            r#"[{"id":"page","name":"Page","group":"Apps","type":"static"}]"#
        )
        .is_err());
        assert!(parse_manifest_text(
            r#"[{"id":"bad id","name":"Bad","group":"Apps","type":"cli","command":"run"}]"#
        )
        .is_err());
    }

    #[test]
    fn failed_persistence_does_not_commit_runtime_state() {
        let mut current = String::from("last-valid");
        let result = persist_then_commit(&mut current, String::from("candidate"), |_| {
            Err("injected write failure".into())
        });

        assert!(result.is_err());
        assert_eq!(current, "last-valid");
    }

    fn ticket(index: usize, status: &str, ts: u64) -> Ticket {
        Ticket {
            ticket: format!("ticket-{index}"),
            action: "launch".into(),
            arg: Some("web".into()),
            status: status.into(),
            detail: None,
            ts,
        }
    }

    #[test]
    fn ticket_cleanup_never_evicts_pending_or_fresh_outcomes() {
        // now is past the observation floor: a stale completed outcome is cap-eligible,
        // but a fresh one (ts == now) must still be retained even though we are over
        // the cap - that is the observation-floor guarantee.
        let now = TICKET_OBSERVE_MS + 10;
        let mut tickets: Vec<Ticket> = (0..60).map(|index| ticket(index, "pending", 0)).collect();
        tickets.push(ticket(60, "ok", now));
        tickets.push(ticket(61, "error", 0));

        prune_tickets(&mut tickets, now);

        // 60 pending (never evicted) + the fresh "ok"; the stale "error" is dropped by
        // the cap (len was 62 > 50, and it is the only cap-eligible record).
        assert_eq!(tickets.len(), 61);
        assert!(tickets.iter().all(|item| item.status != "error"));
        assert!(tickets.iter().any(|item| item.status == "ok"));
        assert_eq!(
            tickets
                .iter()
                .filter(|item| item.status == "pending")
                .count(),
            60
        );
    }

    #[test]
    fn recoverable_lock_returns_inner_value_after_poison() {
        use std::sync::{Arc, Mutex};
        let m = Arc::new(Mutex::new(41u32));
        let m2 = Arc::clone(&m);
        // Poison the mutex by panicking while holding the guard.
        let _ = std::thread::spawn(move || {
            let mut g = m2.lock().unwrap();
            *g = 99;
            panic!("poison it");
        })
        .join();
        assert!(m.lock().is_err(), "mutex should now be poisoned");
        // lock() recovers the inner value instead of panicking a second time.
        let mut g = lock(&m);
        assert_eq!(*g, 99);
        *g += 1;
        assert_eq!(*g, 100);
    }

    #[test]
    fn prune_keeps_fresh_completed_over_cap_then_drops_oldest_after_floor() {
        // Large base so saturating_sub never underflows and every ts is distinct.
        let base = 10 * TICKET_OBSERVE_MS;
        let mut tickets: Vec<Ticket> = (0..60u64)
            .map(|i| ticket(i as usize, "ok", base + i))
            .collect();

        // Just after creation every outcome is younger than the observation floor,
        // so the cap does not apply and all 60 survive (past MAX_TICKETS).
        let fresh = base + 59;
        prune_tickets(&mut tickets, fresh);
        assert_eq!(tickets.len(), 60);
        assert!(tickets.len() > MAX_TICKETS);

        // Past the floor every outcome is cap-eligible; the oldest (smallest ts) are
        // dropped first until the list is back at the cap.
        let aged = base + 59 + TICKET_OBSERVE_MS + 1;
        prune_tickets(&mut tickets, aged);
        assert_eq!(tickets.len(), MAX_TICKETS);
        let min_ts = tickets.iter().map(|t| t.ts).min().unwrap();
        assert_eq!(min_ts, base + 10, "the 10 oldest were dropped, newest kept");
    }

    #[test]
    fn prune_expires_completed_after_ttl_even_below_cap() {
        let now = TICKET_TTL_MS + 1;
        let mut tickets = vec![
            ticket(0, "ok", 0),      // age >= TTL -> absolute expiry, even under the cap
            ticket(1, "error", now), // fresh -> retained
        ];
        prune_tickets(&mut tickets, now);
        assert_eq!(tickets.len(), 1);
        assert_eq!(tickets[0].ticket, "ticket-1");
    }

    #[test]
    fn prune_never_evicts_pending_by_age_or_count() {
        // Far past every threshold, and well over the cap: pending is still immortal.
        let now = TICKET_TTL_MS * 2;
        let mut tickets: Vec<Ticket> = (0..120).map(|i| ticket(i, "pending", 0)).collect();
        prune_tickets(&mut tickets, now);
        assert_eq!(tickets.len(), 120);
        assert!(tickets.iter().all(|t| t.status == "pending"));
    }

    // Deferred (manual): poisoned-`apps`-lock refuses lifecycle commands (lock_apps
    // returns Err) and cold-start-corrupt preserves the file + surfaces an empty list.
    // Both need a running Tauri app/AppHandle, so they are covered by manual QA rather
    // than unit tests here.
}

#[cfg(test)]
mod kill_mode_tests {
    use super::resolve_kill_mode;

    #[test]
    fn explicit_kill_mode_always_wins_over_the_type_default() {
        assert_eq!(resolve_kill_mode(Some("none"), "web"), "none");
        assert_eq!(resolve_kill_mode(Some("command"), "desktop"), "command");
        assert_eq!(resolve_kill_mode(Some("port"), "cli"), "port");
    }

    #[test]
    fn unset_kill_mode_falls_back_to_the_old_per_type_default() {
        // These defaults are load-bearing: they're what makes existing apps.json
        // entries (written before killMode existed) behave exactly as before.
        assert_eq!(resolve_kill_mode(None, "desktop"), "processName");
        assert_eq!(resolve_kill_mode(None, "web"), "port");
        assert_eq!(resolve_kill_mode(None, "static"), "none");
        assert_eq!(resolve_kill_mode(None, "cli"), "none");
    }
}

#[cfg(test)]
mod example_manifest_tests {
    use super::{parse_manifest_text, EXAMPLE_MANIFEST_LINUX, EXAMPLE_MANIFEST_WINDOWS};

    #[test]
    fn seeded_manifests_parse_with_unique_ids_and_no_machine_paths() {
        for (name, src) in [
            ("windows", EXAMPLE_MANIFEST_WINDOWS),
            ("linux", EXAMPLE_MANIFEST_LINUX),
        ] {
            // Seeded files must be in the current layout and pass full validation.
            assert!(!super::manifest::is_legacy(src), "{name}: not nested");
            let entries = parse_manifest_text(src).expect(name).apps;
            let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
            let mut sorted = ids.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), ids.len(), "{name}: duplicate ids");
            assert!(
                !src.contains("C:\\\\projects") && !src.contains("C:/projects"),
                "{name}: placeholder path"
            );
        }
    }
}

#[cfg(test)]
mod cli_log_tests {
    use super::{prune_old_logs, retention_bytes_for, safe_id, strip_ansi};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn safe_id_keeps_alnum_dash_underscore_and_replaces_the_rest() {
        assert_eq!(safe_id("forumsapp"), "forumsapp");
        assert_eq!(safe_id("my-app_1"), "my-app_1");
        assert_eq!(safe_id("weird/id:with spaces"), "weird_id_with_spaces");
        assert_eq!(safe_id(""), "");
    }

    #[test]
    fn strip_ansi_drops_csi_and_osc_sequences_and_bare_cr() {
        // CSI color codes around plain text.
        assert_eq!(strip_ansi(b"\x1b[31mred\x1b[0m"), "red");
        // OSC (e.g. a terminal title) terminated by BEL.
        assert_eq!(strip_ansi(b"\x1b]0;title\x07after"), "after");
        // OSC terminated by ST (ESC \) instead of BEL.
        assert_eq!(strip_ansi(b"\x1b]0;title\x1b\\after"), "after");
        // Bare CR (progress-bar redraw) is dropped, paired LF is kept.
        assert_eq!(strip_ansi(b"a\r\nb"), "a\nb");
        // Plain text with no escapes at all passes through unchanged.
        assert_eq!(strip_ansi(b"plain text"), "plain text");
    }

    fn unique_dir(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("moonpool-test-{name}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_log(dir: &std::path::Path, name: &str, bytes: usize) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, vec![b'x'; bytes]).unwrap();
        path
    }

    #[test]
    fn prune_old_logs_deletes_oldest_first_until_under_the_cap() {
        let dir = unique_dir("prune-basic");
        // Timestamps embedded in the name make plain string sort chronological.
        let oldest = write_log(&dir, "100.log", 10);
        let middle = write_log(&dir, "200.log", 10);
        let keep = write_log(&dir, "300.log", 10);

        // total=30; deleting only the oldest (10) brings it to 20, under this cap.
        prune_old_logs(&dir, &keep, 25);

        assert!(!oldest.exists(), "oldest file should be pruned first");
        assert!(
            middle.exists(),
            "pruning stops once total size is back under the cap"
        );
        assert!(
            keep.exists(),
            "the active session file must never be pruned"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_old_logs_never_removes_the_active_file_even_if_it_is_largest() {
        let dir = unique_dir("prune-keep-active");
        let keep = write_log(&dir, "999.log", 1000);

        prune_old_logs(&dir, &keep, 1);

        assert!(
            keep.exists(),
            "active file survives even far over the cap alone"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_old_logs_only_touches_its_own_folder_and_log_files() {
        let root = unique_dir("prune-scoped");
        let mine = root.join("web");
        // `web-api` and `web-1` are the slugs a name-prefix match used to confuse with `web`.
        let longer = root.join("web-api");
        let numeric = root.join("web-1");
        for d in [&mine, &longer, &numeric] {
            std::fs::create_dir_all(d).unwrap();
        }
        let other_log = write_log(&longer, "100.log", 10);
        let other_num = write_log(&numeric, "100.log", 10);
        let non_log = write_log(&mine, "100.txt", 10);
        let keep = write_log(&mine, "200.log", 10);

        prune_old_logs(&mine, &keep, 0);

        assert!(
            other_log.exists(),
            "another app's folder must not be touched"
        );
        assert!(
            other_num.exists(),
            "another app's folder must not be touched"
        );
        assert!(non_log.exists(), "non-.log files must not be touched");
        assert!(keep.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prune_old_logs_is_a_noop_under_the_cap() {
        let dir = unique_dir("prune-under-cap");
        let a = write_log(&dir, "100.log", 10);
        let keep = write_log(&dir, "200.log", 10);

        prune_old_logs(&dir, &keep, 1_000_000);

        assert!(
            a.exists(),
            "nothing should be deleted while under the retention cap"
        );
        assert!(keep.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn retention_bytes_for_cli_logging_off_is_always_zero_regardless_of_the_mb_cap() {
        assert_eq!(retention_bytes_for(false, 10), 0);
        assert_eq!(retention_bytes_for(false, 0), 0);
        assert_eq!(retention_bytes_for(false, u64::MAX), 0);
    }

    #[test]
    fn retention_bytes_for_cli_logging_on_converts_mb_to_bytes() {
        assert_eq!(retention_bytes_for(true, 10), 10 * 1024 * 1024);
        assert_eq!(retention_bytes_for(true, 0), 0);
    }

    #[test]
    fn cli_logging_off_prunes_all_previous_sessions_but_keeps_the_active_one() {
        // End-to-end through the same two functions open_run_log composes:
        // retention_bytes_for feeding prune_old_logs. Confirms disabling
        // "keep previous logs" wipes history immediately, not just caps it.
        let dir = unique_dir("prune-cli-logging-off");
        let old1 = write_log(&dir, "100.log", 10);
        let old2 = write_log(&dir, "200.log", 10);
        let active = write_log(&dir, "300.log", 10);

        prune_old_logs(&dir, &active, retention_bytes_for(false, 10));

        assert!(
            !old1.exists(),
            "previous sessions are discarded when cli_logging is off"
        );
        assert!(
            !old2.exists(),
            "previous sessions are discarded when cli_logging is off"
        );
        assert!(
            active.exists(),
            "the running session's own log is never touched by this setting"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cli_logging_on_keeps_previous_sessions_under_the_mb_cap() {
        let dir = unique_dir("prune-cli-logging-on");
        let old = write_log(&dir, "100.log", 10);
        let active = write_log(&dir, "200.log", 10);

        // Cap of 10MB comfortably covers both 10-byte files - nothing pruned.
        prune_old_logs(&dir, &active, retention_bytes_for(true, 10));

        assert!(
            old.exists(),
            "previous sessions are kept under the retention cap when cli_logging is on"
        );
        assert!(active.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod mcp_process_name_tests {
    use super::*;

    #[test]
    fn star_at_start_middle_and_end() {
        assert!(mcp_pattern_matches("*-mcp.exe", "destiny-mcp.exe"));
        assert!(mcp_pattern_matches("destiny-*-mcp", "destiny-x-mcp.exe"));
        assert!(mcp_pattern_matches(
            "destiny-mcp-*",
            "destiny-mcp-2706210170.exe"
        ));
        assert!(mcp_pattern_matches("destiny-mcp-*", "destiny-mcp-.exe"));
        assert!(mcp_pattern_matches("*", "anything.exe"));
        assert!(!mcp_pattern_matches("destiny-mcp-*", "other-mcp-1.exe"));
        assert!(!mcp_pattern_matches("*-mcp", "mcp-tool.exe"));
    }

    #[test]
    fn question_mark_is_exactly_one_char() {
        assert!(mcp_pattern_matches("mog?", "mog1.exe"));
        assert!(!mcp_pattern_matches("mog?", "mog.exe"));
        assert!(!mcp_pattern_matches("mog?", "mog12.exe"));
    }

    #[test]
    fn matching_is_case_insensitive_and_anchored() {
        assert!(mcp_pattern_matches("MOG", "mog.exe"));
        assert!(mcp_pattern_matches("mog", "MOG.EXE"));
        assert!(!mcp_pattern_matches("mog", "mogul.exe"));
        assert!(!mcp_pattern_matches("og", "mog.exe"));
    }

    #[test]
    fn pattern_without_exe_also_matches_with_exe() {
        assert!(mcp_pattern_matches("mog", "mog"));
        assert!(mcp_pattern_matches("mog", "mog.exe"));
        assert!(mcp_pattern_matches("mog.exe", "mog.exe"));
        assert!(!mcp_pattern_matches("mog.exe", "mog"));
    }

    #[test]
    fn empty_pattern_is_unset() {
        assert!(!mcp_pattern_matches("", "mog.exe"));
        assert!(!mcp_pattern_matches("", ""));
    }

    #[test]
    fn server_with_other_name_needs_no_mcp_arg() {
        let pat = Some("destiny-mcp-*");
        assert!(is_mcp_server_of(
            "destiny-mcp-27.exe",
            None,
            Some("destiny"),
            pat
        ));
        assert!(!is_mcp_server_of("destiny.exe", None, Some("destiny"), pat));
        assert!(is_mcp_server_of(
            "mog.exe",
            Some("x"),
            Some("destiny"),
            Some("mog")
        ));
    }

    #[test]
    fn pattern_overlapping_process_name_still_requires_mcp_arg() {
        let pat = Some("destiny*");
        assert!(!is_mcp_server_of("destiny.exe", None, Some("destiny"), pat));
        assert!(is_mcp_server_of(
            "destiny.exe",
            Some("MCP"),
            Some("destiny"),
            pat
        ));
        assert!(!is_mcp_server_of(
            "destiny-mcp-2.exe",
            None,
            Some("destiny"),
            pat
        ));
        assert!(is_mcp_server_of(
            "destiny-mcp-2.exe",
            Some("mcp"),
            Some("destiny"),
            pat
        ));
    }

    #[test]
    fn unset_pattern_keeps_the_original_rule() {
        assert!(is_mcp_server_of("app.exe", Some("mcp"), Some("app"), None));
        assert!(!is_mcp_server_of("app.exe", Some("run"), Some("app"), None));
        assert!(!is_mcp_server_of("app.exe", None, Some("app"), None));
        assert!(!is_mcp_server_of(
            "other.exe",
            Some("mcp"),
            Some("app"),
            None
        ));
    }
}

#[cfg(test)]
mod restart_tests {
    use super::restart_wanted;

    #[test]
    fn restart_policy() {
        assert!(!restart_wanted(None, false));
        assert!(!restart_wanted(Some("never"), false));
        assert!(restart_wanted(Some("on-failure"), false));
        assert!(!restart_wanted(Some("on-failure"), true));
        assert!(restart_wanted(Some("always"), true));
    }
}

#[cfg(test)]
mod schedule_tests {
    use super::parse_run_times;

    #[test]
    fn parses_times_and_skips_bad_ones() {
        assert_eq!(parse_run_times("08:30, 17:00"), vec![510, 1020]);
        assert_eq!(parse_run_times("25:00, 9:5, nope, 00:00"), vec![545, 0]);
        assert!(parse_run_times("").is_empty());
    }
}

#[cfg(test)]
mod missed_run_tests {
    use super::missed_run_at;
    use chrono::NaiveDate;

    fn at(d: u32, h: u32, m: u32) -> chrono::NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, d)
            .unwrap()
            .and_hms_opt(h, m, 0)
            .unwrap()
    }

    #[test]
    fn a_time_inside_the_gap_is_missed() {
        let times = [8 * 60 + 30];
        assert!(missed_run_at(&times, at(6, 9, 0), at(5, 22, 0)));
        assert!(missed_run_at(&times, at(6, 9, 0), at(6, 7, 0)));
    }

    #[test]
    fn a_time_outside_the_gap_is_not() {
        let times = [8 * 60 + 30];
        assert!(!missed_run_at(&times, at(6, 8, 0), at(6, 7, 0)));
        assert!(!missed_run_at(&times, at(6, 12, 0), at(6, 9, 0)));
        assert!(!missed_run_at(&[], at(6, 12, 0), at(5, 0, 0)));
    }
}

#[cfg(test)]
mod webview2_dir_tests {
    use super::users_webview2_dir;
    use std::path::Path;

    #[test]
    fn drops_only_moonpools_own_profile() {
        let own = Path::new("mp-webview");
        assert_eq!(users_webview2_dir(Some("mp-webview".into()), own), None);
        assert_eq!(
            users_webview2_dir(Some("mine".into()), own),
            Some("mine".into())
        );
        assert_eq!(users_webview2_dir(None, own), None);
    }
}
