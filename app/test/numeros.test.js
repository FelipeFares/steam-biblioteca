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

const day = (y, m, d) => new Date(y, m - 1, d, 20).getTime() / 1000;

test('a data de quem zera ou larga vem da última vez que jogou na Steam', () => {
  const g = game({ p: 5, u: day(2019, 5, 3) });
  assert.equal(N.dateFor(g, undefined, 'zerei', '2027-01-02'), '2019-05-03');
  assert.equal(N.dateFor(g, { status: 'jogando' }, 'abandonei', '2027-01-02'), '2019-05-03');
  // só quem terminou ou largou tem data
  for (const s of ['quero', 'jogando', 'joguei', 'ignorar', '']) assert.equal(N.dateFor(g, { status: 'zerei', quando: '2020-01-01' }, s, '2027-01-02'), null);
});

test('sem a data da Steam, só vale hoje para quem vinha jogando', () => {
  const g = game();
  assert.equal(N.dateFor(g, { status: 'jogando' }, 'zerei', '2027-01-02'), '2027-01-02');
  // pode ser um jogo de anos atrás: melhor sem data do que com a errada
  assert.equal(N.dateFor(g, undefined, 'zerei', '2027-01-02'), null);
  // quem jogou em outro lugar: a última vez na Steam não diz nada
  assert.equal(N.dateFor(game({ p: 1, u: day(2019, 5, 3) }), { status: 'joguei', onde: 'PS5' }, 'zerei', '2027-01-02'), null);
});

test('a data que já existe fica', () => {
  const g = game({ p: 5, u: day(2019, 5, 3) });
  assert.equal(N.dateFor(g, { status: 'zerei', quando: '2018-01-01' }, 'abandonei', '2027-01-02'), '2018-01-01');
  // a data que a pessoa apagou não volta sozinha
  assert.equal(N.dateFor(g, { status: 'zerei' }, 'zerei', '2027-01-02'), null);
});

test('datas aceitas', () => {
  for (const ok of ['2019-05-03', '1970-01-01', '2027-01-02']) assert.ok(N.validDate(ok, '2027-01-02'), ok);
  for (const bad of ['0201-05-03', '2027-01-03', '', null]) assert.ok(!N.validDate(bad, '2027-01-02'), bad);
});

test('zerados e abandonados por ano', () => {
  const g = Array.from({ length: 6 }, () => game());
  const m = new Map([
    [g[0].i, { status: 'zerei', quando: '2027-01-02' }], [g[1].i, { status: 'abandonei', quando: '2027-03-01' }],
    [g[2].i, { status: 'zerei', quando: '2019-12-31' }], [g[3].i, { status: 'zerei' }],
    [g[4].i, { status: 'jogando', quando: '2027-01-01' }], [99999, { status: 'zerei', quando: '2027-01-01' }],
  ]);
  const r = N.stats(g, m);
  assert.deepEqual(r.anos, [{ ano: 2027, zerei: 1, abandonei: 1 }, { ano: 2019, zerei: 1, abandonei: 0 }]);
  assert.equal(r.semData, 1);
});

test('datas que faltam e a Steam sabe', () => {
  const played = o => game({ p: 5, u: day(2019, 5, 3), ...o });
  const [none, dated, away, playing, unknown, dropped, future] = [played(), played(), played(), played(), game({ p: 5 }), played({ u: day(2021, 2, 1) }), played({ u: day(2030, 1, 1) })];
  const m = new Map([
    [none.i, { status: 'zerei', nota: 8 }], [dated.i, { status: 'zerei', quando: '2018-01-01' }], [away.i, { status: 'zerei', onde: 'PS5' }],
    [playing.i, { status: 'jogando' }], [unknown.i, { status: 'zerei' }], [dropped.i, { status: 'abandonei', quando: null }], [future.i, { status: 'zerei' }],
  ]);
  assert.deepEqual(N.missingDates([none, dated, away, playing, unknown, dropped, future, played()], m, '2027-01-02'), [[none.i, '2019-05-03'], [dropped.i, '2021-02-01']]);
});

test('a data da Steam não fica em jogo de outro lugar', () => {
  const g = game({ p: 5, u: day(2019, 5, 3) });
  assert.equal(N.placeDate(g, { status: 'zerei', quando: '2019-05-03' }, 'PS5'), null);
  assert.equal(N.placeDate(g, { status: 'zerei', quando: '2019-05-03' }, null), '2019-05-03');
  // a que a pessoa pôs fica
  assert.equal(N.placeDate(g, { status: 'zerei', quando: '2020-01-01' }, 'PS5'), '2020-01-01');
  assert.equal(N.placeDate(game(), { status: 'zerei', quando: '2020-01-01' }, 'PS5'), '2020-01-01');
  assert.equal(N.placeDate(g, { status: 'zerei' }, 'PS5'), null);
});

test('data digitada em dia/mês/ano', () => {
  const p = v => N.typedDate(v, '2027-01-02');
  for (const v of ['03/05/2019', '3/5/2019', '03052019', ' 03-05-2019 ']) assert.equal(p(v), '2019-05-03', v);
  assert.equal(p('  '), '');
  assert.equal(p('29/02/2020'), '2020-02-29');
  for (const v of ['03/05', '03/05/20', '03/05/201', '31/02/2019', '29/02/2019', '05/13/2019', '03/01/2027', '01/01/1969', 'ontem', '3052019']) assert.equal(p(v), null, v);
});

test('um jogo de outra loja conta como zerado, mas não nas horas nem nos estilos', () => {
  const r = globalThis.Numeros.stats([{ i: 3e9, n: 'Fora', s: null, p: 4, h: 10, lojas: [{}] }], new Map([[3e9, { status: 'zerei', nota: 8, quando: '2024-02-01' }]]));
  assert.deepEqual([r.zerei, r.horas, r.campanha, r.notas.media, r.estilos, r.porEstilo], [1, 0, 10, 8, [], []]);
  assert.deepEqual(r.anos, [{ ano: 2024, zerei: 1, abandonei: 0 }]);
});
