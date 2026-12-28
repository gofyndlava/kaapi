// Meetings tab: record a call (You = mic, Them = call audio), live transcript, past meetings, retention.
// Shares `state`, `save`, `el`, `invoke`, `listen` and `$` with app.js.

let meeting = { phase: 'idle', paused: false, muted: false, elapsed_ms: 0, them_error: null };
let lines = [];                 // live transcript lines
let shownMeeting = null;        // a past meeting opened from the list
let meetings = [];
let tickBase = { at: 0, ms: 0 };

const fmtClock = (ms) => {
  const s = Math.floor(ms / 1000), h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = s % 60;
  const p = (n) => String(n).padStart(2, '0');
  return h ? `${h}:${p(m)}:${p(x)}` : `${p(m)}:${p(x)}`;
};
const langName = (code) => (state && state.languages.find((l) => l.code === code)) || { name: code, native: '' };

function showTab(name) {
  for (const t of ['dictation', 'meetings']) {
    $('tab-' + t).classList.toggle('hidden', t !== name);
    $('tabBtn-' + t).setAttribute('aria-selected', String(t === name));
  }
  if (name === 'meetings') loadList();
}
document.querySelectorAll('.tabs [data-tab]').forEach((b) => b.addEventListener('click', () => showTab(b.dataset.tab)));

function setMeeting(m) {
  meeting = m;
  tickBase = { at: performance.now(), ms: m.elapsed_ms || 0 };
  window.renderMeetings();
}

function meetErr(msg) {
  $('meetErr').textContent = msg || '';
  $('meetErr').classList.toggle('hidden', !msg);
}

window.renderMeetings = function () {
  if (!state) return;
  const rec = meeting.phase === 'recording', saving = meeting.phase === 'saving';
  const l = langName(rec ? meeting.lang : state.settings.language);
  $('meetLang').textContent = `${l.native} ${l.name}`;
  $('recDot').classList.toggle('hidden', !rec);
  $('meetIdle').classList.toggle('hidden', rec || saving);
  $('meetLive').classList.toggle('hidden', !rec);
  $('meetSaving').classList.toggle('hidden', !saving);
  $('screenRow').classList.toggle('hidden', !(state.permissions.platform === 'macos' && !state.permissions.screen_recording));
  $('meetLiveTitle').textContent = meeting.title ? `· ${meeting.title}` : '';
  $('meetPause').textContent = meeting.paused ? 'Resume' : 'Pause';
  $('meetMute').textContent = meeting.muted ? 'Unmute my mic' : 'Mute my mic';
  $('meetClock').classList.toggle('paused', !!meeting.paused);
  $('themErr').textContent = meeting.them_error ? `Recording your microphone only. ${meeting.them_error}` : '';
  $('themErr').classList.toggle('hidden', !meeting.them_error);
  $('retention').value = state.settings.meeting_retention || 'forever';
  $('meetDir').textContent = state.meetings_dir ? `Saved in ${state.meetings_dir}` : '';
  renderTranscript();
};

function renderTranscript() {
  const live = meeting.phase !== 'idle';
  const src = live ? lines : shownMeeting ? shownMeeting.segments : null;
  $('transcriptBox').classList.toggle('hidden', !src);
  $('transcriptActions').classList.toggle('hidden', live || !shownMeeting);
  if (!src) return;
  $('transcriptHead').textContent = live ? 'Live transcript' : shownMeeting.meta.title;
  const box = $('transcript');
  const nearBottom = box.scrollHeight - box.scrollTop - box.clientHeight < 40;
  box.replaceChildren();
  if (!src.length) box.append(el('div', { class: 'empty', textContent: live ? 'Lines appear here a moment after each person finishes speaking.' : 'Nothing was transcribed.' }));
  for (const s of src) {
    box.append(el('div', { class: 'line ' + s.track },
      el('div', { class: 'w', textContent: `${s.track === 'you' ? 'You' : 'Them'}\n${fmtClock(s.start_ms)}` }),
      el('div', { class: 't', textContent: s.text })));
  }
  if (live && nearBottom) box.scrollTop = box.scrollHeight;
}

async function loadList() {
  try { meetings = await invoke('meetings_list'); } catch (e) { meetings = []; }
  const box = $('meetList'); box.replaceChildren();
  if (!meetings.length) { box.append(el('div', { class: 'm', textContent: 'Recorded meetings will appear here.' })); return; }
  for (const m of meetings) {
    const l = langName(m.lang);
    box.append(el('div', { class: 'item' },
      el('div', { class: 't' }, m.title,
        el('div', { class: 'm', textContent: `${new Date(m.started_at * 1000).toLocaleString()} · ${fmtClock(m.duration_ms)} · ${l.name}` })),
      el('button', { textContent: 'View', onclick: () => openMeeting(m.id) }),
      el('button', { textContent: 'Delete', onclick: () => removeMeeting(m) })));
  }
}

async function openMeeting(id) {
  try { shownMeeting = await invoke('meeting_get', { id }); } catch (e) { meetErr(String(e)); return; }
  renderTranscript();
  $('transcriptBox').scrollIntoView({ behavior: 'smooth', block: 'start' });
}

async function removeMeeting(m) {
  if (!confirm(`Delete "${m.title}"? Its transcript files are removed from your computer.`)) return;
  try { await invoke('meeting_delete', { id: m.id }); } catch (e) { meetErr(String(e)); }
  if (shownMeeting && shownMeeting.meta.id === m.id) shownMeeting = null;
  renderTranscript();
  loadList();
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

// ---- controls --------------------------------------------------------------------------------------
$('meetStart').addEventListener('click', async () => {
  meetErr('');
  lines = []; shownMeeting = null;
  try { setMeeting(await invoke('meeting_start', { title: $('meetTitle').value })); }
  catch (e) { meetErr(String(e)); }
});
$('meetStop').addEventListener('click', async () => setMeeting(await invoke('meeting_stop')));
$('meetPause').addEventListener('click', async () => setMeeting(await invoke('meeting_pause', { paused: !meeting.paused })));
$('meetMute').addEventListener('click', async () => setMeeting(await invoke('meeting_mute', { muted: !meeting.muted })));
$('allowScreen').addEventListener('click', () => invoke('request_permission', { kind: 'screen-recording' }));
$('openMeetFolder').addEventListener('click', () => invoke('meeting_reveal', { id: '' }));
$('revealMeeting').addEventListener('click', () => shownMeeting && invoke('meeting_reveal', { id: shownMeeting.meta.id }));
$('copyTranscript').addEventListener('click', (ev) => {
  if (!shownMeeting) return;
  invoke('copy_text', { text: toMarkdown(shownMeeting) });
  ev.target.textContent = 'Copied'; setTimeout(() => (ev.target.textContent = 'Copy as Markdown'), 1200);
});
$('retention').addEventListener('change', (e) => save({ meeting_retention: e.target.value }));

// ---- events ----------------------------------------------------------------------------------------
listen('meeting-state', (e) => setMeeting(e.payload));
listen('meeting-segment', (e) => { lines.push(e.payload); renderTranscript(); });
listen('meeting-level', (e) => {
  const { track, level } = e.payload;
  const bar = $(track === 'you' ? 'lvYou' : 'lvThem');
  if (bar) bar.style.width = `${Math.round(Math.min(1, level) * 100)}%`;
});
listen('meeting-saved', async (e) => {
  await loadList();
  await openMeeting(e.payload.id);
});
listen('meeting-error', (e) => { meetErr(e.payload.message); showTab('meetings'); });

// clock
setInterval(() => {
  if (meeting.phase !== 'recording' || meeting.paused) return;
  $('meetClock').textContent = fmtClock(tickBase.ms + (performance.now() - tickBase.at));
}, 250);

invoke('meeting_state').then(setMeeting).catch(() => {});
