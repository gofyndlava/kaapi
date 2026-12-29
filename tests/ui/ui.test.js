// Behaviour tests for the settings window (ui/), run in jsdom with an in-memory backend.
// For screenshots and a real-browser click-through, see tests/ui/preview.py.
const { JSDOM } = require('jsdom'); const fs = require('fs'); const assert = require('assert');
const UI = require('path').join(__dirname, '..', '..', 'ui') + '/';
const now = Math.floor(Date.now() / 1000);
const langs = [['kn', 'Kannada', 'ಕನ್ನಡ', 'ta-te-kn-ml'], ['te', 'Telugu', 'తెలుగు', 'ta-te-kn-ml'], ['ta', 'Tamil', 'தமிழ்', 'ta-te-kn-ml'], ['hi', 'Hindi', 'हिन्दी', 'hi-mr-ur'], ['bn', 'Bengali', 'বাংলা', 'bn'], ['en', 'English', 'English', 'en-es-it-pt']]
  .map(([code, name, native, pack]) => ({ code, name, native, pack }));
function makeState(over = {}) {
  return Object.assign({
    version: '0.2.0',
    settings: { shortcut: 'option', version: 1, mode: 'both', language: 'kn', auto_paste: true, overlay: true, onboarded: true, launch_at_login: false,
      history_limit: 200, meetings_dir: '', meeting_retention: 'forever', history_retention: 'week', microphone: '', prefer_builtin_mic: true,
      sounds: 'soft', sound_volume: 0.5, indicator: 'top', show_in_dock: true, paste_last_shortcut: 'option+shift+v', call_detection: 'ask', stop_when_call_ends: true, call_ignore: ['us.zoom.xos'] },
    languages: langs,
    packs: [{ name: 'ta-te-kn-ml', installed: true, downloading: false, size_mb: 37, bundled: true }, { name: 'hi-mr-ur', installed: true, downloading: false, size_mb: 30, bundled: true },
      { name: 'bn', installed: false, downloading: false, size_mb: 34, bundled: false }, { name: 'en-es-it-pt', installed: true, downloading: false, size_mb: 31, bundled: true }],
    permissions: { platform: 'macos', microphone: true, accessibility: true, screen_recording: false },
    history: [{ id: 3, ts: now - 30, lang: 'kn', text: 'ನಮಸ್ಕಾರ', secs: 2.1, pack: 'ta-te-kn-ml' }, { id: 2, ts: now - 600, lang: 'en', text: 'Send the build after lunch', secs: 3, pack: 'en-es-it-pt' },
      { id: 1, ts: now - 9000, lang: 'hi', text: 'कल मीटिंग है', secs: 2, pack: 'hi-mr-ur' }],
    shortcut_error: null, shortcut_display: '⌥', shortcut_listening: true, paste_last_display: '⌥⇧V',
    vocabulary: [{ term: 'Kaapi', misheard: ['coffee'] }], microphones: ['MacBook Pro Microphone', 'AirPods Pro'],
    data_dir: '/x', meetings_dir: '/Users/me/Documents/Kaapi Meetings',
  }, over);
}
const MEET = { id: 'm1', title: 'Weekly sync', lang: 'kn', started_at: now - 3600, duration_ms: 754000, tags: [], app_version: '0.2.0' };
const FULL = { meta: MEET, segments: [{ track: 'you', start_ms: 1000, end_ms: 3000, text: 'ನಮಸ್ಕಾರ ಎಲ್ಲರಿಗೂ' }, { track: 'them', start_ms: 4000, end_ms: 6000, text: 'ಸರಿ, ಮುಂದುವರಿಸೋಣ' }] };

async function boot(state, opts = {}) {
  const calls = []; let st = state; const handlers = {};
  let meet = { phase: 'idle', paused: false, muted: false, elapsed_ms: 0, them_error: null, segments: 0 };
  let list = opts.meetings ? opts.meetings.slice() : [];
  const html = fs.readFileSync(UI + 'index.html', 'utf8').replace('<script src="app.js"></script>', '').replace('<script src="meetings.js"></script>', '');
  const dom = new JSDOM(html, { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window;
  w.__TAURI__ = { core: { invoke: async (cmd, a) => {
      calls.push([cmd, a]);
      switch (cmd) {
        case 'get_state': return JSON.parse(JSON.stringify(st));
        case 'save_settings': st = { ...st, settings: a.settings }; return JSON.parse(JSON.stringify(st));
        case 'check_permissions': return st.permissions;
        case 'history_update': { const h = st.history.find((x) => x.id === a.id); h.original = h.original || h.text; h.text = a.text; return h; }
        case 'history_delete': st.history = st.history.filter((x) => x.id !== a.id); return st.history;
        case 'clear_history': st.history = []; return null;
        case 'vocabulary_save': st.vocabulary = a.entries; return a.entries;
        case 'meeting_state': return meet;
        case 'meeting_start': if (opts.startError) throw opts.startError; meet = { phase: 'recording', id: 'live', title: a.title || 'Afternoon meeting', lang: st.settings.language, paused: false, muted: false, elapsed_ms: 0, them_error: opts.themError || null, segments: 0 }; return meet;
        case 'meeting_pause': meet = { ...meet, paused: a.paused }; return meet;
        case 'meeting_mute': meet = { ...meet, muted: a.muted }; return meet;
        case 'meeting_stop': meet = { ...meet, phase: 'saving' }; return meet;
        case 'meetings_list': return list;
        case 'meeting_get': return FULL;
        case 'meeting_rename': FULL.meta = { ...FULL.meta, title: a.title }; list = list.map((m) => (m.id === a.id ? { ...m, title: a.title } : m)); return FULL;
        case 'meeting_delete': list = list.filter((m) => m.id !== a.id); return list;
        default: return null;
      }
    } },
    event: { listen: (n, f) => { handlers[n] = f; } } };
  w.HTMLElement.prototype.scrollIntoView = () => {};
  w.eval(fs.readFileSync(UI + 'app.js', 'utf8') + '\n' + fs.readFileSync(UI + 'meetings.js', 'utf8'));
  await tick(60);
  return { w, d: w.document, calls, handlers, get st() { return st; }, set meet(v) { meet = v; }, $: (id) => w.document.getElementById(id) };
}
const tick = (ms = 25) => new Promise((r) => setTimeout(r, ms));
const press = (el) => el.dispatchEvent(new el.ownerDocument.defaultView.MouseEvent('mousedown', { bubbles: true }));
const visible = (el) => !el.classList.contains('hidden');
const ok = (m) => console.log('ok  ' + m);

(async () => {
  // ---------------------------------------------------------------- General
  let t = await boot(makeState());
  assert(visible(t.$('pane-general')));
  assert.equal([...t.$('shortcut').querySelectorAll('kbd')].map((k) => k.textContent).join(''), '⌥', 'Hex default: hold Option');
  assert.equal(t.$('pasteLastKeys').querySelectorAll('kbd').length, 3, '⌥⇧V as three keycaps');
  assert(t.$('attention').classList.contains('hidden'), 'nothing needs attention');
  assert.equal(t.$('vocabCount').textContent, '1 term');
  assert.equal(t.$('microphone').options.length, 3, 'System default + 2 microphones');
  ok('General renders shortcut, paste-last, vocabulary count, microphones');

  t.$('autoPaste').click(); await tick();
  assert.equal(t.st.settings.auto_paste, false);
  t.d.querySelector('#indicator [data-v="bottom"]').click(); await tick();
  assert.equal(t.st.settings.indicator, 'bottom');
  t.d.querySelector('#indicator [data-v="off"]').click(); await tick();
  assert.equal(t.st.settings.overlay, false);
  t.$('language').value = 'en'; t.$('language').dispatchEvent(new t.w.Event('change')); await tick();
  assert.equal(t.st.settings.language, 'en');
  ok('switches, segmented indicator and language select save settings');

  // shortcut recording through the backend listener
  t.$('changeShortcut').click(); await tick();
  assert(t.calls.some((c) => c[0] === 'shortcut_capture_start' && c[1].which === 'dictate'));
  t.handlers['shortcut-capture']({ payload: { which: 'dictate', held: 'Right ⌥' } });
  assert.equal(t.$('shortcut').textContent, 'Right ⌥', 'live display while recording');
  t.st.settings = { ...t.st.settings, shortcut: 'option_right' }; t.st.shortcut_display = 'Right ⌥';
  t.handlers['shortcut-capture']({ payload: { which: 'dictate', done: true, display: 'Right ⌥' } }); await tick();
  assert(!t.$('shortcut').classList.contains('capturing'));
  t.$('changePasteLast').click(); await tick();
  assert(t.calls.some((c) => c[0] === 'shortcut_capture_start' && c[1].which === 'paste_last'));
  t.$('cancelPasteLast').click(); await tick();
  assert(t.calls.some((c) => c[0] === 'shortcut_capture_cancel'));
  ok('recording a new dictation / paste-last shortcut, and cancelling');

  // search settings
  t.$('find').value = 'bluetooth'; t.$('find').dispatchEvent(new t.w.Event('input'));
  assert(visible(t.$('results')) && t.$('results').querySelectorAll('button').length >= 1);
  t.$('results').querySelector('button').click(); await tick();
  assert(visible(t.$('pane-general')) && !visible(t.$('results')));
  t.$('find').value = 'keep meetings'; t.$('find').dispatchEvent(new t.w.Event('input'));
  t.$('results').querySelector('button').click(); await tick();
  assert(visible(t.$('pane-meetings')));
  ok('search settings finds rows and opens their pane');

  // ---------------------------------------------------------------- History CRUD
  t = await boot(makeState());
  press(t.d.querySelector('#nav [data-pane="history"]')); await tick();
  assert.equal(t.d.querySelectorAll('#histList .item').length, 3);
  press(t.d.querySelectorAll('#histList .item')[1]); await tick();
  assert(t.$('histDetail').textContent.includes('Send the build after lunch'));
  [...t.$('histDetail').querySelectorAll('button')].find((b) => b.textContent === 'Edit').click(); await tick();
  t.$('histDetail').querySelector('textarea').value = 'Send the build before lunch';
  [...t.$('histDetail').querySelectorAll('button')].find((b) => b.textContent === 'Save').click(); await tick(60);
  assert(t.$('histDetail').textContent.includes('before lunch') && t.$('histDetail').textContent.includes('As first transcribed'));
  ok('History: select, edit, save (original kept)');
  t.$('histSearch').value = 'lunch'; t.$('histSearch').dispatchEvent(new t.w.Event('input'));
  assert.equal(t.d.querySelectorAll('#histList .item').length, 1);
  t.$('histSearch').value = ''; t.$('histSearch').dispatchEvent(new t.w.Event('input'));
  ok('History: search');
  t.$('histDetail').querySelector('[aria-label="Delete dictation"]').click(); await tick();
  assert(visible(t.$('confirm'))); t.$('confirmNo').click(); await tick();
  assert.equal(t.d.querySelectorAll('#histList .item').length, 3, 'Cancel keeps it');
  t.$('histDetail').querySelector('[aria-label="Delete dictation"]').click(); await tick(); t.$('confirmYes').click(); await tick(60);
  assert.equal(t.d.querySelectorAll('#histList .item').length, 2);
  ok('History: delete is two-step');
  t.$('histMenuBtn').click(); t.d.querySelector('#histMenu [data-keep="month"]').click(); await tick(60);
  assert.equal(t.st.settings.history_retention, 'month');
  t.$('histClearAll').click(); await tick(); t.$('confirmYes').click(); await tick(60);
  assert(t.$('histList').textContent.includes('No dictations yet'));
  ok('History: retention menu and two-step Clear all');

  // ---------------------------------------------------------------- Vocabulary
  press(t.d.querySelector('#nav [data-pane="vocabulary"]')); await tick();
  assert.equal(t.d.querySelectorAll('.vrow').length, 1);
  t.$('vocabAdd').click(); await tick();
  const inputs = t.d.querySelectorAll('.vrow input');
  inputs[2].value = 'Rajinikanth'; inputs[2].dispatchEvent(new t.w.Event('input'));
  inputs[3].value = 'rajni, rajini kant'; inputs[3].dispatchEvent(new t.w.Event('input'));
  await tick(750);
  assert(t.st.vocabulary.some((v) => v.term === 'Rajinikanth' && v.misheard.join('|') === 'rajni|rajini kant'));
  ok('Vocabulary: add a term, saved when typing pauses');
  t.d.querySelector('.vrow [aria-label="Remove term"]').click(); await tick(60);
  assert(!t.st.vocabulary.some((v) => v.term === 'Kaapi'));
  ok('Vocabulary: remove');

  // ---------------------------------------------------------------- Languages
  press(t.d.querySelector('#nav [data-pane="languages"]')); await tick();
  assert(t.$('packs').textContent.includes('Included'));
  assert(t.$('packs').textContent.includes('Download · 34 MB'), 'Bengali downloads');
  [...t.d.querySelectorAll('.lang-row')].find((r) => r.textContent.includes('Hindi')).click(); await tick(60);
  assert.equal(t.st.settings.language, 'hi');
  ok('Languages: Included / Download, click a row to dictate in it');

  // ---------------------------------------------------------------- Meetings
  t = await boot(makeState(), { meetings: [MEET], themError: 'Screen Recording permission is needed to hear the call' });
  press(t.d.querySelector('#nav [data-pane="meetings"]')); await tick(80);
  assert(t.$('meetDetail').textContent.includes('Weekly sync') && t.$('meetDetail').textContent.includes('ಸರಿ, ಮುಂದುವರಿಸೋಣ'));
  ok('Meetings: list by day, newest opens with You / Them turns');
  t.$('meetStart').click(); await tick(60);
  assert(visible(t.$('meetLive')) && !visible(t.$('meetStart')) && visible(t.$('recDot')));
  assert(visible(t.$('themErr')), 'mic-only warning');
  t.handlers['meeting-level']({ payload: { track: 'you', level: 0.5 } });
  assert.equal(t.$('lvYou').style.width, '50%');
  t.handlers['meeting-segment']({ payload: { track: 'you', start_ms: 1000, end_ms: 2000, text: 'ನಮಸ್ಕಾರ' } });
  assert(t.$('meetDetail').textContent.includes('ನಮಸ್ಕಾರ'), 'live line shown');
  t.$('meetPause').click(); await tick(); assert.equal(t.$('meetPause').textContent, 'Resume');
  t.$('meetMute').click(); await tick(); assert.equal(t.$('meetMute').textContent, 'Unmute my mic');
  t.$('meetStop').click(); await tick(); assert(visible(t.$('meetSaving')));
  ok('Meetings: record, levels, live transcript, pause, mute, stop');
  t.handlers['meeting-state']({ payload: { phase: 'idle', paused: false, muted: false, elapsed_ms: 0 } });
  t.$('meetSettingsBtn').click(); await tick();
  assert(visible(t.$('meetSettings')) && visible(t.$('meetBack')) && visible(t.$('screenRow')));
  t.$('retention').value = 'week'; t.$('retention').dispatchEvent(new t.w.Event('change')); await tick();
  assert.equal(t.st.settings.meeting_retention, 'week');
  assert.equal(t.$('callDetection').value, 'ask');
  t.$('callDetection').value = 'auto'; t.$('callDetection').dispatchEvent(new t.w.Event('change')); await tick();
  assert.equal(t.st.settings.call_detection, 'auto');
  t.$('stopWhenEnds').click(); await tick();
  assert.equal(t.st.settings.stop_when_call_ends, false);
  assert(visible(t.$('callIgnoreRow')) && t.$('callIgnoreList').textContent === 'Zoom');
  t.$('callIgnoreClear').click(); await tick();
  assert.equal(t.st.settings.call_ignore.length, 0);
  t.$('meetBack').click(); await tick(); assert(visible(t.$('meetSplit')));
  ok('Meetings: settings subpage (call detection Ask/Auto/Off, stop when call ends, never list, retention) and back');
  t.$('meetDetail').querySelector('h2').dispatchEvent(new t.w.MouseEvent('dblclick', { bubbles: true })); await tick();
  const inp = t.$('meetDetail').querySelector('.inline-title'); inp.value = 'Standup, Monday';
  inp.dispatchEvent(new t.w.KeyboardEvent('keydown', { key: 'Enter' })); await tick(60);
  assert(t.$('meetDetail').querySelector('h2').textContent === 'Standup, Monday' && t.$('meetList').textContent.includes('Standup, Monday'));
  ok('Meetings: rename');
  [...t.$('meetDetail').querySelectorAll('.menu button')].find((b) => b.textContent.startsWith('Delete')).click(); await tick();
  t.$('confirmYes').click(); await tick(60);
  assert(t.$('meetList').textContent.includes('No meetings yet'));
  ok('Meetings: two-step delete');

  t = await boot(makeState(), { startError: 'Download the Kannada model first' });
  press(t.d.querySelector('#nav [data-pane="meetings"]')); await tick();
  t.$('meetStart').click(); await tick();
  assert(visible(t.$('meetErr')) && t.$('meetErr').textContent.includes('Download'));
  ok('Meetings: start error shown');

  // ---------------------------------------------------------------- platform variants, attention, tour
  t = await boot(makeState({ permissions: { platform: 'windows', microphone: true, accessibility: true }, shortcut_display: 'Ctrl+Space' }));
  assert(!visible(t.$('dockRow')), 'no Dock on Windows');
  assert.equal(t.$('shortcut').querySelectorAll('kbd').length, 2, 'Ctrl + Space keycaps');
  t = await boot(makeState({ permissions: { platform: 'linux', microphone: true, accessibility: true } }));
  assert(visible(t.$('linuxHint')));
  ok('Windows / Linux variants');
  // the situation on macOS 27.3 after granting Accessibility + Input Monitoring: only the keystroke switch is off
  t = await boot(makeState({ permissions: { platform: 'macos', microphone: true, accessibility: false, ax: true, keystrokes: false, input_monitoring: true, screen_recording: false } }));
  let titles = [...t.$('attention').querySelectorAll('.title')].map((x) => x.textContent);
  assert.deepEqual(titles, ['Keystrokes (System & App Protection Override)', 'Switches look on but nothing works?'], titles.join(' | '));
  assert(t.$('attention').textContent.includes('click ⓘ next to Kaapi'));
  [...t.$('attention').querySelectorAll('button')].find((b) => b.textContent === 'Open…').click(); await tick();
  assert(t.calls.some((c) => c[0] === 'request_permission' && c[1].kind === 'keystrokes'));
  [...t.$('attention').querySelectorAll('button')].find((b) => b.textContent === 'Reset…').click(); await tick();
  t.$('confirmYes').click(); await tick(60);
  assert(t.calls.some((c) => c[0] === 'reset_keyboard_permissions'));
  ok('macOS 27.3: keystroke switch flagged on its own, Open… asks for it, Reset… clears stale entries');
  // fresh install: everything missing
  t = await boot(makeState({ permissions: { platform: 'macos', microphone: false, accessibility: false, ax: false, keystrokes: false, input_monitoring: false, screen_recording: false } }));
  titles = [...t.$('attention').querySelectorAll('.title')].map((x) => x.textContent);
  assert.deepEqual(titles, ['Microphone', 'Accessibility', 'Keystrokes (System & App Protection Override)', 'Input Monitoring', 'Switches look on but nothing works?'], titles.join(' | '));
  // all granted: nothing flagged
  t = await boot(makeState({ permissions: { platform: 'macos', microphone: true, accessibility: true, ax: true, keystrokes: true, input_monitoring: true, screen_recording: true } }));
  assert(!visible(t.$('attention')));
  ok('General: each missing permission is its own row; none when all granted');
  const fresh = makeState(); fresh.settings.onboarded = false;
  t = await boot(fresh);
  assert(visible(t.$('tour')) && t.$('tourTitle').textContent.includes('Welcome'));
  assert(t.$('tourBody').textContent.includes('English') && t.$('tourBody').textContent.includes('हिन्दी'), 'bundled languages offered first');
  t.$('tourNext').click(); await tick(); assert(t.$('tourTitle').textContent.includes('permissions'));
  t.$('tourNext').click(); await tick(); assert(t.$('tourTitle').textContent.includes('Try'));
  t.handlers['history-updated']({}); await tick(60);
  assert(t.$('tourBody').textContent.includes('That worked'));
  t.$('tourNext').click(); await tick(60);
  assert(!visible(t.$('tour')) && t.st.settings.onboarded === true);
  ok('First-run tour: language → permissions → practice → done');

  console.log('\nALL UI TESTS PASSED');
  process.exit(0);
})().catch((e) => { console.error(e); process.exit(1); });
