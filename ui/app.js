// Kaapi settings window. Panes and behaviour follow Hex (anomalyco/hex): General, History, Meetings,
// Vocabulary, Languages, Shortcuts, About; ⌘K / Ctrl+K searches every setting; lists select on press;
// destructive actions take two steps; text fields save when typing pauses.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

let state = null;
const progress = {};          // pack -> 0..1 while downloading
let capturing = null;         // null | 'dictate' | 'paste_last'
let heldKeys = '';
let pane = 'general';
let histSel = null, histEditing = false, histQuery = '';

function el(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v === undefined || v === null) continue;
    if (k === 'class') e.className = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k.startsWith('aria-') || k.startsWith('data-') || k === 'role') e.setAttribute(k, v);
    else e[k] = v;
  }
  for (const k of kids.flat()) if (k !== null && k !== undefined && k !== false) e.append(k);
  return e;
}
const isMac = () => state && state.permissions.platform === 'macos';

async function refresh() {
  state = await invoke('get_state');
  render();
}
async function save(patch) {
  try { state = await invoke('save_settings', { settings: { ...state.settings, ...patch } }); }
  catch (e) { toast(String(e), true); }
  render();
}

// ---- toast + confirm --------------------------------------------------------------------------------
let toastTimer = 0;
function toast(msg, bad = false) {
  const t = $('toast'); t.textContent = msg; t.classList.toggle('bad', bad); t.classList.remove('hidden');
  clearTimeout(toastTimer); toastTimer = setTimeout(() => t.classList.add('hidden'), bad ? 4000 : 1600);
}
function confirmDanger(title, text, yes = 'Delete') {
  return new Promise((resolve) => {
    $('confirmTitle').textContent = title; $('confirmText').textContent = text; $('confirmYes').textContent = yes;
    $('confirm').classList.remove('hidden');
    const done = (v) => { $('confirm').classList.add('hidden'); $('confirmYes').onclick = $('confirmNo').onclick = null; resolve(v); };
    $('confirmYes').onclick = () => done(true); $('confirmNo').onclick = () => done(false);
    $('confirmNo').focus();
  });
}

// ---- navigation -------------------------------------------------------------------------------------
const PANES = ['general', 'history', 'meetings', 'vocabulary', 'languages', 'shortcuts', 'about'];
function go(name, focusId) {
  pane = name;
  for (const p of PANES) $('pane-' + p).classList.toggle('hidden', p !== name);
  document.querySelectorAll('#nav [data-pane]').forEach((b) => b.setAttribute('aria-selected', String(b.dataset.pane === name)));
  if (name === 'meetings' && window.loadMeetings) window.loadMeetings();
  render();
  if (focusId) {
    const t = document.getElementById(focusId) || document.querySelector(`[data-find][id="${focusId}"]`);
    if (t) { const row = t.closest('.row') || t; row.scrollIntoView({ block: 'center' }); row.classList.remove('flash'); void row.offsetWidth; row.classList.add('flash'); }
  }
}
document.querySelectorAll('#nav [data-pane]').forEach((b) => b.addEventListener('mousedown', () => go(b.dataset.pane)));
document.querySelectorAll('#nav [data-pane]').forEach((b) => b.addEventListener('keydown', (e) => {
  const i = PANES.indexOf(b.dataset.pane);
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault();
    const n = PANES[(i + (e.key === 'ArrowDown' ? 1 : PANES.length - 1)) % PANES.length];
    go(n); document.querySelector(`#nav [data-pane="${n}"]`).focus();
  }
}));
document.addEventListener('click', (e) => {
  const u = e.target.closest('[data-url]'); if (u) invoke('open_url', { url: u.dataset.url });
  const g = e.target.closest('[data-go]'); if (g) go(g.dataset.go);
  if (!e.target.closest('.menu-wrap')) document.querySelectorAll('.menu').forEach((m) => m.classList.add('hidden'));
  if (!e.target.closest('.search') && !e.target.closest('#results')) $('results').classList.add('hidden');
});

// ---- search settings (⌘K / Ctrl+K), like Hex ------------------------------------------------------------
function searchIndex() {
  const out = [];
  document.querySelectorAll('[data-find]').forEach((row) => {
    const paneEl = row.closest('.pane'); if (!paneEl) return;
    const title = (row.querySelector('.title') || {}).textContent || '';
    const desc = (row.querySelector('.desc') || {}).textContent || '';
    if (!row.id) row.id = 'f-' + Math.random().toString(36).slice(2, 8);
    out.push({ pane: paneEl.id.replace('pane-', ''), id: row.id, title, hay: (title + ' ' + desc + ' ' + row.dataset.find).toLowerCase() });
  });
  for (const p of PANES) out.push({ pane: p, id: null, title: p[0].toUpperCase() + p.slice(1), hay: p });
  return out;
}
let resultSel = 0;
function showResults() {
  const q = $('find').value.trim().toLowerCase();
  const box = $('results'); box.replaceChildren();
  if (!q) { box.classList.add('hidden'); return; }
  const hits = searchIndex().filter((r) => q.split(/\s+/).every((w) => r.hay.includes(w))).slice(0, 12);
  if (!hits.length) box.append(el('div', { class: 'none', textContent: `No settings match "${q}"` }));
  hits.forEach((h, i) => box.append(el('button', { class: i === resultSel ? 'on' : '', role: 'option',
    onclick: () => { go(h.pane, h.id); $('find').value = ''; box.classList.add('hidden'); } },
    h.title, el('small', { textContent: h.pane[0].toUpperCase() + h.pane.slice(1) }))));
  box.classList.remove('hidden');
}
$('find').addEventListener('input', () => { resultSel = 0; showResults(); });
$('find').addEventListener('keydown', (e) => {
  const items = [...$('results').querySelectorAll('button')];
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); resultSel = (resultSel + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % Math.max(1, items.length); showResults(); }
  else if (e.key === 'Enter' && items[resultSel]) items[resultSel].click();
  else if (e.key === 'Escape') { if ($('find').value) { $('find').value = ''; showResults(); } else $('find').blur(); }
});
document.addEventListener('keydown', (e) => {
  if ((e.metaKey || e.ctrlKey) && (e.key === 'k' || e.key === 'K')) { e.preventDefault(); $('find').focus(); $('find').select(); }
  if ((e.metaKey || e.ctrlKey) && (e.key === 'f' || e.key === 'F')) {
    const s = pane === 'history' ? $('histSearch') : pane === 'meetings' ? $('meetSearch') : $('find');
    e.preventDefault(); s.focus(); s.select();
  }
  if (e.key === 'Escape' && !$('confirm').classList.contains('hidden')) $('confirmNo').click();
});

// ---- render -----------------------------------------------------------------------------------------
function keycaps(text, off) {
  const span = el('span');
  if (off) { span.append(el('span', { class: 'off', textContent: 'Off' })); return span; }
  // "⌃Space" → ⌃ + Space; "Right ⌥" stays one cap; "Ctrl+Space" → Ctrl + Space
  const parts = text.includes('+') ? text.split('+') : (text.match(/(Left |Right )?[⌃⌥⇧⌘]|fn|[^⌃⌥⇧⌘\s][^⌃⌥⇧⌘]*/g) || [text]);
  for (const p of parts) span.append(el('kbd', { textContent: p.trim() }));
  return span;
}
const shortcutText = () => state.shortcut_display || state.settings.shortcut;

function render() {
  if (!state) return;
  const s = state.settings;
  $('ver').textContent = 'v' + state.version;
  $('findKey').textContent = isMac() ? '⌘K' : 'Ctrl K';
  renderGeneral(s);
  renderHistory();
  renderVocab();
  renderLanguages(s);
  renderShortcuts(s);
  $('dataDir').textContent = state.data_dir;
  if (window.renderMeetings) window.renderMeetings();
  renderTour();
}

// macOS keyboard permissions, one row each, saying exactly which switch to turn on.
function macPermissionRows() {
  if (!isMac()) return [];
  const p = state.permissions, out = [];
  const ax = p.ax !== undefined ? p.ax : p.accessibility;
  const keys = p.keystrokes !== undefined ? p.keystrokes : p.accessibility;
  if (!ax) out.push(['Accessibility', 'Privacy & Security › Accessibility: turn Kaapi on. Needed to see your shortcut and to paste', ['Allow…', () => invoke('request_permission', { kind: 'accessibility' })]]);
  if (!keys) out.push(['Keystrokes (System & App Protection Override)', 'macOS 27.3 and later: Privacy & Security › System & App Protection Override › click ⓘ next to Kaapi and turn it on. Without it the shortcut and pasting do nothing', ['Open…', () => invoke('request_permission', { kind: 'keystrokes' })]]);
  if (p.input_monitoring === false) out.push(['Input Monitoring', 'Privacy & Security › Input Monitoring: turn Kaapi on, so the shortcut works in every app', ['Allow…', () => invoke('request_permission', { kind: 'input-monitoring' })]]);
  if (out.length) out.push(['Switches look on but nothing works?', 'Each rebuilt Kaapi is a new app to macOS ("Kaapi · 5 apps"). Reset clears all of them so only this copy is asked', ['Reset…', resetKeyboardPermissions]]);
  return out;
}

function setSwitch(id, on) { $(id).setAttribute('aria-checked', String(!!on)); }

function renderGeneral(s) {
  // attention: permissions and the model
  const cur = state.languages.find((l) => l.code === s.language) || state.languages[0];
  const pack = state.packs.find((p) => p.name === cur.pack) || {};
  const rows = [];
  if (!pack.installed) rows.push(['The ' + cur.name + ' model isn\'t set up yet', pack.downloading ? 'Setting up…' : `${pack.size_mb} MB, works offline afterwards`, pack.downloading ? null : ['Set up', () => downloadPack(cur.pack)]]);
  if (!state.permissions.microphone) rows.push(['Microphone', 'So Kaapi can hear you', ['Allow…', () => invoke('request_permission', { kind: 'microphone' })]]);
  for (const r of macPermissionRows()) rows.push(r);
  const att = $('attention'); att.replaceChildren();
  for (const [t, d, a] of rows) att.append(el('div', { class: 'row' }, el('div', { class: 'text' }, el('div', { class: 'title', textContent: t }), el('div', { class: 'desc', textContent: d })),
    a ? el('div', { class: 'ctl' }, el('button', { class: 'btn', textContent: a[0], onclick: a[1] })) : null));
  att.classList.toggle('hidden', !rows.length);

  const sc = $('shortcut'); sc.replaceChildren(capturing === 'dictate' ? el('kbd', { textContent: heldKeys || 'Press keys…' }) : keycaps(shortcutText()));
  sc.classList.toggle('capturing', capturing === 'dictate');
  const pl = $('pasteLastKeys'); pl.replaceChildren(capturing === 'paste_last' ? el('kbd', { textContent: heldKeys || 'Press keys…' }) : keycaps(state.paste_last_display || '', !state.paste_last_display));
  pl.classList.toggle('capturing', capturing === 'paste_last');
  $('changeShortcut').classList.toggle('hidden', capturing === 'dictate'); $('cancelShortcut').classList.toggle('hidden', capturing !== 'dictate');
  $('changePasteLast').classList.toggle('hidden', capturing === 'paste_last'); $('cancelPasteLast').classList.toggle('hidden', capturing !== 'paste_last');
  $('captureHint').classList.toggle('hidden', !capturing);
  $('mode').value = s.mode;
  $('modeHelp').textContent = { both: 'Hold while you speak and let go. Double-tap to keep recording; press again to finish. Esc cancels.', toggle: 'Tap once to start, again to stop. Esc cancels.', hold: 'Hold while you speak, let go to finish. Esc cancels.' }[s.mode];
  $('shortcutErr').classList.toggle('hidden', !state.shortcut_error);
  $('shortcutErr').textContent = state.shortcut_error || '';
  $('linuxHint').classList.toggle('hidden', state.permissions.platform !== 'linux');

  const lang = $('language');
  if (lang.options.length !== state.languages.length) {
    lang.replaceChildren(...state.languages.map((l) => el('option', { value: l.code, textContent: `${l.native === l.name ? l.name : l.native + '  ' + l.name}` })));
  }
  for (const o of lang.options) { const l = state.languages.find((x) => x.code === o.value); const p = state.packs.find((x) => x.name === l.pack); o.textContent = (l.native === l.name ? l.name : `${l.native}  ${l.name}`) + (p && p.installed ? '' : '  (download)'); }
  lang.value = s.language;

  $('vocabCount').textContent = state.vocabulary.length ? `${state.vocabulary.length} term${state.vocabulary.length === 1 ? '' : 's'}` : 'None yet';

  const mic = $('microphone');
  const mics = ['', ...state.microphones];
  if (mic.options.length !== mics.length || [...mic.options].some((o, i) => o.value !== mics[i])) {
    mic.replaceChildren(...mics.map((m) => el('option', { value: m, textContent: m || 'System default' })));
  }
  mic.value = state.microphones.includes(s.microphone) ? s.microphone : '';
  setSwitch('preferBuiltin', s.prefer_builtin_mic);
  $('soundSet').value = s.sounds; $('soundVol').value = s.sound_volume; $('soundVol').disabled = s.sounds === 'off';
  setSwitch('autoPaste', s.auto_paste);
  const ind = s.overlay ? (s.indicator || 'top') : 'off';
  document.querySelectorAll('#indicator button').forEach((b) => b.setAttribute('aria-checked', String(b.dataset.v === ind)));
  setSwitch('login', s.launch_at_login);
  setSwitch('dock', s.show_in_dock);
  $('dockRow').classList.toggle('hidden', !isMac());
}

// ---- General: wiring ------------------------------------------------------------------------------------
let captureWatch = 0;
async function startCapture(which) {
  try { await invoke('shortcut_capture_start', { which }); }
  catch (e) { state.shortcut_error = String(e); render(); return; }
  capturing = which; heldKeys = ''; $('captureStuck').classList.add('hidden'); render();
  // If macOS delivers no key at all, say so instead of waiting forever (a missing or stale permission).
  clearTimeout(captureWatch);
  captureWatch = setTimeout(() => { if (capturing && !heldKeys) $('captureStuck').classList.remove('hidden'); }, 6000);
}
function endCapture() { capturing = null; heldKeys = ''; clearTimeout(captureWatch); $('captureStuck').classList.add('hidden'); }
async function resetKeyboardPermissions() {
  if (!(await confirmDanger('Reset Kaapi\'s permissions?', 'macOS forgets every Kaapi entry (all builds, and the old prototype) and asks again for this copy: Microphone, Accessibility, Keystrokes and Input Monitoring. Turn each one on when asked.', 'Reset'))) return;
  try { await invoke('reset_keyboard_permissions'); toast('Now turn Kaapi on in each System Settings list'); refresh(); } catch (e) { toast(String(e), true); }
}
$('stuckAllow').addEventListener('click', () => { for (const kind of ['accessibility', 'input-monitoring', 'keystrokes']) invoke('request_permission', { kind }); });
$('stuckReset').addEventListener('click', resetKeyboardPermissions);
$('changeShortcut').addEventListener('click', () => startCapture('dictate'));
$('changePasteLast').addEventListener('click', () => startCapture('paste_last'));
for (const id of ['cancelShortcut', 'cancelPasteLast']) $(id).addEventListener('click', () => { invoke('shortcut_capture_cancel'); endCapture(); render(); });
listen('shortcut-capture', async (e) => {
  const p = e.payload || {};
  if (p.held !== undefined) { heldKeys = p.held; $('captureStuck').classList.add('hidden'); render(); return; }
  endCapture();
  if (p.error) state.shortcut_error = p.error;
  if (p.done) toast('Shortcut saved');
  await refresh();
});
listen('shortcut-changed', () => refresh());

$('mode').addEventListener('change', (e) => save({ mode: e.target.value }));
$('language').addEventListener('change', (e) => setLanguage(e.target.value));
$('microphone').addEventListener('change', (e) => save({ microphone: e.target.value }));
$('soundSet').addEventListener('change', (e) => { save({ sounds: e.target.value }); if (e.target.value !== 'off') invoke('preview_sound', { set: e.target.value, volume: state.settings.sound_volume }); });
$('soundVol').addEventListener('change', (e) => { save({ sound_volume: Number(e.target.value) }); invoke('preview_sound', { set: state.settings.sounds, volume: Number(e.target.value) }); });
$('soundPlay').addEventListener('click', () => invoke('preview_sound', { set: state.settings.sounds === 'off' ? 'soft' : state.settings.sounds, volume: state.settings.sound_volume || 0.5 }));
const toggles = { preferBuiltin: 'prefer_builtin_mic', autoPaste: 'auto_paste', login: 'launch_at_login', dock: 'show_in_dock' };
for (const [id, key] of Object.entries(toggles)) $(id).addEventListener('click', () => save({ [key]: !state.settings[key] }));
document.querySelectorAll('#indicator button').forEach((b) => b.addEventListener('click', () =>
  save(b.dataset.v === 'off' ? { overlay: false } : { overlay: true, indicator: b.dataset.v })));
$('vocabRow').addEventListener('click', () => go('vocabulary'));
$('toggle').addEventListener('mousedown', (e) => e.preventDefault()); // keep focus in the text box
$('toggle').addEventListener('click', () => { $('try').focus(); invoke('toggle_dictation'); });

async function setLanguage(code) {
  const l = state.languages.find((x) => x.code === code); const p = state.packs.find((x) => x.name === l.pack);
  await save({ language: code });
  if (p && !p.installed && !p.downloading) downloadPack(l.pack);
}
async function downloadPack(pack) {
  progress[pack] = 0;
  try { await invoke('download_pack', { pack }); } catch (e) { toast(String(e), true); }
  refresh();
}

// ---- History (Hex: search, retention menu, detail with Copy / Edit / Delete, two-step Clear all) ----------
const RETENTION = { day: '1 day', week: '7 days', month: '30 days', forever: 'forever' };
function ago(ts) {
  const d = Date.now() / 1000 - ts;
  if (d < 60) return 'Just now'; if (d < 3600) return Math.floor(d / 60) + ' min ago';
  const dt = new Date(ts * 1000), today = new Date();
  const time = dt.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  if (dt.toDateString() === today.toDateString()) return time;
  return dt.toLocaleDateString([], { day: 'numeric', month: 'short' }) + ', ' + time;
}
const langOf = (code) => state.languages.find((l) => l.code === code) || { name: code, native: code };
function histItems() {
  const q = histQuery.trim().toLowerCase();
  return state.history.filter((h) => !q || h.text.toLowerCase().includes(q) || langOf(h.lang).name.toLowerCase().includes(q));
}
function renderHistory() {
  $('histKeepLabel').textContent = RETENTION[state.settings.history_retention] || '7 days';
  document.querySelectorAll('#histMenu [data-keep]').forEach((b) => b.setAttribute('aria-checked', String(b.dataset.keep === state.settings.history_retention)));
  const items = histItems();
  if (histSel !== null && !state.history.some((h) => h.id === histSel)) { histSel = null; histEditing = false; }
  if (histSel === null && items.length) histSel = items[0].id;
  const list = $('histList'); list.replaceChildren();
  if (!state.history.length) list.append(el('div', { class: 'empty' }, el('div', {}, el('b', { textContent: 'No dictations yet' }), `Hold ${shortcutText()} anywhere and speak.`)));
  else if (!items.length) list.append(el('div', { class: 'empty' }, el('div', {}, el('b', { textContent: `Nothing matches "${histQuery}"` }), el('button', { class: 'btn', textContent: 'Clear search', onclick: () => { histQuery = ''; $('histSearch').value = ''; renderHistory(); } }))));
  for (const h of items) {
    list.append(el('button', { class: 'item', role: 'option', 'aria-selected': String(h.id === histSel), 'data-id': String(h.id),
      onmousedown: () => { histSel = h.id; histEditing = false; renderHistory(); } },
      el('div', { class: 't', textContent: h.text }),
      el('div', { class: 'm' }, el('span', { class: 'badge', textContent: langOf(h.lang).name }), el('span', { textContent: ago(h.ts) }), h.original ? el('span', { textContent: '· edited' }) : null)));
  }
  renderHistDetail(items.find((h) => h.id === histSel));
}
function renderHistDetail(h) {
  const d = $('histDetail'); d.replaceChildren();
  if (!h) { d.append(el('div', { class: 'empty', textContent: state.history.length ? 'Select a dictation' : '' })); return; }
  const l = langOf(h.lang);
  const meta = [new Date(h.ts * 1000).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' }), `${l.native !== l.name ? l.native + ' ' : ''}${l.name}`];
  if (h.secs) meta.push(`${h.secs.toFixed(1)} s of speech`);
  if (h.pack) meta.push(`model ${h.pack}`);
  const head = el('div', { class: 'detail-head' }, el('h2', { textContent: histEditing ? 'Edit dictation' : 'Dictation' }));
  if (histEditing) {
    const ta = el('textarea', { value: h.text, 'aria-label': 'Dictation text' });
    head.append(el('button', { class: 'btn', textContent: 'Cancel', onclick: () => { histEditing = false; renderHistory(); } }),
      el('button', { class: 'btn primary', textContent: 'Save', onclick: async () => {
        try { await invoke('history_update', { id: h.id, text: ta.value }); histEditing = false; toast('Saved'); await refresh(); } catch (e) { toast(String(e), true); }
      } }));
    d.append(head, el('div', { class: 'meta', textContent: meta.join(' · ') }), ta);
    setTimeout(() => { ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }, 0);
    ta.addEventListener('keydown', (e) => { if (e.key === 'Escape') { histEditing = false; renderHistory(); } if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) head.lastChild.click(); });
    return;
  }
  head.append(
    el('button', { class: 'btn primary', textContent: 'Copy', onclick: () => { invoke('copy_text', { text: h.text }); toast('Copied'); } }),
    el('button', { class: 'btn', textContent: 'Edit', onclick: () => { histEditing = true; renderHistory(); } }),
    el('button', { class: 'icon-btn danger', 'aria-label': 'Delete dictation', title: 'Delete…', onclick: async () => {
      if (!(await confirmDanger('Delete this dictation?', 'It is removed from History on this computer. This can\'t be undone.'))) return;
      try { state.history = await invoke('history_delete', { id: h.id }); histSel = null; toast('Deleted'); render(); } catch (e) { toast(String(e), true); }
    } }, el('span', { innerHTML: '<svg viewBox="0 0 16 16"><path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5"/></svg>' })));
  d.append(head, el('div', { class: 'meta', textContent: meta.join(' · ') }), el('div', { class: 'doc', textContent: h.text }));
  if (h.original) d.append(el('div', { class: 'meta', style: 'margin-top:18px', textContent: 'As first transcribed' }), el('div', { class: 'doc small', textContent: h.original }));
}
$('histSearch').addEventListener('input', (e) => { histQuery = e.target.value; histSel = null; renderHistory(); });
$('histList').addEventListener('keydown', (e) => {
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
  e.preventDefault();
  const items = histItems(); const i = items.findIndex((h) => h.id === histSel);
  const n = items[Math.min(items.length - 1, Math.max(0, i + (e.key === 'ArrowDown' ? 1 : -1)))];
  if (n) { histSel = n.id; renderHistory(); const b = $('histList').querySelector(`[data-id="${n.id}"]`); if (b) { b.focus(); b.scrollIntoView({ block: 'nearest' }); } }
});
$('histMenuBtn').addEventListener('click', () => $('histMenu').classList.toggle('hidden'));
document.querySelectorAll('#histMenu [data-keep]').forEach((b) => b.addEventListener('click', async () => {
  $('histMenu').classList.add('hidden');
  const v = b.dataset.keep;
  if (v !== 'forever' && v !== state.settings.history_retention) {
    const older = state.history.filter((h) => Date.now() / 1000 - h.ts > { day: 86400, week: 604800, month: 2592000 }[v]).length;
    if (older && !(await confirmDanger(`Keep dictations for ${RETENTION[v]}?`, `${older} older dictation${older === 1 ? ' is' : 's are'} deleted now.`, 'Delete older'))) return;
  }
  await save({ history_retention: v }); refresh();
}));
$('histClearAll').addEventListener('click', async () => {
  $('histMenu').classList.add('hidden');
  if (!(await confirmDanger('Clear all history?', `All ${state.history.length} dictations are deleted from this computer. This can't be undone.`, 'Clear all'))) return;
  await invoke('clear_history'); histSel = null; toast('History cleared'); refresh();
});

// ---- Vocabulary (Hex: Spell as / Misheard as, saved when typing pauses) ----------------------------------
let vocabDraft = [], vocabTimer = 0;
// Rebuilds from saved state unless you are typing in it (`force` redraws the draft as it is).
function renderVocab(force = false) {
  const box = $('vocabRows');
  if (!force && box.contains(document.activeElement)) return;
  if (!force) vocabDraft = state.vocabulary.map((v) => ({ term: v.term, misheard: v.misheard.join(', ') }));
  box.replaceChildren();
  if (!vocabDraft.length) box.append(el('div', { class: 'empty', style: 'min-height:120px' }, el('div', {}, el('b', { textContent: 'No terms yet' }), 'Add names, places and words Kaapi gets wrong.')));
  vocabDraft.forEach((v, i) => box.append(el('div', { class: 'vrow' },
    el('input', { type: 'text', value: v.term, placeholder: 'Kaapi', 'aria-label': 'Spell as', oninput: (e) => { v.term = e.target.value; queueVocab(); } }),
    el('input', { type: 'text', value: v.misheard, placeholder: 'coffee, kapi', 'aria-label': 'Misheard as', oninput: (e) => { v.misheard = e.target.value; queueVocab(); } }),
    el('button', { class: 'icon-btn danger', 'aria-label': 'Remove term', innerHTML: '<svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg>',
      onclick: () => { vocabDraft.splice(i, 1); renderVocab(true); saveVocab(); } }))));
}
function queueVocab() { $('vocabSaved').textContent = 'Editing…'; clearTimeout(vocabTimer); vocabTimer = setTimeout(saveVocab, 600); }
async function saveVocab() {
  clearTimeout(vocabTimer);
  const entries = vocabDraft.filter((v) => v.term.trim()).map((v) => ({ term: v.term, misheard: v.misheard.split(',').map((x) => x.trim()).filter(Boolean) }));
  try { state.vocabulary = await invoke('vocabulary_save', { entries }); $('vocabSaved').textContent = 'Saved'; }
  catch (e) { toast(String(e), true); }
  renderVocab();
  renderGeneral(state.settings);
}
$('vocabAdd').addEventListener('click', () => {
  vocabDraft.push({ term: '', misheard: '' });
  renderVocab(true);
  const inputs = $('vocabRows').querySelectorAll('.vrow input');
  inputs[inputs.length - 2].focus();
});
// leaving the table saves at once (and drops rows left empty)
$('vocabRows').addEventListener('focusout', () => setTimeout(() => { if (!$('vocabRows').contains(document.activeElement)) saveVocab(); }, 0));

// ---- Languages (download, use, remove) ------------------------------------------------------------------
function renderLanguages(s) {
  const box = $('packs'); box.replaceChildren();
  for (const p of state.packs) {
    const langs = state.languages.filter((l) => l.pack === p.name);
    const pct = progress[p.name];
    let status;
    if (p.downloading || pct !== undefined && !p.installed) status = el('div', { class: 'progress', 'aria-label': 'Downloading' }, el('i', { style: `width:${Math.round((pct || 0) * 100)}%` }));
    else if (p.bundled && p.installed) status = el('span', { class: 'badge', textContent: 'Included' });
    else if (p.bundled) status = el('button', { class: 'btn', textContent: 'Set up', onclick: () => downloadPack(p.name) });
    else if (p.installed) status = el('button', { class: 'btn', textContent: 'Remove…', onclick: async () => {
      if (!(await confirmDanger(`Remove ${langs.map((l) => l.name).join(', ')}?`, `Frees ${p.size_mb} MB. You can download it again any time.`, 'Remove'))) return;
      try { state = await invoke('delete_pack', { pack: p.name }); toast('Removed'); render(); } catch (e) { toast(String(e), true); }
    } });
    else status = el('button', { class: 'btn', textContent: `Download · ${p.size_mb} MB`, onclick: () => downloadPack(p.name) });
    const card = el('div', { class: 'card' });
    for (const l of langs) {
      card.append(el('div', { class: 'row lang-row', 'data-find': `language ${l.name} ${l.native} ${p.name}`, onclick: (e) => { if (!e.target.closest('.radio')) setLanguage(l.code); } },
        el('button', { class: 'radio', role: 'radio', 'aria-checked': String(s.language === l.code), 'aria-label': `Dictate in ${l.name}`, onclick: () => setLanguage(l.code) }),
        el('div', { class: 'text' }, l.native !== l.name ? el('span', { class: 'lang-native', textContent: l.native }) : null, el('span', { textContent: l.name }))));
    }
    box.append(el('div', { class: 'pack' }, el('div', { class: 'pack-head' }, el('span', { textContent: langs.map((l) => l.name).join(' · ') }), el('span', { class: 'grow' }), status), card));
  }
}
listen('download-progress', (e) => { const { pack, done, total } = e.payload; progress[pack] = total ? Math.min(1, done / total) : 0.5; if (state) renderLanguages(state.settings); });
listen('pack-installed', (e) => { delete progress[e.payload]; toast('Ready'); refresh(); });
listen('download-error', (e) => { delete progress[e.payload.pack]; toast(`Download failed: ${e.payload.message}`, true); refresh(); });

// ---- Shortcuts reference ----------------------------------------------------------------------------------
function renderShortcuts(s) {
  const k = shortcutText(), mac = isMac();
  const rows = [
    ['Dictate', `Hold ${k}, speak, let go`, k],
    ['Keep recording hands-free', `Double-tap ${k}; press it once more to finish`, k + ' ' + k],
    ['Cancel a recording', 'Throws the audio away', 'Esc'],
    ['Paste last dictation', 'Puts your most recent dictation at the cursor again', state.paste_last_display || 'Off'],
    ['Search settings', 'From this window', mac ? '⌘K' : 'Ctrl+K'],
    ['Search History or Meetings', 'From those panes', mac ? '⌘F' : 'Ctrl+F'],
  ];
  if (s.mode === 'toggle') rows[0] = ['Dictate', `Tap ${k} to start and again to stop`, k];
  $('shortcutRef').replaceChildren(...rows.map(([t, d, key]) => el('div', { class: 'row' }, el('div', { class: 'text' }, el('div', { class: 'title', textContent: t }), el('div', { class: 'desc', textContent: d })),
    el('div', { class: 'ctl' }, el('span', { class: 'keys' }, keycaps(key))))));
}

// ---- onboarding tour (Hex: language → permissions → practice) -----------------------------------------
let tourStep = 0, tourOpen = null, practiced = false;
function renderTour() {
  if (tourOpen === null) tourOpen = !state.settings.onboarded;
  $('tour').classList.toggle('hidden', !tourOpen);
  if (!tourOpen) return;
  const s = state.settings, cur = langOf(s.language);
  const steps = ['lang', 'perm', 'try'];
  $('tourSteps').replaceChildren(...steps.map((_, i) => el('i', { class: i <= tourStep ? 'on' : '' })));
  const body = $('tourBody'); body.replaceChildren();
  $('tourBack').classList.toggle('hidden', tourStep === 0);
  if (steps[tourStep] === 'lang') {
    $('tourTitle').textContent = 'Welcome to Kaapi';
    $('tourText').textContent = 'Speak in your language and Kaapi types it wherever your cursor is, on this computer. Which language will you speak most?';
    body.append(el('div', { class: 'chips', role: 'radiogroup' }, ...state.languages.filter((l) => state.packs.find((p) => p.name === l.pack && p.bundled)).map((l) =>
      el('button', { class: 'chip', role: 'radio', 'aria-checked': String(l.code === s.language), onclick: () => setLanguage(l.code) }, el('b', { textContent: l.native }), el('span', { textContent: l.name })))));
    $('tourNext').textContent = 'Continue'; $('tourNext').disabled = false;
  } else if (steps[tourStep] === 'perm') {
    $('tourTitle').textContent = 'Two permissions';
    $('tourText').textContent = 'Kaapi needs to hear you and to paste for you. Nothing you say leaves this computer.';
    const items = [['Microphone', 'So Kaapi can hear you', state.permissions.microphone, 'microphone']];
    if (isMac()) {
      const p = state.permissions;
      items.push(['Accessibility', 'So Kaapi can see your shortcut and paste', p.ax !== undefined ? p.ax : p.accessibility, 'accessibility']);
      items.push(['Keystrokes', 'macOS 27.3+: System & App Protection Override › ⓘ next to Kaapi › on', p.keystrokes !== undefined ? p.keystrokes : p.accessibility, 'keystrokes']);
      items.push(['Input Monitoring', 'So Kaapi sees your shortcut in every app', p.input_monitoring !== false, 'input-monitoring']);
    }
    const pack = state.packs.find((p) => p.name === cur.pack);
    items.unshift([`${cur.name} model`, pack.installed ? 'Ready, works offline' : 'Sets up in a few seconds', pack.installed, null]);
    body.append(el('div', { class: 'card' }, ...items.map(([t, d, ok, kind]) => el('div', { class: 'row' },
      el('div', { class: 'text' }, el('div', { class: 'title', textContent: t }), el('div', { class: 'desc', textContent: d })),
      el('div', { class: 'ctl' }, ok ? el('span', { class: 'badge', style: 'color:var(--ok)', textContent: 'Ready' })
        : kind ? el('button', { class: 'btn', textContent: 'Allow…', onclick: () => invoke('request_permission', { kind }) })
        : el('button', { class: 'btn', textContent: pack.downloading ? 'Setting up…' : 'Set up', disabled: pack.downloading, onclick: () => downloadPack(cur.pack) }))))));
    $('tourNext').textContent = 'Continue'; $('tourNext').disabled = false;
  } else {
    $('tourTitle').textContent = 'Try it';
    $('tourText').textContent = `Click in the box, hold the keys below, say a sentence in ${cur.name}, and let go.`;
    const ta = el('textarea', { id: 'tourTry', placeholder: 'Your words appear here…', 'aria-label': 'Practice dictation' });
    body.append(el('div', { class: 'big-keys' }, ...[...keycaps(shortcutText()).children].map((k) => el('kbd', { textContent: k.textContent }))), ta);
    if (practiced) body.append(el('div', { class: 'ok-line', textContent: 'That worked. You can dictate in any app now.' }));
    $('tourNext').textContent = 'Done'; $('tourNext').disabled = false;
  }
}
$('tourNext').addEventListener('click', async () => {
  if (tourStep < 2) { tourStep++; renderTour(); if (tourStep === 2) setTimeout(() => $('tourTry') && $('tourTry').focus(), 0); return; }
  tourOpen = false; await save({ onboarded: true });
});
$('tourBack').addEventListener('click', () => { tourStep = Math.max(0, tourStep - 1); renderTour(); });
$('tourSkip').addEventListener('click', async () => { tourOpen = false; await save({ onboarded: true }); });

// ---- live events ------------------------------------------------------------------------------------------
listen('history-updated', async () => { const wasEmpty = !state.history.length; await refresh(); if (tourOpen && tourStep === 2) { practiced = true; renderTour(); } else if (wasEmpty) histSel = null; });
listen('permissions-changed', () => refresh());

// permissions can change while System Settings is open: poll gently, only while visible
setInterval(async () => {
  if (document.hidden || !state) return;
  const p = await invoke('check_permissions');
  if (['microphone', 'accessibility', 'ax', 'keystrokes', 'input_monitoring', 'screen_recording'].some((k) => p[k] !== state.permissions[k])) refresh();
}, 1500);

go('general');
refresh();
