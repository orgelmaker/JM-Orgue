import test from 'node:test';
import assert from 'node:assert/strict';
import { inferConsolePattern, continueConsolePattern, tidyConsolePattern } from '../ui/src/lib/consolePattern.js';

const page = { width: 1200, height: 760 };
const box = (id, x, y, width = 100, height = 80, extra = {}) => ({ id, kind: 'stop', x, y, width, height, appearance: 'rocker', ...extra });

test('een rij van twee geeft stap en loopt door tot de rand, daarna een nieuwe rij met dezelfde tussenruimte', () => {
  const anchors = [box('a', 40, 40), box('b', 160, 40)];
  const pattern = inferConsolePattern(anchors, page);
  assert.equal(pattern.axis, 'x'); assert.equal(pattern.step, 120); assert.equal(pattern.lineStep, 100);
  assert.equal(pattern.perLine, 9);
  const movers = Array.from({ length: 10 }, (_, i) => box(`m${i}`, 900, 600));
  const result = continueConsolePattern(anchors, movers, [], page);
  assert.equal(result.unplaced, 0);
  assert.deepEqual(result.patches.m0, { x: 280, y: 40, width: 100, height: 80, appearance: 'rocker' });
  assert.deepEqual([result.patches.m6.x, result.patches.m6.y], [1000, 40]);
  assert.deepEqual([result.patches.m7.x, result.patches.m7.y], [40, 140]);
});

test('twee rijen bepalen afbreekpunt, regelafstand en verspringing', () => {
  const anchors = [box('a', 40, 40), box('b', 160, 40), box('c', 280, 40), box('d', 100, 150)];
  const pattern = inferConsolePattern(anchors, page);
  assert.equal(pattern.perLine, 3); assert.equal(pattern.lineStep, 110); assert.equal(pattern.stagger, 60);
  const result = continueConsolePattern(anchors, [box('m0', 0, 0), box('m1', 0, 0), box('m2', 0, 0)], [], page);
  assert.deepEqual([result.patches.m0.x, result.patches.m0.y], [220, 150]);
  assert.deepEqual([result.patches.m1.x, result.patches.m1.y], [340, 150]);
  assert.deepEqual([result.patches.m2.x, result.patches.m2.y], [40, 260]);
});

test('een kolom vult naar beneden en neemt maat en vorm van het voorbeeld over', () => {
  const anchors = [box('a', 40, 40, 64, 64, { appearance: 'drawknob' }), box('b', 40, 130, 64, 64, { appearance: 'drawknob' })];
  const result = continueConsolePattern(anchors, [box('m0', 500, 500)], [], page);
  assert.equal(result.pattern.axis, 'y');
  assert.deepEqual(result.patches.m0, { x: 40, y: 220, width: 64, height: 64, appearance: 'drawknob' });
});

test('een regel eindigt bij een andere bediening en wat niet past blijft staan', () => {
  const anchors = [box('a', 40, 40), box('b', 160, 40)];
  const obstacle = box('x', 410, 50);
  const result = continueConsolePattern(anchors, [box('m0', 0, 0), box('m1', 0, 0)], [obstacle], page);
  assert.deepEqual([result.patches.m0.x, result.patches.m0.y], [280, 40]);
  assert.deepEqual([result.patches.m1.x, result.patches.m1.y], [40, 140]);
  // Een regel die vooraan al geblokkeerd is, beëindigt het plaatsen: niets belandt tussen andere werken.
  const label = { id: 'l', kind: 'label', x: 40, y: 150, width: 300, height: 30 };
  const dicht = continueConsolePattern(anchors, [box('m0', 0, 0), box('m1', 0, 0)], [obstacle, label], page);
  assert.equal(dicht.placed, 1); assert.equal(dicht.unplaced, 1);
  const klein = { width: 400, height: 130 };
  const vol = continueConsolePattern(anchors, [box('m0', 0, 0), box('m1', 0, 0), box('m2', 0, 0)], [], klein);
  assert.equal(vol.placed, 1); assert.equal(vol.unplaced, 2);
  assert.equal(Object.keys(vol.patches).length, 1);
});

test('een voorbeeldregel neemt de regelafstand over van de regel die er al onder staat', () => {
  const anchors = [box('a', 40, 40), box('b', 200, 40)];
  const movers = [box('m0', 300, 40), box('m1', 40, 132), box('m2', 160, 132)];
  const result = continueConsolePattern(anchors, movers, [], { width: 600, height: 760 });
  assert.equal(result.pattern.lineStep, 92);
  assert.deepEqual([result.patches.m0.x, result.patches.m0.y], [360, 40]);
  assert.deepEqual([result.patches.m1.x, result.patches.m1.y], [40, 132]);
  assert.deepEqual([result.patches.m2.x, result.patches.m2.y], [200, 132]);
});

test('geen patroon bij een enkel of een schuin geplaatst voorbeeld', () => {
  assert.equal(inferConsolePattern([box('a', 40, 40)], page), null);
  assert.equal(inferConsolePattern([box('a', 40, 40), box('b', 300, 400)], page), null);
  assert.equal(continueConsolePattern([box('a', 40, 40)], [box('m', 0, 0)], [], page), null);
});

test('een overgeslagen plek tussen voorbeelden telt als veelvoud van de stap', () => {
  const pattern = inferConsolePattern([box('a', 40, 40), box('b', 160, 40), box('c', 400, 40)], page);
  assert.equal(pattern.step, 120);
});

test('netjes maken zet alleen bijna-goede bedieningen recht en laat voorbeelden en labels staan', () => {
  const anchors = [box('a', 40, 40), box('b', 160, 40)];
  const elements = [...anchors, box('bijna', 287, 46), box('ver', 470, 300), box('half', 190, 300), box('onder', 45, 133),
    { id: 'l', kind: 'label', x: 281, y: 141, width: 100, height: 30 }, box('goed', 400, 40)];
  const result = tidyConsolePattern(anchors, elements, page);
  assert.deepEqual(result.patches, { bijna: { x: 280, y: 40 }, onder: { x: 40, y: 140 } });
  assert.equal(result.count, 2);
});

test('netjes maken zet geen twee bedieningen op dezelfde plek', () => {
  const anchors = [box('a', 40, 40), box('b', 160, 40)];
  const result = tidyConsolePattern(anchors, [...anchors, box('p', 285, 44), box('q', 276, 36)], page);
  assert.equal(result.count, 1);
});
