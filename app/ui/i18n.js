/* UI texts: [English, Italian]. The language is the Windows display language,
   reported by the backend (`get_lang`). `{0}`, `{1}` are replaced by values. */
const STRINGS = {
  /* header + settings */
  capture: ["Save current", "Salva attuale"],
  captureTip: ["Save what is on right now as a new profile", "Salva come nuovo profilo quello che è attivo adesso"],
  newProfile: ["New profile", "Nuovo profilo"],
  settings: ["Settings", "Impostazioni"],
  startWithWindows: ["Start with Windows", "Avvia con Windows"],
  inTheTray: ["in the tray", "nella tray"],
  openOnLaunch: ["Open this window when I start the app", "Apri questa finestra quando avvio l'app"],
  notifications: ["Show notifications", "Mostra le notifiche"],

  autoUpdate: ["Check and install updates automatically", "Controlla e installa gli aggiornamenti automaticamente"],
  checkUpdates: ["Check for updates", "Cerca aggiornamenti"],
  version: ["Version {0}", "Versione {0}"],
  checking: ["Checking for updates…", "Cerco aggiornamenti…"],
  upToDate: ["You have the latest version ({0})", "Hai già l'ultima versione ({0})"],
  updateFound: ["Version {0} is available", "È disponibile la versione {0}"],
  updateAsk: [
    "Version {0} is available (you have {1}).{2}\n\nInstall it now? The app will restart.",
    "È disponibile la versione {0} (hai la {1}).{2}\n\nVuoi installarla adesso? L'app si riavvierà.",
  ],
  install: ["Install", "Installa"],
  installing: ["Installing version {0}…", "Installo la versione {0}…"],

  /* right-hand panel */
  rightNow: ["Right now", "In questo momento"],
  rescan: ["Rescan", "Riscansiona"],
  rescanTip: ["Rescan monitors and audio devices", "Riscansiona monitor e dispositivi audio"],
  rescanTipTv: [
    "Rescan monitors and audio devices (e.g. after switching the TV on)",
    "Riscansiona monitor e dispositivi audio (ad esempio dopo aver acceso la TV)",
  ],
  winSettings: ["Windows display settings", "Impostazioni schermo di Windows"],
  winSettingsTip: [
    "Change resolution, refresh rate or arrangement in Windows, then use “Update from current setup” on a profile",
    "Cambia risoluzione, frequenza o disposizione in Windows, poi usa “Aggiorna con la configurazione attuale” su un profilo",
  ],
  primary: ["primary", "principale"],
  playback: ["Playback", "Riproduzione"],
  recording: ["Recording", "Registrazione"],

  /* profile cards */
  apply: ["Apply", "Applica"],
  edit: ["Edit", "Modifica"],
  delete: ["Delete", "Elimina"],
  more: ["More", "Altro"],
  update: ["Update from current setup", "Aggiorna con la configurazione attuale"],
  displaysUnchanged: ["Displays unchanged", "Schermi invariati"],
  audioUnchanged: ["Audio unchanged", "Audio invariato"],
  empty: [
    "No profiles yet.<br>Press <b>New profile</b> to choose monitors and audio, or <b>Save current</b> to keep what you have now.",
    "Ancora nessun profilo.<br>Premi <b>Nuovo profilo</b> per scegliere monitor e audio, oppure <b>Salva attuale</b> per tenere ciò che hai adesso.",
  ],

  /* editor */
  editTitle: ["Edit “{0}”", "Modifica “{0}”"],
  profile: ["Profile", "Profilo"],
  name: ["Name", "Nome"],
  namePh: ["e.g. Desk, TV", "es. Scrivania, TV"],
  displays: ["Displays", "Schermi"],
  modeSelect: ["Turn on only the monitors I choose", "Accendi solo i monitor che scelgo"],
  modeNone: ["Don't change displays", "Non cambiare gli schermi"],
  modeKeep: ["Restore the exact saved layout", "Ripristina esattamente il layout salvato"],
  notConnected: ["not connected", "non collegato"],
  onNow: ["on now", "acceso ora"],
  connected: ["connected", "collegato"],
  primaryCap: ["Primary", "Principale"],
  noMonitors: ["No monitors found.", "Nessun monitor trovato."],
  autoMode: ["Auto (Windows picks)", "Auto (decide Windows)"],
  modesHint: [
    "Modes can only be listed while the monitor is on. Switch to it once, then rescan.",
    "Le modalità si leggono solo a monitor acceso. Accendilo una volta, poi riscansiona.",
  ],
  arrSaved: ["Arrangement saved", "Disposizione salvata"],
  arrAuto: ["Arrangement: Windows decides", "Disposizione: decide Windows"],
  arrUse: ["Use current arrangement", "Usa la disposizione attuale"],
  arrUseTip: [
    "Copy where the chosen monitors sit on the desktop right now",
    "Copia dove sono posizionati adesso i monitor scelti sul desktop",
  ],
  arrNeedOn: [
    "To copy the arrangement, all chosen monitors must be on right now.",
    "Per copiare la disposizione, tutti i monitor scelti devono essere accesi adesso.",
  ],
  arrCopied: ["Arrangement copied from what is on now", "Disposizione copiata da quella attuale"],
  audio: ["Audio", "Audio"],
  optional: ["optional", "facoltativo"],
  audioOn: ["Switch default audio devices", "Cambia i dispositivi audio predefiniti"],
  audioHint: [
    "A device Windows doesn't list yet (a TV that just turned on) is fine: it is selected as soon as it appears.",
    "Va bene anche un dispositivo che Windows non elenca ancora (una TV appena accesa): viene selezionato appena compare.",
  ],
  dontChange: ["Don't change", "Non cambiare"],
  current: ["current", "attuale"],
  notConnectedDev: ["not connected", "non collegato"],
  shortcut: ["Keyboard shortcut", "Scorciatoia da tastiera"],
  shortcutPh: ["Click here, then press e.g. Ctrl+Alt+1", "Clicca qui, poi premi ad es. Ctrl+Alt+1"],
  clear: ["Clear", "Cancella"],
  cancel: ["Cancel", "Annulla"],
  saveProfile: ["Save profile", "Salva profilo"],
  badKey: ["That key can't be used in a shortcut", "Questo tasto non si può usare in una scorciatoia"],
  needMod: [
    "Hold Ctrl, Alt, Shift or Win together with the key",
    "Tieni premuto Ctrl, Alt, Maiusc o Win insieme al tasto",
  ],
  needName: ["Give the profile a name", "Dai un nome al profilo"],
  needMonitor: ["Choose at least one monitor", "Scegli almeno un monitor"],
  saved: ["Saved “{0}”", "Salvato “{0}”"],
  updated: ["Updated “{0}”", "Aggiornato “{0}”"],

  /* actions */
  found: [
    "Found {0} monitors, {1} playback and {2} recording devices",
    "Trovati {0} monitor, {1} dispositivi di riproduzione e {2} di registrazione",
  ],
  captureTitle: ["Save current setup", "Salva la configurazione attuale"],
  captureMsg: [
    "Saves the monitors, resolutions and arrangement you have right now.",
    "Salva monitor, risoluzioni e disposizione che hai adesso.",
  ],
  captureAudio: ["Also remember the current default audio devices", "Ricorda anche i dispositivi audio predefiniti attuali"],
  save: ["Save", "Salva"],
  updateTitle: ["Update “{0}”?", "Aggiornare “{0}”?"],
  updateMsg: [
    "Its displays will be replaced by what is on right now:\n\n{0}\n\nAudio, shortcut and name stay as they are.",
    "Gli schermi del profilo saranno sostituiti da quelli attivi adesso:\n\n{0}\n\nAudio, scorciatoia e nome restano invariati.",
  ],
  updateBtn: ["Update", "Aggiorna"],
  deleteTitle: ["Delete “{0}”?", "Eliminare “{0}”?"],
  deleteMsg: ["This cannot be undone.", "Non si può annullare."],
  applying: ["Applying “{0}”…", "Applico “{0}”…"],
  ok: ["OK", "OK"],
};

let LANG = "en";
const t = (key, ...vals) => {
  const e = STRINGS[key];
  const s = e ? e[LANG === "it" ? 1 : 0] : key;
  return s.replace(/\{(\d+)\}/g, (_, i) => vals[+i]);
};

/* Fill every element marked data-i18n (text/HTML), data-i18n-title or data-i18n-ph. */
function translatePage() {
  document.documentElement.lang = LANG;
  document.querySelectorAll("[data-i18n]").forEach((el) => (el.innerHTML = t(el.dataset.i18n)));
  document.querySelectorAll("[data-i18n-title]").forEach((el) => {
    el.title = t(el.dataset.i18nTitle);
    if (el.hasAttribute("aria-label")) el.setAttribute("aria-label", el.title);
  });
  document.querySelectorAll("[data-i18n-ph]").forEach((el) => (el.placeholder = t(el.dataset.i18nPh)));
}
