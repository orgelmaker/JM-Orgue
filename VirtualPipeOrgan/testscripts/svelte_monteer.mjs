// Start een los schermonderdeel in een browsertest. Svelte 5 kent `new Onderdeel({...})` niet meer; `monteer` geeft
// hetzelfde object terug, met $set, $on en $destroy. In de testpagina: `import { monteer } from '/monteer.js'`.
const PAD = '/monteer.js';
export const monteerPlugin = {
  name: 'jm-monteer',
  resolveId: id => (id === PAD ? PAD : null),
  load: id => (id === PAD ? `import { createClassComponent } from 'svelte/legacy';
export const monteer = (component, opties) => createClassComponent({ component, ...opties });` : null),
};
