// Eigen volgorde van de koppelknoppen. Draait in CI en lokaal: node testscripts/koppel_volgorde_test.mjs
import assert from 'node:assert/strict';
import { koppelsVanGroep, koppelDivisies, koppelSleutel, isKoppelSleutel, sorteerKoppels } from '../ui/src/lib/koppelVolgorde.js';
import { volgordeUitOrgelbestand } from '../ui/src/lib/registerVolgorde.js';

const k = (id, coupler_type, display_in_division, name = id) => ({ id, coupler_type, display_in_division, name });
const koppels = [k('c', 'sub', 'HW'), k('a', 'unison', 'HW'), k('b', 'super', 'HW'), k('p', 'unison', 'Ped'), k('x', 'bas', null)];
const alles = Object.fromEntries(koppels.map(x => [x.id, true]));
const ids = (...args) => koppelsVanGroep(...args).map(x => x.id);

assert.deepEqual(ids(koppels, alles, 'HW', 'bar', {}), ['a', 'b', 'c'], 'balk: unison, super, sub');
assert.deepEqual(ids(koppels, alles, 'HW', 'division', {}), ['c', 'a', 'b'], 'tussen de registers: volgorde van het orgel');
const eigen = { [koppelSleutel('HW')]: ['b', 'c', 'a'] };
assert.deepEqual(ids(koppels, alles, 'HW', 'bar', eigen), ['b', 'c', 'a'], 'eigen volgorde in de balk');
assert.deepEqual(ids(koppels, alles, 'HW', 'division', eigen), ['b', 'c', 'a'], 'eigen volgorde tussen de registers');
assert.deepEqual(ids(koppels, { ...alles, c: false }, 'HW', 'bar', eigen), ['b', 'a'], 'verborgen koppel telt niet mee');
assert.deepEqual(ids(koppels, alles, 'HW', 'bar', { [koppelSleutel('HW')]: ['c', 'weg'] }), ['c', 'a', 'b'], 'onbekend id genegeerd, nieuwe achteraan');
assert.deepEqual(ids(koppels, alles, 'Ped', 'bar', eigen), ['p'], 'ander klavier ongemoeid');
assert.deepEqual(koppels.map(x => x.id), ['c', 'a', 'b', 'p', 'x'], 'bronlijst niet gewijzigd');
assert.equal(sorteerKoppels(koppels, []), koppels);
assert.ok(isKoppelSleutel(koppelSleutel('HW')) && !isKoppelSleutel('Hoofdwerk'));
// Volgorde overnemen uit het orgelbestand: alleen bestaande koppels.
assert.deepEqual(volgordeUitOrgelbestand({}, koppelDivisies(koppels), { ...eigen, [koppelSleutel('Weg')]: ['q'] }), eigen);
console.log('OK: koppelvolgorde');
