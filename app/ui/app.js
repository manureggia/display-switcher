const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const esc = (t) => String(t).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

let status = null;

function toast(msg, cls = "") {
  const t = $("toast");
  t.textContent = msg;
  t.className = cls;
  clearTimeout(toast.h);
  if (msg) toast.h = setTimeout(() => (t.textContent = ""), 6000);
}

async function run(fn, okMsg) {
  document.querySelectorAll("button").forEach((b) => (b.disabled = true));
  try {
    const r = await fn();
    if (okMsg) toast(okMsg, "ok");
    return r;
  } catch (e) {
    toast(String(e), "err");
  } finally {
    await refresh();
  }
}

function monitorsHtml(list) {
  return list
    .map((m) => `<div class="mon"><b>${esc(m.name)}</b>${m.primary ? " (primary)" : ""} — ${m.width}×${m.height} @ ${m.refresh_hz}Hz</div>`)
    .join("");
}

function currentHtml() {
  const def = (l) => (l.find((d) => d.is_default) || {}).name || "—";
  return (
    monitorsHtml(status.monitors) +
    `<div class="dev">Playback: <b>${esc(def(status.playback))}</b> · Recording: <b>${esc(def(status.recording))}</b></div>`
  );
}

function selectHtml(devices, selectedId, cls) {
  const known = devices.some((d) => d.id === selectedId);
  const opts = devices.map((d) => `<option value="${esc(d.id)}" ${d.id === selectedId ? "selected" : ""}>${esc(d.name)}</option>`);
  if (selectedId && !known) opts.unshift(`<option value="${esc(selectedId)}" selected>(not connected) ${esc(selectedId.slice(-12))}</option>`);
  return `<select class="${cls}"><option value="">Don't change</option>${opts.join("")}</select>`;
}

function profileHtml(p, i) {
  const a = p.audio;
  const pb = a && a.playback ? a.playback.id : "";
  const rc = a && a.recording ? a.recording.id : "";
  return `<div class="profile" data-i="${i}">
    <div class="row">
      <strong class="grow">${esc(p.name)}</strong>
      <button class="primary act-apply">Apply</button>
      <button class="act-rename">Rename</button>
      <button class="danger act-delete">Delete</button>
    </div>
    <div>${monitorsHtml(p.display.monitors)}</div>
    <div class="audio">
      <label class="check"><input type="checkbox" class="audio-on" ${a ? "checked" : ""}> Switch audio devices with this profile (optional)</label>
      ${a ? `<label><span class="lbl">Playback</span>${selectHtml(status.playback, pb, "sel-pb")}</label>
             <label><span class="lbl">Recording</span>${selectHtml(status.recording, rc, "sel-rc")}</label>` : ""}
    </div>
  </div>`;
}

let profiles = [];

function pick(devices, id) {
  if (!id) return null;
  const d = devices.find((x) => x.id === id);
  return { id, name: d ? d.name : id };
}

function audioFromCard(card) {
  return {
    playback: pick(status.playback, card.querySelector(".sel-pb").value),
    recording: pick(status.recording, card.querySelector(".sel-rc").value),
  };
}

async function refresh() {
  status = await invoke("status").catch((e) => (toast(String(e), "err"), null));
  profiles = await invoke("list_profiles").catch(() => []);
  if (!status) return;
  $("current").innerHTML = currentHtml();
  $("profiles").innerHTML = profiles.length ? profiles.map(profileHtml).join("") : '<div class="empty">No profiles yet. Arrange your displays in Windows, then save them above.</div>';
  document.querySelectorAll("button").forEach((b) => (b.disabled = false));
}

$("save-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const name = $("new-name").value.trim();
  if (!name) return;
  run(async () => {
    await invoke("save_profile", { name, withAudio: $("new-audio").checked });
    $("new-name").value = "";
  }, `Saved “${name}”`);
});

$("profiles").addEventListener("click", (e) => {
  const card = e.target.closest(".profile");
  if (!card || e.target.tagName !== "BUTTON") return;
  const p = profiles[+card.dataset.i];
  if (e.target.classList.contains("act-apply")) {
    toast(`Applying “${p.name}”…`);
    run(async () => {
      const warns = await invoke("apply_profile", { name: p.name });
      if (warns.length) toast(`Applied, but: ${warns.join("; ")}`, "err");
      else toast(`Applied “${p.name}”`, "ok");
    });
  } else if (e.target.classList.contains("act-delete")) {
    if (confirm(`Delete profile “${p.name}”?`)) run(() => invoke("delete_profile", { name: p.name }), "Deleted");
  } else if (e.target.classList.contains("act-rename")) {
    const n = prompt("New name", p.name);
    if (n && n.trim()) run(() => invoke("rename_profile", { old: p.name, new: n }), "Renamed");
  }
});

$("profiles").addEventListener("change", (e) => {
  const card = e.target.closest(".profile");
  if (!card) return;
  const p = profiles[+card.dataset.i];
  if (e.target.classList.contains("audio-on")) {
    // Enabling starts from the current defaults; disabling removes audio from the profile.
    const audio = e.target.checked
      ? { playback: pick(status.playback, (status.playback.find((d) => d.is_default) || {}).id),
          recording: pick(status.recording, (status.recording.find((d) => d.is_default) || {}).id) }
      : null;
    run(() => invoke("set_profile_audio", { name: p.name, audio }));
  } else if (e.target.tagName === "SELECT") {
    run(() => invoke("set_profile_audio", { name: p.name, audio: audioFromCard(card) }), "Audio updated");
  }
});

refresh();

invoke("get_autostart").then((v) => ($("autostart").checked = v)).catch(() => {});
$("autostart").addEventListener("change", (e) => {
  invoke("set_autostart", { enabled: e.target.checked }).catch((err) => {
    toast(String(err), "err");
    e.target.checked = !e.target.checked;
  });
});
