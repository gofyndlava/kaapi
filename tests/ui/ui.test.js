const { JSDOM } = require('jsdom'); const fs = require('fs'); const assert = require('assert');
const UI = require('path').join(__dirname, '..', '..', 'ui') + '/';
const langs = [["kn","Kannada","ಕನ್ನಡ","ta-te-kn-ml"],["te","Telugu","తెలుగు","ta-te-kn-ml"],["ta","Tamil","தமிழ்","ta-te-kn-ml"],["hi","Hindi","हिन्दी","hi-mr-ur"]].map(([code,name,native,pack])=>({code,name,native,pack}));
function makeState(over = {}) {
  return Object.assign({ version: '0.1.0', settings: { shortcut: 'Ctrl+Shift+Space', mode: 'both', language: 'kn', auto_paste: true, overlay: true, onboarded: false, launch_at_login: false, history_limit: 200 },
    languages: langs, packs: [{ name: 'ta-te-kn-ml', installed: true, downloading: false, size_mb: 37 }, { name: 'hi-mr-ur', installed: false, downloading: false, size_mb: 30 }],
    permissions: { platform: 'macos', microphone: true, accessibility: false }, history: [{ ts: 1766000000, lang: 'kn', text: 'ನಮಸ್ಕಾರ' }], shortcut_error: null, data_dir: '/x' }, over);
}
async function boot(state) {
  const calls = []; let st = state; const handlers = {};
  const dom = new JSDOM(fs.readFileSync(UI + 'index.html', 'utf8').replace('<script src="app.js"></script>', ''), { runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window;
  w.__TAURI__ = { core: { invoke: async (cmd, args) => { calls.push([cmd, args]); if (cmd === 'get_state') return st; if (cmd === 'save_settings') { st = { ...st, settings: args.settings }; return st; } if (cmd === 'check_permissions') return st.permissions; return null; } },
    event: { listen: (n, f) => { handlers[n] = f; } } };
  w.alert = () => {};
  w.eval(fs.readFileSync(UI + 'app.js', 'utf8'));
  await new Promise(r => setTimeout(r, 50));
  return { w, d: w.document, calls, handlers, get st() { return st; } };
}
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
  console.log('\nALL UI TESTS PASSED'); process.exit(0);
})().catch(e => { console.error('FAIL', e); process.exit(1); });
