//! Gecomprimeerde Hauptwerk-orgeldefinities.
//!
//! Hauptwerk kan een ODF "compacted" wegschrijven; bovenin het bestand staat
//! dan `<Control_FileIsCompacted_AlwaysSetThisToNIfEditingManually>Y</…>`. Elk
//! object wordt daarbij één regel met letter-aliassen in plaats van volledige
//! veldnamen:
//!
//! ```text
//! lang:    <Stop><StopID>1</StopID><Name>Gedekt 8</Name><DivisionID>5</DivisionID>…</Stop>
//! compact: <o><a>1</a><c>5</c><d>19001</d><e>2402</e><f>10</f><b>Gedekt 8</b></o>
//! ```
//!
//! De letters volgen de veldvolgorde van het Hauptwerk-schema (a = eerste veld,
//! b = tweede, …) en velden met hun standaardwaarde worden weggelaten. Die
//! volgorde verschilt echter per formaatversie: in versie 4 is het eerste veld
//! van `EnclosurePipe` de PipeID, in versie 5 de EnclosureID, en `Sample` heeft
//! in versie 5 meer velden dan in versie 4. Een vaste tabel is dus niet genoeg.
//!
//! Daarom leidt deze module de betekenis van de letters af uit het bestand
//! zelf: uit de verwijzingen tussen de objectlijsten (welke letter van een pijp
//! bevat getallen die allemaal voorkomen als RankID?), uit de vorm van de
//! waarden (tekst, bestandsnaam, getal in een bereik) en uit structuur (de
//! MIDI-noot is binnen één rang uniek). De schemavolgorde van versie 4 dient
//! daarbij alleen als voorkeur wanneer meerdere letters even goed passen.
//!
//! Wat eruit komt is een gewone [`FieldMap`] met de lange veldnamen, zodat de
//! rest van de importer niets van het verschil merkt.

use std::collections::{HashMap, HashSet};

use tracing::{info, warn};

/// Veldnaam → waarde, zoals de rest van de importer het verwacht.
pub(crate) type FieldMap = HashMap<String, String>;

/// Objecttypen die de importer leest, in de volgorde waarin ze van elkaar
/// afhangen: eerst de lijsten waar andere naar verwijzen.
pub(crate) const OBJECTTYPEN: &[&str] = &[
    "Division",
    "Keyboard",
    "Switch",
    "Rank",
    "Stop",
    "StopRank",
    "Pipe_SoundEngine01",
    "Pipe_SoundEngine01_Layer",
    "Sample",
    "Pipe_SoundEngine01_AttackSample",
    "Pipe_SoundEngine01_ReleaseSample",
    "Enclosure",
    "EnclosurePipe",
    "KeyAction",
    "ContinuousControl",
];

/// Staat `Control_FileIsCompacted…` op `Y`? Dan zijn alle objectlijsten ná
/// `_General` in de korte `<o>`-vorm geschreven. (`_General` zelf blijft
/// altijd leesbaar, vandaar dat organaam en bouwer ook zonder deze module
/// doorkwamen.)
pub(crate) fn is_gecomprimeerd(xml: &str) -> bool {
    let kop: &str = &xml[..xml.len().min(20_000)];
    match kop.find("<Control_FileIsCompacted") {
        Some(i) => kop[i..]
            .find('>')
            .map(|j| kop[i + j + 1..].trim_start().starts_with('Y'))
            .unwrap_or(false),
        None => false,
    }
}

/// De rauwe objecten van één lijst: letter → waarde.
fn rauwe_objecten(xml: &str, object_type: &str) -> Vec<FieldMap> {
    let kop = format!("<ObjectList ObjectType=\"{}\">", object_type);
    let start = match xml.find(&kop) {
        Some(i) => i + kop.len(),
        None => return Vec::new(),
    };
    let eind = xml[start..]
        .find("</ObjectList>")
        .map(|i| start + i)
        .unwrap_or(xml.len());
    let body = &xml[start..eind];

    let mut uit = Vec::new();
    let mut pos = 0usize;
    while let Some(s) = body[pos..].find("<o>") {
        let obj_start = pos + s + 3;
        let e = match body[obj_start..].find("</o>") {
            Some(i) => obj_start + i,
            None => break,
        };
        uit.push(velden_van_object(&body[obj_start..e]));
        pos = e + 4;
    }
    uit
}

/// `<a>1</a><b>Gedekt 8</b>` → {a: "1", b: "Gedekt 8"}.
fn velden_van_object(body: &str) -> FieldMap {
    let mut map = FieldMap::new();
    let mut rest = body;
    while let Some(lt) = rest.find('<') {
        let na = &rest[lt + 1..];
        let gt = match na.find('>') {
            Some(j) => j,
            None => break,
        };
        let tag = &na[..gt];
        if tag.starts_with('/') || tag.is_empty() {
            rest = &na[gt + 1..];
            continue;
        }
        // Leeg veld `<a/>`: overslaan, dat is de standaardwaarde.
        if let Some(_naam) = tag.strip_suffix('/') {
            rest = &na[gt + 1..];
            continue;
        }
        let na_tag = &na[gt + 1..];
        let sluit = format!("</{}>", tag);
        match na_tag.find(&sluit) {
            Some(e) => {
                map.insert(tag.to_string(), ontsnap(&na_tag[..e]));
                rest = &na_tag[e + sluit.len()..];
            }
            None => break,
        }
    }
    map
}

/// De vijf XML-entiteiten die Hauptwerk gebruikt, plus `&#xNN;`.
fn ontsnap(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut uit = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        uit.push_str(&rest[..i]);
        let na = &rest[i..];
        let eind = match na.find(';') {
            Some(j) if j <= 10 => j,
            _ => {
                uit.push('&');
                rest = &na[1..];
                continue;
            }
        };
        let ent = &na[1..eind];
        let vervang = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match vervang {
            Some(c) => uit.push(c),
            None => uit.push_str(&na[..=eind]),
        }
        rest = &na[eind + 1..];
    }
    uit.push_str(rest);
    uit
}

/// Alle letters die in een lijst voorkomen, in alfabetische volgorde.
fn letters(objs: &[FieldMap]) -> Vec<String> {
    let mut set: HashSet<&str> = HashSet::new();
    for o in objs {
        for k in o.keys() {
            set.insert(k.as_str());
        }
    }
    let mut v: Vec<String> = set.into_iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

/// Welk deel van de objecten heeft dit veld én voldoet het aan `pred`?
/// (Objecten zónder het veld tellen niet mee: een weggelaten veld is de
/// standaardwaarde, niet een tegenvoorbeeld.)
fn dekking(objs: &[FieldMap], letter: &str, pred: impl Fn(&str) -> bool) -> (usize, usize) {
    let mut aanwezig = 0usize;
    let mut goed = 0usize;
    for o in objs {
        if let Some(v) = o.get(letter) {
            aanwezig += 1;
            if pred(v) {
                goed += 1;
            }
        }
    }
    (goed, aanwezig)
}

/// De letter waarvan de waarden verwijzen naar `doelen` (een verzameling
/// ID's uit een andere lijst). Vereist dat vrijwel elke waarde raak is en dat
/// het veld bij de meeste objecten voorkomt; bij gelijkspel wint de letter die
/// in `voorkeur` het vroegst staat.
fn kies_verwijzing(
    objs: &[FieldMap],
    doelen: &HashSet<u32>,
    uitsluiten: &[&str],
    voorkeur: &[&str],
) -> Option<String> {
    if doelen.is_empty() {
        return None;
    }
    let mut beste: Option<(String, f32, usize)> = None;
    for l in letters(objs) {
        if uitsluiten.contains(&l.as_str()) {
            continue;
        }
        let (goed, aanwezig) = dekking(objs, &l, |v| {
            v.trim().parse::<u32>().map(|n| doelen.contains(&n)).unwrap_or(false)
        });
        if aanwezig == 0 {
            continue;
        }
        let kwaliteit = goed as f32 / aanwezig as f32;
        if kwaliteit < 0.95 || aanwezig * 2 < objs.len() {
            continue;
        }
        let rang = voorkeur.iter().position(|p| *p == l).unwrap_or(usize::MAX);
        let beter = match &beste {
            None => true,
            Some((_, k, r)) => kwaliteit > *k + 0.01 || ((kwaliteit - *k).abs() <= 0.01 && rang < *r),
        };
        if beter {
            beste = Some((l, kwaliteit, rang));
        }
    }
    beste.map(|(l, _, _)| l)
}

/// Letters die bij minstens `min` objecten voorkomen en daar overal dezelfde
/// waarde hebben.
fn constante_letters(objs: &[FieldMap], min: usize) -> Vec<String> {
    letters(objs)
        .into_iter()
        .filter(|l| {
            let mut waarden = objs.iter().filter_map(|o| o.get(l));
            let Some(eerste) = waarden.next() else { return false };
            let mut n = 1usize;
            for w in waarden {
                if w != eerste {
                    return false;
                }
                n += 1;
            }
            n >= min
        })
        .collect()
}

/// Ziet deze waarde eruit als vrije tekst (een naam)?
/// Dezelfde regel als `kies_verwijzing`, maar zonder minimumdekking: voor
/// velden die maar bij een handvol objecten voorkomen (zoals
/// `ControllingPalletSwitchID`, dat alleen bij pijpen op een eigen pallet
/// gevuld is). Minstens één object moet het veld hebben en vrijwel alle
/// waarden moeten raak zijn.
fn kies_schaarse_verwijzing(
    objs: &[FieldMap],
    doelen: &HashSet<u32>,
    uitsluiten: &[&str],
    voorkeur: &[&str],
) -> Option<String> {
    if doelen.is_empty() { return None; }
    let mut beste: Option<(String, f32, usize, usize)> = None;
    for l in letters(objs) {
        if uitsluiten.contains(&l.as_str()) { continue; }
        let (goed, aanwezig) = dekking(objs, &l, |v| {
            v.trim().parse::<u32>().map(|n| doelen.contains(&n)).unwrap_or(false)
        });
        if aanwezig == 0 { continue; }
        let kwaliteit = goed as f32 / aanwezig as f32;
        if kwaliteit < 0.95 { continue; }
        let rang = voorkeur.iter().position(|p| *p == l).unwrap_or(usize::MAX);
        let beter = match &beste {
            None => true,
            Some((_, k, a, r)) => {
                kwaliteit > *k + 0.01
                    || ((kwaliteit - *k).abs() <= 0.01 && (aanwezig > *a || (aanwezig == *a && rang < *r)))
            }
        };
        if beter {
            beste = Some((l, kwaliteit, aanwezig, rang));
        }
    }
    beste.map(|(l, _, _, _)| l)
}

/// Y/N-letters die in de objecten voorkomen (het veld moet in minstens één
/// object aanwezig zijn en vrijwel alleen "Y" of "N" bevatten).
fn jn_letters(objs: &[FieldMap], uitsluiten: &[&str]) -> Vec<String> {
    let mut uit = Vec::new();
    for l in letters(objs) {
        if uitsluiten.contains(&l.as_str()) {
            continue;
        }
        let (goed, aanwezig) = dekking(objs, &l, |v| matches!(v.trim(), "Y" | "N"));
        if aanwezig > 0 && goed * 10 >= aanwezig * 9 {
            uit.push(l);
        }
    }
    uit
}

/// Hoeveel keer de letter expliciet op "Y" staat.
fn aantal_j(objs: &[FieldMap], letter: &str) -> usize {
    objs.iter()
        .filter(|o| o.get(letter).map(|v| v.trim() == "Y").unwrap_or(false))
        .count()
}

/// De Y/N-letter met de kleinste resp. grootste expliciete Y-telling. In de
/// Switch-tabel is dat `DefaultToEngaged` (zelden Y) tegenover `Clickable`
/// (meestal Y voor de speelbare schakelaars). `voorkeur` kiest bij gelijkspel
/// de alfabetisch laagste van de genoemde letters.
fn kies_jn_grens(
    objs: &[FieldMap],
    kandidaten: &[String],
    kleinste: bool,
    voorkeur: &[&str],
) -> Option<String> {
    let mut beste: Option<(String, usize, usize)> = None;
    for l in kandidaten {
        let n = aantal_j(objs, l);
        let rang = voorkeur.iter().position(|p| *p == l).unwrap_or(usize::MAX);
        let beter = match &beste {
            None => true,
            Some((_, c, r)) => {
                let hoofd = if kleinste { n < *c } else { n > *c };
                hoofd || (n == *c && rang < *r)
            }
        };
        if beter {
            beste = Some((l.clone(), n, rang));
        }
    }
    beste.map(|(l, _, _)| l)
}

fn is_tekst(v: &str) -> bool {
    let t = v.trim();
    !t.is_empty()
        && t.parse::<f64>().is_err()
        && t != "Y"
        && t != "N"
        && !t.contains('/')
        && !t.contains('\\')
}

/// De letter met de naam van het object.
///
/// Doorslaggevend is niet hoeveel waarden tekst zijn, maar hoeveel
/// VERSCHILLENDE: een naam is per object anders, terwijl een vast opschrift
/// als "1. layer: Pipe tone" bij elke rang hetzelfde staat. Zonder dat
/// onderscheid koos deze functie bij Rotterdam de laagbeschrijving in plaats
/// van de rangnaam. De drempel is bewust ruim, want een enkel register dat
/// puur "16" heet telt niet als tekst.
fn kies_tekst(objs: &[FieldMap], uitsluiten: &[&str], voorkeur: &[&str]) -> Option<String> {
    let mut beste: Option<(String, usize, usize)> = None;
    for l in letters(objs) {
        if uitsluiten.contains(&l.as_str()) {
            continue;
        }
        let (goed, aanwezig) = dekking(objs, &l, is_tekst);
        if aanwezig * 2 < objs.len() || goed * 5 < aanwezig * 3 {
            continue;
        }
        let uniek: HashSet<&str> = objs
            .iter()
            .filter_map(|o| o.get(&l))
            .filter(|v| is_tekst(v))
            .map(|v| v.trim())
            .collect();
        let rang = voorkeur.iter().position(|p| *p == l).unwrap_or(usize::MAX);
        let beter = match &beste {
            None => true,
            Some((_, u, r)) => uniek.len() > *u || (uniek.len() == *u && rang < *r),
        };
        if beter {
            beste = Some((l, uniek.len(), rang));
        }
    }
    beste.map(|(l, _, _)| l)
}

/// De letter met een bestandsnaam (een pad of iets met een extensie).
fn kies_bestandsnaam(objs: &[FieldMap]) -> Option<String> {
    letters(objs).into_iter().find(|l| {
        let (goed, aanwezig) = dekking(objs, l, |v| {
            let t = v.trim().to_ascii_lowercase();
            t.ends_with(".wav") || t.ends_with(".wv") || (t.contains('/') && t.len() > 4)
        });
        aanwezig > 0 && goed * 10 >= aanwezig * 9
    })
}

/// De letter waarvan de waarden gehele getallen in `[lo, hi]` zijn.
fn kies_getal(
    objs: &[FieldMap],
    lo: i64,
    hi: i64,
    uitsluiten: &[&str],
    voorkeur: &[&str],
) -> Option<String> {
    let kandidaten: Vec<String> = letters(objs)
        .into_iter()
        .filter(|l| !uitsluiten.contains(&l.as_str()))
        .filter(|l| {
            let (goed, aanwezig) = dekking(objs, l, |v| {
                v.trim().parse::<i64>().map(|n| n >= lo && n <= hi).unwrap_or(false)
            });
            aanwezig > 0 && goed == aanwezig
        })
        .collect();
    voorkeur
        .iter()
        .find(|p| kandidaten.iter().any(|k| k == *p))
        .map(|p| p.to_string())
        .or_else(|| kandidaten.into_iter().next())
}

/// De letters van `Pitch_SpecificationMethodCode` en `Pitch_ExactSamplePitch` van
/// een Sample. Methodecode: elke aanwezige waarde is 1..4 en er komt minstens één
/// 4 voor ("exacte frequentie"). Frequentie: een decimaal getal tussen 4 Hz en
/// 30 kHz dat alleen staat bij samples met methode 4, en daar bij vrijwel allemaal.
/// Zonder methode 4 is er geen exacte toonhoogte en blijven beide weg (de WAV
/// beslist dan, zoals bij de lange vorm).
fn kies_samplepitch(objs: &[FieldMap], uitsluiten: &[&str]) -> (Option<String>, Option<String>) {
    let methode = letters(objs).into_iter()
        .filter(|l| !uitsluiten.contains(&l.as_str()))
        .filter(|l| {
            let (goed, aanwezig) = dekking(objs, l, |v| matches!(v.trim(), "1" | "2" | "3" | "4"));
            let (vier, _) = dekking(objs, l, |v| v.trim() == "4");
            aanwezig > 0 && goed == aanwezig && vier > 0
        })
        .min_by_key(|l| if l == "d" { 0 } else { 1 });
    let Some(m) = methode else { return (None, None) };
    let met_vier: Vec<&FieldMap> = objs.iter().filter(|o| o.get(&m).map(|v| v.trim()) == Some("4")).collect();
    let hz = letters(objs).into_iter()
        .filter(|l| l != &m && !uitsluiten.contains(&l.as_str()))
        .filter(|l| {
            let mut bij_vier = 0usize;
            for o in objs {
                let Some(v) = o.get(l) else { continue };
                let Ok(f) = v.trim().parse::<f64>() else { return false };
                if !(4.0..=30_000.0).contains(&f) { return false; }
                if o.get(&m).map(|x| x.trim()) != Some("4") { return false; }
                bij_vier += 1;
            }
            bij_vier * 10 >= met_vier.len() * 9
        })
        .min_by_key(|l| if l == "g" { 0 } else { 1 });
    (Some(m), hz)
}

/// De letter van de ActionEffectCode: elke aanwezige waarde is 1, 2 of 3, en
/// er komt minstens één 2 of 3 voor (zonder effectgeluiden is er niets te
/// onderscheiden en blijft het veld weg: dan is alles een gewone pijp).
fn kies_effectcode(objs: &[FieldMap], uitsluiten: &[&str]) -> Option<String> {
    letters(objs).into_iter()
        .filter(|l| !uitsluiten.contains(&l.as_str()))
        .find(|l| {
            let (goed, aanwezig) = dekking(objs, l, |v| matches!(v.trim(), "1" | "2" | "3"));
            let (effect, _) = dekking(objs, l, |v| matches!(v.trim(), "2" | "3"));
            aanwezig > 0 && goed == aanwezig && effect > 0
        })
}

/// Het ActionTypeCode naast een bekende effectcode-letter: een letter met
/// precies twee waarden, "1" (pijp) en één andere die ook bij StopRanks met
/// effect 2/3 voorkomt (geluid). Geeft (letter, geluidwaarde).
fn kies_actietype(objs: &[FieldMap], effect_letter: &str) -> Option<(String, String)> {
    letters(objs).into_iter()
        .filter(|l| l != effect_letter && l != "a")
        .find_map(|l| {
            let waarden: HashSet<&str> = objs.iter().filter_map(|o| o.get(l.as_str()).map(|v| v.trim())).collect();
            if waarden.len() != 2 || !waarden.contains("1") {
                return None;
            }
            let x = waarden.into_iter().find(|v| *v != "1")?.to_string();
            let bij_effect = objs.iter().any(|o| {
                o.get(effect_letter).is_some_and(|v| matches!(v.trim(), "2" | "3"))
                    && o.get(l.as_str()).map(|v| v.trim()) == Some(x.as_str())
            });
            bij_effect.then_some((l, x))
        })
}

/// De letter met een octaafsprong: elke aanwezige waarde is een veelvoud van
/// 12, niet 0, en ligt binnen drie octaven (koppels op 16', 4', 2' …).
fn kies_octaafsprong(objs: &[FieldMap], uitsluiten: &[&str]) -> Option<String> {
    letters(objs).into_iter()
        .filter(|l| !uitsluiten.contains(&l.as_str()))
        .find(|l| {
            let (goed, aanwezig) = dekking(objs, l, |v| {
                v.trim().parse::<i64>().map(|n| n != 0 && n % 12 == 0 && n.abs() <= 36).unwrap_or(false)
            });
            aanwezig > 0 && goed == aanwezig
        })
}

/// De MIDI-noot van een pijp: binnen één rang is elke noot uniek, en de
/// waarden liggen in het MIDI-bereik. Dat is een veel scherper kenmerk dan
/// "een getal tussen 0 en 127", want dat zijn meerdere velden.
fn kies_midi_noot(pijpen: &[FieldMap], rank_letter: &str) -> Option<String> {
    let mut beste: Option<(String, usize)> = None;
    for l in letters(pijpen) {
        if l == rank_letter || l == "a" {
            continue;
        }
        let mut per_rang: HashMap<&str, Vec<i64>> = HashMap::new();
        let mut buiten_bereik = false;
        for p in pijpen {
            let (Some(r), Some(v)) = (p.get(rank_letter), p.get(&l)) else { continue };
            match v.trim().parse::<i64>() {
                Ok(n) if (0..=127).contains(&n) => per_rang.entry(r.as_str()).or_default().push(n),
                _ => {
                    buiten_bereik = true;
                    break;
                }
            }
        }
        if buiten_bereik || per_rang.is_empty() {
            continue;
        }
        let uniek = per_rang
            .values()
            .filter(|v| {
                let set: HashSet<i64> = v.iter().copied().collect();
                set.len() == v.len()
            })
            .count();
        let totaal: usize = per_rang.values().map(|v| v.len()).sum();
        if uniek * 10 < per_rang.len() * 9 {
            continue;
        }
        if beste.as_ref().map(|(_, t)| totaal > *t).unwrap_or(true) {
            beste = Some((l, totaal));
        }
    }
    beste.map(|(l, _)| l)
}

/// Een veld dat binnen één rang constant is (voetmaat, stemming) en in een
/// plausibel bereik ligt.
fn kies_rangconstante(
    pijpen: &[FieldMap],
    rank_letter: &str,
    lo: i64,
    hi: i64,
    uitsluiten: &[&str],
    voorkeur: &[&str],
) -> Option<String> {
    let kandidaten: Vec<String> = letters(pijpen)
        .into_iter()
        .filter(|l| l != rank_letter && l != "a" && !uitsluiten.contains(&l.as_str()))
        .filter(|l| {
            let mut per_rang: HashMap<&str, HashSet<i64>> = HashMap::new();
            let mut aanwezig = 0usize;
            for p in pijpen {
                let (Some(r), Some(v)) = (p.get(rank_letter), p.get(l)) else { continue };
                match v.trim().parse::<i64>() {
                    Ok(n) if (lo..=hi).contains(&n) => {
                        aanwezig += 1;
                        per_rang.entry(r.as_str()).or_default().insert(n);
                    }
                    _ => return false,
                }
            }
            if aanwezig * 2 < pijpen.len() || per_rang.is_empty() {
                return false;
            }
            let constant = per_rang.values().filter(|s| s.len() == 1).count();
            constant * 10 >= per_rang.len() * 8
        })
        .collect();
    voorkeur
        .iter()
        .find(|p| kandidaten.iter().any(|k| k == *p))
        .map(|p| p.to_string())
        .or_else(|| kandidaten.into_iter().next())
}

/// De letter die naar de alternatieve rang wijst: de "tremmed" opname waar
/// de tremulant het register naartoe zet.
///
/// `kies_verwijzing` helpt hier niet, want dit veld staat maar bij een handvol
/// registers (Rotterdam: 32 van de 201). Het kenmerk is een ander: de rangen
/// waar het naar wijst worden nérgens als gewone rang gebruikt. Dat zijn
/// precies de tremulant-rangen, en geen enkel ander veld doet dat.
fn kies_alternatieve_rang(
    stopranks: &[FieldMap],
    rank_letter: &str,
    rang_ids: &HashSet<u32>,
) -> Option<String> {
    let gewone: HashSet<&str> = stopranks
        .iter()
        .filter_map(|o| o.get(rank_letter))
        .map(|v| v.trim())
        .collect();

    let mut beste: Option<(usize, String)> = None;
    for l in letters(stopranks) {
        if l == rank_letter || l == "a" {
            continue;
        }
        let mut treffers = 0usize;
        let mut goed = true;
        for o in stopranks {
            let Some(v) = o.get(&l).map(|v| v.trim()).filter(|v| !v.is_empty()) else { continue };
            // Een geldig rangnummer, niet de eigen rang, en een rang die
            // nergens gewoon gespeeld wordt.
            let geldig = v
                .parse::<u32>()
                .map(|n| rang_ids.contains(&n))
                .unwrap_or(false);
            if !geldig || gewone.contains(v) {
                goed = false;
                break;
            }
            treffers += 1;
        }
        if goed && treffers > 0 && beste.as_ref().is_none_or(|(t, _)| treffers > *t) {
            beste = Some((treffers, l));
        }
    }
    beste.map(|(_, l)| l)
}

/// Het veld dat zegt tot welke toetsduur een release hoort.
///
/// Een set met een korte, een middellange en een lange release heeft per laag
/// drie van die grenzen, en juist daarin verschillen ze: 167 ms, 335 ms, en
/// een die ontbreekt omdat "geen grens" de standaardwaarde is. Andere
/// getalvelden op een release — de crossfade-lengte, het pakketnummer — zijn
/// binnen één laag vaak juist gelijk. Daar houden we ze uit elkaar.
///
/// Op bereik kiezen werkt hier niet: de crossfade-lengte (62-112) en het
/// vaste `4` vallen in hetzelfde bereik als een grens in milliseconden.
fn kies_releasegrens(
    releases: &[FieldMap],
    laag_letter: &str,
    uitsluiten: &[&str],
) -> Option<String> {
    let mut groepen: HashMap<&str, Vec<&FieldMap>> = HashMap::new();
    for r in releases {
        if let Some(l) = r.get(laag_letter) {
            groepen.entry(l.as_str()).or_default().push(r);
        }
    }
    let meervoudig: Vec<&Vec<&FieldMap>> = groepen.values().filter(|g| g.len() > 1).collect();
    // Eén release per laag: dan is er niets te kiezen en hoort er ook geen
    // grens te zijn.
    if meervoudig.len() < 3 {
        return None;
    }

    let mut beste: Option<(i64, String)> = None;
    for l in letters(releases) {
        if uitsluiten.contains(&l.as_str()) {
            continue;
        }
        let (goed, aanwezig) = dekking(releases, &l, |v| {
            matches!(v.trim().parse::<i64>(), Ok(n) if (1..=600_000).contains(&n))
        });
        if aanwezig == 0 || goed != aanwezig {
            continue;
        }
        let mut score: i64 = 0;
        for groep in &meervoudig {
            let waarden: Vec<&String> = groep.iter().filter_map(|r| r.get(&l)).collect();
            let ontbreekt = groep.len() - waarden.len();
            let uniek: HashSet<&String> = waarden.iter().copied().collect();
            // Hooguit één release zonder waarde (dat is de lange, met de
            // standaardwaarde), en de rest allemaal verschillend.
            if !waarden.is_empty() && ontbreekt <= 1 && uniek.len() == waarden.len() {
                score += 1;
            } else {
                score -= 1;
            }
        }
        // Een ruime meerderheid van de lagen moet kloppen; anders is het een
        // veld dat er toevallig een paar keer op lijkt.
        if score * 2 > meervoudig.len() as i64
            && beste.as_ref().is_none_or(|(b, _)| score > *b)
        {
            beste = Some((score, l));
        }
    }
    beste.map(|(_, l)| l)
}

/// De weggelaten standaardwaarde van de MIDI-noot van een pijp.
///
/// In een gecomprimeerde ODF staat een veld er niet wanneer het zijn
/// standaardwaarde heeft — en die is voor de MIDI-noot niet 0 maar 60, de c'.
/// Zonder dat besef ontbreekt in bijna elke rang precies één pijp: juist de
/// c' midden in het klavier. We leiden de waarde af uit de gaten: rangen met
/// één pijp zónder notenveld horen precies één ontbrekende noot in hun bereik
/// te hebben, en die is overal dezelfde.
fn standaard_midi_noot(
    pijpen: &[FieldMap],
    rank_letter: &str,
    noot_letter: &str,
) -> Option<u32> {
    let mut bekend: HashMap<&str, HashSet<u32>> = HashMap::new();
    let mut zonder: HashMap<&str, usize> = HashMap::new();
    for p in pijpen {
        let Some(r) = p.get(rank_letter).map(|s| s.as_str()) else { continue };
        match p.get(noot_letter).and_then(|v| v.trim().parse::<u32>().ok()) {
            Some(n) => {
                bekend.entry(r).or_default().insert(n);
            }
            None => *zonder.entry(r).or_default() += 1,
        }
    }
    let mut stemmen: HashMap<u32, usize> = HashMap::new();
    for (rang, n_zonder) in &zonder {
        if *n_zonder != 1 {
            continue;
        }
        let Some(noten) = bekend.get(rang) else { continue };
        let (Some(&lo), Some(&hi)) = (noten.iter().min(), noten.iter().max()) else { continue };
        let gaten: Vec<u32> = (lo..=hi).filter(|n| !noten.contains(n)).collect();
        if gaten.len() == 1 {
            *stemmen.entry(gaten[0]).or_default() += 1;
        }
    }
    stemmen
        .into_iter()
        .max_by_key(|(_, n)| *n)
        .filter(|(_, n)| *n >= 3)
        .map(|(waarde, _)| waarde)
}

/// Eerste toets, aantal toetsen en octaafsprong van een StopRank horen bij
/// elkaar: samen bepalen ze welke pijp onder welke toets komt. We kiezen de
/// combinatie waarbij de meeste toetsen een pijp opleveren die in die rang
/// ook echt bestaat.
///
/// Dat is hier geen luxe. In de Rotterdamse set staat een veld dat overal `1`
/// is precies in het bereik van een octaafsprong; een tabel op bereik alleen
/// koos dat veld en verschoof het hele orgel een halve toon omhoog — met
/// samples die bestaan, dus zonder dat er iets zou opvallen behalve de
/// toonhoogte.
fn kies_toetsbereik(
    stopranks: &[FieldMap],
    rank_letter: &str,
    noten_per_rang: &HashMap<u32, HashSet<u32>>,
) -> (Option<String>, Option<String>, Option<String>) {
    // Een veld met overal dezelfde waarde is een vlag (ActionTypeCode = 1 …),
    // geen toetsbereik; als kandidaat leverde het een verschuiving van +1 of
    // "1 toets per StopRank" op.
    let constant = |l: &str| -> bool {
        let mut waarden = stopranks.iter().filter_map(|o| o.get(l).map(|v| v.trim()));
        match waarden.next() {
            Some(eerste) => waarden.all(|v| v == eerste),
            None => true,
        }
    };
    let getal_kandidaten = |lo: i64, hi: i64| -> Vec<String> {
        letters(stopranks)
            .into_iter()
            .filter(|l| l != rank_letter && l != "a" && !constant(l))
            .filter(|l| {
                let (goed, aanwezig) =
                    dekking(stopranks, l, |v| matches!(v.trim().parse::<i64>(), Ok(n) if (lo..=hi).contains(&n)));
                aanwezig > 0 && goed == aanwezig
            })
            .collect()
    };
    // Stap 1: een duidelijk aantal-veld (bij minstens de helft van de
    // StopRanks, 2..128 toetsen, de grootste minstens 12) ligt meteen vast.
    // Zonder aantal telt de score de hele rang mee, ook pijpen boven het
    // klavier (uitgebouwd voor de superkoppel); dan scoorde "geen velden"
    // altijd hoger dan het echte aantal, en viel de verschuiving van een
    // transmissie ("Bourdon 8' uit Bourdon 16'") mee weg.
    let aantal_vast = letters(stopranks)
        .into_iter()
        .filter(|l| l != rank_letter && l != "a")
        .filter(|l| {
            let (goed, aanwezig) =
                dekking(stopranks, l, |v| matches!(v.trim().parse::<i64>(), Ok(n) if (2..=128).contains(&n)));
            let grootste = stopranks.iter()
                .filter_map(|o| o.get(l.as_str()).and_then(|v| v.trim().parse::<i64>().ok()))
                .max().unwrap_or(0);
            aanwezig * 2 >= stopranks.len() && goed == aanwezig && grootste >= 12
        })
        .max_by_key(|l| dekking(stopranks, l, |_| true).1);
    // `None` = het veld ontbreekt en de standaardwaarde geldt.
    let eerste_kand: Vec<Option<String>> = std::iter::once(None)
        .chain(getal_kandidaten(12, 108).into_iter().filter(|l| Some(l) != aantal_vast.as_ref()).map(Some))
        .collect();
    let aantal_kand: Vec<Option<String>> = match &aantal_vast {
        Some(l) => vec![Some(l.clone())],
        None => std::iter::once(None).chain(getal_kandidaten(1, 128).into_iter().map(Some)).collect(),
    };
    let inc_kand: Vec<Option<String>> = std::iter::once(None)
        .chain(getal_kandidaten(-48, 48).into_iter().filter(|l| Some(l) != aantal_vast.as_ref()).map(Some))
        .collect();

    let haal = |o: &FieldMap, l: &Option<String>| -> Option<i64> {
        l.as_ref().and_then(|l| o.get(l)).and_then(|v| v.trim().parse::<i64>().ok())
    };

    let mut beste: Option<(i64, usize, usize, Option<String>, Option<String>, Option<String>)> = None;
    for eerste in &eerste_kand {
        for aantal in &aantal_kand {
            if aantal.is_some() && aantal == eerste {
                continue;
            }
            for inc in &inc_kand {
                if inc.is_some() && (inc == eerste || inc == aantal) {
                    continue;
                }
                let mut score: i64 = 0;
                for sr in stopranks {
                    let Some(rid) = sr.get(rank_letter).and_then(|v| v.trim().parse::<u32>().ok()) else { continue };
                    let Some(noten) = noten_per_rang.get(&rid) else { continue };
                    let f = haal(sr, eerste).unwrap_or(EERSTE_TOETS_STANDAARD);
                    let i = haal(sr, inc).unwrap_or(0);
                    // Zonder expliciet aantal beslaat de StopRank de hele rang.
                    let n = haal(sr, aantal)
                        .unwrap_or_else(|| hele_rang(noten, f, i));
                    for k in 0..n {
                        let noot = f + k + i;
                        if (0..=127).contains(&noot) && noten.contains(&(noot as u32)) {
                            score += 1;
                        } else {
                            score -= 1;
                        }
                    }
                }
                // Bij gelijke dekking wint eerst de verklaring die meer velden
                // van de definitie gebruikt (die landen óók op bestaande
                // pijpen, maar zijn wat er staat), dan de eenvoudigste.
                let velden = usize::from(eerste.is_some()) + usize::from(inc.is_some());
                let eenvoud = usize::from(inc.is_none()) + usize::from(eerste.is_none());
                let beter = match &beste {
                    None => true,
                    Some((s0, v0, e0, _, _, _)) => score > *s0
                        || (score == *s0 && (velden > *v0 || (velden == *v0 && eenvoud > *e0))),
                };
                if beter {
                    beste = Some((score, velden, eenvoud, eerste.clone(), aantal.clone(), inc.clone()));
                }
            }
        }
    }
    match beste {
        Some((_, _, _, e, a, i)) => (e, a, i),
        None => (None, None, None),
    }
}

/// De standaard-eerste toets van een StopRank: C groot (MIDI 36).
pub(crate) const EERSTE_TOETS_STANDAARD: i64 = 36;

/// Hoeveel toetsen een StopRank zonder expliciet aantal beslaat: tot en met
/// de hoogste pijp van zijn rang.
pub(crate) fn hele_rang(noten: &HashSet<u32>, eerste: i64, inc: i64) -> i64 {
    match noten.iter().max() {
        Some(&hoogste) => (hoogste as i64 - inc - eerste + 1).max(0),
        None => 0,
    }
}

/// De ID's uit de eerste kolom van een lijst (`a` is altijd het eerste veld
/// van de sleutel).
/// De letters van het windwerk in een gecomprimeerde definitie (D4, fase 3).
///
/// Geteld in alle 14 gecomprimeerde sets met windwerk (formaatversies 4.00, 4.20014 en 5.00300): de letters zijn
/// overal dezelfde, anders dan bij `EnclosurePipe` (zie `D4-fase3-telling.md`). Daarom een vaste tabel, met een
/// controle per bestand op vorm en verwijzingen; past één ding niet, dan geen windwerk (liever niets dan een gok).
///
/// - Lade: a = ID, b = naam, c = oneindig volume (Y), d = volume, e = druk (inch), g = heeft balg (Y), h/i = breedte en
///   lengte van de balg, j = slag, n = massa die de druk geeft, r = demping.
/// - Verbinding: a/b = eerste/tweede lade, c = naam, d = klepcode (1–3), h = doorstroming (kg/s), i = referentiedruk.
/// - Pijp: r = lade waar de wind vandaan komt, s = lade waar hij heen gaat (gecontroleerd, niet gelezen: het windmodel
///   gebruikt hem niet, en in sommige sets geeft de bestaande lezer `s` al de betekenis pallet-schakelaar), t = verbruik
///   (kg/s), u = referentiedruk. Leeg als geen enkele pijp een lade heeft (dan blijven de pijpvelden ongelezen).
fn windwerk_letters(
    laden: &[FieldMap],
    verbindingen: &[FieldMap],
    pijpen: &[FieldMap],
) -> Option<[Vec<(Option<String>, &'static str)>; 3]> {
    if laden.is_empty() {
        return None;
    }
    let getal = |o: &FieldMap, l: &str| o.get(l).and_then(|v| v.trim().parse::<f64>().ok());
    let jn = |o: &FieldMap, l: &str| o.get(l).is_none_or(|v| matches!(v.trim(), "Y" | "N"));
    // Elke lade een uniek geheel ID en een naam; Y/N waar Y/N hoort.
    let mut ids = HashSet::new();
    for o in laden {
        let id = o.get("a").and_then(|v| v.trim().parse::<u32>().ok())?;
        if !ids.insert(id) || !o.contains_key("b") || !jn(o, "c") || !jn(o, "g") {
            return None;
        }
        for l in ["d", "e", "j", "r"] {
            if o.contains_key(l) && getal(o, l).is_none_or(|v| v < 0.0) {
                return None;
            }
        }
        // Een balg heeft een oppervlak en een gewicht.
        if o.get("g").is_some_and(|v| v.trim() == "Y")
            && ["h", "i", "n"].iter().any(|l| getal(o, l).is_none_or(|v| v <= 0.0))
        {
            return None;
        }
    }
    let lade = |o: &FieldMap, l: &str| o.get(l).and_then(|v| v.trim().parse::<u32>().ok()).is_some_and(|i| ids.contains(&i));
    for o in verbindingen {
        if !lade(o, "a") || !lade(o, "b") {
            return None;
        }
        if o.get("d").is_some_and(|v| !matches!(v.trim(), "1" | "2" | "3")) {
            return None;
        }
        if getal(o, "h").is_none_or(|v| v < 0.0) || o.contains_key("i") && getal(o, "i").is_none_or(|v| v <= 0.0) {
            return None;
        }
    }
    let s = |l: &str| Some(l.to_string());
    let laden_paren = vec![
        (s("a"), "WindCompartmentID"),
        (s("b"), "Name"),
        (s("c"), "InfiniteVolume"),
        (s("d"), "StandardVolumeMetresCubed"),
        (s("e"), "DefaultAirPressureInches"),
        (s("g"), "Bellows_HasBellows"),
        (s("h"), "Bellows_FrameBaseWidthMetres"),
        (s("i"), "Bellows_FrameBaseLengthMetres"),
        (s("j"), "Bellows_MaximumExtensionMetres"),
        (s("n"), "Bellows_MassOfMovingBoardActedOnByGravityKg"),
        (s("r"), "Bellows_PositiveDampingCoefficient"),
    ];
    let mut verb_paren = vec![
        (s("a"), "FirstWindCompartmentID"),
        (s("b"), "SecondWindCompartmentID"),
        (s("c"), "Name"),
        (s("d"), "ValveControlTypeCode"),
        (s("h"), "MassFlowRateKilogramsPerSecAtReferencePressureDiff"),
        (s("i"), "ReferencePressureDifferenceInches"),
    ];
    // Wie de klep bedient: e = schakelaar en f = open bij ingeschakeld (alleen bij klepcode 2), g = doorlopende
    // regelaar (alleen bij klepcode 3). Zonder deze letters leek bij een gecomprimeerde set elke bediende klep
    // onvolledig en werd het windnetwerk van de bron in de Orgelbouwer afgewezen. Alleen overnemen als de vorm in
    // het hele bestand klopt; anders blijft het zoals het was.
    let klepvorm_klopt = verbindingen.iter().all(|o| {
        let code = o.get("d").map(|v| v.trim());
        let verwijzing = |l: &str| o.get(l).and_then(|v| v.trim().parse::<u32>().ok()).is_some_and(|i| i > 0);
        (!o.contains_key("e") || (code == Some("2") && verwijzing("e")))
            && (!o.contains_key("f") || (code == Some("2") && o.get("f").is_some_and(|v| matches!(v.trim(), "Y" | "N"))))
            && (!o.contains_key("g") || (code == Some("3") && verwijzing("g")))
    });
    if klepvorm_klopt {
        verb_paren.push((s("e"), "ValveControllingSwitchID"));
        verb_paren.push((s("f"), "ValveOpenIfControllingSwitchEngaged"));
        verb_paren.push((s("g"), "ValveControllingContinuousControlID"));
    }
    // Pijpen: de lade-letter moet bij elke pijp die hem heeft naar een lade wijzen, het verbruik een klein positief
    // getal zijn (kg/s), de referentiedruk positief.
    let met_lade = pijpen.iter().filter(|p| p.contains_key("r")).count();
    let pijp_ok = met_lade > 0
        && pijpen.iter().all(|p| {
            (!p.contains_key("r") || lade(p, "r"))
                && (!p.contains_key("s") || lade(p, "s"))
                && (!p.contains_key("t") || getal(p, "t").is_some_and(|v| v > 0.0 && v < 1.0))
                && (!p.contains_key("u") || getal(p, "u").is_some_and(|v| v > 0.0))
        });
    let pijp_paren = if pijp_ok {
        vec![
            (s("r"), "WindSupply_SourceWindCompartmentID"),
            (s("t"), "WindSupply_MassFlowRateKilogramsPerSecAtReferencePressureDiff"),
            (s("u"), "WindSupply_ReferencePressureDifferenceInches"),
        ]
    } else {
        Vec::new()
    };
    Some([laden_paren, verb_paren, pijp_paren])
}

fn id_verzameling(objs: &[FieldMap]) -> HashSet<u32> {
    objs.iter()
        .filter_map(|o| o.get("a"))
        .filter_map(|v| v.trim().parse::<u32>().ok())
        .collect()
}

/// Rapport over hoe veilig de automatische veldafleiding van een compacte
/// ODF is geslaagd. Niet elk niet-gevonden veld is even ernstig.
#[derive(Debug, Clone, Default)]
pub struct CompactVeldrapport {
    /// Identiteitsvelden (stop, pijp, sample, laag enz.) die niet zijn afgeleid.
    /// Zijn ze er niet, dan kan de importer de records niet verbinden; dat is
    /// een importfout.
    pub kritiek_ontbrekend: Vec<String>,
    /// Niet-cruciale velden (stemming, release-grens, alternatieve rang) die
    /// niet herkend zijn. Het orgel speelt wel, maar één of meer details uit de
    /// definitie worden niet toegepast.
    pub minder_belangrijk_ontbrekend: Vec<String>,
    /// Letters die bij veel objecten voorkomen maar waarvan we de betekenis niet
    /// konden afleiden. (objecttype, letter, aantal, totaal).
    pub letters_zonder_naam: Vec<(String, String, usize, usize)>,
}

/// De vertaaltabel van één gecomprimeerde ODF.
pub(crate) struct GecomprimeerdeOdf {
    /// objecttype → (letter → veldnaam)
    tabel: HashMap<String, HashMap<String, &'static str>>,
    /// Welke MIDI-noten elke rang heeft — nodig om een StopRank zonder
    /// expliciet aantal toetsen tot het einde van zijn rang te laten lopen.
    noten_per_rang: HashMap<u32, HashSet<u32>>,
    /// Velden die bij het inlezen aangevuld worden als ze ontbreken, omdat
    /// een weggelaten veld zijn standaardwaarde heeft: objecttype →
    /// (veldnaam, waarde).
    standaarden: HashMap<String, Vec<(&'static str, String)>>,
}

impl GecomprimeerdeOdf {
    /// Leidt de tabel af uit het bestand. Geeft `None` terug wanneer de ODF
    /// niet gecomprimeerd is (dan werkt de gewone lange-vorm-lezer).
    pub fn detecteer(xml: &str) -> Option<Self> {
        if !is_gecomprimeerd(xml) {
            return None;
        }
        let rauw: HashMap<&str, Vec<FieldMap>> = OBJECTTYPEN
            .iter()
            .map(|t| (*t, rauwe_objecten(xml, t)))
            .collect();
        let leeg: Vec<FieldMap> = Vec::new();
        let lijst = |t: &str| rauw.get(t).unwrap_or(&leeg);

        let div_ids = id_verzameling(lijst("Division"));
        let kbd_ids = id_verzameling(lijst("Keyboard"));
        let switch_ids = id_verzameling(lijst("Switch"));
        let rank_ids = id_verzameling(lijst("Rank"));
        let pipe_ids = id_verzameling(lijst("Pipe_SoundEngine01"));
        let layer_ids = id_verzameling(lijst("Pipe_SoundEngine01_Layer"));
        let sample_ids = id_verzameling(lijst("Sample"));
        let enc_ids = id_verzameling(lijst("Enclosure"));

        let mut tabel: HashMap<String, HashMap<String, &'static str>> = HashMap::new();
        let mut standaarden: HashMap<String, Vec<(&'static str, String)>> = HashMap::new();
        let mut zet = |typ: &str, paren: Vec<(Option<String>, &'static str)>| {
            let map: HashMap<String, &'static str> = paren
                .into_iter()
                .filter_map(|(l, naam)| l.map(|l| (l, naam)))
                .collect();
            tabel.insert(typ.to_string(), map);
        };

        // ── Division: a = ID, de naam is het enige tekstveld ──
        let d = lijst("Division");
        zet(
            "Division",
            vec![
                (Some("a".into()), "DivisionID"),
                (kies_tekst(d, &["a"], &["b"]), "Name"),
            ],
        );

        // ── Keyboard: a = ID, de lange naam ("1. manual [lowest]"), de
        //    afkorting ("1.man"), en de verwijzing naar de divisie die dit
        //    klavier normaal speelt. De namen dragen de manuaalnummering; de
        //    lijstvolgorde van de divisies klopt daar niet altijd mee (0.9.29).
        //    Zonder dit schema kwamen de keyboardvelden bij een gecomprimeerde
        //    set helemaal niet door (de ShortName-afkortingen evenmin).
        let kb = lijst("Keyboard");
        let kb_naam = kies_tekst(kb, &["a"], &["b", "c"]);
        let mut kb_uit: Vec<&str> = vec!["a"];
        if let Some(l) = &kb_naam {
            kb_uit.push(l.as_str());
        }
        let kb_kort = kies_tekst(kb, &kb_uit, &["c", "b"]);
        let kb_div = kies_verwijzing(kb, &div_ids, &["a"], &["d", "x", "e", "f"]);
        zet(
            "Keyboard",
            vec![
                (Some("a".into()), "Sys_ObjectID"),
                (kb_naam, "Name"),
                (kb_kort, "ShortName"),
                (kb_div, "Hint_PrimaryAssociatedDivisionID"),
            ],
        );

        // ── Switch: a = ID, naam, en de twee Y/N-vlaggen die we voor
        //    bijgeluiden/speelgoed nodig hebben.
        //
        // In het Hauptwerk-schema volgen de Y/N-velden elkaar als `d`
        // (Latching), `e` (DefaultToEngaged), `g`/`h` (AccessibleFor…),
        // `i` (Clickable). De schema-volgorde dient alleen als tiebreaker:
        // we kiezen `DefaultToEngaged` als de Y/N-letter met de kleinste
        // Y-telling (echt bijna geen schakelaar staat standaard aan), en
        // `Clickable` als de letter met de grootste Y-telling (de meeste
        // speelbare schakelaars zijn klikbaar). `Latching` en de
        // AccessibleFor-vlaggen hebben juist overwegend expliciete N's en
        // vallen daardoor vanzelf buiten de keuze.
        let sw = lijst("Switch");
        let sw_naam = kies_tekst(sw, &["a"], &["b"]);
        let sw_jn = jn_letters(sw, &["a"]);
        // Alleen letters met OVERWEGEND expliciete Y meedoen (anders pakt
        // "kleinste Y" een Latching-letter met 0 Y en 1000 N).
        let sw_jn_j: Vec<String> = sw_jn
            .iter()
            .filter(|l| {
                let (goed, aanwezig) = dekking(sw, l, |v| v.trim() == "Y");
                aanwezig > 0 && goed * 2 > aanwezig
            })
            .cloned()
            .collect();
        let sw_default = kies_jn_grens(sw, &sw_jn_j, true, &["e", "f", "d", "g", "h", "i"]);
        let sw_clickable_kandidaten: Vec<String> = sw_jn_j
            .iter()
            .filter(|l| sw_default.as_deref() != Some(l.as_str()))
            .cloned()
            .collect();
        let sw_click = kies_jn_grens(sw, &sw_clickable_kandidaten, false, &["i", "h", "g", "f", "e", "d"]);
        if let (Some(d), Some(c)) = (&sw_default, &sw_click) {
            info!(
                "Hauptwerk: Switch — letter '{}' is DefaultToEngaged, '{}' is Clickable",
                d, c
            );
        }
        zet(
            "Switch",
            vec![
                (Some("a".into()), "SwitchID"),
                (sw_naam, "Name"),
                (sw_default.clone(), "DefaultToEngaged"),
                (sw_click.clone(), "Clickable"),
            ],
        );
        // Hauptwerk-standaardwaarden voor Switch: beide Y/N-vlaggen zijn N
        // als het veld in de compacte vorm ontbreekt.
        standaarden.insert(
            "Switch".to_string(),
            vec![
                ("DefaultToEngaged", "N".to_string()),
                ("Clickable", "N".to_string()),
            ],
        );

        // ── Stop: a = ID, naam, en de verwijzing naar de divisie ──
        let st = lijst("Stop");
        zet(
            "Stop",
            vec![
                (Some("a".into()), "StopID"),
                (kies_tekst(st, &["a"], &["b"]), "Name"),
                (kies_verwijzing(st, &div_ids, &["a"], &["c"]), "DivisionID"),
            ],
        );

        // ── Rank: a = ID, naam ──
        let rk = lijst("Rank");
        zet(
            "Rank",
            vec![
                (Some("a".into()), "RankID"),
                (kies_tekst(rk, &["a"], &["b"]), "Name"),
            ],
        );

        // ── ContinuousControl: a = ID, b = naam, en (optioneel) de beginstand als getal 0..127 ──
        let cc = lijst("ContinuousControl");
        let cc_naam = kies_tekst(cc, &["a"], &["b"]);
        let mut cc_uit: Vec<&str> = vec!["a"];
        if let Some(l) = &cc_naam { cc_uit.push(l.as_str()); }
        // DefaultValue: komt bij een deel van de objecten voor; elke aanwezige waarde is een getal 0..127.
        // Eerst `f`, de letter in alle sets met windkleppen: in één set past ook `c` toevallig in dat bereik.
        let mut cc_letters = letters(cc);
        cc_letters.sort_by_key(|l| l != "f");
        let cc_default = cc_letters.into_iter()
            .filter(|l| !cc_uit.contains(&l.as_str()))
            .find(|l| {
                let mut gezien = false;
                for o in cc {
                    if let Some(v) = o.get(l) {
                        let v = v.trim();
                        if v.is_empty() { continue; }
                        match v.parse::<f32>() {
                            Ok(f) if (0.0..=127.0).contains(&f) => { gezien = true; }
                            _ => return false,
                        }
                    }
                }
                gezien
            });
        zet(
            "ContinuousControl",
            vec![
                (Some("a".into()), "ControlID"),
                (cc_naam, "Name"),
                (cc_default, "DefaultValue"),
            ],
        );
        // Een ontbrekende DefaultValue is 0, de waarde die het formaat weglaat: in de gecomprimeerde sets heten twee
        // regelaars "General Ctrl of value 0" en "... value 1", en alleen de tweede noemt een beginstand (1).
        standaarden.insert("ContinuousControl".to_string(), vec![("DefaultValue", "0".to_string())]);

        // ── Pijp: a = ID, de rang, de MIDI-noot en de voetmaat van de rang ──
        let pp = lijst("Pipe_SoundEngine01");
        let pp_rank = kies_verwijzing(pp, &rank_ids, &["a"], &["b"]);
        let pp_noot = pp_rank.as_deref().and_then(|r| kies_midi_noot(pp, r));
        let mut pp_uit: Vec<&str> = vec!["a"];
        if let Some(l) = &pp_rank {
            pp_uit.push(l.as_str());
        }
        if let Some(l) = &pp_noot {
            pp_uit.push(l.as_str());
        }
        // De 64-voets harmonische: 8' = 8, 4' = 16, 2' = 32, 2⅔' = 24 — per
        // rang constant, en zelden boven een paar honderd.
        let pp_voet = pp_rank
            .as_deref()
            .and_then(|r| kies_rangconstante(pp, r, 1, 512, &pp_uit, &["f"]));
        // ControllingPalletSwitchID (0.8.6): een pijp die bij een eigen
        // switch hangt (bijgeluid, speelgoed, schakelnetwerk-sets) draagt
        // die SwitchID in het schema vlak na RankID. Weinig pijpen hebben
        // hem — gewone orgelpijpen worden via StopRank aangestuurd — dus
        // de helper die zonder minimumdekking werkt.
        // Een letter met bij alle pijpen dezelfde waarde is geen pallet: elke
        // pallet bedient zijn eigen pijp. In twee sets van formaat 5 en 4.2
        // stond de uitgaande windlade (overal 1) bij elke pijp en won die het
        // van de echte pallet-letter, omdat schakelaar 1 toevallig bestaat (de
        // setzerknop); het motorgeluid werd daardoor niet gevonden.
        // Evenmin de windvelden van de pijp (D4, fase 3; vaste letters, al
        // gecontroleerd): een windlade-nummer kan toevallig ook een schakelaar
        // zijn.
        let constant = constante_letters(pp, 20);
        let windwerk = windwerk_letters(
            &rauwe_objecten(xml, "WindCompartment"),
            &rauwe_objecten(xml, "WindCompartmentLinkage"),
            pp,
        );
        let pp_pallet = {
            let mut uit: Vec<&str> = pp_uit.clone();
            if let Some(l) = &pp_voet { uit.push(l.as_str()); }
            uit.extend(constant.iter().map(|l| l.as_str()));
            if let Some([_, _, pijpwind]) = &windwerk {
                uit.extend(pijpwind.iter().filter_map(|(l, _)| l.as_deref()));
            }
            kies_schaarse_verwijzing(pp, &switch_ids, &uit, &["c", "d"])
        };
        zet(
            "Pipe_SoundEngine01",
            vec![
                (Some("a".into()), "PipeID"),
                (pp_rank.clone(), "RankID"),
                (pp_noot.clone(), "NormalMIDINoteNumber"),
                (pp_voet.clone(), "Pitch_Tempered_RankBasePitch64ftHarmonicNum"),
                (pp_pallet.clone(), "ControllingPalletSwitchID"),
            ],
        );

        // ── StopRank: a = StopID; de rang, en het toetsbereik dat we tegen de
        //    zojuist herkende pijpen valideren ──
        let sr = lijst("StopRank");
        let sr_rank = kies_verwijzing(sr, &rank_ids, &["a"], &["d", "e"]);
        // De MIDI-noot heeft een standaardwaarde die niet 0 is (zie
        // `standaard_midi_noot`). Die moet hiervóór bekend zijn: de rangen
        // waarvan we het toetsbereik afleiden missen anders precies die ene
        // pijp, en dan valt de laatste toets van een bashelft eraf. Bij de
        // Chamade van de Laurenskerk was dat juist de centrale c.
        let standaard_noot = match (&pp_rank, &pp_noot) {
            (Some(rl), Some(nl)) => standaard_midi_noot(lijst("Pipe_SoundEngine01"), rl, nl),
            _ => None,
        };
        if let Some(v) = standaard_noot {
            info!("Hauptwerk: weggelaten MIDI-noot betekent {} (de standaardwaarde)", v);
            standaarden.insert(
                "Pipe_SoundEngine01".to_string(),
                vec![("NormalMIDINoteNumber", v.to_string())],
            );
        }

        let mut noten_per_rang: HashMap<u32, HashSet<u32>> = HashMap::new();
        if let (Some(rl), Some(nl)) = (&pp_rank, &pp_noot) {
            for p in lijst("Pipe_SoundEngine01") {
                let Some(r) = p.get(rl).and_then(|v| v.trim().parse::<u32>().ok()) else {
                    continue;
                };
                let noot = p
                    .get(nl)
                    .and_then(|v| v.trim().parse::<u32>().ok())
                    .or(standaard_noot);
                if let Some(n) = noot {
                    noten_per_rang.entry(r).or_default().insert(n);
                }
            }
        }
        // Eerst de ActionEffectCode: de StopRanks van in-/uitschakelgeluiden
        // hebben onzinwaarden in de toetsbereik-velden (eerste toets 0,
        // verschuiving 58 …) en zouden de herkenning daarvan anders laten
        // mislukken; dan klonk een transmissie ("Bourdon 8' uit Bourdon 16'")
        // een octaaf te laag.
        let sr_effect = {
            let mut uit: Vec<&str> = vec!["a"];
            uit.extend(sr_rank.as_deref());
            kies_effectcode(sr, &uit)
        };
        // Het ActionTypeCode: bij alle klik-StopRanks dezelfde waarde (21), bij
        // de pijpen 1. Een aanhoudend effect (motorgeluid: type 21, effect 1)
        // heeft ook onzin in de toetsbereik-velden en telt daarvoor niet mee.
        let sr_actietype = sr_effect.as_deref().and_then(|el| kies_actietype(sr, el));
        let sr_gewoon: Vec<FieldMap> = sr.iter()
            .filter(|o| sr_effect.as_ref().and_then(|l| o.get(l.as_str())).is_none_or(|v| v.trim() == "1"))
            .filter(|o| sr_actietype.as_ref().is_none_or(|(l, x)| o.get(l.as_str()).is_none_or(|v| v.trim() != x)))
            .cloned()
            .collect();
        let (sr_eerste, sr_aantal, sr_inc) = match &sr_rank {
            Some(rl) => kies_toetsbereik(&sr_gewoon, rl, &noten_per_rang),
            None => (None, None, None),
        };
        info!(
            "Hauptwerk: StopRank-toetsbereik: eerste toets {:?}, aantal {:?}, verschuiving {:?} ({} van {} StopRanks zonder effectgeluid)",
            sr_eerste, sr_aantal, sr_inc, sr_gewoon.len(), sr.len()
        );
        let mut sr_uit: Vec<&str> = vec!["a"];
        for l in [&sr_rank, &sr_eerste, &sr_aantal, &sr_inc].into_iter().flatten() {
            sr_uit.push(l.as_str());
        }
        // De tremmed rang waar de tremulant het register naartoe zet. Staat
        // maar bij een handvol registers, dus die wordt apart herkend.
        let sr_alt = match &sr_rank {
            Some(rl) => kies_alternatieve_rang(sr, rl, &rank_ids),
            None => None,
        };
        if let Some(l) = &sr_alt {
            info!("Hauptwerk: letter '{}' van StopRank is de tremulant-rang", l);
        }
        let sr_naam = kies_tekst(sr, &sr_uit, &["b"]);
        if let Some(l) = &sr_effect {
            info!("Hauptwerk: letter '{}' van StopRank is de ActionEffectCode", l);
        }
        zet(
            "StopRank",
            vec![
                (Some("a".into()), "StopID"),
                (sr_naam, "Name"),
                (sr_rank.clone(), "RankID"),
                (sr_eerste.clone(), "MIDINoteNumOfFirstMappedDivisionInputNode"),
                (sr_aantal.clone(), "NumberOfMappedDivisionInputNodes"),
                (sr_inc.clone(), "MIDINoteNumIncrementFromDivisionToRank"),
                (sr_alt.clone(), "AlternateRankID"),
                (sr_effect, "ActionEffectCode"),
            ],
        );

        // ── Laag: a = ID, de pijp, en het laagnummer (1 = hoofdlaag) ──
        let ly = lijst("Pipe_SoundEngine01_Layer");
        let ly_pipe = kies_verwijzing(ly, &pipe_ids, &["a"], &["b"]);
        let mut ly_uit: Vec<&str> = vec!["a"];
        if let Some(l) = &ly_pipe {
            ly_uit.push(l.as_str());
        }
        zet(
            "Pipe_SoundEngine01_Layer",
            vec![
                (Some("a".into()), "LayerID"),
                (ly_pipe.clone(), "PipeID"),
                (kies_getal(ly, 1, 8, &ly_uit, &["c"]), "PipeLayerNumber"),
            ],
        );

        // ── Sample: a = ID, de bestandsnaam en het installatiepakket ──
        let sm = lijst("Sample");
        let sm_bestand = kies_bestandsnaam(sm);
        let mut sm_uit: Vec<&str> = vec!["a"];
        if let Some(l) = &sm_bestand {
            sm_uit.push(l.as_str());
        }
        let sm_pakket = kies_getal(sm, 1, 999_999, &sm_uit, &["b"]);
        if let Some(l) = &sm_pakket {
            sm_uit.push(l.as_str());
        }
        // Exacte samplepitch (0.9.43): zonder deze twee velden kon een set waarvan
        // de WAV's geen smpl-toonhoogte dragen niet worden bijgestemd.
        let (sm_methode, sm_hz) = kies_samplepitch(sm, &sm_uit);
        zet(
            "Sample",
            vec![
                (Some("a".into()), "SampleID"),
                (sm_bestand.clone(), "SampleFilename"),
                (sm_pakket.clone(), "InstallationPackageID"),
                (sm_methode, "Pitch_SpecificationMethodCode"),
                (sm_hz, "Pitch_ExactSamplePitch"),
            ],
        );

        // ── Attack- en release-samples: laag → sample ──
        // `a` is hier een eigen volgnummer dat toevallig ook een geldige
        // sample-ID kan zijn; daarom sluiten we die uit.
        for (typ, extra) in [
            ("Pipe_SoundEngine01_AttackSample", false),
            ("Pipe_SoundEngine01_ReleaseSample", true),
        ] {
            let ls = lijst(typ);
            let l_layer = kies_verwijzing(ls, &layer_ids, &["a"], &["b"]);
            let mut uit: Vec<&str> = vec!["a"];
            if let Some(l) = &l_layer {
                uit.push(l.as_str());
            }
            let l_sample = kies_verwijzing(ls, &sample_ids, &uit, &["c"]);
            let mut paren = vec![(l_layer.clone(), "LayerID"), (l_sample.clone(), "SampleID")];
            if extra {
                if let Some(l) = &l_sample {
                    uit.push(l.as_str());
                }
                // Tot welke toetsduur deze release hoort. Zonder dit veld
                // pakt de sampler bij elke toetsduur dezelfde release en
                // vervalt het verschil tussen een korte tik en een lange
                // noot.
                let duur = l_layer
                    .as_deref()
                    .and_then(|laag| kies_releasegrens(ls, laag, &uit));
                if duur.is_none() {
                    info!(
                        "Hauptwerk: geen releasegrens herkend op {} — alle releases gelden voor elke toetsduur",
                        typ
                    );
                }
                paren.push((duur, "ReleaseSelCriteria_LatestKeyReleaseTimeMs"));
            }
            zet(typ, paren);
        }

        // ── Zwelkast: a = ID, naam; de pijpenlijst verwijst beide kanten op ──
        let en = lijst("Enclosure");
        zet(
            "Enclosure",
            vec![
                (Some("a".into()), "EnclosureID"),
                (kies_tekst(en, &["a"], &["b"]), "Name"),
            ],
        );
        let ep = lijst("EnclosurePipe");
        // In versie 4 staat de pijp voorop, in versie 5 de kast: welke van de
        // twee het is, blijkt uit de ID's zelf.
        let ep_enc = kies_verwijzing(ep, &enc_ids, &[], &["b", "a"]);
        let mut ep_uit: Vec<&str> = Vec::new();
        if let Some(l) = &ep_enc {
            ep_uit.push(l.as_str());
        }
        zet(
            "EnclosurePipe",
            vec![
                (ep_enc.clone(), "EnclosureID"),
                (kies_verwijzing(ep, &pipe_ids, &ep_uit, &["a", "b"]), "PipeID"),
            ],
        );

        // ── Koppels: klavier → divisie, met de schakelaar die hem aanzet ──
        let ka = lijst("KeyAction");
        // Een veld met overal dezelfde waarde kan niet naar verschillende
        // divisies wijzen (bij een set met weinig koppels won anders een
        // constante "1" het van de echte doeldivisie, en werd elke koppel
        // "Pedaal → Pedaal").
        let ka_constant: Vec<String> = letters(ka).into_iter().filter(|l| {
            let mut waarden = ka.iter().filter_map(|o| o.get(l.as_str()).map(|v| v.trim()));
            match waarden.next() { Some(eerste) => waarden.all(|v| v == eerste), None => true }
        }).collect();
        let ka_div = {
            let mut uit: Vec<&str> = vec!["a"];
            if div_ids.len() > 1 { uit.extend(ka_constant.iter().map(|s| s.as_str())); }
            kies_verwijzing(ka, &div_ids, &uit, &["c", "d"])
                .or_else(|| kies_schaarse_verwijzing(ka, &div_ids, &uit, &["d", "c"]))
        };
        let mut ka_uit: Vec<&str> = vec!["a"];
        if let Some(l) = &ka_div {
            ka_uit.push(l.as_str());
        }
        let ka_naam = kies_tekst(ka, &ka_uit, &["d", "e"]);
        // De schakelaar staat alleen bij de echte koppels, niet bij de vaste
        // klavier→divisie-verbindingen; bij een set met weinig koppels is dat
        // een minderheid van de objecten, dus ook schaars zoeken.
        let ka_schakelaar = kies_verwijzing(ka, &switch_ids, &ka_uit, &["e", "f"])
            .or_else(|| {
                let mut uit = ka_uit.clone();
                uit.extend(ka_naam.as_deref());
                kies_schaarse_verwijzing(ka, &switch_ids, &uit, &["e", "f"])
            });
        // Octaafverschuiving van een koppel (16'/4'): de letter waarvan elke
        // waarde een veelvoud van 12 is, niet 0 en hoogstens drie octaven.
        // Zonder dit klonken alle octaafkoppels van een compacte set op 8'.
        let ka_transpositie = {
            let mut uit = ka_uit.clone();
            uit.extend(ka_naam.as_deref());
            uit.extend(ka_schakelaar.as_deref());
            kies_octaafsprong(ka, &uit)
        };
        zet(
            "KeyAction",
            vec![
                (
                    kies_verwijzing(ka, &kbd_ids, &[], &["a"]).or(Some("a".into())),
                    "SourceKeyboardID",
                ),
                (ka_div.clone(), "DestDivisionID"),
                (ka_naam, "Name"),
                (ka_schakelaar, "ConditionSwitchID"),
                (ka_transpositie, "MIDINoteNumberIncrement"),
            ],
        );

        // ── Windwerk (D4, fase 3): laden, verbindingen en de windvelden van de pijp ──
        if let Some([laden, verbindingen, pijpwind]) = windwerk {
            zet("WindCompartment", laden);
            zet("WindCompartmentLinkage", verbindingen);
            if !pijpwind.is_empty() {
                let mut paren: Vec<(Option<String>, &'static str)> = vec![
                    (Some("a".into()), "PipeID"),
                    (pp_rank.clone(), "RankID"),
                    (pp_noot.clone(), "NormalMIDINoteNumber"),
                    (pp_voet.clone(), "Pitch_Tempered_RankBasePitch64ftHarmonicNum"),
                    (pp_pallet.clone(), "ControllingPalletSwitchID"),
                ];
                let bezet: Vec<String> = paren.iter().filter_map(|(l, _)| l.clone()).collect();
                // Vangnet: een letter die hierboven toch al een betekenis kreeg, houdt die; alleen dat windveld vervalt.
                paren.extend(pijpwind.into_iter().filter(|(l, _)| l.as_ref().is_some_and(|l| !bezet.contains(l))));
                zet("Pipe_SoundEngine01", paren);
            }
        }

        let odf = GecomprimeerdeOdf { tabel, noten_per_rang, standaarden };
        odf.log_samenvatting(&rauw);
        Some(odf)
    }

    fn log_samenvatting(&self, rauw: &HashMap<&str, Vec<FieldMap>>) {
        let r = self.bouw_rapport(rauw);
        if r.kritiek_ontbrekend.is_empty() && r.minder_belangrijk_ontbrekend.is_empty() {
            info!("Hauptwerk: gecomprimeerde orgeldefinitie, alle sleutelvelden herkend");
        } else {
            if !r.kritiek_ontbrekend.is_empty() {
                warn!(
                    "Hauptwerk: gecomprimeerde orgeldefinitie, deze IDENTITEITSVELDEN zijn niet herkend: {}",
                    r.kritiek_ontbrekend.join(", ")
                );
            }
            if !r.minder_belangrijk_ontbrekend.is_empty() {
                info!(
                    "Hauptwerk: gecomprimeerde orgeldefinitie, deze overige velden zijn niet herkend: {}",
                    r.minder_belangrijk_ontbrekend.join(", ")
                );
            }
        }
    }

    /// Bouw een rapport over de afgeleide veldmapping, zodat
    /// `load_hauptwerk_met_verslag` het in het importverslag kan tonen.
    /// Niet elk niet-herkend veld is even erg: velden die stop-, pijp-, koppel-
    /// of sample-identiteit bepalen kunnen de import ongezien beschadigen; de
    /// rest is hooguit een gemiste detailinstelling.
    pub(crate) fn veldmapping_rapport(&self, xml: &str) -> CompactVeldrapport {
        let rauw: HashMap<&str, Vec<FieldMap>> = OBJECTTYPEN
            .iter()
            .map(|t| (*t, rauwe_objecten(xml, t)))
            .collect();
        self.bouw_rapport(&rauw)
    }

    /// Kernvelden: zonder deze kan de importer de rij niet zinvol verwerken.
    /// Onbekend hier = `Ernst::Fout` in het verslag.
    fn kritieke_velden() -> &'static [(&'static str, &'static [&'static str])] {
        &[
            ("Stop", &["StopID", "Name", "DivisionID"]),
            ("StopRank", &["StopID", "RankID"]),
            ("Rank", &["RankID"]),
            ("Pipe_SoundEngine01", &["PipeID", "RankID", "NormalMIDINoteNumber"]),
            ("Pipe_SoundEngine01_Layer", &["LayerID", "PipeID"]),
            ("Pipe_SoundEngine01_AttackSample", &["LayerID", "SampleID"]),
            ("Pipe_SoundEngine01_ReleaseSample", &["LayerID", "SampleID"]),
            ("Sample", &["SampleID", "SampleFilename"]),
            ("Division", &["DivisionID"]),
            ("Keyboard", &["Sys_ObjectID"]),
            ("Enclosure", &["EnclosureID"]),
            ("EnclosurePipe", &["EnclosureID", "PipeID"]),
        ]
    }

    /// Minder cruciale velden: niet-herkend betekent dat een bijstelling of
    /// bijzonder gedrag gemist wordt, maar het orgel speelt wel.
    fn minder_belangrijke_velden() -> &'static [(&'static str, &'static [&'static str])] {
        &[
            ("Pipe_SoundEngine01", &["Pitch_Tempered_BaseTuningSchemeCode", "Pitch_Tempered_BaseTuningDeviation", "Pitch_OriginalOrgan_PitchHz"]),
            ("Sample", &["Pitch_SpecificationMethodCode", "Pitch_ExactSamplePitch"]),
            ("StopRank", &["ActionTypeCode", "ActionEffectCode", "AlternateRankID"]),
        ]
    }

    fn bouw_rapport(&self, rauw: &HashMap<&str, Vec<FieldMap>>) -> CompactVeldrapport {
        let mut kritiek = Vec::new();
        for (typ, velden) in Self::kritieke_velden() {
            if rauw.get(*typ).map(|v| v.is_empty()).unwrap_or(true) {
                continue;
            }
            let gevonden = self.tabel.get(*typ);
            for v in *velden {
                let ok = gevonden.map(|m| m.values().any(|n| n == v)).unwrap_or(false);
                if !ok {
                    kritiek.push(format!("{typ}.{v}"));
                }
            }
        }
        let mut overig = Vec::new();
        for (typ, velden) in Self::minder_belangrijke_velden() {
            if rauw.get(*typ).map(|v| v.is_empty()).unwrap_or(true) {
                continue;
            }
            let gevonden = self.tabel.get(*typ);
            for v in *velden {
                let ok = gevonden.map(|m| m.values().any(|n| n == v)).unwrap_or(false);
                if !ok {
                    overig.push(format!("{typ}.{v}"));
                }
            }
        }
        let mut letters_zonder_naam = Vec::new();
        for typ in OBJECTTYPEN {
            let objs = match rauw.get(*typ) {
                Some(v) if !v.is_empty() => v,
                _ => continue,
            };
            let gevonden = self.tabel.get(*typ);
            let mut per_letter: std::collections::BTreeMap<String, usize> = Default::default();
            for o in objs {
                for k in o.keys() {
                    if gevonden.map(|m| m.contains_key(k)).unwrap_or(false) { continue; }
                    *per_letter.entry(k.clone()).or_insert(0) += 1;
                }
            }
            for (letter, aantal) in per_letter {
                // Alleen letters die bij >= 10 % van de objecten voorkomen: zelden
                // gebruikte velden zijn meestal onbelangrijk en sommige komen
                // slechts één keer voor (uitzonderingen).
                if aantal * 10 >= objs.len() {
                    letters_zonder_naam.push((typ.to_string(), letter, aantal, objs.len()));
                }
            }
        }
        CompactVeldrapport { kritiek_ontbrekend: kritiek, minder_belangrijk_ontbrekend: overig, letters_zonder_naam }
    }

    /// Het schakelnetwerk, alleen voor de mechaniekgeluiden die via een eigen
    /// pallet-schakelaar spelen (`verzamel_hw_pallet_mechaniek`). Bewust buiten
    /// de algemene vertaaltabel: andere onderdelen van de importer lezen deze
    /// tabellen ook en mogen bij een gecomprimeerde set niet van gedrag
    /// veranderen.
    ///
    /// - `SwitchLinkage`: a = bron, b = doel, c = voorwaarde (in alle 17
    ///   gecomprimeerde sets zo geteld); a en b moeten schakelaars zijn.
    /// - `DivisionInput`: a = divisie, b = schakelaar, c = MIDI-noot.
    /// - `Stop`: de gewone vertaling plus `ControllingSwitchID`, de letter die
    ///   naar de schakelaars verwijst.
    ///
    /// Klopt de controle niet, dan een lege lijst.
    pub(crate) fn netwerk_objecten(&self, xml: &str, object_type: &str) -> Vec<FieldMap> {
        let switch_ids = id_verzameling(&rauwe_objecten(xml, "Switch"));
        let raak = |objs: &[FieldMap], l: &str, doel: &HashSet<u32>| {
            objs.iter().all(|o| o.get(l).is_none_or(|v| v.trim().parse::<u32>().is_ok_and(|n| doel.contains(&n))))
        };
        let hernoem = |objs: Vec<FieldMap>, paren: &[(&str, &str)]| -> Vec<FieldMap> {
            objs.into_iter()
                .map(|o| {
                    o.into_iter()
                        .filter_map(|(k, v)| paren.iter().find(|(l, _)| *l == k).map(|(_, n)| (n.to_string(), v)))
                        .collect()
                })
                .collect()
        };
        match object_type {
            "SwitchLinkage" => {
                let rauw = rauwe_objecten(xml, object_type);
                let volledig = rauw.iter().all(|o| o.contains_key("a") && o.contains_key("b"));
                if !volledig || !raak(&rauw, "a", &switch_ids) || !raak(&rauw, "b", &switch_ids) || !raak(&rauw, "c", &switch_ids) {
                    return Vec::new();
                }
                hernoem(rauw, &[("a", "SourceSwitchID"), ("b", "DestSwitchID"), ("c", "ConditionSwitchID")])
            }
            "DivisionInput" => {
                let rauw = rauwe_objecten(xml, object_type);
                let div_ids = id_verzameling(&rauwe_objecten(xml, "Division"));
                let noot_ok = rauw.iter().all(|o| o.get("c").is_none_or(|v| v.trim().parse::<u32>().is_ok_and(|n| n < 128)));
                let volledig = rauw.iter().all(|o| o.contains_key("a") && o.contains_key("b"));
                if !volledig || !noot_ok || !raak(&rauw, "a", &div_ids) || !raak(&rauw, "b", &switch_ids) {
                    return Vec::new();
                }
                hernoem(rauw, &[("a", "DivisionID"), ("b", "SwitchID"), ("c", "NormalMIDINoteNumber")])
            }
            "Stop" => {
                let rauw = rauwe_objecten(xml, "Stop");
                let bekend: Vec<String> = self.tabel.get("Stop").map(|m| m.keys().cloned().collect()).unwrap_or_default();
                let uit: Vec<&str> = bekend.iter().map(|s| s.as_str()).collect();
                let Some(sw) = kies_verwijzing(&rauw, &switch_ids, &uit, &["d"]) else { return Vec::new() };
                let mut stops = self.objecten(xml, "Stop");
                for (o, r) in stops.iter_mut().zip(&rauw) {
                    if let Some(v) = r.get(&sw) {
                        o.insert("ControllingSwitchID".to_string(), v.clone());
                    }
                }
                stops
            }
            _ => Vec::new(),
        }
    }

    /// De tremulant-golfvormen (C5, stap 2), alleen voor `voeg_tremulant_golfvormen_toe` en de diepten per pijp.
    /// Bewust buiten de algemene tabel: de koppeling van de tremulantruis leest `Tremulant` ook en mag bij een
    /// gecomprimeerde set niet van gedrag veranderen. Geteld in alle gecomprimeerde sets met golfvormen (zie
    /// `C5-golfvormen-onderzoek.md`):
    ///
    /// - `Tremulant`: a = ID, b = naam, d = frequentie aan, e = frequentie bij uitgaan. Ontbreekt d (de
    ///   standaardwaarde, die we niet kennen), dan geldt e.
    /// - `TremulantWaveform`: a = ID, c = tremulant, d = golfvorm toonhoogte en grondtoon, e = derde harmonische.
    /// - `TremulantWaveformPipe`: a = pijp, b = golfvorm, c = sterkte (dB), d = toonhoogte (procent), e = filter (dB).
    ///
    /// Elke verwijzing moet raak zijn (tremulant, sample, pijp, golfvorm) en de getallen getallen; anders een lege lijst.
    pub(crate) fn golfvorm_objecten(&self, xml: &str, object_type: &str) -> Vec<FieldMap> {
        let trem = rauwe_objecten(xml, "Tremulant");
        let golf = rauwe_objecten(xml, "TremulantWaveform");
        let trem_ids = id_verzameling(&trem);
        let golf_ids = id_verzameling(&golf);
        let raak = |objs: &[FieldMap], l: &str, doel: &HashSet<u32>| {
            objs.iter().all(|o| o.get(l).is_some_and(|v| v.trim().parse::<u32>().is_ok_and(|n| doel.contains(&n))))
        };
        let getal = |objs: &[FieldMap], l: &str| {
            objs.iter().all(|o| o.get(l).is_none_or(|v| v.trim().parse::<f64>().is_ok_and(f64::is_finite)))
        };
        let hernoem = |objs: Vec<FieldMap>, paren: &[(&str, &str)]| -> Vec<FieldMap> {
            objs.into_iter()
                .map(|o| {
                    o.into_iter()
                        .filter_map(|(k, v)| paren.iter().find(|(l, _)| *l == k).map(|(_, n)| (n.to_string(), v)))
                        .collect()
                })
                .collect()
        };
        match object_type {
            "Tremulant" => {
                if trem.is_empty() || !getal(&trem, "d") || !getal(&trem, "e") {
                    return Vec::new();
                }
                let mut uit = hernoem(trem, &[("a", "TremulantID"), ("b", "Name"), ("d", "FrequencyWhenEngagedHz"), ("e", "FrequencyWhenDisengagedHz")]);
                for o in uit.iter_mut() {
                    if !o.contains_key("FrequencyWhenEngagedHz") {
                        if let Some(v) = o.get("FrequencyWhenDisengagedHz").cloned() {
                            o.insert("FrequencyWhenEngagedHz".to_string(), v);
                        }
                    }
                }
                uit
            }
            "TremulantWaveform" => {
                let sample_ids = id_verzameling(&rauwe_objecten(xml, "Sample"));
                let derde_ok = golf.iter().all(|o| o.get("e").is_none_or(|v| v.trim().parse::<u32>().is_ok_and(|n| sample_ids.contains(&n))));
                if golf.is_empty() || !raak(&golf, "c", &trem_ids) || !raak(&golf, "d", &sample_ids) || !derde_ok {
                    return Vec::new();
                }
                hernoem(golf, &[
                    ("a", "TremulantWaveformID"),
                    ("c", "TremulantID"),
                    ("d", "PitchAndFundamentalWaveformSampleID"),
                    ("e", "ThirdHarmonicWaveformSampleID"),
                ])
            }
            "TremulantWaveformPipe" => {
                let pijpen = rauwe_objecten(xml, "TremulantWaveformPipe");
                let pijp_ids = id_verzameling(&rauwe_objecten(xml, "Pipe_SoundEngine01"));
                if pijpen.is_empty() || !raak(&pijpen, "a", &pijp_ids) || !raak(&pijpen, "b", &golf_ids)
                    || !getal(&pijpen, "c") || !getal(&pijpen, "d") || !getal(&pijpen, "e")
                {
                    return Vec::new();
                }
                hernoem(pijpen, &[
                    ("a", "PipeID"),
                    ("b", "TremulantWaveformID"),
                    ("c", "AmplitudeModDepthAdjustDecibels"),
                    ("d", "PitchModDepthAdjustPercent"),
                    ("e", "HarmonicShapingFilterModDepthAdjustDecibelsAtThirdHarmonic"),
                ])
            }
            _ => Vec::new(),
        }
    }

    /// De besturing van de windkleppen: `ContinuousControlLinkage`, `ContinuousControlDoubleLinkage`,
    /// `ContinuousControlStageSwitch` en `SwitchLinkage`. Bewust buiten de algemene tabel, zoals het schakelnetwerk.
    ///
    /// De letters volgen de schemavolgorde; geteld in alle gecomprimeerde sets met windkleppen, en per bestand
    /// gecontroleerd: elke verwijzing moet naar een bestaande regelaar of schakelaar wijzen en elke waarde de juiste
    /// vorm hebben, anders None. Een weggelaten veld krijgt zijn standaardwaarde. Die volgt uit wat er wél staat:
    /// staat er van een ja/nee-veld alleen N, dan is de standaard J (een vultrap van een balg zet dan precies één
    /// actie aan). Letters waarvan de betekenis niet vaststaat blijven onvertaald (`?c`); komt zo'n rij in de
    /// klepketen, dan weigert de windwerklezer hem.
    pub(crate) fn besturing_objecten(&self, xml: &str, object_type: &str) -> Option<Vec<FieldMap>> {
        let regelaars = id_verzameling(&rauwe_objecten(xml, "ContinuousControl"));
        let schakelaars = id_verzameling(&rauwe_objecten(xml, "Switch"));
        let cc = |v: &str| v.trim().parse::<u32>().is_ok_and(|n| regelaars.contains(&n));
        let sw = |v: &str| v.trim().parse::<u32>().is_ok_and(|n| schakelaars.contains(&n));
        let getal = |v: &str| v.trim().parse::<f64>().is_ok_and(f64::is_finite);
        let code = |v: &str| v.trim().parse::<u8>().is_ok_and(|n| n <= 9);
        let tekst = |_: &str| true;
        type Regel<'a> = (&'static str, &'static str, &'a dyn Fn(&str) -> bool);
        let (velden, standaard, onzeker): (Vec<Regel>, Vec<(&str, &str)>, &[&str]) = match object_type {
            "ContinuousControlLinkage" => (vec![
                ("a", "SourceControlID", &cc), ("b", "DestControlID", &cc), ("c", "Name", &tekst),
                ("d", "LinkTypeCode", &|v| matches!(v.trim(), "1" | "2" | "3")),
                ("e", "WillisTypeIncSpeedInMillisecondsPerStepWithOneStepDiff", &getal),
                ("f", "InertiaModelTypePositiveAcceleratingCoeff", &getal), ("g", "InertiaModelTypePositiveDampingCoeff", &getal),
                ("h", "ConditionSwitchID", &sw), ("i", "ConditionSwitchLinkIfEngaged", &|v| v.trim() == "Y"),
                ("j", "InvertSourceControlValue", &|v| v.trim() == "Y"),
                ("k", "SourceControlValueIncrement", &getal), ("l", "SourceControlValueCoefficient", &getal),
                ("m", "SourceControlValueIndex", &getal),
            ], vec![("LinkTypeCode", "1")], &[]),
            "ContinuousControlDoubleLinkage" => (vec![
                ("a", "Name", &tekst), ("b", "BinaryOperationCode", &code),
                ("c", "FirstSourceControl_ID", &cc), ("d", "FirstSourceControl_Increment", &getal),
                ("e", "FirstSourceControl_Coefficient", &getal),
                ("f", "SecondSourceControl_ID", &cc), ("g", "SecondSourceControl_Increment", &getal),
                ("h", "SecondSourceControl_Coefficient", &getal),
                ("i", "DestControl_ID", &cc), ("j", "DestControl_Increment", &getal), ("k", "DestControl_Coefficient", &getal),
            ], vec![], &[]),
            "ContinuousControlStageSwitch" => (vec![
                ("a", "Name", &tekst), ("b", "ContinuousControlID", &cc),
                ("c", "ContinuousControlValue", &|v| v.trim().parse::<f64>().is_ok_and(|n| (0.0..=127.0).contains(&n))),
                ("d", "ControlledSwitchID", &sw),
                ("e", "EngageWhenValueIncreasing", &|v| v.trim() == "N"), ("f", "EngageWhenValueDecreasing", &|v| v.trim() == "N"),
                ("g", "DisengageWhenValueIncreasing", &|v| v.trim() == "N"), ("h", "DisengageWhenValueDecreasing", &|v| v.trim() == "N"),
            ], vec![("ContinuousControlValue", "0"), ("EngageWhenValueIncreasing", "Y"), ("EngageWhenValueDecreasing", "Y"),
                ("DisengageWhenValueIncreasing", "Y"), ("DisengageWhenValueDecreasing", "Y")], &[]),
            // De voorwaarde (c) en de drie ja/nee-velden (d, e, h) zijn per set niet eenduidig vast te stellen.
            "SwitchLinkage" => (vec![
                ("a", "SourceSwitchID", &sw), ("b", "DestSwitchID", &sw),
                ("f", "EngageLinkActionCode", &code), ("g", "DisengageLinkActionCode", &code),
            ], vec![("EngageLinkActionCode", "1"), ("DisengageLinkActionCode", "2")], &["c", "d", "e", "h"]),
            _ => return None,
        };
        let mut uit = Vec::new();
        for rauw in rauwe_objecten(xml, object_type) {
            let mut rij = FieldMap::new();
            for (letter, waarde) in rauw {
                match velden.iter().find(|(l, _, _)| *l == letter) {
                    Some((_, naam, klopt)) => {
                        if !klopt(&waarde) {
                            warn!("Hauptwerk: windbesturing {object_type}.{letter} = '{waarde}' past niet; klepbediening onleesbaar");
                            return None;
                        }
                        rij.insert(naam.to_string(), waarde);
                    }
                    None if onzeker.contains(&letter.as_str()) => { rij.insert(format!("?{letter}"), waarde); }
                    None => {
                        warn!("Hauptwerk: windbesturing {object_type} heeft onbekende letter '{letter}'; klepbediening onleesbaar");
                        return None;
                    }
                }
            }
            for (naam, waarde) in &standaard {
                rij.entry(naam.to_string()).or_insert_with(|| waarde.to_string());
            }
            if object_type == "ContinuousControlLinkage" {
                // Willis- en inertiewaarden horen bij hun eigen soort koppeling; de voorwaarde-polariteit bij een voorwaarde.
                let soort = rij.get("LinkTypeCode").map(|v| v.trim().to_string()).unwrap_or_default();
                let mis = rij.contains_key("WillisTypeIncSpeedInMillisecondsPerStepWithOneStepDiff") && soort != "2"
                    || (rij.contains_key("InertiaModelTypePositiveAcceleratingCoeff") || rij.contains_key("InertiaModelTypePositiveDampingCoeff")) && soort != "3"
                    || rij.contains_key("ConditionSwitchLinkIfEngaged") && !rij.contains_key("ConditionSwitchID");
                if mis {
                    warn!("Hauptwerk: windbesturing {object_type} met velden die niet bij de koppelsoort horen; klepbediening onleesbaar");
                    return None;
                }
                if rij.contains_key("ConditionSwitchID") {
                    rij.entry("ConditionSwitchLinkIfEngaged".to_string()).or_insert_with(|| "N".to_string());
                }
            }
            uit.push(rij);
        }
        Some(uit)
    }

    /// De schakelaars voor het windwerk, met de beginstand uit letter `e` (weggelaten = uit). De algemene tabel kiest
    /// die letter op telling en nam in sets waar een buurveld nog zeldzamer is het verkeerde; de ventilator stond dan
    /// uit. In elke set met windkleppen heeft de ventilator `e` = Y.
    pub(crate) fn schakelaar_objecten(&self, xml: &str) -> Vec<FieldMap> {
        let rauw = rauwe_objecten(xml, "Switch");
        let mut schakelaars = self.objecten(xml, "Switch");
        if rauw.iter().all(|o| o.get("e").is_none_or(|v| matches!(v.trim(), "Y" | "N"))) {
            for (schakelaar, o) in schakelaars.iter_mut().zip(&rauw) {
                schakelaar.insert("DefaultToEngaged".to_string(), o.get("e").cloned().unwrap_or_else(|| "N".to_string()));
            }
        }
        schakelaars
    }

    /// De windladen met balgvorm en hun twee meetuitgangen: `e1` de stand van de balg en `f` de druk, allebei een
    /// regelaar. Uitgangen alleen als elke waarde in het bestand naar een bestaande regelaar wijst.
    pub(crate) fn windlade_objecten(&self, xml: &str) -> Vec<FieldMap> {
        let rauw = rauwe_objecten(xml, "WindCompartment");
        let regelaars = id_verzameling(&rauwe_objecten(xml, "ContinuousControl"));
        let mut laden = self.objecten(xml, "WindCompartment");
        for (letter, naam) in [("e1", "Bellows_ExtensionOutputContinuousControlID"), ("f", "PressureOutputContinuousControlID")] {
            if !rauw.iter().all(|o| o.get(letter).is_none_or(|v| v.trim().parse::<u32>().is_ok_and(|n| regelaars.contains(&n)))) {
                continue;
            }
            for (lade, o) in laden.iter_mut().zip(&rauw) {
                if let Some(v) = o.get(letter) {
                    lade.insert(naam.to_string(), v.clone());
                }
            }
        }
        // Vorm en gewicht van de balg; alleen als alle vier de velden overal de juiste vorm hebben.
        let code = |v: &str| matches!(v.trim(), "1" | "2");
        let getal = |v: &str| v.trim().parse::<f64>().is_ok_and(|n| n.is_finite() && n > 0.0);
        let klopt = rauw.iter().all(|o| ["k", "l"].iter().all(|l| o.get(*l).is_none_or(|v| code(v)))
            && ["p", "q"].iter().all(|l| o.get(*l).is_none_or(|v| getal(v))));
        if klopt {
            for (lade, o) in laden.iter_mut().zip(&rauw) {
                for (letter, naam) in [("k", "Bellows_MovementDirectionCode"), ("l", "Bellows_ShapeCode"),
                    ("p", "Bellows_MassOfMovingBoardGivingRiseToInertiaKg"), ("q", "Bellows_DistOfCenOfMassOfMvgBrdFromAxisIfDiagTypMetres")] {
                    if let Some(v) = o.get(letter) { lade.insert(naam.to_string(), v.clone()); }
                }
            }
        }
        laden
    }

    /// Leest één objectlijst en vertaalt de letters naar de lange veldnamen.
    /// Letters zonder betekenis blijven staan (ze doen geen kwaad en helpen
    /// bij het uitzoeken van een nieuwe formaatversie).
    pub(crate) fn objecten(&self, xml: &str, object_type: &str) -> Vec<FieldMap> {
        let vertaal = self.tabel.get(object_type);
        let vul_aan = self.standaarden.get(object_type);
        rauwe_objecten(xml, object_type)
            .into_iter()
            .map(|o| {
                let mut uit: FieldMap = match vertaal {
                    None => o,
                    Some(t) => o
                        .into_iter()
                        .map(|(k, v)| match t.get(&k) {
                            Some(naam) => (naam.to_string(), v),
                            None => (k, v),
                        })
                        .collect(),
                };
                if let Some(paren) = vul_aan {
                    for (naam, waarde) in paren {
                        uit.entry(naam.to_string()).or_insert_with(|| waarde.clone());
                    }
                }
                // Een StopRank zonder expliciet aantal toetsen loopt tot het
                // einde van zijn rang. Dat aantal staat alleen bij de
                // uitzonderingen in het bestand (St. Anne's noteert het bij 8
                // van de 30); zonder deze aanvulling krijgt de rest nul
                // toetsen en blijft het hele orgel leeg.
                if object_type == "StopRank"
                    && !uit.contains_key("NumberOfMappedDivisionInputNodes")
                {
                    if let Some(noten) = uit
                        .get("RankID")
                        .and_then(|v| v.trim().parse::<u32>().ok())
                        .and_then(|r| self.noten_per_rang.get(&r))
                    {
                        let eerste = uit
                            .get("MIDINoteNumOfFirstMappedDivisionInputNode")
                            .and_then(|v| v.trim().parse::<i64>().ok())
                            .unwrap_or(EERSTE_TOETS_STANDAARD);
                        let inc = uit
                            .get("MIDINoteNumIncrementFromDivisionToRank")
                            .and_then(|v| v.trim().parse::<i64>().ok())
                            .unwrap_or(0);
                        let n = hele_rang(noten, eerste, inc);
                        if n > 0 {
                            uit.insert(
                                "NumberOfMappedDivisionInputNodes".to_string(),
                                n.to_string(),
                            );
                        }
                    }
                }
                uit
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bouwt een gecomprimeerde ODF zoals versie 5 die schrijft: objecten als
    /// `<o>` met letter-aliassen, de naam achteraan, en de zwelkast vóór de
    /// pijp (andersom dan versie 4).
    ///
    /// `noten` zijn de MIDI-noten van de rang; `aantal_veld` zet desgewenst
    /// een expliciet aantal toetsen op de StopRank.
    fn compacte_odf(noten: &[u32], aantal_veld: Option<u32>) -> String {
        // Drie rangen: het afleiden van een weggelaten standaardwaarde vraagt
        // meer dan één voorbeeld, anders is een gat in één rang net zo goed
        // een pijp die er werkelijk niet is.
        const RANGEN: [u32; 3] = [904, 905, 906];
        let mut xml = String::new();
        xml.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
        xml.push_str(r#"<Hauptwerk FileFormat="Organ" FileFormatVersion="5.00300">"#);
        xml.push_str("<ObjectList ObjectType=\"_General\"><_General>");
        xml.push_str("<Identification_Name>Test</Identification_Name>");
        xml.push_str("<Control_FileIsCompacted_AlwaysSetThisToNIfEditingManually>Y</Control_FileIsCompacted_AlwaysSetThisToNIfEditingManually>");
        xml.push_str("</_General></ObjectList>");
        xml.push_str(r#"<ObjectList ObjectType="Division"><o><a>5</a><b>Borstwerk</b></o></ObjectList>"#);

        xml.push_str(r#"<ObjectList ObjectType="Rank">"#);
        for (i, r) in RANGEN.iter().enumerate() {
            xml.push_str(&format!(
                "<o><a>{}</a><b>Regaal {} (rear)</b><c>1. layer: Pipe tone</c></o>",
                r,
                i + 1
            ));
        }
        xml.push_str("</ObjectList>");

        xml.push_str(r#"<ObjectList ObjectType="Stop">"#);
        for (i, _) in RANGEN.iter().enumerate() {
            xml.push_str(&format!(
                "<o><a>{}</a><c>5</c><d>1900{}</d><b>Regaal {}</b></o>",
                90 + i,
                i,
                i + 1
            ));
        }
        xml.push_str("</ObjectList>");

        xml.push_str(r#"<ObjectList ObjectType="StopRank">"#);
        for (i, r) in RANGEN.iter().enumerate() {
            xml.push_str(&format!("<o><a>{}</a><d>{}</d><f>1</f><g>1</g>", 90 + i, r));
            if let Some(n) = aantal_veld {
                xml.push_str(&format!("<i>{}</i>", n));
            }
            xml.push_str(&format!("<b>Regaal {} (rear)</b></o>", i + 1));
        }
        xml.push_str("</ObjectList>");

        xml.push_str(r#"<ObjectList ObjectType="Pipe_SoundEngine01">"#);
        for r in RANGEN.iter() {
            for n in noten {
                // Noot 60 is de standaardwaarde en wordt daarom weggelaten —
                // precies zoals Hauptwerk het schrijft.
                let d = if *n == 60 { String::new() } else { format!("<d>{}</d>", n) };
                xml.push_str(&format!("<o><a>{}{}</a><b>{}</b>{}<f>8</f></o>", r, n, r, d));
            }
        }
        xml.push_str("</ObjectList>");

        xml.push_str(r#"<ObjectList ObjectType="Pipe_SoundEngine01_Layer">"#);
        for r in RANGEN.iter() {
            for n in noten {
                xml.push_str(&format!("<o><a>{}{}0</a><b>{}{}</b></o>", r, n, r, n));
            }
        }
        xml.push_str("</ObjectList>");

        xml.push_str(r#"<ObjectList ObjectType="Sample">"#);
        for r in RANGEN.iter() {
            for n in noten {
                xml.push_str(&format!(
                    "<o><a>7{}{}</a><b>899</b><d>2</d><c>BorstRe/Re_regal{}/{:03}.wav</c></o>",
                    r, n, r, n
                ));
            }
        }
        xml.push_str("</ObjectList>");

        xml.push_str(r#"<ObjectList ObjectType="Pipe_SoundEngine01_AttackSample">"#);
        let mut volgnummer = 1;
        for r in RANGEN.iter() {
            for n in noten {
                xml.push_str(&format!(
                    "<o><a>{}</a><b>{}{}0</b><c>7{}{}</c></o>",
                    volgnummer, r, n, r, n
                ));
                volgnummer += 1;
            }
        }
        xml.push_str("</ObjectList>");

        xml.push_str(r#"<ObjectList ObjectType="Enclosure"><o><a>998</a><c>998</c><b>Swell</b></o></ObjectList>"#);
        xml.push_str(&format!(
            r#"<ObjectList ObjectType="EnclosurePipe"><o><a>998</a><b>904{}</b></o></ObjectList>"#,
            noten[0]
        ));
        xml.push_str("</Hauptwerk>");
        xml
    }

    /// Een rang van 56 toetsen vanaf C groot, met de c' (60) weggelaten omdat
    /// dat de standaardwaarde is.
    fn volle_rang() -> Vec<u32> {
        (36..=91).collect()
    }

    fn veld(objs: &[FieldMap], i: usize, naam: &str) -> String {
        objs[i].get(naam).cloned().unwrap_or_default()
    }

    #[test]
    fn herkent_een_gecomprimeerd_bestand() {
        let xml = compacte_odf(&volle_rang(), Some(56));
        assert!(is_gecomprimeerd(&xml));
        assert!(!is_gecomprimeerd(
            r#"<Hauptwerk><Control_FileIsCompacted_AlwaysSetThisToNIfEditingManually>N</x>"#
        ));
        assert!(!is_gecomprimeerd(r#"<Hauptwerk FileFormat="Organ"></Hauptwerk>"#));
    }

    #[test]
    fn vertaalt_de_letters_naar_veldnamen() {
        let xml = compacte_odf(&volle_rang(), Some(56));
        let odf = GecomprimeerdeOdf::detecteer(&xml).expect("gecomprimeerd");

        let stops = odf.objecten(&xml, "Stop");
        assert_eq!(veld(&stops, 0, "StopID"), "90");
        assert_eq!(veld(&stops, 0, "Name"), "Regaal 1");
        assert_eq!(veld(&stops, 0, "DivisionID"), "5");

        // De rangnaam is het gevarieerde tekstveld, niet het vaste opschrift
        // "1. layer: Pipe tone" dat bij elke rang hetzelfde staat.
        let ranks = odf.objecten(&xml, "Rank");
        assert_eq!(veld(&ranks, 0, "Name"), "Regaal 1 (rear)");

        let sr = odf.objecten(&xml, "StopRank");
        assert_eq!(veld(&sr, 0, "RankID"), "904");
        assert_eq!(veld(&sr, 0, "NumberOfMappedDivisionInputNodes"), "56");
        // Geen octaafsprong: die staat er niet, dus hij is er ook niet.
        assert_eq!(veld(&sr, 0, "MIDINoteNumIncrementFromDivisionToRank"), "");

        let pijpen = odf.objecten(&xml, "Pipe_SoundEngine01");
        assert_eq!(veld(&pijpen, 0, "PipeID"), "90436");
        assert_eq!(veld(&pijpen, 0, "RankID"), "904");
        assert_eq!(veld(&pijpen, 0, "NormalMIDINoteNumber"), "36");
        assert_eq!(veld(&pijpen, 0, "Pitch_Tempered_RankBasePitch64ftHarmonicNum"), "8");

        let lagen = odf.objecten(&xml, "Pipe_SoundEngine01_Layer");
        assert_eq!(veld(&lagen, 0, "LayerID"), "904360");
        assert_eq!(veld(&lagen, 0, "PipeID"), "90436");

        let att = odf.objecten(&xml, "Pipe_SoundEngine01_AttackSample");
        assert_eq!(veld(&att, 0, "LayerID"), "904360");
        assert_eq!(veld(&att, 0, "SampleID"), "790436");

        let smp = odf.objecten(&xml, "Sample");
        assert_eq!(veld(&smp, 0, "SampleID"), "790436");
        assert_eq!(veld(&smp, 0, "SampleFilename"), "BorstRe/Re_regal904/036.wav");
        assert_eq!(veld(&smp, 0, "InstallationPackageID"), "899");
    }

    /// Het Keyboard-schema (0.9.29) pakt bij een gecomprimeerde set de naam,
    /// de afkorting en de geassocieerde divisie uit. Eerder kwamen die er niet
    /// door (geen schema), waardoor de manuaalvolgorde en de klavier-
    /// afkortingen op compacte sets niet werkten. Formaat als de Stralsund-demo.
    #[test]
    fn keyboard_schema_pakt_naam_en_divisie_uit() {
        let mut xml = String::new();
        xml.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
        xml.push_str(r#"<Hauptwerk FileFormat="Organ" FileFormatVersion="4.20014">"#);
        xml.push_str("<ObjectList ObjectType=\"_General\"><_General>");
        xml.push_str("<Identification_Name>Test</Identification_Name>");
        xml.push_str("<Control_FileIsCompacted_AlwaysSetThisToNIfEditingManually>Y</Control_FileIsCompacted_AlwaysSetThisToNIfEditingManually>");
        xml.push_str("</_General></ObjectList>");
        xml.push_str(r#"<ObjectList ObjectType="Division"><o><a>2</a><b>GO</b></o><o><a>3</a><b>Positif</b></o></ObjectList>"#);
        xml.push_str(r#"<ObjectList ObjectType="Keyboard">"#);
        xml.push_str(r#"<o><a>2</a><d>2</d><x>2</x><g>N</g><b>1. manual [lowest]</b><c>1.man</c></o>"#);
        xml.push_str(r#"<o><a>3</a><d>3</d><x>3</x><g>N</g><b>2. manual</b><c>2.man</c></o>"#);
        xml.push_str("</ObjectList>");

        let odf = GecomprimeerdeOdf::detecteer(&xml).expect("gecomprimeerd");
        let kbd = odf.objecten(&xml, "Keyboard");
        assert_eq!(veld(&kbd, 0, "Sys_ObjectID"), "2");
        assert_eq!(veld(&kbd, 0, "Name"), "1. manual [lowest]");
        assert_eq!(veld(&kbd, 0, "ShortName"), "1.man");
        assert_eq!(veld(&kbd, 0, "Hint_PrimaryAssociatedDivisionID"), "2");
        assert_eq!(veld(&kbd, 1, "Name"), "2. manual");
        assert_eq!(veld(&kbd, 1, "Hint_PrimaryAssociatedDivisionID"), "3");
    }

    /// Een veld dat ontbreekt heeft zijn standaardwaarde, en die is voor de
    /// MIDI-noot 60 — niet 0. Zonder dat mist elke rang precies de c'.
    #[test]
    fn de_weggelaten_middelste_c_komt_terug() {
        let xml = compacte_odf(&volle_rang(), Some(56));
        let odf = GecomprimeerdeOdf::detecteer(&xml).expect("gecomprimeerd");
        let pijpen = odf.objecten(&xml, "Pipe_SoundEngine01");
        let noten: HashSet<u32> = pijpen
            .iter()
            .filter(|p| p.get("RankID").map(|r| r == "904").unwrap_or(false))
            .filter_map(|p| p.get("NormalMIDINoteNumber"))
            .filter_map(|v| v.parse().ok())
            .collect();
        assert_eq!(noten.len(), 56, "alle 56 toetsen horen een noot te hebben");
        assert!(noten.contains(&60), "de weggelaten c' hoort aangevuld te worden");
    }

    /// Staat het aantal toetsen er niet, dan beslaat de StopRank zijn hele
    /// rang. St. Anne's noteert het maar bij 8 van de 30 registers.
    #[test]
    fn zonder_aantal_toetsen_loopt_de_stoprank_tot_het_einde_van_de_rang() {
        let xml = compacte_odf(&volle_rang(), None);
        let odf = GecomprimeerdeOdf::detecteer(&xml).expect("gecomprimeerd");
        let sr = odf.objecten(&xml, "StopRank");
        assert_eq!(veld(&sr, 0, "NumberOfMappedDivisionInputNodes"), "56");
    }

    /// Versie 5 zet de zwelkast vóór de pijp, versie 4 andersom. De kant
    /// waarop het staat mag niet uitmaken.
    #[test]
    fn zwelkast_en_pijp_worden_niet_verwisseld() {
        let xml = compacte_odf(&volle_rang(), Some(56));
        let odf = GecomprimeerdeOdf::detecteer(&xml).expect("gecomprimeerd");
        let ep = odf.objecten(&xml, "EnclosurePipe");
        assert_eq!(veld(&ep, 0, "EnclosureID"), "998");
        assert_eq!(veld(&ep, 0, "PipeID"), "90436");
    }

    /// De grens waarop de sampler de korte, middellange of lange release
    /// kiest. Het onderscheidende kenmerk is niet het getalbereik — de
    /// crossfade-lengte en het vaste pakketnummer vallen er ook in — maar dat
    /// de releases van dezelfde laag er juist in verschillen.
    #[test]
    fn de_releasegrens_wordt_gekozen_op_wat_de_lagen_onderscheidt() {
        // Per laag drie releases: kort, middellang, en een lange zonder grens
        // (die heeft de standaardwaarde en staat er dus niet).
        let mut releases: Vec<FieldMap> = Vec::new();
        for laag in 0..8u32 {
            for (i, grens) in [Some(167), Some(335), None].into_iter().enumerate() {
                let mut r = FieldMap::new();
                r.insert("a".into(), format!("{}{}", laag, i));
                r.insert("b".into(), laag.to_string());
                r.insert("c".into(), format!("7{}{}", laag, i));
                // Vast pakketnummer: binnen een laag overal gelijk.
                r.insert("d".into(), "4".to_string());
                // Crossfade-lengte: bijna gelijk binnen een laag.
                r.insert("n".into(), if i == 1 { "62" } else { "64" }.to_string());
                if let Some(g) = grens {
                    r.insert("q".into(), g.to_string());
                }
                releases.push(r);
            }
        }
        // `e` staat op één enkel object en mag de keuze niet winnen.
        releases[0].insert("e".into(), "3".to_string());

        assert_eq!(
            kies_releasegrens(&releases, "b", &["a", "c"]).as_deref(),
            Some("q")
        );
    }

    /// Eén release per laag: dan valt er niets te kiezen en hoort er geen
    /// grens uit te komen in plaats van een willekeurig getalveld.
    #[test]
    fn zonder_meerdere_releases_per_laag_komt_er_geen_grens() {
        let mut releases: Vec<FieldMap> = Vec::new();
        for laag in 0..8u32 {
            let mut r = FieldMap::new();
            r.insert("a".into(), laag.to_string());
            r.insert("b".into(), laag.to_string());
            r.insert("c".into(), format!("7{}", laag));
            r.insert("n".into(), "64".to_string());
            releases.push(r);
        }
        assert_eq!(kies_releasegrens(&releases, "b", &["a", "c"]), None);
    }

    /// De tremmed rang staat maar bij een handvol registers, dus op dekking
    /// valt hij niet te vinden. Het kenmerk is dat hij wijst naar rangen die
    /// nergens gewoon gespeeld worden.
    #[test]
    fn de_tremulant_rang_wordt_herkend_aan_zijn_eigen_rangen() {
        let rangen: HashSet<u32> = [1u32, 2, 3, 901, 902].into_iter().collect();
        let mut sr: Vec<FieldMap> = Vec::new();
        for (i, (rang, alt)) in [(1u32, Some(901u32)), (2, Some(902)), (3, None)]
            .into_iter()
            .enumerate()
        {
            let mut o = FieldMap::new();
            o.insert("a".into(), (i + 1).to_string());
            o.insert("d".into(), rang.to_string());
            // Een veld dat wél een getal is maar geen rang: mag niet winnen.
            o.insert("f".into(), "7".to_string());
            if let Some(a) = alt {
                o.insert("p".into(), a.to_string());
            }
            sr.push(o);
        }
        assert_eq!(kies_alternatieve_rang(&sr, "d", &rangen).as_deref(), Some("p"));

        // Wijst een veld naar rangen die óók gewoon gespeeld worden, dan is
        // het geen tremulant-rang.
        for o in sr.iter_mut() {
            o.insert("p".into(), "2".to_string());
        }
        assert_eq!(kies_alternatieve_rang(&sr, "d", &rangen), None);
    }

    /// Switch-herkenning in de compacte vorm (0.8.6): naam, DefaultToEngaged
    /// en Clickable. In het schema volgen Y/N-letters in deze volgorde: d
    /// (Latching, meestal Y), e (DefaultToEngaged, bijna altijd N), g/h
    /// (AccessibleFor…, meestal N), i (Clickable, voor speelbare schakelaars Y).
    /// DefaultToEngaged is daarmee de Y/N-letter met de kleinste Y-telling en
    /// Clickable die met de grootste.
    #[test]
    fn switch_jn_vlaggen_komen_uit_de_telling() {
        let mut xml = String::new();
        xml.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
        xml.push_str(r#"<Hauptwerk FileFormat="Organ" FileFormatVersion="4.00">"#);
        xml.push_str(r#"<ObjectList ObjectType="_General"><_General>"#);
        xml.push_str("<Identification_Name>Test</Identification_Name>");
        xml.push_str("<Control_FileIsCompacted_AlwaysSetThisToNIfEditingManually>Y</Control_FileIsCompacted_AlwaysSetThisToNIfEditingManually>");
        xml.push_str("</_General></ObjectList>");
        // Minimale Division zodat detecteer() niet terugvalt.
        xml.push_str(r#"<ObjectList ObjectType="Division"><o><a>1</a><b>HW</b></o></ObjectList>"#);
        // Twaalf schakelaars; e = DefaultToEngaged (2 maal Y), i = Clickable
        // (10 maal Y), d = Latching (overwegend expliciet N) en g/h =
        // AccessibleFor… (hier allemaal expliciet N). De schakelaars die
        // niet-klikbaar en standaard uit zijn (sw11, sw12) laten e en i leeg.
        xml.push_str(r#"<ObjectList ObjectType="Switch">"#);
        for id in 1..=10u32 {
            let e = if id <= 2 { "<e>Y</e>" } else { "" };
            xml.push_str(&format!(
                "<o><a>{id}</a><b>Stop {id}</b><d>N</d>{e}<g>N</g><h>N</h><i>Y</i></o>"
            ));
        }
        // Blower (standaard aan) zonder i-vlag en zonder expliciete e: hier is
        // het bijgeluiden-doel om op naam te vinden; de defaults moeten vullen.
        xml.push_str(r#"<o><a>99</a><b>Blower</b><d>N</d><e>Y</e></o>"#);
        xml.push_str(r#"<o><a>100</a><b>Zimbelstern Noise</b><d>N</d></o>"#);
        xml.push_str("</ObjectList>");
        xml.push_str("</Hauptwerk>");

        let odf = GecomprimeerdeOdf::detecteer(&xml).expect("gecomprimeerd");
        let objs = odf.objecten(&xml, "Switch");
        assert_eq!(objs.len(), 12);

        let eerste = &objs[0];
        assert_eq!(eerste.get("SwitchID").map(|s| s.as_str()), Some("1"));
        assert_eq!(eerste.get("Name").map(|s| s.as_str()), Some("Stop 1"));
        assert_eq!(eerste.get("DefaultToEngaged").map(|s| s.as_str()), Some("Y"));
        assert_eq!(eerste.get("Clickable").map(|s| s.as_str()), Some("Y"));

        // Weggelaten Y/N-velden vallen terug op "N" (Hauptwerk-standaard).
        let blower = objs.iter().find(|o| o.get("SwitchID").map(|s| s.as_str()) == Some("99")).unwrap();
        assert_eq!(blower.get("Name").map(|s| s.as_str()), Some("Blower"));
        assert_eq!(blower.get("DefaultToEngaged").map(|s| s.as_str()), Some("Y"));
        assert_eq!(blower.get("Clickable").map(|s| s.as_str()), Some("N"), "weggelaten i → N");

        let zimbel = objs.iter().find(|o| o.get("SwitchID").map(|s| s.as_str()) == Some("100")).unwrap();
        assert_eq!(zimbel.get("Name").map(|s| s.as_str()), Some("Zimbelstern Noise"));
        assert_eq!(zimbel.get("DefaultToEngaged").map(|s| s.as_str()), Some("N"), "weggelaten e → N");
        assert_eq!(zimbel.get("Clickable").map(|s| s.as_str()), Some("N"));
    }

    #[test]
    fn xml_entiteiten_worden_ontsnapt() {
        assert_eq!(ontsnap("Fl&#xFB;te"), "Flûte");
        assert_eq!(ontsnap("a &amp; b"), "a & b");
        assert_eq!(ontsnap("Subba&#xDF;"), "Subbaß");
        assert_eq!(ontsnap("gewoon"), "gewoon");
    }
}

#[cfg(test)]
mod diagnose {
    use super::*;

    /// Toont per objecttype welke letter welk veld werd, voor een echte
    /// gecomprimeerde set. Zet `JM_HW_TEST_ODF` en draai met
    /// `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn toon_aliassen() {
        let Ok(p) = std::env::var("JM_HW_TEST_ODF") else { return };
        let xml = std::fs::read_to_string(&p).expect("lezen");
        println!("gecomprimeerd: {}", is_gecomprimeerd(&xml));
        let Some(odf) = GecomprimeerdeOdf::detecteer(&xml) else { return };
        let mut typen: Vec<&String> = odf.tabel.keys().collect();
        typen.sort();
        for t in typen {
            let m = &odf.tabel[t];
            let mut paren: Vec<(&String, &&str)> = m.iter().collect();
            paren.sort();
            let n = rauwe_objecten(&xml, t).len();
            println!("{:32} ({:6} objecten)  {}", t, n,
                paren.iter().map(|(l, v)| format!("{}={}", l, v)).collect::<Vec<_>>().join("  "));
        }
    }
}


#[cfg(test)]
mod samplepitch_tests {
    use super::*;

    fn o(paren: &[(&str, &str)]) -> FieldMap {
        paren.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn methodecode_en_exacte_pitch_worden_herkend() {
        // Zoals in een echte set: a=ID, b=pakket, c=bestand, d=methode 4, g=Hz.
        let objs = vec![
            o(&[("a", "1"), ("b", "1181"), ("c", "x/1.wav"), ("d", "4"), ("g", "6.559826e+1")]),
            o(&[("a", "2"), ("b", "1181"), ("c", "x/2.wav"), ("d", "4"), ("g", "7.011208e+1")]),
            o(&[("a", "3"), ("b", "1181"), ("c", "x/3.wav"), ("d", "4"), ("g", "1.34898e+2")]),
        ];
        assert_eq!(kies_samplepitch(&objs, &["a", "c", "b"]), (Some("d".into()), Some("g".into())));
    }

    #[test]
    fn zonder_methode_vier_geen_pitchvelden() {
        // Methode weggelaten (standaard: smpl-chunk) of alleen 1: niets toewijzen.
        let objs = vec![
            o(&[("a", "1"), ("b", "7"), ("c", "x/1.wav")]),
            o(&[("a", "2"), ("b", "7"), ("c", "x/2.wav"), ("d", "1")]),
        ];
        assert_eq!(kies_samplepitch(&objs, &["a", "c", "b"]), (None, None));
    }

    #[test]
    fn getal_dat_ook_zonder_methode_vier_voorkomt_is_geen_frequentie() {
        let objs = vec![
            o(&[("a", "1"), ("c", "x/1.wav"), ("d", "4"), ("g", "65.6"), ("h", "100")]),
            o(&[("a", "2"), ("c", "x/2.wav"), ("d", "1"), ("h", "100")]),
        ];
        // h staat ook bij methode 1: dat is geen samplepitch.
        let (m, hz) = kies_samplepitch(&objs, &["a", "c"]);
        assert_eq!(m.as_deref(), Some("d"));
        assert_eq!(hz.as_deref(), Some("g"));
    }
}

#[cfg(test)]
mod windwerk_tests {
    use super::*;

    fn o(paren: &[(&str, &str)]) -> FieldMap {
        paren.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// Zoals in de gecomprimeerde sets met windwerk: buitenlucht, ventilator, magazijn met balg, lade.
    fn laden() -> Vec<FieldMap> {
        vec![
            o(&[("a", "1"), ("b", "Open air"), ("c", "Y")]),
            o(&[("a", "2"), ("b", "Blower"), ("c", "Y"), ("e", "8")]),
            o(&[("a", "5"), ("b", "Div1 reservoir"), ("d", "8.1e-1"), ("g", "Y"), ("h", "1.73"), ("i", "1.73"),
                ("j", "5.88e-1"), ("k", "1"), ("l", "1"), ("n", "4.57e+2"), ("p", "4.57e+2"), ("r", "1e+1")]),
            o(&[("a", "6"), ("b", "Div1 wind-chest"), ("d", "5.67e-1")]),
        ]
    }

    fn verbindingen() -> Vec<FieldMap> {
        vec![
            o(&[("a", "2"), ("b", "5"), ("c", "Div1 reservoir inlet"), ("d", "3"), ("g", "521"), ("h", "1.53"), ("i", "6")]),
            o(&[("a", "5"), ("b", "6"), ("c", "Div1 wind-chest inlet"), ("h", "4.5e-3"), ("i", "1.2e-1")]),
            o(&[("a", "6"), ("b", "1"), ("c", "Div1 wind-chest leak"), ("h", "4.5e-4")]),
        ]
    }

    fn pijpen() -> Vec<FieldMap> {
        vec![
            o(&[("a", "548"), ("b", "1"), ("d", "36"), ("r", "6"), ("s", "1"), ("t", "7.4e-5"), ("u", "6")]),
            o(&[("a", "549"), ("b", "1"), ("d", "37"), ("r", "6"), ("s", "1"), ("t", "3.29e-3"), ("u", "6")]),
        ]
    }

    fn namen(paren: &[(Option<String>, &'static str)]) -> HashMap<String, &'static str> {
        paren.iter().filter_map(|(l, n)| l.clone().map(|l| (l, *n))).collect()
    }

    #[test]
    fn vaste_letters_bij_een_kloppend_bestand() {
        let [l, v, p] = windwerk_letters(&laden(), &verbindingen(), &pijpen()).expect("windwerk");
        let (l, v, p) = (namen(&l), namen(&v), namen(&p));
        assert_eq!(l["g"], "Bellows_HasBellows");
        assert_eq!(l["n"], "Bellows_MassOfMovingBoardActedOnByGravityKg");
        assert_eq!(v["d"], "ValveControlTypeCode");
        assert_eq!(v["h"], "MassFlowRateKilogramsPerSecAtReferencePressureDiff");
        assert_eq!(p["r"], "WindSupply_SourceWindCompartmentID");
        assert_eq!(p["t"], "WindSupply_MassFlowRateKilogramsPerSecAtReferencePressureDiff");
        assert!(!p.contains_key("s"), "de uitgaande lade wordt niet gelezen");
    }

    #[test]
    fn klepbediening_wordt_alleen_bij_een_kloppende_vorm_overgenomen() {
        let mut verb = verbindingen();
        verb.push(o(&[("a", "5"), ("b", "6"), ("c", "Blower running"), ("d", "2"), ("e", "1050"), ("f", "Y"), ("h", "1.5e+2"), ("i", "10")]));
        verb.push(o(&[("a", "5"), ("b", "6"), ("c", "regelklep"), ("d", "3"), ("g", "301"), ("h", "4.8"), ("i", "1.4")]));
        let [_, v, _] = windwerk_letters(&laden(), &verb, &pijpen()).expect("windwerk");
        let v = namen(&v);
        assert_eq!(v["e"], "ValveControllingSwitchID");
        assert_eq!(v["f"], "ValveOpenIfControllingSwitchEngaged");
        assert_eq!(v["g"], "ValveControllingContinuousControlID");

        // Een schakelaarletter bij een klep die geen schakelklep is: de vorm klopt niet, dus niet gokken.
        let mut fout = verbindingen();
        fout.push(o(&[("a", "5"), ("b", "6"), ("c", "x"), ("d", "3"), ("e", "1050"), ("h", "1"), ("i", "1")]));
        let [_, v, _] = windwerk_letters(&laden(), &fout, &pijpen()).expect("het windwerk zelf blijft");
        let v = namen(&v);
        assert!(!v.contains_key("e") && !v.contains_key("f") && !v.contains_key("g"));
        assert_eq!(v["d"], "ValveControlTypeCode");
    }

    #[test]
    fn verbinding_naar_een_onbekende_lade_geeft_niets() {
        let mut v = verbindingen();
        v[1].insert("b".into(), "99".into());
        assert!(windwerk_letters(&laden(), &v, &pijpen()).is_none());
    }

    #[test]
    fn balg_zonder_gewicht_geeft_niets() {
        let mut l = laden();
        l[2].remove("n");
        assert!(windwerk_letters(&l, &verbindingen(), &pijpen()).is_none());
    }

    #[test]
    fn pijp_die_niet_naar_een_lade_wijst_laat_alleen_de_pijpvelden_weg() {
        let mut p = pijpen();
        p[0].insert("r".into(), "77".into());
        let [l, v, pp] = windwerk_letters(&laden(), &verbindingen(), &p).expect("laden en verbindingen blijven");
        assert!(!l.is_empty() && !v.is_empty());
        assert!(pp.is_empty());
        // Geen enkele pijp met een lade: idem.
        let zonder: Vec<FieldMap> = pijpen().into_iter().map(|mut x| { x.remove("r"); x }).collect();
        assert!(windwerk_letters(&laden(), &verbindingen(), &zonder).expect("windwerk")[2].is_empty());
    }

    #[test]
    fn verbruik_moet_een_klein_positief_getal_zijn() {
        let mut p = pijpen();
        p[1].insert("t".into(), "12".into());
        assert!(windwerk_letters(&laden(), &verbindingen(), &p).expect("windwerk")[2].is_empty());
    }

    #[test]
    fn constante_letter_is_geen_pallet() {
        let pijpen: Vec<FieldMap> = (0..30).map(|i| o(&[("a", &i.to_string()), ("s", "1")])).collect();
        assert_eq!(constante_letters(&pijpen, 20), vec!["s".to_string()]);
        assert!(constante_letters(&pijpen[..10], 20).is_empty(), "te weinig pijpen om iets te zeggen");
    }
}
