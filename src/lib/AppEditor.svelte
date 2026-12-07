<script lang="ts">
  import type { AppEntry, AppType } from "./types";
  import Modal from "./Modal.svelte";
  import { onMount } from "svelte";
  import { t } from "./i18n.svelte";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { portableState, isNonPortablePath, getAppHistory, type HistoryEvent } from "./api";

  let {
    entry,
    groups,
    onSave,
    onDelete,
    onClose,
    // When true, render as bare content for a detached OS window (no Modal
    // overlay); the hosting window supplies the frame, padding and scroll.
    windowed = false,
    // Lets a hosting window guard its close button against unsaved changes.
    onDirty,
  }: {
    entry: AppEntry | null;
    groups: string[];
    onSave: (e: AppEntry, originalId?: string) => void;
    onDelete: (id: string) => void;
    onClose: () => void;
    windowed?: boolean;
    onDirty?: (dirty: boolean) => void;
  } = $props();

  // Snapshot the prop once; this editor is remounted per open, so capturing the
  // initial value is intentional.
  const initial = entry;
  const isNew = !initial;
  const originalId = initial?.id;

  let f = $state({
    id: initial?.id ?? "",
    name: initial?.name ?? "",
    group: initial?.group ?? "Web apps",
    type: (initial?.type ?? "web") as AppType,
    cwd: initial?.cwd ?? "",
    command: initial?.command ?? "",
    port: initial?.port != null ? String(initial.port) : "",
    url: initial?.url ?? "",
    openBrowser: initial?.openBrowser ?? false,
    startAtLogin: initial?.startAtLogin ?? false,
    startDelay: initial?.startDelay != null ? String(initial.startDelay) : "",
    notify: initial?.notify ?? false,
    runEvery: initial?.runEvery != null ? String(initial.runEvery) : "",
    runAt: initial?.runAt ?? "",
    runMissed: initial?.runMissed ?? false,
    restart: initial?.restart ?? "",
    restartDelay: initial?.restartDelay != null ? String(initial.restartDelay) : "",
    maxRestarts: initial?.maxRestarts != null ? String(initial.maxRestarts) : "",
    healthUrl: initial?.healthUrl ?? "",
    healthInterval: initial?.healthInterval != null ? String(initial.healthInterval) : "",
    healthFailures: initial?.healthFailures != null ? String(initial.healthFailures) : "",
    processName: initial?.processName ?? "",
    mcpProcessName: initial?.mcpProcessName ?? "",
    killMode: initial?.killMode ?? "",
    stopCommand: initial?.stopCommand ?? "",
    env: initial?.env
      ? Object.entries(initial.env)
          .map(([k, v]) => `${k}=${v}`)
          .join("\n")
      : "",
    note: initial?.note ?? "",
  });
  let error = $state("");

  // Tabs show one group of fields at a time; search lists matches across all of them.
  type FieldId =
    | "name" | "group" | "type" | "note"
    | "cwd" | "command" | "port" | "url" | "openBrowser"
    | "startAtLogin" | "startDelay"
    | "runEvery" | "runAt" | "runMissed"
    | "notify" | "restart" | "restartDelay" | "maxRestarts" | "healthUrl" | "healthInterval" | "healthFailures"
    | "processName" | "mcpProcessName" | "killMode" | "stopCommand" | "env";
  let tabs = $derived([
    { id: "general", label: t("editor.tabGeneral"), fields: ["name", "group", "type", "note"] as FieldId[] },
    { id: "launch", label: t("editor.tabLaunch"), fields: ["cwd", "command", "port", "url", "openBrowser"] as FieldId[] },
    { id: "start", label: t("editor.tabStart"), fields: ["startAtLogin", "startDelay"] as FieldId[] },
    { id: "when", label: t("editor.tabWhen"), fields: ["runEvery", "runAt", "runMissed"] as FieldId[] },
    {
      id: "keep",
      label: t("editor.tabKeep"),
      fields: ["restart", "restartDelay", "maxRestarts", "healthUrl", "healthInterval", "healthFailures", "notify"] as FieldId[],
    },
    { id: "advanced", label: t("editor.tabAdvanced"), fields: ["processName", "mcpProcessName", "killMode", "stopCommand", "env"] as FieldId[] },
    // Read-only run log: no fields, so search skips it. Only an existing app has one.
    ...(isNew ? [] : [{ id: "history", label: t("editor.tabHistory"), fields: [] as FieldId[] }]),
  ]);
  let history = $state<HistoryEvent[]>([]);
  $effect(() => {
    if (tab !== "history" || !originalId) return;
    const load = () => getAppHistory(originalId!).then((h) => (history = h.slice().reverse()));
    load();
    const timer = setInterval(load, 3000);
    return () => clearInterval(timer);
  });
  let tab = $state("general");
  let query = $state("");
  let q = $derived(query.trim().toLowerCase());
  let searchEl: HTMLInputElement | undefined = $state();

  // What a search matches: the apps.json key plus the hint text.
  let fieldText = $derived<Record<FieldId, string>>({
    name: "name " + t("editor.nameHint"),
    group: "group " + t("editor.groupHint"),
    type: "type " + t("editor.typeHint"),
    note: "note " + t("editor.noteHint"),
    cwd: "cwd folder " + t("editor.cwdHint"),
    command: "command " + t("editor.commandHint"),
    port: "port " + t("editor.portHint"),
    url: "url " + t("editor.urlHint"),
    openBrowser: "open browser " + t("editor.openBrowserHint"),
    startAtLogin: "startAtLogin start at login autostart boot " + t("editor.startAtLoginHint"),
    startDelay: "startDelay delay seconds wait " + t("editor.startDelayHint"),
    runEvery: "runEvery schedule repeat interval minutes " + t("editor.runEveryHint"),
    runAt: "runAt schedule daily time clock " + t("editor.runAtHint"),
    runMissed: "runMissed missed catch up skipped late schedule " + t("editor.runMissedHint"),
    notify: "notify notification alert toast crash " + t("editor.notifyHint"),
    restart: "restart crash exit supervise always on-failure " + t("editor.restartHint"),
    restartDelay: "restartDelay wait seconds " + t("editor.restartDelayHint"),
    maxRestarts: "maxRestarts retries limit give up " + t("editor.maxRestartsHint"),
    healthUrl: "healthUrl health check watchdog ping " + t("editor.healthUrlHint"),
    healthInterval: "healthInterval health check seconds " + t("editor.healthIntervalHint"),
    healthFailures: "healthFailures health check failed " + t("editor.healthFailuresHint"),
    processName: "processName " + t("editor.processNameHint"),
    mcpProcessName: "mcpProcessName " + t("editor.mcpProcessNameHint"),
    killMode: "killMode kill stop " + t("editor.killModeHint"),
    stopCommand: "stopCommand stop " + t("editor.stopCommandHint"),
    env: "env environment " + t("editor.envLabel"),
  });
  let results = $derived(
    tabs
      .map((tb) => ({
        ...tb,
        hits: tb.fields.filter(
          (id) => tb.label.toLowerCase().includes(q) || fieldText[id].toLowerCase().includes(q),
        ),
      }))
      .filter((tb) => tb.hits.length > 0),
  );
  let restartOn = $derived(f.restart !== "" && f.restart !== "never");
  let current = $derived(tabs.find((tb) => tb.id === tab) ?? tabs[0]);

  // A field counts as changed when it differs from a fresh app's value.
  function changed(id: FieldId): boolean {
    switch (id) {
      case "group":
        return f.group !== "Web apps";
      case "type":
        return f.type !== "web";
      case "openBrowser":
        return f.openBrowser;
      case "startAtLogin":
        return f.startAtLogin;
      case "runMissed":
        return f.runMissed;
      case "notify":
        return f.notify;
      case "restart":
        return f.restart !== "" && f.restart !== "never";
      default: {
        const v = f[id];
        return v != null && String(v).trim() !== "";
      }
    }
  }

  // Portable mode drives the amber "won't move with this folder" hints on path
  // fields. Only relevant when running portable; installed mode never warns.
  let portable = $state(false);
  onMount(() => {
    portableState()
      .then((s) => (portable = s.portable))
      .catch(() => {});
  });
  let cwdWarn = $derived(portable && isNonPortablePath(f.cwd));
  let urlWarn = $derived(portable && isNonPortablePath(f.url));

  // id is internal (app key + terminal-tab id + icon filename) and never shown,
  // so it's derived from the name rather than entered. App.svelte de-duplicates.
  function slugify(s: string) {
    return s
      .toLowerCase()
      .trim()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "");
  }

  // Group suggestions: the conventional groups plus any already in use.
  // NOT translated on purpose: a chosen group is written into apps.json and
  // becomes the user's own data. Localizing the seeds would leave headings in
  // whatever language happened to be active when each app was added.
  const DEFAULT_GROUPS = ["Desktop apps", "Web apps", "Docs", "CLI tools"];
  let groupOptions = $derived([...new Set([...DEFAULT_GROUPS, ...groups])]);

  // Native <datalist> autocomplete is unreliable in WebKitGTK (Linux), so the
  // group picker is a <select> (works everywhere) plus a "New group" escape hatch
  // into a free-text input.
  let customGroup = $state(false);
  function onGroupSelect() {
    if (f.group === "__new__") {
      f.group = "";
      customGroup = true;
    }
  }
  // Escape hatch back to the group <select> (undoes "+ New group...").
  function backToGroupList() {
    f.group = groupOptions[0] ?? "";
    customGroup = false;
  }

  // Per-type guidance: a one-line hint, which fields the type actually uses, and
  // tailored placeholders. Fields not in `fields` are dimmed (still editable) so
  // it's obvious which ones matter for the selected type.
  type TypeInfo = {
    hint: string;
    fields: string[];
    ph: Partial<Record<"cwd" | "command" | "port" | "url" | "processName", string>>;
  };
  // $derived, not a plain const: a const captures the strings at component
  // creation and would keep showing the old language if the user switched while
  // this modal is open. Sample commands ("npm run dev", "5173") stay as written -
  // they are literals to copy, not prose to read.
  const TYPE_INFO: Record<AppType, TypeInfo> = $derived({
    web: {
      hint: t("editor.hintWeb"),
      fields: ["cwd", "command", "port", "url", "openBrowser"],
      ph: { cwd: t("editor.phFolder"), command: "npm run dev", port: "5173", url: "http://localhost:5173" },
    },
    desktop: {
      hint: t("editor.hintDesktop"),
      fields: ["cwd", "command", "processName"],
      ph: { cwd: t("editor.phFolder"), command: t("editor.phLaunchCommand"), processName: "my-app" },
    },
    static: {
      hint: t("editor.hintStatic"),
      fields: ["url", "openBrowser"],
      ph: { url: "file:///path/to/index.html" },
    },
    cli: {
      hint: t("editor.hintCli"),
      fields: ["cwd", "command"],
      ph: { cwd: t("editor.phFolder"), command: "python script.py" },
    },
  });
  let ti = $derived(TYPE_INFO[f.type]);
  let killNote = $derived(
    {
      "": t("editor.killNoteDefault"),
      processName: t("editor.killNoteProcessName"),
      port: t("editor.killNotePort"),
      command: t("editor.killNoteCommand"),
      none: t("editor.killNoteNone"),
    }[f.killMode as string] ?? "",
  );

  // Dirty tracking + safe close: a modified form asks before discarding. Routed
  // through Modal's onClose so overlay-click / Escape also get the confirm.
  const initialJson = JSON.stringify(f);
  let dirty = $derived(JSON.stringify(f) !== initialJson);
  // Report dirty state to a hosting window so its close button can confirm.
  $effect(() => onDirty?.(dirty));
  async function maybeClose() {
    // Async ask(): a Tauri child window suppresses the blocking window.confirm(),
    // so the modal path uses the dialog plugin too for consistent behavior.
    if (dirty && !(await ask(t("editor.discardChanges")))) return;
    onClose();
  }

  function save() {
    if (!f.name.trim()) {
      error = t("editor.nameRequired");
      query = "";
      tab = "general";
      return;
    }
    const portText = String(f.port).trim();
    const port = portText ? Number(portText) : undefined;
    if (
      port !== undefined &&
      (!Number.isInteger(port) || port < 1 || port > 65535)
    ) {
      error = "port must be a whole number from 1 to 65535";
      query = "";
      tab = "launch";
      return;
    }
    const delay = f.startDelay.trim() === "" ? undefined : Number(f.startDelay);
    if (delay !== undefined && (!Number.isInteger(delay) || delay < 0)) {
      error = "startDelay must be a whole number of seconds";
      query = "";
      tab = "start";
      return;
    }
    const counts: Record<string, number | undefined> = {};
    for (const k of ["restartDelay", "maxRestarts", "healthInterval", "healthFailures", "runEvery"] as const) {
      const raw = f[k].trim();
      const n = raw === "" ? undefined : Number(raw);
      if (n !== undefined && (!Number.isInteger(n) || n < 0)) {
        error = `${k} must be a whole number`;
        query = "";
        tab = k === "runEvery" ? "when" : "keep";
        return;
      }
      counts[k] = n;
    }
    const env: Record<string, string> = {};
    for (const line of f.env.split("\n")) {
      const kv = line.trim();
      const i = kv.indexOf("=");
      if (i > 0) env[kv.slice(0, i).trim()] = kv.slice(i + 1).trim();
    }
    const e: AppEntry = {
      id: isNew ? slugify(f.name) || "app" : originalId!,
      name: f.name.trim(),
      group: f.group.trim() || "Apps",
      type: f.type,
      cwd: f.cwd.trim() || undefined,
      command: f.command.trim() || undefined,
      port,
      url: f.url.trim() || undefined,
      openBrowser: f.openBrowser,
      startAtLogin: f.startAtLogin || undefined,
      notify: f.notify || undefined,
      runEvery: counts.runEvery || undefined,
      runAt: f.runAt.trim() || undefined,
      runMissed: (f.runAt.trim() || counts.runEvery) && f.runMissed ? true : undefined,
      startDelay: f.startAtLogin ? delay : undefined,
      restart: (f.restart && f.restart !== "never" ? f.restart : undefined) as AppEntry["restart"],
      restartDelay: restartOn ? counts.restartDelay : undefined,
      maxRestarts: restartOn ? counts.maxRestarts : undefined,
      healthUrl: f.healthUrl.trim() || undefined,
      healthInterval: f.healthUrl.trim() ? counts.healthInterval : undefined,
      healthFailures: f.healthUrl.trim() ? counts.healthFailures : undefined,
      processName: f.processName.trim() || undefined,
      mcpProcessName: f.mcpProcessName.trim() || undefined,
      killMode: (f.killMode || undefined) as AppEntry["killMode"],
      stopCommand: f.killMode === "command" ? f.stopCommand.trim() || undefined : undefined,
      env: Object.keys(env).length ? env : undefined,
      note: f.note.trim() || undefined,
    };
    onSave(e, originalId);
  }
</script>

{#snippet dot(id: FieldId)}{#if changed(id)}<span class="dot" title={t("editor.changedFromDefault")}></span>{/if}{/snippet}

{#snippet field(id: FieldId)}
  <!-- Field labels (name, group, cwd, ...) are the literal apps.json keys the
       user edits by hand, so they stay English. The hints beside them do not. -->
  {#if id === "name"}
    <label class="wide" title={t("editor.nameHint")}><span class="lbl">name{@render dot(id)}</span><input bind:value={f.name} placeholder={t("editor.namePlaceholder")} /></label>
  {:else if id === "group"}
    <label class="wide" title={t("editor.groupHint")}>
      <span class="lbl">group{@render dot(id)}</span>
      {#if customGroup}
        <div class="new-group">
          <input bind:value={f.group} placeholder={t("editor.newGroupPlaceholder")} />
          <button type="button" class="back-link" title={t("editor.pickExistingGroup")} onclick={backToGroupList}>{t("editor.backToList")}</button>
        </div>
      {:else}
        <select bind:value={f.group} onchange={onGroupSelect}>
          {#each groupOptions as g (g)}<option value={g}>{g}</option>{/each}
          <option value="__new__">{t("editor.newGroupOption")}</option>
        </select>
      {/if}
    </label>
  {:else if id === "type"}
    <label class="wide" title={t("editor.typeHint")}>
      <span class="lbl">type{@render dot(id)}</span>
      <select bind:value={f.type}>
        <option value="web">web</option>
        <option value="desktop">desktop</option>
        <option value="static">static</option>
        <option value="cli">cli</option>
      </select>
    </label>
    <div class="type-hint">{ti.hint}</div>
  {:else if id === "note"}
    <label class="wide" title={t("editor.noteHint")}><span class="lbl">note{@render dot(id)}</span><input bind:value={f.note} placeholder={t("editor.notePlaceholder")} /></label>
  {:else if id === "cwd"}
    <label class="wide" class:dim={!ti.fields.includes("cwd")} title={t("editor.cwdHint")}>
      <span class="lbl">cwd{@render dot(id)}{#if cwdWarn}<span class="warn" title={t("editor.portableWarn")}>{t("editor.notPortable")}</span>{/if}</span>
      <input bind:value={f.cwd} class:warned={cwdWarn} placeholder={ti.ph.cwd ?? "path to the app folder"} />
    </label>
  {:else if id === "command"}
    <label class="wide" class:dim={!ti.fields.includes("command")} title={t("editor.commandHint")}><span class="lbl">command{@render dot(id)}</span><input bind:value={f.command} placeholder={ti.ph.command ?? t("editor.phCommand")} /></label>
  {:else if id === "port"}
    <label class:dim={!ti.fields.includes("port")} title={t("editor.portHint")}><span class="lbl">port{@render dot(id)}</span><input type="number" inputmode="numeric" min="1" max="65535" step="1" bind:value={f.port} placeholder={ti.ph.port ?? "3000"} /></label>
  {:else if id === "url"}
    <label class="wide" class:dim={!ti.fields.includes("url")} title={t("editor.urlHint")}>
      <span class="lbl">url{@render dot(id)}{#if urlWarn}<span class="warn" title={t("editor.portableWarn")}>{t("editor.notPortable")}</span>{/if}</span>
      <input bind:value={f.url} class:warned={urlWarn} placeholder={ti.ph.url ?? "http://localhost:3000"} />
    </label>
  {:else if id === "openBrowser"}
    <label class="check wide" class:dim={!ti.fields.includes("openBrowser")} title={t("editor.openBrowserHint")}><input type="checkbox" bind:checked={f.openBrowser} /> {t("editor.openBrowser")}</label>
  {:else if id === "startAtLogin"}
    <label class="check wide" title={t("editor.startAtLoginHint")}><input type="checkbox" bind:checked={f.startAtLogin} /> {t("editor.startAtLogin")}{@render dot(id)}</label>
    <div class="type-hint wide">{t("editor.startAtLoginNote")}</div>
  {:else if id === "startDelay"}
    <label class:dim={!f.startAtLogin} title={t("editor.startDelayHint")}><span class="lbl">startDelay{@render dot(id)}</span><input type="number" inputmode="numeric" min="0" step="1" bind:value={f.startDelay} placeholder="0" /></label>
  {:else if id === "runEvery"}
    <label title={t("editor.runEveryHint")}><span class="lbl">runEvery{@render dot(id)}</span><input type="number" inputmode="numeric" min="1" step="1" bind:value={f.runEvery} placeholder="60" /></label>
  {:else if id === "runAt"}
    <label class="wide" title={t("editor.runAtHint")}><span class="lbl">runAt{@render dot(id)}</span><input bind:value={f.runAt} placeholder="08:30, 17:00" /></label>
    <div class="type-hint wide">{t("editor.scheduleNote")}</div>
  {:else if id === "runMissed"}
    <label class="check wide" title={t("editor.runMissedHint")}><input type="checkbox" bind:checked={f.runMissed} /> {t("editor.runMissed")}{@render dot(id)}</label>
  {:else if id === "notify"}
    <label class="check wide" title={t("editor.notifyHint")}><input type="checkbox" bind:checked={f.notify} /> {t("editor.notify")}{@render dot(id)}</label>
  {:else if id === "restart"}
    <label class="wide" title={t("editor.restartHint")}>
      <span class="lbl">restart{@render dot(id)}</span>
      <select bind:value={f.restart}>
        <option value="">{t("editor.restartNever")}</option>
        <option value="on-failure">{t("editor.restartOnFailure")}</option>
        <option value="always">{t("editor.restartAlways")}</option>
      </select>
    </label>
  {:else if id === "restartDelay"}
    <label class:dim={!restartOn} title={t("editor.restartDelayHint")}><span class="lbl">restartDelay{@render dot(id)}</span><input type="number" inputmode="numeric" min="0" step="1" bind:value={f.restartDelay} placeholder="3" /></label>
  {:else if id === "maxRestarts"}
    <label class:dim={!restartOn} title={t("editor.maxRestartsHint")}><span class="lbl">maxRestarts{@render dot(id)}</span><input type="number" inputmode="numeric" min="0" step="1" bind:value={f.maxRestarts} placeholder="5" /></label>
  {:else if id === "healthUrl"}
    <label class="wide" title={t("editor.healthUrlHint")}><span class="lbl">healthUrl{@render dot(id)}</span><input bind:value={f.healthUrl} placeholder="http://localhost:3000/health" /></label>
  {:else if id === "healthInterval"}
    <label class:dim={!f.healthUrl.trim()} title={t("editor.healthIntervalHint")}><span class="lbl">healthInterval{@render dot(id)}</span><input type="number" inputmode="numeric" min="1" step="1" bind:value={f.healthInterval} placeholder="30" /></label>
  {:else if id === "healthFailures"}
    <label class:dim={!f.healthUrl.trim()} title={t("editor.healthFailuresHint")}><span class="lbl">healthFailures{@render dot(id)}</span><input type="number" inputmode="numeric" min="1" step="1" bind:value={f.healthFailures} placeholder="3" /></label>
  {:else if id === "processName"}
    <label class="wide" class:dim={!ti.fields.includes("processName")} title={t("editor.processNameHint")}><span class="lbl">processName{@render dot(id)}</span><input bind:value={f.processName} placeholder={ti.ph.processName ?? "my-app"} /></label>
  {:else if id === "mcpProcessName"}
    <label class="wide" title={t("editor.mcpProcessNameHint")}><span class="lbl">mcpProcessName{@render dot(id)}</span><input bind:value={f.mcpProcessName} placeholder="my-app-mcp-*" /></label>
  {:else if id === "killMode"}
    <label class="wide" title={t("editor.killModeHint")}>
      <span class="lbl">killMode{@render dot(id)}</span>
      <select bind:value={f.killMode}>
        <option value="">{t("editor.killModeDefault")}</option>
        <option value="processName">processName</option>
        <option value="port">port</option>
        <option value="command">command</option>
        <option value="none">none</option>
      </select>
    </label>
    <div class="type-hint wide">{killNote}</div>
  {:else if id === "stopCommand"}
    <label class="wide" class:dim={f.killMode !== "command"} title={t("editor.stopCommandHint")}><span class="lbl">stopCommand{@render dot(id)}</span><input bind:value={f.stopCommand} placeholder="docker compose stop app" /></label>
  {:else if id === "env"}
    <label class="wide" title={t("editor.envHint")}><span class="lbl">{t("editor.envLabel")}{@render dot(id)}</span><textarea bind:value={f.env} rows="4" placeholder="PORT=3000"></textarea></label>
  {/if}
{/snippet}

{#snippet body()}
  <div class="editor" class:windowed>
    <div class="top">
      <h2>{isNew ? t("editor.addApp") : t("editor.editApp")}</h2>
      <input
        class="search"
        type="search"
        bind:this={searchEl}
        bind:value={query}
        placeholder={t("editor.searchPlaceholder")}
        aria-label={t("editor.searchPlaceholder")}
      />
    </div>

    <div class="main">
      <div class="rail" role="tablist">
        {#each tabs as tb (tb.id)}
          {@const hitCount = q ? (results.find((r) => r.id === tb.id)?.hits.length ?? 0) : 0}
          <button
            type="button"
            role="tab"
            class="tabbtn"
            class:on={!q && tb.id === tab}
            aria-selected={!q && tb.id === tab}
            onclick={() => {
              query = "";
              tab = tb.id;
            }}
          >
            <span>{tb.label}</span>
            {#if q}
              {#if hitCount}<span class="count">{hitCount}</span>{/if}
            {:else if tb.fields.some(changed)}
              <span class="dot" title={t("editor.changedFromDefault")}></span>
            {/if}
          </button>
        {/each}
      </div>

      <div class="pane">
        {#if q}
          {#each results as r (r.id)}
            <div class="rg">
              <span>{r.label}</span>
              <button type="button" class="back-link" onclick={() => { query = ""; tab = r.id; }}>{t("editor.openTab")}</button>
            </div>
            <div class="grid">
              {#each r.hits as id (id)}{@render field(id)}{/each}
            </div>
          {:else}
            <div class="type-hint">{t("editor.noMatches")}</div>
          {/each}
        {:else if current.id === "history"}
          {#each history as h (h.at + h.kind + h.detail)}
            <div class="hist"><span class="when">{new Date(h.at).toLocaleTimeString()}</span><span class="kind {h.kind}">{h.kind}</span>{h.detail}</div>
          {:else}
            <div class="type-hint">{t("editor.historyEmpty")}</div>
          {/each}
        {:else}
          <div class="grid">
            {#each current.fields as id (id)}{@render field(id)}{/each}
          </div>
        {/if}
      </div>
    </div>

    {#if error}<div class="err">{error}</div>{/if}

    <div class="actions">
      {#if !isNew}
        <button class="btn del" onclick={() => onDelete(originalId!)}>{t("common.delete")}</button>
      {/if}
      <div class="spacer"></div>
      <button class="btn" onclick={maybeClose}>{t("common.cancel")}</button>
      <button class="btn primary" onclick={save}>{t("common.save")}</button>
    </div>
  </div>
{/snippet}

<svelte:window
  onkeydown={(e) => {
    if (e.ctrlKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      searchEl?.focus();
    } else if (windowed && e.key === "Escape") {
      maybeClose();
    }
  }}
/>

{#if windowed}
  {@render body()}
{:else}
  <Modal onClose={maybeClose} width="780px">
    {@render body()}
  </Modal>
{/if}

<style>
  .editor {
    display: flex;
    flex-direction: column;
    height: 520px;
    min-height: 0;
  }
  .editor.windowed {
    flex: 1;
    height: auto;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 12px;
  }
  h2 {
    margin: 0;
    font-size: 16px;
    color: var(--text-strong);
  }
  .search {
    flex: 1;
    max-width: 300px;
    margin-left: auto;
  }
  .main {
    display: flex;
    flex: 1;
    min-height: 0;
    border-top: 1px solid var(--border);
  }
  .rail {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 130px;
    flex: none;
    padding: 10px 10px 10px 0;
    border-right: 1px solid var(--border);
  }
  .tabbtn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    background: none;
    border: none;
    border-radius: 5px;
    padding: 6px 8px;
    font-size: 13px;
    color: var(--text-muted);
    text-align: left;
    cursor: pointer;
  }
  .tabbtn:hover {
    background: var(--bg-elevated);
  }
  .tabbtn.on {
    background: var(--bg-elevated);
    color: var(--text-strong);
  }
  .count {
    font-size: 10px;
    color: var(--on-accent);
    background: var(--accent);
    border-radius: 8px;
    padding: 0 6px;
  }
  .dot {
    width: 6px;
    height: 6px;
    flex: none;
    border-radius: 50%;
    background: var(--accent);
  }
  .pane {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 12px 0 12px 16px;
  }
  .hist {
    font-size: 12px;
    padding: 3px 0;
    color: var(--text);
  }
  .when {
    color: var(--text-muted);
    margin-right: 8px;
    font-variant-numeric: tabular-nums;
  }
  .kind {
    display: inline-block;
    min-width: 54px;
    margin-right: 8px;
    color: var(--text-muted);
  }
  .kind.exit,
  .kind.gave-up,
  .kind.health {
    color: var(--danger, #d9534f);
  }
  .rg {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--text-muted);
    margin: 4px 0 8px;
  }
  .rg:not(:first-child) {
    margin-top: 16px;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11px;
    color: var(--text-muted);
  }
  label.wide {
    grid-column: 1 / -1;
  }
  label.check {
    flex-direction: row;
    align-items: center;
    gap: 6px;
    font-size: 12px;
  }
  .type-hint {
    grid-column: 1 / -1;
    font-size: 11px;
    line-height: 1.4;
    color: var(--text-muted);
    margin: -2px 0 2px;
  }
  label.dim {
    opacity: 0.45;
  }
  .lbl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  /* Amber = caveat, not error: the path still works, it just won't travel with a
     portable bundle. Passive badge on the field's label. */
  .warn {
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.02em;
    color: var(--warning);
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 45%, transparent);
    border-radius: 4px;
    padding: 0 5px;
    line-height: 15px;
    cursor: help;
  }
  input.warned {
    border-color: color-mix(in srgb, var(--warning) 55%, var(--border));
  }
  input,
  select,
  textarea {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 5px;
    color: var(--text);
    padding: 6px 8px;
    font-size: 13px;
    font-family: inherit;
    outline: none;
  }
  input:focus,
  select:focus,
  textarea:focus {
    border-color: var(--focus);
  }
  label.check input {
    width: auto;
  }
  .new-group {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .new-group input {
    flex: 1;
    min-width: 0;
  }
  .back-link {
    flex: none;
    background: none;
    border: none;
    color: var(--link);
    font-size: 11px;
    padding: 2px 4px;
    cursor: pointer;
    white-space: nowrap;
  }
  .back-link:hover {
    text-decoration: underline;
  }
  .err {
    color: var(--danger);
    font-size: 12px;
    margin-top: 10px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }
  .spacer {
    flex: 1;
  }
  .btn {
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    color: var(--text);
    padding: 7px 14px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 13px;
  }
  .btn.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .btn.del {
    color: var(--danger);
    border-color: var(--danger-border);
  }
</style>
