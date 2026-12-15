const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const esc = (t) => String(t).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

/* ---------- icons (inline SVG, drawn with currentColor) ---------- */
const ICONS = {
  plus: '<path d="M12 5v14M5 12h14"/>',
  camera: '<path d="M4 8h3l2-2h6l2 2h3v11H4z"/><circle cx="12" cy="13" r="3.5"/>',
  gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3h0a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5h0a1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8v0a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  refresh: '<path d="M20 11a8 8 0 0 0-14.9-3M4 5v3.5h3.5"/><path d="M4 13a8 8 0 0 0 14.9 3M20 19v-3.5h-3.5"/>',
  external: '<path d="M14 4h6v6M20 4l-9 9"/><path d="M18 14v5H5V6h5"/>',
  edit: '<path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/>',
  trash: '<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>',
  more: '<circle cx="5" cy="12" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="19" cy="12" r="1.2"/>',
  monitor: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
  speaker: '<path d="M5 9v6h4l5 4V5L9 9z"/><path d="M17.5 8.5a5 5 0 0 1 0 7"/>',
  mic: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/>',
};
const icon = (n) => `<i data-icon="${n}"><svg viewBox="0 0 24 24">${ICONS[n]}</svg></i>`;
function paintIcons(root = document) {
  root.querySelectorAll("i[data-icon]:empty").forEach((el) => (el.innerHTML = `<svg viewBox="0 0 24 24">${ICONS[el.dataset.icon]}</svg>`));
}

/* ---------- state + helpers ---------- */
let status = null;
let profiles = [];
let ed = null; // editor state

const modeKey = (d) => `${d.width}x${d.height}@${d.refresh_hz}`;
const modeLabel = (d) => `${d.width}×${d.height} @${d.refresh_hz}Hz`;
const defName = (list) => (list.find((d) => d.is_default) || {}).name || "—";

function toast(msg, cls = "") {
  const t = $("toast");
  t.textContent = msg;
  t.title = msg;
  t.className = cls;
  clearTimeout(toast.h);
  if (msg) toast.h = setTimeout(() => ((t.textContent = ""), (t.title = "")), 9000);
}

async function guarded(fn) {
  try {
    return await fn();
  } catch (e) {
    toast(String(e), "err");
  }
}

/* In-page replacement for prompt()/confirm(), which webviews don't reliably offer.
   Resolves to: false/null when cancelled; true or the input text (and `checked`) on OK. */
function ask({ title, message = "", input = null, check = null, ok = t("ok"), danger = false }) {
  return new Promise((resolve) => {
    const dlg = $("modal");
    $("modal-title").textContent = title;
    $("modal-msg").textContent = message;
    $("modal-msg").hidden = !message;
    $("modal-input").hidden = input === null;
    $("modal-input").value = input || "";
    $("modal-check-row").hidden = check === null;
    $("modal-check").checked = false;
    $("modal-check-label").textContent = check || "";
    $("modal-ok").textContent = ok;
    $("modal-ok").classList.toggle("primary", !danger);
    let done = false;
    const finish = (v) => {
      if (done) return;
      done = true;
      dlg.close();
      resolve(v);
    };
    $("modal-form").onsubmit = (e) => {
      e.preventDefault();
      if (input !== null && !$("modal-input").value.trim()) return;
      const text = input !== null ? $("modal-input").value.trim() : true;
      finish(check !== null ? { value: text, checked: $("modal-check").checked } : text);
    };
    $("modal-cancel").onclick = () => finish(null);
    dlg.oncancel = () => finish(null);
    dlg.showModal();
    if (input !== null) $("modal-input").focus();
  });
}

/* ---------- rendering ---------- */
function renderCurrent() {
  const mons = status.monitors
    .map(
      (m) => `<div class="dev">${icon("monitor")}<div class="t"><b>${esc(m.name)}</b><span>${m.width}×${m.height} @${m.refresh_hz}Hz${m.primary ? " · " + t("primary") : ""}</span></div></div>`
    )
    .join("");
  $("current").innerHTML =
    mons +
    `<div class="dev">${icon("speaker")}<div class="t"><b>${esc(defName(status.playback))}</b><span>${t("playback")}</span></div></div>` +
    `<div class="dev">${icon("mic")}<div class="t"><b>${esc(defName(status.recording))}</b><span>${t("recording")}</span></div></div>`;
  paintIcons($("current"));
}

function profileCard(p, i) {
  const mons = p.selection ? p.selection.monitors : p.display ? p.display.monitors : [];
  const chips = mons
    .map((m) => {
      const d = p.selection ? m.mode && modeLabel(m.mode) : m.width ? `${m.width}×${m.height} @${m.refresh_hz}Hz` : "";
      return `<span class="chip">${esc(m.name)}${d ? ` · ${d}` : ""}</span>`;
    })
    .join("");
  const displayLine = mons.length ? `<div class="chips">${chips}</div>` : t("displaysUnchanged");
  const a = p.audio;
  const audioText = a
    ? [a.playback && esc(a.playback.name), a.recording && `${icon("mic")} ${esc(a.recording.name)}`].filter(Boolean).join(" · ") || t("audioUnchanged")
    : t("audioUnchanged");
  return `<article class="profile" data-i="${i}">
    <div class="p-head">
      <h3 title="${esc(p.name)}">${esc(p.name)}</h3>
      ${p.hotkey ? `<kbd>${esc(p.hotkey)}</kbd>` : ""}
      <button class="btn primary act-apply">${t("apply")}</button>
      <button class="icon act-edit" title="${t("edit")}">${icon("edit")}</button>
      <button class="icon danger act-delete" title="${t("delete")}">${icon("trash")}</button>
      <div class="pop-wrap">
        <button class="icon act-more" title="${t("more")}">${icon("more")}</button>
        <div class="popover" hidden><button class="act-recapture">${t("update")}</button></div>
      </div>
    </div>
    <div class="p-line">${icon("monitor")}${displayLine}</div>
    <div class="p-line">${icon("speaker")}<span>${audioText}</span></div>
  </article>`;
}

function renderList() {
  $("profiles").innerHTML = profiles.length
    ? profiles.map(profileCard).join("")
    : `<div class="empty">${t("empty")}</div>`;
  paintIcons($("profiles"));
}

async function refresh() {
  const st = await guarded(() => invoke("status"));
  if (!st) return;
  status = st;
  profiles = (await guarded(() => invoke("list_profiles"))) || [];
  renderCurrent();
  renderList();
}

/* ---------- editor (a dialog over the same screen) ---------- */
function openEditor(p) {
  const sel = {};
  if (p && p.selection) p.selection.monitors.forEach((m) => (sel[m.id] = { name: m.name, primary: m.primary, mode: m.mode || null, position: m.position || null }));
  ed = {
    orig: p ? p.name : null,
    display: p ? p.display : null,
    mode: !p ? "select" : p.selection ? "select" : p.display ? "keep" : "none",
    sel,
    audioOn: !!(p && p.audio),
    playback: p && p.audio && p.audio.playback ? p.audio.playback.id : "",
    recording: p && p.audio && p.audio.recording ? p.audio.recording.id : "",
    hotkey: p && p.hotkey ? p.hotkey : "",
  };
  $("ed-title").textContent = p ? t("editTitle", p.name) : t("newProfile");
  $("ed-name").value = p ? p.name : "";
  $("keep-row").hidden = !ed.display;
  renderEditor();
  $("editor").showModal();
  if (!p) $("ed-name").focus();
}

function closeEditor() {
  ed = null;
  if ($("editor").open) $("editor").close();
}

/* Resolution / refresh dropdown. Only modes seen while the monitor was on are
   known; a monitor never seen active offers "Auto" only. */
function modeSelect(id, chosen) {
  const known = (status.modes.find((m) => m.id === id) || { modes: [] }).modes;
  const list = chosen && !known.some((d) => modeKey(d) === modeKey(chosen)) ? [chosen, ...known] : known;
  const opts = list
    .map((d) => `<option value="${modeKey(d)}" ${chosen && modeKey(chosen) === modeKey(d) ? "selected" : ""}>${modeLabel(d)}</option>`)
    .join("");
  const hint = known.length ? "" : ` title="${esc(t("modesHint"))}"`;
  return `<select class="mon-mode"${hint}><option value="">${t("autoMode")}</option>${opts}</select>`;
}

function renderEditor() {
  document.querySelectorAll('input[name="dmode"]').forEach((r) => (r.checked = r.value === ed.mode));
  $("ed-audio-on").checked = ed.audioOn;
  $("ed-hotkey").value = ed.hotkey;

  // connected monitors + chosen ones that are not connected right now
  const list = status.available.map((m) => ({ id: m.id, name: m.name, active: m.active, connected: true }));
  Object.entries(ed.sel).forEach(([id, m]) => {
    if (!list.some((x) => x.id === id)) list.push({ id, name: m.name, active: false, connected: false });
  });
  $("ed-monitors").innerHTML =
    ed.mode !== "select"
      ? ""
      : list
          .map((m) => {
            const on = !!ed.sel[m.id];
            const badge = !m.connected ? `<span class="badge warn">${t("notConnected")}</span>` : m.active ? `<span class="badge">${t("onNow")}</span>` : `<span class="badge">${t("connected")}</span>`;
            return `<div class="mon-pick" data-id="${esc(m.id)}" data-name="${esc(m.name)}">
              <label class="check grow"><input type="checkbox" class="mon-on" ${on ? "checked" : ""}> <b>${esc(m.name)}</b>${badge}</label>
              ${on ? `<label class="check"><input type="radio" name="primary" class="mon-primary" ${ed.sel[m.id].primary ? "checked" : ""}> ${t("primaryCap")}</label>${modeSelect(m.id, ed.sel[m.id].mode)}` : ""}
            </div>`;
          })
          .join("") || `<div class="hint">${t("noMonitors")}</div>`;
  renderArrangement();

  const opts = (devs, selected) => {
    const known = devs.some((d) => d.id === selected);
    return (
      `<option value="">${t("dontChange")}</option>` +
      (selected && !known ? `<option value="${esc(selected)}" selected>(${t("notConnectedDev")}) ${esc(selected.slice(-12))}</option>` : "") +
      devs.map((d) => `<option value="${esc(d.id)}" ${d.id === selected ? "selected" : ""}>${esc(d.name)}${d.is_default ? ` (${t("current")})` : ""}</option>`).join("")
    );
  };
  $("ed-audio").innerHTML = ed.audioOn
    ? `<label class="field">${t("playback")} <select id="ed-pb">${opts(status.playback, ed.playback)}</select></label>
       <label class="field">${t("recording")} <select id="ed-rc">${opts(status.recording, ed.recording)}</select></label>`
    : "";
}

function pick(devs, id) {
  if (!id) return null;
  const d = devs.find((x) => x.id === id);
  return { id, name: d ? d.name : id };
}

document.querySelectorAll('input[name="dmode"]').forEach((r) =>
  r.addEventListener("change", () => {
    ed.mode = r.value;
    renderEditor();
  })
);

$("ed-audio-on").addEventListener("change", (e) => {
  ed.audioOn = e.target.checked;
  if (ed.audioOn && !ed.playback && !ed.recording) {
    ed.playback = (status.playback.find((d) => d.is_default) || {}).id || "";
    ed.recording = (status.recording.find((d) => d.is_default) || {}).id || "";
  }
  renderEditor();
});

$("ed-audio").addEventListener("change", (e) => {
  if (e.target.id === "ed-pb") ed.playback = e.target.value;
  if (e.target.id === "ed-rc") ed.recording = e.target.value;
});

$("ed-monitors").addEventListener("change", (e) => {
  const row = e.target.closest(".mon-pick");
  if (!row) return;
  const id = row.dataset.id;
  if (e.target.classList.contains("mon-on")) {
    if (e.target.checked) ed.sel[id] = { name: row.dataset.name, primary: false, mode: null, position: null };
    else delete ed.sel[id];
  } else if (e.target.classList.contains("mon-mode")) {
    const v = e.target.value;
    if (!v) ed.sel[id].mode = null;
    else {
      const [size, hz] = v.split("@");
      const [width, height] = size.split("x").map(Number);
      ed.sel[id].mode = { width, height, refresh_hz: Number(hz) };
    }
    return;
  } else if (e.target.classList.contains("mon-primary")) {
    Object.values(ed.sel).forEach((m) => (m.primary = false));
    ed.sel[id].primary = true;
    rebaseArrangement();
  }
  const ids = Object.keys(ed.sel);
  if (ids.length && !ids.some((k) => ed.sel[k].primary)) ed.sel[ids[0]].primary = true;
  renderEditor();
});

/* ---------- arrangement (where the chosen monitors sit on the desktop) ---------- */
const chosen = () => Object.entries(ed.sel);
/* Saved only when every chosen monitor has a position (the primary may lack one: it is the origin). */
function hasArrangement() {
  const c = chosen();
  return c.length >= 2 && c.every(([, m]) => m.position || m.primary);
}
/* Positions are relative to the primary monitor, which sits at (0,0). */
function rebaseArrangement() {
  const prim = chosen().find(([, m]) => m.primary);
  if (!prim || !hasArrangement()) return;
  const o = prim[1].position || { x: 0, y: 0 };
  chosen().forEach(([, m]) => {
    const p = m.position || { x: 0, y: 0 };
    m.position = { x: p.x - o.x, y: p.y - o.y };
  });
}
function renderArrangement() {
  const show = ed.mode === "select" && chosen().length >= 2;
  $("ed-arr").hidden = !show;
  if (show) $("ed-arr-state").textContent = hasArrangement() ? t("arrSaved") : t("arrAuto");
}
$("ed-arr-use").addEventListener("click", () => {
  const now = chosen().map(([id]) => status.monitors.find((m) => m.id === id));
  if (now.some((m) => !m)) return toast(t("arrNeedOn"), "err");
  chosen().forEach(([, m], i) => (m.position = { x: now[i].x, y: now[i].y }));
  rebaseArrangement();
  renderArrangement();
  toast(t("arrCopied"), "ok");
});

/* shortcut capture: needs at least one modifier */
const KEYNAMES = { Space: "Space", ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right", Enter: "Enter", Tab: "Tab", Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown", Insert: "Insert", Delete: "Delete" };
function keyName(e) {
  if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3);
  if (/^Digit[0-9]$/.test(e.code)) return e.code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(e.code)) return e.code;
  if (/^Numpad[0-9]$/.test(e.code)) return "Num" + e.code.slice(6);
  return KEYNAMES[e.code] || null;
}
$("ed-hotkey").addEventListener("keydown", (e) => {
  if (e.key === "Escape") return; // let the dialog close
  e.preventDefault();
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
  if (e.key === "Backspace") {
    ed.hotkey = "";
    $("ed-hotkey").value = "";
    return;
  }
  const k = keyName(e);
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  if (!k) return toast(t("badKey"), "err");
  if (!mods.length) return toast(t("needMod"), "err");
  ed.hotkey = [...mods, k].join("+");
  $("ed-hotkey").value = ed.hotkey;
  toast("");
});
$("ed-hotkey-clear").addEventListener("click", () => {
  ed.hotkey = "";
  $("ed-hotkey").value = "";
});

$("ed-cancel").addEventListener("click", closeEditor);
$("editor").addEventListener("cancel", () => (ed = null));

$("ed-save").addEventListener("click", async () => {
  const name = $("ed-name").value.trim();
  if (!name) return toast(t("needName"), "err");
  let selection = null;
  let display = null;
  if (ed.mode === "select") {
    rebaseArrangement();
    const keepPos = hasArrangement();
    const monitors = Object.entries(ed.sel).map(([id, m]) => ({ id, name: m.name, primary: m.primary, mode: m.mode || null, position: keepPos ? m.position : null }));
    if (!monitors.length) return toast(t("needMonitor"), "err");
    selection = { monitors };
  } else if (ed.mode === "keep") display = ed.display;
  const audio = ed.audioOn ? { playback: pick(status.playback, ed.playback), recording: pick(status.recording, ed.recording) } : null;
  const profile = { name, display, selection, audio, hotkey: ed.hotkey || null };
  const warns = await guarded(() => invoke("save_edited", { oldName: ed.orig, profile }));
  if (!warns) return;
  closeEditor();
  await refresh();
  if (warns.length) toast(warns.join(" · "), "err");
  else toast(t("saved", name), "ok");
});

/* ---------- popovers (settings gear, per-profile "more") ---------- */
function closePopovers(except) {
  document.querySelectorAll(".popover").forEach((p) => {
    if (p !== except) p.hidden = true;
  });
}
document.addEventListener("click", (e) => {
  const btn = e.target.closest("#btn-gear, .act-more");
  const inside = e.target.closest(".popover");
  if (btn) {
    const pop = btn.parentElement.querySelector(".popover");
    closePopovers(pop);
    pop.hidden = !pop.hidden;
  } else if (!inside) closePopovers();
});
document.addEventListener("keydown", (e) => e.key === "Escape" && closePopovers());

/* ---------- header + sidebar actions ---------- */
$("btn-new").addEventListener("click", () => openEditor(null));

/* Re-enumerate monitors and audio devices; keeps whatever is being edited. */
async function rescan() {
  const st = await guarded(() => invoke("status"));
  if (!st) return;
  status = st;
  renderCurrent();
  if (ed) renderEditor();
  toast(t("found", st.available.length, st.playback.length, st.recording.length), "ok");
}
$("btn-rescan").addEventListener("click", rescan);
$("ed-rescan").addEventListener("click", rescan);
$("btn-winsettings").addEventListener("click", () => guarded(() => invoke("open_display_settings")));

$("btn-capture").addEventListener("click", async () => {
  const r = await ask({
    title: t("captureTitle"),
    message: t("captureMsg"),
    input: "",
    check: t("captureAudio"),
    ok: t("save"),
  });
  if (!r) return;
  const done = await guarded(() => invoke("save_profile", { name: r.value, withAudio: r.checked }));
  if (done !== undefined) {
    await refresh();
    toast(t("saved", r.value), "ok");
  }
});

/* ---------- profile cards ---------- */
$("profiles").addEventListener("click", async (e) => {
  const btn = e.target.closest("button");
  const card = e.target.closest(".profile");
  if (!btn || !card) return;
  const p = profiles[+card.dataset.i];
  if (btn.classList.contains("act-edit")) openEditor(p);
  else if (btn.classList.contains("act-recapture")) {
    closePopovers();
    const now = status.monitors.map((m) => `${m.name}  ${m.width}×${m.height} @${m.refresh_hz}Hz`).join("\n");
    const ok = await ask({
      title: t("updateTitle", p.name),
      message: t("updateMsg", now),
      ok: t("updateBtn"),
    });
    if (ok) {
      if ((await guarded(() => invoke("recapture_profile", { name: p.name }))) !== undefined) toast(t("updated", p.name), "ok");
      await refresh();
    }
  } else if (btn.classList.contains("act-delete")) {
    if (await ask({ title: t("deleteTitle", p.name), message: t("deleteMsg"), ok: t("delete"), danger: true })) {
      await guarded(() => invoke("delete_profile", { name: p.name }));
      await refresh();
    }
  } else if (btn.classList.contains("act-apply")) {
    toast(t("applying", p.name));
    btn.disabled = true;
    const res = await guarded(() => invoke("apply_profile", { name: p.name }));
    btn.disabled = false;
    if (res) toast(res.message, res.warning ? "err" : "ok");
    await refresh();
  }
});

/* applied from the tray or a shortcut */
window.__TAURI__.event.listen("applied", async (ev) => {
  toast(ev.payload.message, ev.payload.warning ? "err" : "ok");
  if (!ed) await refresh();
});

/* ---------- settings (gear) ---------- */
invoke("get_autostart").then((v) => ($("autostart").checked = v)).catch(() => {});
$("autostart").addEventListener("change", (e) => {
  invoke("set_autostart", { enabled: e.target.checked }).catch((err) => {
    toast(String(err), "err");
    e.target.checked = !e.target.checked;
  });
});
invoke("get_settings").then((s) => {
  $("show-on-launch").checked = s.show_on_launch;
  $("notifications").checked = s.notifications;
  $("auto-update").checked = s.auto_update;
});
function saveSettings() {
  const settings = { show_on_launch: $("show-on-launch").checked, notifications: $("notifications").checked, auto_update: $("auto-update").checked };
  guarded(() => invoke("set_settings", { settings }));
}
$("show-on-launch").addEventListener("change", saveSettings);
$("notifications").addEventListener("change", saveSettings);
$("auto-update").addEventListener("change", saveSettings);

/* ---------- updates ---------- */
$("btn-update").addEventListener("click", async () => {
  const btn = $("btn-update");
  btn.disabled = true;
  toast(t("checking"));
  const info = await guarded(() => invoke("check_update"));
  btn.disabled = false;
  if (!info) return;
  $("app-version").textContent = t("version", info.current);
  if (!info.available) return toast(t("upToDate", info.current), "ok");
  closePopovers();
  toast(t("updateFound", info.available), "ok");
  const notes = info.notes ? `\n\n${info.notes.trim().slice(0, 600)}` : "";
  if (await ask({ title: "Display Switcher", message: t("updateAsk", info.available, info.current, notes), ok: t("install") })) {
    toast(t("installing", info.available));
    await guarded(() => invoke("install_update"));
  }
});

(async () => {
  LANG = (await invoke("get_lang").catch(() => "en")) || "en";
  translatePage();
  invoke("app_version").then((v) => ($("app-version").textContent = t("version", v)));
  paintIcons();
  refresh();
})();
