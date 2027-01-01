const test = require('node:test');
const assert = require('node:assert/strict');
require('../ui/escolha.js');
const E = globalThis.Escolha;

let next = 1;
const game = o => ({ i: next++, n: 'Jogo', s: 0, mc: 80, h: 8, p: 0, st: 90, mp: 0, ...o });
const opts = o => ({ max: 12, style: -1, noScore: false, day: '2026-12-22', seen: new Set(), ...o });
const ids = r => r.picks.map(x => x.g.i);

test('respeita tempo, status e nota', () => {
  const ok = game(), long = game({ h: 13 }), noTime = game({ h: null }), noMc = game({ mc: null });
  const opened = game({ p: 3 }), ignored = game(), done = game();
  const all = [ok, long, noTime, noMc, opened, ignored, done];
  const marks = new Map([[ignored.i, { status: 'ignorar' }], [done.i, { status: 'zerei' }]]);
  assert.deepEqual(ids(E.choose(all, marks, 1, opts())), [ok.i]);
  assert.deepEqual(ids(E.choose(all, marks, 1, opts({ noScore: true }))).sort(), [ok.i, noMc.i].sort());
  assert.equal(E.choose(all, marks, 1, opts({ max: null })).picks.length, 3);
});

test('multiplayer no HowLongToBeat não entra nas sugestões por tempo', () => {
  // mp vem das tags da Steam e marca também jogos com campanha; mu é o tipo do jogo no site
  const solo = game(), tagged = game({ mp: 1 }), online = game({ h: 1.8, mu: 1 }), want = game({ h: 1.8, mu: 1 });
  const all = [solo, tagged, online, want], marks = new Map([[want.i, { status: 'quero' }]]);
  assert.deepEqual(ids(E.choose(all, marks, 1, opts())).sort(), [solo.i, tagged.i].sort());
  assert.ok(ids(E.choose(all, marks, 1, opts({ max: null }))).includes(want.i));
});

test('"quero jogar" vale mesmo com horas e sem nota, e vem na frente', () => {
  const want = game({ p: 0.2, mc: null }), a = game({ mc: 80 }), b = game({ mc: 80 });
  const marks = new Map([[want.i, { status: 'quero' }]]);
  const r = E.choose([a, b, want], marks, 1, opts());
  assert.equal(r.picks[0].g.i, want.i);
});

test('dois do gosto e um de fora', () => {
  const played = [game({ s: 0, p: 50 }), game({ s: 1, p: 40 })];
  const pool = [0, 0, 1, 1, 2, 3].map(s => game({ s, mc: 85 }));
  const r = E.choose([...played, ...pool], new Map(), 4, opts());
  assert.deepEqual(r.picks.map(x => x.g.s).slice(0, 2).sort(), [0, 1]);
  assert.ok(r.picks[2].g.s >= 2 && r.picks[2].change);
});

test('"outros três" não repete e acaba', () => {
  const pool = Array.from({ length: 7 }, (_, k) => game({ s: k % 3 }));
  const seen = new Set();
  for (const n of [3, 3, 1, 0]) {
    const r = E.choose(pool, new Map(), 3, opts({ seen }));
    assert.equal(r.picks.length, n);
    for (const i of ids(r)) { assert.ok(!seen.has(i)); seen.add(i); }
  }
});

test('mesmo dia, mesma escolha; a nota do usuário muda o gosto', () => {
  const pool = Array.from({ length: 30 }, (_, k) => game({ s: k % 5 }));
  assert.deepEqual(ids(E.choose(pool, new Map(), 5, opts())), ids(E.choose(pool, new Map(), 5, opts())));
  const a = game({ s: 0, p: 10 }), b = game({ s: 1, p: 10 });
  const t = E.taste([a, b], new Map([[a.i, { status: 'abandonei', nota: 2 }], [b.i, { status: 'zerei', nota: 9 }]]), 2);
  assert.ok(t[1] > 0 && t[0] < 0);
});

test('revisão: quem entra e o que as horas sugerem', () => {
  const a = game({ p: 5 }), b = game({ p: 20 }), c = game({ p: 9 }), d = game(), e = game();
  const marks = new Map([[c.i, { status: 'abandonei' }], [d.i, { status: 'joguei', onde: 'PS5' }]]);
  assert.deepEqual(E.toReview([a, b, c, d, e], marks).map(g => g.i), [b.i, a.i, d.i]);
  assert.equal(E.hint(game({ p: 14, h: 12 })), 'zerei');
  assert.equal(E.hint(game({ p: 5, h: 12 })), '');
  assert.equal(E.hint(game({ p: 0.3, h: 12 })), 'quero');
  assert.equal(E.hint(game({ p: 300, h: 12, mp: 1 })), '');
  assert.equal(E.hint(game({ p: 0 })), '');
});

test('completar durações: quem entra e em que ordem', () => {
  const ok = game(), low = game({ h: null, mc: 60 }), high = game({ h: null, mc: 90 }), noMc = game({ h: null, mc: null, st: 80 });
  const multi = game({ h: null, mc: 95, mp: 1 }), done = game({ h: null, mc: 99, p: 30 }), want = game({ h: null, mc: null, st: null });
  const ignored = game({ h: null }), none = game({ h: null });
  const marks = new Map([[want.i, { status: 'quero' }], [ignored.i, { status: 'ignorar' }]]);
  const times = new Map([[none.i, { nome: null, h: null, hp: null, hf: null }]]);
  const searching = { ...low, i: 999, b: 1 }; // its time may still come
  const all = [ok, low, multi, done, noMc, high, ignored, none, want, searching];
  assert.deepEqual(E.toComplete(all, marks, times).map(g => g.i), [want, high, noMc, low, multi, done].map(g => g.i));
});

test('quase lá: o que você começou e quanto falta', () => {
  const marks = new Map(), g = (o, status, onde) => { const x = game(o); if (status) marks.set(x.i, { status, onde }); return x; };
  const far = g({ p: 10, h: 40 }), near = g({ p: 8, h: 10 }), little = g({ p: 1, h: 10 }), over = g({ p: 9.5, h: 10 });
  const now = g({ p: 1, h: 10 }, 'jogando'), past = g({ p: 12, h: 10 }, 'jogando'), endless = g({ p: 200, h: 10 }, 'jogando');
  const out = [
    g({ p: 5, h: 10 }, 'zerei'), g({ p: 5, h: 10 }, 'abandonei'), g({ p: 5, h: 10 }, 'joguei'), g({ p: 5, h: 10 }, 'ignorar'),
    g({ p: 5, h: 10, mu: 1 }), g({ p: 5, h: 10, mp: 1 }), g({ p: 5, h: null }), g({ p: 0, h: 10 }),
    g({ p: 5, h: 10 }, 'jogando', 'PS5'), // as horas de lá a Steam não conta
  ];
  const r = E.almost([far, near, little, over, now, past, endless, ...out], marks);
  assert.deepEqual(r.map(x => [x.g.i, x.left]), [[past.i, 0], [near.i, 2], [now.i, 9], [far.i, 30]]);
  assert.deepEqual(r.map(x => x.done), [1, 0.8, 0.1, 0.25]);
});

test('quase lá: os parados há mais tempo primeiro, e os sem data no fim', () => {
  const a = game({ p: 5, h: 10, u: 300 }), b = game({ p: 5, h: 10 }), c = game({ p: 5, h: 10, u: 100 });
  assert.deepEqual(E.almost([a, b, c], new Map(), 'parados').map(x => x.g.i), [c.i, a.i, b.i]);
});

test('há quanto tempo o jogo está parado', () => {
  const now = new Date(2026, 11, 29, 9), ago = (y, m, d) => E.idle(new Date(y, m - 1, d, 23).getTime() / 1000, now);
  assert.equal(E.idle(undefined, now), '');
  assert.deepEqual([ago(2026, 12, 29), ago(2026, 12, 28), ago(2026, 12, 20)], ['Você jogou hoje', 'Você jogou ontem', 'Você jogou há 9 dias']);
  assert.deepEqual([ago(2026, 11, 20), ago(2026, 7, 1), ago(2025, 12, 29), ago(2023, 1, 5)], ['Parado há 1 mês', 'Parado há 5 meses', 'Parado há 1 ano', 'Parado há 3 anos']);
  assert.equal(ago(2026, 12, 30), 'Você jogou hoje'); // relógio adiantado
});

test('só sugere o que passa na condição pedida', () => {
  const all = Array.from({ length: 6 }, () => game()), ok = new Set([all[1].i, all[4].i]);
  assert.deepEqual(new Set(ids(E.choose(all, new Map(), 1, opts({ fits: g => ok.has(g.i) })))), ok);
  assert.equal(ids(E.choose(all, new Map(), 1, opts({ fits: null }))).length, 3);
});
