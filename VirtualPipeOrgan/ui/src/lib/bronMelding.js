// Meldingen van de Rust-kant over een bronorgel zijn Nederlands. Deze herkent ze aan de Nederlandse tekst in de
// vertalingen (organ_builder.warn) en geeft dezelfde melding in de gekozen taal. Een onbekende melding, zoals een
// technisch detail over een windnetwerk, komt ongewijzigd door. testscripts/organ_project_test.mjs bewaakt dat de
// Nederlandse teksten nog gelijk zijn aan die in organ_project.rs.
import nl from './locales/nl.json';
import { vul } from './i18n.js';

const patronen = Object.entries(nl.organ_builder.warn).map(([naam, tekst]) => {
  const velden = [];
  const bron = tekst.split(/(\{\w+\})/).map(deel => {
    if (/^\{\w+\}$/.test(deel)) { velden.push(deel.slice(1, -1)); return '([\\s\\S]+?)'; }
    return deel.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  }).join('');
  return { sleutel: 'organ_builder.warn.' + naam, regel: new RegExp('^' + bron + '$'), velden };
});

export function vertaalBron(tekst, vertaal) {
  for (const { sleutel, regel, velden } of patronen) {
    const m = regel.exec(tekst);
    if (m) return vul(vertaal(sleutel), Object.fromEntries(velden.map((veld, i) => [veld, m[i + 1]])));
  }
  return tekst;
}
