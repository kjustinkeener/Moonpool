import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppEntry, AppStatus, SysStats } from "./types";
import { activeLocale } from "./i18n.svelte";

export const getApps = () => invoke<AppEntry[]>("get_apps");

export const reloadManifest = () => invoke<AppEntry[]>("reload_manifest");

/** apps.json load state: `error` is set while the file fails to parse/validate (the list
 *  shown is then the last good one, or empty when `loaded` is false: broken at launch). */
export type ManifestStatus = { error: string | null; loaded: boolean };
export const manifestStatus = () => invoke<ManifestStatus>("manifest_status");

export const openManifest = () => invoke<void>("open_manifest");

export const manifestDir = () => invoke<string>("manifest_dir");

export const cliOutputDir = () => invoke<string>("cli_output_dir_str");
export const revealCliOutputDir = () => invoke<void>("reveal_cli_output_dir");

/** Every group name in display order, including groups that hold no apps. */
export const getGroups = () => invoke<string[]>("get_groups");

export const saveManifest = (entries: AppEntry[], groups: string[]) =>
  invoke<void>("save_manifest", { entries, groups });

export const appIcon = (id: string, refresh = false) =>
  invoke<string | null>("app_icon", { id, refresh });

export interface Settings {
  debugLogging: boolean;
  closeToTray: boolean;
  minimizeToTray: boolean;
  checkOnStartup: boolean;
  launchAtLogin: boolean;
  transparency: number;
  alwaysOnTop: boolean;
  showInTray: boolean;
  showInTaskbar: boolean;
  showStatusbar: boolean;
  showMcpProcesses: boolean;
  /** Ctrl+wheel zoom factor, 0.5 to 3.0. No settings control; view state. */
  uiScale: number;
  /** UI language: "auto" or a tag from LOCALES in i18n.svelte.ts. */
  locale: string;
  /** Cap, MB, on the combined size of an app's PAST sessions' CLI logs (see cli-output/<app>/). */
  logRetentionMb: number;
  /** Scrollback lines per terminal tab ; applies to tabs opened afterwards. */
  terminalScrollback: number;
  /** Whether past sessions' CLI logs are kept. This session's log is always written. */
  cliLogging: boolean;
}
export const getSettings = () => invoke<Settings>("get_settings");
export const setDebugLogging = (enabled: boolean) =>
  invoke<void>("set_debug_logging", { enabled });
export const setCloseToTray = (enabled: boolean) =>
  invoke<void>("set_close_to_tray", { enabled });
export const setMinimizeToTray = (enabled: boolean) =>
  invoke<void>("set_minimize_to_tray", { enabled });
export const setCheckOnStartup = (enabled: boolean) =>
  invoke<void>("set_check_on_startup", { enabled });
export interface HistoryEvent {
  at: number;
  kind: string;
  detail: string;
}
export const getAppHistory = (id: string) =>
  invoke<HistoryEvent[]>("get_app_history", { id });

export const setLaunchAtLogin = (enabled: boolean) =>
  invoke<void>("set_launch_at_login", { enabled });
export const setTransparency = (value: number) =>
  invoke<void>("set_transparency", { value });
export const logWindowChange = (reason: string) =>
  void invoke("log_window_change", { reason }).catch(() => {});
export const setUiScale = (scale: number) =>
  invoke<void>("set_ui_scale", { scale });
export const setAlwaysOnTop = (enabled: boolean) =>
  invoke<void>("set_always_on_top", { enabled });
export const setShowInTray = (enabled: boolean) =>
  invoke<void>("set_show_in_tray", { enabled });
export const setShowInTaskbar = (enabled: boolean) =>
  invoke<void>("set_show_in_taskbar", { enabled });
export const setShowStatusbar = (enabled: boolean) =>
  invoke<void>("set_show_statusbar", { enabled });
export const setShowMcpProcesses = (enabled: boolean) =>
  invoke<void>("set_show_mcp_processes", { enabled });
export const setTerminalScrollback = (value: number) =>
  invoke<void>("set_terminal_scrollback", { value });
export const setLogRetentionMb = (value: number) =>
  invoke<void>("set_log_retention_mb", { value });
export const setCliLogging = (enabled: boolean) =>
  invoke<void>("set_cli_logging", { enabled });

// This app's persistent CLI log for the current hub session, base64-encoded raw
// PTY bytes (ANSI included) - "" if it hasn't produced output yet this session.
export const runLogBytes = (id: string) => invoke<string>("run_log_bytes", { id });

export const onSysStats = (cb: (s: SysStats) => void): Promise<UnlistenFn> =>
  listen<SysStats>("sysstats", (e) => cb(e.payload));

// Kill an app's attached MCP shim process(es) without touching the app itself.
export const stopMcpShim = (id: string) => invoke<void>("stop_mcp_shim", { id });

// Detached windows are created with the hub's current always-on-top state so
// they open in the same z-band (the Rust setter keeps them in sync afterwards).
const alwaysOnTopNow = () =>
  getSettings()
    .then((s) => !!s.alwaysOnTop)
    .catch(() => false);
export const openLog = () => invoke<void>("open_log");
export const revealLog = () => invoke<void>("reveal_log");

// Open (or focus, if already open) the detached Settings window. It's a real OS
// window loading the app at #settings, so it floats free of the main window and
// drags via its own title bar.
//
// The size carries deliberate vertical slack. Every label here is translated,
// and the longer languages wrap lines that sit on one line in English, so the
// same controls are taller in German or Polish than the layout we look at. The
// page scrolls if it still overruns, but the slack is what keeps that from
// being the normal experience in half the languages we ship.
export async function openSettingsWindow(): Promise<void> {
  const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  const existing = await WebviewWindow.getByLabel("settings");
  if (existing) {
    await existing.show().catch(() => {});
    await existing.setFocus().catch(() => {});
    return;
  }
  const w = new WebviewWindow("settings", {
    url: "index.html#settings",
    title: "Moonpool Settings",
    width: 860,
    height: 620,
    minWidth: 760,
    minHeight: 420,
    resizable: true,
    center: true,
    // Frameless, like the other detached windows: SettingsControls draws its
    // own title bar (brand + X) so Escape/the X button both route through the
    // same close handler regardless of platform chrome.
    decorations: false,
    transparent: true,
    alwaysOnTop: await alwaysOnTopNow(),
  });
  w.once("tauri://error", (e) => console.error("settings window", e));
}

// Open (or focus) the detached About window. Frameless (no native title bar) so
// the whole surface drags via data-tauri-drag-region; loads the app at #about.
export async function openAboutWindow(): Promise<void> {
  const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  const existing = await WebviewWindow.getByLabel("about");
  if (existing) {
    await existing.show().catch(() => {});
    await existing.setFocus().catch(() => {});
    return;
  }
  const w = new WebviewWindow("about", {
    url: "index.html#about",
    title: "About Moonpool",
    width: 380,
    height: 444,
    resizable: false,
    center: true,
    decorations: false,
    transparent: true,
    alwaysOnTop: await alwaysOnTopNow(),
  });
  w.once("tauri://error", (e) => console.error("about window", e));
}

// Open (or focus) the detached theme browser (loads the app at #themes). Opened
// from the Settings theme button; frameless like Settings, resizable because
// the number of cards per row follows the width. `group` scrolls the browser to
// that palette group (a new window reads it from the URL, an open one from an event).
export async function openThemesWindow(group?: string): Promise<void> {
  const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  const existing = await WebviewWindow.getByLabel("themes");
  if (existing) {
    await existing.show().catch(() => {});
    await existing.setFocus().catch(() => {});
    if (group) await existing.emit("themes:goto", group).catch(() => {});
    return;
  }
  const w = new WebviewWindow("themes", {
    url: group ? `index.html#themes:${encodeURIComponent(group)}` : "index.html#themes",
    title: "Moonpool Themes",
    width: 760,
    height: 640,
    minWidth: 420,
    minHeight: 360,
    resizable: true,
    center: true,
    decorations: false,
    transparent: true,
    alwaysOnTop: await alwaysOnTopNow(),
  });
  w.once("tauri://error", (e) => console.error("themes window", e));
}

// Open the detached app-editor window (loads the app at #editor, or
// #editor:<id> to edit an existing app). A real OS window so the form has room
// regardless of how narrow the hub is. Any open editor is replaced, so the
// window always reflects the app just clicked.
export async function openEditorWindow(id?: string): Promise<void> {
  const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  const existing = await WebviewWindow.getByLabel("editor");
  if (existing) {
    await existing.close().catch(() => {});
    // Give the label a moment to free up before recreating it.
    await new Promise((r) => setTimeout(r, 60));
  }
  const hash = id ? `#editor:${encodeURIComponent(id)}` : "#editor";
  const w = new WebviewWindow("editor", {
    url: `index.html${hash}`,
    title: id ? "Edit app" : "Add app",
    width: 820,
    height: 600,
    minWidth: 640,
    minHeight: 460,
    resizable: true,
    center: true,
    transparent: true,
    alwaysOnTop: await alwaysOnTopNow(),
  });
  w.once("tauri://error", (e) => console.error("editor window", e));
}

// Open (or focus) the installer as a detached, frameless card window (loads the
// app at #installer). Available in both modes: from a portable Moonpool it can
// install onto this PC; from an installed one that action is disabled but the
// "Install portable" option stays enabled. Matches the first-run card size.
export async function openInstallerWindow(): Promise<void> {
  const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  const existing = await WebviewWindow.getByLabel("installer");
  if (existing) {
    await existing.show().catch(() => {});
    await existing.setFocus().catch(() => {});
    return;
  }
  const w = new WebviewWindow("installer", {
    url: "index.html#installer",
    title: "Install Moonpool",
    width: 452,
    height: 432,
    resizable: false,
    center: true,
    decorations: false,
    transparent: true,
    alwaysOnTop: await alwaysOnTopNow(),
  });
  w.once("tauri://error", (e) => console.error("installer window", e));
}

// --- Custom installer + updater -------------------------------------------

export interface SetupState {
  needsSetup: boolean;
  installed: boolean;
  existing: boolean;
  version: string;
  buildDate: string;
  installDir: string;
  // The installed version when it is newer than this (not installed) exe; null otherwise.
  newerInstalled: string | null;
  installedExe: string;
}
// Rust serializes with snake_case field names; normalize to camelCase here.
export async function setupState(): Promise<SetupState> {
  const s = await invoke<any>("setup_state");
  return {
    needsSetup: s.needs_setup,
    installed: s.installed,
    existing: s.existing,
    version: s.version,
    buildDate: s.build_date,
    installDir: s.install_dir,
    newerInstalled: s.newer_installed ?? null,
    installedExe: s.installed_exe,
  };
}
export const performInstall = (desktopShortcut: boolean) =>
  invoke<string>("perform_install", { desktopShortcut });
export const launchInstalledAndExit = (exe: string) =>
  invoke<void>("launch_installed_and_exit", { exe });
// Quit the app (installer close button - the window is frameless).
export const quitApp = () => invoke<void>("quit_app");
// Portable install: drop the flag file beside the exe and relaunch in portable mode.
export const establishPortable = () => invoke<void>("establish_portable");
// Portable install into a chosen folder (empty = the exe's own folder, in place).
export const establishPortableAt = (targetDir: string) =>
  invoke<void>("establish_portable_at", { targetDir });
export interface PortableState {
  portable: boolean;
  mpHome: string;
  mpData: string;
}
export async function portableState(): Promise<PortableState> {
  const s = await invoke<any>("portable_state");
  return { portable: s.portable, mpHome: s.mp_home, mpData: s.mp_data };
}

/**
 * Whether a path won't travel with a portable bundle (absolute drive path, UNC,
 * POSIX-absolute, or containing a %ENV% var). {MP_HOME}/{MP_DATA} tokens and ./
 * relative paths are portable. Mirrors the backend `is_non_portable_path`; kept in
 * TS so the editor can flag paths live without a round-trip.
 */
export function isNonPortablePath(raw: string | undefined | null): boolean {
  let s = (raw ?? "").trim();
  if (!s) return false;
  // http(s) URLs travel fine (localhost is machine-neutral, remote is remote).
  if (/^https?:\/\//i.test(s)) return false;
  // A file:// URL: judge its path portion.
  const file = s.match(/^file:\/\/\/?(.*)$/i);
  if (file) {
    try {
      s = decodeURIComponent(file[1]);
    } catch {
      s = file[1];
    }
  }
  if (s.includes("%")) return true;
  if (
    s.startsWith("{MP_HOME}") ||
    s.startsWith("{MP_DATA}") ||
    s.startsWith("./") ||
    s.startsWith(".\\")
  )
    return false;
  const unc = s.startsWith("\\\\") || s.startsWith("//");
  const drive = s.length >= 2 && s[1] === ":";
  const posixAbs = s.startsWith("/");
  return unc || drive || posixAbs;
}

export interface UpdateInfo {
  version: string;
  notes: string;
  url: string;
  signature: string;
}
export interface CheckResult {
  current: string;
  available: UpdateInfo | null;
  // Whether this copy can apply an update (installed or portable; not a dev build or a
  // download that has not been installed yet).
  canApply: boolean;
}
export async function updateCheck(): Promise<CheckResult> {
  const r = await invoke<any>("update_check");
  return { current: r.current, available: r.available, canApply: r.can_apply };
}
export const updateApply = (info: UpdateInfo) =>
  invoke<void>("update_apply", { info });
/**
 * URL of the bundled help site for the app's current language. English is the site root; every
 * other locale lives in the directory named by its lowercased id ("pt-BR" -> "pt-br"), the same
 * rule as help/locales.mjs. Pages missing from a translation fall back to English inside the
 * site, so any locale is safe to open. Use this for every help:// deep link.
 */
export function helpUrl(path = ""): string {
  const loc = activeLocale();
  const dir = loc === "en" ? "" : loc.toLowerCase() + "/";
  return "help://localhost/" + dir + path.replace(/^\/+/, "");
}

/** Open (or focus) the offline help window. */
// Open (or focus) the offline help window. It loads the embedded docs directly
// (not wrapped in our own index.html shell - an iframe/custom-chrome wrapper
// hit a CSP snag framing the `help://` scheme). Instead, the SAME custom
// titlebar treatment as Settings/main (icon+wordmark, minimize/maximize/close)
// is injected server-side into the served HTML itself (see `inject_titlebar` in
// `help.rs`), wired up via `withGlobalTauri` (tauri.conf.json) since this page
// never loads our app bundle or `@tauri-apps/api`. Built here (not in Rust)
// like the other detached windows above: a
// WebviewWindow created from a `#[tauri::command]` runs the builder on
// Tauri's async command thread rather than the main/event-loop thread, and on
// Windows a fresh close-then-reopen cycle could then race the previous
// window's WebView2 teardown, leaving a native window that never actually
// created a webview - blank, and unresponsive to its own close button since
// nothing pumps its message loop. The JS `WebviewWindow` constructor goes
// through Tauri's IPC, which marshals creation onto the main thread correctly.
export async function openHelpWindow(): Promise<void> {
  const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  const existing = await WebviewWindow.getByLabel("help");
  if (existing) {
    await existing.show().catch(() => {});
    await existing.setFocus().catch(() => {});
    return;
  }
  const w = new WebviewWindow("help", {
    url: helpUrl(),
    title: "Moonpool Help",
    width: 1000,
    height: 720,
    resizable: true,
    decorations: false,
    transparent: false,
    alwaysOnTop: await alwaysOnTopNow(),
  });
  w.once("tauri://error", (e) => console.error("help window", e));
}

export const launchApp = (id: string, cols: number, rows: number) =>
  invoke<void>("launch_app", { id, cols, rows });

export const stopApp = (id: string) => invoke<void>("stop_app", { id });

export const termInput = (id: string, data: string) =>
  invoke<void>("term_input", { id, data });

export const termResize = (id: string, cols: number, rows: number) =>
  invoke<void>("term_resize", { id, cols, rows });

export const openUrl = (url: string) => invoke<void>("open_url", { url });

export const onStatus = (cb: (s: AppStatus[]) => void): Promise<UnlistenFn> =>
  listen<AppStatus[]>("status://update", (e) => cb(e.payload));

export interface TermOutput {
  id: string;
  data: string; // base64-encoded PTY bytes
  end?: number; // offset in the session log just past this chunk, when it was logged
}

export const onTermOutput = (
  cb: (o: TermOutput) => void,
): Promise<UnlistenFn> =>
  listen<TermOutput>("term://output", (e) => cb(e.payload));

export const onTermExit = (cb: (id: string) => void): Promise<UnlistenFn> =>
  listen<string>("term://exit", (e) => cb(e.payload));

// External control channel: commands forwarded from a second `moonpool.exe` run of this copy,
// or sent over the control pipe/socket, that the UI executes as if the user had clicked.
export interface ControlCommand {
  action: "launch" | "stop" | "restart" | "reload" | "refresh-icons" | "help" | "open-window";
  arg: string | null;
  /** Caller-supplied correlation key; when set, the outcome is reported back. */
  ticket: string | null;
}

// Tells the Rust side the real UI has mounted and is listening for
// control://command, so a pipe-originated UI-owned action can fail fast
// instead of hanging until its timeout when the frontend never loaded.
export const frontendReady = (): Promise<void> => invoke("frontend_ready");

export const onControl = (
  cb: (c: ControlCommand) => void,
): Promise<UnlistenFn> =>
  listen<ControlCommand>("control://command", (e) => cb(e.payload));

// Report a ticketed command's final outcome so it lands in state.json for the
// caller to read back. Fire-and-forget; failures here are non-fatal.
export const reportOutcome = (
  ticket: string,
  action: string,
  arg: string | null,
  status: "ok" | "error",
  detail: string | null,
): Promise<void> =>
  invoke("report_outcome", { ticket, action, arg, status, detail });
