const test = require('node:test');
const assert = require('node:assert/strict');
require('../ui/proton.js');
const { group, name, about } = globalThis.Proton;

test('cada nota do ProtonDB tem nome e grupo', () => {
  assert.deepEqual(['native', 'platinum', 'gold', 'silver', 'bronze', 'borked'].map(name), ['Nativo', 'Platina', 'Ouro', 'Prata', 'Bronze', 'Não roda']);
  assert.deepEqual(['native', 'platinum', 'gold', 'silver', 'bronze', 'borked'].map(group), ['bem', 'bem', 'bem', 'ajustes', 'ajustes', 'nao']);
});

test('sem relatos, poucos relatos ou uma nota nova do site não dizem nada', () => {
  for (const t of [null, undefined, 'pending', 'diamond', 'constructor']) assert.deepEqual([group(t), name(t)], ['sem', ''], String(t));
  assert.equal(about('pending'), '');
  assert.equal(about('borked'), 'ProtonDB: Não roda no Steam Deck nem no Linux');
  assert.equal(about('gold'), 'ProtonDB: Ouro. Roda bem no Steam Deck e no Linux');
});
