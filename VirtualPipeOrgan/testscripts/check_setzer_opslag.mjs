// Setzercombinaties van alle geheugenniveaus: browseropslag <-> orgelinstellingen.
import assert from 'node:assert/strict';
import { leesSetzer, schrijfSetzer, vervangSetzer, setzerSleutel } from '../ui/src/lib/setzerOpslag.js';
const winkel = () => { const m = new Map(); return { getItem: k => m.get(k) ?? null, setItem: (k, v) => m.set(k, v), m }; };
const a = winkel(), b = winkel(), id = 'C:/Orgels/Proef.organ';
a.setItem(setzerSleutel(id, 1), '{"0":{"n":1}}');
a.setItem(setzerSleutel(id, 3), '{"5":{"n":3}}');
a.setItem(setzerSleutel(id, 4), '{}');
a.setItem(setzerSleutel(id, 5), 'kapot');
const bewaard = leesSetzer(id, a);
assert.deepEqual(bewaard, { presets: { 0: { n: 1 } }, niveaus: { 3: { 5: { n: 3 } }, 4: {} } });
b.setItem(setzerSleutel(id, 2), '{"1":{"n":2}}');
b.setItem(setzerSleutel(id, 4), '{"9":{"n":9}}');
schrijfSetzer(id, bewaard, b);
assert.deepEqual(leesSetzer(id, b), { presets: { 0: { n: 1 } }, niveaus: { 2: { 1: { n: 2 } }, 3: { 5: { n: 3 } }, 4: {} } });
// Instellingen van een oudere versie kennen geen niveaus: wat hier staat blijft.
schrijfSetzer(id, { presets: {}, niveaus: undefined }, b);
assert.deepEqual(leesSetzer(id, b).niveaus[3], { 5: { n: 3 } });
assert.deepEqual(leesSetzer('ander', b), { presets: {}, niveaus: {} });
// Importeren vervangt wel: ook een leeg geheugen in het bestand wint, maar een oud bestand kent alleen niveau 1.
vervangSetzer(id, { presets: {}, niveaus: {} }, b);
assert.deepEqual(leesSetzer(id, b).presets, {});
assert.deepEqual(leesSetzer(id, b).niveaus[3], { 5: { n: 3 } });
vervangSetzer(id, { presets: {}, niveaus: { 2: { 7: { n: 7 } } } }, b);
assert.deepEqual(leesSetzer(id, b).niveaus[2], { 7: { n: 7 } });
assert.deepEqual(leesSetzer(id, b).niveaus[3], {});
console.log('OK setzeropslag');
