const { JSDOM } = require('jsdom'); const fs = require('fs'); const assert = require('assert');
const UI = require('path').join(__dirname, '..', '..', 'ui') + '/';
const langs = [["kn","Kannada","ಕನ್ನಡ","ta-te-kn-ml"],["te","Telugu","తెలుగు","ta-te-kn-ml"],["ta","Tamil","தமிழ்","ta-te-kn-ml"],["hi","Hindi","हिन्दी","hi-mr-ur"]].map(([code,name,native,pack])=>({code,name,native,pack}));
function makeState(over = {}) {
  return Object.assign({ version: '0.1.0', settings: { shortcut: 'Ctrl+Shift+Space', mode: 'both', language: 'kn', auto_paste: true, overlay: true, onboarded: false, launch_at_login: false, history_limit: 200, meetings_dir: '', meeting_retention: 'forever' },
    languages: langs, packs: [{ name: 'ta-te-kn-ml', installed: true, downloading: false, size_mb: 37 }, { name: 'hi-mr-ur', installed: false, downloading: false, size_mb: 30 }],
    permissions: { platform: 'macos', microphone: true, accessibility: false, screen_recording: false }, history: [{ ts: 1766000000, lang: 'kn', text: 'ನಮಸ್ಕಾರ' }], shortcut_error: null, data_dir: '/x', meetings_dir: '/Users/me/Documents/Kaapi Meetings' }, over);
}
const MEET = { id: '2026-12-28 1530 Weekly sync', title: 'Weekly sync', lang: 'kn', started_at: 1766935800, duration_ms: 754000, tags: [], app_version: '0.1.0' };
const FULL = { meta: MEET, segments: [{ track: 'you', start_ms: 1000, end_ms: 3000, text: 'ನಮಸ್ಕಾರ ಎಲ್ಲರಿಗೂ' }, { track: 'them', start_ms: 4000, end_ms: 6000, text: 'ಸರಿ, ಮುಂದುವರಿಸೋಣ' }] };
async function boot(state, opts = {}) {
  const calls = []; let st = state; const handlers = {};
  let meet = { phase: 'idle', paused: false, muted: false, elapsed_ms: 0, them_error: null, segments: 0 };
  let list = opts.meetings || [];
  const html = fs.readFileSync(UI + 'index.html', 'utf8').replace('<script src="app.js"></script>', '').replace('<script src="meetings.js"></script>', '');
  const dom = new JSDOM(html, { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window;
  w.__TAURI__ = { core: { invoke: async (cmd, args) => {
      calls.push([cmd, args]);
      switch (cmd) {
        case 'get_state': return st;
        case 'save_settings': st = { ...st, settings: args.settings }; return st;
        case 'check_permissions': return st.permissions;
        case 'meeting_state': return meet;
        case 'meeting_start': if (opts.startError) throw opts.startError; meet = { phase: 'recording', id: MEET.id, title: args.title || 'Afternoon meeting', lang: st.settings.language, paused: false, muted: false, elapsed_ms: 0, them_error: opts.themError || null, segments: 0 }; return meet;
        case 'meeting_pause': meet = { ...meet, paused: args.paused }; return meet;
        case 'meeting_mute': meet = { ...meet, muted: args.muted }; return meet;
        case 'meeting_stop': meet = { ...meet, phase: 'saving' }; return meet;
        case 'meetings_list': return list;
        case 'meeting_get': return FULL;
        case 'meeting_delete': list = list.filter((m) => m.id !== args.id); return list;
        default: return null;
      }
    } },
    event: { listen: (n, f) => { handlers[n] = f; } } };
  w.alert = () => {}; w.confirm = () => true;
  w.HTMLElement.prototype.scrollIntoView = () => {};
  // classic <script>s share one global scope; eval them together to get the same in jsdom
  w.eval(fs.readFileSync(UI + 'app.js', 'utf8') + '\n' + fs.readFileSync(UI + 'meetings.js', 'utf8'));
  await new Promise(r => setTimeout(r, 50));
  return { w, d: w.document, calls, handlers, get st() { return st; }, set meet(v) { meet = v; } };
}
const tick = (ms = 20) => new Promise(r => setTimeout(r, ms));
(async () => {
  let t = await boot(makeState());
  assert.equal(t.d.querySelectorAll('#langs .chip').length, 4, 'language chips');
  assert(t.d.querySelector('#langs .chip.sel').textContent.includes('Kannada'));
  assert(t.d.querySelectorAll('#langs .chip.missing').length === 1, 'Hindi flagged as not downloaded');
  assert.equal(t.d.getElementById('shortcut').textContent, '⌃⇧Space', 'mac-style shortcut');
  const rows = t.d.querySelectorAll('#checklist .row').length; assert.equal(rows, 3, 'model + mic + accessibility on macOS');
  assert(!t.d.getElementById('checklist').classList.contains('hidden'));
  console.log('ok  render, chips, macOS checklist');

  // clicking Telugu saves language
  t.d.querySelectorAll('#langs .chip')[1].click(); await new Promise(r => setTimeout(r, 20));
  assert.equal(t.st.settings.language, 'te'); console.log('ok  switching language saves settings');

  // shortcut capture: Ctrl+Alt+K
  t.d.getElementById('changeShortcut').click();
  assert(t.d.getElementById('shortcut').classList.contains('capturing'));
  const ev = (init) => new t.w.KeyboardEvent('keydown', Object.assign({ bubbles: true, cancelable: true }, init));
  t.w.dispatchEvent(ev({ code: 'ControlLeft', key: 'Control', ctrlKey: true }));           // lone modifier: ignored
  assert(t.d.getElementById('shortcut').classList.contains('capturing'), 'still waiting after lone modifier');
  t.w.dispatchEvent(ev({ code: 'KeyK', key: 'k', ctrlKey: true, altKey: true })); await new Promise(r => setTimeout(r, 20));
  assert.equal(t.st.settings.shortcut, 'Ctrl+Alt+K'); console.log('ok  shortcut recorder -> Ctrl+Alt+K');
  // bare letter rejected, F-key accepted, Escape cancels
  t.d.getElementById('changeShortcut').click(); t.w.dispatchEvent(ev({ code: 'KeyA', key: 'a' }));
  assert(t.d.getElementById('shortcut').classList.contains('capturing'), 'bare letter rejected');
  t.w.dispatchEvent(ev({ code: 'F5', key: 'F5' })); await new Promise(r => setTimeout(r, 20));
  assert.equal(t.st.settings.shortcut, 'F5');
  t.d.getElementById('changeShortcut').click(); t.w.dispatchEvent(ev({ code: 'Escape', key: 'Escape' }));
  assert(!t.d.getElementById('shortcut').classList.contains('capturing')); console.log('ok  bare letter rejected, F5 accepted, Esc cancels');

  // all permissions granted + model installed -> "all set", and onboarding flag is saved
  t = await boot(makeState({ permissions: { platform: 'macos', microphone: true, accessibility: true } }));
  assert(!t.d.getElementById('allset').classList.contains('hidden'));
  assert(t.d.getElementById('allset').textContent.includes('Kannada'));
  assert(t.calls.some(c => c[0] === 'save_settings' && c[1].settings.onboarded === true), 'onboarded saved'); console.log('ok  all-set state saves onboarded');

  // Windows: no permission rows; Linux shows Wayland hint
  t = await boot(makeState({ permissions: { platform: 'windows', microphone: true, accessibility: true } }));
  assert.equal(t.d.getElementById('shortcut').textContent, 'Ctrl+Shift+Space');
  t = await boot(makeState({ permissions: { platform: 'linux', microphone: true, accessibility: true } }));
  assert(!t.d.getElementById('linuxHint').classList.contains('hidden')); console.log('ok  Windows / Linux variants');

  // download progress renders a bar; history copy; options
  t = await boot(makeState({ packs: [{ name: 'ta-te-kn-ml', installed: true, downloading: false, size_mb: 37 }, { name: 'hi-mr-ur', installed: false, downloading: true, size_mb: 30 }] }));
  t.handlers['download-progress']({ payload: { pack: 'hi-mr-ur', done: 15, total: 30 } });
  assert(t.d.querySelector('#packs .bar i').getAttribute('style').includes('50%')); console.log('ok  download progress bar 50%');
  t.d.getElementById('autoPaste').click(); await new Promise(r => setTimeout(r, 20));
  assert.equal(t.st.settings.auto_paste, false); console.log('ok  option toggle saved');

  // ---- Meetings tab ----
  t = await boot(makeState(), { meetings: [MEET] });
  const $ = (id) => t.d.getElementById(id);
  const hidden = (id) => $(id).classList.contains('hidden');
  assert(hidden('tab-meetings') && !hidden('tab-dictation'), 'dictation tab first');
  t.d.querySelector('[data-tab=meetings]').click(); await tick();
  assert(!hidden('tab-meetings') && hidden('tab-dictation'), 'switches to meetings');
  assert.equal($('tabBtn-meetings').getAttribute('aria-selected'), 'true');
  assert($('meetLang').textContent.includes('Kannada'), 'shows meeting language');
  assert(!hidden('screenRow'), 'macOS without Screen Recording shows the Allow row');
  assert.equal(t.d.querySelectorAll('#meetList .item').length, 1, 'past meeting listed');
  assert($('meetList').textContent.includes('12:34'), 'duration shown');
  console.log('ok  meetings tab, language, screen-recording row, past list');

  $('meetTitle').value = 'Standup'; $('meetStart').click(); await tick();
  assert(t.calls.some(c => c[0] === 'meeting_start' && c[1].title === 'Standup'));
  assert(!hidden('meetLive') && hidden('meetIdle'), 'live view while recording');
  assert(!hidden('recDot'), 'red dot on the tab');
  assert($('meetLiveTitle').textContent.includes('Standup'));
  t.handlers['meeting-level']({ payload: { track: 'them', level: 0.5 } });
  assert.equal($('lvThem').style.width, '50%');
  t.handlers['meeting-segment']({ payload: { track: 'you', start_ms: 1000, end_ms: 3000, text: 'ನಮಸ್ಕಾರ' } });
  t.handlers['meeting-segment']({ payload: { track: 'them', start_ms: 65000, end_ms: 67000, text: 'ನಮಸ್ತೆ' } });
  assert.equal(t.d.querySelectorAll('#transcript .line').length, 2);
  assert(t.d.querySelector('#transcript .line.them').textContent.includes('01:05'));
  console.log('ok  start recording, level meter, live transcript lines');

  $('meetPause').click(); await tick(); assert.equal($('meetPause').textContent, 'Resume');
  $('meetMute').click(); await tick(); assert.equal($('meetMute').textContent, 'Unmute my mic');
  $('meetStop').click(); await tick();
  assert(!hidden('meetSaving') && hidden('meetLive'), 'saving view after stop');
  t.meet = { phase: 'idle' }; t.handlers['meeting-state']({ payload: { phase: 'idle', paused: false, muted: false, elapsed_ms: 0 } });
  await t.handlers['meeting-saved']({ payload: { id: MEET.id, dir: '/x' } }); await tick();
  assert.equal($('transcriptHead').textContent, 'Weekly sync', 'saved meeting opens');
  assert(!hidden('transcriptActions'), 'copy / show buttons for a saved meeting');
  console.log('ok  pause, mute, stop, saved meeting opens');

  $('retention').value = 'week'; $('retention').dispatchEvent(new t.w.Event('change')); await tick();
  assert.equal(t.st.settings.meeting_retention, 'week'); console.log('ok  retention saved');
  t.d.querySelector('#meetList .item button:last-child').click(); await tick(50);
  assert(t.calls.some(c => c[0] === 'meeting_delete' && c[1].id === MEET.id));
  assert.equal(t.d.querySelectorAll('#meetList .item').length, 0); console.log('ok  delete meeting');

  // mic-only warning, start error, Windows hides the Screen Recording row
  t = await boot(makeState({ permissions: { platform: 'windows', microphone: true, accessibility: true, screen_recording: true } }), { themError: 'No speakers found' });
  t.d.getElementById('meetStart').click(); await tick();
  assert(!t.d.getElementById('themErr').classList.contains('hidden') && t.d.getElementById('themErr').textContent.includes('microphone only'));
  assert(t.d.getElementById('screenRow').classList.contains('hidden'));
  t = await boot(makeState(), { startError: 'Download the Hindi model first' });
  t.d.getElementById('meetStart').click(); await tick();
  assert.equal(t.d.getElementById('meetErr').textContent, 'Download the Hindi model first');
  console.log('ok  mic-only warning, start error shown inline');

  console.log('\nALL UI TESTS PASSED'); process.exit(0);
})().catch(e => { console.error('FAIL', e); process.exit(1); });
