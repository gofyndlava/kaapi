// Meetings pane (Hex: list by day with search, detail with the transcript as You / Them turns, Copy, Rename,
// Show in folder, two-step Delete; Record in the header; Settings as a subpage with a back button).
// Shares `state`, `save`, `el`, `invoke`, `listen`, `$`, `toast`, `confirmDanger`, `ago`, `langOf` with app.js.

let meeting = { phase: 'idle', paused: false, muted: false, elapsed_ms: 0, them_error: null };
let lines = [];                 // live transcript lines
let meetings = [];
let meetSel = null;             // selected meeting id ('live' while recording)
let meetOpen = null;            // the loaded selected meeting
let meetQuery = '', meetView = 'list', renaming = false;
let tickBase = { at: 0, ms: 0 };

const fmtClock = (ms) => {
  const s = Math.floor(ms / 1000), h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = s % 60;
  const p = (n) => String(n).padStart(2, '0');
  return h ? `${h}:${p(m)}:${p(x)}` : `${p(m)}:${p(x)}`;
};
function dayLabel(ts) {
  const d = new Date(ts * 1000), t = new Date(), y = new Date(Date.now() - 86400000);
  if (d.toDateString() === t.toDateString()) return 'Today';
  if (d.toDateString() === y.toDateString()) return 'Yesterday';
  return d.toLocaleDateString([], { weekday: 'long', day: 'numeric', month: 'long' });
}

function setMeeting(m) {
  const wasRec = meeting.phase === 'recording';
  meeting = m;
  tickBase = { at: performance.now(), ms: m.elapsed_ms || 0 };
  if (m.phase === 'recording' && !wasRec) { meetSel = 'live'; meetView = 'list'; }
  window.renderMeetings();
}
function meetErr(msg) { $('meetErr').textContent = msg || ''; $('meetErr').classList.toggle('hidden', !msg); }

window.loadMeetings = async function () {
  try { meetings = await invoke('meetings_list'); } catch (e) { meetings = []; }
  if (meetSel === null && meetings.length) await openMeeting(meetings[0].id, false);
  window.renderMeetings();
};

async function openMeeting(id, render = true) {
  meetSel = id; renaming = false;
  if (id === 'live') { meetOpen = null; if (render) window.renderMeetings(); return; }
  try { meetOpen = await invoke('meeting_get', { id }); } catch (e) { meetOpen = null; meetErr(String(e)); }
  if (render) window.renderMeetings();
}

window.renderMeetings = function () {
  if (!state) return;
  const rec = meeting.phase === 'recording', saving = meeting.phase === 'saving';
  $('recDot').classList.toggle('hidden', !rec);
  $('meetLive').classList.toggle('hidden', !rec);
  $('meetSaving').classList.toggle('hidden', !saving);
  $('meetStart').classList.toggle('hidden', rec || saving || meetView === 'settings');
  $('meetLiveTitle').textContent = meeting.title || 'Recording';
  if (meeting.call) $('meetLiveTitle').textContent += ' · stops when the call ends';
  $('meetPause').textContent = meeting.paused ? 'Resume' : 'Pause';
  $('meetMute').textContent = meeting.muted ? 'Unmute my mic' : 'Mute my mic';
  $('meetClock').classList.toggle('paused', !!meeting.paused);
  $('themErr').textContent = meeting.them_error ? `Recording your microphone only. ${meeting.them_error}` : '';
  $('themErr').classList.toggle('hidden', !meeting.them_error);

  // settings subpage
  const settings = meetView === 'settings';
  $('meetSettings').classList.toggle('hidden', !settings);
  $('meetSplit').classList.toggle('hidden', settings);
  $('meetBack').classList.toggle('hidden', !settings);
  $('meetSettingsBtn').classList.toggle('hidden', settings);
  $('meetSearchBox').classList.toggle('hidden', settings);
  $('h-meetings').textContent = settings ? 'Meeting settings' : 'Meetings';
  const l = langOf(rec ? meeting.lang : state.settings.language);
  $('meetLang').textContent = l.native !== l.name ? `${l.native} ${l.name}` : l.name;
  $('screenRow').classList.toggle('hidden', !(state.permissions.platform === 'macos' && !state.permissions.screen_recording));
  $('retention').value = state.settings.meeting_retention || 'forever';
  $('callDetection').value = state.settings.call_detection || 'ask';
  $('stopWhenEnds').setAttribute('aria-checked', String(state.settings.stop_when_call_ends !== false));
  const ignored = state.settings.call_ignore || [];
  $('callIgnoreRow').classList.toggle('hidden', !ignored.length);
  $('callIgnoreList').textContent = ignored.map(appName).join(', ');
  if (state.permissions.platform === 'windows') $('callDetectDesc').textContent = 'Noticing calls automatically is coming to Windows; start recordings here or from the tray for now';
  $('meetDir').textContent = state.meetings_dir ? `Saved in ${state.meetings_dir}` : '';
  if (!settings) { renderMeetList(); renderMeetDetail(); }
};

function renderMeetList() {
  const box = $('meetList'); box.replaceChildren();
  const q = meetQuery.trim().toLowerCase();
  if (meeting.phase === 'recording') {
    box.append(el('button', { class: 'item', role: 'option', 'aria-selected': String(meetSel === 'live'), onmousedown: () => openMeeting('live') },
      el('div', { class: 't', textContent: meeting.title || 'Recording now' }),
      el('div', { class: 'm' }, el('span', { class: 'badge live', textContent: 'LIVE' }), el('span', { textContent: fmtClock(meeting.elapsed_ms || 0) }))));
  }
  const shown = meetings.filter((m) => !q || m.title.toLowerCase().includes(q) || langOf(m.lang).name.toLowerCase().includes(q));
  if (!meetings.length && meeting.phase !== 'recording') {
    box.append(el('div', { class: 'empty' }, el('div', {}, el('b', { textContent: 'No meetings yet' }), 'Press Record when a call starts. No bot joins: your mic is You, the call audio is Them.')));
    return;
  }
  if (!shown.length && q) box.append(el('div', { class: 'empty' }, el('div', {}, el('b', { textContent: `Nothing matches "${meetQuery}"` }), el('button', { class: 'btn', textContent: 'Clear search', onclick: () => { meetQuery = ''; $('meetSearch').value = ''; renderMeetList(); } }))));
  let day = '';
  for (const m of shown) {
    const d = dayLabel(m.started_at);
    if (d !== day) { day = d; box.append(el('div', { class: 'day', textContent: d })); }
    box.append(el('button', { class: 'item', role: 'option', 'aria-selected': String(meetSel === m.id), onmousedown: () => openMeeting(m.id) },
      el('div', { class: 't', textContent: m.title }),
      el('div', { class: 'm' }, el('span', { class: 'badge', textContent: langOf(m.lang).name }),
        el('span', { textContent: new Date(m.started_at * 1000).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }) }), el('span', { textContent: '· ' + fmtClock(m.duration_ms) }))));
  }
}

function turns(segs, live) {
  const box = el('div', { class: 'turns' });
  if (!segs.length) box.append(el('div', { class: 'doc small', textContent: live ? 'Lines appear here a moment after each person finishes speaking.' : 'Nothing was transcribed.' }));
  for (const s of segs) box.append(el('div', { class: 'turn ' + s.track },
    el('div', { class: 'w', textContent: `${s.track === 'you' ? 'You' : 'Them'}\n${fmtClock(s.start_ms)}` }), el('div', { class: 't', textContent: s.text })));
  return box;
}

function renderMeetDetail() {
  const d = $('meetDetail');
  const nearBottom = d.scrollHeight - d.scrollTop - d.clientHeight < 60;
  d.replaceChildren();
  if (meetSel === 'live' && meeting.phase !== 'idle') {
    d.append(el('div', { class: 'detail-head' }, el('h2', { textContent: meeting.title || 'Recording now' })),
      el('div', { class: 'meta', textContent: `${langOf(meeting.lang).name} · live` }), turns(lines, true));
    if (nearBottom) d.scrollTop = d.scrollHeight;
    return;
  }
  const m = meetOpen;
  if (!m) { d.append(el('div', { class: 'empty', textContent: meetings.length ? 'Select a meeting' : '' })); return; }
  const meta = m.meta, l = langOf(meta.lang);
  const head = el('div', { class: 'detail-head' });
  if (renaming) {
    const inp = el('input', { type: 'text', class: 'inline-title', value: meta.title, 'aria-label': 'Meeting title' });
    const done = async (keep) => {
      if (!renaming) return; renaming = false;
      if (keep && inp.value.trim() && inp.value.trim() !== meta.title) {
        try { meetOpen = await invoke('meeting_rename', { id: meta.id, title: inp.value }); toast('Renamed'); meetings = await invoke('meetings_list'); } catch (e) { toast(String(e), true); }
      }
      window.renderMeetings();
    };
    inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') done(true); if (e.key === 'Escape') done(false); });
    inp.addEventListener('blur', () => done(true));
    head.append(inp);
    setTimeout(() => { inp.focus(); inp.select(); }, 0);
  } else {
    head.append(el('h2', { textContent: meta.title, title: 'Double-click to rename', ondblclick: () => { renaming = true; renderMeetDetail(); } }),
      el('button', { class: 'btn primary', textContent: 'Copy transcript', onclick: () => { invoke('copy_text', { text: toMarkdown(m) }); toast('Copied as Markdown'); } }),
      el('button', { class: 'btn', textContent: 'Show in folder', onclick: () => invoke('meeting_reveal', { id: meta.id }) }));
    const wrap = el('div', { class: 'menu-wrap' });
    const menu = el('div', { class: 'menu hidden', role: 'menu' },
      el('button', { role: 'menuitem', textContent: 'Rename', onclick: () => { renaming = true; renderMeetDetail(); } }),
      el('div', { class: 'sep' }),
      el('button', { role: 'menuitem', class: 'danger', textContent: 'Delete meeting…', onclick: () => removeMeeting(meta) }));
    wrap.append(el('button', { class: 'icon-btn', 'aria-label': 'More', 'aria-haspopup': 'menu', onclick: () => menu.classList.toggle('hidden'),
      innerHTML: '<svg viewBox="0 0 16 16"><path d="M4 8h.01M8 8h.01M12 8h.01" stroke-width="2.4"/></svg>' }), menu);
    head.append(wrap);
  }
  const words = m.segments.reduce((n, s) => n + s.text.split(/\s+/).filter(Boolean).length, 0);
  d.append(head, el('div', { class: 'meta', textContent: `${new Date(meta.started_at * 1000).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })} · ${fmtClock(meta.duration_ms)} · ${l.name} · ${words} words` }), turns(m.segments, false));
}

async function removeMeeting(meta) {
  if (!(await confirmDanger(`Delete "${meta.title}"?`, 'Its transcript files are removed from your computer. This can\'t be undone.'))) return;
  try { meetings = await invoke('meeting_delete', { id: meta.id }); toast('Deleted'); } catch (e) { meetErr(String(e)); }
  meetSel = null; meetOpen = null;
  if (meetings.length) await openMeeting(meetings[0].id, false);
  window.renderMeetings();
}

function toMarkdown(m) {
  const out = [`# ${m.meta.title}`, ''];
  let last = null;
  for (const s of m.segments) {
    out.push(s.track === last ? s.text : `**${s.track === 'you' ? 'You' : 'Them'}** · ${fmtClock(s.start_ms)}  \n${s.text}`, '');
    last = s.track;
  }
  return out.join('\n');
}

// ---- controls ---------------------------------------------------------------------------------------------
$('meetStart').addEventListener('click', async () => {
  meetErr(''); lines = [];
  try { setMeeting(await invoke('meeting_start', { title: $('meetTitle').value })); $('meetTitle').value = ''; }
  catch (e) { meetErr(String(e)); }
});
$('meetStop').addEventListener('click', async () => setMeeting(await invoke('meeting_stop')));
$('meetPause').addEventListener('click', async () => setMeeting(await invoke('meeting_pause', { paused: !meeting.paused })));
$('meetMute').addEventListener('click', async () => setMeeting(await invoke('meeting_mute', { muted: !meeting.muted })));
$('allowScreen').addEventListener('click', () => invoke('request_permission', { kind: 'screen-recording' }));
$('openMeetFolder').addEventListener('click', () => invoke('meeting_reveal', { id: '' }));
$('retention').addEventListener('change', (e) => save({ meeting_retention: e.target.value }));
$('callDetection').addEventListener('change', (e) => save({ call_detection: e.target.value }));
$('stopWhenEnds').addEventListener('click', () => save({ stop_when_call_ends: state.settings.stop_when_call_ends === false }));
$('callIgnoreClear').addEventListener('click', () => save({ call_ignore: [] }));
const APP_NAMES = { 'us.zoom.xos': 'Zoom', 'com.microsoft.teams2': 'Microsoft Teams', 'com.tinyspeck.slackmacgap': 'Slack', 'com.google.Chrome': 'Chrome', 'com.apple.Safari': 'Safari', 'com.apple.WebKit.GPU': 'Safari', 'com.microsoft.edgemac': 'Edge', 'org.mozilla.firefox': 'Firefox', 'com.brave.Browser': 'Brave', 'company.thebrowser.Browser': 'Arc', 'com.apple.FaceTime': 'FaceTime', 'net.whatsapp.WhatsApp': 'WhatsApp', 'com.hnc.Discord': 'Discord' };
function appName(id) { return APP_NAMES[id] || id; }
$('meetSettingsBtn').addEventListener('click', () => { meetView = 'settings'; window.renderMeetings(); });
$('meetBack').addEventListener('click', () => { meetView = 'list'; window.renderMeetings(); });
$('meetSearch').addEventListener('input', (e) => { meetQuery = e.target.value; renderMeetList(); });
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && meetView === 'settings' && pane === 'meetings' && $('confirm').classList.contains('hidden')) { meetView = 'list'; window.renderMeetings(); } });

// ---- events -----------------------------------------------------------------------------------------------
listen('meeting-state', (e) => setMeeting(e.payload));
listen('meeting-segment', (e) => { lines.push(e.payload); if (meetSel === 'live') renderMeetDetail(); });
listen('meeting-level', (e) => {
  const { track, level } = e.payload;
  const bar = $(track === 'you' ? 'lvYou' : 'lvThem');
  if (bar) bar.style.width = `${Math.round(Math.min(1, level) * 100)}%`;
});
listen('meeting-saved', async (e) => { meetings = await invoke('meetings_list'); await openMeeting(e.payload.id); toast('Meeting saved'); });
listen('meeting-error', (e) => { meetErr(e.payload.message); go('meetings'); });

setInterval(() => {
  if (meeting.phase !== 'recording' || meeting.paused) return;
  const ms = tickBase.ms + (performance.now() - tickBase.at);
  $('meetClock').textContent = fmtClock(ms);
}, 250);

invoke('meeting_state').then(setMeeting).catch(() => {});
