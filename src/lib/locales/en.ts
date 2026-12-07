// English - the source catalog. Every other locale is typed against this one
// and falls back to it key by key, so this file is also the schema.
//
// WHAT IS DELIBERATELY NOT IN HERE
//
// Localizing the wrong string is worse than leaving it English, because it
// silently breaks something. The judgement calls, all of them made once here:
//
//  - **apps.json field labels** ("name", "group", "cwd", "command", "port",
//    "processName", "mcpProcessName", "killMode", "stopCommand", "url", "env", "note"). They are the literal JSON keys the
//    user types into the file the editor is a front end for. A translated label
//    beside an untranslatable key is a worse experience, not a better one. The
//    *hints* next to them are translated; the identifiers are not.
//  - **The type values** "web" / "desktop" / "static" / "cli", same reason: they
//    are config values, not words.
//  - **Default group names** ("Web apps", "Docs", ...). They are seeded *data* -
//    they get written into apps.json and become the user's own group names. If
//    they were localized, switching language later would leave headings in the
//    old language with no way to tell they came from us.
//  - **The AI setup prompt** in App.svelte. It is addressed to an agent, not a
//    person, and it cites English filenames and an English guide.
//  - **Control-channel replies** written to state.json ("opened", "stopped",
//    "unknown command: ..."). That is a machine-readable protocol for scripts.
//    Localizing an API breaks every caller.
//  - **Named theme palettes** (Nord, Dracula, Gruvbox, ...). Proper nouns. Only
//    the three generic ones - auto, dark, light - are translated.
//  - **Technical placeholder examples** ("npm run dev", "5173", "PORT=3000",
//    "http://localhost:3000"). Prose placeholders like "path to the app folder"
//    ARE translated; sample commands are not.
//  - **Filenames, URLs, the brand, the author, "MIT License".**
//
// `{MP_HOME}` inside editor.portableWarn / editor.cwdHint / editor.urlHint is
// LITERAL TEXT the user types, not a slot. It survives translation because
// interpolation leaves unknown placeholders untouched - but a translator must
// copy it through verbatim.

export const en = {
  // -- shared ---------------------------------------------------------------
  "common.close": "Close",
  "common.cancel": "Cancel",
  "common.save": "Save",
  "common.delete": "Delete",
  "common.edit": "Edit",
  "common.rename": "Rename",
  "common.reload": "Reload",
  "common.settings": "Settings",
  "common.about": "About",
  "common.help": "Help",
  "common.tryAgain": "Try again",
  "common.dismiss": "Dismiss",
  "common.copied": "Copied!",
  "common.autoSystem": "Auto (system)",

  // -- title bar ------------------------------------------------------------
  "titlebar.minimize": "Minimize",
  "titlebar.maximize": "Maximize",
  "titlebar.restore": "Restore",

  // -- sidebar --------------------------------------------------------------
  "sidebar.menu": "Menu",
  "sidebar.addApp": "Add app",
  "sidebar.editJson": "Edit apps.json",
  "sidebar.installMoonpool": "Install Moonpool…",
  "star.label": "Star on GitHub",
  "star.message": "Do you like Moonpool?\nPlease star it on GitHub!",
  "star.action": "Star on GitHub",
  "star.later": "Remind me later",
  "star.gave": "I gave it a star",
  "star.thanks": "Thanks for your support!\nStar Supporter themes have been unlocked!",
  "star.browse": "Browse Themes",
  "star.never": "Never show this again",
  "sidebar.filterPlaceholder": "Filter apps...",
  "sidebar.filterLabel": "Filter apps",
  "sidebar.showCli": "Show CLI pane",
  "sidebar.dragGroup": "Drag to reorder groups (Alt+Up or Alt+Down on the keyboard)",
  "sidebar.newGroup": "New group",
  "sidebar.newGroupName": "Group name",
  "sidebar.emptyGroup": "No apps in this group",
  "sidebar.deleteGroup": "Delete group",
  "sidebar.statusRunning": "running",
  "sidebar.statusStarting": "starting...",
  "sidebar.statusStopped": "stopped",
  "sidebar.working": "Working...",
  "sidebar.restart": "Restart",
  "sidebar.stop": "Stop",
  "sidebar.launch": "Launch",
  "sidebar.setIcon": "Set icon...",
  // {names} is already a formatted list ("A and B") - see Intl.ListFormat use.
  "sidebar.portConflict": "{names} are both on port {port}",
  "sidebar.portConflictBadge": "port {port}: {names}",
  "sidebar.noMatch": "No apps match “{filter}”.",
  // Banner over the app list while apps.json fails to load (see Sidebar.svelte).
  "sidebar.manifestErrorStale": "apps.json has an error, showing the last list that loaded.",
  "sidebar.manifestErrorEmpty": "apps.json has an error, so no apps are loaded.",
  "sidebar.manifestErrorHint": "Fix the file, then reload (F5). Saving from Moonpool is paused until then.",

  // -- hub ------------------------------------------------------------------
  "app.dragToResize": "Drag to resize",
  "app.closeTab": "Close tab",
  "app.hideCli": "Hide CLI pane",
  "app.pickApp": "Pick an app on the left to launch it.",
  "app.updateAvailable": "Moonpool {version} is available (you have {current}).",
  "app.downloading": "Downloading {version}…",
  "app.installing": "Installing…",
  "app.downloadInstall": "Download & install",
  "app.updateInstalled": "Update installed. Restarting…",
  "app.updateFailed": "Update failed: {error}",
  "app.confirmDelete": "Delete “{name}”?",
  "app.iconDialogTitle": "Icon for {name}",
  "app.imagesFilter": "Images",
  "app.newHere": "New here? Hand this to an AI agent to set up your apps:",
  "app.copyPrompt": "Copy prompt",
  "app.editFile": "Edit file",
  // Split-sentence key: {add} and {edit} are rendered as styled inline elements.
  // Kept as ONE string so translators can move the clauses; see tSplit().
  "app.orUseHint": "Or use {add} above, or {edit} to edit {file} directly.",

  // -- about ----------------------------------------------------------------
  "about.tagline":
    "A system-tray launcher hub for local apps and dev servers, with an embedded terminal per app.",
  "about.version": "version {version}",
  "about.checkUpdates": "Check for updates",
  "about.checking": "Checking for updates...",
  "about.upToDate": "You're on the latest version.",
  "about.updateDownloading": "Update {version} available - downloading...",
  "about.updateInstalled": "Update installed. Restarting...",
  "about.checkFailed": "Couldn't check for updates: {error}",
  "about.builtWith": "Built with",
  "about.byLine": "Made by {author}",

  // -- settings -------------------------------------------------------------
  "settings.title": "Settings",
  "settings.theme": "Theme",
  "settings.language": "Language",
  "settings.languageHint": "The language Moonpool's own text is shown in.",
  "settings.closeToTray": "Close to tray",
  "settings.closeToTrayHint":
    "Closing the window hides Moonpool to the tray (leaves the taskbar). Off: closing quits.",
  "settings.minimizeToTray": "Minimize to tray",
  "settings.minimizeToTrayHint":
    "Minimizing hides Moonpool to the tray (leaves the taskbar). Off: minimizes to the taskbar.",
  "settings.alwaysOnTop": "Always on top",
  "settings.alwaysOnTopHint":
    "Keep Moonpool and its Settings/About windows above other windows.",
  "settings.transparency": "Background transparency",
  "settings.transparencyHint": "See-through window background. 0% is solid.",
  "settings.checkOnStartup": "Check for updates on startup",
  "settings.checkOnStartupHint":
    "On launch, quietly checks GitHub for a newer version and shows a banner if one is found.",
  "settings.launchAtLogin": "Start Moonpool when I log in",
  "settings.launchAtLoginHint":
    "Starts Moonpool hidden in the tray at login. Needs the tray icon to be shown.",
  "settings.debugLogging": "Log debug info to a file",
  "settings.debugLoggingHint": "Records manifest loads, launches, and errors to {file}.",
  "settings.openLog": "Reveal log file",
  "settings.copyLogPath": "Copy log file path",
  "settings.cliLogging": "Keep app output logs between sessions",
  "settings.cliLoggingHint":
    "The running session's CLI output is always kept for its own tabs. This controls whether older sessions' logs stay on disk under cli-output/, capped by the retention setting below. Off deletes older sessions' logs the next time that app launches.",
  "settings.revealCliOutputDir": "Reveal CLI log folder",
  "settings.copyCliOutputPath": "Copy CLI log folder path",
  "settings.logRetentionMb": "Log retention per app",
  "settings.logRetentionMbHint":
    "Cap, in MB, on each app's combined CLI log size under cli-output/ from past sessions. The current session's log is never truncated or discarded by this cap.",
  "settings.terminalScrollback": "Terminal scrollback lines",
  "settings.terminalScrollbackHint": "Lines of history each terminal tab keeps (1,000-100,000). Applies to tabs opened afterwards.",
  "settings.showInTray": "Show in tray",
  "settings.showInTrayHint": "Keep the Moonpool tray icon visible.",
  "settings.showInTaskbar": "Show in taskbar",
  "settings.showInTaskbarHint": "Keep Moonpool's taskbar button visible.",
  "settings.lockoutTip": "At least one of tray icon / taskbar button must stay on, or there's no way back in.",
  "settings.showStatusbar": "Show CPU/memory status bar",
  "settings.showStatusbarHint": "Show a live CPU and memory bar at the bottom of the main window.",
  "settings.showMcpProcesses": "Show MCP processes",
  "settings.showMcpProcessesHint":
    "When an app's MCP tools are in use, show its MCP process as a sub-item in the sidebar.",
  "settings.resetTip": "Right-click to reset to default",

  // -- status bar (main window) ----------------------------------------------
  "status.cpu": "CPU",
  "status.cpuTip": "Per-core CPU usage",
  "status.mem": "MEM",
  "status.memTip": "{used} / {total} GB used",

  // -- sidebar: MCP sub-item --------------------------------------------------
  "sidebar.mcpProcess": "MCP server",
  "sidebar.mcpRunning": "MCP client attached",

  // -- theme picker (only the generic three; named palettes are proper nouns) -
  "theme.dark": "Dark",
  "theme.light": "Light",
  "theme.group.core": "Core",
  "theme.group.neon": "Neon",
  "theme.group.warm": "Warm",
  "theme.group.cool": "Cool",
  "theme.group.greens": "Greens",
  "theme.group.neutral": "Neutral",
  "theme.group.light": "Light",
  "theme.group.blush": "Blush",
  "theme.group.bright": "Bright",
  "theme.group.lightPastel": "Light pastel",
  "theme.group.pastel": "Pastel",
  "theme.group.supporter": "Supporter",
  "theme.starLocked": "Locked. Click \"I gave it a star\" on the star card to unlock.",
  "themes.title": "Themes",
  "themes.hint": "Click a theme to apply it in every window. Esc closes.",
  "settings.themeBrowse": "Browse themes",

  // -- installer ------------------------------------------------------------
  "installer.tagline": "A tray launcher for your local apps & dev servers.",
  "installer.pickFolder": "Choose a folder for portable Moonpool",
  "installer.poke": "left-click to poke, right-click to reset",
  "installer.installed": "Installed, starting Moonpool…",
  "installer.portableDone": "Portable mode, starting Moonpool…",
  "installer.failed": "Install failed: {error}",
  "installer.alreadyInstalledTitle": "This copy is already installed on this PC.",
  "installer.alreadyInstalled": "Already installed",
  "installer.installing": "Installing…",
  "installer.install": "Install Moonpool",
  "installer.desktopShortcut": "Add a desktop shortcut",
  "installer.portableHint":
    "Run Moonpool from a folder you choose (USB stick, zip) - move it anywhere. Data stays beside the exe.",
  "installer.installPortable": "Install portable",
  "installer.installPath": "Install path: {dir}",
  "installer.newerInstalled": "Moonpool {version} is already installed",
  "installer.openInstalled": "Open Moonpool",
  "installer.uninstallFirst": "To install this older version, uninstall Moonpool first.",

  // -- app editor -----------------------------------------------------------
  "editor.addApp": "Add app",
  "editor.editApp": "Edit app",
  "editor.backToList": "back to list",
  "editor.nameHint": "The display name shown in the sidebar. Required.",
  "editor.namePlaceholder": "My App",
  "editor.groupHint":
    "The sidebar heading this app is listed under. Pick an existing group or choose '+ New group' to add one.",
  "editor.newGroupPlaceholder": "New group name",
  "editor.pickExistingGroup": "Pick an existing group",
  "editor.tabGeneral": "General",
  "editor.tabLaunch": "Launch",
  "editor.tabAdvanced": "Advanced",
  "editor.searchPlaceholder": "Search settings (Ctrl+F)",
  "editor.openTab": "Open tab",
  "editor.noMatches": "Nothing matches that search.",
  "editor.changedFromDefault": "Changed from the default",
  "editor.tabStart": "Start",
  "editor.startAtLogin": "Start this app when I log in",
  "editor.startAtLoginHint": "Launches this app when Moonpool starts at login.",
  "editor.startAtLoginNote": "Needs \"Start Moonpool when I log in\" turned on in Settings. Apps start in list order.",
  "editor.startDelayHint": "Seconds to wait after Moonpool starts before launching this app.",
  "editor.tabKeep": "Keep running",
  "editor.restartHint": "What to do when the app exits on its own. Stopping it yourself never restarts it.",
  "editor.restartNever": "Never restart",
  "editor.restartOnFailure": "Restart if it fails",
  "editor.restartAlways": "Always restart",
  "editor.restartDelayHint": "Seconds to wait before restarting (default 3).",
  "editor.maxRestartsHint": "Give up after this many restarts in a row (default 5, 0 = never give up). A run that lasts a minute resets the count.",
  "editor.healthUrlHint": "URL checked while the app runs. A response below 400 counts as healthy.",
  "editor.healthIntervalHint": "Seconds between health checks (default 30).",
  "editor.healthFailuresHint": "Failed checks in a row before the app is restarted (default 3).",
  "editor.tabWhen": "Run when",
  "editor.runEveryHint": "Launch this app every this many minutes.",
  "editor.runAtHint": "Launch this app every day at these local times, comma separated (24-hour clock).",
  "editor.runMissed": "Catch up missed runs",
  "editor.runMissedHint": "If a scheduled time passed while Moonpool was not running, run the app once when Moonpool starts.",
  "editor.scheduleNote": "Schedules run only while Moonpool is running, and skip a run if the app is still running from the last one.",
  "editor.notify": "Notify me about problems",
  "editor.notifyHint": "Shows a desktop notification when this app crashes, fails its health check, or Moonpool gives up restarting it.",
  "editor.tabHistory": "History",
  "editor.historyEmpty": "Nothing recorded yet. Starts, stops, exits and restarts show here until Moonpool quits.",
  "editor.newGroupOption": "+ New group...",
  "editor.typeHint":
    "How Moonpool runs and tracks the app. web = dev server on a port. desktop = native app tracked by process name. static = just opens a URL. cli = runs a command in a terminal.",
  "editor.hintWeb":
    "Runs a dev server in a terminal; shows Running when its port answers, and opens the browser once it's live.",
  "editor.hintDesktop":
    "Launches a native app; shows Running when a process named processName is found.",
  "editor.hintStatic": "Just opens url in the browser, no terminal or command.",
  "editor.hintCli": "Runs a command in its own terminal in cwd; it shows as running until the command exits.",
  // {MP_HOME} below is literal text the user types, NOT a slot. Copy verbatim.
  "editor.portableWarn":
    "Absolute path - won't move with this folder. Use {MP_HOME}\\... or a ./ path to keep it portable.",
  "editor.notPortable": "not portable",
  "editor.cwdHint":
    "The working directory the command runs in - usually the app's project folder. Use an absolute path, or {MP_HOME}\\... / ./ to stay portable.",
  "editor.commandHint":
    "The command run in the embedded terminal to start the app, e.g. 'npm run dev' or 'python app.py'. Leave blank for a static URL-only entry.",
  "editor.portHint":
    "The local TCP port the app listens on. Moonpool shows Running when this port answers. It also kills whatever listens on this port on Stop, but only when killMode is port (the default for web apps).",
  "editor.killModeHint":
    "Stop always ends the terminal Moonpool started. This picks one extra cleanup step for apps that outlive it. Leave on default unless Stop leaves something running.",
  "editor.killModeDefault": "default (by type)",
  "editor.killNoteDefault": "Default by type: desktop kills by processName, web kills whatever owns port, static and cli do nothing extra.",
  "editor.killNoteProcessName": "On Stop, kills every process named processName. Uses: processName.",
  "editor.killNotePort": "On Stop, kills whatever is listening on port. Uses: port. Never use for Docker apps on Windows; it can kill Docker Desktop.",
  "editor.killNoteCommand": "On Stop, runs stopCommand in cwd and waits for it. Uses: stopCommand, cwd, env.",
  "editor.killNoteNone": "On Stop, only ends the terminal Moonpool started. Right for Docker Compose apps whose command recreates the container.",
  "editor.stopCommandHint": "Run in cwd when killMode is command, e.g. docker compose stop app. Finishes before a restart relaunches.",
  "editor.processNameHint":
    "For desktop apps: the process/executable name (without .exe) used to detect Running. It also kills every process with this name on Stop when killMode is processName (the default for desktop apps). On Linux it must be 15 characters or fewer.",
  "editor.mcpProcessNameHint":
    "Optional. A wildcard pattern (* for any run of characters, ? for one) for the process name of this app's MCP server, when it is not processName, e.g. mog or destiny-mcp-*. Case-insensitive, matches the whole name; .exe is optional. A matching process shows as the app's MCP server row and does not need the mcp argument.",
  "editor.urlHint":
    "The URL to open: http://localhost:<port> for a web app, or file:///path/to/index.html for a static page. Use file:///{MP_HOME}/... to stay portable.",
  "editor.openBrowser": "open browser",
  "editor.openBrowserHint":
    "Automatically open the URL in your default browser when the app becomes reachable.",
  "editor.envLabel": "env (KEY=VALUE per line)",
  "editor.envHint":
    "Environment variables passed to the command, one KEY=VALUE per line (e.g. PORT=3000).",
  "editor.noteHint": "Optional text shown as a tooltip when you hover this app in the sidebar.",
  "editor.notePlaceholder": "optional tooltip",
  "editor.phFolder": "path to the app folder",
  "editor.phLaunchCommand": "the app's launch command",
  "editor.phCommand": "command to run",
  "editor.discardChanges": "Discard your changes?",
  "editor.nameRequired": "name is required.",

  // -- terminal -------------------------------------------------------------
  "term.processExited": "[process exited]",
  "term.copyAll": "Copy all",
  "term.copied": "Copied",
} as const;
