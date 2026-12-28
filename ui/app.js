const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

let state = null;
const progress = {};        // pack -> 0..1
let capturing = false;

async function refresh() {
  state = await invoke('get_state');
  render();
}

async function save(patch) {
  state = await invoke('save_settings', { settings: { ...state.settings, ...patch } });
  render();
}

function mac() { return state.permissions.platform === 'macos'; }

function prettyShortcut(s) {
  return s.replace(/Super|Cmd|Command/g, mac() ? '⌘' : 'Win').replace(/Alt|Option/g, mac() ? '⌥' : 'Alt')
          .replace(/Control|Ctrl/g, mac() ? '⌃' : 'Ctrl').replace(/Shift/g, mac() ? '⇧' : 'Shift').replace(/\+/g, mac() ? '' : '+');
}

function el(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === 'class') e.className = v; else if (k.startsWith('on')) e.addEventListener(k.slice(2), v); else e[k] = v;
  }
  for (const k of kids) e.append(k);
  return e;
}

function render() {
  if (!state) return;
  const s = state.settings;
  $('ver').textContent = 'v' + state.version;
  $('shortcut').textContent = capturing ? 'Press the new shortcut…' : prettyShortcut(s.shortcut);
  $('shortcut').classList.toggle('capturing', capturing);
  $('mode').value = s.mode;
  $('modeHelp').textContent = { both: 'Tap to start & stop, or hold while you speak.', toggle: 'Tap once to start, again to stop.', hold: 'Hold while you speak, release to finish.' }[s.mode];
  $('autoPaste').checked = s.auto_paste;
  $('overlay').checked = s.overlay;
  $('login').checked = s.launch_at_login;
  $('shortcutErr').classList.toggle('hidden', !state.shortcut_error);
  $('shortcutErr').textContent = state.shortcut_error || '';
  $('linuxHint').classList.toggle('hidden', state.permissions.platform !== 'linux');

  // languages
  const packOf = (name) => state.packs.find((p) => p.name === name);
  const langs = $('langs'); langs.replaceChildren();
  for (const l of state.languages) {
    const installed = packOf(l.pack).installed;
    langs.append(el('div', {
      class: 'chip' + (l.code === s.language ? ' sel' : '') + (installed ? '' : ' missing'),
      title: installed ? l.name : l.name + ' — model not downloaded yet',
      onclick: () => save({ language: l.code }),
    }, el('b', { textContent: l.native }), el('span', { textContent: l.name + (installed ? '' : ' · download') })));
  }

  // packs
  const packs = $('packs'); packs.replaceChildren();
  for (const p of state.packs) {
    const names = state.languages.filter((l) => l.pack === p.name).map((l) => l.name).join(', ');
    const right = p.installed ? el('span', { class: 'pill ok', textContent: 'Installed' })
      : p.downloading ? el('div', { class: 'bar' }, el('i', { style: `width:${Math.round((progress[p.name] || 0) * 100)}%` }))
      : el('button', { textContent: `Download (${p.size_mb} MB)`, onclick: () => download(p.name) });
    packs.append(el('div', { class: 'row' }, el('div', { class: 'grow' }, names), right));
  }

  renderChecklist();
  renderHistory();
  if (window.renderMeetings) window.renderMeetings();
}

function renderChecklist() {
  const s = state.settings;
  const cur = state.languages.find((l) => l.code === s.language);
  const curPack = state.packs.find((p) => p.name === cur.pack);
  const rows = [];
  rows.push({
    ok: curPack.installed, label: `${cur.name} model`, hint: curPack.installed ? '' : `Needed to understand ${cur.name} (${curPack.size_mb} MB, downloads once)`,
    action: curPack.installed ? null : curPack.downloading ? 'Downloading…' : ['Download', () => download(cur.pack)],
  });
  if (mac()) {
    rows.push({ ok: state.permissions.microphone, label: 'Microphone', hint: 'So Kaapi can hear you', action: state.permissions.microphone ? null : ['Allow…', () => invoke('request_permission', { kind: 'microphone' })] });
    rows.push({ ok: state.permissions.accessibility, label: 'Accessibility', hint: 'So Kaapi can paste the text for you (⌘V)', action: state.permissions.accessibility ? null : ['Allow…', () => invoke('request_permission', { kind: 'accessibility' })] });
  }
  const box = $('checklist'); box.replaceChildren();
  for (const r of rows) {
    const act = !r.action ? null : typeof r.action === 'string' ? el('span', { class: 'pill', textContent: r.action }) : el('button', { class: 'primary', textContent: r.action[0], onclick: r.action[1] });
    box.append(el('div', { class: 'row' },
      el('span', { class: 'pill ' + (r.ok ? 'ok' : 'bad'), textContent: r.ok ? '✓' : '!' }),
      el('div', { class: 'grow' }, r.label, el('small', { textContent: r.hint })), act));
  }
  const allOk = rows.every((r) => r.ok);
  $('allset').classList.toggle('hidden', !allOk);
  $('checklist').classList.toggle('hidden', allOk);
  if (allOk) {
    $('allset').textContent = `All set — press ${prettyShortcut(s.shortcut)} in any app and speak ${cur.name}.`;
    if (!s.onboarded) save({ onboarded: true });
  }
}

function renderHistory() {
  const h = $('hist'); h.replaceChildren();
  if (!state.history.length) { h.append(el('div', { class: 'm', textContent: 'Your dictations will appear here.' })); return; }
  for (const e of state.history.slice(0, 50)) {
    h.append(el('div', { class: 'item' },
      el('div', { class: 't' }, e.text, el('div', { class: 'm', textContent: `${e.lang} · ${new Date(e.ts * 1000).toLocaleString()}` })),
      el('button', { textContent: 'Copy', onclick: (ev) => { invoke('copy_text', { text: e.text }); ev.target.textContent = 'Copied'; setTimeout(() => (ev.target.textContent = 'Copy'), 1200); } })));
  }
}

async function download(pack) {
  progress[pack] = 0;
  try { await invoke('download_pack', { pack }); } catch (e) { alert(e); }
  await refresh();
}

// ---- shortcut capture -------------------------------------------------------------------------
const OK_CODES = /^(Key[A-Z]|Digit[0-9]|F([1-9]|1[0-9]|2[0-4])|Space|Enter|Tab|Backspace|Arrow(Up|Down|Left|Right)|Backquote|Comma|Period|Slash|Semicolon|Quote|BracketLeft|BracketRight|Minus|Equal|Backslash)$/;
function toAccelerator(e) {
  if (!OK_CODES.test(e.code)) return null;
  const isF = /^F\d+$/.test(e.code);
  if (!(e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) && !isF) return null;
  const parts = [];
  if (e.ctrlKey) parts.push('Ctrl'); if (e.altKey) parts.push('Alt'); if (e.shiftKey) parts.push('Shift'); if (e.metaKey) parts.push('Super');
  let key = e.code.replace(/^Key/, '').replace(/^Digit/, '').replace(/^Arrow/, '');
  parts.push(key);
  return parts.join('+');
}
$('changeShortcut').addEventListener('click', () => { capturing = true; render(); });
window.addEventListener('keydown', (e) => {
  if (!capturing) return;
  e.preventDefault();
  if (e.code === 'Escape') { capturing = false; render(); return; }
  const acc = toAccelerator(e);
  if (!acc) return; // lone modifier or unsupported key: keep waiting
  capturing = false;
  save({ shortcut: acc });
}, true);

// ---- wiring --------------------------------------------------------------------------------------
$('mode').addEventListener('change', (e) => save({ mode: e.target.value }));
$('autoPaste').addEventListener('change', (e) => save({ auto_paste: e.target.checked }));
$('overlay').addEventListener('change', (e) => save({ overlay: e.target.checked }));
$('login').addEventListener('change', (e) => save({ launch_at_login: e.target.checked }));
$('toggle').addEventListener('mousedown', (e) => e.preventDefault()); // keep focus in the text box
$('toggle').addEventListener('click', () => invoke('toggle_dictation'));
$('clearHist').addEventListener('click', async () => { await invoke('clear_history'); refresh(); });
document.addEventListener('click', (e) => { const u = e.target.closest('[data-url]'); if (u) invoke('open_url', { url: u.dataset.url }); });

listen('download-progress', (e) => { const { pack, done, total } = e.payload; progress[pack] = total ? Math.min(1, done / total) : 0.5; if (state) render(); });
listen('pack-installed', () => refresh());
listen('download-error', (e) => { alert(`Download failed: ${e.payload.message}`); refresh(); });
listen('history-updated', () => refresh());
listen('permissions-changed', () => refresh());

// permissions can change while System Settings is open: poll gently
setInterval(async () => {
  if (document.hidden || !state) return;
  const p = await invoke('check_permissions');
  if (p.microphone !== state.permissions.microphone || p.accessibility !== state.permissions.accessibility) refresh();
}, 1500);

refresh();
