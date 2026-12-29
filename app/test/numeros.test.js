const test = require('node:test');
const assert = require('node:assert/strict');
require('../ui/escolha.js');
require('../ui/numeros.js');
const N = globalThis.Numeros;

let next = 1;
const game = o => ({ i: next++, n: 'Jogo', s: 0, mc: 80, h: 8, p: 0, ...o });
const marked = list => new Map(list.map(([g, status, nota]) => [g.i, { status, nota }]));

test('conta status, horas e campanhas zeradas', () => {
  const a = game({ p: 10.5, h: 9 }), b = game({ p: 2, h: 20 }), c = game({ h: 30 }), d = game({ p: 1 });
  const multi = game({ h: 500, mu: true, p: 100 }), online = game({ h: 40, mp: 1 }), noTime = game({ h: null });
  const r = N.stats([a, b, c, d, multi, online, noTime], marked([[a, 'zerei'], [b, 'abandonei'], [c, 'quero'], [multi, 'zerei'], [online, 'zerei'], [noTime, 'zerei']]));
  assert.equal(r.zerei, 4);
  assert.equal(r.abandonei, 1);
  assert.equal(r.horas, 113.5);
  assert.equal(r.campanha, 9); // o tempo dos multiplayer não é o de uma campanha
});

test('marcação de jogo que saiu da biblioteca não conta', () => {
  const r = N.stats([game()], new Map([[99999, { status: 'zerei', nota: 9 }]]));
  assert.deepEqual([r.zerei, r.notas.n, r.critica.n], [0, 0, 0]);
});

test('sua nota contra a do Metacritic', () => {
  const up = game({ mc: 60 }), down = game({ mc: 90 }), same = game({ mc: 80 }), noMc = game({ mc: null }), want = game({ mc: 50 }), zero = game({ mc: 40 });
  const all = [up, down, same, noMc, want, zero];
  // a nota de quem voltou para "quero jogar" fica guardada, mas não aparece no app
  const r = N.stats(all, marked([[up, 'zerei', 9], [down, 'abandonei', 5], [same, 'joguei', 8], [noMc, 'zerei', 10], [want, 'quero', 10], [zero, 'abandonei', 0]]));
  assert.equal(r.notas.n, 5);
  assert.equal(r.notas.media, 6.4);
  assert.equal(r.critica.n, 4);
  assert.equal(r.critica.dif, (30 - 40 + 0 - 40) / 4);
  assert.deepEqual(r.critica.mais.map(x => [x.g.i, x.d]), [[up.i, 30]]);
  assert.deepEqual(r.critica.menos.map(x => [x.g.i, x.d]), [[down.i, -40], [zero.i, -40]]);
});

test('no máximo cinco de cada lado, dos mais distantes para os mais próximos', () => {
  const all = Array.from({ length: 8 }, (_, k) => game({ mc: 50 + k }));
  const r = N.stats(all, marked(all.map(g => [g, 'zerei', 9])));
  assert.deepEqual(r.critica.mais.map(x => x.d), [40, 39, 38, 37, 36]);
  assert.deepEqual(r.critica.menos, []);
});

test('como os jogos de cada estilo terminam, e qual você mais larga', () => {
  const g = [0, 0, 0, 0, 1, 1, 1, 2, 3].map(s => game({ s }));
  const st = ['zerei', 'zerei', 'zerei', 'abandonei', 'abandonei', 'abandonei', 'zerei', 'abandonei', 'jogando'];
  const r = N.stats(g, marked(g.map((x, k) => [x, st[k]])));
  assert.deepEqual(r.estilos, [{ s: 0, zerei: 3, abandonei: 1 }, { s: 1, zerei: 1, abandonei: 2 }, { s: 2, zerei: 0, abandonei: 1 }]);
  // um único jogo largado não faz um hábito: o estilo 2 fica de fora
  assert.equal(r.larga.s, 1);
  assert.equal(N.stats(g.slice(0, 4), marked(g.slice(0, 4).map((x, k) => [x, st[k]]))).larga, null);
});

test('horas por estilo', () => {
  const r = N.stats([game({ s: 1, p: 5 }), game({ s: 0, p: 2 }), game({ s: 1, p: 1 }), game({ s: 2 })], new Map());
  assert.deepEqual(r.porEstilo, [{ s: 1, p: 6, n: 2 }, { s: 0, p: 2, n: 1 }]);
});

test('biblioteca vazia', () => {
  const r = N.stats([], new Map());
  assert.deepEqual([r.zerei, r.horas, r.notas.media, r.critica.dif, r.larga], [0, 0, null, null, null]);
});
