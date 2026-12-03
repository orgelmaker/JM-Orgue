// GitHub-koppeling: repo-constante, feedback-URL en de update-check.
// De repo is publiek; api.github.com staat CORS toe, dus een gewone fetch
// vanuit de webview volstaat (geen backend-dependency).

export const GITHUB_REPO = 'orgelmaker/JM-Orgue';

// Feedback-per-mail relay (Formspree of vergelijkbaar): berichten uit de
// feedback-popup worden hierheen ge-POST en komen als e-mail bij de maker
// binnen — zonder dat het e-mailadres in de app of de repo staat. Leeg =
// nog niet geconfigureerd; de popup valt dan terug op de GitHub-issues-route.
// Instellen: gratis formulier aanmaken op formspree.io (doel: je eigen mail),
// en hier de endpoint-URL invullen, bv. 'https://formspree.io/f/abcdwxyz'.
export const FEEDBACK_ENDPOINT = 'https://formspree.io/f/xvkpkqev';

export const githubRepoUrl = () => `https://github.com/${GITHUB_REPO}`;
export const githubIssuesUrl = () => `https://github.com/${GITHUB_REPO}/issues`;
// Nieuw issue met een voorgevulde titel: zo is te tellen om welke talen gevraagd wordt.
export const githubLanguageRequestUrl = () => `https://github.com/${GITHUB_REPO}/issues/new?title=Language%20request%3A%20`;

// Vergelijk twee "x.y.z"-versies; >0 als a nieuwer is dan b.
export function compareVersions(a, b) {
  const pa = String(a).replace(/^v/, '').split('.').map(n => parseInt(n, 10) || 0);
  const pb = String(b).replace(/^v/, '').split('.').map(n => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] || 0) - (pb[i] || 0);
    if (d !== 0) return d;
  }
  return 0;
}

// Checken op een nieuwere release. Geeft {version, url} terug wanneer er een
// nieuwere versie is, null als we bij zijn — en GOOIT wanneer er niet
// gecontroleerd kón worden (geen internet, firewall, GitHub-rate-limit, repo
// nog niet aangemaakt). Dat onderscheid is nodig voor de knop "Controleer op
// updates": zonder internet zei die eerst "Je gebruikt de nieuwste versie".
// De stille controle bij het opstarten vangt de fout zelf af (App.svelte:
// runUpdateCheck) — een update-check mag de opstart nooit storen.
//
// Dit is sinds 0.7.40 de TERUGVAL-route: lib/updater.js probeert eerst
// latest.json van de release (dan kan er met één knop bijgewerkt worden) en
// valt hierop terug als dat niets oplevert — bijvoorbeeld op macOS, vlak na
// het publiceren van een release (installers nog niet klaar), of zonder
// latest.json. De melding biedt dan alleen de downloadpagina.
/** Een release is klaar als hij geen concept is en latest.json al bevat. */
export function releaseKlaar(rel) {
  if (!rel || rel.draft || rel.prerelease) return false;
  return (rel.assets || []).some(a => a && a.name === 'latest.json' && (a.state ?? 'uploaded') === 'uploaded');
}

export async function checkForUpdate(currentVersion) {
  if (GITHUB_REPO.startsWith('INVULLEN')) return null; // nog niet gekoppeld
  // fetch() gooit zelf bij een netwerkfout (TypeError: Failed to fetch).
  const res = await fetch(`https://api.github.com/repos/${GITHUB_REPO}/releases/latest`, {
    headers: { Accept: 'application/vnd.github+json' },
  });
  if (!res.ok) {
    // 403/429 = rate-limit, 404 = geen release, 5xx = GitHub zelf: allemaal
    // "kon niet controleren", geen bewijs dat we bij zijn.
    throw new Error(`GitHub-API antwoordde HTTP ${res.status}`);
  }
  const rel = await res.json();
  const latest = String(rel.tag_name || '').replace(/^v/, '');
  if (!latest || compareVersions(latest, currentVersion) <= 0) return null;
  // Pas melden als de release echt klaar is (0.8.96): direct na het
  // publiceren bestaat de tag al, maar bouwt CI nog minutenlang de
  // installers. latest.json komt er als allerlaatste bij, als alle
  // platformen klaar zijn — tot dan geen melding en geen downloadknop.
  if (!releaseKlaar(rel)) return null;
  return { version: latest, url: rel.html_url || githubRepoUrl() + '/releases' };
}
