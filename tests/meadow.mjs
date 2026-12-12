// Run with Node 22+ from a checkout containing the compiled browser model.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { flowerStem, grassPanicle, spentHead } from '../dist/field-model.js';
import { plumSpray, plumSpur, yewSpray } from '../dist/woody-model.js';
import { PLANT_STRIDE, SHRUB_STRIDE, ROSE_PART } from '../dist/model-layout.js';

let seed = 123;
const random = () => ((seed = Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;
function checkMesh(mesh) {
  const count = mesh.attributes.position.count;
  for (const name of ['position', 'normal', 'color']) {
    assert.equal(mesh.attributes[name].count, count);
    assert.ok(mesh.attributes[name].array.every(Number.isFinite));
  }
  assert.ok(mesh.index.array.every(i => i < count));
}
for (const kind of [1, 2]) {
  for (const dry of [false, true]) {
    const tips = new Set();
    for (let i = 0; i < 8; i++) {
      const stem = flowerStem(kind, dry, i, random);
      checkMesh(stem);
      const {tip, tangent} = stem.userData;
      assert.ok(tip.y > .6 && tip.y <= 1 && Math.abs(tangent.length() - 1) < .001);
      tips.add(tip.x.toFixed(3));
    }
    assert.ok(tips.size >= 6);
    checkMesh(spentHead(kind === 1, dry, random));
  }
}
for (const model of [plumSpur(random), plumSpray(random), plumSpray(random, true), yewSpray(), grassPanicle(15, random)]) {
  checkMesh(model);
}

// Exercise the same messages and packed data the browser renderer receives.
globalThis.fetch = async () => new Response(await readFile(new URL('../dist/meadow.wasm', import.meta.url)));
globalThis.onmessage = null;
let snapshot, complete, ready;
const loaded = new Promise(resolve => { ready = resolve; });
globalThis.postMessage = data => {
  if (data.type === 'error') throw Error(data.detail);
  if (data.type === 'snapshot') { snapshot = data; ready(); }
  if (data.type === 'jump-done') complete(data);
};
await import('../dist/worker.js');
await loaded;
const send = data => globalThis.onmessage({data});
const advance = days => new Promise(resolve => {
  complete = resolve;
  send({type: 'jump', days});
});
const {shrubs} = snapshot;
let attached = 0;
for (let i = 0; i < shrubs.length; i += SHRUB_STRIDE) {
  if (shrubs[i + 1] !== ROSE_PART.leaf) continue;
  const distance = Math.hypot(...[0,1,2].map(k => shrubs[i + k + 2] - shrubs[i + k + 5]));
  if (distance > .001) attached++;
}
assert.ok(attached > 0);
const firstDay = snapshot.summary[0];
const next = await advance(210);
assert.equal(next.days, 210);
assert.equal(snapshot.summary[0], firstDay + 210);
const wear = new Set();
const p = snapshot.plants;
for (let i = 0; i < p.length; i += PLANT_STRIDE) {
  if (p[i + 3] === 0 || ![5, 6].includes(p[i + 4])) continue;
  if (p[i + 14] >= 256) wear.add(p[i + 14] & 255);
}
assert.ok(wear.size > 10);
const long = advance(36500);
send({type: 'stop'});
assert.ok((await long).stopped);
const stopped = snapshot.summary[0];
assert.equal((await advance(1)).days, 1);
assert.equal(snapshot.summary[0], stopped + 1);
console.log('Geometry, organ attachments, winter stalks, time jumps and cancellation passed.');
