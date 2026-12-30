const test = require('node:test');
const assert = require('node:assert/strict');
require('../ui/lojas.js');
const { join, of, onePerStore, inStore, list, verdict } = globalThis.Lojas;

const games = [
  { loja: 'epic', id: 'a', i: 11, n: 'Repetido: Deluxe', na_steam: 7, p: 0 },
  { loja: 'gog', id: '1', i: 21, n: 'Repetido', na_steam: 7, p: 0 },
  { loja: 'epic', id: 'b', i: 12, n: 'Ágil™', na_steam: null, p: 0, b: true },
  { loja: 'gog', id: '2', i: 22, n: 'agil', na_steam: null, p: 3, y: 2015, h: 5, b: false },
  { loja: 'gog', id: '3', i: 23, n: 'Só GOG', na_steam: null, p: 0, b: true },
];

test('um jogo que a Steam também tem não ganha outra linha', () => {
  const { rows, also } = join(games, () => false), steam = { i: 7, n: 'Repetido' };
  assert.deepEqual(rows.map(r => r.n), ['Ágil™', 'Só GOG']);
  assert.deepEqual([of(steam, also), of({ i: 8 }, also)], [['steam', 'epic', 'gog'], ['steam']]);
  const where = w => [steam, { i: 8 }, ...rows].map(g => +inStore(g, also, w)).join('');
  assert.deepEqual(['', 'steam', 'epic', 'gog', 'fora', 'mais'].map(where), ['1111', '1100', '1010', '1011', '0011', '1010']);
});

test('o jogo que está na Epic e na GOG junta o que as duas sabem', () => {
  const r = join(games, () => false).rows[0];
  assert.deepEqual([r.i, r.y, r.p, r.h, r.b, r.lojas.length], [12, 2015, 3, 5, false, 2]);
  // o status dado quando só a GOG tinha o jogo continua valendo
  assert.equal(join(games, i => i === 22).rows[0].i, 22);
});

test('"Já tenho?" conta com as outras lojas', () => {
  assert.equal(list(['gog', 'epic']), 'Epic e GOG');
  assert.equal(list(['gog', 'steam', 'epic', 'gog']), 'Steam, Epic e GOG');
  assert.deepEqual(verdict({ r: 'nao', lojas: ['epic'] }), { as: 'sim', say: '✓ Você tem na Epic' });
  assert.deepEqual(verdict({ r: 'parecido', lojas: ['gog', 'epic'] }), { as: 'sim', say: '✓ Você tem na Epic e na GOG' });
  assert.deepEqual(verdict({ r: 'nao', edicoes: ['gog'] }), { as: 'talvez', say: '≈ Você tem outra edição na GOG' });
  // the library of Steam already answers
  for (const x of [{ r: 'tem', lojas: ['epic'] }, { r: 'edicao', edicoes: ['epic'] }, { r: 'nao' }]) assert.equal(verdict(x), null);
});

test('a loja que tem duas edições do jogo é dita uma vez', () => {
  const g = (loja, n) => ({ loja, n }), names = L => onePerStore(L, 'Jogo').map(x => `${x.loja}: ${x.n}`);
  assert.deepEqual(names([g('gog', 'Jogo Deluxe'), g('epic', 'Jogo II'), g('gog', 'JOGO')]), ['epic: Jogo II', 'gog: JOGO']);
  assert.deepEqual(names(undefined), []);
});
