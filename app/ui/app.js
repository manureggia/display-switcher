const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const esc = (t) => String(t).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

let status = null;
let profiles = [];
let ed = null; // editor state

function toast(msg, cls = "") {
  const t = $("toast");
  t.textContent = msg;
  t.className = cls;
  clearTimeout(toast.h);
  if (msg) toast.h = setTimeout(() => (t.textContent = ""), 8000);
}

async function guarded(fn) {
  try {
    return await fn();
  } catch (e) {
    toast(String(e), "err");
  }
}

function monLine(m) {
  return `<span class="mon"><b>${esc(m.name)}</b>${m.primary ? " (primary)" : ""}${m.width ? ` ${m.width}×${m.height} @${m.refresh_hz}Hz` : ""}</span>`;
}

function defName(list) {
  return (list.find((d) => d.is_default) || {}).name || "—";
}

function renderCurrent() {
  $("current").innerHTML =
    status.monitors.map((m) => `<div class="mon">${monLine(m)}</div>`).join("") +
    `<div class="meta">Playback: <b>${esc(defName(status.playback))}</b> · Recording: <b>${esc(defName(status.recording))}</b></div>`;
}

function profileCard(p, i) {
  const audio = p.audio
    ? `${p.audio.playback ? esc(p.audio.playback.name) : "playback unchanged"}${p.audio.recording ? " / " + esc(p.audio.recording.name) : ""}`
    : "not managed";
  const kind = p.selection ? "chosen monitors" : p.display ? "saved layout" : "no display change";
  const names = (p.selection ? p.selection.monitors : p.display ? p.display.monitors : [])
    .map((m) => {
      // chosen monitors show their chosen mode; captured ones the saved size
      const d = p.selection ? m.mode && modeLabel(m.mode) : m.width ? `${m.width}×${m.height} @${m.refresh_hz}Hz` : "";
      return esc(m.name) + (d ? ` ${d}` : "");
    })
    .join(", ");
  return `<div class="profile" data-i="${i}">
    <div class="row">
      <strong class="grow">${esc(p.name)}</strong>
      ${p.hotkey ? `<span class="badge">${esc(p.hotkey)}</span>` : ""}
      <button class="primary act-apply">Apply</button>
      <button class="act-edit">Edit</button>
      <button class="act-recapture" title="Replace this profile's displays with what is on right now">Update from current</button>
      <button class="danger act-delete">Delete</button>
    </div>
    <div class="meta">Displays (${kind}): <b>${names || "—"}</b></div>
    <div class="meta">Audio: <b>${audio}</b></div>
  </div>`;
}

function renderList() {
  $("profiles").innerHTML = profiles.length
    ? profiles.map(profileCard).join("")
    : '<div class="empty">No profiles yet. Click “+ New profile” to choose monitors and audio, or “Save current setup…”.</div>';
}

async function refresh() {
  const st = await guarded(() => invoke("status"));
  if (!st) return;
  status = st;
  profiles = (await guarded(() => invoke("list_profiles"))) || [];
  renderCurrent();
  renderList();
}

/* ---------- editor ---------- */

function openEditor(p) {
  const sel = {};
  if (p && p.selection) p.selection.monitors.forEach((m) => (sel[m.id] = { name: m.name, primary: m.primary, mode: m.mode || null }));
  else if (!p) status.monitors.length; // new profile starts empty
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
  $("ed-title").textContent = p ? `Edit “${p.name}”` : "New profile";
  $("ed-name").value = p ? p.name : "";
  $("keep-row").hidden = !ed.display;
  $("list-view").hidden = true;
  $("editor").hidden = false;
  renderEditor();
}

const modeKey = (d) => `${d.width}x${d.height}@${d.refresh_hz}`;
const modeLabel = (d) => `${d.width}×${d.height} @${d.refresh_hz}Hz`;

/* Resolution / refresh dropdown. Only modes seen while the monitor was on are
   known; a monitor never seen active offers "Auto" only. */
function modeSelect(id, chosen) {
  const known = (status.modes.find((m) => m.id === id) || { modes: [] }).modes;
  const list = chosen && !known.some((d) => modeKey(d) === modeKey(chosen)) ? [chosen, ...known] : known;
  const opts = list
    .map((d) => `<option value="${modeKey(d)}" ${chosen && modeKey(chosen) === modeKey(d) ? "selected" : ""}>${modeLabel(d)}</option>`)
    .join("");
  const hint = known.length ? "" : ' title="Modes can only be listed while the monitor is on. Switch to it once, then press Rescan."';
  return `<select class="mon-mode"${hint}><option value="">Auto (Windows picks)</option>${opts}</select>`;
}

function renderEditor() {
  document.querySelectorAll('input[name="dmode"]').forEach((r) => (r.checked = r.value === ed.mode));
  $("ed-audio-on").checked = ed.audioOn;
  $("ed-hotkey").value = ed.hotkey;

  // monitors: connected ones + selected ones that are not connected right now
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
            return `<div class="mon-pick" data-id="${esc(m.id)}" data-name="${esc(m.name)}">
              <label class="check grow"><input type="checkbox" class="mon-on" ${on ? "checked" : ""}> <b>${esc(m.name)}</b>
                ${m.connected ? (m.active ? '<span class="badge">on now</span>' : '<span class="badge">connected</span>') : '<span class="badge warn">not connected</span>'}</label>
              <label class="check"><input type="radio" name="primary" class="mon-primary" ${on && ed.sel[m.id].primary ? "checked" : ""} ${on ? "" : "disabled"}> Primary</label>
              ${on ? modeSelect(m.id, ed.sel[m.id].mode) : ""}
            </div>`;
          })
          .join("") || '<div class="empty">No monitors found.</div>';

  const opts = (devs, selected) => {
    const known = devs.some((d) => d.id === selected);
    return (
      `<option value="">Don't change</option>` +
      (selected && !known ? `<option value="${esc(selected)}" selected>(not connected) ${esc(selected.slice(-12))}</option>` : "") +
      devs.map((d) => `<option value="${esc(d.id)}" ${d.id === selected ? "selected" : ""}>${esc(d.name)}${d.is_default ? " (current default)" : ""}</option>`).join("")
    );
  };
  $("ed-audio").innerHTML = ed.audioOn
    ? `<label class="field">Playback <select id="ed-pb">${opts(status.playback, ed.playback)}</select></label>
       <label class="field">Recording <select id="ed-rc">${opts(status.recording, ed.recording)}</select></label>`
    : "";
}

function pick(devs, id) {
  if (!id) return null;
  const d = devs.find((x) => x.id === id);
  return { id, name: d ? d.name : id };
}

function closeEditor() {
  ed = null;
  $("editor").hidden = true;
  $("list-view").hidden = false;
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
    if (e.target.checked) ed.sel[id] = { name: row.dataset.name, primary: false, mode: null };
    else delete ed.sel[id];
  } else if (e.target.classList.contains("mon-mode")) {
    const v = e.target.value;
    if (!v) ed.sel[id].mode = null;
    else {
      const [size, hz] = v.split("@");
      const [width, height] = size.split("x").map(Number);
      ed.sel[id].mode = { width, height, refresh_hz: Number(hz) };
    }
    return; // no need to re-render
  } else if (e.target.classList.contains("mon-primary")) {
    Object.values(ed.sel).forEach((m) => (m.primary = false));
    ed.sel[id].primary = true;
  }
  const ids = Object.keys(ed.sel);
  if (ids.length && !ids.some((k) => ed.sel[k].primary)) ed.sel[ids[0]].primary = true;
  renderEditor();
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
  e.preventDefault();
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
  if (e.key === "Escape" || e.key === "Backspace") {
    ed.hotkey = "";
    $("ed-hotkey").value = "";
    return;
  }
  const k = keyName(e);
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  if (!k) return toast("That key can't be used in a shortcut", "err");
  if (!mods.length) return toast("Hold Ctrl, Alt, Shift or Win together with the key", "err");
  ed.hotkey = [...mods, k].join("+");
  $("ed-hotkey").value = ed.hotkey;
  toast("");
});
$("ed-hotkey-clear").addEventListener("click", () => {
  ed.hotkey = "";
  $("ed-hotkey").value = "";
});

$("ed-cancel").addEventListener("click", closeEditor);

$("ed-save").addEventListener("click", async () => {
  const name = $("ed-name").value.trim();
  if (!name) return toast("Give the profile a name", "err");
  let selection = null;
  let display = null;
  if (ed.mode === "select") {
    const monitors = Object.entries(ed.sel).map(([id, m]) => ({ id, name: m.name, primary: m.primary, mode: m.mode || null }));
    if (!monitors.length) return toast("Choose at least one monitor", "err");
    selection = { monitors };
  } else if (ed.mode === "keep") display = ed.display;
  const audio = ed.audioOn ? { playback: pick(status.playback, ed.playback), recording: pick(status.recording, ed.recording) } : null;
  const profile = { name, display, selection, audio, hotkey: ed.hotkey || null };
  const warns = await guarded(() => invoke("save_edited", { oldName: ed.orig, profile }));
  if (!warns) return;
  closeEditor();
  await refresh();
  if (warns.length) toast(warns.join(" · "), "err");
  else toast(`Saved “${name}”`, "ok");
});

/* ---------- list actions ---------- */

$("btn-new").addEventListener("click", () => openEditor(null));

/* Re-enumerate monitors and audio devices; keeps whatever is being edited. */
async function rescan() {
  const st = await guarded(() => invoke("status"));
  if (!st) return;
  status = st;
  renderCurrent();
  if (ed) renderEditor();
  toast(`Found ${st.playback.length} playback and ${st.recording.length} recording devices, ${st.available.length} monitors`, "ok");
}
$("btn-rescan").addEventListener("click", rescan);
$("btn-winsettings").addEventListener("click", () => guarded(() => invoke("open_display_settings")));
$("ed-rescan").addEventListener("click", rescan);

$("btn-capture").addEventListener("click", async () => {
  const name = prompt("Name for the current setup", "");
  if (!name || !name.trim()) return;
  const withAudio = confirm("Also store the current default audio devices?\nOK = yes, Cancel = leave audio alone");
  if ((await guarded(() => invoke("save_profile", { name, withAudio }))) !== undefined) {
    await refresh();
    toast(`Saved “${name.trim()}”`, "ok");
  }
});

$("profiles").addEventListener("click", async (e) => {
  const card = e.target.closest(".profile");
  if (!card || e.target.tagName !== "BUTTON") return;
  const p = profiles[+card.dataset.i];
  if (e.target.classList.contains("act-edit")) openEditor(p);
  else if (e.target.classList.contains("act-recapture")) {
    const now = status.monitors.map((m) => `${m.name} ${m.width}×${m.height} @${m.refresh_hz}Hz`).join("\n");
    if (confirm(`Replace the displays of “${p.name}” with the current setup?\n\n${now}\n\nAudio, shortcut and name stay as they are.`)) {
      if ((await guarded(() => invoke("recapture_profile", { name: p.name }))) !== undefined) toast(`Updated “${p.name}” from the current setup`, "ok");
      await refresh();
    }
  }
  else if (e.target.classList.contains("act-delete")) {
    if (confirm(`Delete profile “${p.name}”?`)) {
      await guarded(() => invoke("delete_profile", { name: p.name }));
      await refresh();
    }
  } else if (e.target.classList.contains("act-apply")) {
    toast(`Applying “${p.name}”…`);
    e.target.disabled = true;
    const msg = await guarded(() => invoke("apply_profile", { name: p.name }));
    e.target.disabled = false;
    if (msg) toast(msg, msg.includes("but:") ? "err" : "ok");
    await refresh();
  }
});

/* applied from the tray or a shortcut */
window.__TAURI__.event.listen("applied", async (ev) => {
  toast(ev.payload, /^Could not|^Gave up|but:/.test(ev.payload) ? "err" : "ok");
  if (!ed) await refresh();
});

invoke("get_autostart").then((v) => ($("autostart").checked = v)).catch(() => {});
$("autostart").addEventListener("change", (e) => {
  invoke("set_autostart", { enabled: e.target.checked }).catch((err) => {
    toast(String(err), "err");
    e.target.checked = !e.target.checked;
  });
});

refresh();

/* app settings */
let settings = { show_on_launch: true, notifications: true };
invoke("get_settings").then((s) => {
  settings = s;
  $("show-on-launch").checked = s.show_on_launch;
  $("notifications").checked = s.notifications;
});
function saveSettings() {
  settings = { show_on_launch: $("show-on-launch").checked, notifications: $("notifications").checked };
  guarded(() => invoke("set_settings", { settings }));
}
$("show-on-launch").addEventListener("change", saveSettings);
$("notifications").addEventListener("change", saveSettings);
