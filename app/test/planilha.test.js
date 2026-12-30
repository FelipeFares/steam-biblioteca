const test = require('node:test');
const assert = require('node:assert/strict');
require('../ui/escolha.js');
require('../ui/numeros.js');
require('../ui/proton.js');
require('../ui/planilha.js');
const { rows } = globalThis.Planilha;

const styles = [['acao', 'Ação'], ['rpg', 'RPG']];
const names = { zerei: 'Zerei', quero: 'Quero jogar', jogando: 'Jogando' };
const game = o => ({ i: 7, n: 'Jogo', s: 1, mc: 80, st: 90, h: 8.5, hf: 20, p: 3, y: 2015, m: ['Mundo aberto'], w: ['Fantasia'], ...o });
const stores = g => g.lojas ? 'Epic' : 'Steam';
const day = (y, m, d) => new Date(y, m - 1, d, 20).getTime() / 1000;

test('uma linha por jogo, na ordem em que vieram', () => {
  const a = game({ u: day(2024, 5, 3), d: day(2023, 1, 2) }), b = game({ i: 9, n: 'Outro', s: 0 });
  const r = rows([b, a], styles, new Map([[7, { status: 'zerei', nota: 9, onde: null, quando: '2024-05-01' }]]), names, new Map([[7, 'gold']]), stores);
  assert.deepEqual(r.map(x => x.jogo), ['Outro', 'Jogo']);
  assert.deepEqual(r[1], {
    id: 7, jogo: 'Jogo', lojas: 'Steam', status: 'Zerei', nota: 9, quando: '2024-05-01', onde: 'Steam', jogou: 3, ultima: '2024-05-03',
    campanha: 8.5, completo: 20, metacritic: 80, steam: 90, proton: 'Ouro', estilo: 'RPG', ano: 2015, chegou: '2023-01-02', marcas: 'Mundo aberto, Fantasia',
  });
});

test('o que não se sabe fica vazio', () => {
  const r = rows([game({ mc: null, st: null, h: null, hf: undefined, p: 0, y: null, m: [], w: [] })], styles, new Map(), names, new Map([[7, 'gold']]), stores)[0];
  for (const k of ['nota', 'quando', 'jogou', 'ultima', 'campanha', 'completo', 'metacritic', 'steam', 'ano', 'chegou']) assert.equal(r[k], null, k);
  assert.deepEqual([r.status, r.onde, r.marcas], ['', '', '']);
});

test('nota, lugar e data só saem quando o app também mostra', () => {
  // quem voltou para "quero jogar" guarda a nota antiga
  const r = rows([game()], styles, new Map([[7, { status: 'quero', nota: 3, onde: 'PS5', quando: '2020-01-01' }]]), names, new Map([[7, 'gold']]), stores)[0];
  assert.deepEqual([r.status, r.nota, r.onde, r.quando], ['Quero jogar', null, '', null]);
  const j = rows([game()], styles, new Map([[7, { status: 'jogando', nota: 0, onde: 'PS5', quando: '2020-01-01' }]]), names, new Map([[7, 'gold']]), stores)[0];
  assert.deepEqual([j.nota, j.onde, j.quando], [0, 'PS5', null]);
});

test('um jogo que só outra loja tem não ganha página na Steam', () => {
  const r = rows([game({ i: 3e9, s: null, mc: undefined, lojas: [{}] })], styles, new Map([[3e9, { status: 'zerei' }]]), names, new Map(), stores)[0];
  assert.deepEqual([r.id, r.lojas, r.onde, r.estilo, r.metacritic, r.proton], [null, 'Epic', 'Epic', '', null, '']);
});
