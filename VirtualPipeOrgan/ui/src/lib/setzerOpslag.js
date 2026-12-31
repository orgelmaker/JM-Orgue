// Setzercombinaties in de browseropslag: één sleutel per orgel en per geheugenniveau (M1 t/m M8).
// Het orgel bewaart ze ook in zijn eigen instellingen; deze functies zetten ze over en weer.
export const SETZER_NIVEAUS = 8;

export function orgelHash(str) {
  let hash = 0;
  for (let i = 0; i < str.length; i++) {
    hash = ((hash << 5) - hash) + str.charCodeAt(i);
    hash |= 0;
  }
  return Math.abs(hash).toString(36);
}

export function setzerSleutel(organId, niveau) {
  return organId ? `jm-orgue-presets-${orgelHash(organId)}-m${niveau}` : '';
}

function lees(opslag, organId, niveau) {
  try {
    const data = JSON.parse(opslag.getItem(setzerSleutel(organId, niveau)));
    return data && typeof data === 'object' && !Array.isArray(data) ? data : null;
  } catch (e) { return null; }
}

// Voor het opslaan bij het orgel: niveau 1 apart (oud veld), de rest per nummer. Een niveau dat hier nooit gebruikt
// is, ontbreekt; een leeggemaakt niveau komt mee als leeg.
export function leesSetzer(organId, opslag = localStorage) {
  const niveaus = {};
  for (let n = 2; n <= SETZER_NIVEAUS; n++) {
    const data = lees(opslag, organId, n);
    if (data) niveaus[n] = data;
  }
  return { presets: lees(opslag, organId, 1) || {}, niveaus };
}

// Bewaarde combinaties terugzetten. Wat het orgel niet kent (instellingen van vóór 1.1.12), blijft hier staan.
export function schrijfSetzer(organId, { presets, niveaus } = {}, opslag = localStorage) {
  if (!organId) return;
  if (presets && Object.keys(presets).length > 0) opslag.setItem(setzerSleutel(organId, 1), JSON.stringify(presets));
  for (let n = 2; n <= SETZER_NIVEAUS; n++) {
    if (niveaus?.[n]) opslag.setItem(setzerSleutel(organId, n), JSON.stringify(niveaus[n]));
  }
}
