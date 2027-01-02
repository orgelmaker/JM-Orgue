// Project IDs survive editing and reordering. Counters are persisted so a
// removed stop can never silently become another console/preset target.
export const ORGAN_PROJECT_VERSION = 1;
export const ORGAN_PROJECT_MAX_STOPS = 2048;
export const ORGAN_PROJECT_MAX_SOURCES = 64;
export const cloneOrganProject = project => JSON.parse(JSON.stringify(project));

export function organProjectSourceLabel(index) {
  if (!Number.isSafeInteger(index) || index < 0) return '?';
  let number = index + 1, label = '';
  while (number > 0) {
    number -= 1;
    label = String.fromCharCode(65 + number % 26) + label;
    number = Math.floor(number / 26);
  }
  return label;
}

export function newOrganProject(id = globalThis.crypto.randomUUID(),
  { orgel = 'Mijn orgel', pedaal = 'Pedaal', manuaal = 'Manuaal' } = {}) {
  return {
    schema_version: ORGAN_PROJECT_VERSION, id, name: orgel, target_a4_hz: 440,
    sources: [], divisions: [
      { id: 1, name: pedaal, midi_channel: 1, first_midi_note: 36, key_count: 30, pedal: true },
      { id: 2, name: `${manuaal} I`, midi_channel: 2, first_midi_note: 36, key_count: 61, pedal: false },
      { id: 3, name: `${manuaal} II`, midi_channel: 3, first_midi_note: 36, key_count: 61, pedal: false },
    ], stops: [], couplers: [], next_stop_id: 1, next_division_id: 4,
  };
}

export function chooseProjectStop(project, sourceId, sourceStopId, selected, divisionId = null) {
  const next = cloneOrganProject(project);
  const existing = next.stops.find(stop => stop.source_id === sourceId && stop.source_stop_id === sourceStopId);
  if (!selected) {
    next.stops = next.stops.filter(stop => stop !== existing);
  } else if (!existing) {
    if (!next.sources.some(source => source.id === sourceId)) throw new Error('organ_builder.err.unknown_source');
    const division = next.divisions.find(division => division.id === divisionId) || next.divisions.find(division => !division.pedal) || next.divisions[0];
    if (!division) throw new Error('organ_builder.err.add_manual_first');
    const id = Math.max(next.next_stop_id || 1, ...next.stops.map(stop => stop.id + 1));
    if (id > 65535) throw new Error('organ_builder.err.ids_full');
    next.stops.push({ id, source_id: sourceId, source_stop_id: sourceStopId, division_id: division.id, name: null });
    next.next_stop_id = id + 1;
  }
  return next;
}

// Zet een register op de plaats van een ander register van hetzelfde klavier. De volgorde in project.stops is de
// volgorde op de speeltafel; de ID's blijven gelijk, dus MIDI, combinaties en console ook.
export function moveProjectStop(project, id, targetId) {
  const from = project.stops.findIndex(stop => stop.id === id), to = project.stops.findIndex(stop => stop.id === targetId);
  if (from < 0 || to < 0 || from === to || project.stops[from].division_id !== project.stops[to].division_id) return project;
  const next = cloneOrganProject(project);
  const [stop] = next.stops.splice(from, 1);
  next.stops.splice(to, 0, stop);
  return next;
}

// De volgorde uit Instellingen > Registersortering ({ klaviernaam: [registerId, ...] }) gaat op het scherm voor die van
// het project. De Orgelbouwer neemt haar bij openen over, zodat hij toont wat op de speeltafel staat.
const loadedStopId = stop => `project_${stop.id}`;
export function withStoredStopOrder(project, order) {
  const next = cloneOrganProject(project);
  if (!order || typeof order !== 'object') return next;
  for (const division of next.divisions) {
    const ids = order[division.name];
    if (!Array.isArray(ids)) continue;
    const rank = new Map(ids.map((id, index) => [id, index]));
    const place = stop => rank.get(loadedStopId(stop)) ?? ids.length;
    const sorted = next.stops.filter(stop => stop.division_id === division.id).sort((a, b) => place(a) - place(b));
    next.stops = next.stops.map(stop => stop.division_id === division.id ? sorted.shift() : stop);
  }
  return next;
}
// Omgekeerd na opslaan: de volgorde van het project wordt die van het scherm. Andere groepen (koppels) blijven staan.
export function storedStopOrder(project, order) {
  const next = order && typeof order === 'object' && !Array.isArray(order) ? { ...order } : {};
  for (const division of project.divisions)
    next[division.name] = project.stops.filter(stop => stop.division_id === division.id).map(loadedStopId);
  return next;
}

export function withoutProjectSource(project, sourceId) {
  const next = cloneOrganProject(project);
  next.sources = next.sources.filter(source => source.id !== sourceId);
  next.stops = next.stops.filter(stop => stop.source_id !== sourceId);
  return next;
}

export function addProjectDivision(project, manuaal = 'Manuaal') {
  const next = cloneOrganProject(project);
  const id = Math.max(next.next_division_id || 1, ...next.divisions.map(division => division.id + 1));
  const usedChannels = new Set(next.divisions.map(division => division.midi_channel));
  const channel = Array.from({ length: 16 }, (_, index) => index + 1).find(channel => !usedChannels.has(channel)) || 1;
  next.divisions.push({ id, name: `${manuaal} ${id - 1}`, midi_channel: channel, first_midi_note: 36, key_count: 61, pedal: false });
  next.next_division_id = id + 1;
  return next;
}

// Opgenomen galm van een bron: 0 = behouden, 200 ms = zo droog mogelijk, daartussen ingekort.
export const DROOG_MS = 200;
// Zwelkast van een bron: de kasten van de set ('set', beginstand) of die van JM-Orgue ('jm'). Een set zonder eigen
// kasten volgt altijd de kast van JM-Orgue; de bewaarde keuze blijft dan ongemoeid.
export const zwelkastStand = (source, catalog) => catalog?.rank_enclosures === 0 || source.swell === 'jm' ? 'jm' : 'set';
export const galmStand = source => !source.tail_ms ? 'keep' : source.tail_ms === DROOG_MS ? 'dry' : 'short';
export const galmVoorStand = stand => stand === 'dry' ? DROOG_MS : stand === 'short' ? 1000 : 0;
export function galmUitSeconden(waarde) {
  const ms = Math.round(Number(waarde) * 10) * 100;
  return Number.isFinite(ms) ? Math.min(8000, Math.max(300, ms)) : 1000;
}

// Geeft de sleutel van de melding (lib/locales), of null als het project in orde is. De grenzen 64 en 2.048 staan
// uitgeschreven in de vertalingen; pas die mee aan als ORGAN_PROJECT_MAX_* verandert.
export function organProjectError(project, catalogs = null) {
  if (!project || project.schema_version !== ORGAN_PROJECT_VERSION) return 'organ_builder.err.version';
  if (!project.name?.trim()) return 'organ_builder.err.name';
  if (!Number.isFinite(project.target_a4_hz) || project.target_a4_hz < 300 || project.target_a4_hz > 550) return 'organ_builder.err.pitch';
  if (!Array.isArray(project.sources) || project.sources.length < 1 || project.sources.length > ORGAN_PROJECT_MAX_SOURCES) return 'organ_builder.err.source_count';
  if (!project.stops.length) return 'organ_builder.err.stop_per_source';
  if (project.stops.length > ORGAN_PROJECT_MAX_STOPS) return 'organ_builder.err.max_stops';
  const sourceIds = new Set(project.sources.map(source => source.id));
  const stopIds = new Set(project.stops.map(stop => stop.id));
  if (sourceIds.size !== project.sources.length || stopIds.size !== project.stops.length) return 'organ_builder.err.duplicate_ids';
  if (!project.divisions.length || project.divisions.length > 8) return 'organ_builder.err.manual_count';
  if (project.divisions.filter(division => division.pedal).length > 1) return 'organ_builder.err.one_pedal';
  for (const source of project.sources) {
    if (!project.stops.some(stop => stop.source_id === source.id)) return 'organ_builder.err.stop_per_source';
    if (!Number.isFinite(source.reference_a4_hz) || source.reference_a4_hz < 300 || source.reference_a4_hz > 550) return 'organ_builder.err.reference';
    if (!Number.isFinite(source.tuning_cents) || source.tuning_cents < -1200 || source.tuning_cents > 1200) return 'organ_builder.err.cents';
    if (source.gain_db != null && (!Number.isFinite(source.gain_db) || source.gain_db < -40 || source.gain_db > 20)) return 'organ_builder.err.gain';
    if (source.tail_ms && (!Number.isInteger(source.tail_ms) || source.tail_ms < 200 || source.tail_ms > 8000)) return 'organ_builder.err.tail';
    if (!['original', 'normalize', 'auto'].includes(source.tuning_policy)) return 'organ_builder.err.policy';
    if (source.swell && !['set', 'jm'].includes(source.swell)) return 'organ_builder.err.swell';
    if (catalogs) {
      const catalog = catalogs[source.id];
      if (!catalog) return 'organ_builder.err.analyse';
      if (source.fingerprint !== catalog.fingerprint) return 'organ_builder.err.changed';
      if (project.stops.some(stop => stop.source_id === source.id && !catalog.stops.some(item => item.id === stop.source_stop_id))) return 'organ_builder.err.stop_missing';
    }
  }
  if (project.room && (!project.room.ir_path || !Number.isFinite(project.room.mix) || project.room.mix < 0 || project.room.mix > 100)) return 'organ_builder.err.room';
  const names = new Set(), channels = new Set();
  for (const division of project.divisions) {
    const name = division.name.trim().toLocaleLowerCase();
    if (!name || names.has(name)) return 'organ_builder.err.manual_name';
    names.add(name);
    if (!Number.isInteger(division.midi_channel) || division.midi_channel < 1 || division.midi_channel > 16) return 'organ_builder.err.channel_range';
    if (channels.has(division.midi_channel)) return 'organ_builder.err.channel_unique';
    channels.add(division.midi_channel);
    if (!Number.isInteger(division.first_midi_note) || division.first_midi_note < 0 || !Number.isInteger(division.key_count) || division.key_count < 1 || division.first_midi_note + division.key_count > 128) return 'organ_builder.err.key_range';
  }
  if (project.stops.some(stop => !sourceIds.has(stop.source_id) || !project.divisions.some(division => division.id === stop.division_id))) return 'organ_builder.err.dangling';
  return null;
}

export const sameOrganProjectPath = (left, right) => {
  if (typeof left !== 'string' || typeof right !== 'string') return false;
  const a = left.replaceAll('\\', '/'), b = right.replaceAll('\\', '/');
  return /^[a-z]:\//i.test(a) && /^[a-z]:\//i.test(b) ? a.toLocaleLowerCase() === b.toLocaleLowerCase() : a === b;
};
