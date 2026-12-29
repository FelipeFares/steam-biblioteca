const test = require('node:test');
const assert = require('node:assert/strict');
const { notes, read } = require('../scripts/novidades.js');
const { version } = require('../src-tauri/tauri.conf.json');

test('a versão do app diz o que mudou', () => {
  assert.ok(notes(read(), version));
});

test('pega só a parte da versão pedida', () => {
  const text = '# Novidades\r\n\r\n## 1.10.0\r\n\r\n### Melhorias\r\n\r\n- Dez\r\n\r\n## 1.1.0\r\n\r\n### Correções\r\n\r\n- Um\r\n';
  assert.equal(notes(text, '1.1.0'), '### Correções\n\n- Um');
  assert.equal(notes(text, '1.10.0'), '### Melhorias\n\n- Dez');
});

test('sem texto, a versão não pode ser publicada', () => {
  assert.throws(() => notes('## 1.0.0\n\n### Melhorias\n', '1.0.0'), /1\.0\.0/);
  assert.throws(() => notes('## 1.0.0\n\n### Melhorias\n\n- Um\n', '2.0.0'), /2\.0\.0/);
});
