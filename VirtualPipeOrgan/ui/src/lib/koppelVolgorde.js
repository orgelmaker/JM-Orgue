// Eigen volgorde van de koppelknoppen. Die staat in dezelfde opslag als de registervolgorde (stopOrder), onder de
// sleutel 'koppels:<klavier>'. Zo gaat hij vanzelf mee naar andere vensters, het orgelbestand en de tablet.
const VOORVOEGSEL = 'koppels:';

/** Het klavier waar een koppel op het scherm bij hoort. */
export const koppelGroep = koppel => koppel.display_in_division || koppel.source_division || '';
export const koppelSleutel = groep => VOORVOEGSEL + groep;
export const isKoppelSleutel = sleutel => String(sleutel).startsWith(VOORVOEGSEL);

/** Zet koppels van één klavier in de bewaarde volgorde; koppels die daar niet in staan komen achteraan. */
export function sorteerKoppels(koppels, volgorde) {
  if (!Array.isArray(volgorde) || volgorde.length === 0) return koppels;
  const plek = new Map(volgorde.map((id, i) => [id, i]));
  return koppels.map((koppel, i) => ({ koppel, i }))
    .sort((a, b) => (plek.get(a.koppel.id) ?? volgorde.length + a.i) - (plek.get(b.koppel.id) ?? volgorde.length + b.i))
    .map(x => x.koppel);
}

const RANG = { unison: 0, super: 1, sub: 2 };
const rang = koppel => RANG[koppel.coupler_type] ?? 3;

/** De zichtbare koppels van één klavier, precies zoals ze op het scherm staan. In de balk is de gewone volgorde
 *  unison, super, sub, rest; tussen de registers die van het orgel. Een eigen volgorde gaat voor. */
export function koppelsVanGroep(koppels, zichtbaar, groep, plaatsing, stopOrder) {
  const lijst = (koppels || []).filter(k => zichtbaar[k.id] === true
    && (plaatsing === 'bar' ? koppelGroep(k) : k.display_in_division) === groep);
  if (plaatsing === 'bar') lijst.sort((a, b) => rang(a) - rang(b) || a.name.localeCompare(b.name));
  return sorteerKoppels(lijst, (stopOrder || {})[koppelSleutel(groep)]);
}

/** De koppels als 'divisies', zodat volgordeUitOrgelbestand ook hun volgorde kan overnemen. */
export function koppelDivisies(koppels) {
  const groepen = new Map();
  for (const k of koppels || []) {
    const naam = koppelSleutel(koppelGroep(k));
    if (!groepen.has(naam)) groepen.set(naam, []);
    groepen.get(naam).push({ id: k.id });
  }
  return [...groepen].map(([name, stops]) => ({ name, stops }));
}
