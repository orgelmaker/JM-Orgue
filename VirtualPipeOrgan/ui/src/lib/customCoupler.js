// Eigen koppels: leesbare omschrijving van toonafstand en koppel. Puur rekenwerk; `t` is de
// vertaalfunctie (sleutel → tekst).

export const PULSE_MIN = 50, PULSE_MAX = 250, PULSE_DEFAULT = 100;

const signed = n => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '0');

// "kwint omhoog (+7)", "octaaf + kwint omlaag (−19)", "zelfde toon (0)".
export function intervalLabel(semitones, t) {
  const n = Math.round(Number(semitones));
  if (!Number.isFinite(n) || n < -127 || n > 127) return '';
  if (n === 0) return t('couplers.custom_same');
  const size = Math.abs(n), octaves = Math.floor(size / 12), rest = size % 12;
  let name;
  if (size <= 12) {
    name = t(`couplers.int_${size}`);
  } else {
    const parts = [octaves === 1 ? t('couplers.int_12') : t('couplers.custom_octaves').replace('{count}', octaves)];
    if (rest) parts.push(t(`couplers.int_${rest}`));
    name = parts.join(' + ');
  }
  return t(n > 0 ? 'couplers.custom_up' : 'couplers.custom_down').replace('{interval}', name).replace('{n}', signed(n));
}

// "Hoofdwerk → Positief · +7 · Pizzicato 100 ms"
export function couplerSummary(coupler, divisionName, t) {
  const mode = coupler.pizzicato ? `${t('couplers.custom_pizzicato')} ${coupler.pulse_ms} ms` : t('couplers.custom_sustain');
  return `${divisionName(coupler.source_division)} → ${divisionName(coupler.destination_division)} · ${signed(coupler.keyshift)} · ${mode}`;
}
