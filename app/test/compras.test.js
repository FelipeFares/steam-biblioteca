const test = require('node:test');
const assert = require('node:assert/strict');
require('../ui/compras.js');
const C = globalThis.Compras;

const store = path => 'https://store.steampowered.com/' + path;

test('lista copiada da loja: número e nome de cada jogo, sem repetir', () => {
  const links = [
    { href: store('app/251570/7_Days_to_Die?snr=1_7'), text: '' }, // the picture, then the name
    { href: store('app/251570/7_Days_to_Die?snr=1_7'), text: '7 Days to Die' },
    { href: store('app/219740/Dont_Starve?snr=1_7'), text: "Don't Starve" },
    { href: store('cart/'), text: 'Carrinho' },
    { href: 'https://example.com/app/5/Outro', text: 'Outro site' },
  ];
  assert.deepEqual(C.fromLinks(links), [{ id: 251570, nome: '7 Days to Die' }, { id: 219740, nome: "Don't Starve" }]);
});

test('link com data e preço junto do nome usa o nome do endereço', () => {
  const links = [{ href: store('app/261570/Ori_and_the_Blind_Forest/?snr=1'), text: 'Ori and the Blind Forest\n11 Mar, 2015\n-75%\nR$59,99' }];
  assert.deepEqual(C.fromLinks(links), [{ id: 261570, nome: 'Ori and the Blind Forest' }]);
});

test('link sem nome no endereço usa o texto', () => {
  assert.deepEqual(C.fromLinks([{ href: store('app/70/'), text: 'Half-Life' }]), [{ id: 70, nome: 'Half-Life' }]);
  assert.deepEqual(C.fromLinks([{ href: store('app/71/_/'), text: '東方' }]), [{ id: 71, nome: '東方' }]);
  assert.deepEqual(C.fromLinks([{ href: store('agecheck/app/72/'), text: '' }]), [{ id: 72, nome: 'Jogo 72' }]);
});

test('pacotes ficam marcados: não dá para saber o que há neles', () => {
  const links = [{ href: store('bundle/232/Pacote_Valve/'), text: 'Pacote Valve' }, { href: store('sub/469/'), text: 'The Orange Box' }];
  assert.deepEqual(C.fromLinks(links), [{ pacote: true, nome: 'Pacote Valve' }, { pacote: true, nome: 'The Orange Box' }]);
});

test('nomes, um por linha, sem os preços e botões da loja', () => {
  const text = "Don't Starve\nR$ 15,19\n\n-55%\nR$39,99\n  Ori and the Blind Forest  \nFor my account\nAdd\n|\nRemove\n- 7 Days to Die\n2. Hades\n140\n1\n5,99€\n$5.99\nGrátis\n";
  assert.deepEqual(C.fromText(text), ["Don't Starve", 'Ori and the Blind Forest', '7 Days to Die', 'Hades', '140'].map(nome => ({ nome })));
});

test('lista colada só como texto: sem datas, avisos de data nem de desconto', () => {
  const text = [
    'The Witcher 4', 'A ser anunciada',
    'Hades', '18/mai./2015', '60% de desconto. Preço original: R$159,99. Preço com desconto: R$63,99.', '-60%', 'R$159,99', 'R$63,99',
    'Hades II', 'Em breve', '9 de novembro de 2018', '24/12/2026', 'mai. 2026',
    'Celeste', 'May 18, 2015', '18 May, 2015', '60% off. $39.99 normally, discounted to $15.99', 'Coming soon', 'To be announced',
  ].join('\n');
  assert.deepEqual(C.fromText(text).map(x => x.nome), ['The Witcher 4', 'Hades', 'Hades II', 'Celeste']);
});

test('nome de jogo com ano, número ou porcentagem não é data nem desconto', () => {
  const names = ['100% Orange Juice', 'Football Manager 2024', 'F1 2020', 'Mars 2030', 'NBA 2K27', '7 Days to Die', '2048', 'May', '1979 Revolution'];
  assert.deepEqual(C.fromText(names.join('\n')).map(x => x.nome), names);
});

test('links no meio do texto, sem repetir o nome que vem logo depois', () => {
  const text = `[7 Days to Die](${store('app/251570/7_Days_to_Die?snr=1_7_7')})\n7 Days to Die\n-55%\n${store('app/261570/Ori_and_the_Blind_Forest/')}\n${store('bundle/232/Pacote_Valve/')}\nHades\nhades`;
  assert.deepEqual(C.fromText(text), [
    { id: 251570, nome: '7 Days to Die' }, { id: 261570, nome: 'Ori and the Blind Forest' }, { pacote: true, nome: 'Pacote Valve' }, { nome: 'Hades' },
  ]);
});

test('texto comprido não é nome de jogo', () => {
  assert.deepEqual(C.fromText('x'.repeat(121) + '\n\n| |\nHades'), [{ nome: 'Hades' }]);
});

test('nome escrito antes do link do mesmo jogo não vira outro item', () => {
  assert.deepEqual(C.fromText(`Hades\n${store('app/1145360/Hades/')}`), [{ id: 1145360, nome: 'Hades' }]);
});

test('jogo colado com link continua na lista, mesmo com nome de número, botão ou símbolo', () => {
  const pasted = new Map();
  C.remember(pasted, [{ id: 70, nome: '7' }, { id: 80, nome: 'Free' }, { id: 90, nome: '!?' }], '');
  assert.deepEqual(C.fromText('7\n Free \n!?\n8\nAdd\nHades', pasted), [{ id: 70, nome: '7' }, { id: 80, nome: 'Free' }, { id: 90, nome: '!?' }, { nome: 'Hades' }]);
});

test('dois jogos com o mesmo nome continuam os dois', () => {
  const old = { id: 3970, nome: 'Prey' }, recent = { id: 480490, nome: 'Prey' }, other = { id: 70, nome: 'Half-Life' };
  const pasted = new Map();
  C.remember(pasted, [old, recent], '');
  assert.deepEqual(C.fromText('Prey\nPrey', pasted), [old, recent]);
  // one at a time: the first is still in the box when the second arrives
  C.remember(pasted, [old], '');
  C.remember(pasted, [recent], 'Half-Life\n Prey ');
  assert.deepEqual(C.fromText('Half-Life\nPrey\nPrey', pasted), [{ nome: 'Half-Life' }, old, recent]);
  // a new list takes the place of the last one
  C.remember(pasted, [other], '');
  C.remember(pasted, [recent], '');
  assert.deepEqual(C.fromText('Prey\nHalf-Life', pasted), [recent, { nome: 'Half-Life' }]);
});

let next = 1;
const game = o => ({ i: next++, n: 'Jogo', s: 0, mc: 80, h: 8, p: 0, st: 90, mp: 0, ...o });

test('novos na estante: só os que chegaram depois, sem status e nunca jogados', () => {
  const old = game(), seen = game({ d: 100 }), fresh = game({ d: 200, mc: 70 }), best = game({ d: 200, mc: 95 }), noMc = game({ d: 300, mc: null, st: 90 });
  const played = game({ d: 200, p: 0.5 }), marked = game({ d: 200 });
  const marks = new Map([[marked.i, { status: 'quero' }]]);
  const all = [old, seen, fresh, played, marked, noMc, best];
  assert.deepEqual(C.arrived(all, marks, 100).map(g => g.i), [best, noMc, fresh].map(g => g.i));
  assert.deepEqual(C.arrived(all, marks, 300), []);
  assert.equal(C.arrived(all, marks, 0).length, 4);
});

test('data dos dados da Steam, por extenso', () => {
  const now = new Date(2026, 11, 24, 15, 0), at = (...d) => new Date(...d).getTime() / 1000;
  assert.equal(C.when(at(2026, 11, 24, 14, 32), now), 'hoje, 14h32');
  assert.equal(C.when(at(2026, 11, 23, 23, 5), now), 'ontem, 23h05');
  assert.equal(C.when(at(2026, 10, 3, 9, 0), now), '3/11, 9h00');
  assert.equal(C.when(at(2025, 11, 31, 9, 0), now), '31/12/2025');
  assert.equal(C.when(undefined, now), '');
  // 1 de janeiro: ontem foi no outro ano
  assert.equal(C.when(at(2025, 11, 31, 22, 0), new Date(2026, 0, 1, 8, 0)), 'ontem, 22h00');
});

test('atualiza sozinho uma vez por mudança, e só depois que a Steam parou de gravar', () => {
  const w = C.watcher();
  w.read('a');
  assert.equal(w.look('a'), false);
  assert.equal(w.look('b'), false); // changed just now: may still be writing
  assert.equal(w.look('c'), false);
  assert.equal(w.look('c'), true);
  w.read('c');
  assert.equal(w.look('c'), false);
});
