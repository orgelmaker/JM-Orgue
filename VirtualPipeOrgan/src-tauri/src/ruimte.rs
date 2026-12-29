//! Ruimtelijke weergave en schakelgeluiden van de set (1.1.10), uit de akoestische configuratie.
//!
//! Alles hier werkt alleen met uitdrukkelijke gegevens in `JM-ACOUSTICS.json`: geen lijst met bekende sets, geen
//! afleiding uit namen of uit `source_fields`. Ontbreekt er iets, dan blijft de gewone weergave staan.
//!
//! - Een mengroute met `route` = `front` of `rear` stuurt de pijpen per audiogroep met een eigen niveau en looptijd
//!   de galm in. De droge opname verandert niet.
//! - De impulsrespons heeft vier kanalen; `wav.channel_roles` noemt hun volgorde ("LL,LR,RL,RR": bron, dan oor).
//! - Een schakelaar met `target` wijst een koppel (`Coupler003`) of het klavier van een tremulant (`Manual002`) aan.

use crate::acoustics::{self, AcousticsConfig, EnclosureEngineMap, MixGroup, MixInput};
use std::collections::HashMap;
use vpo_audio::ConvolutionReverb;
use vpo_sampler::grandorgue::{BackgroundSoundDef, BackgroundSoundKind, StopActionClickDef};

/// Aantal mengbussen in de engine.
const MAX_BUSSEN: usize = 32;
/// Langste looptijd per route-ingang.
const MAX_LOOPTIJD_MS: f32 = 200.0;
/// Langste impulsrespons.
const MAX_IR_SECONDEN: u64 = 30;

// ───────────────────────── Schakelgeluiden ─────────────────────────

/// Klikplaats van een koppel uit de definitie, los van de gewone registernummers.
pub fn klik_koppel(id: &str) -> Option<u32> {
    let n = id.strip_prefix("real_coupler_")?.parse::<u16>().ok()?;
    Some(0xff00_0000 | u32::from(n))
}

/// Klikplaats van de tremulant van een divisie.
pub fn klik_tremulant(divisie: usize) -> u32 {
    0xff01_0000 | (divisie as u32 & 0xffff)
}

/// Aantal schakelaars dat uitdrukkelijk aan een koppel of tremulant hangt.
pub fn gekoppelde_schakelaars(c: &AcousticsConfig) -> usize {
    c.sound_switches.iter().filter(|s| s.target.is_some()).count()
}

/// Zet de opnamen van gekoppelde schakelaars bij de registerklikken (eenmalig) en de bijgeluiden (doorlopend).
/// `koppels`: ID's van de geladen koppels; `klavieren`: ODF-nummer → (divisie-index, divisienaam).
pub fn schakelgeluiden(
    c: &AcousticsConfig,
    koppels: &[&str],
    klavieren: &HashMap<u32, (usize, String)>,
    klikken: &mut HashMap<u32, StopActionClickDef>,
    bijgeluiden: &mut Vec<BackgroundSoundDef>,
) {
    let bestand = |id: &String| {
        let a = c.sound_assets.iter().find(|a| &a.id == id)?;
        let pad = acoustics::veilig_pad(&c.organ_dir, &a.path).ok().filter(|p| p.is_file())?;
        Some((pad, a.loop_regions_inclusive.as_array().is_some_and(|l| !l.is_empty())))
    };
    for s in &c.sound_switches {
        let Some(doel) = &s.target else { continue };
        let (plaats, divisie) = match doel.kind.as_str() {
            "coupler" => {
                let id = acoustics::sectie_nummer(&doel.section, "Coupler").map(|n| format!("real_coupler_{n}"));
                match id.filter(|id| koppels.contains(&id.as_str())).and_then(|id| klik_koppel(&id)) {
                    Some(p) => (p, None),
                    None => { tracing::warn!("Schakelaar '{}': koppel {} bestaat niet", s.name, doel.section); continue; }
                }
            }
            "tremulant" => match acoustics::sectie_nummer(&doel.section, "Manual").and_then(|n| klavieren.get(&n)) {
                Some((i, naam)) => (klik_tremulant(*i), Some(naam)),
                None => { tracing::warn!("Schakelaar '{}': klavier {} bestaat niet", s.name, doel.section); continue; }
            },
            anders => { tracing::warn!("Schakelaar '{}': onbekend soort doel '{}'", s.name, anders); continue; }
        };
        let eenmalig = |ids: &[String]| ids.iter().filter_map(bestand).find(|(_, lus)| !lus).map(|(p, _)| p);
        let (attack, release) = (eenmalig(&s.on_sound_ids), eenmalig(&s.off_sound_ids));
        if attack.is_some() || release.is_some() {
            klikken.entry(plaats).or_insert(StopActionClickDef { attack, release });
        }
        let Some(divisie) = divisie else { continue };
        for (path, _) in s.on_sound_ids.iter().filter_map(bestand).filter(|(_, lus)| *lus) {
            bijgeluiden.retain(|b| b.path != path);
            bijgeluiden.push(BackgroundSoundDef {
                kind: BackgroundSoundKind::TremulantNoise,
                name: format!("Tremulant {divisie}"),
                division: Some(divisie.clone()),
                path,
            });
        }
    }
}

// ───────────────────────── Ruimtelijke galm ─────────────────────────

/// Eén route-ingang: niveau en looptijd links en rechts.
#[derive(Debug, Clone)]
struct Pad {
    niveau: f32,
    links: usize,
    rechts: usize,
    ring: Vec<[f32; 2]>,
    pos: usize,
}

impl Pad {
    fn nieuw(i: &MixInput, route: f32, sr: u32) -> Result<Self, String> {
        let niveau = i.gain.ok_or("een ingang heeft geen gain")? * route;
        let tijden = [i.delay_left_ms.unwrap_or(0.0), i.delay_right_ms.unwrap_or(0.0)];
        if !(0.0..=4.0).contains(&niveau) || !tijden.iter().all(|t| (0.0..=MAX_LOOPTIJD_MS).contains(t)) {
            return Err("niveau of looptijd van een ingang valt buiten het bereik".into());
        }
        let [links, rechts] = tijden.map(|t| (t * sr as f32 / 1000.0).round() as usize);
        Ok(Self { niveau, links, rechts, ring: vec![[0.0; 2]; links.max(rechts) + 1], pos: 0 })
    }

    #[inline]
    fn voer(&mut self, lr: [f32; 2], som: &mut [f32; 2]) {
        let n = self.ring.len();
        self.ring[self.pos] = lr;
        let plek = |d: usize| if self.pos >= d { self.pos - d } else { self.pos + n - d };
        som[0] += self.ring[plek(self.links)][0] * self.niveau;
        som[1] += self.ring[plek(self.rechts)][1] * self.niveau;
        self.pos = if self.pos + 1 == n { 0 } else { self.pos + 1 };
    }
}

/// Een mengbus: alle pijpen van één audiogroep in één divisie of zwelkast.
#[derive(Debug, Clone)]
struct Bus {
    ouder: usize,
    paden: Vec<Pad>,
}

/// Eén impulsrespons in twee delen: het begin in korte blokken (lage latentie), de lange staart in grote (weinig
/// rekenwerk). Een blok van P samples komt 2·P later naar buiten; gesplitst op dat verschil sluiten ze naadloos aan.
#[derive(Debug, Clone)]
struct Kanaal {
    begin: ConvolutionReverb,
    staart: Option<ConvolutionReverb>,
}

const KORT: usize = 256;
const LANG: usize = 4096;

impl Kanaal {
    /// `nr` van de vier kanalen: elk begint een kwart blok verder, zodat de grote FFT's niet samenvallen.
    fn nieuw(ir: &[f32], nr: usize) -> Self {
        let (begin, staart) = ir.split_at((2 * (LANG - KORT)).min(ir.len()));
        Self {
            begin: ConvolutionReverb::new(begin, KORT).met_fase(nr * KORT / 4),
            staart: (!staart.is_empty()).then(|| ConvolutionReverb::new(staart, LANG).met_fase(nr * LANG / 4 + KORT / 8)),
        }
    }

    #[inline]
    fn verwerk(&mut self, x: f32) -> f32 {
        self.begin.process_wet_gespreid(x) + self.staart.as_mut().map_or(0.0, |k| k.process_wet_gespreid(x))
    }

    fn reset(&mut self) {
        self.begin.reset();
        if let Some(k) = &mut self.staart { k.reset(); }
    }
}

/// Alles wat de audio-engine nodig heeft, vooraf opgebouwd buiten de audiothread.
#[derive(Debug, Clone)]
pub struct Ruimte {
    pijpen: HashMap<(u32, u32), u8>,
    basis: usize,
    bussen: Vec<Bus>,
    /// Links→links, links→rechts, rechts→links, rechts→rechts.
    kanalen: [Kanaal; 4],
}

/// Heeft de set ruimtelijke routes? Zo niet, dan biedt de app de keuze niet aan.
pub fn beschikbaar(c: &AcousticsConfig) -> bool {
    c.mix_groups.iter().any(ruimtelijk)
}

fn ruimtelijk(m: &MixGroup) -> bool {
    matches!(m.route.as_deref(), Some("front" | "rear"))
}

/// De plek in het bestand van LL, LR, RL en RR.
fn kanaalvolgorde(rollen: &str) -> Option<[usize; 4]> {
    let namen: Vec<String> = rollen.split(',').map(|r| r.trim().to_ascii_uppercase()).collect();
    if namen.len() != 4 { return None; }
    let mut uit = [0; 4];
    for (doel, rol) in uit.iter_mut().zip(["LL", "LR", "RL", "RR"]) {
        *doel = namen.iter().position(|n| n == rol)?;
    }
    Some(uit)
}

fn lees_ir(c: &AcousticsConfig, ir: &acoustics::ImpulseResponse, sr: u32) -> Result<[Vec<f32>; 4], String> {
    let volgorde = kanaalvolgorde(&ir.wav.channel_roles).ok_or("de kanaalvolgorde van de impulsrespons is niet opgegeven")?;
    let pad = acoustics::veilig_pad(&c.organ_dir, &ir.path)?;
    let r = hound::WavReader::open(pad).map_err(|e| format!("impulsrespons onleesbaar: {e}"))?;
    let spec = r.spec();
    if spec.channels != 4 || r.duration() == 0 { return Err("de impulsrespons heeft geen vier kanalen".into()); }
    if u64::from(r.duration()) > u64::from(spec.sample_rate) * MAX_IR_SECONDEN { return Err("de impulsrespons is te lang".into()); }
    let mut bestand: [Vec<f32>; 4] = std::array::from_fn(|_| Vec::with_capacity(r.duration() as usize));
    let schaal = 1.0 / (1i64 << (spec.bits_per_sample - 1)) as f32;
    let samples: Box<dyn Iterator<Item = Result<f32, hound::Error>>> = match spec.sample_format {
        hound::SampleFormat::Float => Box::new(r.into_samples::<f32>()),
        hound::SampleFormat::Int => Box::new(r.into_samples::<i32>().map(move |x| x.map(|x| x as f32 * schaal))),
    };
    for (i, x) in samples.enumerate() {
        let x = x.map_err(|e| format!("impulsrespons onleesbaar: {e}"))?;
        if !x.is_finite() { return Err("de impulsrespons bevat ongeldige waarden".into()); }
        bestand[i % 4].push(x);
    }
    Ok(volgorde.map(|k| naar_rate(&bestand[k], spec.sample_rate, sr)))
}

/// Lineair omrekenen naar de samplerate van de engine. De som van de impuls (en dus het galmniveau) blijft gelijk.
fn naar_rate(x: &[f32], van: u32, naar: u32) -> Vec<f32> {
    if van == naar || van == 0 || naar == 0 { return x.to_vec(); }
    let stap = f64::from(van) / f64::from(naar);
    (0..(x.len() as f64 / stap).max(1.0) as usize).map(|i| {
        let t = i as f64 * stap;
        let k = t as usize;
        let a = x.get(k).copied().unwrap_or(0.0);
        let b = x.get(k + 1).copied().unwrap_or(0.0);
        (a + (b - a) * t.fract() as f32) * stap as f32
    }).collect()
}

impl Ruimte {
    /// Bouwt de weergave op; de foutmelding zegt wat er ontbreekt.
    pub fn maak(c: &AcousticsConfig, divisies: &HashMap<u32, u8>, kasten: &EnclosureEngineMap, sr: u32) -> Result<Box<Self>, String> {
        let routes: Vec<&MixGroup> = c.mix_groups.iter().filter(|m| ruimtelijk(m)).collect();
        let ir_id = routes.first().and_then(|m| m.impulse_response_id.as_deref()).ok_or("geen route met een impulsrespons")?;
        if routes.iter().any(|m| m.impulse_response_id.as_deref() != Some(ir_id)) {
            return Err("de routes gebruiken niet dezelfde impulsrespons".into());
        }
        let ir = c.impulse_responses.iter().find(|x| x.id == ir_id).ok_or("de impulsrespons ontbreekt")?;
        let db = ir.source_gain_db.unwrap_or(0.0);
        if !(-60.0..=12.0).contains(&db) { return Err("het niveau van de impulsrespons valt buiten het bereik".into()); }

        let n = divisies.values().max().map(|&d| d as usize + 1).ok_or("geen divisies")?;
        let basis = n + kasten.names.len();
        let groep_van: HashMap<&str, &str> = c.ranks.iter()
            .filter_map(|r| Some((r.id.as_str(), r.audio_group_id.as_deref()?))).collect();
        let mut bussen: Vec<Bus> = Vec::new();
        let mut index: HashMap<(&str, usize), u8> = HashMap::new();
        let mut pijpen = HashMap::with_capacity(c.pipe_bindings.len());
        for b in &c.pipe_bindings {
            let (Some(stop), Some(pijp)) = (acoustics::sectie_nummer(&b.stop_section, "Stop"), acoustics::pijp_nummer(b)) else { continue };
            // Zonder audiogroep of geladen stop blijft de pijp op de gewone bus: droog.
            let (Some(&groep), Some(&divisie)) = (groep_van.get(b.source_rank_id.as_str()), divisies.get(&stop)) else { continue };
            let sleutel = (stop, if b.layer_index == 0 { pijp } else { crate::audio::layer_key(pijp, b.layer_index.min(255) as u8) });
            let ouder = kasten.pipe_slots.get(&sleutel).map_or(divisie as usize, |&s| n + s as usize);
            let bus = match index.get(&(groep, ouder)) {
                Some(&b) => b,
                None => {
                    let nr = basis + bussen.len();
                    if nr >= MAX_BUSSEN { return Err("te veel combinaties van audiogroep en klavier".into()); }
                    let mut paden = Vec::new();
                    for m in &routes {
                        for i in m.inputs.iter().filter(|i| i.audio_group_id.as_deref() == Some(groep)) {
                            paden.push(Pad::nieuw(i, m.route_gain.unwrap_or(1.0), sr)?);
                        }
                    }
                    bussen.push(Bus { ouder, paden });
                    index.insert((groep, ouder), nr as u8);
                    nr as u8
                }
            };
            pijpen.insert(sleutel, bus);
        }
        if bussen.iter().all(|b| b.paden.is_empty()) { return Err("geen enkele pijp komt op een route uit".into()); }

        let niveau = 10f32.powf(db / 20.0);
        let mut delen = lees_ir(c, ir, sr)?;
        for x in delen.iter_mut().flatten() { *x *= niveau; }
        tracing::info!("Ruimtelijke galm van de set: {} pijpen, {} bussen, {} routes, {:.1} s", pijpen.len(), bussen.len(),
            routes.len(), delen[0].len() as f32 / sr as f32);
        Ok(Box::new(Self { pijpen, basis, bussen, kanalen: std::array::from_fn(|i| Kanaal::nieuw(&delen[i], i)) }))
    }

    pub fn aantal_pijpen(&self) -> usize { self.pijpen.len() }

    /// Mengbus van een pijp, of None als ze op haar gewone bus blijft.
    #[inline]
    pub fn bus(&self, stop: u32, pijp: u32) -> Option<usize> {
        self.pijpen.get(&(stop, pijp)).map(|&b| b as usize)
    }

    /// Eerste busnummer na de bussen van de ruimte.
    #[inline]
    pub fn eind(&self) -> usize { self.basis + self.bussen.len() }

    /// Divisie- of kastbus waarvan deze bus zwelstand, uitgang en wind volgt; elke andere bus volgt zichzelf.
    #[inline]
    pub fn ouder(&self, bus: usize) -> usize {
        bus.checked_sub(self.basis).and_then(|i| self.bussen.get(i)).map_or(bus, |b| b.ouder)
    }

    /// Staart wissen; draait in de audio-callback.
    pub fn reset(&mut self) {
        for k in &mut self.kanalen { k.reset(); }
        for p in self.bussen.iter_mut().flat_map(|b| &mut b.paden) {
            p.ring.fill([0.0; 2]);
            p.pos = 0;
        }
    }

    /// Eén sample: `invoer` per bus na zwelkast en volume, uit komt alleen de galm.
    #[inline]
    pub fn galm(&mut self, invoer: &[[f32; 2]; MAX_BUSSEN]) -> (f32, f32) {
        let mut som = [0.0; 2];
        for (bus, lr) in self.bussen.iter_mut().zip(&invoer[self.basis..]) {
            // Ook bij stilte doorgaan, zodat de looptijden kloppen en de staart uitklinkt.
            for p in &mut bus.paden { p.voer(*lr, &mut som); }
        }
        let [ll, lr, rl, rr] = &mut self.kanalen;
        (ll.verwerk(som[0]) + rl.verwerk(som[1]), lr.verwerk(som[0]) + rr.verwerk(som[1]))
    }
}

#[cfg(test)]
#[path = "ruimte_tests.rs"]
mod tests;
