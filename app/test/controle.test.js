const test = require('node:test');
const assert = require('node:assert/strict');
require('../ui/controle.js');
const { pressed, repeater, next } = globalThis.Controle;

const pad = (on = [], axes = [0, 0, 0, 0], connected = true) => ({ connected, axes, buttons: Array.from({ length: 17 }, (_, i) => ({ pressed: on.includes(i) })) });
const r = (left, top, w = 100, h = 40) => ({ left, top, right: left + w, bottom: top + h });

test('botões, direcional e analógico viram as mesmas ações, em qualquer controle ligado', () => {
  assert.deepEqual([...pressed([pad([0, 4]), null, pad([15])])], ['a', 'l1', 'right']);
  assert.deepEqual([...pressed([pad([], [0.1, -0.9])])], ['up']);
  assert.deepEqual([...pressed([pad([], [0.3, 0.3])])], []);
  assert.deepEqual([...pressed([pad([0], [0, 0], false)])], []);
  assert.deepEqual([...pressed([{ connected: true, axes: [], buttons: [] }])], []);
});

test('segurar o direcional repete, e segurar A não', () => {
  const each = repeater(), on = new Set(['down', 'a']);
  assert.deepEqual(each(on, 0), ['down', 'a']);
  assert.deepEqual(each(on, 300), []);
  assert.deepEqual(each(on, 400), ['down']);
  assert.deepEqual(each(on, 450), []);
  assert.deepEqual(each(on, 510), ['down']);
  assert.deepEqual(each(new Set(), 520), []);
  assert.deepEqual(each(on, 530), ['down', 'a']);
});

test('anda para o vizinho mais próximo da direção', () => {
  const grid = [r(0, 0), r(120, 0), r(240, 0), r(0, 60), r(120, 60), r(240, 60)];
  const from = (i, dir) => { const k = next(grid.map((x, j) => (j === i ? r(-9999, -9999, 1, 1) : x)), grid[i], dir); return k; };
  assert.equal(from(1, 'down'), 4);
  assert.equal(from(4, 'right'), 5);
  assert.equal(from(4, 'left'), 3);
  assert.equal(next(grid, grid[4], 'up'), 1);
});

test('para o lado não pula de linha, e no fim não há para onde ir', () => {
  assert.equal(next([r(0, 60)], r(240, 0), 'left'), -1);
  assert.equal(next([r(0, 0)], r(0, 60), 'down'), -1);
  assert.equal(next([], r(0, 0), 'down'), -1);
});

test('para baixo prefere a linha seguinte, mesmo fora da coluna', () => {
  assert.equal(next([r(300, 60), r(0, 900)], r(0, 0), 'down'), 0);
});
