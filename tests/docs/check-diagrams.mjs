// Parses every ```mermaid block in the repository with the real Mermaid parser, so diagrams never break on GitHub.
// Usage: cd tests/docs && npm install && node check-diagrams.mjs
import { JSDOM } from 'jsdom';
import fs from 'fs';
import path from 'path';
const dom = new JSDOM('<!doctype html><body></body>', { pretendToBeVisual: true });
globalThis.window = dom.window; globalThis.document = dom.window.document;
for (const k of ['navigator', 'Element', 'HTMLElement', 'SVGElement', 'DOMParser', 'MutationObserver', 'getComputedStyle', 'Node']) {
  try { if (!(k in globalThis)) globalThis[k] = dom.window[k]; } catch {}
}
const { default: mermaid } = await import('mermaid');
mermaid.initialize({ startOnLoad: false });
const root = path.resolve(process.argv[2] || path.join(path.dirname(new URL(import.meta.url).pathname), "..", ".."));
const files = [];
const walk = (d) => { for (const f of fs.readdirSync(d)) { const p = path.join(d, f); if (fs.statSync(p).isDirectory()) { if (!/node_modules|\.git|\.claude|\.cache|target/.test(f)) walk(p); } else if (p.endsWith('.md')) files.push(p); } };
walk(root);
let n = 0, bad = 0;
for (const f of files) {
  const s = fs.readFileSync(f, 'utf8');
  const re = /```mermaid\n([\s\S]*?)```/g; let m;
  while ((m = re.exec(s))) {
    n++;
    try { await mermaid.parse(m[1]); }
    catch (e) { bad++; console.log(`FAIL ${path.relative(root, f)}: ${String(e.message || e).split('\n').slice(0, 4).join(' | ')}`); }
  }
}
console.log(`${n} diagrams, ${bad} failed`);
process.exit(bad ? 1 : 0);
