const test = require('node:test');
const assert = require('node:assert/strict');
require('../ui/lojas.js');
const { filter, list, verdict } = globalThis.Lojas;

const games = [
  { loja: 'gog', id: '1', n: 'Zorro', na_steam: 7 },
  { loja: 'epic', id: 'a', n: 'Ágil', na_steam: null },
  { loja: 'gog', id: '2', n: 'Ágil', na_steam: null },
];
const ids = f => filter(games, f).map(g => g.id);

test('filtra por nome, loja e pelo que já está na Steam', () => {
  assert.deepEqual(ids({}), ['a', '2', '1']);
  assert.deepEqual(ids({ q: 'agil ' }), ['a', '2']);
  assert.deepEqual(ids({ loja: 'gog', so: 'nova' }), ['2']);
  assert.deepEqual(ids({ so: 'tem' }), ['1']);
});

test('"Já tenho?" conta com as outras lojas', () => {
  assert.equal(list(['gog', 'epic']), 'Epic e GOG');
  assert.deepEqual(verdict({ r: 'nao', lojas: ['epic'] }), { as: 'sim', say: '✓ Você tem na Epic' });
  assert.deepEqual(verdict({ r: 'parecido', lojas: ['gog', 'epic'] }), { as: 'sim', say: '✓ Você tem na Epic e na GOG' });
  assert.deepEqual(verdict({ r: 'nao', edicoes: ['gog'] }), { as: 'talvez', say: '≈ Você tem outra edição na GOG' });
  // the library of Steam already answers
  for (const x of [{ r: 'tem', lojas: ['epic'] }, { r: 'edicao', edicoes: ['epic'] }, { r: 'nao' }]) assert.equal(verdict(x), null);
});
