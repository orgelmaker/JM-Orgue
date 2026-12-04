// Eigen koppels: omschrijving van toonafstand en koppel (ui/src/lib/customCoupler.js).
import fs from 'node:fs';
import { intervalLabel, couplerSummary } from '../ui/src/lib/customCoupler.js';

let fouten = 0;
const check = (naam, werkelijk, verwacht) => {
  if (werkelijk === verwacht) console.log('OK', naam);
  else { fouten++; console.log('FOUT', naam, '\n  verwacht:', verwacht, '\n  gekregen:', werkelijk); }
};
const talen = ['nl', 'en', 'de', 'fr', 'it', 'es', 'pl'];
const teksten = Object.fromEntries(talen.map(l => [l, JSON.parse(fs.readFileSync(new URL(`../ui/src/lib/locales/${l}.json`, import.meta.url), 'utf8'))]));
const t = l => key => key.split('.').reduce((o, k) => o?.[k], teksten[l]) ?? key;
const nl = t('nl');

check('kwint omhoog', intervalLabel(7, nl), 'kwint omhoog (+7)');
check('kwint omlaag', intervalLabel(-7, nl), 'kwint omlaag (−7)');
check('zelfde toon', intervalLabel(0, nl), 'zelfde toon (0)');
check('octaaf', intervalLabel(12, nl), 'octaaf omhoog (+12)');
check('octaaf en kwint', intervalLabel(19, nl), 'octaaf + kwint omhoog (+19)');
check('twee octaven', intervalLabel(-24, nl), '2 octaven omlaag (−24)');
check('twee octaven en secunde', intervalLabel(25, nl), '2 octaven + kleine secunde omhoog (+25)');
check('buiten bereik', intervalLabel(128, nl), '');
check('geen getal', intervalLabel('x', nl), '');
check('samenvatting pizzicato', couplerSummary({ source_division: 'HW', destination_division: 'POS', keyshift: 7, pizzicato: true, pulse_ms: 100 }, n => ({ HW: 'Hoofdwerk', POS: 'Positief' })[n], nl),
  'Hoofdwerk → Positief · +7 · Pizzicato 100 ms');
check('samenvatting aangehouden', couplerSummary({ source_division: 'A', destination_division: 'A', keyshift: -12, pizzicato: false, pulse_ms: 100 }, n => n, nl),
  'A → A · −12 · Aangehouden');
// Elke taal heeft alle teksten: geen sleutel mag onvertaald terugkomen.
for (const l of talen) {
  const missend = [-127, -19, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 127].map(n => intervalLabel(n, t(l))).filter(s => !s || s.includes('couplers.') || s.includes('{'));
  check(`alle intervalnamen in ${l}`, missend.length, 0);
}
if (fouten) { console.log(`\n${fouten} fout(en)`); process.exit(1); }
console.log('\nAlles geslaagd');
