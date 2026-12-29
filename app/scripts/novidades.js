// Prints what a version changed, from NOVIDADES.md: node scripts/novidades.js 0.6.5
// The release uses it as its text, and stops when the version has none.
const fs = require('node:fs');
const path = require('node:path');

function notes(text, version) {
  const parts = text.replace(/\r\n/g, '\n').split(/^## /m).slice(1);
  const part = parts.find(p => p.split('\n', 1)[0].trim() === version);
  const body = part ? part.slice(part.indexOf('\n')).trim() : '';
  if (!/^### (Melhorias|Correções)$/m.test(body) || !/^- \S/m.test(body)) {
    throw new Error(`NOVIDADES.md não diz o que mudou na ${version}: faltam Melhorias ou Correções`);
  }
  return body;
}

const read = () => fs.readFileSync(path.join(__dirname, '../../NOVIDADES.md'), 'utf8');

module.exports = { notes, read };

if (require.main === module) {
  try {
    process.stdout.write(notes(read(), process.argv[2]) + '\n');
  } catch (e) {
    console.error(`::error::${e.message}`);
    process.exit(1);
  }
}
