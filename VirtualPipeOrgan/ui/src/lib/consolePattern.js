// Intelligent uitlijnen: uit een paar goed geplaatste bedieningen (de voorbeelden) het raster
// aflezen en de rest volgens datzelfde raster plaatsen. Alles in ontwerpcoördinaten; puur rekenwerk.

const finite = e => [e.x, e.y, e.width, e.height].every(Number.isFinite);
const sizeOf = axis => (axis === 'x' ? 'width' : 'height');
const middle = (e, axis) => e[axis] + e[sizeOf(axis)] / 2;
const parity = n => ((n % 2) + 2) % 2;

// Groepeert de voorbeelden in lijnen langs `axis` (rijen bij 'x', kolommen bij 'y').
function lines(anchors, axis) {
  const cross = axis === 'x' ? 'y' : 'x', dimension = sizeOf(cross);
  const result = [];
  for (const e of [...anchors].sort((a, b) => middle(a, cross) - middle(b, cross) || a[axis] - b[axis])) {
    const last = result[result.length - 1];
    if (last && Math.abs(middle(e, cross) - last.centre) <= Math.min(e[dimension], last.items[0][dimension]) / 2) last.items.push(e);
    else result.push({ centre: middle(e, cross), items: [e] });
  }
  result.forEach(line => line.items.sort((a, b) => a[axis] - b[axis]));
  return result;
}

// Leest het raster af: richting, stap, regelafstand, verspringing en aantal per regel.
// null = geen patroon (minder dan twee voorbeelden, of geen twee naast of onder elkaar).
export function inferConsolePattern(anchors, page, movers = []) {
  const usable = (anchors || []).filter(e => e && e.kind !== 'label' && finite(e));
  if (usable.length < 2 || !page) return null;
  const rows = lines(usable, 'x'), columns = lines(usable, 'y');
  const longestRow = Math.max(...rows.map(l => l.items.length)), longestColumn = Math.max(...columns.map(l => l.items.length));
  if (longestRow < 2 && longestColumn < 2) return null;
  const axis = longestRow >= longestColumn ? 'x' : 'y', cross = axis === 'x' ? 'y' : 'x';
  const set = axis === 'x' ? rows : columns;
  const reference = set[0].items[0];
  const width = reference.width, height = reference.height;
  const along = axis === 'x' ? width : height, across = axis === 'x' ? height : width;
  // Kleinste afstand tussen buren: een overgeslagen plek telt dan als veelvoud.
  const steps = set.flatMap(line => line.items.slice(1).map((e, i) => e[axis] - line.items[i][axis])).filter(d => d >= 8);
  if (!steps.length) return null;
  const step = Math.min(...steps);
  const lineSteps = set.slice(1).map((line, i) => line.items[0][cross] - set[i].items[0][cross]).filter(d => d >= 8);
  const origin = reference[axis], originCross = reference[cross];
  // Eén regel als voorbeeld: neem de regelafstand over van de eerstvolgende regel die er al staat
  // (de te verplaatsen bedieningen); anders dezelfde tussenruimte als langs de as.
  const existing = movers.filter(finite).map(e => e[cross] - originCross).filter(d => d >= across && d <= across * 3);
  const lineStep = lineSteps.length ? Math.min(...lineSteps) : existing.length ? Math.min(...existing) : across + Math.max(0, step - along);
  // Verspringing: hoeveel de tweede regel langs de as verschoven begint (binnen een halve stap).
  let stagger = 0;
  if (set.length > 1) {
    const offset = set[1].items[0][axis] - origin;
    let rest = offset - Math.round(offset / step) * step;
    if (rest <= -step / 2) rest += step;
    if (Math.abs(rest) > 2) stagger = rest;
  }
  const extent = axis === 'x' ? page.width : page.height;
  const fitting = Math.max(1, Math.floor((extent - origin - along) / step) + 1);
  // Meer regels: de eerste regel bepaalt waar je afbreekt. Eén regel: doorlopen tot de rand.
  const first = set[0].items;
  const broken = set.length > 1 ? Math.round((first[first.length - 1][axis] - origin) / step) + 1 : fitting;
  return { axis, step, lineStep, stagger, origin, originCross, perLine: Math.max(1, Math.min(broken, fitting)), width, height, appearance: reference.appearance };
}

function slot(pattern, line, index) {
  const a = pattern.origin + index * pattern.step + (parity(line) ? pattern.stagger : 0);
  const c = pattern.originCross + line * pattern.lineStep;
  return pattern.axis === 'x' ? { x: Math.round(a), y: Math.round(c) } : { x: Math.round(c), y: Math.round(a) };
}
const overlaps = (a, b) => a.x < b.x + b.width - 1 && a.x + a.width - 1 > b.x && a.y < b.y + b.height - 1 && a.y + a.height - 1 > b.y;

// Zet `movers` (in de gegeven volgorde) op de vrije plekken van het raster. De voorbeelden en
// `obstacles` blijven staan. Het blok blijft aaneengesloten: een regel eindigt bij een andere
// bediening, en een regel die al vooraan geblokkeerd is, beëindigt het plaatsen (anders belanden
// knoppen tussen andere werken). Wat niet past, blijft waar het stond en telt mee in `unplaced`.
export function continueConsolePattern(anchors, movers, obstacles, page) {
  const pattern = inferConsolePattern(anchors, page, movers);
  if (!pattern) return null;
  const examples = anchors.filter(finite), blocking = (obstacles || []).filter(finite);
  const patches = {};
  const taken = [];
  let next = 0;
  for (let line = 0; next < movers.length && line < 400; line++) {
    const start = slot(pattern, line, 0);
    if ((pattern.axis === 'x' ? start.y + pattern.height : start.x + pattern.width) > (pattern.axis === 'x' ? page.height : page.width)) break;
    let used = 0;
    for (let index = 0; index < pattern.perLine && next < movers.length; index++) {
      const box = { ...slot(pattern, line, index), width: pattern.width, height: pattern.height };
      if (box.x < 0 || box.y < 0 || box.x + box.width > page.width || box.y + box.height > page.height) continue;
      if (examples.some(e => overlaps(box, e))) { used++; continue; }
      if (blocking.some(e => overlaps(box, e))) break;
      if (taken.some(e => overlaps(box, e))) continue;
      patches[movers[next++].id] = { ...box, appearance: pattern.appearance };
      taken.push(box); used++;
    }
    if (!used) break;
  }
  return { pattern, patches, placed: next, unplaced: movers.length - next };
}

// Zet bedieningen die bijna op het raster staan precies op hun plek. De voorbeelden blijven staan;
// wie verder dan een kwart stap (en hooguit 24 px) van een rasterpunt af staat, blijft ongemoeid.
export function tidyConsolePattern(anchors, elements, page) {
  const pattern = inferConsolePattern(anchors, page);
  if (!pattern) return null;
  const { axis } = pattern, cross = axis === 'x' ? 'y' : 'x';
  const anchorIds = new Set(anchors.map(e => e.id));
  const claimed = anchors.filter(finite).map(e => ({ x: e.x, y: e.y, width: e.width, height: e.height }));
  const patches = {};
  let count = 0;
  for (const e of elements) {
    if (anchorIds.has(e.id) || e.kind === 'label' || !finite(e)) continue;
    const line = Math.round((e[cross] - pattern.originCross) / pattern.lineStep);
    const base = pattern.origin + (parity(line) ? pattern.stagger : 0);
    const index = Math.round((e[axis] - base) / pattern.step);
    const point = slot(pattern, line, index);
    const box = { ...point, width: e.width, height: e.height };
    if (Math.abs(point[axis] - e[axis]) > Math.min(24, pattern.step / 4) || Math.abs(point[cross] - e[cross]) > Math.min(24, pattern.lineStep / 4)) continue;
    if (box.x < 0 || box.y < 0 || box.x + box.width > page.width || box.y + box.height > page.height) continue;
    if (claimed.some(other => overlaps(box, other))) continue;
    claimed.push(box);
    if (point.x === e.x && point.y === e.y) continue;
    patches[e.id] = point;
    count++;
  }
  return { pattern, patches, count };
}
