// Zoekt functies in de opmaak die toestand lezen die niet als argument meegaat. Svelte volgt alleen wat zichtbaar in de
// uitdrukking staat; zo'n plek blijft dan stil op de oude waarde staan. Gebruik: node testscripts/check_svelte_afhankelijkheden.mjs
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ui = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../ui');
const { parse } = await import(pathToFileURL(path.join(ui, 'node_modules/svelte/src/compiler/index.js')).href);
const NEGEER = new Set(['parent', 'metadata', 'loc', 'leadingComments', 'trailingComments']);

const kinderen = knoop => Object.entries(knoop)
  .filter(([sleutel]) => !NEGEER.has(sleutel))
  .flatMap(([, waarde]) => waarde)
  .filter(x => x && typeof x === 'object' && typeof x.type === 'string');

function namen(knoop, uit = new Set()) {
  if (knoop.type === 'Identifier') uit.add(knoop.name);
  else if (knoop.type === 'MemberExpression') {
    namen(knoop.object, uit);
    if (knoop.computed) namen(knoop.property, uit);
  } else if (knoop.type === 'Property') {
    if (knoop.computed) namen(knoop.key, uit);
    namen(knoop.value, uit);
  } else for (const kind of kinderen(knoop)) namen(kind, uit);
  return uit;
}

function bestanden(map) {
  return fs.readdirSync(map, { withFileTypes: true }).flatMap(e => {
    const pad = path.join(map, e.name);
    return e.isDirectory() ? bestanden(pad) : e.name.endsWith('.svelte') ? [pad] : [];
  });
}

function controleer(bron) {
  const boom = parse(bron, { modern: true });
  if (!boom.instance) return [];
  const toestand = new Set();
  const functies = new Map();
  for (let regel of boom.instance.content.body) {
    if (regel.type === 'ExportNamedDeclaration' && regel.declaration) regel = regel.declaration;
    if (regel.type === 'FunctionDeclaration') functies.set(regel.id.name, regel);
    else if (regel.type === 'VariableDeclaration') {
      for (const d of regel.declarations) {
        if (regel.kind === 'const' && d.init && /Function/.test(d.init.type)) functies.set(d.id.name, d.init);
        else if (regel.kind !== 'const') namen(d.id).forEach(n => toestand.add(n));
      }
    } else if (regel.type === 'LabeledStatement' && regel.body.type === 'ExpressionStatement'
      && regel.body.expression.type === 'AssignmentExpression') {
      namen(regel.body.expression.left).forEach(n => toestand.add(n));
    }
  }
  const leest = (naam, gezien = new Set()) => {
    const uit = new Set();
    if (gezien.has(naam)) return uit;
    gezien.add(naam);
    for (const n of namen(functies.get(naam).body)) {
      // $t (de vertaling) telt niet mee: na een taalwissel tekent het programma alles opnieuw.
      if (toestand.has(n) || (n.length > 1 && n.startsWith('$') && n !== '$t')) uit.add(n);
      else if (functies.has(n)) leest(n, gezien).forEach(x => uit.add(x));
    }
    return uit;
  };
  const fouten = [];
  const bekijk = uitdrukking => {
    const zichtbaar = namen(uitdrukking);
    const aanroepen = new Set();
    (function loop(k) {
      if (/Function/.test(k.type)) return; // een handler leest pas bij het klikken
      if (k.type === 'CallExpression' && k.callee.type === 'Identifier' && functies.has(k.callee.name)) aanroepen.add(k.callee.name);
      kinderen(k).forEach(loop);
    })(uitdrukking);
    for (const naam of aanroepen) {
      const mist = [...leest(naam)].filter(n => !zichtbaar.has(n));
      if (mist.length) fouten.push(`regel ${bron.slice(0, uitdrukking.start).split('\n').length}: ${naam}() leest ook ${mist.join(', ')}`);
    }
  };
  (function loop(k) {
    if (k.type === 'OnDirective') return;
    if (k.type === 'IfBlock') bekijk(k.test);
    else if (['EachBlock', 'KeyBlock', 'ExpressionTag'].includes(k.type)) bekijk(k.expression);
    else if (k.type === 'ConstTag') bekijk(k.declaration);
    else if (k.type === 'ClassDirective') bekijk(k.expression);
    kinderen(k).forEach(loop);
  })(boom.fragment);
  return fouten;
}

// Proef op de som: de controle moet een bekende fout vinden en de herstelde vorm goedkeuren.
const proef = arg => `<script>let aan = {}; function isAan(n) { return aan[n]; }</script>{#if isAan(${arg})}x{/if}`;
if (controleer(proef("'a'")).length !== 1 || controleer(proef("'a', aan")).length !== 0) throw new Error('De controle zelf werkt niet');

let aantal = 0;
for (const bestand of bestanden(path.join(ui, 'src'))) {
  for (const fout of controleer(fs.readFileSync(bestand, 'utf8'))) {
    console.log(`${path.relative(ui, bestand)} ${fout}`);
    aantal++;
  }
}
if (aantal) { console.log(`FOUT: ${aantal} plek(ken); geef de gelezen toestand als extra argument mee.`); process.exit(1); }
console.log('OK: alle functies in de opmaak krijgen hun toestand zichtbaar mee.');
