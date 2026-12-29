//! Audio playback module using cpal with preload buffer system
//!
//! This module handles audio output with a hybrid approach:
//! - Attack portion (~200ms) is preloaded for instant response
//! - Full samples are loaded in background on first play
//! - Similar to Kontakt's disk streaming but simplified

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::thread;
use std::path::PathBuf;
use parking_lot::RwLock;
use crossbeam_channel::{Sender, Receiver, bounded};
use tracing::{info, error, warn};

use vpo_sampler::{SampleRef, SampleData, load_audio, resample, PreloadBuffer};
use vpo_audio::{GalmIr, OnePoleFilter, WindModel, WindLade, WindInstelling, StopWindProfiel, PijpWind,
    pijp_constanten, LADE_BOVENGRENS, Tremulant, FdnReverb, ChannelEq, EqBandSpec, MasterLimiter};
use crate::windwerk_set::{ProjectWindRuntime, MAX_PROJECT_WIND_NODES, MAX_PROJECT_WIND_CONTROLS, MAX_PROJECT_WIND_LINKS};

static PROJECT_WIND_NODE_COUNT: AtomicUsize = AtomicUsize::new(0);
static PROJECT_WIND_PRESSURES: [AtomicU32; MAX_PROJECT_WIND_NODES] =
    [const { AtomicU32::new(1.0f32.to_bits()) }; MAX_PROJECT_WIND_NODES];
static PROJECT_WIND_CONTROL_COUNT: AtomicUsize = AtomicUsize::new(0);
static PROJECT_WIND_LINK_COUNT: AtomicUsize = AtomicUsize::new(0);
static PROJECT_WIND_CONTROL_VALUES: [AtomicU32; MAX_PROJECT_WIND_CONTROLS] =
    [const { AtomicU32::new(0) }; MAX_PROJECT_WIND_CONTROLS];
static PROJECT_WIND_VALVE_OPENINGS: [AtomicU32; MAX_PROJECT_WIND_LINKS] =
    [const { AtomicU32::new(0) }; MAX_PROJECT_WIND_LINKS];
static PROJECT_WIND_LINK_FLOWS: [AtomicU32; MAX_PROJECT_WIND_LINKS] =
    [const { AtomicU32::new(0) }; MAX_PROJECT_WIND_LINKS];
static PROJECT_WIND_BELLOWS_EXTENSIONS: [AtomicU32; MAX_PROJECT_WIND_NODES] =
    [const { AtomicU32::new(0) }; MAX_PROJECT_WIND_NODES];
static PROJECT_WIND_BELLOWS_POSITIONS: [AtomicU32; MAX_PROJECT_WIND_NODES] =
    [const { AtomicU32::new(0) }; MAX_PROJECT_WIND_NODES];
static PROJECT_WIND_BELLOWS_VELOCITIES: [AtomicU32; MAX_PROJECT_WIND_NODES] =
    [const { AtomicU32::new(0) }; MAX_PROJECT_WIND_NODES];
static PROJECT_WIND_MODEL_TIME: AtomicU64 = AtomicU64::new(0);
static PROJECT_WIND_CONTROL_TICKS: AtomicU64 = AtomicU64::new(0);

/// Read-only test/diagnostic snapshot in the validated plan's node order.
pub fn project_wind_pressure_ratios() -> Vec<f32> {
    let count = PROJECT_WIND_NODE_COUNT.load(Ordering::Acquire).min(MAX_PROJECT_WIND_NODES);
    PROJECT_WIND_PRESSURES[..count].iter().map(|p| f32::from_bits(p.load(Ordering::Relaxed))).collect()
}
pub fn project_wind_control_values() -> Vec<f32> {
    let count = PROJECT_WIND_CONTROL_COUNT.load(Ordering::Acquire).min(MAX_PROJECT_WIND_CONTROLS);
    PROJECT_WIND_CONTROL_VALUES[..count].iter().map(|p| f32::from_bits(p.load(Ordering::Relaxed))).collect()
}
pub fn project_wind_valve_openings() -> Vec<f32> {
    let count = PROJECT_WIND_LINK_COUNT.load(Ordering::Acquire).min(MAX_PROJECT_WIND_LINKS);
    PROJECT_WIND_VALVE_OPENINGS[..count].iter().map(|p| f32::from_bits(p.load(Ordering::Relaxed))).collect()
}
pub fn project_wind_link_flows() -> Vec<f32> {
    let count = PROJECT_WIND_LINK_COUNT.load(Ordering::Acquire).min(MAX_PROJECT_WIND_LINKS);
    PROJECT_WIND_LINK_FLOWS[..count].iter().map(|p| f32::from_bits(p.load(Ordering::Relaxed))).collect()
}
fn project_wind_node_snapshot(values: &[AtomicU32; MAX_PROJECT_WIND_NODES]) -> Vec<f32> {
    let count = PROJECT_WIND_NODE_COUNT.load(Ordering::Acquire).min(MAX_PROJECT_WIND_NODES);
    values[..count].iter().map(|p| f32::from_bits(p.load(Ordering::Relaxed))).collect()
}
pub fn project_wind_bellows_extensions() -> Vec<f32> { project_wind_node_snapshot(&PROJECT_WIND_BELLOWS_EXTENSIONS) }
pub fn project_wind_bellows_positions() -> Vec<f32> { project_wind_node_snapshot(&PROJECT_WIND_BELLOWS_POSITIONS) }
pub fn project_wind_bellows_velocities() -> Vec<f32> { project_wind_node_snapshot(&PROJECT_WIND_BELLOWS_VELOCITIES) }
pub fn project_wind_model_time_seconds() -> f64 { f64::from_bits(PROJECT_WIND_MODEL_TIME.load(Ordering::Acquire)) }
pub fn project_wind_control_tick_count() -> u64 { PROJECT_WIND_CONTROL_TICKS.load(Ordering::Acquire) }
fn clear_project_wind_diagnostics() {
    PROJECT_WIND_NODE_COUNT.store(0, Ordering::Release);
    PROJECT_WIND_CONTROL_COUNT.store(0, Ordering::Release);
    PROJECT_WIND_LINK_COUNT.store(0, Ordering::Release);
    PROJECT_WIND_MODEL_TIME.store(0, Ordering::Release);
    PROJECT_WIND_CONTROL_TICKS.store(0, Ordering::Release);
}
fn publish_project_wind_diagnostics(model: &ProjectWindRuntime) {
    for (i, pressure) in PROJECT_WIND_PRESSURES.iter().enumerate().take(model.plan.nodes.len()) {
        pressure.store(model.pressure_ratio(i).to_bits(), Ordering::Relaxed);
        PROJECT_WIND_BELLOWS_EXTENSIONS[i].store(model.bellows_extension(i).to_bits(), Ordering::Relaxed);
        PROJECT_WIND_BELLOWS_POSITIONS[i].store(model.bellows_position(i).to_bits(), Ordering::Relaxed);
        PROJECT_WIND_BELLOWS_VELOCITIES[i].store(model.bellows_velocity(i).to_bits(), Ordering::Relaxed);
    }
    for (i, value) in PROJECT_WIND_CONTROL_VALUES.iter().enumerate().take(model.plan.controls.len()) {
        value.store(model.control_value(i).to_bits(), Ordering::Relaxed);
    }
    for i in 0..model.plan.links.len() {
        PROJECT_WIND_VALVE_OPENINGS[i].store(model.valve_opening(i).to_bits(), Ordering::Relaxed);
        PROJECT_WIND_LINK_FLOWS[i].store(model.link_flow_kg_s(i).to_bits(), Ordering::Relaxed);
    }
    PROJECT_WIND_NODE_COUNT.store(model.plan.nodes.len(), Ordering::Release);
    PROJECT_WIND_CONTROL_COUNT.store(model.plan.controls.len(), Ordering::Release);
    PROJECT_WIND_LINK_COUNT.store(model.plan.links.len(), Ordering::Release);
    PROJECT_WIND_MODEL_TIME.store(model.model_time_seconds().to_bits(), Ordering::Release);
    PROJECT_WIND_CONTROL_TICKS.store(model.control_tick_count(), Ordering::Release);
}

/// Preload buffer size in samples (~2s at 48kHz)
/// Longer buffer = smoother loop while full sample loads in background
/// Startbuffer per opname in milliseconden (0.8.92). Tot en met 0.8.91 lag
/// dit vast op 96 000 bronframes (2 s bij 48 kHz). Korter = veel minder RAM en
/// sneller laden — de attack-buffers zijn het grootste deel van het geheugen —
/// maar de achtergrondlader moet de volledige opname dan binnen die tijd
/// aanleveren; zie de laadtellers (`loader_stats`).
pub const PRELOAD_MS_DEFAULT: u32 = 2000;
pub const PRELOAD_MS_MIN: u32 = 100;
pub const PRELOAD_MS_MAX: u32 = 4000;
static PRELOAD_MS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(PRELOAD_MS_DEFAULT);
use vpo_sampler::Bron;

/// Kies één keer de soort opslag van links en rechts (C2) en roep `$f` aan met concrete typen, zodat de mengkern
/// per soort apart wordt vertaald en er per monster geen keuze nodig is. Twaalf combinaties: links f32, 16- of
/// 24-bit, rechts geen, f32, 16- of 24-bit (in de praktijk zijn beide kanalen dezelfde soort).
macro_rules! met_bronnen {
    ($l:expr, $r:expr, $f:expr, ($($arg:expr),*)) => {{
        use vpo_sampler::BronRef as BR;
        match ($l.bron(), $r.map(|x: &vpo_sampler::Monsters| x.bron())) {
            (BR::F32(a), None) => $f(a, None::<&[f32]>, $($arg),*),
            (BR::F32(a), Some(BR::F32(b))) => $f(a, Some(b), $($arg),*),
            (BR::F32(a), Some(BR::I16(b))) => $f(a, Some(&b), $($arg),*),
            (BR::F32(a), Some(BR::I24(b))) => $f(a, Some(&b), $($arg),*),
            (BR::I16(a), None) => $f(&a, None::<&[f32]>, $($arg),*),
            (BR::I16(a), Some(BR::F32(b))) => $f(&a, Some(b), $($arg),*),
            (BR::I16(a), Some(BR::I16(b))) => $f(&a, Some(&b), $($arg),*),
            (BR::I16(a), Some(BR::I24(b))) => $f(&a, Some(&b), $($arg),*),
            (BR::I24(a), None) => $f(&a, None::<&[f32]>, $($arg),*),
            (BR::I24(a), Some(BR::F32(b))) => $f(&a, Some(b), $($arg),*),
            (BR::I24(a), Some(BR::I16(b))) => $f(&a, Some(&b), $($arg),*),
            (BR::I24(a), Some(BR::I24(b))) => $f(&a, Some(&b), $($arg),*),
        }
    }};
}

/// Hoe samples in het geheugen staan (C2): 0 = f32 zoals vroeger, 1 = 16-bit compact waar dat exact kan (standaard),
/// 2 = ook 24-bit compact. De klank is in alle drie gelijk; compact kost iets meer rekenwerk in de mengkern
/// (gemeten 16-bit +15 %, 24-bit +62 % per stem) voor de helft of driekwart van het geheugen.
static SAMPLE_OPSLAG: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

pub fn sample_opslag() -> u8 {
    SAMPLE_OPSLAG.load(Ordering::Relaxed)
}

pub fn set_sample_opslag(v: u8) {
    SAMPLE_OPSLAG.store(v.min(2), Ordering::Relaxed);
}

/// De hoogste compacte soort die de instelling toestaat.
pub fn sample_opslag_max() -> vpo_sampler::monsters::Soort {
    match sample_opslag() {
        0 => vpo_sampler::monsters::Soort::F32,
        1 => vpo_sampler::monsters::Soort::I16,
        _ => vpo_sampler::monsters::Soort::I24,
    }
}

/// Aantal volledige opnamen dat na het laden in de bitdiepte van de bron is opgeslagen (C2), voor de test-API.
pub(crate) static SAMPLES_COMPACT: AtomicU64 = AtomicU64::new(0);

pub fn preload_ms() -> u32 { PRELOAD_MS.load(Ordering::Relaxed) }
pub fn set_preload_ms(ms: u32) {
    PRELOAD_MS.store(ms.clamp(PRELOAD_MS_MIN, PRELOAD_MS_MAX), Ordering::Relaxed);
}

/// Laden in twee stappen (uit = zoals altijd: de hele opname in één keer). Aan: de lader leest van een aangeslagen pijp
/// eerst `TWEESTAP_EXTRA_MS` na de startbuffer en pas daarna de hele opname. Zo is bij een groot akkoord elke stem snel
/// voor een seconde geholpen en kan de startbuffer korter. De monsters zijn dezelfde, dus de klank ook.
static LAAD_TWEESTAP: AtomicBool = AtomicBool::new(false);
const TWEESTAP_EXTRA_MS: u32 = 1000;
static TUSSEN_DONE: AtomicU64 = AtomicU64::new(0);
static TUSSEN_LATENCY_MAX_US: AtomicU64 = AtomicU64::new(0);

pub fn laad_tweestap() -> bool { LAAD_TWEESTAP.load(Ordering::Relaxed) }
pub fn set_laad_tweestap(aan: bool) { LAAD_TWEESTAP.store(aan, Ordering::Relaxed); }

/// Laadtellers van de achtergrondlader (0.8.92): alleen atomaire optellingen
/// in de callback en de werkers; de watchdog en de test-API lezen ze.
/// `PRELOAD_UNDERRUNS` = klinkende stem die het einde van zijn startbuffer
/// bereikte vóór de volledige opname er was (hoorbaar als herhaalde aanzet).
static PRELOAD_UNDERRUNS: AtomicU64 = AtomicU64::new(0);
static LOAD_REQUESTS: AtomicU64 = AtomicU64::new(0);
static LOAD_QUEUE_FULL: AtomicU64 = AtomicU64::new(0);
static LOAD_RETRIES: AtomicU64 = AtomicU64::new(0);
static LOAD_DONE: AtomicU64 = AtomicU64::new(0);
static LOAD_LATENCY_SUM_US: AtomicU64 = AtomicU64::new(0);
static LOAD_LATENCY_MAX_US: AtomicU64 = AtomicU64::new(0);
/// Volledige samples die wegens het RAM-plafond zijn uitgezet (0.9.31).
static SAMPLE_EVICTIONS: AtomicU64 = AtomicU64::new(0);
/// Tijd per stap van een achtergrondlaadactie (µs, opgeteld) en geladen MB.
static LOAD_T_DECODE_US: AtomicU64 = AtomicU64::new(0);
static LOAD_T_LOOP_US: AtomicU64 = AtomicU64::new(0);
static LOAD_T_RESAMPLE_US: AtomicU64 = AtomicU64::new(0);
static LOAD_T_CACHE_US: AtomicU64 = AtomicU64::new(0);
static LOAD_BYTES: AtomicU64 = AtomicU64::new(0);
static LOAD_RESAMPLED: AtomicU64 = AtomicU64::new(0);
/// Release-samples waarvan de stille staart is afgekapt (D7) en het totaal aantal
/// afgekapte frames; alleen de laadthreads tellen mee.
static STAART_AFGEKAPT_SAMPLES: AtomicU64 = AtomicU64::new(0);
static STAART_AFGEKAPT_FRAMES: AtomicU64 = AtomicU64::new(0);

/// (decode, loop, resample, cache) gemiddeld in ms per load, MB per load, aantal geresampled.
pub fn load_stappen() -> (f64, f64, f64, f64, f64, u64) {
    let n = LOAD_DONE.load(Ordering::Relaxed).max(1) as f64;
    let ms = |a: &AtomicU64| a.load(Ordering::Relaxed) as f64 / 1000.0 / n;
    (ms(&LOAD_T_DECODE_US), ms(&LOAD_T_LOOP_US), ms(&LOAD_T_RESAMPLE_US), ms(&LOAD_T_CACHE_US),
     LOAD_BYTES.load(Ordering::Relaxed) as f64 / 1e6 / n, LOAD_RESAMPLED.load(Ordering::Relaxed))
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct LoaderStats {
    pub evictions: u64,
    pub sample_cap_mb: u64,
    pub preload_ms: u32,
    pub preload_underruns: u64,
    pub release_edge_hits: u64,
    pub requests: u64,
    pub done: u64,
    pub queue_full: u64,
    pub retries: u64,
    pub latency_avg_ms: f64,
    pub latency_max_ms: f64,
    pub staart_afgekapt_samples: u64,
    /// Volledige opnamen die compact (16- of 24-bit) zijn opgeslagen (C2).
    pub compact_opgeslagen: u64,
    pub staart_afgekapt_frames: u64,
    /// Volledige opnamen gelezen uit, en geschreven naar, de schijfcache (C2 fase 2).
    pub schijfcache_treffers: u64,
    pub schijfcache_geschreven: u64,
    /// Advies voor de startbuffer met de keuzes uit Instellingen (C2 fase 3).
    pub startbuffer_advies: Option<StartbufferAdvies>,
    /// Laden in twee stappen: staat het aan, hoeveel eerste stukken zijn geleverd, en de langste wachttijd daarop.
    pub tweestap: bool,
    pub eerste_stukken: u64,
    pub eerste_stuk_max_ms: f64,
}

pub fn loader_stats() -> LoaderStats {
    let done = LOAD_DONE.load(Ordering::Relaxed);
    let sum = LOAD_LATENCY_SUM_US.load(Ordering::Relaxed);
    LoaderStats {
        evictions: SAMPLE_EVICTIONS.load(Ordering::Relaxed),
        sample_cap_mb: (sample_cap_bytes() / 1_000_000) as u64,
        preload_ms: preload_ms(),
        preload_underruns: PRELOAD_UNDERRUNS.load(Ordering::Relaxed),
        release_edge_hits: RELEASE_PRELOAD_EDGE_HITS.load(Ordering::Relaxed),
        requests: LOAD_REQUESTS.load(Ordering::Relaxed),
        done,
        queue_full: LOAD_QUEUE_FULL.load(Ordering::Relaxed),
        retries: LOAD_RETRIES.load(Ordering::Relaxed),
        latency_avg_ms: if done > 0 { sum as f64 / done as f64 / 1000.0 } else { 0.0 },
        latency_max_ms: LOAD_LATENCY_MAX_US.load(Ordering::Relaxed) as f64 / 1000.0,
        staart_afgekapt_samples: STAART_AFGEKAPT_SAMPLES.load(Ordering::Relaxed),
        compact_opgeslagen: SAMPLES_COMPACT.load(Ordering::Relaxed),
        staart_afgekapt_frames: STAART_AFGEKAPT_FRAMES.load(Ordering::Relaxed),
        schijfcache_treffers: vpo_sampler::schijfcache::TREFFERS.load(Ordering::Relaxed),
        schijfcache_geschreven: vpo_sampler::schijfcache::GESCHREVEN.load(Ordering::Relaxed),
        startbuffer_advies: startbuffer_advies(&[200, 300, 500, 1000, 2000]),
        tweestap: laad_tweestap(),
        eerste_stukken: TUSSEN_DONE.load(Ordering::Relaxed),
        eerste_stuk_max_ms: TUSSEN_LATENCY_MAX_US.load(Ordering::Relaxed) as f64 / 1000.0,
    }
}

/// Bovengrens van de render-eigen laadwachtrij (0.8.92).
const PENDING_LOADS_CAP: usize = 4096;

/// RAM-plafond voor VOLLEDIG geladen samples (bovenop de preloads). Tot 0.9.30
/// vast 1,5 GB: op een groot surround-orgel past een akkoord van ~1000 stemmen
/// daar niet in, zodat elke akkoordwissel samples wegduwde die bij de volgende
/// weer nodig waren — eindeloos herladen, laders die de CPU van het mengen
/// opeten en preloads die opraken (hoorbaar). Nu standaard afgeleid van het
/// fysieke geheugen (zie `bepaal_sample_cap`); 0 = nog niet bepaald.
static SAMPLE_CAP_BYTES: AtomicUsize = AtomicUsize::new(0);
const SAMPLE_CAP_MIN: usize = 1_500_000_000;

/// Standaardplafond: 30% van het fysieke geheugen, minimaal 1,5 GB en
/// hoogstens 16 GB. Op 8 GB RAM blijft het 1,5 GB (zoals voorheen); op 16 GB
/// ~4,8 GB; op 32 GB ~9,6 GB.
pub fn bepaal_sample_cap(ram_bytes: Option<u64>) -> usize {
    match ram_bytes {
        Some(ram) => ((ram as f64 * 0.30) as usize).clamp(SAMPLE_CAP_MIN, 16_000_000_000),
        None => SAMPLE_CAP_MIN,
    }
}

pub fn set_sample_cap_bytes(n: usize) {
    SAMPLE_CAP_BYTES.store(n.max(200_000_000), Ordering::Relaxed);
}

/// Het plafond zoals ingesteld (of het standaardplafond): de bovengrens.
pub fn sample_cap_instelling_bytes() -> usize {
    match SAMPLE_CAP_BYTES.load(Ordering::Relaxed) {
        0 => SAMPLE_CAP_MIN,
        n => n,
    }
}

/// Lager plafond afgeleid van het vrije geheugen (F1, `geheugen.rs`); 0 =
/// geen beperking. Wordt bij elke orgellading opnieuw bepaald.
static SAMPLE_CAP_VRIJ_BYTES: AtomicUsize = AtomicUsize::new(0);

pub fn set_sample_cap_vrij_bytes(n: usize) {
    SAMPLE_CAP_VRIJ_BYTES.store(n, Ordering::Relaxed);
}

/// Wat de sample-cache nu aan volledig geladen samples in het geheugen heeft;
/// de render-thread werkt dit bij tijdens het bewaken van het plafond.
static SAMPLES_BYTES_RESIDENT: AtomicUsize = AtomicUsize::new(0);

pub fn samples_resident_bytes() -> usize {
    SAMPLES_BYTES_RESIDENT.load(Ordering::Relaxed)
}

/// Het plafond dat nu geldt: de instelling, of lager als het vrije geheugen
/// dat vraagt.
pub fn sample_cap_bytes() -> usize {
    let instelling = sample_cap_instelling_bytes();
    match SAMPLE_CAP_VRIJ_BYTES.load(Ordering::Relaxed) {
        0 => instelling,
        vrij => instelling.min(vrij),
    }
}
/// Deadline-markering voor een vers verzoek (nog geen stand uit de pre-pass).
const LOAD_DEADLINE_VERS: f64 = f64::MAX;

/// Laadverzoek in de render-eigen wachtrij zetten (0.8.92). De pre-pass
/// zet ze in deadline-volgorde door naar de werkers en laat verzoeken van
/// stemmen die inmiddels weg zijn vervallen. false = wachtrij vol; de
/// aanvrager laat `load_requested` dan op false staan, zodat de pre-pass
/// van een volgende callback het opnieuw probeert.
fn stuur_laadverzoek(pending: &mut std::collections::VecDeque<(f64, LoadRequest)>, req: LoadRequest) -> bool {
    LOAD_REQUESTS.fetch_add(1, Ordering::Relaxed);
    if pending.len() >= PENDING_LOADS_CAP {
        LOAD_QUEUE_FULL.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    pending.push_back((LOAD_DEADLINE_VERS, req));
    true
}

/// Zweltrede-index → mengbus (0.8.92): indices ≥ 128 zijn kastslots uit de
/// akoestische configuratie (bus = basis + slot); None = onbekende kast.
fn bus_index_voor(division_index: u8, enclosure_bus_base: usize, n_enclosure_buses: usize) -> Option<usize> {
    if division_index >= crate::acoustics::ENCLOSURE_INDEX_BASE {
        let slot = (division_index - crate::acoustics::ENCLOSURE_INDEX_BASE) as usize;
        if slot < n_enclosure_buses { Some((enclosure_bus_base + slot).min(31)) } else { None }
    } else {
        Some(division_index as usize)
    }
}

/// Eerste stuk geleverd (laden in twee stappen): dit is de tijd die de startbuffer moest overbruggen, dus hij telt mee
/// voor het advies.
fn noteer_eerste_stuk(requested_at: std::time::Instant) {
    let us = requested_at.elapsed().as_micros() as u64;
    TUSSEN_DONE.fetch_add(1, Ordering::Relaxed);
    TUSSEN_LATENCY_MAX_US.fetch_max(us, Ordering::Relaxed);
    tel_laadtijd(us);
}

/// `telt_mee` = false voor de tweede stap: daar is de startbuffer al verlengd, dus die tijd zegt niets over het advies.
fn noteer_laadlatentie(requested_at: std::time::Instant, telt_mee: bool) {
    let us = requested_at.elapsed().as_micros() as u64;
    LOAD_DONE.fetch_add(1, Ordering::Relaxed);
    LOAD_LATENCY_SUM_US.fetch_add(us, Ordering::Relaxed);
    LOAD_LATENCY_MAX_US.fetch_max(us, Ordering::Relaxed);
    if telt_mee { tel_laadtijd(us); }
}

fn tel_laadtijd(us: u64) {
    let emmer = LAADTIJD_GRENZEN_MS.iter().position(|&g| us <= g * 1000).unwrap_or(LAADTIJD_GRENZEN_MS.len());
    LAADTIJD_EMMERS[emmer].fetch_add(1, Ordering::Relaxed);
}

/// Verdeling van de tijd tussen het aanvragen en het binnenkomen van een volledige opname (C2 fase 3), in emmers met
/// deze bovengrenzen in ms; de laatste emmer is "langer". Dat is precies de tijd die de startbuffer moet overbruggen:
/// schijf, decoderen en de wachtrij samen, gemeten op deze pc met dit orgel.
const LAADTIJD_GRENZEN_MS: [u64; 8] = [25, 50, 100, 150, 250, 400, 700, 1500];
static LAADTIJD_EMMERS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

/// Advies voor de startbuffer (C2 fase 3). Alleen een voorstel; de keuze blijft bij de gebruiker.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct StartbufferAdvies {
    /// Voorgestelde startbuffer in ms (een van de keuzes).
    pub advies_ms: u32,
    /// 98% van de volledige opnamen was binnen deze tijd geladen (bovengrens van de emmer).
    pub p98_ms: u32,
    /// Aantal gemeten opnamen.
    pub opnamen: u64,
    /// Hoe vaak een startbuffer op was voordat de volledige opname er was.
    pub tekorten: u64,
}

/// Minimaal aantal gemeten opnamen voor een advies.
const ADVIES_MIN_OPNAMEN: u64 = 200;

/// Het advies uit een verdeling: de kleinste keuze van minstens twee keer de tijd waarbinnen 98% van de opnamen
/// binnen was (marge voor drukke momenten). Waren er tekorten, dan minstens één stap boven de huidige stand.
pub(crate) fn advies_uit(emmers: &[u64; 9], tekorten: u64, huidig_ms: u32, keuzes: &[u32]) -> Option<StartbufferAdvies> {
    let opnamen: u64 = emmers.iter().sum();
    if opnamen < ADVIES_MIN_OPNAMEN || keuzes.is_empty() {
        return None;
    }
    let mut keuzes = keuzes.to_vec();
    keuzes.sort_unstable();
    let drempel = opnamen.saturating_mul(98).div_ceil(100);
    let mut som = 0;
    let mut p98_ms = 3000u32;
    for (i, &n) in emmers.iter().enumerate() {
        som += n;
        if som >= drempel {
            p98_ms = LAADTIJD_GRENZEN_MS.get(i).map_or(3000, |&g| g as u32);
            break;
        }
    }
    let mut advies = *keuzes.iter().find(|&&k| k >= 2 * p98_ms).unwrap_or(keuzes.last().unwrap());
    if tekorten > 0 {
        if let Some(&hoger) = keuzes.iter().find(|&&k| k > huidig_ms) {
            advies = advies.max(hoger);
        }
    }
    Some(StartbufferAdvies { advies_ms: advies, p98_ms, opnamen, tekorten })
}

/// Advies op basis van wat deze sessie gemeten heeft (zie [`advies_uit`]).
pub fn startbuffer_advies(keuzes: &[u32]) -> Option<StartbufferAdvies> {
    let emmers: [u64; 9] = std::array::from_fn(|i| LAADTIJD_EMMERS[i].load(Ordering::Relaxed));
    advies_uit(&emmers, PRELOAD_UNDERRUNS.load(Ordering::Relaxed), preload_ms(), keuzes)
}

#[cfg(test)]
mod startbuffer_advies_tests {
    use super::advies_uit;
    const KEUZES: [u32; 5] = [200, 300, 500, 1000, 2000];

    #[test]
    fn te_weinig_metingen_geeft_geen_advies() {
        assert_eq!(advies_uit(&[100, 0, 0, 0, 0, 0, 0, 0, 0], 0, 2000, &KEUZES), None);
    }

    #[test]
    fn snelle_schijf_krijgt_de_kleinste_buffer() {
        // Alles binnen 50 ms: 2 x 50 = 100 -> 200 ms.
        let a = advies_uit(&[900, 100, 0, 0, 0, 0, 0, 0, 0], 0, 2000, &KEUZES).unwrap();
        assert_eq!((a.advies_ms, a.p98_ms, a.opnamen), (200, 50, 1000));
    }

    #[test]
    fn trage_schijf_krijgt_een_langere_buffer() {
        // 98% binnen 250 ms: 2 x 250 = 500 ms.
        let a = advies_uit(&[100, 200, 300, 200, 185, 15, 0, 0, 0], 0, 200, &KEUZES).unwrap();
        assert_eq!((a.advies_ms, a.p98_ms), (500, 250));
        // Meer dan 2% boven 1500 ms: het maximum.
        let a = advies_uit(&[500, 0, 0, 0, 0, 0, 0, 0, 30], 0, 200, &KEUZES).unwrap();
        assert_eq!((a.advies_ms, a.p98_ms), (2000, 3000));
    }

    #[test]
    fn tekorten_geven_minstens_een_stap_hoger() {
        let a = advies_uit(&[1000, 0, 0, 0, 0, 0, 0, 0, 0], 3, 300, &KEUZES).unwrap();
        assert_eq!(a.advies_ms, 500);
    }
}

/// Bit-vlag op `pipe_num` die een key markeert als RELEASE-sample van die pijp
/// (opgenomen kerkakoestiek, afgespeeld bij note-off). Release-buffers reizen zo
/// mee door de bestaande preload-/background-load-/upgrade-mechanismen zonder
/// aparte maps; echte pipe_nums blijven er ver onder.
pub const RELEASE_PIPE_FLAG: u32 = 0x8000_0000;
/// Masker om van een release-pipe_num weer de kale pijp te maken: de vlag
/// (bit 31) plus de release-index (bits 24-30) van de MaxKeyPressTime-
/// varianten (0.7.26) én de tremulant-vlag (bit 30). Gebruik dit — niet alleen
/// de vlag — bij voicing-lookups.
pub const RELEASE_KEY_MASK: u32 = 0xFF00_0000;

/// Bit-vlag op `pipe_num` die een key markeert als TREMULANT-opname van die
/// pijp (GrandOrgue `IsTremulant=1`, Hauptwerk "tremmed"-laag, JM-Rec
/// `_trem`-map). Attack én release van de tremulantstand krijgen zo hun eigen
/// sleutel in dezelfde preload-/sample-/inflight-maps als de droge opname —
/// zonder aparte maps, en zonder dat een achtergrond-load van de ene stand die
/// van de andere overschrijft.
///
/// Bitindeling van `pipe_num` (samen met `RANK_MASK`/`RELEASE_KEY_MASK`):
///   bits 0-15  pijpindex binnen de stop (ODF-cap 1024 + 512)
///   bits 16-23 laagindex (gestapelde rank / microfoonperspectief)
///   bits 24-26 release-index van de MaxKeyPressTime-variant ((idx+1) << 24)
///   bit  30    tremulant-opname (deze vlag)
///   bit  31    release-sample van de pijp (`RELEASE_PIPE_FLAG`)
/// Bit 30 valt binnen `RELEASE_KEY_MASK`, dus `base_pipe()` en de
/// intonatie-/hertemper-sleutel (`& !RELEASE_KEY_MASK`) strippen hem vanzelf:
/// een tremulant-voice erft de voicing van zijn droge pijp.
pub const TREM_FLAG: u32 = 0x4000_0000;

/// Laagindex (gestapelde rank / microfoonperspectief, 0.7.38) in bits 16–23
/// van pipe_num; de pijpindex blijft in bits 0–15 (ODF-cap 1024 + 512). Alle
/// engine-maps (preloads, trem, releases, release_meta, odf_voicings,
/// inflight_loads) werken ongewijzigd per laagsleutel; alleen de NoteOn-
/// fan-out en de NoteOff-match kennen de lagen.
pub const RANK_SHIFT: u32 = 16;
pub const RANK_MASK: u32 = 0x00FF_0000;
/// Maximaal aantal lagen per stop (laag 0 + 15 extra); tevens het aantal
/// perspectief-gain-slots (slot 0 = geen perspectief, altijd 1.0).
pub const MAX_LAYERS: usize = 16;
/// Laadplan-default voor stops zonder lagen: alleen laag 0, slot 0.
static DEFAULT_LAYOUT: [(u8, u8); 1] = [(0, 0)];

/// Engine-sleutel van pijp `pipe_num` in laag `layer`.
#[inline]
pub fn layer_key(pipe_num: u32, layer: u8) -> u32 {
    debug_assert!(
        pipe_num & (RANK_MASK | RELEASE_KEY_MASK) == 0 && (layer as usize) < MAX_LAYERS,
        "layer_key: pipe_num {:#x} / laag {} buiten bereik", pipe_num, layer
    );
    pipe_num | ((layer as u32) << RANK_SHIFT)
}

/// Kale pijpindex (zonder laag- en release-bits) — voor de gebruikers-voicing
/// (VoicingPanel keyt op de kale pipe_num) en de NoteOff-match over lagen.
#[inline]
pub fn base_pipe(pipe_num: u32) -> u32 {
    pipe_num & !(RANK_MASK | RELEASE_KEY_MASK)
}

#[cfg(test)]
#[path = "audio_tests/glij_gain_tests.rs"]
mod glij_gain_tests;

#[cfg(test)]
#[path = "audio_tests/layer_key_tests.rs"]
mod layer_key_tests;

/// Harde bovengrens op het aantal gelijktijdige voices in het echte audiopad.
/// Dit is een vangnet tegen op hol geslagen groei (blijvende noten, koppel-
/// lussen, een tutti + release-staarten) — niet een muzikale limiet: bij een
/// normaal orgel blijf je er ruim onder. Zonder deze grens groeide de voice-Vec
/// onbeperkt en kon één zwaar akkoord de render-thread over de buffer-deadline
/// duwen → underruns → gekraak. Bij overschrijding wordt de zachtste voice
/// gestolen (voice-stealing). Gekoppeld aan de workspace-brede polyfonie-
/// constante zodat er maar één waarheid is.
pub const MAX_LIVE_VOICES: usize = vpo_audio::MAX_POLYPHONY;
/// Ondergrens van de instelbare kap.
pub const MIN_LIVE_VOICES: usize = 256;

/// Instelbare polyfonie-kap (Algemene instellingen → Audio-uitvoer). Proces-
/// breed zodat een audio-wissel (nieuwe AudioPlayer) hem automatisch overneemt;
/// de render-lus leest hem één keer per callback.
static POLYPHONY_TARGET: AtomicUsize = AtomicUsize::new(vpo_audio::DEFAULT_POLYPHONY);
pub fn set_polyphony_target(n: usize) {
    POLYPHONY_TARGET.store(n.clamp(MIN_LIVE_VOICES, MAX_LIVE_VOICES), Ordering::Relaxed);
}
pub fn polyphony_target() -> usize {
    POLYPHONY_TARGET.load(Ordering::Relaxed).clamp(MIN_LIVE_VOICES, MAX_LIVE_VOICES)
}

/// Alles wat de stemmenlus van één blok nodig heeft en wat binnen dat blok
/// niet verandert. Uitsluitend gedeelde verwijzingen, zodat dit straks zonder
/// kopie naar een werkerthread kan.
pub(crate) struct MengBlok<'a> {
    /// Aantal frames in dit blok.
    pub bn: usize,
    /// Per frame, per divisie: de drukafwijking van de wind (p - 1) uit
    /// pas 1, en de tremulantmodulatie.
    pub wind_dev: &'a [[f32; 32]],
    /// Independent source wind-compartment pressures; None for ordinary organs.
    pub project_wind_dev: Option<&'a [[f32; MAX_PROJECT_WIND_NODES]]>,
    pub trem_rate: &'a [[f64; 32]],
    pub trem_amp: &'a [[f32; 32]],
    /// Constant-power pan per divisie, één keer per callback voorgerekend.
    pub pan_cos: &'a [f32; 32],
    pub pan_sin: &'a [f32; 32],
    /// Pan-instelling per divisie (-1..1), voor de C/Cis-spreiding.
    pub div_pans: &'a [f32],
    /// C/Cis-lade-spreiding: globaal aan, per divisie in- of uitgeschakeld.
    pub ccis_on: bool,
    pub ccis_en: &'a [bool],
    pub ccis_strength: f32,
    pub ccis_falloff: f32,
    pub ccis_swap: bool,
    /// Globale toonhoogte-correctie (0.8.84): elke voice.rate wordt met deze
    /// factor vermenigvuldigd. Nul correctie = 1.0.
    pub pitch_offset_mul: f64,
    /// Lichte (lineaire) interpolatie i.p.v. 4-punts cubisch (0.9.30). Alleen
    /// gezet wanneer de render-belasting een piek nadert: dan is lineair ~2×
    /// lichter per stem en voorkomt het een underrun. Het kwaliteitsverschil is
    /// minuscuul en treedt alleen op tijdens die pieken (waar anders gekraak
    /// zou klinken); normaal spelen blijft volledig cubisch.
    pub licht: bool,
}

#[inline]
fn voice_wind_deviation(node: Option<usize>, block: &MengBlok<'_>, frame: usize, division: usize) -> f32 {
    match (node, block.project_wind_dev) {
        (Some(node), Some(pressures)) if node < MAX_PROJECT_WIND_NODES => pressures[frame][node],
        _ => block.wind_dev[frame][division],
    }
}

#[inline]
fn source_wind_voice(node: Option<usize>, block: &MengBlok<'_>) -> bool {
    node.is_some_and(|node| node < MAX_PROJECT_WIND_NODES) && block.project_wind_dev.is_some()
}

#[inline]
fn voice_wind_gain(deviation: f32, sensitivity: f32, source_wind: bool) -> f32 {
    // Existing voicing coefficients describe small pressure variations. Keep
    // their range bounded, while a genuinely drained source chest must stop
    // sounding. JM's low-pressure fade starts below 60% nominal pressure;
    // it is not a model of the source pipe's undisclosed speech threshold.
    if source_wind {
        (1.0 + sensitivity * deviation.max(-0.4)).max(0.25)
            * ((1.0 + deviation) / 0.6).clamp(0.0, 1.0)
    } else {
        (1.0 + sensitivity * deviation).max(0.25)
    }
}

/// De stemmenlus van één blok: elke stem leest zijn hele blok en telt op bij
/// de opteltabel van zijn divisie.
///
/// Losse functie sinds fase 3 van de meerkernige mengloop: `deel` is een
/// aaneengesloten stuk van de stemmenlijst en `doel_l`/`doel_r` de opteltabel
/// van dát stuk. Eén stuk geeft precies de oude lus; meerdere stukken kunnen
/// naast elkaar draaien omdat elk stuk alleen zijn eigen stemmen aanraakt en
/// alleen in zijn eigen tabel schrijft.
pub(crate) fn meng_stemmen_blok(
    deel: &mut [PlayingVoice],
    doel_l: &mut [[f32; 32]],
    doel_r: &mut [[f32; 32]],
    blok: &MengBlok<'_>,
) {
    // Mengkern per blok (0.9.32). Per stem eerst de toonhoogte- en
    // volumefactor per frame (wind/tremulant — dezelfde rekenstappen in
    // dezelfde volgorde als vroeger), dan het lezen van het hele blok met een
    // geometrie die één keer per blok bepaald wordt (`lees_blok`), en tot slot
    // optellen in de mengbus. Vroeger bepaalde `next_sample` per sample
    // opnieuw de bron, de looppunten, de lengtes en de crossfade-breedte: de
    // kern had 2,6x overhead boven de kale interpolatie. Bit-identiek aan de
    // oude route (`meng_stemmen_blok_oud`, zie de test ernaast).
    let bn_tot = blok.bn;
    let mut rates = [0.0f64; MAX_BLOK_FRAMES];
    let mut gains = [0.0f32; MAX_BLOK_FRAMES];
    let mut sl_buf = [0.0f32; MAX_BLOK_FRAMES];
    let mut sr_buf = [0.0f32; MAX_BLOK_FRAMES];
    let mut start = 0usize;
    // Per bus een aaneengesloten blok: zo kan de compiler het optellen met SIMD doen.
    // Alleen gebruikte bussen worden ingelezen en teruggeschreven.
    let mut vlak_l = [[0.0f32; MAX_BLOK_FRAMES]; 32];
    let mut vlak_r = [[0.0f32; MAX_BLOK_FRAMES]; 32];
    while start < bn_tot {
        let mut gebruikt = 0u32;
        let bn = (bn_tot - start).min(MAX_BLOK_FRAMES);
        for voice in deel.iter_mut() {
            let div_idx = voice.c_div;
            let in_range = div_idx < 32;
            let bus_idx = if voice.c_bus < 32 { voice.c_bus } else { div_idx };
            let base_rate = voice.rate;
            let pitch_mul = voice.c_pitch_mul;
            let use_lfo = voice.c_use_lfo_trem;
            let (trem_eigen, tka, tkp) = (voice.c_trem_eigen, voice.c_trem_ka, voice.c_trem_kp as f64);
            let vgain = voice.c_voicing_gain;
            let kp = voice.c_kp;
            let kg = voice.c_kg;
            let dev_a = voice.c_dev_a;
            let mut dev_cur = voice.c_dev_cur;
            let source_wind = source_wind_voice(voice.c_project_wind_node, blok);
            let wind_aan = in_range && (source_wind || kp != 0.0 || kg != 0.0);
            let (pan_cos, pan_sin) = if in_range && blok.ccis_on
                && blok.ccis_en.get(div_idx).copied().unwrap_or(false)
            {
                let n = voice.midi_note as f32;
                let norm = ((n - 36.0) / 60.0).clamp(0.0, 1.0);
                let pitch_factor = (1.0 - blok.ccis_falloff * norm).clamp(0.0, 1.0);
                let sep = (blok.ccis_strength * pitch_factor).clamp(0.0, 0.95);
                let mut side = if voice.midi_note % 2 == 0 { -1.0 } else { 1.0 };
                if blok.ccis_swap { side = -side; }
                let note_pan = side * sep;
                let base_pan = blok.div_pans.get(div_idx).copied().unwrap_or(0.0);
                let total_pan = (base_pan + note_pan).clamp(-1.0, 1.0);
                let angle = (total_pan + 1.0) * 0.25 * std::f32::consts::PI;
                (angle.cos(), angle.sin())
            } else if in_range {
                (blok.pan_cos[div_idx], blok.pan_sin[div_idx])
            } else {
                (0.0, 0.0)
            };
            let po_mul = blok.pitch_offset_mul;

            // Pas 1: afspeelsnelheid en volume per frame.
            for k in 0..bn {
                let f = start + k;
                let mut eff_rate = base_rate * pitch_mul * po_mul;
                let mut g = vgain;
                if in_range {
                    if wind_aan {
                        dev_cur += dev_a * (voice_wind_deviation(voice.c_project_wind_node, blok, f, div_idx) - dev_cur);
                        let pitch_dev = if source_wind { dev_cur.max(-0.4) } else { dev_cur };
                        eff_rate *= (1.0 + kp * pitch_dev) as f64;
                        g *= voice_wind_gain(dev_cur, kg, source_wind);
                    }
                    if use_lfo {
                        if trem_eigen {
                            eff_rate *= 1.0 + (blok.trem_rate[f][div_idx] - 1.0) * tkp;
                        } else {
                            eff_rate *= blok.trem_rate[f][div_idx];
                        }
                    }
                }
                if in_range && use_lfo {
                    if trem_eigen {
                        g *= 1.0 + (blok.trem_amp[f][div_idx] - 1.0) * tka;
                    } else {
                        g *= blok.trem_amp[f][div_idx];
                    }
                }
                rates[k] = eff_rate;
                gains[k] = g;
            }
            voice.c_dev_cur = dev_cur;

            // Pas 2: het blok lezen.
            match voice.lees_geom() {
                Some(geom) => voice.lees_blok(&geom, &rates[..bn], &mut sl_buf[..bn], &mut sr_buf[..bn], blok.licht),
                None => {
                    for k in 0..bn {
                        voice.rate = rates[k];
                        let (a, b) = voice.next_sample(blok.licht);
                        voice.rate = base_rate;
                        sl_buf[k] = a;
                        sr_buf[k] = b;
                    }
                }
            }

            // Pas 3: optellen in de mengbus.
            if !in_range { continue; }
            let (vl, vr) = (&mut vlak_l[bus_idx], &mut vlak_r[bus_idx]);
            if gebruikt & (1 << bus_idx) == 0 {
                gebruikt |= 1 << bus_idx;
                for k in 0..bn { vl[k] = doel_l[start + k][bus_idx]; vr[k] = doel_r[start + k][bus_idx]; }
            }
            for ((d, &s), &g) in vl[..bn].iter_mut().zip(&sl_buf[..bn]).zip(&gains[..bn]) { *d += (s * g) * pan_cos; }
            for ((d, &s), &g) in vr[..bn].iter_mut().zip(&sr_buf[..bn]).zip(&gains[..bn]) { *d += (s * g) * pan_sin; }
        }
        for b in 0..32 {
            if gebruikt & (1 << b) != 0 {
                for k in 0..bn { doel_l[start + k][b] = vlak_l[b][k]; doel_r[start + k][b] = vlak_r[b][k]; }
            }
        }
        start += bn;
    }
}

/// Vooraf gereserveerde capaciteit (0.9.32). De stemmenlijst en de map met
/// volledige samples begonnen leeg en groeiden door verdubbeling OP DE
/// AUDIO-THREAD: bij het eerste zware akkoord na het laden van een orgel
/// gebeurden in één callback meerdere herallocaties met een kopie van alle
/// stemmen (honderden KB, nieuwe geheugenpagina's) — gemeten als één enorme
/// stemstart-piek (80-140% van de buffertijd). Nu één keer vooraf.
const SAMPLES_RESERVE: usize = 8192;
fn stemmen_reserve() -> usize {
    (polyphony_target() + 512).max(2048)
}
fn lege_stemmenlijst() -> Vec<PlayingVoice> {
    Vec::with_capacity(stemmen_reserve())
}
fn lege_samplesmap() -> HashMap<(u32, u32), SampleRef> {
    HashMap::with_capacity(SAMPLES_RESERVE)
}

/// Lege, vooraf gereserveerde opslag voor het volgende orgel (D1): de laadthread maakt hem en stuurt hem in de
/// orgelwissel-bundel mee vóór `RegisterPreloadBuffers`, zodat de callback bij de wissel niets hoeft aan te vragen.
pub struct VerseOpslag {
    samples: HashMap<(u32, u32), SampleRef>,
    stemmen: Vec<PlayingVoice>,
}

impl VerseOpslag {
    /// `pijpsleutels`: aantal startbuffers van het nieuwe orgel; elk kan een volledige opname krijgen, dus de
    /// samples-kaart krijgt (minstens) zoveel plaats en groeit daarna niet meer in de callback.
    pub fn nieuw(pijpsleutels: usize) -> Box<Self> {
        Box::new(VerseOpslag {
            samples: HashMap::with_capacity(pijpsleutels.max(SAMPLES_RESERVE)),
            stemmen: lege_stemmenlijst(),
        })
    }
}

impl std::fmt::Debug for VerseOpslag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VerseOpslag({} samples, {} stemmen gereserveerd)", self.samples.capacity(), self.stemmen.capacity())
    }
}

impl Clone for VerseOpslag {
    /// Een kloon is gewoon nieuwe lege opslag (de inhoud is altijd leeg).
    fn clone(&self) -> Self {
        VerseOpslag { samples: lege_samplesmap(), stemmen: lege_stemmenlijst() }
    }
}

/// Grootste blok dat de mengkern in één keer verwerkt (frames); de stack-
/// buffers in `meng_stemmen_blok` zijn zo groot. Grotere blokken worden in
/// stukken van deze maat gedaan.
pub(crate) const MAX_BLOK_FRAMES: usize = 256;

/// De mengkern van vóór 0.9.32 (per sample `next_sample`), alleen nog als
/// referentie in de equivalentietest.
#[cfg(test)]
pub(crate) fn meng_stemmen_blok_oud(
    deel: &mut [PlayingVoice],
    doel_l: &mut [[f32; 32]],
    doel_r: &mut [[f32; 32]],
    blok: &MengBlok<'_>,
) {
    let bn = blok.bn;
    for voice in deel.iter_mut() {
        let div_idx = voice.c_div;
        let in_range = div_idx < 32;
        // Som naar de mengbus (kastbus of divisie); pan/wind/trem blijven
        // van de divisie.
        let bus_idx = if voice.c_bus < 32 { voice.c_bus } else { div_idx };
        // Effectieve afspeel-rate = basis (samplerate-correctie) ×
        // gecachte temperament+voicing-pitch × per-sample wind/trem.
        // next_sample() leest self.rate; we zetten hem per frame en
        // herstellen daarna de basis (anders compoundeert de detune).
        let base_rate = voice.rate;
        let pitch_mul = voice.c_pitch_mul;
        let use_lfo = voice.c_use_lfo_trem;
        let (trem_eigen, tka, tkp) = (voice.c_trem_eigen, voice.c_trem_ka, voice.c_trem_kp as f64);
        let vgain = voice.c_voicing_gain;
        // Wind per stem (0.7.51): de stem volgt de drukafwijking van zijn
        // divisie met zijn eigen traagheid en reageert met zijn eigen
        // gevoeligheid (fluit veel, prestant minder, tongwerk alleen in
        // kracht). Een losgelaten pijp en zijn release-staart hebben dev_a 0:
        // ze houden de afwijking van het moment van loslaten vast.
        let kp = voice.c_kp;
        let kg = voice.c_kg;
        let dev_a = voice.c_dev_a;
        let mut dev_cur = voice.c_dev_cur;
        let source_wind = source_wind_voice(voice.c_project_wind_node, blok);
        let wind_aan = in_range && (source_wind || kp != 0.0 || kg != 0.0);
        // Panning: per stem één keer per blok. Standaard de per-callback
        // voorgerekende constant-power cos/sin van de divisie; met C/Cis-
        // lade-spreiding wijkt de pan per noot af (even MIDI-noten naar
        // de ene kant, oneven naar de andere, sterkst bij de laagste
        // pijpen) — noot en instellingen zijn constant binnen de callback.
        let (pan_cos, pan_sin) = if in_range && blok.ccis_on
            && blok.ccis_en.get(div_idx).copied().unwrap_or(false)
        {
            let n = voice.midi_note as f32;
            let norm = ((n - 36.0) / 60.0).clamp(0.0, 1.0); // 0 bij C groot, 1 bij de hoogste toets
            let pitch_factor = (1.0 - blok.ccis_falloff * norm).clamp(0.0, 1.0);
            let sep = (blok.ccis_strength * pitch_factor).clamp(0.0, 0.95);
            let mut side = if voice.midi_note % 2 == 0 { -1.0 } else { 1.0 };
            if blok.ccis_swap { side = -side; }
            let note_pan = side * sep;
            let base_pan = blok.div_pans.get(div_idx).copied().unwrap_or(0.0);
            let total_pan = (base_pan + note_pan).clamp(-1.0, 1.0);
            let angle = (total_pan + 1.0) * 0.25 * std::f32::consts::PI;
            (angle.cos(), angle.sin())
        } else if in_range {
            (blok.pan_cos[div_idx], blok.pan_sin[div_idx])
        } else {
            (0.0, 0.0)
        };
        let po_mul = blok.pitch_offset_mul;
        for f in 0..bn {
            let mut eff_rate = base_rate * pitch_mul * po_mul;
            let mut g = vgain;
            if in_range {
                if wind_aan {
                    // De pijp als resonator: één one-pole per stem volgt
                    // de druk met tau ~ 8 perioden (bas traag, discant
                    // snel). Toonhoogte en sterkte eerste-orde in de
                    // afwijking: twee FMA's, geen powf per stem per frame.
                    dev_cur += dev_a * (voice_wind_deviation(voice.c_project_wind_node, blok, f, div_idx) - dev_cur);
                    let pitch_dev = if source_wind { dev_cur.max(-0.4) } else { dev_cur };
                    eff_rate *= (1.0 + kp * pitch_dev) as f64;
                    g *= voice_wind_gain(dev_cur, kg, source_wind);
                }
                if use_lfo {
                    if trem_eigen {
                        eff_rate *= 1.0 + (blok.trem_rate[f][div_idx] - 1.0) * tkp;
                    } else {
                        eff_rate *= blok.trem_rate[f][div_idx];
                    }
                }
            }
            voice.rate = eff_rate;
            let (sl, sr) = voice.next_sample(blok.licht);
            voice.rate = base_rate;

            // Volume = gecachte voicing-gain × wind × per-sample trem-amplitude.
            if in_range && use_lfo {
                if trem_eigen {
                    g *= 1.0 + (blok.trem_amp[f][div_idx] - 1.0) * tka;
                } else {
                    g *= blok.trem_amp[f][div_idx];
                }
            }
            // Mono: sl == sr → exact het oude pad. Stereo: L en R
            // gescheiden, met dezelfde pan-gewichten (pan werkt dan als
            // balans; op pan 0 blijft het niveau gelijk aan mono-sets).
            let contribution_l = sl * g;
            let contribution_r = sr * g;
            if !in_range { continue; }
            doel_l[f][bus_idx] += contribution_l * pan_cos;
            doel_r[f][bus_idx] += contribution_r * pan_sin;
        }
        voice.c_dev_cur = dev_cur;
    }
}

/// Eén stap van het glijdende hoofdvolume (0.7.65): `nu` schuift met
/// factor `k` per frame op naar `doel`. Zodra het verschil verwaarloosbaar is
/// staat hij precies op het doel, zodat een stilstaand volume identiek klinkt
/// aan zonder glijden.
#[inline]
pub(crate) fn glij_gain(nu: &mut f32, doel: f32, k: f32) -> f32 {
    if *nu != doel {
        let volgende = *nu + (doel - *nu) * k;
        // Op het doel zetten als het verschil verwaarloosbaar is (1e-5 is
        // -0,0001 dB), of als de stap kleiner wordt dan wat een f32 rond deze
        // waarde nog kan uitdrukken: dan zou hij er net onder blijven hangen.
        *nu = if volgende == *nu || (doel - volgende).abs() < 1e-5 { doel } else { volgende };
    }
    *nu
}

/// Telt de deel-opteltabellen van de stukken 1.. op bij die van stuk 0.
///
/// Losse functie omdat dit het enige stuk nieuwe rekenwerk is dat het verdelen
/// met zich meebrengt, en omdat de volgorde ertoe doet: drijvende-kommasommen
/// zijn niet associatief, dus de stukken worden altijd in dezelfde volgorde
/// opgeteld (0, dan 1, dan 2, …). Daardoor is het resultaat bij een gelijk
/// aantal stukken reproduceerbaar — het verschilt wél in de laatste decimaal
/// van de som op één stuk.
///
/// `n_div` is het aantal divisies dat dit orgel echt heeft; de tabellen zijn
/// altijd 32 breed, maar de rest is nul en hoeft niet aangeraakt.
#[inline]
pub(crate) fn reduceer_deeltabellen(
    doel_l: &mut [[f32; 32]],
    doel_r: &mut [[f32; 32]],
    delen_l: &[Vec<[f32; 32]>],
    delen_r: &[Vec<[f32; 32]>],
    stukken: usize,
    n_div: usize,
    bn: usize,
) {
    let n_div = n_div.min(32);
    for k in 0..stukken.saturating_sub(1) {
        let (pl, pr) = (&delen_l[k], &delen_r[k]);
        for f in 0..bn {
            for d in 0..n_div {
                doel_l[f][d] += pl[f][d];
                doel_r[f][d] += pr[f][d];
            }
        }
    }
}

/// Hoogste aantal stukken waarin de mengloop zijn stemmen verdeelt. Elk stuk
/// heeft een eigen opteltabel; zie `MENG_STUKKEN`.
pub const MAX_MENG_STUKKEN: usize = 8;

/// In hoeveel stukken de stemmen van een blok verdeeld worden (fase 2 van de
/// meerkernige mengloop). 1 = precies het oude gedrag: één opteltabel, geen
/// reductie, bit-identiek resultaat.
///
/// Vanaf 2 krijgt elk stuk zijn eigen opteltabel die daarna in vaste volgorde
/// wordt opgeteld. In fase 2 gebeurt dat nog gewoon achter elkaar op de
/// audiothread — de structuur is dan klaar, en het verschil in optelvolgorde
/// (drijvende komma is niet associatief) is los te beoordelen vóórdat er een
/// thread bij komt.
static MENG_STUKKEN: AtomicUsize = AtomicUsize::new(1);

/// De werkerspool. Proces-breed en gekoppeld aan de INSTELLING, niet aan de
/// audiostream: zo hoeft een audiowissel geen threads op te ruimen en aan te
/// maken (dat was in het plan nog wel zo bedacht, maar een pool die de wissel
/// overleeft is eenvoudiger én veiliger — er bestaat er altijd precies één).
/// Staat de instelling op 1, dan bevat de pool nul threads.
static MENGPOOL: parking_lot::RwLock<Option<std::sync::Arc<crate::mengpool::MengPool>>> =
    parking_lot::RwLock::new(None);

/// De pool voor deze callback, of None zolang hij herbouwd wordt. `try_read`
/// omdat de audiothread nooit mag blokkeren: lukt het niet, dan mengt deze
/// callback op één kern — hoogstens een paar milliseconden lang.
pub(crate) fn mengpool() -> Option<std::sync::Arc<crate::mengpool::MengPool>> {
    MENGPOOL.try_read().and_then(|p| p.clone())
}

pub fn set_meng_stukken(n: usize) {
    let n = n.clamp(1, MAX_MENG_STUKKEN);
    let vorig = MENG_STUKKEN.swap(n, Ordering::Relaxed);
    if vorig == n && MENGPOOL.read().is_some() {
        return;
    }
    bouw_mengpool(n);
}

/// Bouwt de pool opnieuw met de huidige instelling, ook als het aantal niet
/// veranderde. Nodig als de realtime-prioriteit wisselt: die wordt door elke
/// werker bij zijn start gezet.
pub fn herbouw_mengpool() {
    bouw_mengpool(meng_stukken());
}

fn bouw_mengpool(n: usize) {
    // Pool opnieuw bouwen met n-1 werkers. De audiothread valt in dat korte
    // venster terug op één kern (mengpool() geeft dan None of de oude pool).
    let nieuw = std::sync::Arc::new(crate::mengpool::MengPool::nieuw(n.saturating_sub(1)));
    let oud = MENGPOOL.write().replace(nieuw);

    // De oude pool moet HIER opgeruimd worden, niet op de audiothread: zijn
    // Drop joint de werkerthreads, en dat kan milliseconden duren — in een
    // audio-callback is dat een onderbreking. De callback houdt zijn kopie
    // hooguit één callback vast, dus we wachten tot wij de laatste eigenaar
    // zijn en laten hem dan pas los.
    if let Some(oud) = oud {
        let t0 = std::time::Instant::now();
        while std::sync::Arc::strong_count(&oud) > 1
            && t0.elapsed() < std::time::Duration::from_secs(2)
        {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        if std::sync::Arc::strong_count(&oud) > 1 {
            tracing::warn!("Mengloop: oude pool nog in gebruik na 2 s — opruimen uitgesteld");
        }
        drop(oud);
    }
    tracing::info!("Mengloop: {} stuk(ken), {} werkerthread(s)", n, n.saturating_sub(1));
}

pub fn meng_stukken() -> usize {
    MENG_STUKKEN.load(Ordering::Relaxed).clamp(1, MAX_MENG_STUKKEN)
}

/// Onder dit aantal klinkende stemmen blijft de mengloop op één stuk: de
/// reductie (en straks de barrière) kost dan meer dan het verdelen oplevert.
/// Wordt in fase 1 gemeten en zo nodig bijgesteld.
pub const MENG_DREMPEL_STEMMEN: usize = 64;

/// Testsignaal voor het opzoeken van luidsprekers (0.7.47). Wie zes of acht
/// kanalen aansluit weet daarna nog niet welke stekker in welke kast zit; dit
/// stuurt een herkenbaar signaal naar precies één uitgang. Proces-breed en
/// atomair, zodat de knop meteen werkt en een audio-wissel hem overneemt.
///
/// Codering: 0 = uit; anders `(kanaal + 1) | (soort << 16)`.
/// Soort 0 = roze ruis (de standaard om luidsprekers uit te zoeken: breedbandig
/// en niet schel), soort 1 = sinus 440 Hz (voor het natrekken van een kanaal op
/// een meetapparaat).
static TEST_SIGNAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Niveau van het testsignaal als f32-bits (piek, 0..1).
static TEST_SIGNAL_GAIN: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0);
/// Frequentie (f32-bits) van de sinus dóór de EQ-keten (soort 2, 0.7.78);
/// standaard 1 kHz (0x447A0000).
static TEST_SIGNAL_FREQ: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0x447A_0000);

pub fn set_test_signal_freq(freq: f32) {
    TEST_SIGNAL_FREQ.store(freq.clamp(10.0, 20_000.0).to_bits(), Ordering::Relaxed);
}

pub fn test_signal_freq() -> f32 {
    f32::from_bits(TEST_SIGNAL_FREQ.load(Ordering::Relaxed))
}

/// Zet het testsignaal aan op `channel` of uit (`None`). `gain` is een piek
/// 0..1; de render-lus klemt hem nog een keer.
pub fn set_test_signal(channel: Option<u8>, kind: u8, gain: f32) {
    match channel {
        Some(ch) => {
            TEST_SIGNAL_GAIN.store(gain.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
            // Soort 2 (0.7.78) = sinus dóór de EQ-keten, zie de frame-lus.
            TEST_SIGNAL.store((ch as u32 + 1) | ((kind.min(2) as u32) << 16), Ordering::Relaxed);
        }
        None => TEST_SIGNAL.store(0, Ordering::Relaxed),
    }
}

/// (kanaal, soort, piekniveau) van het lopende testsignaal, of None.
pub fn test_signal() -> Option<(u8, u8, f32)> {
    let v = TEST_SIGNAL.load(Ordering::Relaxed);
    if v == 0 { return None; }
    let ch = ((v & 0xFFFF) - 1) as u8;
    let kind = ((v >> 16) & 0xFF) as u8;
    let gain = f32::from_bits(TEST_SIGNAL_GAIN.load(Ordering::Relaxed)).clamp(0.0, 1.0);
    Some((ch, kind, gain))
}

/// Roze-ruisgenerator (Paul Kellett, 3-polige benadering) plus een sinusfase.
/// Klein genoeg om op de audio-thread te draaien zonder allocatie.
#[derive(Default)]
pub(crate) struct Testsignaal {
    rng: u32,
    b0: f32,
    b1: f32,
    b2: f32,
    fase: f32,
}

impl Testsignaal {
    pub(crate) fn nieuw() -> Self {
        Testsignaal { rng: 0x2545_F491, ..Default::default() }
    }

    /// Sinus op `freq` Hz (soort 2: opgeteld vóór de EQ-keten, 0.7.78).
    pub(crate) fn sinus(&mut self, freq: f32, sample_rate: u32) -> f32 {
        let stap = freq * std::f32::consts::TAU / sample_rate.max(1) as f32;
        self.fase += stap;
        if self.fase >= std::f32::consts::TAU { self.fase -= std::f32::consts::TAU; }
        self.fase.sin()
    }

    /// Eén sample. `kind` 0 = roze ruis, 1 = sinus 440 Hz.
    pub(crate) fn sample(&mut self, kind: u8, sample_rate: u32) -> f32 {
        if kind == 1 {
            let stap = 440.0 * std::f32::consts::TAU / sample_rate.max(1) as f32;
            self.fase += stap;
            if self.fase >= std::f32::consts::TAU { self.fase -= std::f32::consts::TAU; }
            return self.fase.sin();
        }
        // xorshift32 → wit in -1..1
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        let wit = (self.rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
        self.b0 = 0.99765 * self.b0 + wit * 0.0990460;
        self.b1 = 0.96300 * self.b1 + wit * 0.2965164;
        self.b2 = 0.57000 * self.b2 + wit * 1.0526913;
        // Deler: houdt de piek van de som ruwweg binnen ±1.
        (self.b0 + self.b1 + self.b2 + wit * 0.1848) * 0.2
    }
}

/// Belasting van de render-thread: rendertijd / beschikbare buffertijd, als
/// promille (EMA en piek over de laatste seconden). Boven ~800‰ dreigen
/// underruns — de UI toont dit naast het stemmenaantal zodat de gebruiker de
/// kap bewust kan kiezen.
static RENDER_LOAD_PM: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Paniekvlag (0.7.74): gezet door `AppState::paniek`, gelezen bovenaan de
/// eerstvolgende callback → alle stemmen los en de wachtende notencommando's
/// weg. Omzeilt de commando-wachtrij (die bij tutti seconden achter kan lopen).
pub static PANIEK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static RENDER_PEAK_PM: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn render_load() -> (f32, f32) {
    (RENDER_LOAD_PM.load(Ordering::Relaxed) as f32 / 1000.0,
     RENDER_PEAK_PM.load(Ordering::Relaxed) as f32 / 1000.0)
}

/// Cumulatief aantal callbacks dat over 80 % van zijn buffertijd ging, sinds het
/// starten van de stream (nooit gereset). Stond eerder alleen als closure-lokale
/// teller in de warn-tekst en was daardoor niet meetbaar; nu leest de status
/// (UI + test-API) hem uit, zodat "hapert het?" een getal wordt in plaats van een
/// gevoel: neemt hij toe tijdens een crescendo-sweep, dan is de buffer te klein.
static RENDER_OVERLOAD_COUNT: AtomicU64 = AtomicU64::new(0);
pub fn render_overload_count() -> u64 {
    RENDER_OVERLOAD_COUNT.load(Ordering::Relaxed)
}

/// Aantal callbacks dat op lichte (lineaire) interpolatie overschakelde omdat
/// de vorige callback de 80%-grens overschreed (0.9.30). Een maat voor hoe vaak
/// de dynamische ontlasting ingrijpt; zichtbaar in het log en de test-API.
static LICHT_INTERP_CALLBACKS: AtomicU64 = AtomicU64::new(0);
pub fn licht_interp_callbacks() -> u64 {
    LICHT_INTERP_CALLBACKS.load(Ordering::Relaxed)
}

/// Aantal callbacks met minstens één klinkende stem (C4): de noemer bij
/// `LICHT_INTERP_CALLBACKS`. Zonder stemmen schakelt de ontlasting nooit in,
/// dus stille callbacks zouden het aandeel kunstmatig laag maken.
static INTERP_CALLBACKS_MET_STEMMEN: AtomicU64 = AtomicU64::new(0);
pub fn callbacks_met_stemmen() -> u64 {
    INTERP_CALLBACKS_MET_STEMMEN.load(Ordering::Relaxed)
}

/// Tijdstip (ms sinds het eerste gebruik, plus 1; 0 = nooit) van de laatste
/// callback op lichte interpolatie. Voor de melding in de statusbalk (C4): een
/// momentopname per poll zou knipperen, dit blijft een paar seconden staan.
static LICHT_LAATSTE_MS: AtomicU64 = AtomicU64::new(0);
static LICHT_EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Milliseconden sinds het eerste gebruik, plus 1 zodat 0 "nooit" blijft.
fn licht_ms_nu() -> u64 {
    LICHT_EPOCH.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1
}

/// Hoe lang de melding blijft staan na de laatste lichte callback.
const LICHT_MELDING_MS: u64 = 2000;

/// Was de lichte interpolatie in de laatste seconden nog actief? Zuiver, voor
/// de test.
fn licht_recent(laatste: u64, nu: u64) -> bool {
    laatste != 0 && nu.saturating_sub(laatste) < LICHT_MELDING_MS
}

/// Heeft de dynamische ontlasting (0.9.30) in de laatste twee seconden
/// ingegrepen? Dan klinkt het orgel tijdelijk met lineaire in plaats van
/// kubische interpolatie.
pub fn licht_interp_actief() -> bool {
    licht_recent(LICHT_LAATSTE_MS.load(Ordering::Relaxed), licht_ms_nu())
}

#[cfg(test)]
#[path = "audio_tests/licht_melding_tests.rs"]
mod licht_melding_tests;

/// Segmenttijden van de hele callback, in tienduizendsten van de buffertijd
/// (10.000 = 100%). De passen in `RENDER_PASS_PM` dekken alleen de bloklus; een
/// groot deel van de callback (stemstarts, laden, voorrekenen, opruimen) bleef
/// daardoor onzichtbaar. Segmenten: 0 laden/opruimwachtrij, 1 commando's
/// (stemstarts en -stops), 2 voorrekenen per stem, 3 mengen+keten (bloklus),
/// 4 afronden (uitgeklonken stemmen weg, meters).
pub const SEG_NAMEN: [&str; 5] = ["laden", "commandos", "voorrekenen", "mengen", "afronden"];
static SEG_EMA: [AtomicU32; 5] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
static SEG_PIEK: [AtomicU32; 5] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
/// De zwaarste callback sinds de laatste uitlezing: totaal, per segment, het
/// aantal stemmen en het aantal stemstarts in die callback.
static SLECHTSTE_TOTAAL: AtomicU32 = AtomicU32::new(0);
static SLECHTSTE_SEG: [AtomicU32; 5] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
static SLECHTSTE_STEMMEN: AtomicU32 = AtomicU32::new(0);
static SLECHTSTE_STARTS: AtomicU32 = AtomicU32::new(0);
static SLECHTSTE_CMDS: AtomicU32 = AtomicU32::new(0);

/// Deelsegmenten van het voorreken-segment van de zwaarste callback, in
/// nanoseconden (`ld_aantal` is een aantal). Tot D1 fase 4 stonden hier ook de
/// wachttijden per lock; de callback neemt geen locks meer.
pub const DEELSEG_NAMEN: [&str; 11] = [
    "voorrekenlus", "voor_locks",
    "galm_overgang", "laadverzoeken", "stemmenlus", "wind_na", "rest_na",
    "ld_filter", "ld_sort", "ld_verstuur", "ld_aantal",
];
static SLECHTSTE_LOCK: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];

/// Lock-wachttijden (ns) van de zwaarste callback sinds de vorige uitlezing.
pub fn neem_slechtste_deelsegmenten() -> [u64; 11] {
    let mut uit = [0u64; 11];
    for i in 0..11 { uit[i] = SLECHTSTE_LOCK[i].swap(0, Ordering::Relaxed); }
    uit
}

/// (gemiddelde, piek) per segment als fractie van de buffertijd.
pub fn callback_segmenten() -> [(f32, f32); 5] {
    let mut uit = [(0.0f32, 0.0f32); 5];
    for i in 0..5 {
        uit[i] = (SEG_EMA[i].load(Ordering::Relaxed) as f32 / 10_000.0,
                  SEG_PIEK[i].load(Ordering::Relaxed) as f32 / 10_000.0);
    }
    uit
}

/// De zwaarste callback sinds de vorige aanroep, daarna gewist:
/// (totaal, segmenten, stemmen, stemstarts, commando's), fracties van de buffertijd.
pub fn neem_slechtste_callback() -> (f32, [f32; 5], u32, u32, u32) {
    let totaal = SLECHTSTE_TOTAAL.swap(0, Ordering::Relaxed) as f32 / 10_000.0;
    let mut seg = [0.0f32; 5];
    for i in 0..5 { seg[i] = SLECHTSTE_SEG[i].swap(0, Ordering::Relaxed) as f32 / 10_000.0; }
    (totaal, seg,
     SLECHTSTE_STEMMEN.swap(0, Ordering::Relaxed),
     SLECHTSTE_STARTS.swap(0, Ordering::Relaxed),
     SLECHTSTE_CMDS.swap(0, Ordering::Relaxed))
}

/// Rendertijd per pas van de mengloop, in tienduizendsten van de buffertijd
/// (EMA over 16 callbacks) — fase 1 van de meerkernige mengloop.
///
/// Fijner dan de totale belastingsmeter (promille), omdat juist de goedkope
/// passen interessant zijn: de reductie van de deeltabellen kost op deze
/// machine minder dan een promille en zou anders altijd als 0 verschijnen.
///
/// De mengloop werkt in blokken met drie passen: (1) wind en tremulant per
/// frame, (2) de stemmen, (3) zwelkast/routering/galm/EQ/limiter per frame.
/// Alleen pas 2 is parallel te maken, dus de verhouding bepaalt wat dat
/// maximaal kan opleveren. Pas 4 is de reductie van de deel-opteltabellen
/// (fase 2); die is de prijs van het parallelliseren.
///
/// De meting kost zes kloklezingen per blok (~300 ns) en staat daarom altijd
/// aan: op een buffer van 10 ms is dat 0,003 %.
static RENDER_PASS_PM: [std::sync::atomic::AtomicU32; 4] = [
    std::sync::atomic::AtomicU32::new(0),
    std::sync::atomic::AtomicU32::new(0),
    std::sync::atomic::AtomicU32::new(0),
    std::sync::atomic::AtomicU32::new(0),
];

/// (wind/tremulant, stemmen, keten, reductie) als fractie van de buffertijd.
pub fn render_pass_load() -> (f32, f32, f32, f32) {
    let v = |i: usize| RENDER_PASS_PM[i].load(Ordering::Relaxed) as f32 / 10_000.0;
    (v(0), v(1), v(2), v(3))
}

/// Actuele winddruk per windgroep, in tienduizendsten (10.000 = volle druk).
/// Alleen om in het scherm te laten zien dát het windmodel werkt: de klacht
/// "ik merk er nauwelijks iets van" was niet te beantwoorden zonder meter.
/// Eén relaxte store per groep per blok van 256 frames, dus ~190 stores per
/// seconde per groep.
static WIND_DRUK_PM: [std::sync::atomic::AtomicU32; 32] = {
    #[allow(clippy::declare_interior_mutable_const)]
    const NUL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(10_000);
    [NUL; 32]
};

/// Ladedruk per divisie (tienduizendsten), de vastgehouden dip ervan (een
/// schrik van 50-150 ms valt anders tussen twee schermverversingen) en het
/// gewogen verbruik per groep (honderdsten van een 8'-C-eenheid).
static WIND_LADE_PM: [std::sync::atomic::AtomicU32; 32] = {
    #[allow(clippy::declare_interior_mutable_const)]
    const NUL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(10_000);
    [NUL; 32]
};
static WIND_DIP_PM: [std::sync::atomic::AtomicU32; 32] = {
    #[allow(clippy::declare_interior_mutable_const)]
    const NUL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(10_000);
    [NUL; 32]
};
static WIND_Q_PM: [std::sync::atomic::AtomicU32; 32] = {
    #[allow(clippy::declare_interior_mutable_const)]
    const NUL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    [NUL; 32]
};

/// Ladedruk per divisie als fractie (1.0 = rustdruk).
pub fn wind_laden() -> Vec<f32> {
    (0..32).map(|i| WIND_LADE_PM[i].load(Ordering::Relaxed) as f32 / 10_000.0).collect()
}

/// Vastgehouden laagste ladedruk per divisie (fractie).
pub fn wind_dips() -> Vec<f32> {
    (0..32).map(|i| WIND_DIP_PM[i].load(Ordering::Relaxed) as f32 / 10_000.0).collect()
}

/// Gewogen windverbruik per groep in 8'-C-eenheden.
pub fn wind_verbruik() -> Vec<f32> {
    (0..32).map(|i| WIND_Q_PM[i].load(Ordering::Relaxed) as f32 / 100.0).collect()
}

/// Klinkende pijpen per windgroep (dezelfde telling die de inzakking bepaalt).
/// Naast de drukmeter maakt dit in het scherm zichtbaar wáárom de wind zakt.
static WIND_STEMMEN: [std::sync::atomic::AtomicU32; 32] = {
    #[allow(clippy::declare_interior_mutable_const)]
    const NUL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    [NUL; 32]
};

/// Winddruk per windgroep als fractie (1.0 = volle druk).
pub fn wind_drukken() -> Vec<f32> {
    (0..32).map(|i| WIND_DRUK_PM[i].load(Ordering::Relaxed) as f32 / 10_000.0).collect()
}

/// Klinkende pijpen per windgroep.
pub fn wind_stemmen() -> Vec<u32> {
    (0..32).map(|i| WIND_STEMMEN[i].load(Ordering::Relaxed)).collect()
}

/// Framegrootte van de laatste audio-callback (0 vóór de eerste callback).
/// Onafhankelijk van de gevráágde buffer: houdt de driver zijn eigen paneel-
/// instelling aan ("Requested buffer … not honored"), dan is buffer_frames in
/// de status 0 terwijl hier het echte getal staat — het bufferadvies in de UI
/// kijkt hiernaar (0.7.43).
static RENDER_FRAMES_NOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Nagalm inkorten: de uitklank van een losgelaten pijp (de loslaat-opname met de galm van de ruimte)
/// dooft binnen dit aantal milliseconden uit. 0 = uit: de opname speelt zoals hij is. Per orgel.
static UITKLANK_MS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub const UITKLANK_MS_MIN: u32 = 200;
pub const UITKLANK_MS_MAX: u32 = 8000;

/// Zet de uitklanklengte (0 = uit). Geeft de toegepaste waarde terug.
pub fn zet_uitklank_ms(ms: u32) -> u32 {
    let waarde = if ms == 0 { 0 } else { ms.clamp(UITKLANK_MS_MIN, UITKLANK_MS_MAX) };
    UITKLANK_MS.store(waarde, std::sync::atomic::Ordering::Relaxed);
    waarde
}

pub fn uitklank_ms() -> u32 {
    UITKLANK_MS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Natuurlijke uitklank (vlag `natuurlijke_uitklank`, per orgel): na een korte noot klinkt de galm zachter maar
/// sterft hij even snel uit als na een lange, in plaats van actief te worden weggedraaid.
static NATUURLIJKE_UITKLANK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn zet_natuurlijke_uitklank(aan: bool) {
    NATUURLIJKE_UITKLANK.store(aan, std::sync::atomic::Ordering::Relaxed);
}

/// De afbouwtijd van een uitklankstem. `kort` is de afbouw die een korte noot al krijgt; `grens_ms` is de
/// ingestelde uitklanklengte (0 = uit). De kortste van de twee geldt; zonder grens blijft alles zoals het was.
#[inline]
fn begrens_uitklank(kort: Option<f32>, grens_ms: u32) -> Option<f32> {
    if grens_ms == 0 {
        return kort;
    }
    let grens = grens_ms as f32;
    Some(kort.map_or(grens, |k| k.min(grens)))
}
pub fn render_frames_now() -> u32 {
    RENDER_FRAMES_NOW.load(Ordering::Relaxed)
}

/// Diagnose-teller: hoe vaak een release-staart het EINDE van zijn preload
/// bereikte terwijl de volledige WAV nog niet geladen was. Elke treffer is een
/// staart die op ~2 s werd afgekapt (laadlatentie bij grote akkoorden). Alleen
/// een atomaire optelling in de callback — de watchdog-thread logt de stand
/// hooguit 1x per 5 s, zodat er geen log-I/O in het audiopad komt.
static RELEASE_PRELOAD_EDGE_HITS: AtomicU64 = AtomicU64::new(0);

/// Diagnose-tellers voor tremulantwissels (zelfde patroon als hierboven). Het
/// loggen van een wissel hoorde in de commandolus van de audio-callback thuis
/// noch binnen de write-guard op `trem_active`: de logschrijver is ongebufferd
/// en zit achter een mutex, en zolang die guard openstaat kan géén NoteOn de
/// tremulantstand van zijn register opzoeken. De callback telt nu alleen; de
/// watchdog-thread meldt hooguit 1x per 5 s hoeveel wissels er waren en hoeveel
/// registers op tremulant staan.
static TREMULANT_SWITCHES: AtomicU64 = AtomicU64::new(0);
static TREMULANT_ACTIVE_STOPS: AtomicU64 = AtomicU64::new(0);

/// Pre-geladen attack- en release-klikbuffers voor één register (0.7.99).
/// Elk veld is None als die set die kant van de klik niet heeft.
#[derive(Debug, Clone)]
pub struct StopClickBuffers {
    pub attack_l: Option<Arc<Vec<f32>>>,
    pub attack_r: Option<Arc<Vec<f32>>>,
    pub attack_rate: f64, // bron-SR / output-SR
    pub release_l: Option<Arc<Vec<f32>>>,
    pub release_r: Option<Arc<Vec<f32>>>,
    pub release_rate: f64,
}

/// Pre-geladen aanslag- en loslaatklik-buffers voor één toets (0.7.102/103).
/// Elk veld is None als die set die kant van de klik niet heeft.
#[derive(Debug, Clone, Default)]
pub struct KeyboardClickBuffer {
    pub attack_l: Option<Arc<Vec<f32>>>,
    pub attack_r: Option<Arc<Vec<f32>>>,
    pub attack_rate: f64,
    pub release_l: Option<Arc<Vec<f32>>>,
    pub release_r: Option<Arc<Vec<f32>>>,
    pub release_rate: f64,
}

/// Voorbereide bronstemming voor een samengesteld orgel. De logaritme en
/// validatie gebeuren op de laadthread, nooit in de realtime callback.
#[derive(Debug, Clone, Copy)]
pub struct ProjectSourcePitch {
    ratio: f64,
    force_tempered: bool,
    /// Opgenomen galm van deze bron inkorten (ms); 0 = behouden.
    uitklank_ms: u32,
}

impl ProjectSourcePitch {
    pub fn new(
        normalize: bool,
        reference_a4_hz: f64,
        target_a4_hz: f64,
        cents: f32,
        force_tempered: bool,
    ) -> Result<Self, String> {
        if !reference_a4_hz.is_finite() || reference_a4_hz <= 0.0
            || !target_a4_hz.is_finite() || target_a4_hz <= 0.0
            || !cents.is_finite() || cents.abs() > 2400.0
        {
            return Err("Ongeldige bronstemming in orgelproject".into());
        }
        // Een bron zonder originele orgeltoon speelt volgens de bestaande
        // importregels via de hertemper-tabel op de A440-referentie.
        let baseline = if force_tempered { 440.0 } else { reference_a4_hz };
        let ratio = (if normalize { target_a4_hz / baseline } else { 1.0 })
            * 2.0_f64.powf(cents as f64 / 1200.0);
        if !ratio.is_finite() || !(0.125..=8.0).contains(&ratio) {
            return Err("Bronstemming valt buiten het ondersteunde bereik".into());
        }
        Ok(Self { ratio, force_tempered, uitklank_ms: 0 })
    }

    pub fn met_uitklank(mut self, ms: u32) -> Self {
        self.uitklank_ms = ms;
        self
    }
}

/// Hetzelfde pad voor attack-, tremulant- en releasevoices. Een projectbron
/// bewaart zijn interne temperament en zweving: globale auto-retune en de
/// twaalf globale temperamentoffsets mogen die niet alsnog overschrijven.
/// Gebruikersintonatie en de afzonderlijke globale pitch-offset blijven werken.
fn voice_pitch_ratio(
    project: Option<&ProjectSourcePitch>,
    global_retune: bool,
    odf_pitch: f32,
    retuned_pitch: Option<f32>,
    user_pitch: f32,
    temperament_ratio: f64,
    transpose_ratio: f64,
) -> f64 {
    let use_retune = project.map_or(global_retune, |p| p.force_tempered);
    let odf = if use_retune { retuned_pitch.unwrap_or(odf_pitch) } else { odf_pitch };
    let cents = user_pitch + odf;
    let voicing = if cents.abs() > 0.01 { 2.0_f64.powf(cents as f64 / 1200.0) } else { 1.0 };
    let tuning = project.map_or(temperament_ratio, |p| p.ratio);
    tuning * voicing * transpose_ratio
}

/// Releases gebruiken de stemming van hun attack; tremulantopnamen zoeken
/// eerst hun eigen samplecorrectie, daarna de droge laag.
fn retune_pitch_for_voice(
    stop_id: u32,
    pipe_num: u32,
    map: &HashMap<(u32, u32), f32>,
) -> Option<f32> {
    let key = (stop_id, pipe_num & !RELEASE_KEY_MASK);
    let trem = (key.0, key.1 | (pipe_num & TREM_FLAG));
    map.get(&trem).or_else(|| map.get(&key)).copied()
}

/// Projecten kunnen ook in oorspronkelijke stemming een andere samplepitch
/// hebben voor de tremulantopname. Releases erven dezelfde correctie. Voor
/// gewone orgels blijft de bestaande droge ODF-lookup ongewijzigd.
fn odf_voicing_for_voice(
    stop_id: u32,
    pipe_num: u32,
    project: bool,
    map: &HashMap<(u32, u32), (f32, f32)>,
) -> (f32, f32) {
    let key = (stop_id, pipe_num & !RELEASE_KEY_MASK);
    if project && pipe_num & TREM_FLAG != 0 {
        if let Some(&value) = map.get(&(key.0, key.1 | TREM_FLAG)) {
            return value;
        }
    }
    map.get(&key).copied().unwrap_or((0.0, 0.0))
}

/// Audio command sent to the audio thread
#[derive(Debug, Clone)]
pub enum AudioCommand {
    /// Note on: (stop_id, pipe_num, midi_note, velocity)
    /// `verschuiving`: halve tonen waarmee de pijp wordt verschoven (doorlopend
    /// klavier, 0.8.4); 0 binnen het opgenomen bereik. Hoort bij de identiteit
    /// van de stem: dezelfde pijp kan voor twee toetsen tegelijk klinken.
    NoteOn { stop_id: u32, pipe_num: u32, midi_note: u8, velocity: f32, verschuiving: i8 },
    /// Toetsduur-afhankelijke releases (GrandOrgue MaxKeyPressTime, 0.7.26):
    /// per (stop, pijp) een oplopend gesorteerde lijst (max_ms, release-key-
    /// pipe_num); -1 = onbegrensd (default) en staat achteraan. NoteOff kiest
    /// de eerste entry waarvan max_ms ≥ de gespeelde duur.
    RegisterReleaseMeta(std::collections::HashMap<(u32, u32), Vec<(i32, u32)>>),
    /// Stop-ids die one-shot afspelen (ODF Percussive: klok/glockenspiel —
    /// niet loopen maar één keer uitklinken).
    RegisterPercussiveStops(std::collections::HashSet<u32>),
    /// Note off: (stop_id, pipe_num)
    NoteOff { stop_id: u32, pipe_num: u32, verschuiving: i8 },
    /// Pizzicatokoppel: een aanslag die na `puls_ms` vanzelf wordt losgelaten, of eerder zodra de toets
    /// `toets` (zie `pizzicato::toetssleutel`) omhoog komt. De audio-thread bewaakt het einde zelf.
    NoteOnPuls { stop_id: u32, pipe_num: u32, midi_note: u8, velocity: f32, verschuiving: i8, toets: u16, puls_ms: u16 },
    /// De toets is losgelaten: zijn lopende pizzicatopulsen eindigen nu.
    PulsLos { toets: u16 },
    /// Laat ALLE klinkende pijpen van één register los (register weggetrokken
    /// tijdens het spelen). Eén commando i.p.v. een NoteOff per pijp: een
    /// preset-wissel die 20 registers wegtrekt zou anders >1000 berichten
    /// sturen en de (bounded) command-queue laten vollopen.
    ReleaseStop { stop_id: u32 },
    /// All notes off
    AllNotesOff,
    /// Orgelwissel als één generatie (F3, zie `orgelbundel.rs`): de commando's worden in één callback achter elkaar
    /// verwerkt, zonder andere commando's (noten) ertussen en zonder het werkbudget te controleren.
    Bundel(Vec<AudioCommand>),
    /// Set master volume in dB
    SetMasterGain(f32),
    /// Multiplicatieve expressie-factor 0.0..1.0 (MIDI-volumepedaal CC7/CC11) —
    /// schaalt op de master-gain zonder de slider-instelling te overschrijven.
    SetMasterExpression(f32),
    /// Set reverb mix (0.0-1.0)
    SetReverbMix(f32),
    /// Lege opslag voor het volgende orgel (D1), zie `VerseOpslag`. Wordt bewaard tot `RegisterPreloadBuffers`.
    VerseOpslag(Box<VerseOpslag>),
    /// Register preload buffers (attack portions only - fast loading!)
    RegisterPreloadBuffers(Arc<HashMap<(u32, u32), Arc<PreloadBuffer>>>),
    /// Stop-ids met echte tremulant-OPNAMEN. De buffers zelf staan sinds 0.7.39
    /// gewoon in de preload-map onder `pipe_num | TREM_FLAG`; deze set zegt
    /// alleen voor welke registers de synth-LFO moet zwijgen (die stops hebben
    /// hun tremulant al in de opname).
    RegisterTremStops(std::collections::HashSet<u32>),
    /// Door de sampleset opgegeven crossfade-duur (ms) per RELEASE-key
    /// (GrandOrgue `ReleaseCrossfadeLength`). Ontbreekt een key, dan geldt de
    /// automatische, toonhoogte-afhankelijke duur (`release_fade_ms`).
    RegisterReleaseCrossfade(Arc<HashMap<(u32, u32), u32>>),
    /// Enable/disable tremulant for a set of stop IDs
    SetTremulant { stop_ids: Vec<u32>, active: bool },
    /// Set per-division gain (0.0-1.0) for swell box
    SetDivisionGain { division_index: u8, gain: f32 },
    /// Configure swell box parameters per division
    SetSwellConfig { division_index: u8, min_db: f32, filter_cutoff_closed: f32 },
    /// Configure wind model per **groep** (was per division — wind groep met identity-default
    /// is backward compatible: divisie i → groep i)
    SetWindModel { division_index: u8, instelling: WindInstelling },
    /// Wijs een divisie aan een wind-groep toe (0..31). Default identity: divisie i → groep i.
    SetDivisionWindGroup { division_index: u8, group: u8 },
    /// Configure tremulant LFO per division (fallback when no trem samples exist)
    SetTremulantLFO { division_index: u8, active: bool, rate: f32, amp_depth: f32, pitch_depth: f32 },
    /// Register stop_id → division_index mapping (set when organ loads)
    RegisterStopDivisionMap(HashMap<u32, u8>),
    /// Zwelkasten per rank uit de akoestische configuratie (0.8.92): pijp-
    /// sleutel → kastslot, plus per slot de divisie waarvan de kastbus
    /// routing en wind erft. Lege lijst = geen kasten (alles via divisies).
    RegisterPipeEnclosures { kaart: Arc<HashMap<(u32, u32), u8>>, ouder: Vec<u8> },
    /// Windprofiel per stop (familie, voetmaat) plus per divisie het
    /// verbruik van haar pleno, de referentie voor "vol werk" (0.7.51).
    RegisterStopWindProfiles(Arc<HashMap<u32, StopWindProfiel>>, [f32; 32]),
    /// Windwerk van de set (D4, fase 1), na RegisterStopWindProfiles: per pijp (stop, kale pijp) het verbruik in
    /// 8'-C-eenheden in plaats van de schatting, en per windgroep de factor op de knoppen balggrootte en maximale
    /// daling (de middenstand van de knop wordt de waarde van de set). Niet gestuurd = leeg en 1,0 (zoals voorheen).
    RegisterWindwerkSet { verbruik: Arc<HashMap<(u32, u32), f32>>, balg: [f32; 32], daling: [f32; 32] },
    /// Fully prepared, independent source-compartment graphs. Register after
    /// RegisterStopWindProfiles in the same organ bundle. None clears old state.
    RegisterProjectWind(Option<Box<ProjectWindRuntime>>),
    SetProjectWindEnabled(bool),
    SetProjectWindControl { index: usize, value: f32 },
    SetProjectWindStop { stop_id: u32, drawn: bool },
    /// Tremulant-golfvorm van de set (C5, stap 2), na RegisterStopWindProfiles: per divisie de golfvorm voor de
    /// tremulant-LFO (None = de gewone sinus), en per pijp (stop, kale pijp) de diepte van sterkte en toonhoogte
    /// ten opzichte van die van de divisie. Niet gestuurd = geen golfvormen (zoals voorheen).
    RegisterTremGolf { golven: Arc<Vec<Option<vpo_audio::TremGolf>>>, diepte: Arc<HashMap<(u32, u32), (f32, f32)>> },
    /// Set temperament: 12 cent offsets [C,C#,D,...,B] + global fine-tuning in cents.
    /// `retune` = hertemperen per pijp vanaf de gemeten toonhoogte (de
    /// RegisterOdfRetune-tabel vervangt dan de ODF-PitchTuning); false =
    /// "Origineel (zoals opgenomen)".
    SetTemperament { note_offsets: [f32; 12], fine_tune: f32, retune: bool },
    /// Vooraf gebouwde convolutiegalm inpluggen. Het decoderen + FFT-partitioneren
    /// gebeurt op de command-thread (commands.rs) — voorheen draaide disk-I/O en
    /// een volledige FFT-opbouw ín de realtime audio-callback (auditbevinding 12).
    LoadImpulseResponse(Box<GalmIr>),
    /// Ruimtelijke galm van de set, kant-en-klaar opgebouwd. Vervalt bij de volgende RegisterStopDivisionMap.
    LaadRuimte(Box<crate::ruimte::Ruimte>),
    /// Configure algorithmic FDN reverb (preset=None means custom params)
    SetAlgorithmicReverb { preset: Option<u8>, rt60: f32, pre_delay_ms: f32, damping: f32, room_size: f32, mix: f32 },
    /// Switch reverb type: true=algorithmic, false=convolution
    SetReverbType { algorithmic: bool },
    /// Vrije multi-band EQ (GrandOrgue-stijl): banden met type/freq/gain/band-
    /// breedte en optioneel doelkanaal. Wordt per fysiek uitgangskanaal als
    /// biquad-keten toegepast op de volledige uitgangsmix (droog + galm).
    SetEqBands { enabled: bool, preamp_db: f32, bands: Vec<EqBandSpec> },
    /// Uitgangscorrectie (0.7.77): hoofdtelefoon/luidsprekers, een tweede
    /// keten ná de orgel-EQ en vóór de limiter. Hoort bij de uitgang, niet
    /// bij het orgel.
    SetOutputEq { enabled: bool, preamp_db: f32, bands: Vec<EqBandSpec> },
    /// Basmanagement (F6): het laag van de hoofdkanalen naar een subwoofer, ná de
    /// uitgangscorrectie en vóór de limiter. Uit = overgeslagen (bit-identiek).
    SetBasManagement(vpo_audio::BasInstelling),
    /// Route a division naar een willekeurige set fysieke output-kanalen.
    /// Lege lijst = standaard (voorste paar 0/1). Opeenvolgende kanalen worden als
    /// stereo-paren (L,R) gevuld; een los laatste kanaal krijgt mono.
    SetDivisionOutputChannels { division_index: u8, channels: Vec<u16> },
    /// Set per-division stereo pan (-1.0=left, 0.0=center, 1.0=right)
    SetDivisionPan { division_index: u8, pan: f32 },
    /// C/Cis-lade spreiding (globaal): sterkte 0..1, afval-met-toonhoogte 0..1, kanten omdraaien.
    /// Even tonen (C,D,E,Fis,Gis,Ais) → één kant, oneven (Cis,Dis,F,G,A,B) → de andere.
    SetCcisSpread { strength: f32, falloff: f32, swap: bool },
    /// Zet de C/Cis-spreiding aan/uit per divisie.
    SetDivisionCcis { division_index: u8, enabled: bool },
    /// Set per-pipe voicing (volume + pitch adjustment)
    SetPipeVoicing { stop_id: u32, pipe_num: u32, volume_db: f32, pitch_cents: f32 },
    /// ODF-intonatie uit de sampleset (GrandOrgue Gain/AmplitudeLevel/PitchTuning-
    /// hiërarchie), per (stop_id, pipe_num) → (volume_db, pitch_cents). Staat LOS
    /// van de gebruikers-voicing (SetPipeVoicing) en stapelt daarmee — zo blijft
    /// de eigen intonatie van de gebruiker gescheiden van wat de set voorschrijft.
    RegisterOdfVoicings(Arc<HashMap<(u32, u32), (f32, f32)>>),
    /// Hertemper-tabel: per (stop_id, pipe_num) de cents die in hertemper-
    /// modus (SetTemperament.retune) de ODF-PitchTuning van die pijp
    /// VERVANGEN — (doeltoon − gemeten samplepitch) + PitchCorrection. Bevat
    /// alleen pijpen met een plausibele meting; de rest blijft op PitchTuning.
    RegisterOdfRetune(Arc<HashMap<(u32, u32), f32>>),
    /// Voorbereid stembeleid per projectregister. Altijd vervangen bij laden,
    /// ook door een lege kaart bij gewone orgels. Onderdeel van de orgelbundel.
    RegisterProjectTuning(Arc<HashMap<u32, ProjectSourcePitch>>),
    /// ODF-looppunten per bestand (GrandOrgue-regel: ODF wint van smpl-chunk).
    /// Nodig zodat óók de achtergrond-full-sample-load dezelfde loop gebruikt
    /// als de preload — anders verspringt de loop op het upgrademoment.
    RegisterOdfLoops(Arc<HashMap<PathBuf, (u32, u32)>>),
    /// Per stop de te spawnen lagen bij een NoteOn: (laagindex, perspectief-
    /// slot 0..15; 0 = geen perspectief). Stops zonder entry → [(0, 0)].
    /// Altijd sturen bij een load (ook leeg): vervangt de map van het vorige
    /// orgel. Arc-swap in de audio-thread, geen kloon in de callback.
    RegisterRankLayout(Arc<HashMap<u32, Vec<(u8, u8)>>>),
    /// Lineaire gain per perspectief-slot (live, geen herlaad). Slot 0 is
    /// altijd 1.0 en wordt genegeerd.
    SetPerspectiveGain { slot: u8, gain_db: f32 },
    /// Doorlopende achtergrondgeluiden (0.7.97): vervang de set van loop-
    /// voices (blower, ambient). Lege lijst = alles stilzetten.
    /// D1: de lijst is al afspeelklaar (`background_sounds::actief_maken`) en zit in een doos; de callback wisselt
    /// de inhoud en geeft de oude voices in dezelfde doos aan de janitor.
    SetBackgroundVoices(Box<Vec<crate::background_sounds::ActiveVoice>>),
    /// Bijgeluiden-master: lineaire gain op alle achtergrondgeluiden samen.
    SetBackgroundGain { gain_lineair: f32 },
    /// Eigen volumes (0.8.94), lineair en relatief t.o.v. de bijgeluiden-
    /// schuif: motor, toetsmechaniek (toetsklikken) en registerklikken.
    SetMechanicsGains { motor: f32, keys: f32, stops: f32 },
    /// Motor-knop in de werkbalk: true = blower-voices actief, false =
    /// fade uit. Ambient blijft altijd aan.
    SetBlowerActive(bool),
    /// Speelgoedregister aan of uit (0.7.98): per naam, bv. "Cymbelstern".
    SetToyActive { name: String, active: bool },
    /// Audio-uitgangen per bijgeluid-soort (0.8.82): 0=Blower (motor),
    /// 1=Ambient (omgevingsruis), 2=Toy (effectregisters), 3=TremulantNoise.
    SetBackgroundChannels { kind: u8, channels: Vec<u16> },
    /// Globale toonhoogte-correctie in cents (0.8.84). Werkt op elke pijp
    /// als extra factor 2^(cents/1200) op de afspeelsnelheid. Nul = uit.
    SetPitchOffsetCents(f32),
    /// Automatisch bijstemmen (0.8.85): forceer retune aan, los van de
    /// SetTemperament-retune-vlag. True = elke pijp naar zijn gelijkzwevende
    /// target brengen via de retune-tabel. False = volg de SetTemperament-vlag.
    SetAutoRetune(bool),
    /// Set zonder originele orgeltoonhoogte (Hauptwerk
    /// EnablePlayingAtOriginalOrganPitch = N, 0.9.23): forceer de hertemper-
    /// tabel ook in "Origineel", anders spelen geleende opnamen op bestandstoon.
    SetForceTempered(bool),
    /// Register-klikgeluiden (0.7.99): per internal_stop_id een paar
    /// (attack-sample, release-sample) + de bron-samplerate per paar.
    RegisterStopClicks(Arc<HashMap<u32, StopClickBuffers>>),
    /// Speel de registerklik voor deze stop af — attack bij aanzetten,
    /// release bij uitzetten. Negeert onbekende stop_id's.
    PlayStopClick { internal_stop_id: u32, is_attack: bool },
    /// Toetsmechaniek (0.7.102): per (divisienaam, midi_note) de aanslag-
    /// klikbuffer. Lege map = sampleset heeft geen toetsmechaniek óf de
    /// gebruiker heeft het uitgezet.
    RegisterKeyboardClicks(Arc<HashMap<(String, u8), KeyboardClickBuffer>>),
    /// Speel de klik voor deze (divisie, toets) af — attack bij aanslag,
    /// release bij loslaten (0.7.103). Negeert onbekende sleutels.
    PlayKeyboardClick { division: String, midi_note: u8, is_attack: bool },
    /// Galm-multiplier gekoppeld aan de luisterpositie-schuif (0.7.100):
    /// vermenigvuldigt zich met de user-reverb-mix in de callback. 1.0 =
    /// user-mix onveranderd; <1 = minder galm (dichter bij het orgel).
    /// Deze stuurt `luisterpositie_toepassen` steeds mee: dichtbij → 0.2 ×
    /// user-mix, achter in de kerk → 1.0 × user-mix.
    SetReverbPositionFactor(f32),
    /// Shutdown
    Shutdown,
}

/// Sample data source for a playing voice
enum VoiceSampleSource {
    /// Full sample available
    Full(SampleRef),
    /// Only preload buffer (waiting for full sample)
    PreloadOnly {
        preload: Arc<PreloadBuffer>,
        /// Flag to request background loading
        needs_full_load: bool,
    },
}

/// A playing voice (internal to audio thread)
pub(crate) struct PlayingVoice {
    source: VoiceSampleSource,
    position: f64,
    /// Playback rate (sample_rate / output_rate) for pitch correction
    pub rate: f64,
    envelope: f32,
    target_envelope: f32,
    envelope_speed: f32,
    releasing: bool,
    /// One-shot (ODF Percussive): niet loopen, één keer uitklinken.
    one_shot: bool,
    stop_id: u32,
    pipe_num: u32,
    midi_note: u8,
    /// When using preload, track if we've requested full load
    load_requested: bool,
    /// Startbuffer-rand al bereikt zonder volledige opname (eenmalig geteld).
    preload_wrapped: bool,
    /// Laatste twee RUWE samplewaarden (voor envelope/gain) — voor de
    /// release-fase-uitlijning (GrandOrgue BLOCK_HISTORY=2).
    hist_last: f32,
    hist_prev: f32,
    /// Leeftijd in output-samples (monotone klok; position loopt in de loop
    /// rond) — voor de geschaalde releases bij staccato (fase C).
    age_samples: u64,
    // ── Per-callback voorgerekende constanten ────────────────────────────
    // Deze waarden zijn constant over de duur van één audio-callback en worden
    // één keer per callback ververst (zie de pre-pass in de render-lus). Ze
    // stonden vroeger ín de per-sample-lus als HashMap-lookups + powf, wat bij
    // veel registers miljoenen keren per seconde draaide → CPU-overbelasting →
    // gekraak. Nu gebeurt dat werk één keer per voice per callback.
    /// Divisie-index (0..31) van deze voice; 0 als niet gemapt.
    c_div: usize,
    /// Mengbus (0.8.92): de divisie, of de kastbus wanneer de pijp in een
    /// zwelkast uit de akoestische configuratie zit (zie RegisterPipeEnclosures).
    c_bus: usize,
    /// Lineaire volume-factor uit de gestapelde voicing (gebruiker + ODF-intonatie).
    c_voicing_gain: f32,
    /// Rate-vermenigvuldiger uit temperament × voicing-toonhoogte.
    c_pitch_mul: f64,
    /// Of de LFO-tremulant op deze voice moet werken (stops zonder trem-samples).
    c_use_lfo_trem: bool,
    /// Tremulant-golfvorm van de set (C5, stap 2): deze pijp heeft een eigen diepte (sterkte, toonhoogte) ten
    /// opzichte van die van haar divisie. Uit = exact het oude pad.
    c_trem_eigen: bool,
    c_trem_ka: f32,
    c_trem_kp: f32,
    /// Windconstanten van deze pijp (0.7.51), bij het starten bepaald uit
    /// het stopprofiel: verbruik (8'-C-eenheden; 0 voor release-staarten),
    /// toonhoogte- en sterktegevoeligheid, en de traagheid waarmee de pijp
    /// de drukafwijking volgt. Plus de gevolgde afwijking zelf: slew-staat
    /// die ín de stem hoort (elke stem is eigendom van één werker-stuk).
    c_wind_flow: f32,
    c_project_wind_node: Option<usize>,
    c_kp: f32,
    c_kg: f32,
    c_dev_a: f32,
    c_dev_cur: f32,
    /// Aantal actieve triggers voor deze pijp (directe route + koppels).
    /// Eén luchtkolom per pijp: een NoteOn op een reeds klinkende pijp bumpt
    /// deze teller i.p.v. een tweede voice te spawnen; NoteOff decrementeert
    /// en releast pas bij 0. Voorkomt (i) verdubbelde amplitude/comb-filter
    /// wanneer een pijp via meerdere bronnen (bv. direct + koppel) klinkt en
    /// (ii) het "onkoppelt"-effect waarbij één bron loslaten de pijp stilzet
    /// terwijl een andere bron nog vasthoudt.
    note_on_count: u32,
    /// Toonverschuiving in halve tonen (doorlopend klavier, 0.8.4): de pijp
    /// klinkt zoveel hoger of lager dan opgenomen. Onderdeel van de
    /// stem-identiteit (zie NoteOn) en overgeërfd door release- en
    /// crossfade-stemmen, anders zou de staart op de verkeerde toon klinken.
    verschuiving: i8,
    /// Perspectief-gain-slot (0 = geen perspectief). Release- en crossfade-
    /// voices erven dit van de voice waaruit ze ontstaan, zodat de
    /// perspectief-gain niet wegvalt bij loslaten of een tremulant-wissel.
    persp_slot: u8,
    /// Uitgestelde staart-decay (in output-frames) voor een geschaalde release
    /// bij een korte noot, zoals GrandOrgue's GOSoundFader: de release fadet
    /// eerst IN (complementair aan de uitfadende speelnoot) en begint pas
    /// daarna aan zijn eigen uitsterving. Zolang dit Some is, is de voice nog
    /// aan het infaden en telt hij niet mee als slachtoffer voor het
    /// staartbudget.
    pending_decay_frames: Option<u32>,
    /// Leeftijd (`age_samples`) waarop de lopende staart-decay op 0 hoort te
    /// staan. Wordt gezet zodra de decay begint, en gebruikt door
    /// `upgrade_to_full` om de fadesnelheid opnieuw te berekenen wanneer de
    /// volledige sample halverwege de decay binnenkomt.
    decay_end_age: Option<u64>,
    /// Vermenigvuldiging van de omhullende per uitvoerframe bij een natuurlijk uitstervende staart; 0 = de
    /// gewone rechte afbouw. Staat hij gezet terwijl `pending_decay_frames` nog loopt, dan wacht hij op de infade.
    env_mul: f32,
    /// Lengte van de loslaat-opname in uitvoerframes, voor de geschatte luidheid van de staart; 0 = onbekend.
    staart_frames: f32,
}

impl PlayingVoice {
    fn new_from_sample(sample: SampleRef, stop_id: u32, pipe_num: u32, midi_note: u8, _velocity: f32) -> Self {
        Self {
            source: VoiceSampleSource::Full(sample),
            position: 0.0,
            rate: 1.0,
            envelope: 0.0,
            // Orgelpijpen zijn niet aanslaggevoelig: altijd vol volume,
            // ongeacht MIDI-velocity (zoals GrandOrgue/Hauptwerk).
            target_envelope: 1.0,
            // ~2 ms fade-in @48k: net genoeg om een klik bij retriggeren te
            // voorkomen, kort genoeg om de aanslag niet te vertragen.
            envelope_speed: 0.01,
            releasing: false,
            one_shot: false,
            stop_id,
            pipe_num,
            midi_note,
            load_requested: false,
            preload_wrapped: false,
            hist_last: 0.0,
            hist_prev: 0.0,
            age_samples: 0,
            // Placeholders; de pre-pass in de render-lus ververst deze elke
            // callback vóór de voice voor het eerst gemixt wordt.
            c_div: 0,
            c_bus: 0,
            c_voicing_gain: 1.0,
            c_pitch_mul: 1.0,
            c_use_lfo_trem: true,
            c_trem_eigen: false,
            c_trem_ka: 1.0,
            c_trem_kp: 1.0,
            c_wind_flow: 0.0,
            c_project_wind_node: None,
            c_kp: 0.0,
            c_kg: 0.0,
            c_dev_a: 0.0,
            c_dev_cur: 0.0,
            note_on_count: 1,
            verschuiving: 0,
            persp_slot: 0,
            pending_decay_frames: None,
            decay_end_age: None,
            env_mul: 0.0,
            staart_frames: 0.0,
        }
    }

    fn new_from_preload(preload: Arc<PreloadBuffer>, stop_id: u32, pipe_num: u32, midi_note: u8, _velocity: f32, output_sample_rate: u32) -> Self {
        // Calculate playback rate to correct for sample rate mismatch
        let rate = preload.sample_rate as f64 / output_sample_rate as f64;
        Self {
            source: VoiceSampleSource::PreloadOnly { preload, needs_full_load: true },
            position: 0.0,
            rate,
            envelope: 0.0,
            // Orgelpijpen zijn niet aanslaggevoelig (zie new_from_sample).
            target_envelope: 1.0,
            envelope_speed: 0.01, // ~2 ms fade-in (zie new_from_sample)
            releasing: false,
            one_shot: false,
            stop_id,
            pipe_num,
            midi_note,
            load_requested: false,
            preload_wrapped: false,
            hist_last: 0.0,
            hist_prev: 0.0,
            age_samples: 0,
            // Placeholders; de pre-pass in de render-lus ververst deze elke
            // callback vóór de voice voor het eerst gemixt wordt.
            c_div: 0,
            c_bus: 0,
            c_voicing_gain: 1.0,
            c_pitch_mul: 1.0,
            c_use_lfo_trem: true,
            c_trem_eigen: false,
            c_trem_ka: 1.0,
            c_trem_kp: 1.0,
            c_wind_flow: 0.0,
            c_project_wind_node: None,
            c_kp: 0.0,
            c_kg: 0.0,
            c_dev_a: 0.0,
            c_dev_cur: 0.0,
            note_on_count: 1,
            verschuiving: 0,
            persp_slot: 0,
            pending_decay_frames: None,
            decay_end_age: None,
            env_mul: 0.0,
            staart_frames: 0.0,
        }
    }

    /// Upgrade from preload to full sample (called when background load completes)
    /// The full sample is already resampled to output rate, so reset rate to 1.0
    /// Geeft de startbuffer terug die de stem losliet; de aanroeper voert hem af via de janitor.
    #[must_use]
    fn upgrade_to_full(&mut self, sample: SampleRef) -> Option<Arc<PreloadBuffer>> {
        // De preload-buffer is onset-getrimd (aanloopstilte weggeknipt); de
        // volledige sample NIET. De positie moet dus eerst terug naar de
        // coördinaten van het originele bestand (+ trim_start), en daarna van
        // bron-samplerate naar output-samplerate (de volledige sample is al
        // geresampled, rate=1.0). Zonder beide correcties verspringt de audio
        // hoorbaar (tik) op het upgrademoment.
        let trim = match &self.source {
            VoiceSampleSource::PreloadOnly { preload, .. } => preload.trim_start as f64,
            _ => 0.0,
        };
        let old_rate = self.rate;
        let mut pos = self.position + trim;
        if old_rate > 0.0 && (old_rate - 1.0).abs() > 1e-9 {
            pos /= old_rate;
        }
        self.position = pos;
        // Clamp position to valid range
        let max_pos = sample.data.len().saturating_sub(2) as f64;
        if self.position > max_pos {
            self.position = max_pos;
        }
        let oud = match std::mem::replace(&mut self.source, VoiceSampleSource::Full(sample)) {
            VoiceSampleSource::PreloadOnly { preload, .. } => Some(preload),
            VoiceSampleSource::Full(_) => None,
        };
        self.rate = 1.0;
        // Loopt er een staart-decay, dan was de fadesnelheid mogelijk ingekort
        // tot de preload-rand (clamp_release_to_buffer): met de volledige
        // sample erbij is er weer data genoeg, dus de decay mag zijn
        // oorspronkelijke tempo terugkrijgen — anders sterft een 5 s-staart in
        // ~1,8 s uit ("galm stopt abrupt vroeg"). De clamp blijft daarna staan
        // als vangrail voor het einde van de sample.
        self.herbereken_decay();
        oud
    }

    /// Laden in twee stappen: verder op dezelfde startbuffer, maar een langere. Begin, waarden en samplerate zijn
    /// gelijk, dus positie en rate blijven staan. Geeft terug wat de stem niet meer nodig heeft.
    #[must_use]
    fn upgrade_to_langer(&mut self, langer: Arc<PreloadBuffer>) -> Arc<PreloadBuffer> {
        match &mut self.source {
            VoiceSampleSource::PreloadOnly { preload, .. }
                if preload.trim_start == langer.trim_start
                    && preload.sample_rate == langer.sample_rate
                    && preload.attack_data.len() < langer.attack_data.len() =>
            {
                let oud = std::mem::replace(preload, langer);
                self.herbereken_decay();
                oud
            }
            _ => langer,
        }
    }

    /// Er is meer opname dan zojuist: een lopende staart-decay krijgt zijn eigen tempo terug.
    fn herbereken_decay(&mut self) {
        if let Some(end) = self.decay_end_age {
            let rest = end.saturating_sub(self.age_samples).max(8) as f32;
            self.envelope_speed = self.envelope.max(1e-6) / rest;
            self.clamp_release_to_buffer();
        }
    }

    /// Create a new voice for crossfade: starts from given position, fades in slowly
    fn new_crossfade(preload: Arc<PreloadBuffer>, stop_id: u32, pipe_num: u32, midi_note: u8, target_envelope: f32, position: f64, output_sample_rate: u32) -> Self {
        let rate = preload.sample_rate as f64 / output_sample_rate as f64;
        Self {
            source: VoiceSampleSource::PreloadOnly { preload, needs_full_load: true },
            position,
            rate,
            envelope: 0.0,           // Start silent
            target_envelope,         // Fade up to original level
            envelope_speed: 0.00015, // ~140ms crossfade at 48kHz
            releasing: false,
            one_shot: false,
            stop_id,
            pipe_num,
            midi_note,
            load_requested: false,
            preload_wrapped: false,
            hist_last: 0.0,
            hist_prev: 0.0,
            age_samples: 0,
            // Placeholders; de pre-pass in de render-lus ververst deze elke
            // callback vóór de voice voor het eerst gemixt wordt.
            c_div: 0,
            c_bus: 0,
            c_voicing_gain: 1.0,
            c_pitch_mul: 1.0,
            c_use_lfo_trem: true,
            c_trem_eigen: false,
            c_trem_ka: 1.0,
            c_trem_kp: 1.0,
            c_wind_flow: 0.0,
            c_project_wind_node: None,
            c_kp: 0.0,
            c_kg: 0.0,
            c_dev_a: 0.0,
            c_dev_cur: 0.0,
            note_on_count: 1,
            verschuiving: 0,
            persp_slot: 0,
            pending_decay_frames: None,
            decay_end_age: None,
            env_mul: 0.0,
            staart_frames: 0.0,
        }
    }

    /// Rekent de HUIDIGE afspeelpositie van deze stem om naar het domein van
    /// `dst` — de doelbuffer van een tremulant-crossfade (de droge en de
    /// tremulant-opname van dezelfde pijp wisselen elkaar af).
    ///
    /// Een positie is nooit universeel:
    ///   * `Full`    — frames van de VOLLEDIGE, naar de uitgangs-samplerate
    ///                 geresamplede sample; frame 0 = begin van het bestand.
    ///   * preload   — frames van `attack_data` op de BRON-samplerate, waarbij
    ///                 frame 0 hoort bij bestandsframe `trim_start`
    ///                 (segment-start + weggeknipte aanloopstilte).
    ///
    /// De doelbuffer is een ándere opname: eigen lengte, eigen `trim_start` en
    /// mogelijk een andere samplerate. De ruwe positie doorgeven liet de nieuwe
    /// stem daardoor op een willekeurige plek landen — bij een 44,1 kHz-set op
    /// een 48 kHz-uitgang en een lang vastgehouden noot ruim voorbij het einde
    /// van de (korte) trem-preload, dus stilte of een terugspringende attack.
    ///
    /// De omrekening gaat daarom via de TIJD, het enige domein dat beide
    /// opnamen delen:
    ///   1. positie → seconden sinds het begin van de opname
    ///      (preload: positie + eigen trim, gedeeld door de bronrate;
    ///       full: positie gedeeld door de uitgangsrate — die sample staat al
    ///       op uitgangsrate en is niet getrimd);
    ///   2. seconden → frames van de doelbuffer (× doelrate, − diens trim);
    ///   3. klemmen binnen de data die er écht ligt.
    /// Valt de uitkomst buiten de buffer, dan vouwen we hem terug in de loop van
    /// de doelbuffer: een vastgehouden noot klinkt daar sowieso, dus elke plek
    /// in de loop is muzikaal juist. Heeft de doelbuffer geen bruikbare loop,
    /// dan het midden van de buffer — nooit opnieuw door de attack, nooit
    /// voorbij het einde.
    fn crossfade_position_in(&self, dst: &PreloadBuffer, output_sample_rate: u32) -> f64 {
        let dst_len = dst.attack_data.len();
        if dst_len < 2 {
            return 0.0;
        }
        let max_pos = (dst_len - 2) as f64;
        // 1. Huidige positie → seconden sinds het begin van de bronopname.
        let secs = match &self.source {
            VoiceSampleSource::Full(_) => self.position / output_sample_rate.max(1) as f64,
            VoiceSampleSource::PreloadOnly { preload, .. } => {
                (self.position + preload.trim_start as f64)
                    / preload.sample_rate.max(1) as f64
            }
        };
        // 2. Seconden → frames van de doelbuffer (frame 0 = diens trim_start).
        let mut pos = secs * dst.sample_rate.max(1) as f64 - dst.trim_start as f64;
        // 3. Buiten de beschikbare data? Terugvouwen in de loop van het doel.
        //    Alleen looppunten die écht in de buffer passen tellen (dezelfde
        //    voorwaarde als de leeslus in `next_sample`).
        if !pos.is_finite() || pos < 0.0 || pos > max_pos {
            let loop_region = match (dst.loop_start, dst.loop_end) {
                (Some(a), Some(b)) if b > a + 1 && (b as usize) <= dst_len => {
                    Some((a as f64, b as f64))
                }
                _ => None,
            };
            pos = match loop_region {
                Some((ls, le)) if pos.is_finite() && pos > ls => ls + (pos - ls) % (le - ls),
                Some((ls, _)) => ls,
                None => dst_len as f64 * 0.5,
            };
        }
        pos.clamp(0.0, max_pos)
    }

    fn release(&mut self) {
        self.releasing = true;
        self.env_mul = 0.0;
        self.target_envelope = 0.0;
        self.envelope_speed = 0.0005;
        self.clamp_release_to_buffer();
    }

    /// Zorg dat de lopende uitfade de beschikbare sampledata niet overschrijdt.
    /// Tijdens de release loopt de voice niet meer (read_voice speelt lineair
    /// uit), dus er is alleen data tot het buffereinde; duurt de fade langer,
    /// dan kapt `i >= len - 1` de klank hard af op een willekeurige golfwaarde →
    /// tik bij het loslaten. Verhoogt zonodig de fadesnelheid; verlaagt nooit.
    fn clamp_release_to_buffer(&mut self) {
        let avail = self.available_len() as f64;
        if avail <= 0.0 { return; }
        let rest_src = (avail - 1.0 - self.position).max(0.0);
        let rest_out = ((rest_src / self.rate.max(1e-6)) as f32 * 0.9).max(8.0);
        let min_speed = self.envelope.max(1e-6) / rest_out;
        if self.envelope_speed < min_speed {
            self.envelope_speed = min_speed;
        }
    }

    /// Release met expliciete fade-duur (ms) — GrandOrgue's toonhoogte-
    /// afhankelijke release-crossfade (get_fader_length): lage pijpen sterven
    /// langzaam uit (~184 ms), hoge snel (~6 ms). Eén vaste 42 ms gaf bassen
    /// een te abrupte, en discanten een te trage overgang naar de release.
    ///
    /// De fade wordt ingekort tot wat er nog aan sampledata ligt: tijdens de
    /// release wordt NIET meer geloopt (read_voice speelt lineair uit), dus een
    /// noot die in de loop werd losgelaten heeft alleen het stuk tussen de
    /// huidige positie en het bufferEINDE nog. Was de fade langer dan dat, dan
    /// kapte `i >= len - 1` de klank hard af op een willekeurige golfwaarde —
    /// een hoorbare TIK bij élk loslaten (gebruikersmelding testorgel; hier
    /// gemeten bij 4 van de 5 loslatingen).
    /// Windconstanten uit het pijpprofiel zetten bij het starten van een
    /// speelstem. Een onhoorbaar perspectief (op -120 dB) trekt geen wind.
    /// Eigen tremulantdiepte van deze pijp (C5, stap 2), als de set er een geeft.
    fn zet_trem(&mut self, eigen: Option<(f32, f32)>) {
        if let Some((ka, kp)) = eigen {
            self.c_trem_eigen = true;
            self.c_trem_ka = ka;
            self.c_trem_kp = kp;
        }
    }

    fn zet_wind(&mut self, pw: &PijpWind, div: usize, hoorbaar: bool) {
        self.c_wind_flow = if hoorbaar { pw.verbruik } else { 0.0 };
        self.c_kp = pw.kp;
        self.c_kg = pw.kg;
        self.c_dev_a = pw.dev_alpha;
        self.c_dev_cur = 0.0;
        self.c_div = div;
    }

    /// Windconstanten overerven van de stem waaruit deze voortkomt (release-
    /// staart of streaming-crossfade). Een staart trekt geen wind meer (het
    /// ventiel is dicht) en houdt de toonhoogte en sterkte van het moment van
    /// loslaten: wat nog klinkt is uitsterven en opgenomen galm, en dat buigt
    /// niet mee met wat de wind daarna doet. Daarom wordt de gevolgde
    /// afwijking bevroren (dev_a = 0), niet de gevoeligheid afgebouwd — dat
    /// laatste liet in 0.7.51 de staarten nog met de loslaatopstoot meegaan.
    fn erf_wind(&mut self, van: &PlayingVoice, staart: bool) {
        self.c_wind_flow = if staart { 0.0 } else { van.c_wind_flow };
        self.c_project_wind_node = van.c_project_wind_node;
        self.c_kp = van.c_kp;
        self.c_kg = van.c_kg;
        self.c_dev_a = if staart { 0.0 } else { van.c_dev_a };
        self.c_dev_cur = van.c_dev_cur;
        self.c_div = van.c_div;
        self.c_bus = van.c_bus;
        self.c_trem_eigen = van.c_trem_eigen;
        self.c_trem_ka = van.c_trem_ka;
        self.c_trem_kp = van.c_trem_kp;
    }

    fn release_ms(&mut self, ms: f32, sample_rate: u32) {
        self.releasing = true;
        self.target_envelope = 0.0;
        // Een expliciete release overschrijft een (uitgestelde of lopende)
        // staart-decay: de boekhouding daarvan mag `upgrade_to_full` straks niet
        // verleiden de zojuist opgelegde fade weer te verlengen.
        self.pending_decay_frames = None;
        self.decay_end_age = None;
        self.env_mul = 0.0;
        let frames = (ms.max(1.0) * 0.001 * sample_rate as f32).max(8.0);
        // Vanaf het HUIDIGE niveau in `frames` samples naar 0 (envelope kan al
        // lager staan, bv. bij een zachte staccato-noot).
        self.envelope_speed = self.envelope.max(1e-6) / frames;
        self.clamp_release_to_buffer();
    }

    /// Slow release for tremulant crossfade (fade out over ~140ms)
    fn crossfade_release(&mut self) {
        self.releasing = true;
        self.env_mul = 0.0;
        self.target_envelope = 0.0;
        self.envelope_speed = 0.00015; // Match crossfade speed
        self.clamp_release_to_buffer();
    }

    fn is_finished(&self) -> bool {
        self.releasing && self.envelope < 0.0001
    }

    /// Resterende startbuffer in uitvoerframes (0.8.92): hoe lang deze stem
    /// nog kan spelen vóór de volledige opname er moet zijn. None = speelt
    /// al van de volledige opname of hoeft niet bijgeladen te worden.
    fn preload_rest_frames(&self) -> Option<f64> {
        match &self.source {
            VoiceSampleSource::PreloadOnly { preload, needs_full_load } if *needs_full_load => {
                Some((preload.attack_data.len() as f64 - self.position) / self.rate.max(1e-9))
            }
            _ => None,
        }
    }

    fn needs_background_load(&self) -> Option<(Arc<std::path::Path>, Option<vpo_sampler::HarmShelf>, LaadStap)> {
        if self.load_requested {
            return None;
        }
        match &self.source {
            VoiceSampleSource::PreloadOnly { preload, needs_full_load } if *needs_full_load => {
                Some((preload.source_path.clone(), preload.harm_shelf, LaadStap::voor(preload)))
            }
            _ => None,
        }
    }

    fn mark_load_requested(&mut self) {
        self.load_requested = true;
    }

    fn get_loop_points(&self) -> (Option<u64>, Option<u64>) {
        match &self.source {
            VoiceSampleSource::Full(sample) => (sample.loop_start, sample.loop_end),
            VoiceSampleSource::PreloadOnly { preload, .. } => (preload.loop_start, preload.loop_end),
        }
    }

    fn get_sample_len(&self) -> usize {
        match &self.source {
            VoiceSampleSource::Full(sample) => sample.data.len(),
            VoiceSampleSource::PreloadOnly { preload, .. } => preload.total_samples,
        }
    }

    /// Aantal bronframes dat NU echt in het geheugen staat. Verschilt van
    /// `get_sample_len` bij een preload: die meldt de lengte van het volledige
    /// bestand, terwijl read_voice alleen uit `attack_data` leest zolang de
    /// achtergrondlading niet klaar is. De release-fade moet zich naar déze
    /// lengte richten, anders kapt de klank af op de preload-rand.
    fn available_len(&self) -> usize {
        match &self.source {
            VoiceSampleSource::Full(sample) => sample.data.len(),
            VoiceSampleSource::PreloadOnly { preload, .. } => preload.attack_data.len(),
        }
    }

    /// Eén stap omlaag: recht naar het doel, of bij een natuurlijk uitstervende staart met een vaste factor.
    #[inline(always)]
    fn env_omlaag(&self) -> f32 {
        if self.env_mul > 0.0 && self.releasing {
            self.envelope * self.env_mul
        } else {
            (self.envelope - self.envelope_speed).max(self.target_envelope)
        }
    }

    fn next_sample(&mut self, licht: bool) -> (f32, f32) {
        // Update envelope
        if self.envelope < self.target_envelope {
            self.envelope = (self.envelope + self.envelope_speed).min(self.target_envelope);
        } else if self.envelope > self.target_envelope {
            self.envelope = self.env_omlaag();
        }

        // Geschaalde release van een korte noot: de infade is klaar (het
        // snijpunt van op- en neergaande helling is bereikt), dus nu begint de
        // staart-decay over de RESTERENDE tijd — samen precies GrandOrgue's
        // GOSoundFader (Setup + StartDecreasingVolume).
        if let Some(frames) = self.pending_decay_frames {
            if !self.releasing && self.envelope >= self.target_envelope {
                self.pending_decay_frames = None;
                self.releasing = true;
                self.target_envelope = 0.0;
                if self.env_mul == 0.0 {
                    self.decay_end_age = Some(self.age_samples + frames as u64);
                    self.envelope_speed = self.envelope.max(1e-6) / (frames as f32).max(8.0);
                    self.clamp_release_to_buffer();
                }
            }
        }

        let (loop_start, loop_end) = self.get_loop_points();
        let total_len = self.get_sample_len();

        if total_len == 0 {
            return (0.0, 0.0);
        }

        // Release-voice (one-shot) die nog op zijn preload draait en het einde
        // daarvan nadert terwijl de volledige WAV nog niet geladen is (tutti-
        // loslating → laadqueue vol): vloeiend uitfaden over de resterende
        // samples in plaats van hard stilvallen en later terug-poppen zodra de
        // load alsnog landt. Landt de load tijdens de fade, dan is de source
        // Full en vuurt deze tak niet meer — de staart speelt gewoon door.
        let mut preload_edge_fade = 1.0f32;
        if self.one_shot {
            if let VoiceSampleSource::PreloadOnly { preload, .. } = &self.source {
                const EDGE_FADE: f64 = 4096.0; // ~90 ms bij 44,1 kHz
                let rest = preload.attack_data.len() as f64 - self.position;
                if rest <= 1.0 {
                    // Einde bereikt zonder full load: definitief klaar — een
                    // late load mag de staart niet laten herrijzen.
                    // Eenmalig tellen (daarna is envelope 0 én releasing true),
                    // zodat de watchdog de laadlatentie kan melden.
                    if !self.releasing || self.envelope > 0.0 {
                        RELEASE_PRELOAD_EDGE_HITS.fetch_add(1, Ordering::Relaxed);
                    }
                    self.releasing = true;
                    self.envelope = 0.0;
                    self.target_envelope = 0.0;
                    return (0.0, 0.0);
                }
                if rest < EDGE_FADE {
                    preload_edge_fade = (rest / EDGE_FADE) as f32;
                }
            }
        }

        // Read the next sample with a seamless crossfade at the loop seam.
        // Loop region = ODF points when valid, else a fallback over the last 3/4
        // of the buffer. The previous code keyed its crossfade to the absolute
        // sample end, so ODF-looped samples wrapped with a HARD jump → a periodic
        // click ("tikken") on sustained notes. read_voice() blends the loop tail
        // into the pre-loop region so the seam is value-continuous.
        // One-shot (Percussive) leest net als release: lineair uitspelen, geen loop.
        let no_loop = self.releasing || self.one_shot;
        let (vl, vr) = match &self.source {
            VoiceSampleSource::Full(sample) => {
                let len = sample.data.len();
                let (ls, le) = match (loop_start, loop_end) {
                    (Some(a), Some(b)) if b > a && (b as usize) <= len => (a as usize, b as usize),
                    _ => (len / 4, len),
                };
                let xfade = loop_xfade(le.saturating_sub(ls), ls);
                met_bronnen!(&sample.data, sample.right.as_ref(), read_voice_lr, (ls, le, xfade, &mut self.position, no_loop, &mut self.envelope, licht))
            }
            VoiceSampleSource::PreloadOnly { preload, .. } => {
                // The preload holds only the attack chunk. Gebruik de ECHTE
                // looppunten wanneer die (geheel of gedeeltelijk) binnen de
                // attack-buffer vallen — de vorige ¾-fallback liet de attack-
                // transient periodiek terugkeren tot de full load klaar was.
                let alen = preload.attack_data.len();
                let (ls, le, volledige_loop) = match (loop_start, loop_end) {
                    // Volledige loop binnen de preload: exact gebruiken.
                    (Some(a), Some(b)) if b > a && (b as usize) <= alen => (a as usize, b as usize, true),
                    // Loop begint binnen de preload maar eindigt erbuiten: loop
                    // vanaf het echte startpunt tot het einde van de buffer —
                    // de attack blijft dan tenminste buiten het loopgebied.
                    (Some(a), _) if (a as usize) + 1024 < alen => (a as usize, alen, false),
                    _ => (alen / 4, alen, false),
                };
                // Startbuffer-tekort (0.8.92): een klinkende stem die de rand
                // van zijn startbuffer bereikt vóór de volledige opname er is,
                // herhaalt vanaf hier de aanzet — hoorbaar bij korte buffers.
                // Eén telling per stem; watchdog en test-API lezen de stand.
                if !volledige_loop && !no_loop && !self.preload_wrapped && self.position + self.rate >= le as f64 {
                    self.preload_wrapped = true;
                    PRELOAD_UNDERRUNS.fetch_add(1, Ordering::Relaxed);
                }
                let xfade = loop_xfade(le.saturating_sub(ls), ls);
                met_bronnen!(&preload.attack_data, preload.attack_right.as_ref(), read_voice_lr, (ls, le, xfade, &mut self.position, no_loop, &mut self.envelope, licht))
            }
        };

        self.position += self.rate;

        // One-shot: klaar zodra het einde bereikt is — daarna opruimen via retain.
        if self.one_shot && !self.releasing
            && self.position as usize + 1 >= self.get_sample_len()
        {
            self.releasing = true;
            self.target_envelope = 0.0;
            self.envelope = 0.0;
        }

        // Golfvorm-historie voor de release-fase-uitlijning: de laatste twee
        // RUWE waarden (zelfde domein als de release-sampledata).
        // Bij stereo de monosom — hetzelfde domein als de align-tabel van het
        // release-segment; voor mono is (v+v)·0,5 exact v.
        self.hist_prev = self.hist_last;
        self.hist_last = (vl + vr) * 0.5;
        self.age_samples += 1;

        (vl * self.envelope * preload_edge_fade, vr * self.envelope * preload_edge_fade)
    }

    /// Leesgeometrie van de bron voor één blok (0.9.32). De bron wisselt alleen
    /// in de commando- en laadfase, nooit tijdens het mengen, dus dit is over
    /// een heel blok constant. `None` = deze stem gaat (dit blok) via de gewone
    /// per-sample-route: een uitgestelde staart-decay kan halverwege het blok
    /// van modus wisselen, en een one-shot op zijn preload heeft een randuitfade.
    fn lees_geom(&self) -> Option<LeesGeom> {
        if self.pending_decay_frames.is_some() {
            return None;
        }
        let (loop_start, loop_end) = self.get_loop_points();
        let g = match &self.source {
            VoiceSampleSource::Full(sample) => {
                let len = sample.data.len();
                let (ls, le_raw) = match (loop_start, loop_end) {
                    (Some(a), Some(b)) if b > a && (b as usize) <= len => (a as usize, b as usize),
                    _ => (len / 4, len),
                };
                (false, len, len, ls, le_raw, true)
            }
            VoiceSampleSource::PreloadOnly { preload, .. } => {
                if self.one_shot {
                    return None;
                }
                let alen = preload.attack_data.len();
                let (ls, le_raw, volledige) = match (loop_start, loop_end) {
                    (Some(a), Some(b)) if b > a && (b as usize) <= alen => (a as usize, b as usize, true),
                    (Some(a), _) if (a as usize) + 1024 < alen => (a as usize, alen, false),
                    _ => (alen / 4, alen, false),
                };
                (true, alen, preload.total_samples, ls, le_raw, volledige)
            }
        };
        let (preload, len, total_len, ls, le_raw, volledige_loop) = g;
        if len < 2 || total_len == 0 {
            return None;
        }
        // Precies als read_voice_lr: het loop-einde geklemd op len-1.
        let le = le_raw.min(len - 1).max(ls + 1);
        let loop_len = le.saturating_sub(ls);
        let xfade = loop_xfade(le_raw.saturating_sub(ls), ls);
        Some(LeesGeom {
            preload, len, total_len, ls, le_raw, le, loop_len, xfade, volledige_loop,
            naad: loop_len > xfade && ls >= xfade,
        })
    }

    /// Eén blok samples lezen met de geometrie uit `lees_geom` (0.9.32).
    /// Rekent exact hetzelfde als `next_sample` per sample (envelope, loop-wrap
    /// met naad-crossfade, release/one-shot-einde, startbuffer-tekort,
    /// historie en leeftijd), maar zonder per sample de bron, de looppunten,
    /// de lengtes en de crossfade-breedte opnieuw te bepalen. `rates[f]` is de
    /// effectieve afspeelsnelheid van frame f (wind/tremulant inbegrepen); de
    /// basis-`rate` van de stem blijft ongemoeid. Bewezen gelijk aan de oude
    /// route in `snelle_leesroute_is_bitidentiek`.
    fn lees_blok(&mut self, g: &LeesGeom, rates: &[f64], uit_l: &mut [f32], uit_r: &mut [f32], licht: bool) {
        let (links, rechts): (&vpo_sampler::Monsters, Option<&vpo_sampler::Monsters>) = match &self.source {
            VoiceSampleSource::Full(s) => (&s.data, s.right.as_ref()),
            VoiceSampleSource::PreloadOnly { preload, .. } => (&preload.attack_data, preload.attack_right.as_ref()),
        };
        let len = g.len;
        // Voorwaarden voor de snelle route hieronder; ze dragen de `unsafe` van `hermite_stuk`. De vergelijking is
        // onwaar voor NaN, en beide kanalen moeten `len` monsters hebben (een beschadigde set kan ongelijke kanalen hebben).
        let rate_max = rates.iter().copied().fold(0.0f64, f64::max);
        let snel_mag = !licht && rate_max > 0.0 && rate_max.is_finite() && rates.iter().all(|r| *r >= 0.0)
            && len <= i32::MAX as usize && links.len() >= len && rechts.is_none_or(|r| r.len() >= len);
        // De lus hieronder wordt per soort opslag (C2) apart uitgeschreven: `data` en `right` hebben in elke tak een
        // vast type, dus er is per monster geen keuze. Voor f32 is de berekening dezelfde als vroeger.
        macro_rules! lus {
            ($data:expr, $right:expr) => {{
                let data = $data;
                let right = $right;
        let bn = rates.len();
        let mut f = 0usize;
        while f < bn {
            // Snelle route: een recht stuk zonder naad, einde, startbuffer-tekort of envelopewissel. `grens` ligt voor
            // al die gevallen, met twee stappen marge; de gewone route hieronder handelt de rand zelf af.
            let run = if !snel_mag || self.envelope != self.target_envelope || !(self.position >= 1.0) { 0 } else {
                let no_loop = self.releasing || self.one_shot;
                let mut grens = len as f64 - 3.0;
                if no_loop {
                    if self.one_shot { grens = grens.min(g.total_len as f64 - 2.0); }
                } else {
                    grens = grens.min(g.le as f64);
                    if g.naad { grens = grens.min(g.le as f64 - g.xfade as f64); }
                    if g.preload && !g.volledige_loop { grens = grens.min(g.le_raw as f64); }
                }
                let ruimte = (grens - self.position) / rate_max - 2.0;
                if ruimte > 0.0 { (ruimte as usize).min(bn - f) } else { 0 }
            };
            if run >= 8 {
                let mut idx = [0u32; MAX_BLOK_FRAMES];
                let mut fr = [0.0f32; MAX_BLOK_FRAMES];
                let run = run.min(MAX_BLOK_FRAMES);
                let mut p = self.position;
                for ((x, q), &r) in idx[..run].iter_mut().zip(fr[..run].iter_mut()).zip(&rates[f..f + run]) {
                    // SAFETY: 1 <= p < len - 3 (zie `grens`), ruim binnen i32.
                    let i = unsafe { p.to_int_unchecked::<i32>() };
                    *x = i as u32;
                    *q = (p - i as f64) as f32;
                    p += r;
                }
                self.position = p;
                let env = self.envelope;
                // SAFETY: 1 <= i en i + 2 < len voor elk frame van dit stuk.
                let ruw_l = unsafe { hermite_stuk(data, &idx[..run], &fr[..run], &mut uit_l[f..f + run]) };
                let ruw_r = match right {
                    Some(rd) => unsafe { hermite_stuk(rd, &idx[..run], &fr[..run], &mut uit_r[f..f + run]) },
                    None => { uit_r[f..f + run].copy_from_slice(&uit_l[f..f + run]); ruw_l }
                };
                self.hist_prev = (ruw_l.0 + ruw_r.0) * 0.5;
                self.hist_last = (ruw_l.1 + ruw_r.1) * 0.5;
                self.age_samples += run as u64;
                for v in uit_l[f..f + run].iter_mut() { *v *= env; }
                for v in uit_r[f..f + run].iter_mut() { *v *= env; }
                f += run;
                continue;
            }
            let rate = rates[f];
            // Envelope (zelfde stappen als next_sample).
            if self.envelope < self.target_envelope {
                self.envelope = (self.envelope + self.envelope_speed).min(self.target_envelope);
            } else if self.envelope > self.target_envelope {
                self.envelope = self.env_omlaag();
            }
            let no_loop = self.releasing || self.one_shot;
            if g.preload && !g.volledige_loop && !no_loop && !self.preload_wrapped
                && self.position + rate >= g.le_raw as f64
            {
                self.preload_wrapped = true;
                PRELOAD_UNDERRUNS.fetch_add(1, Ordering::Relaxed);
            }
            let (vl, vr) = if no_loop {
                // Uitspelen zonder loop (release / one-shot).
                let i = self.position as usize;
                if i >= len - 1 {
                    self.envelope = 0.0;
                    (0.0, 0.0)
                } else {
                    let frac = (self.position - i as f64) as f32;
                    let l = interp(data, i, frac, licht);
                    let r = match right { Some(rd) => interp(rd, i, frac, licht), None => l };
                    (l, r)
                }
            } else {
                if g.loop_len > 0 && self.position >= g.le as f64 {
                    self.position = g.ls as f64 + ((self.position - g.le as f64) % g.loop_len as f64);
                }
                let p = self.position;
                let i = p as usize;
                if i >= len - 1 {
                    self.position = g.ls as f64;
                    (0.0, 0.0)
                } else {
                    let frac = (p - i as f64) as f32;
                    let pl = interp(data, i, frac, licht);
                    let pr = match right { Some(rd) => interp(rd, i, frac, licht), None => pl };
                    let mut uit = (pl, pr);
                    if g.naad {
                        let dist = g.le as f64 - p;
                        if dist > 0.0 && dist < g.xfade as f64 {
                            let fade = (dist / g.xfade as f64) as f32;
                            let (w_primary, w_blended) = xfade_weights(fade);
                            let pre = g.ls as f64 - dist;
                            let j = pre as usize;
                            if j + 1 < len {
                                let pfrac = (pre - j as f64) as f32;
                                let bl = interp(data, j, pfrac, licht);
                                let br = match right { Some(rd) => interp(rd, j, pfrac, licht), None => bl };
                                uit = (pl * w_primary + bl * w_blended, pr * w_primary + br * w_blended);
                            }
                        }
                    }
                    uit
                }
            };
            self.position += rate;
            if self.one_shot && !self.releasing && self.position as usize + 1 >= g.total_len {
                self.releasing = true;
                self.target_envelope = 0.0;
                self.envelope = 0.0;
            }
            self.hist_prev = self.hist_last;
            self.hist_last = (vl + vr) * 0.5;
            self.age_samples += 1;
            uit_l[f] = vl * self.envelope;
            uit_r[f] = vr * self.envelope;
            f += 1;
        }
            }};
        }
        use vpo_sampler::BronRef as BR;
        match (links.bron(), rechts.map(|x| x.bron())) {
            (BR::F32(a), None) => lus!(a, None::<&[f32]>),
            (BR::F32(a), Some(BR::F32(b))) => lus!(a, Some(b)),
            (BR::F32(a), Some(BR::I16(b))) => lus!(a, Some(&b)),
            (BR::F32(a), Some(BR::I24(b))) => lus!(a, Some(&b)),
            (BR::I16(a), None) => lus!(&a, None::<&[f32]>),
            (BR::I16(a), Some(BR::F32(b))) => lus!(&a, Some(b)),
            (BR::I16(a), Some(BR::I16(b))) => lus!(&a, Some(&b)),
            (BR::I16(a), Some(BR::I24(b))) => lus!(&a, Some(&b)),
            (BR::I24(a), None) => lus!(&a, None::<&[f32]>),
            (BR::I24(a), Some(BR::F32(b))) => lus!(&a, Some(b)),
            (BR::I24(a), Some(BR::I16(b))) => lus!(&a, Some(&b)),
            (BR::I24(a), Some(BR::I24(b))) => lus!(&a, Some(&b)),
        }
    }
}

/// Hermite-interpolatie (zelfde formule als `interp`) over een recht stuk; geeft de laatste twee monsters terug.
///
/// # Safety
/// `idx`, `fr` en `uit` zijn even lang (minstens 2), en voor elke i in idx geldt 1 <= i en i + 2 < data.n().
#[inline(always)]
unsafe fn hermite_stuk<B: Bron + ?Sized>(data: &B, idx: &[u32], fr: &[f32], uit: &mut [f32]) -> (f32, f32) {
    for ((u, &i), &frac) in uit.iter_mut().zip(idx).zip(fr) {
        let i = i as usize;
        let xm1 = data.at_snel(i - 1);
        let x0 = data.at_snel(i);
        let x1 = data.at_snel(i + 1);
        let x2 = data.at_snel(i + 2);
        let c = (x1 - xm1) * 0.5;
        let v = x0 - x1;
        let w = c + v;
        let a = w + v + (x2 - x0) * 0.5;
        let b = w + a;
        *u = ((a * frac - b) * frac + c) * frac + x0;
    }
    let n = uit.len();
    (uit[n - 2], uit[n - 1])
}

/// Zie `PlayingVoice::lees_geom`.
#[derive(Clone, Copy, Debug)]
struct LeesGeom {
    /// Bron is een preload (anders de volledige opname).
    preload: bool,
    /// Lengte van wat er werkelijk in het geheugen staat (frames).
    len: usize,
    /// Lengte van de hele opname (voor het one-shot-einde).
    total_len: usize,
    ls: usize,
    /// Loop-einde vóór het klemmen (startbuffer-tekort, crossfade-breedte).
    le_raw: usize,
    /// Loop-einde geklemd op len-1, zoals read_voice_lr.
    le: usize,
    loop_len: usize,
    xfade: usize,
    volledige_loop: bool,
    /// Naad-crossfade mogelijk (loop langer dan de crossfade en genoeg aanloop).
    naad: bool,
}

/// Laat een net gestarte release-voice INFADEN naar `level` over `fade_ms` —
/// dezelfde duur waarmee de speelnoot uitfadet, zodat de twee samen één vloeiende
/// crossfade vormen. Zonder dit startte de release instant op vol niveau bovenop
/// de nog klinkende speelnoot: een niveausprong bij élk loslaten (op Friesach
/// gemeten als +4 dB en een viervoudige sample-sprong) — de "tik na loslaten".
#[inline]
fn crossfade_in(voice: &mut PlayingVoice, level: f32, fade_ms: f32, sample_rate: u32) {
    let frames = (fade_ms.max(1.0) * 0.001 * sample_rate as f32).max(8.0);
    voice.envelope = 0.0;
    voice.target_envelope = level;
    voice.envelope_speed = (level / frames).max(1e-7);
}

/// Korte noot met geschaalde release: infade EN staart-decay tegelijk, precies
/// zoals GrandOrgue's `GOSoundFader` (`Setup(gain, vel, crossfade)` gevolgd door
/// `StartDecreasingVolume(gain_decay_length)`). De opgaande helling blijft
/// `level / F` — complementair aan de uitfadende speelnoot — maar het DOEL zakt
/// naar het snijpunt van beide hellingen, T' = level·D/(F+D); vanaf daar loopt
/// de neergaande helling (`level/D`) door naar 0, wat nog D·D/(F+D) frames duurt.
///
/// Het oude gedrag startte de release instant op vol niveau bovenop de nog
/// klinkende speelnoot ("die twee doelen gaan niet samen") — een niveaubult van
/// enkele dB bij élke korte noot, en bij een kort aangeslagen slotakkoord op
/// álle pijpen tegelijk.
#[inline]
fn crossfade_in_with_decay(voice: &mut PlayingVoice, level: f32, fade_ms: f32, decay_ms: f32, sample_rate: u32) {
    let f = (fade_ms.max(1.0) * 0.001 * sample_rate as f32).max(8.0);
    let d = (decay_ms.max(1.0) * 0.001 * sample_rate as f32).max(8.0);
    let ratio = d / (f + d);
    // Zet eerst de volle infade (helling level/F), verlaag daarna het doel naar
    // het snijpunt: de helling blijft zo exact complementair aan de speelnoot.
    crossfade_in(voice, level, fade_ms, sample_rate);
    voice.target_envelope = level * ratio;
    voice.pending_decay_frames = Some((d * ratio).max(8.0) as u32);
}

/// Grens voor de uitklank van één register: de instelling van het orgel en die van de projectbron, de kortste geldt.
/// Een bron met een eigen grens sterft altijd natuurlijk uit (tweede waarde).
#[inline]
fn uitklank_voor(stop_id: u32, orgel_ms: u32, natuurlijk: bool, bronnen: &HashMap<u32, ProjectSourcePitch>) -> (u32, bool) {
    match bronnen.get(&stop_id).map_or(0, |b| b.uitklank_ms) {
        0 => (orgel_ms, natuurlijk),
        bron if orgel_ms == 0 => (bron, true),
        bron => (bron.min(orgel_ms), true),
    }
}

/// Hoe een losgelaten pijp uitklinkt: invoer voor [`start_uitklank`].
#[derive(Clone, Copy)]
struct Uitklank {
    /// Omhullende van de speelstem bij het loslaten.
    niveau: f32,
    note_ms: f32,
    midi_note: u8,
    /// Lengte van de gekozen loslaat-opname in seconden.
    release_secs: f32,
    /// Toetsduur waarvoor de opname bedoeld is (MaxKeyPressTime); None = na een lang aangehouden toon.
    opname_ms: Option<i32>,
    fade_ms: f32,
    /// Nagalm inkorten (0 = uit).
    grens_ms: u32,
    natuurlijk: bool,
}

/// Aandeel van de volle galm (amplitude) dat na `note_ms` in de ruimte is opgebouwd. In een ruimte met
/// nagalmtijd T groeit de galmenergie als 1 − 10^(−6t/T), en na het loslaten sterft zij altijd even snel uit.
/// De lengte van de loslaat-opname dient als schatting van T. Is de opname zelf na een korte toets gemaakt,
/// dan zit een deel van dat effect er al in; dat gaat eraf.
fn galmopbouw(note_ms: f32, release_secs: f32, opname_ms: Option<i32>) -> f32 {
    let t60_ms = release_secs.clamp(0.2, 8.0) * 1000.0;
    let energie = |ms: f32| 1.0 - 10f32.powf(-6.0 * ms.max(0.0) / t60_ms);
    let vol = match opname_ms {
        Some(ms) if ms > 0 => energie(ms as f32),
        _ => 1.0,
    };
    (energie(note_ms) / vol.max(1e-6)).clamp(0.0, 1.0).sqrt()
}

/// Start de infade van een loslaat-stem en legt vast hoe hij uitsterft.
fn start_uitklank(rv: &mut PlayingVoice, u: Uitklank, sample_rate: u32) {
    let (gain, kort) = scaled_release_params(u.note_ms, u.midi_note, u.release_secs);
    if !u.natuurlijk {
        let level = (u.niveau * gain).clamp(0.05, 1.0);
        // Korte noot: staart actief afbouwen; infade en afbouw gecombineerd zoals GOSoundFader. Een lange noot
        // krijgt een échte crossfade: de release komt op terwijl de speelnoot uitfadet, met DEZELFDE duur (anders
        // een niveausprong bij elk loslaten; gemeten: +4 dB, |dx| ×4). Nagalm inkorten: de kortste afbouw geldt.
        match begrens_uitklank(kort, u.grens_ms) {
            Some(ms) => crossfade_in_with_decay(rv, level, u.fade_ms, ms, sample_rate),
            None => crossfade_in(rv, level, u.fade_ms, sample_rate),
        }
        return;
    }
    let level = (u.niveau * gain.min(galmopbouw(u.note_ms, u.release_secs, u.opname_ms))).clamp(0.05, 1.0);
    crossfade_in(rv, level, u.fade_ms, sample_rate);
    rv.staart_frames = u.release_secs * sample_rate as f32;
    // Nagalm inkorten: de opname daalt zelf al 60 dB over haar lengte; alleen wat daar nog bij moet om binnen de
    // grens op −60 dB te komen, wordt als vaste demping per frame toegevoegd.
    let opname_ms = u.release_secs * 1000.0;
    if u.grens_ms > 0 && (u.grens_ms as f32) < opname_ms {
        let g = u.grens_ms as f32;
        let frames = (sample_rate as f32 * 0.001 * g * opname_ms / (opname_ms - g)).max(8.0);
        rv.env_mul = 10f32.powf(-3.0 / frames);
        rv.pending_decay_frames = Some(frames.min(u32::MAX as f32) as u32);
    }
}

/// De langste toetsduur-release (max_ms ≥ 0) van een pijp, voor als de
/// standaard-release niet geladen is (0.9.40): een aanslagbestand zonder
/// cue-marker levert geen eigen release-segment op.
fn langste_getimede_release(
    meta: &std::collections::HashMap<(u32, u32), Vec<(i32, u32)>>,
    stop_id: u32,
    vpipe: u32,
) -> Option<u32> {
    let zoek = |vp: u32| meta.get(&(stop_id, vp))
        .and_then(|l| l.iter().rev().find(|(m, _)| *m >= 0).map(|(_, k)| *k));
    zoek(vpipe).or_else(|| zoek(vpipe & !TREM_FLAG))
}

/// Toetsduur waarvoor de gekozen loslaat-opname bedoeld is; None bij de standaard-release (na een lange toon).
fn opname_toetsduur(meta: &std::collections::HashMap<(u32, u32), Vec<(i32, u32)>>, release_key: (u32, u32)) -> Option<i32> {
    let (stop_id, key) = release_key;
    let vpipe = key & !RELEASE_PIPE_FLAG & !(0x7 << 24);
    let zoek = |vp: u32| meta.get(&(stop_id, vp))
        .and_then(|l| l.iter().find(|(m, k)| *k == key && *m > 0).map(|(m, _)| *m));
    zoek(vpipe).or_else(|| zoek(vpipe & !TREM_FLAG))
}

/// GrandOrgue's automatische release-crossfade-duur (ms) per MIDI-noot
/// (`get_fader_length`): 184 ms onder noot 42, 6 ms boven noot 86, lineair
/// ertussen; 46 ms wanneer de noot onbekend is.
#[inline]
fn release_fade_ms(midi_note: u8) -> f32 {
    let n = midi_note as f32;
    if midi_note == 0 {
        46.0
    } else if n < 42.0 {
        184.0
    } else if n > 86.0 {
        6.0
    } else {
        184.0 - (n - 42.0) * 178.0 / 44.0
    }
}

/// Eén stuk opruimwerk voor de janitor-thread (het `gc_tx`-kanaal in `start`).
/// `Boxed` is de algemene route voor grote structuren (oude sample-maps, een
/// hele stemmenlijst bij een orgelwissel). `Sample` en `Preload` dragen de Arc
/// van één losse sample rechtstreeks — zonder Box, dus zonder allocatie in de
/// audio-callback — voor het pad dat per eindigende stem kan lopen.
/// De velden worden nergens gelezen: ze bestaan om op de janitor-thread
/// gedropt te worden (vandaar de dead_code-uitzondering).
#[allow(dead_code)]
enum GcItem {
    Boxed(Box<dyn std::any::Any + Send>),
    /// Een gedeelde kaart (oude generatie). De omzetting van `Arc<T>` naar `Arc<dyn Any>` alloceert niet (D1).
    Gedeeld(Arc<dyn std::any::Any + Send + Sync>),
    Sample(SampleRef),
    Preload(Arc<PreloadBuffer>),
}

/// Waarde die alleen de audio-callback gebruikt (D1, fase 4). Vervangt een `Arc<RwLock<T>>` waar geen andere thread
/// bij kon: dezelfde methodenamen (`read`/`write`), maar zonder lock — gewoon `&T` en `&mut T`, gecontroleerd door de
/// compiler. `uit` pakt de bestaande `Arc<RwLock<T>>` één keer uit, buiten de callback.
pub(crate) struct Eigen<T>(T);

impl<T> Eigen<T> {
    /// Pakt een lock uit waar niemand anders meer een verwijzing naar heeft (anders is het een programmeerfout).
    fn uit(a: Arc<RwLock<T>>) -> Self {
        match Arc::try_unwrap(a) {
            Ok(l) => Eigen(l.into_inner()),
            Err(_) => panic!("Eigen::uit: de waarde wordt nog door een andere thread gedeeld"),
        }
    }
    #[inline(always)]
    fn read(&self) -> &T {
        &self.0
    }
    #[inline(always)]
    fn write(&mut self) -> &mut T {
        &mut self.0
    }
}

/// Afvoerluik van de audio-callback naar de janitor-thread: de zender plus de
/// wachtrij voor wat de janitor even niet aankon (kanaal vol). Dat wordt
/// vastgehouden en de volgende callback opnieuw aangeboden — NOOIT inline
/// gedropt, want dat is precies de drop-storm die de janitor voorkomt.
///
/// Waarom óók per stem (0.7.40): boven de RAM-kap (`SAMPLES_BYTES_CAP`) haalt
/// de eviction de Arc netjes uit de samples-map en stuurt die naar de janitor,
/// maar een KLINKENDE pijp houdt intussen zijn eigen `SampleRef` vast en de
/// decode_cache bewaart alleen een Weak. Eindigt zo'n stem, dan was het
/// verwijderen uit de stemmenlijst de plek waar de LAATSTE Arc viel: een
/// `Vec<f32>` van 1-3 MB gaat dan via HeapFree/NtFreeVirtualMemory terug naar
/// het systeem (honderden pagina's plus TLB-shootdowns, ~50-150 µs per stuk).
/// Bij een akkoordloslating waarbij 5-10 stemmen in dezelfde callback eindigen
/// is dat 0,5-3 ms — ruim over een blok van 32 frames. Daarom gaat de bron van
/// elke verdwijnende stem eerst langs [`GcSink::dispose_voice`].
struct GcSink {
    tx: Sender<GcItem>,
    backlog: Vec<GcItem>,
}

impl GcSink {
    fn new(tx: Sender<GcItem>) -> Self {
        // Vooraf gereserveerd: een push in de wachtrij mag in de callback
        // normaal gesproken geen allocatie kosten.
        Self { tx, backlog: Vec::with_capacity(64) }
    }

    /// Eén item afvoeren; bij een vol kanaal in de wachtrij (nooit droppen).
    #[inline]
    fn send(&mut self, item: GcItem) {
        if let Err(e) = self.tx.try_send(item) {
            self.backlog.push(e.into_inner());
        }
    }

    /// Grote structuur (oude map, hele stemmenlijst) afvoeren. De Box is hier
    /// één kleine allocatie op het zeldzame orgelwissel-pad, niet per stem.
    fn send_boxed<T: std::any::Any + Send>(&mut self, garbage: T) {
        self.send(GcItem::Boxed(Box::new(garbage)));
    }

    /// Gedeelde kaart afvoeren zonder allocatie (D1): valt de laatste verwijzing, dan gebeurt dat op de janitor.
    fn send_arc<T: std::any::Any + Send + Sync>(&mut self, garbage: Arc<T>) {
        self.send(GcItem::Gedeeld(garbage));
    }

    /// Iets dat al in een `Box` zit afvoeren, zonder nieuwe Box (D1).
    fn send_box<T: std::any::Any + Send>(&mut self, garbage: Box<T>) {
        self.send(GcItem::Boxed(garbage));
    }

    /// Achtergestelde items alsnog aanbieden (één keer per callback).
    fn flush_backlog(&mut self) {
        while let Some(item) = self.backlog.pop() {
            if let Err(e) = self.tx.try_send(item) {
                self.backlog.push(e.into_inner());
                break;
            }
        }
    }

    /// Laat een `SampleRef` los die de callback niet meer nodig heeft. Houdt
    /// de samples-map of een klinkende stem de Arc nog vast, dan is loslaten
    /// alleen een tellerdecrement en gebeurt dat gewoon hier. Zijn wij de
    /// LAATSTE houder, dan gaat de Arc naar de janitor — de eigenlijke
    /// deallocatie hoort niet in de callback.
    #[inline]
    fn dispose_sample(&mut self, sample: SampleRef) {
        if Arc::strong_count(&sample) > 1 {
            return; // alleen een teller: de data blijft leven
        }
        self.send(GcItem::Sample(sample));
    }

    /// Idem voor een preload-buffer (attack-fragment, honderden kB).
    #[inline]
    fn dispose_preload(&mut self, preload: Arc<PreloadBuffer>) {
        if Arc::strong_count(&preload) > 1 {
            return;
        }
        self.send(GcItem::Preload(preload));
    }

    /// Voert een verdwenen stem af: de bron gaat langs de laatste-houder-check,
    /// de rest van de stem is plat en kost niets.
    #[inline]
    fn dispose_voice(&mut self, voice: PlayingVoice) {
        match voice.source {
            VoiceSampleSource::Full(sample) => self.dispose_sample(sample),
            VoiceSampleSource::PreloadOnly { preload, .. } => self.dispose_preload(preload),
        }
    }
}

/// Verwijdert uitgeklonken stemmen uit de lijst — stabiele volgorde, geen
/// allocatie — en voert hun bron af via `gc` (zie [`GcSink::dispose_voice`]).
/// Vervangt de kale `retain`, die de laatste Arc van een geëvicte sample ín de
/// callback liet vallen.
#[inline]
fn remove_finished_voices(voices: &mut Vec<PlayingVoice>, gc: &mut GcSink) {
    for v in voices.extract_if(.., |v| v.is_finished()) {
        gc.dispose_voice(v);
    }
}

/// Voeg een voice toe met respect voor [`MAX_LIVE_VOICES`]. Zit de Vec vol, dan
/// wordt eerst de "goedkoopste" voice gestolen: bij voorkeur een al uitklinkende
/// (releasing) voice, en daarbinnen die met het laagste envelope-niveau — dus de
/// minst hoorbare. `swap_remove` is O(1); de mix-lus en `retain` zijn ongevoelig
/// voor de volgorde. Alleen wanneer de grens bereikt is doen we de O(n)-scan.
/// Een direct verwijderd slachtoffer gaat via `gc` (zie [`GcSink`]): is die
/// stem de laatste houder van zijn sample, dan valt de Arc niet hier maar op
/// de janitor-thread.
#[inline]
fn push_voice_capped(voices: &mut Vec<PlayingVoice>, v: PlayingVoice, sample_rate: u32, cap: usize, gc: &mut GcSink) -> bool {
    let cap = cap.clamp(MIN_LIVE_VOICES, MAX_LIVE_VOICES);
    // Geeft terug of een one-shot-stem (staart) direct is verwijderd, zodat
    // de staarttelling van de callback (0.7.74) kan meetellen.
    let mut one_shot_weg = false;
    if voices.len() >= cap {
        // Een net gestarte stem (< 20 ms) is nooit slachtoffer — anders stal
        // een tutti-akkoord zijn eigen zojuist aangeslagen pijpen (hoorbaar
        // "wegvallen" van noten, feedback sampleset-maker). Zijn álle stemmen
        // zo jong, dan toch de minst hoorbare kiezen: de kap blijft hard.
        let min_age = (sample_rate as u64 / 50).max(1);
        let victim = pick_victim(voices, min_age).or_else(|| pick_victim(voices, 0));
        if let Some(i) = victim {
            if voices.len() >= cap + 64 || (voices[i].releasing && voices[i].envelope < 0.01) {
                // Harde noodgrens of al (bijna) stil: direct weg.
                let stolen = voices.swap_remove(i);
                one_shot_weg = stolen.one_shot;
                gc.dispose_voice(stolen);
            } else {
                // Hoorbaar klinkend: korte fade i.p.v. harde knip (klik,
                // auditbevinding 54); telt heel even boven de kap mee.
                let ms = if voices[i].one_shot { 30.0 } else { 20.0 };
                voices[i].release_ms(ms, sample_rate);
            }
        }
    }
    voices.push(v);
    one_shot_weg
}

/// Mag de commando-afvoer doorgaan? (0.7.74) Altijd tot de vloer (`vloer`
/// eenheden); daarboven zolang de verstreken tijd plus de mengtijd van de
/// vorige callback plus de geschatte mengkost van de in déze callback
/// gestarte eenheden (periode/512 per eenheid: de één-stuk-meting van 0.7.49,
/// ~1024 stemmen ≈ twee perioden) onder 85 % van de periode blijft, én de
/// afvoer zelf niet meer dan de helft van de periode opeist. Vanuit stilte
/// start één callback zo hooguit ~340 eenheden; een tutti van duizenden
/// NoteOns is in enkele tientallen ms binnen. Puur, dus testbaar.
pub(crate) fn drain_mag_door(elapsed_ns: u64, periode_ns: u64, prev_mix_ns: u64, spawns_done: usize, vloer: usize) -> bool {
    if spawns_done < vloer { return true; }
    if periode_ns == 0 { return false; }
    let mengkost_nieuw = (spawns_done as u64).saturating_mul(periode_ns / 512);
    elapsed_ns.saturating_add(prev_mix_ns).saturating_add(mengkost_nieuw) < periode_ns / 100 * 85
        && elapsed_ns < periode_ns / 2
}

/// Slachtofferkeuze bij een volle kap, in oplopende hoorbaarheid (GrandOrgue-
/// stijl "oldest first" voor klinkende pijpen):
///  (a) al uitklinkende release-staarten, stilste eerst;
///  (b) overige release-staarten, oudste eerst;
///  (c) uitklinkende (losgelaten) pijpen, stilste eerst;
///  (d) klinkende pijpen, oudste eerst.
/// Stemmen jonger dan `min_age` output-samples doen niet mee.
fn pick_victim(voices: &[PlayingVoice], min_age: u64) -> Option<usize> {
    let mut best: Option<(u8, f32, usize)> = None;
    for (i, ex) in voices.iter().enumerate() {
        if ex.age_samples < min_age {
            continue;
        }
        let (class, score) = match (ex.one_shot, ex.releasing) {
            (true, true) => (0u8, ex.envelope),
            (true, false) => (1u8, -(ex.age_samples as f32)),
            (false, true) => (2u8, ex.envelope),
            (false, false) => (3u8, -(ex.age_samples as f32)),
        };
        let better = match best {
            None => true,
            Some((bc, bs, _)) => class < bc || (class == bc && score < bs),
        };
        if better {
            best = Some((class, score, i));
        }
    }
    best.map(|b| b.2)
}

/// Geschaalde releases bij staccato (GrandOrgue m_IsScaledReleases, fase C).
/// Geeft (gain-schaal voor het startniveau, optionele staart-decay in ms):
/// - noot losgelaten tijdens de (geschatte) aanslag: release-gain 0,2..1,0;
/// - korte noot: de kerkgalm in de release-opname is nog niet opgebouwd
///   ("time to full reverb", 100-350 ms afhankelijk van de release-lengte) —
///   de staart wordt dan actief weggefaded (200 ms .. 6 s, evenredig met de
///   nootduur). Lange noten: (1.0, None) — volledig natuurlijk gedrag.
fn scaled_release_params(note_ms: f32, midi_note: u8, release_secs: f32) -> (f32, Option<f32>) {
    // Aanslagduur-schatting per toonhoogte: 50 ms boven MIDI 96, 500 ms onder
    // MIDI 24, lineair ertussen; onbekende noot -> gemiddelde pijp (60).
    let k = if midi_note == 0 || midi_note > 133 { 60 } else { midi_note };
    let attack_ms = if k >= 96 {
        50.0
    } else if k < 24 {
        500.0
    } else {
        500.0 + (24.0 - k as f32) * 6.25
    };
    let mut gain = 1.0f32;
    if note_ms < attack_ms {
        let ai = (note_ms / attack_ms).clamp(0.0, 1.0);
        gain = 0.2 + 0.8 * (2.0 * ai - ai * ai);
    }
    let ttfr = (60.0 * release_secs + 40.0).clamp(100.0, 350.0);
    let decay = if note_ms < ttfr {
        Some(ttfr + 6000.0 * note_ms / ttfr)
    } else {
        None
    };
    (gain, decay)
}

/// Begrens het aantal gelijktijdige release-staarten (one-shot voices): een
/// vol-werk-loslating op een natte GO-set spawnde per pijp × register een
/// release-voice (200+ in één klap, >600 stemmen totaal) — de mix verzoop,
/// het kraakte en de afbouw duurde heel lang. Boven het budget maakt de
/// OUDSTE bestaande staart versneld plaats (250 ms fade) voor de nieuwe.
///
/// Slachtofferkeuze (GrandOrgue-stijl, `GOSoundSamplerPlayer::ProcessSampler`:
/// boven de zachte polyfonie-grens faden alleen staarten die al even lopen):
///  - alleen one-shot staarten die NIET al aan het uitfaden zijn;
///  - minstens 20 ms oud (zelfde jongeren-bescherming als `push_voice_capped`);
///  - infade helemaal klaar (`envelope >= target_envelope`) en geen uitgestelde
///    staart-decay meer open;
///  - daarbinnen de OUDSTE.
///
/// De oude keuze ("laagste envelope") koos gegarandeerd de zojuist gespawnde
/// release: die staat door `crossfade_in` op envelope 0,0, terwijl natuurlijke
/// staarten op hun startniveau blijven (de afname zit in de sampledata). Bij een
/// akkoord-loslating onder budgetdruk overleefde daardoor alleen de láátst
/// gespawnde staart — spawn 2 doodde spawn 1, spawn 3 doodde spawn 2 — en klonk
/// een slotakkoord na een staccato-passage vrijwel zonder nagalm.
const MAX_RELEASE_VOICES: usize = 160;
/// Bovengrens van het staartbudget, LOS van de polyfonie-kap (0.9.28). Tot
/// 0.9.27 groeide het budget mee met de kap (`cap/3`): wie de kap op het
/// maximum (32768) zette, kreeg een staartbudget van ~10900 en dus feitelijk
/// geen begrenzing meer — release-staarten van een natte set stapelden
/// ongeremd op tot >2000 stemmen, de mix verzoop en het kraakte, terwijl de
/// gebruiker dacht "zonder vol orgel" te spelen (het waren uitstervende
/// staarten, geen registers). Het staartbudget hoort bij wat muzikaal
/// hoorbaar is, niet bij hoeveel noten je tegelijk mág aanslaan: played-
/// stemmen blijven volledig vrij tot de kap, maar uitstervende staarten
/// blijven altijd begrensd. 512 verwerkt een volledige vol-werk-loslating van
/// een grote set ruim en houdt de runaway tegen. Onder deze grens is het
/// gedrag identiek aan voorheen (standaardkap 1024 → budget 341).
const MAX_RELEASE_VOICE_BUDGET: usize = 512;
fn budget_release_voices(voices: &mut Vec<PlayingVoice>, sample_rate: u32, cap: usize) {
    let count = voices.iter().filter(|v| v.one_shot).count();
    budget_release_voices_met(voices, sample_rate, cap, count);
}

/// Als `budget_release_voices`, met het aantal one-shot-stemmen (staarten)
/// meegegeven: de callback telt het één keer per ronde (0.7.74) in plaats van
/// een O(stemmen)-scan bij elke stemstart.
fn budget_release_voices_met(voices: &mut Vec<PlayingVoice>, sample_rate: u32, cap: usize, count: usize) {
    // Staartbudget schaalt met de kap (minimaal het oude 160), maar is sinds
    // 0.9.28 afgetopt op een vaste bovengrens die LOSSTAAT van de kap: een
    // zeer hoge kap (tot 32768) laat je veel noten tegelijk aanslaan zonder
    // dat uitstervende release-staarten ongeremd mogen opstapelen. Daarnaast
    // een zachte limiet à la GrandOrgue: boven 80% van de kap maakt bij elke
    // nieuwe stem eerst onhoorbaar een staart plaats, zodat klinkende pijpen
    // pas als allerlaatste gestolen worden. Die klep blijft wél aan de kap
    // gekoppeld — hij hoort vlak onder de harde kap te werken, bij elke kap.
    if NATUURLIJKE_UITKLANK.load(Ordering::Relaxed) {
        budget_zachtste_staart(voices, sample_rate, cap, count);
        return;
    }
    let budget = (cap / 3).max(MAX_RELEASE_VOICES).min(MAX_RELEASE_VOICE_BUDGET);
    let soft_limit = cap * 4 / 5;
    if count < budget && voices.len() < soft_limit {
        return;
    }
    let min_age = (sample_rate as u64 / 50).max(1);
    let mut oldest: Option<usize> = None;
    let mut oldest_age = 0u64;
    for (i, v) in voices.iter().enumerate() {
        if !v.one_shot || v.releasing || v.pending_decay_frames.is_some() {
            continue;
        }
        if v.age_samples < min_age || v.envelope < v.target_envelope {
            continue;
        }
        if oldest.is_none() || v.age_samples > oldest_age {
            oldest_age = v.age_samples;
            oldest = Some(i);
        }
    }
    if let Some(i) = oldest {
        // 250 ms, zoals GrandOrgue's polyfonie-limiter (die gebruikt 370 ms):
        // kort genoeg om CPU te winnen, lang genoeg om onhoorbaar te blijven.
        voices[i].release_ms(250.0, sample_rate);
    }
}

/// Staartbudget bij natuurlijke uitklank: niet de oudste maar de ZACHTSTE staart maakt plaats, en over 600 ms in
/// plaats van 250. Zo verdwijnt wat onder de rest al wegvalt, en blijft een lange basstaart staan. Het budget is de
/// helft van de kap (met dezelfde vaste bovengrens), want staarten van korte noten blijven nu langer klinken.
fn budget_zachtste_staart(voices: &mut [PlayingVoice], sample_rate: u32, cap: usize, count: usize) {
    let budget = (cap / 2).clamp(MAX_RELEASE_VOICES, MAX_RELEASE_VOICE_BUDGET);
    if count < budget && voices.len() < cap * 4 / 5 {
        return;
    }
    let min_age = (sample_rate as u64 / 50).max(1);
    let mut zachtste: Option<(usize, f32)> = None;
    for (i, v) in voices.iter().enumerate() {
        if !v.one_shot || (v.releasing && v.env_mul == 0.0) || v.pending_decay_frames.is_some()
            || v.age_samples < min_age || v.envelope < v.target_envelope
        {
            continue;
        }
        // Geschatte luidheid: omhullende × verloop van de opname. (1−x)^5 benadert −60 dB over de lengte en kost
        // drie vermenigvuldigingen; dit loopt bij elke stemstart over alle stemmen.
        let rest = if v.staart_frames > 0.0 { (1.0 - v.age_samples as f32 / v.staart_frames).max(0.0) } else { 1.0 };
        let r2 = rest * rest;
        let luid = v.envelope * r2 * r2 * rest;
        if zachtste.is_none_or(|(_, l)| luid < l) {
            zachtste = Some((i, luid));
        }
    }
    if let Some((i, _)) = zachtste {
        voices[i].release_ms(600.0, sample_rate);
    }
}

/// Voeg een reeks nieuwe stemmen toe zoals de commandolus dat overal doet: vóór
/// ELKE push eerst het staartbudget bijstellen ([`budget_release_voices`]) en
/// daarna de polyfonie-kap toepassen ([`push_voice_capped`]). De volgorde is
/// wezenlijk: het staartbudget kiest een onhoorbaar slachtoffer, de kap een
/// hoorbaar — doe je het budget maar één keer vooraf, dan staat de kap er bij
/// een burst alsnog alleen voor en worden klinkende pijpen gestolen.
///
/// Geeft het aantal toegevoegde stemmen terug, zodat de aanroeper dat als
/// werkeenheden op het spawn-budget van de callback kan boeken.
#[inline]
fn push_voices_budgeted(
    voices: &mut Vec<PlayingVoice>,
    new_voices: &mut Vec<PlayingVoice>,
    sample_rate: u32,
    cap: usize,
    gc: &mut GcSink,
) -> usize {
    // Leegmaken zonder de buffer op te geven (D1): de aanroeper hergebruikt hem.
    let n = new_voices.len();
    for v in new_voices.drain(..) {
        budget_release_voices(voices, sample_rate, cap);
        push_voice_capped(voices, v, sample_rate, cap, gc);
    }
    n
}

/// Langste menging aan de lusnaad, in monsters van de opname: 10 ms bij 48 kHz, 5 ms bij 96 kHz.
/// Tot 0.9.58 was dit een halve seconde (24 000). Over zo'n lang venster loopt de fase tussen het lus-einde en
/// het stuk vóór het lus-begin bij een deel van de pijpen weg; vlak bij de naad liggen ze vrijwel altijd in fase
/// (gemeten in drie sets: gelijkenis over de laatste 10 ms 1,00). Kort mengen blijft dus binnen het stuk waar de
/// twee op elkaar lijken.
const LUS_MENG_MAX: usize = 480;

/// Crossfade length for a loop of `loop_len` samples whose start is at index `ls`:
/// kort (`LUS_MENG_MAX`), bounded by half the loop and by the available pre-loop data (`ls`).
/// GEEN ondergrens meer: de oude .clamp(256, …) kon bij weinig pre-loop-data
/// (ls < 256) een xfade GROTER dan ls opleveren, waarna read_voice de blend
/// helemaal oversloeg (guard `ls >= xfade`) — een harde naad die elke
/// loop-omloop tikte. Een korte blend is altijd beter dan géén.
#[inline]
fn loop_xfade(loop_len: usize, ls: usize) -> usize {
    (loop_len / 2).min(ls).min(LUS_MENG_MAX)
}

/// Maximaal aantal fysieke uitgangskanalen waarvoor galm-gewichten worden
/// bijgehouden (ruim boven elke praktijkkaart; 8 bij een GIGAPORT eX).
/// Plafond voor het aantal uitgangskanalen van de galm-weging. Verhoogd van
/// 64 naar 1024 (0.7.48): de weegtabellen zijn vaste arrays die één keer per
/// callback berekend worden, dus 2 × 1024 floats (8 kB) kost niets, en
/// meerkanaals-interfaces boven de 64 uitgangen bestaan.
const MAX_OUT_CH: usize = 1024;

/// Galm-gewicht per fysiek uitgangskanaal, afgeleid uit de effectieve
/// divisie-routing: de galm hoort te klinken uit dezélfde luidsprekers als het
/// droge signaal, in dezélfde verhouding.
///
/// Per échte divisie (0..n_divs) worden de (L,R)-paren geparseerd zoals de
/// droge routering dat doet (even index = L, oneven = R, los laatste kanaal =
/// mono); een lege of volledig buiten het apparaat vallende lijst valt — net
/// als droog — terug op het voorste paar. Elke divisie draagt `1/n_divs` bij
/// aan de kanalen die zíj gebruikt. Daardoor geldt:
///   * alle divisies op één paar (hoofdtelefoonprofiel) → dat paar krijgt de
///     volledige galm, de overige kanalen niets;
///   * elke divisie op een eigen paar → elk paar 1/n, samen precies één keer
///     de galm (geen N-voudige optelling die alles te nat maakt);
///   * overlappende routings → een gedeeld kanaal telt per divisie één keer,
///     dus geen dubbele galm op dat kanaal.
/// Vaste arrays: geen heap-allocatie op de audio-thread.
/// Retourneert (gewicht_links, gewicht_rechts, aantal_actieve_kanalen).
fn wet_channel_weights(
    out_chans: &[Vec<u16>],
    n_divs: usize,
    channels: usize,
) -> ([f32; MAX_OUT_CH], [f32; MAX_OUT_CH], usize) {
    let mut wl = [0.0f32; MAX_OUT_CH];
    let mut wr = [0.0f32; MAX_OUT_CH];
    let ch = channels.min(MAX_OUT_CH);
    if ch == 0 { return (wl, wr, 0); }
    let divs = n_divs.max(1);
    let share = 1.0 / divs as f32;
    let mut hoogste = 0usize;
    for idx in 0..divs {
        let mut routed = false;
        if let Some(list) = out_chans.get(idx) {
            let mut i = 0;
            while i < list.len() {
                let lc = list[i] as usize;
                let rc = if i + 1 < list.len() { Some(list[i + 1] as usize) } else { None };
                match rc {
                    // Volwaardig (L,R)-paar binnen het apparaat.
                    Some(rc) if lc < ch && rc < ch => {
                        wl[lc] += share; wr[rc] += share;
                        hoogste = hoogste.max(lc + 1).max(rc + 1);
                        routed = true;
                    }
                    // Eén helft valt buiten het apparaat, of een los laatste
                    // kanaal: de overgebleven kant krijgt de gesomde (mono)
                    // galm — net zoals droog daar mono terechtkomt.
                    Some(rc) => {
                        let keep = if lc < ch { Some(lc) } else if rc < ch { Some(rc) } else { None };
                        if let Some(c) = keep {
                            wl[c] += share * 0.5; wr[c] += share * 0.5;
                            hoogste = hoogste.max(c + 1);
                            routed = true;
                        }
                    }
                    None => {
                        if lc < ch {
                            wl[lc] += share * 0.5; wr[lc] += share * 0.5;
                            hoogste = hoogste.max(lc + 1);
                            routed = true;
                        }
                    }
                }
                i += if rc.is_some() { 2 } else { 1 };
            }
        }
        if !routed {
            // Geen (bruikbare) routing: voorste paar, gelijk aan het droge pad.
            if ch >= 2 {
                wl[0] += share; wr[1] += share;
                hoogste = hoogste.max(2);
            } else {
                wl[0] += share * 0.5; wr[0] += share * 0.5;
                hoogste = hoogste.max(1);
            }
        }
    }
    (wl, wr, hoogste.min(ch))
}

/// Zwelkast-DSP (pure functies, unit-getest): smoothing van de pedaalstand,
/// volume en logaritmische filtermapping. Gebruikt door de render-lus per
/// MIX_BLOCK; niets hiervan hoort in de per-frame-lus.
pub(crate) mod swell_dsp {
    /// Tijdconstante van de zwel-smoothing (s): ~20 ms voor de volle weg,
    /// snel genoeg voor een ruk aan de trede, traag genoeg tegen zipper/tikken.
    pub const TAU_S: f32 = 0.020;
    /// Vanaf deze (gesmoothede) stand wordt het low-pass-filter overgeslagen
    /// (kast open, of divisie zonder zwelkast die altijd op 1.0 staat).
    pub const BYPASS_ABOVE: f32 = 0.999;

    /// One-pole-coëfficiënt voor een blok van `frames` frames.
    pub fn block_alpha(frames: usize, sample_rate: u32, tau_s: f32) -> f32 {
        let sr = sample_rate.max(1) as f32;
        let tau = tau_s.max(1e-4);
        (1.0 - (-(frames.max(1) as f32) / (tau * sr)).exp()).clamp(0.0, 1.0)
    }

    /// Eén smoothing-stap richting `target`; snapt op het doel zodra het
    /// verschil onhoorbaar klein is (voorkomt eeuwig 'bijna'-rekenen).
    pub fn smooth_step(g: f32, target: f32, alpha: f32) -> f32 {
        let next = g + (target - g) * alpha;
        if (next - target).abs() < 1e-4 { target } else { next }
    }

    /// Lineair volume bij pedaalstand `g` (0 = dicht → min_db, 1 = open → 0 dB).
    pub fn volume(min_db: f32, g: f32) -> f32 {
        10.0_f32.powf(min_db * (1.0 - g.clamp(0.0, 1.0)) / 20.0)
    }

    /// Logaritmische cutoff-mapping: `cutoff_closed` bij dicht, 20 kHz bij open;
    /// halverwege het meetkundig gemiddelde (lineair lag de cutoff bij 0,5 al
    /// op ~10 kHz, dus het timbre-effect zat vrijwel geheel onderin de weg).
    pub fn cutoff_hz(cutoff_closed: f32, g: f32) -> f32 {
        let c = cutoff_closed.clamp(20.0, 20000.0);
        c * (20000.0 / c).powf(g.clamp(0.0, 1.0))
    }
}

#[cfg(test)]
#[path = "audio_tests/swell_dsp_tests.rs"]
mod swell_dsp_tests;

#[cfg(test)]
#[path = "audio_tests/wet_weights_tests.rs"]
mod wet_weights_tests;

/// 4-punts Catmull-Rom/Hermite-interpolatie rond index `i` (leest i-1..i+2,
/// geklemd op de bufferranden). Lineaire interpolatie gaf bij fractionele
/// afspeelsnelheden (48kHz-set op een 44,1kHz-apparaat: rate≈1.088, en bij
/// temperament-/tremulant-detune) hoorbare aliasing/dofheid op heldere
/// registers; Hermite onderdrukt dat sterk voor ~5 extra mul/adds per sample.
/// Bij frac==0 (rate exact 1.0) is de uitkomst bit-exact data[i].
#[inline]
fn hermite4<B: Bron + ?Sized>(data: &B, i: usize, frac: f32) -> f32 {
    if frac == 0.0 {
        return data.at(i);
    }
    let n = data.n();
    let xm1 = data.at(i.saturating_sub(1));
    let x0 = data.at(i);
    let x1 = data.at((i + 1).min(n - 1));
    let x2 = data.at((i + 2).min(n - 1));
    let c = (x1 - xm1) * 0.5;
    let v = x0 - x1;
    let w = c + v;
    let a = w + v + (x2 - x0) * 0.5;
    let b = w + a;
    ((a * frac - b) * frac + c) * frac + x0
}

/// Lineaire (2-punts) interpolatie: ~2× lichter dan [`hermite4`], ingezet onder
/// piekbelasting (zie `MengBlok::licht`, 0.9.30). Twee array-lezingen en één
/// FMA i.p.v. vier lezingen en een cubische Horner-evaluatie.
#[inline]
fn linear2<B: Bron + ?Sized>(data: &B, i: usize, frac: f32) -> f32 {
    if frac == 0.0 {
        return data.at(i);
    }
    let x0 = data.at(i);
    let x1 = data.at((i + 1).min(data.n() - 1));
    x0 + (x1 - x0) * frac
}

/// Interpoleer op positie `i`+`frac`: cubisch (standaard) of lineair (licht).
#[inline]
fn interp<B: Bron + ?Sized>(data: &B, i: usize, frac: f32, licht: bool) -> f32 {
    if licht { linear2(data, i, frac) } else { hermite4(data, i, frac) }
}

/// Read one interpolated sample from `data`, looping over `[ls, le)` with
/// a crossfaded seam so there is no click at the loop wrap. During release the
/// buffer plays out linearly to its end (no loop). `position` is wrapped in place;
/// `envelope` is forced to 0 when playback finishes.
///
/// The crossfade blends the loop tail `[le-xfade, le)` into the pre-loop region
/// `[ls-xfade, ls)` so the output lands exactly on `data[ls]` at the seam.
///
/// Gewichten aan de lusnaad: (w_primary, w_blended) = (fade, 1 - fade), samen altijd 1.
///
/// Tot 0.9.58 waren dit gelijke-energie-gewichten (sin/cos, kwadraten samen 1). Die houden de sterkte gelijk als
/// het lus-einde en het stuk vóór het lus-begin NIET op elkaar lijken. Bij luspunten die in fase liggen lijken ze
/// juist wel op elkaar, en dan telden de twee halverwege op tot 1,41: een bult van +3 dB bij elke lusomloop,
/// hoorbaar als een regelmatig aanzwellen van een aangehouden toon. Met gewichten die samen 1 zijn blijft de
/// sterkte dan gelijk.
#[inline]
fn xfade_weights(fade: f32) -> (f32, f32) {
    let f = fade.clamp(0.0, 1.0);
    (f, 1.0 - f)
}

/// Mono-lezer: dunne wrapper om [`read_voice_lr`] (zelfde code, geen rechtervlak).
#[cfg(test)]
#[inline]
fn read_voice(
    data: &[f32],
    ls: usize,
    le: usize,
    xfade: usize,
    position: &mut f64,
    releasing: bool,
    envelope: &mut f32,
    licht: bool,
) -> f32 {
    read_voice_lr(data, None::<&[f32]>, ls, le, xfade, position, releasing, envelope, licht).0
}

/// Read one interpolated sample from `data`, advancing/wrapping `position` within
/// the loop [ls, le) and blending the loop tail into the pre-loop region to make
/// it value-continuous regardless of whether the sample's loop points match phase.
/// Gefuseerd voor mono én stereo: indexrekenwerk, loop-wrap en crossfade-
/// gewichten één keer; met een rechtervlak wordt alleen een tweede hermite4 op
/// dezelfde index gedaan. Mono geeft (v, v).
#[inline]
fn read_voice_lr<L: Bron + ?Sized, R: Bron + ?Sized>(
    data: &L,
    right: Option<&R>,
    ls: usize,
    le: usize,
    xfade: usize,
    position: &mut f64,
    releasing: bool,
    envelope: &mut f32,
    licht: bool,
) -> (f32, f32) {
    let len = data.n();
    if len < 2 {
        *envelope = 0.0;
        return (0.0, 0.0);
    }

    // During release: no looping — play out to the end, then finish.
    if releasing {
        let i = *position as usize;
        if i >= len - 1 {
            *envelope = 0.0;
            return (0.0, 0.0);
        }
        let frac = (*position - i as f64) as f32;
        let l = interp(data, i, frac, licht);
        let r = match right { Some(rd) => interp(rd, i, frac, licht), None => l };
        return (l, r);
    }

    // Klem het loop-einde op len-1: bij le == len (preload-/fallback-loops) kon
    // de positie in [len-1, len) belanden vóórdat de wrap-check (>= le) afging;
    // de leesindex i == len-1 gaf dan één sample 0.0 terug — een periodieke tik
    // bij elke loop-omloop. Met le <= len-1 wrapt de positie altijd eerst.
    let le = le.min(len - 1).max(ls + 1);
    let loop_len = le.saturating_sub(ls);

    // Wrap the play position into the loop region.
    if loop_len > 0 && *position >= le as f64 {
        *position = ls as f64 + ((*position - le as f64) % loop_len as f64);
    }

    let p = *position;
    let i = p as usize;
    if i >= len - 1 {
        *position = ls as f64;
        return (0.0, 0.0);
    }
    let frac = (p - i as f64) as f32;
    let pl = interp(data, i, frac, licht);
    let pr = match right { Some(rd) => interp(rd, i, frac, licht), None => pl };

    // Seamless loop seam: within the last `xfade` samples before `le`, crossfade
    // the loop tail into the pre-loop region so the output reaches data[ls] exactly
    // at the wrap (continuous → no click). Needs pre-loop data (ls >= xfade) and a
    // loop longer than the crossfade.
    if loop_len > xfade && ls >= xfade {
        let dist = le as f64 - p; // samples until the seam
        if dist > 0.0 && dist < xfade as f64 {
            let fade = (dist / xfade as f64) as f32; // 1.0 at xfade start → 0.0 at seam
            // Gewichten die samen 1 zijn (zie `xfade_weights`): vlak bij de naad liggen het
            // lus-einde en het stuk vóór het lus-begin in fase, dus de sterkte blijft gelijk.
            let (w_primary, w_blended) = xfade_weights(fade); // 1.0 at xfade start / 1.0 at the seam
            let pre = ls as f64 - dist; // walks [ls - xfade, ls)
            let j = pre as usize;
            if j + 1 < len {
                let pfrac = (pre - j as f64) as f32;
                let bl = interp(data, j, pfrac, licht);
                let br = match right { Some(rd) => interp(rd, j, pfrac, licht), None => bl };
                return (pl * w_primary + bl * w_blended, pr * w_primary + br * w_blended);
            }
        }
    }

    (pl, pr)
}

#[cfg(test)]
#[path = "audio_tests/loop_seam_tests.rs"]
mod loop_seam_tests;

/// Release-gedrag bij korte noten en onder staartbudget-druk (onderwerp 7:
/// "galm gaat niet goed bij GrandOrgue-sets; kort aanslaan klinkt raar bij het
/// slotakkoord").
#[cfg(test)]
#[path = "audio_tests/release_tests.rs"]
mod release_tests;

#[cfg(test)]
#[path = "audio_tests/project_tuning_tests.rs"]
mod project_tuning_tests;

#[cfg(test)]
#[path = "audio_tests/project_wind_tests.rs"]
mod project_wind_tests;

/// Hobbelmeter voor het loslaten (F4): gesynthetiseerde toon, honderden
/// loslaatmomenten, negatieve controle zonder fase-uitlijning.
#[cfg(test)]
#[path = "hobbelmeter_tests.rs"]
mod hobbelmeter_tests;

/// Janitor per stem (0.7.40): een eindigende stem die de LAATSTE houder van
/// zijn sample is (de map heeft hem boven de RAM-kap al geëvict) mag die Arc
/// niet in de verwijderstap van de callback laten vallen — de deallocatie van
/// 1-3 MB hoort op de janitor-thread. Een bron die nog gedeeld wordt (map of
/// andere stem) is alleen een teller en wordt gewoon gedropt.
#[cfg(test)]
#[path = "audio_tests/janitor_tests.rs"]
mod janitor_tests;

/// Tremulant-crossfade: de nieuwe stem moet ALTIJD binnen de doelbuffer landen.
/// De positie van de klinkende stem staat in het domein van zijn eigen bron
/// (volledige sample op uitgangsrate, óf preload op bronrate mét trim); de
/// doelbuffer is een andere opname met eigen lengte, trim en samplerate.
#[cfg(test)]
#[path = "audio_tests/tremulant_crossfade_tests.rs"]
mod tremulant_crossfade_tests;

/// Audio player handle (Send + Sync safe)
/// Desired audio output selection. `None` fields mean "use the system default".
/// Stored by name (not cpal `HostId`) so it can be persisted and resolved later.
#[derive(Debug, Clone, Default)]
pub struct AudioOutputConfig {
    /// Host/driver name, e.g. "WASAPI" or "ASIO". None = default host.
    pub host_name: Option<String>,
    /// Output device name. None = default output device for the host.
    pub device_name: Option<String>,
    /// Requested buffer size in frames. None/0 = driver default.
    pub buffer_frames: Option<u32>,
    /// Gevraagde samplerate in Hz (0.7.48). None/0 = wat het apparaat als
    /// standaard opgeeft. Alleen gehonoreerd als het apparaat hem aanbiedt;
    /// anders blijft de standaard staan en komt er een waarschuwing in het log.
    pub sample_rate: Option<u32>,
}

/// Drivernamen van de ASIO-host, ZONDER een driver te laden of te initialiseren
/// (pure registry-scan). Belangrijk: een cpal-enumeratie van de ASIO-host laadt
/// en init't elke driver, en ASIO4ALL claimt bij init de WASAPI-endpoints
/// exclusief — dat doodt een lopende WASAPI-stream en verstoort volgende
/// ASIO-inits. Gebruik daarom déze functie voor apparaatlijsten in de UI.
#[cfg(feature = "asio")]
pub fn asio_driver_names() -> Vec<String> {
    asio_sys::Asio::new().driver_names()
}

#[cfg(not(feature = "asio"))]
pub fn asio_driver_names() -> Vec<String> {
    Vec::new()
}

// ===== Procesbrede ASIO-driver-cache =====
// ASIO4ALL kan binnen één proces maar één keer succesvol initialiseren: na een
// gedraaide sessie faalt élke her-init blijvend ("No audio output device
// found"), ook minuten later — empirisch vastgesteld op deze hardware met
// probes (2026-07-07). Daarom wordt de driver één keer geladen en daarna
// vastgehouden; elke volgende ASIO-wissel bouwt een nieuwe stream op de al
// geladen driver (dat werkt onbeperkt vaak). Prijs: zolang de cache leeft,
// houdt ASIO4ALL de door hem gewrapte WASAPI-endpoints exclusief bezet —
// `asio_release_cached_driver` geeft ze desgewenst weer vrij.
#[cfg(feature = "asio")]
struct AsioCache {
    host: cpal::Host,
    driver_name: String,
    // Houdt de driver via zijn interne Arc in leven; zonder deze keeper wordt
    // de driver bij de laatste stream-drop vernietigd en is ASIO voor de rest
    // van de procesduur onbruikbaar.
    _keeper: cpal::Device,
}

#[cfg(feature = "asio")]
static ASIO_CACHE: parking_lot::Mutex<Option<AsioCache>> = parking_lot::Mutex::new(None);

/// Is de ASIO-driver in dít proces ooit succesvol geladen? Onderscheidt de
/// éénrichtingsdeur (driver werkte, is vrijgegeven en kan niet her-initialiseren
/// → een app-herstart helpt) van "ASIO doet het hier gewoon niet" (geen
/// herstart proberen).
static ASIO_WORKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn asio_worked_this_process() -> bool {
    ASIO_WORKED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Is ASIO in dit proces in de éénrichtingsdeur beland? Twee bekende vormen:
/// de gecachte driver is vrijgegeven (voor een WASAPI-wissel; ASIO4ALL kan per
/// proces maar één keer initialiseren), of de cache leeft nog maar de driver
/// antwoordt niet meer op enumeratie (ESI GIGAPORT eX na een WASAPI-uitstap).
/// Alleen déze twee rechtvaardigen een herstel-herstart; een gewoon afwezig of
/// bezet apparaat moet gewoon een nette foutmelding geven.
static ASIO_DOOR_CLOSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn asio_door_closed() -> bool {
    ASIO_DOOR_CLOSED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Wis de "deur dicht"-vlag; aanroepen zodra ASIO weer werkt (na een geslaagde
/// wissel/herstart), zodat een látere vastloper opnieuw hersteld mag worden.
pub fn asio_clear_door_closed() {
    ASIO_DOOR_CLOSED.store(false, std::sync::atomic::Ordering::Relaxed);
}

// (asio_cache_present is vervallen: de herstel-herstart in state.rs vuurt nu
// óók wanneer de cache nog bestaat maar de driver dood is voor enumeratie —
// het GIGAPORT-geval — dus de aanwezigheidscheck deed er niet meer toe.)

/// Geef een bruikbaar ASIO-`Device` terug: uit de cache (zonder her-init) of
/// vers geladen (en dan meteen gecachet). `want = None` betekent: de eerste
/// beschikbare driver.
#[cfg(feature = "asio")]
pub fn asio_get_or_load_device(want: Option<&str>) -> Result<cpal::Device, String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let mut cache = ASIO_CACHE.lock();

    // Cache-hit: een enumeratie via de gecachte host vindt de al geladen
    // driver terug (weak-upgrade in asio-sys) en initialiseert dus NIET
    // opnieuw. Een verse host zou dat wél doen — en falen.
    if let Some(c) = cache.as_ref() {
        let name_ok = want.map(|w| w == c.driver_name).unwrap_or(true);
        if name_ok {
            let want_name = c.driver_name.clone();
            // Transiënte enumeratie-hapering niet afstraffen met een cache-drop:
            // droppen vernietigt de driver en maakt ASIO door de her-init-
            // beperking permanent onbruikbaar. Kort retryen en anders de cache
            // BEHOUDEN en een tijdelijke fout teruggeven.
            for poging in 0..3u8 {
                if let Some(d) = c.host.output_devices().ok().and_then(|mut devs| {
                    devs.find(|d| d.name().map(|n| n == want_name).unwrap_or(false))
                }) {
                    return Ok(d);
                }
                if poging < 2 { std::thread::sleep(std::time::Duration::from_millis(100)); }
            }
            warn!("Gecachte ASIO-driver '{}' antwoordt niet op enumeratie; cache blijft behouden", c.driver_name);
            // Éénrichtingsdeur-vorm 2: driver leeft, maar praat niet meer. Alleen
            // een verse processtart krijgt hem terug (zie asio_door_closed).
            ASIO_DOOR_CLOSED.store(true, std::sync::atomic::Ordering::Relaxed);
            return Err(format!(
                "ASIO-driver '{}' is geladen maar reageert tijdelijk niet; probeer de wissel opnieuw",
                c.driver_name));
        } else {
            warn!("Andere ASIO-driver gevraagd ({:?} i.p.v. '{}'); cache wordt ververst — her-init kan falen",
                  want, c.driver_name);
        }
    }
    *cache = None; // alleen bij een expliciet ándere driver: oude loslaten vóór een nieuwe load

    let host_id = cpal::available_hosts()
        .into_iter()
        .find(|id| id.name().eq_ignore_ascii_case("asio"))
        .ok_or_else(|| "ASIO-host niet beschikbaar in deze build".to_string())?;
    let host = cpal::host_from_id(host_id).map_err(|e| format!("ASIO-host niet te openen: {}", e))?;
    let keeper = match want {
        Some(w) => host
            .output_devices()
            .ok()
            .and_then(|mut devs| devs.find(|d| d.name().map(|n| n == w).unwrap_or(false)))
            .ok_or_else(|| format!(
                "Uitvoerapparaat '{}' niet gevonden op host ASIO (bezet, of de driver kan in dit proces niet opnieuw initialiseren?)", w))?,
        None => host
            .output_devices()
            .ok()
            .and_then(|mut devs| devs.next())
            .ok_or_else(|| "Geen ASIO-apparaat gevonden".to_string())?,
    };
    let driver_name = keeper.name().map_err(|e| format!("ASIO-apparaatnaam onleesbaar: {}", e))?;
    info!("ASIO-driver '{}' geladen en gecachet voor de procesduur", driver_name);
    ASIO_WORKED.store(true, std::sync::atomic::Ordering::Relaxed);
    *cache = Some(AsioCache { host, driver_name: driver_name.clone(), _keeper: keeper });

    // Tweede exemplaar voor de aanroeper via de gecachte host: deelt de al
    // geladen driver, geen nieuwe init.
    let c = cache.as_ref().unwrap();
    c.host
        .output_devices()
        .ok()
        .and_then(|mut devs| devs.find(|d| d.name().map(|n| n == driver_name).unwrap_or(false)))
        .ok_or_else(|| format!("ASIO-apparaat '{}' direct na laden niet meer zichtbaar", driver_name))
}

/// Laat een idle gecachte ASIO-driver los, bv. omdat de gebruiker expliciet
/// een WASAPI-uitgang kiest op het endpoint dat ASIO4ALL bezet houdt.
/// Retourneert true als er iets vrijgegeven is. LET OP: door de
/// her-init-beperking van ASIO4ALL is ASIO daarna tot een app-herstart
/// meestal niet meer bruikbaar — alleen aanroepen als de gevraagde niet-ASIO-
/// uitgang anders niet kan starten.
#[cfg(feature = "asio")]
pub fn asio_release_cached_driver() -> bool {
    let mut cache = ASIO_CACHE.lock();
    if cache.is_some() {
        warn!("Gecachte ASIO-driver wordt vrijgegeven; ASIO is tot een app-herstart mogelijk niet meer beschikbaar");
        *cache = None;
        // Éénrichtingsdeur-vorm 1: vrijgegeven driver kan in dit proces niet
        // meer initialiseren (zie asio_door_closed).
        ASIO_DOOR_CLOSED.store(true, std::sync::atomic::Ordering::Relaxed);
        true
    } else {
        false
    }
}

#[cfg(not(feature = "asio"))]
pub fn asio_release_cached_driver() -> bool {
    false
}

/// Feature-onafhankelijke wrapper: zonder asio-feature een nette fout.
#[cfg(feature = "asio")]
fn asio_get_or_load_device_checked(want: Option<&str>) -> Result<cpal::Device, String> {
    asio_get_or_load_device(want)
}

#[cfg(not(feature = "asio"))]
fn asio_get_or_load_device_checked(_want: Option<&str>) -> Result<cpal::Device, String> {
    Err("ASIO niet beschikbaar in deze build (compileer met --features asio)".to_string())
}

/// Resolve a cpal host by (case-insensitive) name, falling back to the default host.
pub fn resolve_host(name: Option<&str>) -> cpal::Host {
    if let Some(want) = name {
        if let Some(id) = cpal::available_hosts()
            .into_iter()
            .find(|id| id.name().eq_ignore_ascii_case(want))
        {
            if let Ok(host) = cpal::host_from_id(id) {
                return host;
            }
        }
        warn!("Audio host '{}' not available, using default host", want);
    }
    cpal::default_host()
}

/// Globaal: de actieve recorder waar de audio-render-loop f32 stereo-frames naar pushed.
/// Wordt gezet bij het starten van een opname (commands/test_api); de Recorder zelf
/// checkt `is_recording()` om te bepalen of er gepushed mag worden.
pub static RECORDER: std::sync::OnceLock<std::sync::Arc<crate::recorder::Recorder>> = std::sync::OnceLock::new();

pub struct AudioPlayer {
    command_tx: Sender<AudioCommand>,
    voice_count: Arc<AtomicUsize>,
    /// Piekmeters als f32-bits (D1 fase 4: de callback schrijft ze zonder lock, de interface leest ze).
    peak_left: Arc<AtomicU32>,
    peak_right: Arc<AtomicU32>,
    running: Arc<AtomicBool>,
    pub sample_rate: Arc<RwLock<u32>>,
    /// Actual host name in use (resolved by the audio thread)
    pub current_host: Arc<RwLock<String>>,
    /// Actual output device name in use
    pub current_device: Arc<RwLock<String>>,
    /// Actual buffer size in frames (0 = driver default)
    pub current_buffer_frames: Arc<RwLock<u32>>,
    /// Actual number of output channels of the open stream
    pub current_channels: Arc<RwLock<u16>>,
    /// Noodrem: de watchdog kon de stream herhaaldelijk niet herbouwen (bv.
    /// apparaat verdwenen en de nieuwe default heeft een ander formaat). De
    /// herstel-thread (main.rs) ziet deze vlag en bouwt de HELE player opnieuw.
    pub restart_needed: Arc<AtomicBool>,
    /// Teller van geleverde audio-callbacks (loopt zolang de stream leeft).
    /// Gebruikt door het noodherstel om een vals alarm uit te sluiten.
    pub callbacks_seen: Arc<AtomicU64>,
    /// Watchdog-pauze: tijdens een orgel-load is een callback-stilte verwacht
    /// (zware disk/CPU hapert ASIO4ALL). Zolang deze vlag staat escaleert de
    /// watchdog niet (geen herbouwpogingen, geen volledige-herstart-vlag).
    pub watchdog_hold: Arc<AtomicBool>,
    /// True zodra de audio-thread volledig is afgerond (stream/driver vrij).
    thread_done: Arc<AtomicBool>,
}

// Explicitly implement Send and Sync since all our fields are thread-safe
unsafe impl Send for AudioPlayer {}
unsafe impl Sync for AudioPlayer {}

impl AudioPlayer {
    /// Create a new audio player
    /// Create an audio player using the system default host/device.
    pub fn new_default() -> Result<Self, String> {
        Self::new(AudioOutputConfig::default())
    }

    /// Create an audio player for a specific host/device/buffer selection.
    pub fn new(cfg: AudioOutputConfig) -> Result<Self, String> {
        // 4096 i.p.v. 512: een tutti-akkoord op een groot orgel met koppels
        // produceert in één klap honderden NoteOn-commando's (stops × noten).
        // Op 512 liep de queue vol en blokkeerde send_timeout de aanroepende
        // thread (UI/MIDI/test-API) tot 3 s per commando — dat voelde als een
        // bevroren app. AudioCommand is klein; 4096 kost vrijwel niets.
        let (command_tx, command_rx) = bounded::<AudioCommand>(4096);
        let voice_count = Arc::new(AtomicUsize::new(0));
        let peak_left = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let peak_right = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let running = Arc::new(AtomicBool::new(true));
        let sample_rate_shared = Arc::new(RwLock::new(48000u32));
        let current_host = Arc::new(RwLock::new(String::new()));
        let current_device = Arc::new(RwLock::new(String::new()));
        let current_buffer_frames = Arc::new(RwLock::new(0u32));
        let current_channels = Arc::new(RwLock::new(2u16));
        let restart_needed = Arc::new(AtomicBool::new(false));
        // Teller van geleverde audio-callbacks. Een stream kan "starten" zonder
        // ooit een callback te leveren (ASIO4ALL koud/bezet) — pas als deze
        // teller loopt is er echt geluid mogelijk.
        let callbacks_seen = Arc::new(AtomicU64::new(0));
        // Wordt true zodra de audio-thread écht klaar is (stream + driver
        // vrijgegeven). shutdown_and_wait pollt hierop: een ASIO-init kan pas
        // slagen als de vorige stream het apparaat aantoonbaar heeft losgelaten.
        let thread_done = Arc::new(AtomicBool::new(false));

        let voice_count_clone = voice_count.clone();
        let peak_left_clone = peak_left.clone();
        let peak_right_clone = peak_right.clone();
        let running_clone = running.clone();

        // Spawn audio thread
        let sr_clone = sample_rate_shared.clone();
        let host_clone = current_host.clone();
        let device_clone = current_device.clone();
        let buffer_clone = current_buffer_frames.clone();
        let channels_clone = current_channels.clone();
        let restart_clone = restart_needed.clone();
        let callbacks_clone = callbacks_seen.clone();
        let watchdog_hold = Arc::new(AtomicBool::new(false));
        let watchdog_hold_clone = watchdog_hold.clone();
        // Readiness channel: the audio thread reports whether the output stream
        // actually built+started, so we can fail cleanly (e.g. ASIO unavailable)
        // instead of silently ending up with no audio.
        let (ready_tx, ready_rx) = bounded::<Result<(), String>>(1);
        let done_clone = thread_done.clone();
        thread::spawn(move || {
            if let Err(e) = run_audio_thread(
                command_rx, voice_count_clone, peak_left_clone, peak_right_clone,
                running_clone, sr_clone, cfg, host_clone, device_clone, buffer_clone,
                channels_clone, restart_clone, callbacks_clone, watchdog_hold_clone, ready_tx,
            ) {
                error!("Audio thread error: {}", e);
            }
            done_clone.store(true, Ordering::Relaxed);
        });

        // Wait for the stream to build/start (or fail) before returning.
        match ready_rx.recv_timeout(std::time::Duration::from_secs(8)) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                // Zorg dat de gespawnde thread stopt — anders blijft een
                // "zombie" doorleven die later alsnog apparaten claimt.
                running.store(false, Ordering::Relaxed);
                return Err(e);
            }
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                // Thread eindigde zonder ready-melding (zou met de expliciete
                // sends niet meer moeten gebeuren, maar wees eerlijk over de
                // oorzaak i.p.v. een misleidende 8s-timeout te rapporteren).
                running.store(false, Ordering::Relaxed);
                return Err("Audio-thread stopte tijdens het opstarten (apparaat/driver-fout)".to_string());
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                running.store(false, Ordering::Relaxed);
                return Err("Audio stream did not start within 8s".to_string());
            }
        }

        // Een stream die "start" is nog geen geluid: ASIO4ALL kan succesvol
        // bouwen+starten en vervolgens NOOIT een callback leveren (koud/bezet
        // apparaat — gedocumenteerd op deze hardware). Pas als de eerste
        // callback binnen is, is de wissel echt geslaagd; anders melden we een
        // fout zodat switch_audio_output op de oude uitgang kan blijven of
        // terug kan vallen. Normaal komt de eerste callback binnen ~10-50 ms.
        let verify_deadline = std::time::Instant::now() + std::time::Duration::from_millis(2500);
        loop {
            if callbacks_seen.load(Ordering::Relaxed) > 0 {
                break;
            }
            if std::time::Instant::now() >= verify_deadline {
                running.store(false, Ordering::Relaxed);
                return Err("Audiostream gestart maar levert geen audio-callbacks (apparaat bezet/offline?)".to_string());
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }

        info!("Audio player started");

        Ok(Self {
            command_tx,
            voice_count,
            peak_left,
            peak_right,
            running,
            sample_rate: sample_rate_shared,
            current_host,
            current_device,
            current_buffer_frames,
            current_channels,
            restart_needed,
            callbacks_seen,
            watchdog_hold,
            thread_done,
        })
    }

    /// Send a command. Uses a timeout so a stalled audio thread can never freeze
    /// the caller (e.g. loading an organ from the UI).
    pub fn send_command(&self, cmd: AudioCommand) -> Result<(), String> {
        // D1: de logregel van een configuratie-commando komt hier, niet meer uit de callback.
        crate::commando_log::log(&cmd);
        self.command_tx.send_timeout(cmd, std::time::Duration::from_secs(3))
            .map_err(|e| format!("audio command not delivered (audio thread stalled?): {}", e))
    }

    /// Kloon van de command-zender. Voor het realtime-notenpad (NoteOn/NoteOff):
    /// de aanroeper pakt deze onder een KORTE player-read-lock, laat de lock los,
    /// en doet daarna non-blocking `try_send` — zo houdt een reeks noot-sends de
    /// read-lock niet vast terwijl een audio-wissel op de write-lock wacht.
    pub fn command_sender(&self) -> Sender<AudioCommand> {
        self.command_tx.clone()
    }

    /// Get current voice count
    pub fn voice_count(&self) -> usize {
        self.voice_count.load(Ordering::Relaxed)
    }

    /// Get peak meters
    pub fn peak_meters(&self) -> (f32, f32) {
        (f32::from_bits(self.peak_left.load(Ordering::Relaxed)), f32::from_bits(self.peak_right.load(Ordering::Relaxed)))
    }

    /// Stop playback
    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
        // try_send, niet send: bij een volle command-queue (dode stream terwijl
        // er doorgespeeld werd) zou een blokkerende send de Drop — en daarmee de
        // hele audio-wissel onder de load_switch_gate — voorgoed laten hangen.
        // running=false volstaat: de watchdog-lus checkt dat elke 100 ms en de
        // render-callback bij elke buffer.
        let _ = self.command_tx.try_send(AudioCommand::Shutdown);
    }

    /// Stop en wacht (begrensd) tot de audio-thread écht klaar is. Nodig vóór
    /// een wissel van/naar ASIO: zolang de oude stream of driver nog leeft,
    /// houdt ASIO4ALL/WASAPI het apparaat vast en faalt de init van de nieuwe
    /// uitgang ("No audio output device found" / apparaat bezet).
    pub fn shutdown_and_wait(&self, timeout: std::time::Duration) {
        self.stop();
        let deadline = std::time::Instant::now() + timeout;
        while !self.thread_done.load(Ordering::Relaxed) {
            if std::time::Instant::now() >= deadline {
                warn!("Audio-thread niet gestopt binnen {:?}; wissel gaat toch verder", timeout);
                return;
            }
            thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Channel for background loading requests
// (key, path, target_sample_rate, load_generation)
// De generatie voorkomt dat een achtergrond-load die pas ná een orgelwissel
// afrondt zijn sample onder een hergebruikte (stop,pipe)-key van het NIEUWE
// orgel registreert — dat gaf potentieel de verkeerde pijp of de verkeerde
// samplerate na een snelle orgelwissel.
type LoadRequest = ((u32, u32), Arc<std::path::Path>, u32, u64, Option<(u32, u32)>, Option<vpo_sampler::HarmShelf>, std::time::Instant, LaadStap);

/// Welk deel van een opname een laadverzoek vraagt.
#[derive(Clone)]
enum LaadStap {
    /// De hele opname in één keer (de gewone manier).
    Heel,
    /// Eerst het stuk na deze startbuffer; de hele opname wordt daarna apart gevraagd.
    Eerste(Arc<PreloadBuffer>),
    /// De hele opname, terwijl de stem al een verlengde startbuffer heeft.
    Tweede,
}

impl LaadStap {
    /// Alleen een teller erbij: geen allocatie, mag in de callback.
    #[inline]
    fn voor(preload: &Arc<PreloadBuffer>) -> Self {
        if laad_tweestap() && preload.harm_shelf.is_none() { LaadStap::Eerste(preload.clone()) } else { LaadStap::Heel }
    }
}

/// Wat een lader teruggeeft aan de audio-thread.
enum Geladen {
    Heel(SampleRef),
    /// Verlengde startbuffer (laden in twee stappen).
    Langer(Arc<PreloadBuffer>),
    /// Mislukt: alleen de in-flight-marker opruimen, anders wordt de pijp deze sessie nooit meer bijgeladen.
    Mislukt,
}

/// Run the audio thread with cpal
fn run_audio_thread(
    command_rx: Receiver<AudioCommand>,
    voice_count: Arc<AtomicUsize>,
    // Piekmeters als f32-bits (D1 fase 4: de callback schrijft ze zonder lock, de interface leest ze).
    peak_left: Arc<AtomicU32>,
    peak_right: Arc<AtomicU32>,
    running: Arc<AtomicBool>,
    sample_rate_out: Arc<RwLock<u32>>,
    cfg: AudioOutputConfig,
    host_out: Arc<RwLock<String>>,
    device_out: Arc<RwLock<String>>,
    buffer_out: Arc<RwLock<u32>>,
    channels_out: Arc<RwLock<u16>>,
    restart_needed: Arc<AtomicBool>,
    callbacks_seen: Arc<AtomicU64>,
    watchdog_hold: Arc<AtomicBool>,
    ready_tx: crossbeam_channel::Sender<Result<(), String>>,
) -> Result<(), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    // Resolve output device. STRIKT wanneer er een apparaatnaam gevraagd is:
    // stilletjes terugvallen op het default-apparaat betekent "wissel geslaagd"
    // terwijl het geluid ergens anders speelt (hoofdtelefoon↔speakers-bug).
    // Fouten gaan via ready_tx zodat AudioPlayer::new de échte oorzaak meldt
    // in plaats van een misleidende timeout (kanaal-disconnect ≠ 8s-timeout).
    // ASIO gaat via de procesbrede driver-cache: ASIO4ALL kan maar één keer
    // per proces initialiseren, dus de geladen driver wordt hergebruikt.
    let host_is_asio = cfg.host_name.as_deref()
        .map(|h| h.eq_ignore_ascii_case("asio"))
        .unwrap_or(false);
    let (device, host_display_name) = if host_is_asio {
        match asio_get_or_load_device_checked(cfg.device_name.as_deref()) {
            Ok(d) => (d, "ASIO".to_string()),
            Err(msg) => {
                let _ = ready_tx.send(Err(msg.clone()));
                return Err(msg);
            }
        }
    } else {
        let host = resolve_host(cfg.host_name.as_deref());
        let dev = match cfg.device_name.as_deref() {
            Some(want) => {
                let found = host.output_devices().ok().and_then(|mut devs| {
                    devs.find(|d| d.name().map(|n| n == want).unwrap_or(false))
                });
                match found {
                    Some(d) => d,
                    None => {
                        let msg = format!(
                            "Uitvoerapparaat '{}' niet gevonden op host {} (bezet of losgekoppeld?)",
                            want, host.id().name()
                        );
                        let _ = ready_tx.send(Err(msg.clone()));
                        return Err(msg);
                    }
                }
            }
            None => match host.default_output_device() {
                Some(d) => d,
                None => {
                    let msg = "No audio output device found".to_string();
                    let _ = ready_tx.send(Err(msg.clone()));
                    return Err(msg);
                }
            },
        };
        let name = host.id().name().to_string();
        (dev, name)
    };

    let supported = match device.default_output_config() {
        Ok(s) => s,
        Err(e) => {
            let msg = format!("Failed to get audio config: {}", e);
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    // AudioPlayer::new kan intussen opgegeven hebben (8s-timeout of geen
    // callbacks): stop dan hier, anders blijft een zombie-thread het apparaat
    // claimen en er later mee vechten.
    if !running.load(Ordering::Relaxed) {
        return Ok(());
    }

    // Gevraagde samplerate (0.7.48): alleen overnemen als het apparaat hem
    // écht aanbiedt. cpal meldt per configuratie een min/max-bereik; valt de
    // gevraagde waarde daarbinnen én klopt het kanaalaantal, dan gebruiken we
    // hem. Zo is 96 kHz te kiezen op een interface die dat kan, zonder dat een
    // onmogelijke waarde de stream laat mislukken.
    let gevraagde_rate = cfg.sample_rate.filter(|&r| r > 0);
    let supported = match gevraagde_rate {
        Some(r) if r != supported.sample_rate().0 => {
            let kanalen = supported.channels();
            let passend = device.supported_output_configs().ok().and_then(|it| {
                it.filter(|c| c.channels() == kanalen
                        && c.min_sample_rate().0 <= r && r <= c.max_sample_rate().0)
                    .map(|c| c.with_sample_rate(cpal::SampleRate(r)))
                    .next()
            });
            match passend {
                Some(c) => {
                    info!("Samplerate {} Hz gevraagd en beschikbaar", r);
                    c
                }
                None => {
                    warn!("Samplerate {} Hz niet beschikbaar op '{}'; {} Hz blijft staan",
                          r, device.name().unwrap_or_default(), supported.sample_rate().0);
                    supported
                }
            }
        }
        _ => supported,
    };
    let sample_rate = supported.sample_rate().0;

    // Honor a requested fixed buffer size only when the device advertises a range
    // that contains it (ASIO does; WASAPI shared mode reports Unknown and ignores
    // fixed sizes, so we fall back to the driver default there).
    let requested = cfg.buffer_frames.filter(|&f| f > 0);
    let buffer_size = match (requested, supported.buffer_size()) {
        (Some(frames), cpal::SupportedBufferSize::Range { min, max })
            if frames >= *min && frames <= *max =>
        {
            cpal::BufferSize::Fixed(frames)
        }
        (Some(frames), _) => {
            warn!("Requested buffer of {} frames not honored by '{}'; using driver default",
                  frames, device.name().unwrap_or_default());
            cpal::BufferSize::Default
        }
        (None, _) => cpal::BufferSize::Default,
    };
    let used_buffer_frames = match buffer_size {
        cpal::BufferSize::Fixed(f) => f,
        _ => 0,
    };

    // Kanaalaantal van de stream = wat cpal als default meldt: onder ASIO
    // `ASIOGetChannels().outs` (ALLE uitgangen van de driver, bv. 8 op een
    // 8-kanaals interface), onder WASAPI het shared-mode mix-formaat van het
    // endpoint (= de luidsprekerconfiguratie in Windows; cpal 0.15 kent geen
    // exclusive mode en accepteert in shared mode geen ander aantal). Meer
    // aanvragen is dus onmogelijk én onnodig — de UI moet dít aantal tonen
    // (StatusDto.channels), niet zelf enumereren. De logregel hieronder
    // ("kanalen: N") is het verificatiepunt: op een 8-uits ASIO-interface
    // hoort hier 8 te staan.
    let mut stream_config: cpal::StreamConfig = supported.config();
    stream_config.buffer_size = buffer_size;

    let host_name = host_display_name;
    let device_name = device.name().unwrap_or_default();
    *sample_rate_out.write() = sample_rate;
    *host_out.write() = host_name.clone();
    *device_out.write() = device_name.clone();
    *buffer_out.write() = used_buffer_frames;
    *channels_out.write() = stream_config.channels;
    info!("Audio host: {}, device: {}, sample rate: {}, buffer: {}, format: {:?}, kanalen: {}",
          host_name, device_name, sample_rate,
          if used_buffer_frames > 0 { used_buffer_frames.to_string() } else { "default".to_string() },
          supported.sample_format(), stream_config.channels);

    // Audio state (local to audio thread)
    // Fully loaded samples (legacy or after background load)
    let samples: Arc<RwLock<HashMap<(u32, u32), SampleRef>>> = Arc::new(RwLock::new(lege_samplesmap()));
    // Preload buffers (attack portions for instant playback)
    // Eén onveranderlijke kaart per orgel (F3): de orgelwissel wisselt alleen de `Arc`, zonder kopie in de callback.
    let preloads: Arc<RwLock<Arc<HashMap<(u32, u32), Arc<PreloadBuffer>>>>> = Arc::new(RwLock::new(Arc::new(HashMap::new())));
    // Set of stop IDs that currently have tremulant active
    // Vooraf gereserveerd (D1): een tremulantwissel voegt hier stop-ids toe vanuit de callback.
    let trem_active: Arc<RwLock<std::collections::HashSet<u32>>> = Arc::new(RwLock::new(std::collections::HashSet::with_capacity(4096)));
    let voices: Arc<RwLock<Vec<PlayingVoice>>> = Arc::new(RwLock::new(lege_stemmenlijst()));
    let master_gain: Arc<RwLock<f32>> = Arc::new(RwLock::new(0.5));
    // Globale toonhoogte-correctie (0.8.84): elke voice.rate wordt vermenigvuldigd
    // met 2^(cents/1200). Op nul = 1.0 (geen effect). Werkt onafhankelijk van
    // temperament en voicing; vooral voor samplesets met een "valse" base-pitch.
    let pitch_offset_mul: Arc<RwLock<f64>> = Arc::new(RwLock::new(1.0));
    // Auto-retune (0.8.85): forceert retune aan los van de temperament-vlag.
    // Standaard true: samplesets zonder expliciete pitch-info in de ODF
    // (Landau-demo) worden toch rechtgezet via smpl-chunk-metingen.
    let auto_retune_on: Arc<RwLock<bool>> = Arc::new(RwLock::new(true));
    // Set zonder originele orgeltoonhoogte (0.9.23): dwingt effectief
    // hertemperen af, ook als temperament-retune én auto-retune uit staan.
    let force_tempered_on: Arc<RwLock<bool>> = Arc::new(RwLock::new(false));
    // Expressie-factor van het MIDI-volumepedaal (multiplicatief op master_gain).
    let master_expression: Arc<RwLock<f32>> = Arc::new(RwLock::new(1.0));
    // Per-division gain for swell boxes (max 32 divisions, default 1.0 = fully open)
    let division_gains: Arc<RwLock<Vec<f32>>> = Arc::new(RwLock::new(vec![1.0; 32]));
    // Per-division swell config: (min_db, filter_cutoff_closed_hz)
    let swell_configs: Arc<RwLock<Vec<(f32, f32)>>> = Arc::new(RwLock::new(vec![(-20.0, 800.0); 32]));
    // Per-division stereo pan: -1.0=left, 0.0=center, 1.0=right
    let division_pans: Arc<RwLock<Vec<f32>>> = Arc::new(RwLock::new(vec![0.0; 32]));
    // Per-division output-kanalen: lijst fysieke kanaalindices (leeg = standaard voorste paar)
    let division_output_channels: Arc<RwLock<Vec<Vec<u16>>>> = Arc::new(RwLock::new(vec![Vec::new(); 32]));
    // C/Cis-lade spreiding: per-divisie aan/uit + globale parameters (sterkte, afval, swap)
    let ccis_enabled: Arc<RwLock<Vec<bool>>> = Arc::new(RwLock::new(vec![false; 32]));
    let ccis_params: Arc<RwLock<(f32, f32, bool)>> = Arc::new(RwLock::new((0.7, 0.6, false)));
    // Per-divisie wind-groep toewijzing (default: identity — elke divisie eigen groep)
    let division_wind_groups: Arc<RwLock<Vec<u8>>> = Arc::new(RwLock::new((0..32u8).collect()));
    // Per-division tremulant LFO (fallback when no trem samples)
    let trem_lfos: Arc<RwLock<Vec<Tremulant>>> = Arc::new(RwLock::new(
        (0..32).map(|_| Tremulant::new(6.0, sample_rate)).collect()
    ));
    // Set of stop_ids that have tremulant samples (populated at load time)
    let stops_with_trem_samples: Arc<RwLock<std::collections::HashSet<u32>>> = Arc::new(RwLock::new(std::collections::HashSet::new()));
    // ODF-intonatie van de sampleset: (stop_id, pipe_num) → (volume_db, pitch_cents).
    // Stapelt met de gebruikers-voicing (pipe_voicing) in de render-lus.
    // Arc-in-RwLock: RegisterOdfVoicings wisselt alleen de Arc om — de oude
    // code kloonde een duizenden-entries HashMap ín de audio-callback (audit 55).
    let odf_voicing: Arc<RwLock<Arc<HashMap<(u32, u32), (f32, f32)>>>> = Arc::new(RwLock::new(Arc::new(HashMap::new())));
    // Hertemper-tabel (zelfde Arc-swap-patroon): (stop_id, pipe_num) → cents die
    // in hertemper-modus de ODF-PitchTuning van die pijp vervangen.
    let odf_retune: Arc<RwLock<Arc<HashMap<(u32, u32), f32>>>> = Arc::new(RwLock::new(Arc::new(HashMap::new())));
    // Leeg bij gewone orgels; de bronpolicies zijn al op de laadthread naar
    // ratio's omgerekend. Geen HashMap-opbouw of pow/log per bron in callback.
    let project_tuning: Arc<RwLock<Arc<HashMap<u32, ProjectSourcePitch>>>> = Arc::new(RwLock::new(Arc::new(HashMap::new())));
    // Per-division wind models
    let wind_models: Arc<RwLock<Vec<WindModel>>> = Arc::new(RwLock::new(
        (0..32).map(|_| WindModel::new(sample_rate)).collect()
    ));
    // Per-division low-pass filters for swell box timbral effect (stereo: L+R per divisie
    // zodat per-noot C/Cis-panning behouden blijft door de zwelkast-filtering heen)
    let swell_filters: Arc<RwLock<Vec<(OnePoleFilter, OnePoleFilter)>>> = Arc::new(RwLock::new(
        (0..32).map(|_| (OnePoleFilter::new(20000.0, sample_rate), OnePoleFilter::new(20000.0, sample_rate))).collect()
    ));
    // Mapping from stop_id → division_index (set when organ loads)
    let stop_to_division: Arc<RwLock<HashMap<u32, u8>>> = Arc::new(RwLock::new(HashMap::new()));
    // Global tuning ratio (derived from cents offset) + hertemper-vlag
    // (true = odf_retune vervangt de ODF-PitchTuning per pijp).
    let temperament_ratios: Arc<RwLock<([f64; 12], bool)>> = Arc::new(RwLock::new(([1.0; 12], false)));
    // Convolution reverb (initialized when IR is loaded)
    let reverb: Arc<RwLock<Option<GalmIr>>> = Arc::new(RwLock::new(None));
    let reverb_mix: Arc<RwLock<f32>> = Arc::new(RwLock::new(0.0));
    // Positiefactor op de galm (0.7.100): vermenigvuldigt zich met reverb_mix
    // in de callback. 1.0 = user-mix onveranderd. De luisterpositie-schuif
    // stuurt dit vanaf de UI-kant via SetReverbPositionFactor.
    let reverb_pos_factor: Arc<RwLock<f32>> = Arc::new(RwLock::new(1.0));
    // Algorithmic FDN reverb
    let fdn_reverb: Arc<RwLock<FdnReverb>> = Arc::new(RwLock::new(FdnReverb::new(sample_rate)));
    let use_algorithmic_reverb: Arc<RwLock<bool>> = Arc::new(RwLock::new(false));
    // Vrije multi-band EQ: per fysiek uitgangskanaal een biquad-keten, gebouwd
    // uit de actuele bandenlijst (kanaal None = alle kanalen).
    let eq_enabled: Arc<RwLock<bool>> = Arc::new(RwLock::new(false));
    let eq_channels: Arc<RwLock<Vec<ChannelEq>>> = Arc::new(RwLock::new(Vec::new()));
    // Uitgangscorrectie (0.7.77): zelfde opzet, tweede keten na de orgel-EQ.
    let uit_eq_aan: Arc<RwLock<bool>> = Arc::new(RwLock::new(false));
    let uit_eq_ketens: Arc<RwLock<Vec<ChannelEq>>> = Arc::new(RwLock::new(Vec::new()));
    // Stop-ids die one-shot afspelen (ODF Percussive: klok e.d.)
    let percussive_stops: Arc<RwLock<std::collections::HashSet<u32>>> = Arc::new(RwLock::new(Default::default()));
    // Per-pipe voicing: (stop_id, pipe_num) → (volume_db, pitch_cents)
    let pipe_voicing: Arc<RwLock<HashMap<(u32, u32), (f32, f32)>>> = Arc::new(RwLock::new(HashMap::new()));

    // Channel for background loading.
    // 1024 i.p.v. 64: een tutti-akkoord loslaten op een GO-set vraagt tientallen
    // release-loads tegelijk; bij een volle queue werden verzoeken STIL gedropt
    // en bleef de voice voorgoed op zijn 2s-attackloop hangen ("zombie").
    // Werkers: 3 tot 8, één minder dan het aantal fysieke kernen (0.8.92): met
    // korte startbuffers moet een tutti-akkoord (honderden opnamen tegelijk)
    // binnen de buffertijd gedecodeerd zijn. Het kanaal naar de werkers is
    // bewust kort (4 per werker): de volgorde wordt in de render-thread
    // bepaald (deadline eerst, vervallen verzoeken weg — zie pending_loads),
    // niet door een lange FIFO die al vol zat met werk voor dode stemmen.
    let n_workers = std::env::var("JM_LAADWERKERS").ok().and_then(|v| v.parse::<usize>().ok())
        .map(|n| n.clamp(1, 16))
        .unwrap_or_else(|| crate::mengpool::fysieke_kernen().saturating_sub(1).clamp(3, 8));
    let (load_tx, load_rx) = bounded::<LoadRequest>(n_workers * 4);
    let (loaded_tx, loaded_rx) = bounded::<((u32, u32), Geladen, u64)>(256);

    // Opruim-kanaal ("janitor"): grote datastructuren die de audio-callback
    // moet loslaten (oude sample-maps bij een orgelwissel, geëvicte samples)
    // worden hierheen verplaatst en op een gewone thread gedropt. Gigabytes
    // aan Arc's vrijgeven ín de callback stalde de audio-thread seconden lang
    // (drop-storm) — precies genoeg om de watchdog te triggeren en gekraak of
    // volledige uitval te veroorzaken bij het wisselen van orgel na lang spelen.
    // Sinds 0.7.40 ook per eindigende stem (zie `GcSink`): een stem die de
    // laatste houder van een geëvicte sample is, stuurt zijn Arc hierheen.
    let (gc_tx, gc_rx) = bounded::<GcItem>(64);
    {
        let running_gc = running.clone();
        thread::spawn(move || {
            while running_gc.load(Ordering::Relaxed) {
                match gc_rx.recv_timeout(std::time::Duration::from_millis(200)) {
                    Ok(garbage) => drop(garbage),
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                }
            }
        });
    }

    // Achtergrondlader-POOL (3 workers, crossbeam-kanalen zijn MPMC): één
    // thread werkte een tutti-loslating (tientallen release-bestanden ineens)
    // serieel af, waardoor late releases seconden op hun staart wachtten en
    // zolang op het preload-fragment bleven hangen. Gedeelde staat:
    // - decode_cache (pad → Weak): GO-stops delen vaak één rank (REF) en
    //   same-file releases gebruiken hetzelfde bestand als de attack — zonder
    //   cache werd zo'n bestand per (stop,pijp)-key opnieuw gedecodeerd én
    //   geresampled. Weak: dedupliceert zolang de engine de sample vasthoudt,
    //   maar houdt zelf geen geheugen in leven (RAM-cap blijft leidend).
    // - max_generation: verzoeken van vóór een orgelwissel overslaan.
    //   De sleutel is (pad, afgekapt): een release-sample waarvan de stille staart is
    //   afgeknipt (D7) krijgt een eigen plek, zodat hij nooit gedeeld wordt met een
    //   aanslag of loop-sample uit hetzelfde bestand.
    let decode_cache: Arc<parking_lot::Mutex<HashMap<(PathBuf, bool), (u64, std::sync::Weak<SampleData>)>>> =
        Arc::new(parking_lot::Mutex::new(HashMap::new()));
    let max_generation = Arc::new(AtomicU64::new(0));
    info!("Achtergrondlader: {} werkers, startbuffer {} ms", n_workers, preload_ms());
    for worker in 0..n_workers {
        let loaded_tx_clone = loaded_tx.clone();
        let load_rx = load_rx.clone();
        let running_bg = running.clone();
        let decode_cache = decode_cache.clone();
        let max_generation = max_generation.clone();
        thread::Builder::new()
            .name(format!("sample-loader-{}", worker))
            .spawn(move || {
                // Onder normale prioriteit: WAV-decodes van vol werk (20+
                // registers loslaten/aanslaan op een natte GO-set) verdrongen
                // de audio-callback van zijn CPU-tijd → hapers/tikken. De
                // loads duren iets langer; de preload-buffers overbruggen dat.
                #[cfg(windows)]
                unsafe {
                    use windows_sys::Win32::System::Threading::{
                        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
                    };
                    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
                }
                'verzoek: while running_bg.load(Ordering::Relaxed) {
                    match load_rx.recv_timeout(std::time::Duration::from_millis(100)) {
                        Ok((key, path, target_rate, generation, odf_loop, harm_shelf, requested_at, stap)) => {
                            // Het verzoek draagt een gedeeld pad (geen allocatie in de callback); hier mag het een
                            // eigen `PathBuf` worden.
                            let path: PathBuf = path.to_path_buf();
                            let seen = max_generation.fetch_max(generation, Ordering::Relaxed).max(generation);
                            if generation < seen {
                                continue; // verouderd verzoek van een vorig orgel
                            }
                            // HarmonicShaping (0.9.41): een pijp met shaping krijgt zijn
                            // EIGEN gefilterde kopie. De decode-cache deelt op pad; dat
                            // zou de gefilterde en ongefilterde klank door elkaar halen,
                            // dus geshaped laadt buiten de cache om (lezen én schrijven).
                            // Stille staart afkappen (D7): alleen voor release-samples en
                            // alleen als het orgel dat aan heeft (drempel gezet).
                            let afkap_db = if key.1 & RELEASE_PIPE_FLAG != 0 { vpo_sampler::staart_afkap() } else { None };
                            if harm_shelf.is_none() {
                                let cache = decode_cache.lock();
                                // Eerst een al afgekapte kopie (alleen bij een actieve afkap),
                                // dan de gewone; die laatste is bijvoorbeeld de gedeelde
                                // decodering van een release uit hetzelfde bestand als de aanslag.
                                let volgorde: &[bool] = if afkap_db.is_some() { &[true, false] } else { &[false] };
                                for &afgekapt in volgorde {
                                    if let Some((g, weak)) = cache.get(&(path.clone(), afgekapt)) {
                                        if *g == generation {
                                            if let Some(cached) = weak.upgrade() {
                                                let _ = loaded_tx_clone.send((key, Geladen::Heel(cached), generation));
                                                noteer_laadlatentie(requested_at, !matches!(stap, LaadStap::Tweede));
                                                continue 'verzoek;
                                            }
                                        }
                                    }
                                }
                            }
                            // Laden in twee stappen: eerst alleen het stuk na de startbuffer. Is de rest van de
                            // opname kort, of is de startbuffer niet te verlengen (gecomprimeerd bestand), dan
                            // meteen de hele opname.
                            if let LaadStap::Eerste(pre) = &stap {
                                let over = pre.total_samples.saturating_sub(pre.attack_data.len());
                                if over > 2 * (pre.sample_rate as usize * TWEESTAP_EXTRA_MS as usize / 1000) {
                                    if let Ok(mut langer) = vpo_sampler::verleng_preload(pre, TWEESTAP_EXTRA_MS) {
                                        let rechts = langer.attack_right.as_mut();
                                        vpo_sampler::Monsters::compacteer_paar_tot(&mut langer.attack_data, rechts, sample_opslag_max());
                                        let _ = loaded_tx_clone.send((key, Geladen::Langer(Arc::new(langer)), generation));
                                        noteer_eerste_stuk(requested_at);
                                        continue 'verzoek;
                                    }
                                }
                            }
                            let t_dec = std::time::Instant::now();
                            // C2 fase 2: eerst de schijfcache (al gedecodeerd, looppunten gezet en geresampled).
                            let uit_schijfcache = vpo_sampler::schijfcache::lees(&path, target_rate, odf_loop);
                            let komt_uit_schijfcache = uit_schijfcache.is_some();
                            let geladen = match uit_schijfcache {
                                Some(sd) => Ok(sd),
                                None => load_audio(&path),
                            };
                            LOAD_T_DECODE_US.fetch_add(t_dec.elapsed().as_micros() as u64, Ordering::Relaxed);
                            match geladen {
                                Ok(mut sample_data) => {
                                    LOAD_BYTES.fetch_add(sample_data.bytes() as u64, Ordering::Relaxed);
                                    let mut bewaar_op_schijf = false;
                                    if !komt_uit_schijfcache {
                                        let mut geresampled = false;
                                        // GO-regel: ODF-looppunten winnen van de smpl-chunk —
                                        // zelfde override als het preload-pad, anders verspringt
                                        // de loop op het preload→full-upgrademoment.
                                        let t_loop = std::time::Instant::now();
                                        if let Some((ls, le)) = odf_loop {
                                            if le > ls {
                                                sample_data.loop_start = Some(ls as u64);
                                                sample_data.loop_end = Some(le as u64);
                                                vpo_sampler::optimize_loop_points(&mut sample_data);
                                            }
                                        }
                                        LOAD_T_LOOP_US.fetch_add(t_loop.elapsed().as_micros() as u64, Ordering::Relaxed);
                                        // Resample if needed
                                        let t_rs = std::time::Instant::now();
                                        if sample_data.sample_rate != target_rate {
                                            LOAD_RESAMPLED.fetch_add(1, Ordering::Relaxed);
                                            match resample(&sample_data, target_rate) {
                                                Ok(resampled) => {
                                                    sample_data = resampled;
                                                    geresampled = true;
                                                }
                                                Err(e) => {
                                                    warn!("Failed to resample {:?}: {}", path, e);
                                                    // Faal-marker: render-thread ruimt
                                                    // zijn in-flight-administratie op.
                                                    let _ = loaded_tx_clone.send((key, Geladen::Mislukt, generation));
                                                    continue;
                                                }
                                            }
                                        }
                                        LOAD_T_RESAMPLE_US.fetch_add(t_rs.elapsed().as_micros() as u64, Ordering::Relaxed);
                                        // Duur om te maken (geresampled of WavPack)? Dan straks op schijf bewaren
                                        // voor de volgende keer.
                                        bewaar_op_schijf = vpo_sampler::schijfcache::aan()
                                            && (geresampled || vpo_sampler::schijfcache::is_wavpack(&path));
                                    }
                                    // HarmonicShaping op de volledige opname — zelfde
                                    // filter (hoek in Hz) als op de startbuffer, zodat de
                                    // klank op het upgrademoment gelijk is. Niet cachen:
                                    // deze kopie is uniek voor deze geshapede pijp.
                                    if let Some(shelf) = harm_shelf {
                                        let rate = sample_data.sample_rate;
                                        let rechts = sample_data.right.as_mut().map(|r| r.f32_mut().as_mut_slice());
                                        shelf.apply(sample_data.data.f32_mut(), rechts, rate);
                                        let sample = Arc::new(sample_data);
                                        let _ = loaded_tx_clone.send((key, Geladen::Heel(sample), generation));
                                        noteer_laadlatentie(requested_at, !matches!(stap, LaadStap::Tweede));
                                        continue;
                                    }
                                    // Stille staart eraf (D7). Een sample met looppunten blijft
                                    // heel (de functie weigert), en komt dan onder (pad, false).
                                    let afgekapt = match afkap_db {
                                        Some(db) => {
                                            let weg = vpo_sampler::knip_stille_staart(&mut sample_data, db);
                                            if weg > 0 {
                                                STAART_AFGEKAPT_SAMPLES.fetch_add(1, Ordering::Relaxed);
                                                STAART_AFGEKAPT_FRAMES.fetch_add(weg as u64, Ordering::Relaxed);
                                            }
                                            weg > 0
                                        }
                                        None => false,
                                    };
                                    // C2: in de bitdiepte van de bron bewaren als dat exact kan; anders blijft
                                    // het f32. Het afspelen leest dezelfde waarden terug (bit-identiek).
                                    let rechts = sample_data.right.as_mut();
                                    if vpo_sampler::Monsters::compacteer_paar_tot(&mut sample_data.data, rechts, sample_opslag_max()) != vpo_sampler::monsters::Soort::F32 {
                                        SAMPLES_COMPACT.fetch_add(1, Ordering::Relaxed);
                                    }
                                    let sample = Arc::new(sample_data);
                                    // Schijfcache (C2 fase 2): op een eigen thread, zodat de lader niet op de schijf
                                    // wacht. Niet na een staartafkap (dan ontbreekt een stuk); de compacte opslag
                                    // verandert geen waarde. Een geshapede pijp kwam hier niet (eigen kopie, hierboven).
                                    if bewaar_op_schijf && !afgekapt {
                                        vpo_sampler::schijfcache::bewaar_later(path.clone(), target_rate, odf_loop, sample.clone());
                                    }
                                    let t_c = std::time::Instant::now();
                                    {
                                        // Verlopen generaties en dode verwijzingen opruimen.
                                        let mut cache = decode_cache.lock();
                                        cache.retain(|_, (g, w)| *g == generation && w.strong_count() > 0);
                                        cache.insert((path.clone(), afgekapt), (generation, Arc::downgrade(&sample)));
                                    }
                                    LOAD_T_CACHE_US.fetch_add(t_c.elapsed().as_micros() as u64, Ordering::Relaxed);
                                    let _ = loaded_tx_clone.send((key, Geladen::Heel(sample), generation));
                                    noteer_laadlatentie(requested_at, !matches!(stap, LaadStap::Tweede));
                                }
                                Err(e) => {
                                    warn!("Failed to background load {:?}: {}", path, e);
                                    let _ = loaded_tx_clone.send((key, Geladen::Mislukt, generation));
                                }
                            }
                        }
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                        Err(_) => break,
                    }
                }
                info!("Background loader thread stopped");
            })
            .expect("sample-loader thread spawn");
    }

    let mut samples_clone = Eigen::uit(samples);
    let mut preloads_clone = Eigen::uit(preloads);
    let mut trem_active_clone = Eigen::uit(trem_active);
    let mut voices_clone = Eigen::uit(voices);
    let mut master_gain_clone = Eigen::uit(master_gain);
    let mut pitch_offset_mul_clone = Eigen::uit(pitch_offset_mul);
    let mut auto_retune_on_clone = Eigen::uit(auto_retune_on);
    let mut force_tempered_on_clone = Eigen::uit(force_tempered_on);
    let mut master_expression_clone = Eigen::uit(master_expression);
    let mut percussive_stops_clone = Eigen::uit(percussive_stops);
    let mut division_gains_clone = Eigen::uit(division_gains);
    let mut trem_lfos_clone = Eigen::uit(trem_lfos);
    let mut stops_with_trem_clone = Eigen::uit(stops_with_trem_samples);
    let mut wind_models_clone = Eigen::uit(wind_models);
    let mut division_pans_clone = Eigen::uit(division_pans);
    let mut swell_configs_clone = Eigen::uit(swell_configs);
    let mut swell_filters_clone = Eigen::uit(swell_filters);
    let mut stop_to_division_clone = Eigen::uit(stop_to_division);
    let mut temperament_clone = Eigen::uit(temperament_ratios);
    let mut reverb_clone = Eigen::uit(reverb);
    let mut reverb_mix_clone = Eigen::uit(reverb_mix);
    let mut reverb_pos_factor_clone = Eigen::uit(reverb_pos_factor);
    let mut fdn_reverb_clone = Eigen::uit(fdn_reverb);
    let mut use_algo_reverb_clone = Eigen::uit(use_algorithmic_reverb);
    let mut eq_enabled_clone = Eigen::uit(eq_enabled);
    let mut eq_channels_clone = Eigen::uit(eq_channels);
    let mut uit_eq_aan_clone = Eigen::uit(uit_eq_aan);
    let mut uit_eq_ketens_clone = Eigen::uit(uit_eq_ketens);
    let mut voicing_clone = Eigen::uit(pipe_voicing);
    let mut odf_voicing_clone = Eigen::uit(odf_voicing);
    let mut odf_retune_clone = Eigen::uit(odf_retune);
    let mut project_tuning_clone = Eigen::uit(project_tuning);
    let mut output_channels_clone = Eigen::uit(division_output_channels);
    let mut ccis_enabled_clone = Eigen::uit(ccis_enabled);
    let mut ccis_params_clone = Eigen::uit(ccis_params);
    let mut wind_groups_clone = Eigen::uit(division_wind_groups);
    let voice_count_clone = voice_count.clone();
    let peak_left_clone = peak_left.clone();
    let peak_right_clone = peak_right.clone();
    let running_clone = running.clone();
    let command_rx_clone = command_rx.clone();
    let load_tx_clone = load_tx.clone();
    // ODF-looppunt-overrides per bestandspad (RegisterOdfLoops); alleen de
    // render-closure gebruikt dit — lookup bij het versturen van een
    // achtergrond-laadverzoek zodat de full sample dezelfde loop krijgt.
    let mut odf_loops_clone: Eigen<Arc<HashMap<PathBuf, (u32, u32)>>> = Eigen(Arc::new(HashMap::new()));

    let channels = stream_config.channels as usize;

    // Achtergrondlaad-administratie van de render-thread (closure-state, geen
    // locks): welke keys al onderweg zijn (dedup — een tutti stuurt anders
    // hetzelfde bestand tientallen keren de queue in) en de huidige laad-
    // generatie (resultaten van vóór een orgelwissel worden genegeerd).
    // Zwelkasten per rank (0.8.92): kastbussen liggen ná de divisies (index
    // enclosure_bus_base + slot); bus_ouder geeft per bus de divisie voor
    // routing en wind. Zonder kasten is bus_ouder de identiteit.
    let mut pipe_enclosures: Arc<HashMap<(u32, u32), u8>> = Arc::new(HashMap::new());
    // Eén gedeelde lege kastenkaart (D1): een reset kloont hem in plaats van een nieuwe `Arc` te maken.
    let lege_kasten: Arc<HashMap<(u32, u32), u8>> = Arc::new(HashMap::new());
    // Lege opslag voor het volgende orgel, aangeleverd door de laadthread (zie `VerseOpslag`).
    let mut verse_opslag: Option<Box<VerseOpslag>> = None;
    let mut bus_ouder: [usize; 32] = std::array::from_fn(|i| i);
    let mut enclosure_bus_base: usize = 0;
    let mut n_enclosure_buses: usize = 0;
    // Ruimtelijke galm van de set (1.1.10): extra bussen per audiogroep, die verder alles van hun ouderbus volgen.
    let mut ruimte: Option<Box<crate::ruimte::Ruimte>> = None;
    let mut ruimte_invoer = [[0.0f32; 2]; 32];
    // Lopende pizzicatopulsen: vaste tabel, één keer aangemaakt (zie `pizzicato.rs`).
    let mut pulsen = crate::pizzicato::PulsTabel::nieuw();
    let mut puls_vorige_frames = 0u32;
    let mut inflight_loads: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::with_capacity(PENDING_LOADS_CAP);
    // Laadverzoeken wachten eerst hier (0.8.92) en gaan in deadline-volgorde
    // naar de werkers: de stem waarvan de startbuffer het eerst opraakt gaat
    // voor. Verzoeken van stemmen die inmiddels weg zijn vervallen — een
    // tutti vroeg anders honderden opnamen die niemand meer nodig had,
    // terwijl klinkende stemmen op hun buffer-einde wachtten.
    let mut pending_loads: std::collections::VecDeque<(f64, LoadRequest)> = std::collections::VecDeque::with_capacity(PENDING_LOADS_CAP);
    // Per pijpsleutel de kleinste resterende startbuffer van de stemmen die
    // de volledige opname nog nodig hebben (stand van de vorige pre-pass).
    // Eén sleutel per stem die nog op zijn volledige opname wacht: hooguit zoveel als er stemmen zijn (D1: geen
    // groei in de callback, ook niet bij een tremulantwissel op een tutti).
    let mut gewenst: HashMap<(u32, u32), f64> = HashMap::with_capacity(stemmen_reserve());
    // Pijpen zonder sample waarvoor al één warn is gelogd (max 1 per pijp per orgel).
    let mut missing_sample_warned: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
    // Toetsduur-afhankelijke releases: (stop, pijp) → gesorteerde (max_ms, key).
    let mut release_meta: std::collections::HashMap<(u32, u32), Vec<(i32, u32)>> = std::collections::HashMap::new();
    // Door de sampleset opgegeven crossfade-duur per release-key (ms).
    let mut release_xfade: Arc<HashMap<(u32, u32), u32>> = Arc::new(HashMap::new());
    let mut load_generation: u64 = 0;
    // Gestapelde ranks / perspectieven (0.7.38): laadplan per stop (Arc-swap
    // via RegisterRankLayout), lineaire gain per perspectief-slot en een
    // vooraf gereserveerde scratch-Vec voor de release-spawns per laag in
    // NoteOff (nooit krimpen; groeit hooguit één keer bij >32 lagen).
    let mut rank_layout: Arc<HashMap<u32, Vec<(u8, u8)>>> = Arc::new(HashMap::new());
    let mut persp_gain: [f32; MAX_LAYERS] = [1.0; MAX_LAYERS];
    // Achtergrondgeluid-engine (0.7.97): leeg bij start; set_voices komt uit
    // de loader. De engine werkt stand-alone — niet via de voice-pool — en
    // wordt in de output-mix opgeteld ná alle registervoices, voor master_gain.
    let mut bg_engine = crate::background_sounds::BackgroundEngine::new();
    // Register-klikbuffers (0.7.99): per internal_stop_id een paar
    // (attack, release). Lege map = de sampleset heeft geen klikken.
    let mut stop_click_buffers: Arc<HashMap<u32, StopClickBuffers>> = Arc::new(HashMap::new());
    // Toetsmechaniek-buffers (0.7.102): per (divisienaam, midi_note) de klik.
    let mut keyboard_click_buffers: Arc<HashMap<(String, u8), KeyboardClickBuffer>> = Arc::new(HashMap::new());
    // Eigen volumes voor toetsklikken en registerklikken (0.8.94).
    let mut key_click_gain: f32 = 1.0;
    let mut stop_click_gain: f32 = 1.0;
    let mut release_spawn_scratch: Vec<PlayingVoice> = Vec::with_capacity(32);
    // Kladbuffers voor de stemmen die een tremulantwissel en een ReleaseStop starten (D1): eenmalig gereserveerd op
    // de stemmenreserve, in de callback alleen leeggemaakt en gevuld.
    let mut trem_spawn_scratch: Vec<PlayingVoice> = Vec::with_capacity(stemmen_reserve());
    // Opname-tap (D1): één vaste buffer; de recorder kopieert hem in een buffer uit zijn eigen pool.
    let mut rec_buf_vast: Vec<f32> = Vec::with_capacity(crate::recorder::OPNAMEBUFFER);
    let mut releasestop_spawns: Vec<PlayingVoice> = Vec::with_capacity(stemmen_reserve());
    let mut releasestop_gezien: std::collections::HashSet<u32> = std::collections::HashSet::with_capacity(stemmen_reserve());
    // RAM-plafond op volledig geladen samples. Zonder plafond groeide het
    // geheugen tijdens lang spelen onbegrensd (elke gespeelde pijp + release
    // blijft resident): uren spelen op een grote GO-set = vele GB's → paging →
    // gekraak, en een orgelwissel daarna dropte al die GB's in één callback.
    // Eviction is altijd veilig: klinkende voices houden hun eigen Arc vast;
    // een geëvicte pijp start de volgende keer gewoon weer van zijn preload.
    // Sinds 0.9.31 instelbaar via `sample_cap_bytes()` (zie daar): 1,5 GB vast
    // bleek op grote surround-sets veel te krap.
    let mut samples_bytes: usize = 0;
    let mut sample_fifo: std::collections::VecDeque<(u32, u32)> = std::collections::VecDeque::with_capacity(SAMPLES_RESERVE);
    // Afvoerluik naar de janitor (zender + wachtrij voor wat de janitor even
    // niet aankon, zie `GcSink`): alles wat de callback loslaat en groot kan
    // zijn — oude maps, stemmenlijsten, geëvicte samples én de bron van een
    // eindigende stem — gaat hierlangs in plaats van inline te droppen.
    let mut gc = GcSink::new(gc_tx.clone());
    // Master-limiter (unit-getest in vpo-audio): plafond 0.97 (~-0,26 dBFS),
    // attack ~1,5 ms (gedoseerd — één piek trekt niet het hele orgel omlaag),
    // release ~250 ms. Zie het limiterblok in de frame-lus voor waarom dit de
    // kale tanh-vervorming vervangt.
    // Release 1,2 s (was 0,25 s): na het loslaten van een groot akkoord veerde
    // de gain in een kwart seconde terug omhoog terwijl release-samples + galm
    // nog klonken — de staart zwol daardoor hoorbaar aan ("hik"). Met de
    // tragere release (plus de 300 ms-hold in de limiter zelf) volgt de gain
    // het natuurlijke uitsterven in plaats van er tegenin te pompen.
    let mut master_limiter = MasterLimiter::new(0.97, 0.0015, 1.2, sample_rate);
    // Basmanagement (F6): eigendom van de render-closure, dus zonder lock.
    let mut bas = vpo_audio::BasManagement::nieuw(sample_rate);
    // Generator voor het luidspreker-testsignaal (zie set_test_signal).
    let mut testsignaal = Testsignaal::nieuw();
    // Voor de galm-bypass: bij de overgang naar mix 0 één keer de staart
    // wissen — anders klinkt bij her-inschakelen eerst een bevroren, oude
    // staart die niets met het huidige spel te maken heeft.
    let mut reverb_was_audible = true;
    // Zwelkast per divisie (alleen op de render-thread): `division_gains` is
    // de DOELstand (gezet door SetDivisionGain); hier de gesmoothede stand
    // (τ ≈ 20 ms, per MIX_BLOCK bijgewerkt), het lineaire volume daaruit en
    // of het low-pass-filter overgeslagen wordt (kast open / geen zwelkast).
    // Voorheen sprong gain + cutoff hard per callback (zipper/trapjes) en
    // stond er powf + set_cutoff in de per-frame-lus.
    let mut swell_g = [1.0f32; 32];
    let mut swell_vol = [1.0f32; 32];
    let mut swell_bypass = [true; 32];
    let mut swell_dirty = [false; 32];
    // Wind per divisie (0.7.51), alleen op de render-thread: de snelle lade,
    // de instelling per groep, de stoten die de commando's van deze callback
    // verzamelen, het stopprofiel en het pleno per divisie, het dofferfilter
    // en de meterstaat. Het balgmodel per groep staat in `wind_models`.
    let mut laden: Vec<WindLade> = (0..32).map(|_| WindLade::new(sample_rate)).collect();
    let mut wind_instel: [WindInstelling; 32] = [WindInstelling::default(); 32];
    let mut stoot_acc = [0.0f32; 32];
    let mut wind_profielen: Arc<HashMap<u32, StopWindProfiel>> = Arc::new(HashMap::new());
    let mut wind_pleno = [0.0f32; 32];
    // Windwerk van de set (D4): leeg en 1,0 = het gewone model, bit-identiek.
    let lege_set_verbruik: Arc<HashMap<(u32, u32), f32>> = Arc::new(HashMap::new());
    let mut wind_set_verbruik: Arc<HashMap<(u32, u32), f32>> = lege_set_verbruik.clone();
    // Tremulant-golfvorm van de set (C5, stap 2): leeg = geen eigen diepten.
    let lege_trem_diepte: Arc<HashMap<(u32, u32), (f32, f32)>> = Arc::new(HashMap::new());
    let mut trem_set_diepte: Arc<HashMap<(u32, u32), (f32, f32)>> = lege_trem_diepte.clone();
    let mut wind_set_balg = [1.0f32; 32];
    let mut wind_set_daling = [1.0f32; 32];
    let mut project_wind: Option<Box<ProjectWindRuntime>> = None;
    let mut wind_flt: Vec<(OnePoleFilter, OnePoleFilter)> = (0..32)
        .map(|_| (OnePoleFilter::new(1500.0, sample_rate), OnePoleFilter::new(1500.0, sample_rate)))
        .collect();
    let mut wind_tilt = [0.0f32; 32];
    let mut lade_hold = [1.0f32; 32];
    let mut lade_hold_t = [0u32; 32];

    // Hoofdvolume glijdt per frame naar zijn doel (tijdconstante ~15 ms) in
    // plaats van per callback te springen (0.7.65). Een klik op de baan van de
    // volumeschuif (-6 naar +6 dB in één keer) gaf anders een hoorbare tik; de
    // limiter vangt alleen de piek, niet de sprong. Staat het volume stil, dan
    // staat dit precies op het doel en klinkt het identiek aan voorheen.
    let mut master_gain_nu: f32 = -1.0; // < 0: eerste callback neemt het doel over
    let master_glij_k: f32 = 1.0 - (-1.0 / (0.015 * sample_rate.max(1) as f32)).exp();

    let sample_format = supported.sample_format();
    // Blokbuffers voor de stem-major mengloop (zie render): per frame in het
    // blok de wind/trem-modulatie en de divisie-sommen. Eén keer op de heap,
    // verplaatst in de closure — de callback alloceert niets.
    const MIX_BLOCK: usize = 256;
    let mut blk_div_l: Vec<[f32; 32]> = vec![[0.0; 32]; MIX_BLOCK];
    let mut blk_div_r: Vec<[f32; 32]> = vec![[0.0; 32]; MIX_BLOCK];
    // Deel-opteltabellen voor de stukken 1.. (stuk 0 is blk_div_l/r zelf, zodat
    // het geval "één stuk" geen enkele extra bewerking kost). Eén keer op de
    // heap; de callback alloceert niets.
    let mut blk_part_l: Vec<Vec<[f32; 32]>> =
        (1..MAX_MENG_STUKKEN).map(|_| vec![[0.0f32; 32]; MIX_BLOCK]).collect();
    let mut blk_part_r: Vec<Vec<[f32; 32]>> =
        (1..MAX_MENG_STUKKEN).map(|_| vec![[0.0f32; 32]; MIX_BLOCK]).collect();
    let mut blk_wind_dev: Vec<[f32; 32]> = vec![[0.0; 32]; MIX_BLOCK];
    let mut blk_project_wind_dev: Vec<[f32; MAX_PROJECT_WIND_NODES]> = vec![[0.0; MAX_PROJECT_WIND_NODES]; MIX_BLOCK];
    let mut blk_trem_rate: Vec<[f64; 32]> = vec![[1.0; 32]; MIX_BLOCK];
    let mut blk_trem_amp: Vec<[f32; 32]> = vec![[1.0; 32]; MIX_BLOCK];
    let mut overload_callbacks: u64 = 0;
    let mut last_overload_warn: Option<std::time::Instant> = None;
    // Mengtijd van de vorige callback (ns): voorspeller voor het tijdbudget
    // van de commando-afvoer (zie drain_mag_door).
    let mut prev_mix_ns: u64 = 0;
    // Hysterese-status voor de dynamische interpolatie (0.9.30): eenmaal op
    // lichte interpolatie blijft hij dat tot de belasting ruim onder de grens
    // zakt, zodat hij tijdens een zwaar stuk niet elke callback heen en weer
    // klapt (dat middelde het voordeel juist weg).
    let mut licht_vorig = false;
    // Meldingen uit de callback (D1): de thread die er tekst van maakt.
    crate::rt_melding::start();
    // Stand van de piekmeters (D1 fase 4: in de closure in plaats van achter een lock).
    let mut piek_l_staat: f32 = 0.0;
    let mut piek_r_staat: f32 = 0.0;
    let render = move |data: &mut [f32]| {
            // Toezicht (D1, alleen met de feature `rt-toezicht`): de aanvragen van de vorige callback (incl. de
            // mengwerkers) afsluiten en vanaf hier tellen. De bewaker leeft tot het einde van de closure.
            crate::rt_toezicht::neem_callback();
            let _rt_bewaker = crate::rt_toezicht::binnen();
            crate::rt_toezicht::plek(1);
            // Flush-to-zero / denormals-are-zero op de audio-thread. De reverb-,
            // EQ- en filter-staarten dalen door denormale float-waarden (< ~1e-38),
            // die op x86 ~100x trager zijn en CPU-pieken geven → buffer-underruns →
            // hoorbaar gekraak. FTZ+DAZ klemt die waarden naar 0 (ruim onder
            // hoorbaar niveau) en houdt de rendertijd stabiel.
            #[cfg(target_arch = "x86_64")]
            #[allow(deprecated)]
            unsafe {
                use std::arch::x86_64::{_mm_getcsr, _mm_setcsr};
                _mm_setcsr(_mm_getcsr() | 0x8040); // FTZ (bit 15) | DAZ (bit 6)
            }

            // Polyfonie-kap (instelbaar) één keer per callback lezen; starttijd
            // voor de belastingsmeter.
            let live_cap = polyphony_target();
            let render_t0 = std::time::Instant::now();
            let mut mix_ns_dit: u64 = 0;
            // Segmentgrenzen voor de callback-meting (zie SEG_NAMEN), en de
            // wachttijd per lock in het voorreken-segment (zie LOCK_NAMEN).
            let mut seg_t = [render_t0; 6];
            let mut lw = [0u64; 11];

            // Paniek (0.7.74): alle stemmen los; de notencommando's die nog in
            // de wachtrij staan worden hieronder weggegooid (de toetsen gelden
            // als losgelaten), configuratie-commando's worden gewoon verwerkt.
            let paniek_purge = PANIEK.swap(false, Ordering::Relaxed);
            if paniek_purge {
                for voice in voices_clone.write().iter_mut() { voice.release(); }
                pulsen.wis();
            }

            // Aantal frames van DEZE callback = het werkbudget. De vaste kappen
            // (16 integraties, 256 commando's) waren bedacht voor 3-6 ms-buffers;
            // bij ASIO met 32 frames (0,67 ms) is dezelfde hoeveelheid werk een
            // veelvoud van de deadline — precies het haperen bij een trapwissel
            // van het crescendo (per trap: ReleaseStop per weggetrokken register
            // + een NoteOn per ingedrukte toets per bijgetrokken register).
            // Daarom schalen de budgetten nu mee met de buffergrootte; wat niet
            // past blijft FIFO in de queue voor de volgende callback (bij 32
            // frames dus hooguit enkele ms later — onhoorbaar).
            let frames_now = data.len() / channels.max(1);
            // Nagalm inkorten: één keer per callback lezen (0 = uit).
            let uitklank_grens_ms = UITKLANK_MS.load(Ordering::Relaxed);
            let natuurlijke_uitklank = NATUURLIJKE_UITKLANK.load(Ordering::Relaxed);
            RENDER_FRAMES_NOW.store(frames_now as u32, Ordering::Relaxed);
            // Stemstarts (NoteOn-fan-out, release-spawns van NoteOff én van
            // ReleaseStop): het dure werk, elk met voice-scans onder de
            // write-lock. Óók de NoteOff zelf telt mee (één eenheid per bericht):
            // een slotakkoord loslaten stuurt een NoteOff per register per toets
            // — inclusief alle koppeldoelen — en elk daarvan doet minimaal een
            // O(stemmen)-scan. frames/8 is de VLOER: ~6000 eenheden per seconde
            // (onafhankelijk van de buffergrootte), zodat de afvoer nooit
            // uithongert. Daarbovenop mag de afvoer doorgaan zolang er tijd
            // over is (drain_mag_door, 0.7.74): de verstreken tijd plus de
            // mengtijd van de vorige callback moet onder 85 % van de periode
            // blijven. Zo verwerkt een lichte callback een tutti-akkoord in
            // één keer en een zware alleen de vloer. Wat niet past blijft FIFO
            // in de wachtrij; loopt díe vol, dan bewaart de verzender het in
            // volgorde (state.rs RtOverloop) — er gaat niets verloren.
            let spawn_budget = (frames_now / 8).max(8);
            let periode_ns: u64 = if sample_rate > 0 { frames_now as u64 * 1_000_000_000 / sample_rate as u64 } else { 0 };
            // Afgeronde achtergrond-loads integreren: map-insert + O(V)-scan.
            let integrate_budget = (frames_now / 32).max(2);

            // Achtergesteld opruimwerk alsnog naar de janitor proberen te
            // schuiven (kanaal was vol op het moment van ontstaan).
            gc.flush_backlog();

            // Check for completed background loads. Gecapt per callback (budget
            // geschaald met de buffergrootte, zie boven): elke integratie doet een
            // map-insert + voice-scan; tientallen tegelijk verwerken zou de
            // callback over zijn deadline duwen. De rest wacht gewoon één
            // callback langer in het kanaal.
            let mut integrated = 0;
            while integrated < integrate_budget {
                match loaded_rx.try_recv() {
                    Ok((key, geladen, generation)) => {
                        // Resultaat van vóór een orgelwissel → volledig negeren:
                        // de key kan in het nieuwe orgel een ándere pijp
                        // betekenen, en zijn in-flight-marker (van een eventuele
                        // verse aanvraag onder dezelfde key) mag hij níet wissen.
                        if generation != load_generation {
                            continue;
                        }
                        let sample = match geladen {
                            Geladen::Heel(sample) => sample,
                            // Alleen de administratie opruimen, zodat een volgende
                            // NoteOn het opnieuw mag proberen.
                            Geladen::Mislukt => {
                                inflight_loads.remove(&key);
                                continue;
                            }
                            // Eerste stuk van een lading in twee stappen: klinkende
                            // stemmen gaan door op de langere startbuffer, en de hele
                            // opname komt in de wachtrij met de ruimte die er nu bij is.
                            Geladen::Langer(langer) => {
                                let mut rest = f64::INFINITY;
                                for voice in voices_clone.write().iter_mut() {
                                    if voice.stop_id == key.0 && voice.pipe_num == key.1 {
                                        gc.dispose_preload(voice.upgrade_to_langer(langer.clone()));
                                        if let Some(r) = voice.preload_rest_frames() { rest = rest.min(r); }
                                    }
                                }
                                let mut onderweg = false;
                                if rest.is_finite() {
                                    if let Some(g) = gewenst.get_mut(&key) { *g = rest; }
                                    let path = langer.source_path.clone();
                                    let odf_lp = odf_loops_clone.read().get(&*path).copied();
                                    onderweg = stuur_laadverzoek(&mut pending_loads, (key, path, sample_rate, load_generation, odf_lp, None, std::time::Instant::now(), LaadStap::Tweede));
                                }
                                if !onderweg {
                                    // Geen stem meer, of de wachtrij is vol: dan vraagt de stem het later zelf opnieuw.
                                    inflight_loads.remove(&key);
                                    for voice in voices_clone.write().iter_mut() {
                                        if voice.stop_id == key.0 && voice.pipe_num == key.1 { voice.load_requested = false; }
                                    }
                                }
                                gc.dispose_preload(langer);
                                integrated += 1;
                                continue;
                            }
                        };
                        inflight_loads.remove(&key);
                        let size = sample.bytes();
                        if let Some(old) = samples_clone.write().insert(key, sample.clone()) {
                            // Zelfde key opnieuw geladen: oude telling eraf en
                            // de oude Arc niet hier laten vallen (janitor-check).
                            samples_bytes = samples_bytes
                                .saturating_sub(old.bytes());
                            gc.dispose_sample(old);
                        } else {
                            sample_fifo.push_back(key);
                        }
                        samples_bytes += size;
                        // Upgrade any playing voices using this sample
                        for voice in voices_clone.write().iter_mut() {
                            if voice.stop_id == key.0 && voice.pipe_num == key.1 {
                                if let Some(oud) = voice.upgrade_to_full(sample.clone()) {
                                    gc.dispose_preload(oud);
                                }
                            }
                        }
                        integrated += 1;
                    }
                    Err(_) => break,
                }
            }

            // RAM-plafond handhaven: oudste full samples wijken (max 4 per
            // callback — begrensd werk). De drop zelf gaat naar de janitor-
            // thread zodat de callback geen grote deallocaties doet. Klinkt de
            // pijp nog, dan blijft de stem de sample vasthouden en verhuist de
            // deallocatie naar het moment dat die stem eindigt — óók dan via de
            // janitor (zie `GcSink::dispose_voice`).
            let mut evicted = 0;
            SAMPLES_BYTES_RESIDENT.store(samples_bytes, Ordering::Relaxed);
            let sample_cap = sample_cap_bytes();
            while samples_bytes > sample_cap && evicted < 4 {
                let Some(old_key) = sample_fifo.pop_front() else { break; };
                if let Some(old) = samples_clone.write().remove(&old_key) {
                    samples_bytes = samples_bytes
                        .saturating_sub(old.bytes());
                    gc.dispose_sample(old);
                    evicted += 1;
                    SAMPLE_EVICTIONS.fetch_add(1, Ordering::Relaxed);
                }
            }

            seg_t[1] = std::time::Instant::now();
            crate::rt_toezicht::plek(2);
            // Process commands. Gecapt per callback: een tutti-akkoord op veel
            // registers (of een crescendo-trapwissel) levert in één klap honderden
            // NoteOn/ReleaseStop-commando's; die allemaal binnen één callback
            // verwerken (met map-lookups en voice-scans per commando) overschrijdt
            // de realtime-deadline. Het DURE werk (stemstarts) heeft nu een budget
            // dat met de buffergrootte meeschaalt; goedkope commando's (gains,
            // config) blijven onder de vaste bovengrens van 256 vallen zodat een
            // stroom kleine commando's de callback ook niet kan vullen.
            // Zodra het budget op is stoppen we met tappen — NIET alleen voor
            // NoteOn: de FIFO-volgorde moet intact blijven, anders komt een
            // NoteOff vóór zijn NoteOn te liggen (hanger).
            // Pizzicato: de vorige callback heeft `puls_vorige_frames` frames laten klinken.
            pulsen.tik(puls_vorige_frames);
            puls_vorige_frames = frames_now as u32;
            let mut cmds_done = 0u32;
            let mut spawns_done = 0usize;
            // Staarttelling (one-shot-stemmen) één keer per callback (0.7.74)
            // en daarna bijgehouden, in plaats van een O(stemmen)-scan bij
            // élke stemstart in budget_release_voices.
            let mut one_shot_count: usize = if command_rx_clone.is_empty() { 0 } else { voices_clone.read().iter().filter(|v| v.one_shot).count() };
            // Rest van een orgelwissel-bundel (F3): gaat vóór de wachtrij en buiten het budget om, zodat er geen
            // noot tussen de commando's van één wissel kan vallen.
            let mut bundel_rest: Option<std::vec::IntoIter<AudioCommand>> = None;
            loop {
                // Afgelopen pizzicatopulsen gaan vóór alles: ze lopen als gewone NoteOff door het bestaande pad.
                let cmd = if let Some(p) = pulsen.neem_vervallen() {
                    AudioCommand::NoteOff { stop_id: p.stop_id, pipe_num: p.pipe_num, verschuiving: p.verschuiving }
                } else { match bundel_rest.as_mut().and_then(|b| b.next()) {
                    Some(c) => c,
                    None => {
                        // Lege rest van een bundel: alleen de buffer van de Vec komt vrij (één vrijgave, geen
                        // aanvraag; via de janitor zou een nieuwe Box nodig zijn).
                        bundel_rest = None;
                        if !(paniek_purge || (cmds_done < 1024 && drain_mag_door(render_t0.elapsed().as_nanos() as u64, periode_ns, prev_mix_ns, spawns_done, spawn_budget))) {
                            break;
                        }
                        let Ok(cmd) = command_rx_clone.try_recv() else { break };
                        cmd
                    }
                } };
                cmds_done += 1;
                // Pizzicato-aanslag: verder een gewone NoteOn. Zonder vrij vak geen aanslag, want een puls
                // die niet bewaakt wordt zou blijven hangen.
                let mut puls_nu: Option<(u16, u16)> = None;
                let cmd = match cmd {
                    AudioCommand::NoteOnPuls { stop_id, pipe_num, midi_note, velocity, verschuiving, toets, puls_ms } => {
                        if !pulsen.heeft_plaats() { continue; }
                        puls_nu = Some((toets, puls_ms));
                        AudioCommand::NoteOn { stop_id, pipe_num, midi_note, velocity, verschuiving }
                    }
                    c => c,
                };
                if paniek_purge && matches!(cmd, AudioCommand::NoteOn { .. } | AudioCommand::NoteOff { .. } | AudioCommand::ReleaseStop { .. }) {
                    continue;
                }
                crate::rt_toezicht::plek(2);
                match cmd {
                    AudioCommand::Bundel(v) => {
                        // Orgelwissel: een puls van het vorige orgel mag het nieuwe niet raken.
                        pulsen.wis();
                        // De verzamelaar maakt nooit een geneste bundel, dus `bundel_rest` is hier leeg.
                        if let Some(oud) = bundel_rest.replace(v.into_iter()) {
                            gc.send_boxed(oud);
                        }
                    }
                    AudioCommand::NoteOn { stop_id, pipe_num, midi_note, velocity, verschuiving } => {
                        crate::rt_toezicht::plek(10);
                        // Motor uit = geen nieuwe wind, dus geen nieuwe pijp
                        // kan aanspreken (0.8.81). Al klinkende pijpen doven
                        // via hun eigen NoteOff/release. Alleen als de set een
                        // motor-opname kent (anders is de motor fictief en
                        // blijft `blower_active` altijd true).
                        if !bg_engine.blower_active {
                            continue;
                        }
                        // Fan-out over de lagen van deze stop (gestapelde ranks
                        // en ingeschakelde perspectieven, 0.7.38): één NoteOn
                        // → één voice per laag, elk onder zijn eigen laagsleutel.
                        // Stops zonder lagen: precies het oude pad ([(0,0)]).
                        let layout: &[(u8, u8)] = rank_layout
                            .get(&stop_id)
                            .map(|v| v.as_slice())
                            .unwrap_or(&DEFAULT_LAYOUT);
                        let mut spawned_any = false;
                        // Tremulantstand van dit register: één lookup per
                        // NoteOn (gold voorheen pas ná de refcount-check).
                        let trem_on = trem_active_clone.read().contains(&stop_id);
                        // Windprofiel van deze pijp (0.7.51): één lookup per
                        // NoteOn; de constanten gaan in de stem. Perspectieven
                        // van dezelfde pijp delen het verbruik (front/rear/dry
                        // is één pijp), onhoorbare perspectieven tellen niet.
                        let wind_div = stop_to_division_clone.read().get(&stop_id).copied().unwrap_or(0) as usize;
                        let wind_grp = wind_groups_clone.read().get(wind_div).copied().unwrap_or(wind_div as u8) as usize;
                        let wi = wind_instel[wind_grp.min(31)];
                        let n_hoorbaar = layout.iter()
                            .filter(|&&(_, s)| persp_gain[(s as usize) & (MAX_LAYERS - 1)] > 0.01)
                            .count().max(1) as f32;
                        let mut pw = wind_profielen.get(&stop_id)
                            .map(|p| pijp_constanten(p, midi_note, stop_id, pipe_num, sample_rate, wi.verschil, wi.tongwerk_apart))
                            .unwrap_or_default();
                        // Windwerk van de set (D4): het verbruik van deze pijp uit de set, als die er een geeft.
                        if !wind_set_verbruik.is_empty() {
                            if let Some(&v) = wind_set_verbruik.get(&(stop_id, base_pipe(pipe_num))) {
                                pw.verbruik = v;
                            }
                        }
                        pw.verbruik /= n_hoorbaar;
                        // Tremulant-golfvorm van de set (C5): de eigen diepte van deze pijp, als die er is.
                        let trem_eigen = if trem_set_diepte.is_empty() {
                            None
                        } else {
                            trem_set_diepte.get(&(stop_id, base_pipe(pipe_num))).copied()
                        };
                        let mut stoot_nieuw = 0.0f32;
                        for &(layer, slot) in layout {
                        // Perspectief op "uit" (gain exact 0, zie
                        // SetPerspectiveGain): geen stem aanmaken. Met alle
                        // posities geladen (0.7.95) scheelt dat polyfonie ×
                        // aantal posities; alleen de actieve twee en hun
                        // buren krijgen een stem.
                        if slot > 0 && persp_gain[(slot as usize) & (MAX_LAYERS - 1)] <= 0.0 {
                            continue;
                        }
                        // Staat de tremulant aan én bestaat er een trem-opname
                        // voor deze pijp, dan is de TREM-sleutel de speelsleutel:
                        // attack, achtergrond-load, full sample en release staan
                        // daar allemaal onder. Zonder deze scheiding overschreef
                        // de eerste achtergrond-load de gedeelde sleutel en
                        // negeerde elke volgende NoteOn de tremulantstand.
                        let base_key = layer_key(pipe_num, layer);
                        let key_pipe = if trem_on
                            && preloads_clone.read().contains_key(&(stop_id, base_key | TREM_FLAG))
                        {
                            base_key | TREM_FLAG
                        } else {
                            base_key
                        };
                        let key = (stop_id, key_pipe);

                        // Één luchtkolom per pijp: klinkt deze pijp al (via de
                        // directe route of via een koppel), dan géén tweede voice
                        // spawnen maar de refcount bumpen. NoteOff decrementeert;
                        // de release komt pas als álle bronnen hebben losgelaten.
                        // Voorkomt (a) dubbele amplitude + comb-filter bij
                        // dubbele aanslag, (b) het "ontkoppelt"-effect waarbij
                        // één bron loslaten de pijp stilzette terwijl een andere
                        // nog vasthield (pedaal-koppel + zelfde noot op HW).
                        {
                            let voices_lock = voices_clone.write();
                            if let Some(v) = voices_lock.iter_mut().find(|v|
                                v.stop_id == stop_id && v.pipe_num == key.1
                                    && v.verschuiving == verschuiving
                                    && !v.releasing && !v.one_shot
                            ) {
                                v.note_on_count = v.note_on_count.saturating_add(1);
                                spawned_any = true;
                                continue;
                            }
                        }

                        // First check for fully loaded sample
                        let sample_opt = {
                            let samples_lock = samples_clone.read();
                            samples_lock.get(&key).cloned()
                        };

                        // One-shot (ODF Percussive)? Dan niet loopen maar uitklinken.
                        let one_shot = percussive_stops_clone.read().contains(&stop_id);

                        if let Some(sample) = sample_opt {
                            // Full sample available - instant playback
                            let mut voice = PlayingVoice::new_from_sample(sample.clone(), stop_id, key.1, midi_note, velocity);
                            voice.one_shot = one_shot;
                            voice.verschuiving = verschuiving;
                            voice.persp_slot = slot;
                            let hoorbaar = persp_gain[(slot as usize) & (MAX_LAYERS - 1)] > 0.01;
                            voice.zet_wind(&pw, wind_div, hoorbaar);
                            voice.zet_trem(trem_eigen);
                            if hoorbaar { stoot_nieuw += pw.verbruik; }
                            spawned_any = true;
                            {
                                let mut vl = voices_clone.write();
                                budget_release_voices_met(&mut vl, sample_rate, live_cap, one_shot_count);
                                one_shot_count += voice.one_shot as usize;
                                if push_voice_capped(&mut vl, voice, sample_rate, live_cap, &mut gc) { one_shot_count = one_shot_count.saturating_sub(1); }
                            }
                        } else {
                            // Preload-buffer (droog of tremulant — de sleutel
                            // draagt de stand al).
                            let preload_opt = {
                                let preloads_lock = preloads_clone.read();
                                preloads_lock.get(&key).cloned()
                            };

                            if let Some(preload) = preload_opt {
                                // Start playing from preload buffer immediately
                                let mut voice = PlayingVoice::new_from_preload(preload.clone(), stop_id, key.1, midi_note, velocity, sample_rate);
                                voice.one_shot = one_shot;
                                voice.verschuiving = verschuiving;
                                voice.persp_slot = slot;
                                let hoorbaar = persp_gain[(slot as usize) & (MAX_LAYERS - 1)] > 0.01;
                                voice.zet_wind(&pw, wind_div, hoorbaar);
                                voice.zet_trem(trem_eigen);
                                if hoorbaar { stoot_nieuw += pw.verbruik; }
                                spawned_any = true;

                                // Request background load of full sample.
                                // Dedup: loopt er al een load voor deze key, dan
                                // niet opnieuw insturen — de upgrade-scan pakt
                                // álle voices met deze key. Alleen markeren bij
                                // een geslaagde send: bij een volle queue mag een
                                // volgende NoteOn het opnieuw proberen.
                                if inflight_loads.contains(&key) {
                                    voice.mark_load_requested();
                                } else {
                                    let path = preload.source_path.clone();
                                    let odf_lp = odf_loops_clone.read().get(&*path).copied();
                                    if stuur_laadverzoek(&mut pending_loads, (key, path, sample_rate, load_generation, odf_lp, preload.harm_shelf, std::time::Instant::now(), LaadStap::voor(&preload))) {
                                        inflight_loads.insert(key);
                                        voice.mark_load_requested();
                                    }
                                }

                                {
                                let mut vl = voices_clone.write();
                                budget_release_voices_met(&mut vl, sample_rate, live_cap, one_shot_count);
                                one_shot_count += voice.one_shot as usize;
                                if push_voice_capped(&mut vl, voice, sample_rate, live_cap, &mut gc) { one_shot_count = one_shot_count.saturating_sub(1); }
                            }
                            }
                        }
                        } // for layer
                        // De windstoot van deze inzet: alleen voor écht
                        // gespawnde stemmen (een koppel op een al klinkende
                        // pijp bumpt de refcount en opent geen ventiel).
                        if stoot_nieuw > 0.0 { stoot_acc[wind_div.min(31)] += stoot_nieuw; }
                        // Elke laag is een mogelijke stemstart: tel de hele
                        // fan-out mee in het werkbudget van deze callback.
                        spawns_done += layout.len();
                        // Pizzicato: alleen een aanslag die echt meetelt krijgt een einde; anders zou de late
                        // vrijgave het aandeel van een andere toets op dezelfde pijp wegnemen.
                        if spawned_any {
                            if let Some((toets, ms)) = puls_nu {
                                pulsen.voeg_toe(stop_id, pipe_num, verschuiving, toets, crate::pizzicato::puls_frames(ms, sample_rate as u32));
                            }
                        }
                        if !spawned_any {
                            // Max één warn per pijp: dit pad is bereikbaar in
                            // normaal spel (onopgeloste REF-pijpen) en logde
                            // voorheen bij ÉLKE toetsaanslag — bestand-I/O
                            // onder een globale mutex in de audio-callback
                            // (auditbevinding 3). Alleen als géén enkele laag
                            // iets spawnde (een laag met een gat is normaal).
                            if missing_sample_warned.insert((stop_id, pipe_num)) {
                                crate::rt_melding::meld(crate::rt_melding::RtMelding::GeenSample { stop: stop_id, pijp: pipe_num });
                            }
                        }
                    }
                    AudioCommand::RegisterReleaseMeta(m) => {
                        // Oude kaart (een Vec per sleutel) naar de janitor (D1).
                        let oud = std::mem::replace(&mut release_meta, m);
                        if !oud.is_empty() { gc.send_boxed(oud); }
                    }
                    AudioCommand::RegisterRankLayout(m) => {
                        let oud = std::mem::replace(&mut rank_layout, m);
                        gc.send_arc(oud);
                    }
                    AudioCommand::SetPerspectiveGain { slot, gain_db } => {
                        if slot > 0 && (slot as usize) < MAX_LAYERS {
                            // ≤ −300 dB = "uit" (PERSPECTIEF_UIT_DB): exact 0,
                            // zodat de NoteOn-lus voor dit slot géén stem
                            // aanmaakt. −120 dB ("stil") blijft > 0: wél een
                            // stem, onhoorbaar — voor de buurposities van de
                            // luisterpositie, zodat een vastgehouden akkoord
                            // het schuiven blijft volgen.
                            persp_gain[slot as usize] = if gain_db <= -300.0 { 0.0 } else { 10f32.powf(gain_db / 20.0) };
                        }
                    }
                    AudioCommand::SetBackgroundVoices(mut doos) => {
                        // Oude voices (tientallen MB) via de janitor droppen,
                        // niet in de callback; ze gaan terug in dezelfde doos.
                        bg_engine.wissel_voices(&mut doos);
                        gc.send_box(doos);
                    }
                    AudioCommand::SetBackgroundGain { gain_lineair } => {
                        bg_engine.set_global_gain(gain_lineair);
                    }
                    AudioCommand::SetMechanicsGains { motor, keys, stops } => {
                        bg_engine.set_motor_gain(motor);
                        key_click_gain = if keys.is_finite() { keys.clamp(0.0, 4.0) } else { 1.0 };
                        stop_click_gain = if stops.is_finite() { stops.clamp(0.0, 4.0) } else { 1.0 };
                    }
                    AudioCommand::SetBlowerActive(active) => {
                        bg_engine.set_blower(active);
                    }
                    AudioCommand::SetToyActive { name, active } => {
                        bg_engine.set_toy(&name, active);
                    }
                    AudioCommand::SetForceTempered(on) => {
                        *force_tempered_on_clone.write() = on;
                    }
                    AudioCommand::SetAutoRetune(on) => {
                        *auto_retune_on_clone.write() = on;
                    }
                    AudioCommand::SetPitchOffsetCents(cents) => {
                        let c = if cents.is_finite() { cents.clamp(-200.0, 200.0) } else { 0.0 };
                        *pitch_offset_mul_clone.write() = 2.0_f64.powf(c as f64 / 1200.0);
                    }
                    AudioCommand::SetBackgroundChannels { kind, channels } => {
                        use vpo_sampler::grandorgue::BackgroundSoundKind as K;
                        let k = match kind {
                            0 => K::Blower,
                            1 => K::Ambient,
                            2 => K::Toy,
                            3 => K::TremulantNoise,
                            _ => continue,
                        };
                        bg_engine.set_channels_for_kind(k, channels);
                    }
                    AudioCommand::RegisterStopClicks(map) => {
                        let oud = std::mem::replace(&mut stop_click_buffers, map);
                        gc.send_arc(oud);
                    }
                    AudioCommand::RegisterKeyboardClicks(map) => {
                        let oud = std::mem::replace(&mut keyboard_click_buffers, map);
                        gc.send_arc(oud);
                    }
                    AudioCommand::PlayKeyboardClick { division, midi_note, is_attack } => {
                        if let Some(buf) = keyboard_click_buffers.get(&(division, midi_note)) {
                            let (data_l, data_r, rate) = if is_attack {
                                (buf.attack_l.clone(), buf.attack_r.clone(), buf.attack_rate)
                            } else {
                                (buf.release_l.clone(), buf.release_r.clone(), buf.release_rate)
                            };
                            if let Some(l) = data_l {
                                bg_engine.fire_one_shot(crate::background_sounds::BackgroundVoice {
                                    kind: vpo_sampler::grandorgue::BackgroundSoundKind::Ambient,
                                    name: String::new(),
                                    data_l: l,
                                    data_r,
                                    rate,
                                    voice_gain: 10f32.powf(-6.0 / 20.0) * key_click_gain,
                                    loop_start: None,
                                    loop_end: None,
                                });
                            }
                        }
                    }
                    AudioCommand::PlayStopClick { internal_stop_id, is_attack } => {
                        if let Some(buf) = stop_click_buffers.get(&internal_stop_id) {
                            let (data_l, data_r, rate) = if is_attack {
                                (buf.attack_l.clone(), buf.attack_r.clone(), buf.attack_rate)
                            } else {
                                (buf.release_l.clone(), buf.release_r.clone(), buf.release_rate)
                            };
                            if let Some(l) = data_l {
                                bg_engine.fire_one_shot(crate::background_sounds::BackgroundVoice {
                                    kind: vpo_sampler::grandorgue::BackgroundSoundKind::Ambient,
                                    name: String::new(),
                                    data_l: l,
                                    data_r,
                                    rate,
                                    // Register-klik moet duidelijk hoorbaar zijn,
                                    // maar niet overheersend; -6 dB voelt juist.
                                    voice_gain: 10f32.powf(-6.0 / 20.0) * stop_click_gain,
                                    loop_start: None,
                                    loop_end: None,
                                });
                            }
                        }
                    }
                    AudioCommand::NoteOff { stop_id, pipe_num, verschuiving } => {
                        crate::rt_toezicht::plek(11);
                        // Echte release-samples (opgenomen kerkakoestiek): staan
                        // onder de gemarkeerde key. Gevonden → start een one-shot
                        // release-voice op het huidige niveau van de stervende
                        // voice; de sustain fade't toonhoogte-afhankelijk uit
                        // (GrandOrgue get_fader_length: bas ~184 ms, discant ~6 ms)
                        // wat als crossfade werkt. Niet gevonden → fade alleen.
                        // De KEUZE van de release (kort R0 / lang R1 / default)
                        // hangt af van de gespeelde duur en gebeurt per voice in
                        // de lus (MaxKeyPressTime, 0.7.26). Match op de KALE
                        // pijp (base_pipe): één NoteOff laat alle lagen van
                        // die toets los, elk met de release van zijn eigen laag
                        // (release_spawn_scratch: één release-voice per laag).
                        let (grens_ms, natuurlijk) = uitklank_voor(stop_id, uitklank_grens_ms, natuurlijke_uitklank, &project_tuning_clone.read());
                        let mut voices_lock = voices_clone.write();
                        for voice in voices_lock.iter_mut() {
                            // One-shot-voices (Percussive: klok) klinken uit en
                            // negeren note-off, zoals GrandOrgue dat doet.
                            if voice.stop_id == stop_id && base_pipe(voice.pipe_num) == pipe_num
                                && voice.verschuiving == verschuiving
                                && !voice.releasing && !voice.one_shot
                            {
                                // Refcount: er is meer dan één bron actief op
                                // deze pijp → alleen decrementeren, geen release.
                                if voice.note_on_count > 1 {
                                    voice.note_on_count -= 1;
                                    continue;
                                }
                                voice.note_on_count = 0;
                                // Crossfade-duur tussen speelnoot en release: de
                                // automatische (GrandOrgue get_fader_length) tenzij
                                // de gekozen release een eigen lengte meebrengt.
                                let mut fade_ms = release_fade_ms(voice.midi_note);
                                {
                                    // Laagsleutel van déze voice (niet de inkomende
                                    // kale pipe_num): release-meta en -buffers
                                    // staan per laag geregistreerd. De TREM-vlag
                                    // reist mee: een tremulant-voice zoekt eerst
                                    // zijn eigen trem-release op.
                                    let vpipe = voice.pipe_num;
                                    let note_ms = voice.age_samples as f32 * 1000.0 / (sample_rate.max(1)) as f32;
                                    // Toetsduur-release kiezen: eerste variant met
                                    // max_ms ≥ gespeelde duur; anders de default
                                    // (-1, achteraan). Geen meta → klassieke key.
                                    let pick = |vp: u32| -> u32 {
                                        release_meta.get(&(stop_id, vp))
                                            .and_then(|list| list.iter()
                                                .find(|(max_ms, _)| *max_ms >= 0 && note_ms as i64 <= *max_ms as i64)
                                                .or_else(|| list.last())
                                                .map(|(_, key)| *key))
                                            .unwrap_or(vp | RELEASE_PIPE_FLAG)
                                    };
                                    let mut chosen_pipe = pick(vpipe);
                                    let mut release_key = (stop_id, chosen_pipe);
                                    let mut rel_full = samples_clone.read().get(&release_key).cloned();
                                    // Preload óók bij een geladen full sample ophalen:
                                    // die draagt trim_start = segment-start (release-
                                    // uitsnede in hetzelfde bestand).
                                    let mut rel_pre = preloads_clone.read().get(&release_key).cloned();
                                    if rel_full.is_none() && rel_pre.is_none() && vpipe & TREM_FLAG != 0 {
                                        // Sampleset zonder aparte trem-release: de
                                        // droge release van dezelfde pijp geldt dan
                                        // ook met tremulant aan (GO IsTremulant=-1).
                                        chosen_pipe = pick(vpipe & !TREM_FLAG);
                                        release_key = (stop_id, chosen_pipe);
                                        rel_full = samples_clone.read().get(&release_key).cloned();
                                        rel_pre = preloads_clone.read().get(&release_key).cloned();
                                    }
                                    if rel_full.is_none() && rel_pre.is_none() {
                                        // Standaard-release uit het aanslagbestand niet
                                        // geladen (geen cue-marker): dan de langste
                                        // getimede variant, zoals vóór 0.9.40.
                                        if let Some(k) = langste_getimede_release(&release_meta, stop_id, vpipe) {
                                            chosen_pipe = k;
                                            release_key = (stop_id, k);
                                            rel_full = samples_clone.read().get(&release_key).cloned();
                                            rel_pre = preloads_clone.read().get(&release_key).cloned();
                                        }
                                    }
                                    if rel_full.is_none() && rel_pre.is_none() {
                                        // Loslaten: het ventiel gaat dicht, de lade krijgt een
                                        // opstoot (0,4x de inzetstoot, Fisk's 'positive pulse').
                                        stoot_acc[voice.c_div.min(31)] -= 0.4 * voice.c_wind_flow;
                                        // De pijp zwijgt: wat nog klinkt is uitsterven en galm, en dat volgt
                                        // de wind niet meer. Bevries de afwijking (de staart erft hem mee).
                                        voice.c_dev_a = 0.0;
                                        voice.release_ms(fade_ms, sample_rate);
                                        continue;
                                    }
                                    // Door de sampleset opgegeven crossfade-duur
                                    // (ReleaseCrossfadeLength) wint van de
                                    // automatische, toonhoogte-afhankelijke duur.
                                    if let Some(ms) = release_xfade.get(&release_key) {
                                        fade_ms = *ms as f32;
                                    }
                                    // Niveau-overname: de release start op het
                                    // huidige envelope-niveau van de sustain.
                                    // Staccato-schaling geldt voor ÉLKE gekozen
                                    // release, ook een MaxKeyPressTime-variant
                                    // (GrandOrgue CreateReleaseSampler kent geen
                                    // uitzondering voor de default): de "time to
                                    // full reverb" wordt berekend uit de lengte
                                    // van de GEKOZEN release. Een R1 die bij
                                    // 150 ms toetsdruk is opgenomen dekt een tik
                                    // van 40 ms niet — zonder schaling bloeide
                                    // die staart op vol niveau op.
                                    let rel_secs = rel_pre.as_ref()
                                        .map(|p| p.total_samples as f32 / (p.sample_rate.max(1)) as f32)
                                        .unwrap_or(2.0);
                                    // Fase-uitlijning (GrandOrgue-stijl, fase B):
                                    // start de release op de positie waarvan de
                                    // golfvorm aansluit op de stervende stem —
                                    // start op frame 0 gaf een hoorbare tik.
                                    let align_pos: u64 = rel_pre.as_ref()
                                        .and_then(|p| p.align_table.as_ref())
                                        .map(|t| t.position_for(voice.hist_last, voice.hist_prev) as u64)
                                        .unwrap_or(0);
                                    let mut rv = if let Some(sample) = rel_full.clone() {
                                        let mut v = PlayingVoice::new_from_sample(sample, stop_id, release_key.1, voice.midi_note, 1.0);
                                        // Same-file release: de volledige sample is
                                        // het HELE bestand — spring naar het
                                        // release-segment (cue-marker) + de
                                        // fase-uitlijn-offset, in output-rate frames
                                        // (de full sample is naar output-rate
                                        // geresampled).
                                        if let Some(ref pre) = rel_pre {
                                            if pre.sample_rate > 0 {
                                                v.position = (pre.trim_start as u64 + align_pos) as f64
                                                    * sample_rate as f64 / pre.sample_rate as f64;
                                            }
                                        }
                                        v
                                    } else {
                                        let pre = rel_pre.clone().unwrap();
                                        let mut v = PlayingVoice::new_from_preload(
                                            pre, stop_id, release_key.1, voice.midi_note, 1.0, sample_rate,
                                        );
                                        // Fase-uitlijning: preload-data begint op het
                                        // segment; positie is in bron-frames.
                                        if align_pos > 0 {
                                            v.position = align_pos as f64;
                                        }
                                        // Stream de volledige release-staart bij (met dedup).
                                        if let Some((path, shelf, stap)) = v.needs_background_load() {
                                            let odf_lp = odf_loops_clone.read().get(&*path).copied();
                                            if inflight_loads.contains(&release_key) {
                                                v.mark_load_requested();
                                            } else if stuur_laadverzoek(&mut pending_loads, (release_key, path, sample_rate, load_generation, odf_lp, shelf, std::time::Instant::now(), stap)) {
                                                inflight_loads.insert(release_key);
                                                v.mark_load_requested();
                                            }
                                        }
                                        v
                                    };
                                    rv.one_shot = true;
                                    // Perspectief-gain overerven: de release van
                                    // een rear-laag klinkt op rear-niveau (anders
                                    // een niveausprong bij loslaten).
                                    rv.persp_slot = voice.persp_slot;
                                    rv.verschuiving = voice.verschuiving;
                                    rv.erf_wind(&*voice, true);
                                    // Niveau, infade en uitsterven, ook bij een korte noot en bij Nagalm inkorten.
                                    start_uitklank(&mut rv, Uitklank {
                                        niveau: voice.envelope,
                                        note_ms,
                                        midi_note: voice.midi_note,
                                        release_secs: rel_secs,
                                        opname_ms: opname_toetsduur(&release_meta, release_key),
                                        fade_ms,
                                        grens_ms,
                                        natuurlijk,
                                    }, sample_rate);
                                    release_spawn_scratch.push(rv);
                                }
                                // Loslaten: het ventiel gaat dicht, de lade krijgt een
                                // opstoot (0,4x de inzetstoot, Fisk's 'positive pulse').
                                stoot_acc[voice.c_div.min(31)] -= 0.4 * voice.c_wind_flow;
                                // De pijp zwijgt: wat nog klinkt is uitsterven en galm, en dat volgt
                                // de wind niet meer. Bevries de afwijking (de staart erft hem mee).
                                voice.c_dev_a = 0.0;
                                voice.release_ms(fade_ms, sample_rate);
                            }
                        }
                        // Werkbudget: één eenheid voor het bericht zelf (élke
                        // NoteOff doet de O(stemmen)-scan hierboven onder de
                        // write-lock, ook als er niets los te laten valt) plus
                        // één per daadwerkelijk gespawnde release-stem — dat is
                        // het dure deel (sample-lookups, fase-uitlijning,
                        // staartbudget). Zonder deze telling glipte een
                        // slotakkoord loslaten (NoteOff per register per toets,
                        // koppeldoelen incluis) ongelimiteerd door één callback
                        // heen: precies de piek die als haperen te horen was.
                        // Het bericht is hier al volledig afgehandeld — we
                        // splitsen dus niets; de rest van de wachtrij schuift
                        // gewoon FIFO door naar de volgende callback.
                        spawns_done += 1 + release_spawn_scratch.len();
                        for rv in release_spawn_scratch.drain(..) {
                            budget_release_voices_met(&mut voices_lock, sample_rate, live_cap, one_shot_count);
                            one_shot_count += rv.one_shot as usize;
                            if push_voice_capped(&mut voices_lock, rv, sample_rate, live_cap, &mut gc) { one_shot_count = one_shot_count.saturating_sub(1); }
                        }
                    }
                    AudioCommand::ReleaseStop { stop_id } => {
                        crate::rt_toezicht::plek(12);
                        pulsen.wis_stop(stop_id);
                        let (grens_ms, natuurlijk) = uitklank_voor(stop_id, uitklank_grens_ms, natuurlijke_uitklank, &project_tuning_clone.read());
                        // Alle klinkende pijpen van dit register loslaten, met
                        // dezelfde release-sample-logica als NoteOff (opgenomen
                        // kerkakoestiek per pijp, maximaal één per pijp).
                        let mut voices_lock = voices_clone.write();
                        // Vooraf gereserveerde kladbuffers (D1).
                        let spawned = &mut releasestop_gezien;
                        spawned.clear();
                        let spawns = &mut releasestop_spawns;
                        spawns.clear();
                        for voice in voices_lock.iter_mut() {
                            if voice.stop_id != stop_id || voice.releasing || voice.one_shot {
                                continue;
                            }
                            // Toetsduur-release kiezen — zelfde model als NoteOff.
                            let note_ms = voice.age_samples as f32 * 1000.0 / (sample_rate.max(1)) as f32;
                            let vpipe = voice.pipe_num;
                            let pick = |vp: u32| -> u32 {
                                release_meta.get(&(stop_id, vp))
                                    .and_then(|list| list.iter()
                                        .find(|(max_ms, _)| *max_ms >= 0 && note_ms as i64 <= *max_ms as i64)
                                        .or_else(|| list.last())
                                        .map(|(_, key)| *key))
                                    .unwrap_or(vp | RELEASE_PIPE_FLAG)
                            };
                            let mut release_key = (stop_id, pick(vpipe));
                            let mut fade_ms = release_fade_ms(voice.midi_note);
                            // Eén release per pijp+laag; de TREM-vlag telt hier niet
                            // mee zodat een droge en een trem-voice op dezelfde pijp
                            // samen één staart geven.
                            if !spawned.contains(&(vpipe & !TREM_FLAG)) {
                                let mut rel_full = samples_clone.read().get(&release_key).cloned();
                                let mut rel_pre = preloads_clone.read().get(&release_key).cloned();
                                if rel_full.is_none() && rel_pre.is_none() && vpipe & TREM_FLAG != 0 {
                                    // Geen trem-release → droge release (zie NoteOff).
                                    release_key = (stop_id, pick(vpipe & !TREM_FLAG));
                                    rel_full = samples_clone.read().get(&release_key).cloned();
                                    rel_pre = preloads_clone.read().get(&release_key).cloned();
                                }
                                if rel_full.is_none() && rel_pre.is_none() {
                                    // Zie NoteOff: langste getimede variant als vangnet.
                                    if let Some(k) = langste_getimede_release(&release_meta, stop_id, vpipe) {
                                        release_key = (stop_id, k);
                                        rel_full = samples_clone.read().get(&release_key).cloned();
                                        rel_pre = preloads_clone.read().get(&release_key).cloned();
                                    }
                                }
                                if let Some(ms) = release_xfade.get(&release_key) {
                                    fade_ms = *ms as f32;
                                }
                                if rel_full.is_some() || rel_pre.is_some() {
                                    // Staccato-schaal op ELKE gekozen release
                                    // (ook MaxKeyPressTime-varianten) + fase-
                                    // uitlijning — zie NoteOff.
                                    let rel_secs = rel_pre.as_ref()
                                        .map(|p| p.total_samples as f32 / (p.sample_rate.max(1)) as f32)
                                        .unwrap_or(2.0);
                                    // Fase-uitlijning — zie NoteOff.
                                    let align_pos: u64 = rel_pre.as_ref()
                                        .and_then(|p| p.align_table.as_ref())
                                        .map(|t| t.position_for(voice.hist_last, voice.hist_prev) as u64)
                                        .unwrap_or(0);
                                    let mut rv = if let Some(sample) = rel_full {
                                        let mut v = PlayingVoice::new_from_sample(sample, stop_id, release_key.1, voice.midi_note, 1.0);
                                        // Same-file release: spring naar het segment
                                        // + fase-offset (zie NoteOff voor de uitleg).
                                        if let Some(ref pre) = rel_pre {
                                            if pre.sample_rate > 0 {
                                                v.position = (pre.trim_start as u64 + align_pos) as f64
                                                    * sample_rate as f64 / pre.sample_rate as f64;
                                            }
                                        }
                                        v
                                    } else {
                                        let pre = rel_pre.unwrap();
                                        let mut v = PlayingVoice::new_from_preload(
                                            pre, stop_id, release_key.1, voice.midi_note, 1.0, sample_rate,
                                        );
                                        if align_pos > 0 {
                                            v.position = align_pos as f64;
                                        }
                                        if let Some((path, shelf, stap)) = v.needs_background_load() {
                                            let odf_lp = odf_loops_clone.read().get(&*path).copied();
                                            if inflight_loads.contains(&release_key) {
                                                v.mark_load_requested();
                                            } else if stuur_laadverzoek(&mut pending_loads, (release_key, path, sample_rate, load_generation, odf_lp, shelf, std::time::Instant::now(), stap)) {
                                                inflight_loads.insert(release_key);
                                                v.mark_load_requested();
                                            }
                                        }
                                        v
                                    };
                                    rv.one_shot = true;
                                    // Perspectief-gain overerven (zie NoteOff).
                                    rv.persp_slot = voice.persp_slot;
                                    rv.verschuiving = voice.verschuiving;
                                    rv.erf_wind(&*voice, true);
                                    // Niveau, infade en uitsterven, ook bij een korte noot en bij Nagalm inkorten.
                                    start_uitklank(&mut rv, Uitklank {
                                        niveau: voice.envelope,
                                        note_ms,
                                        midi_note: voice.midi_note,
                                        release_secs: rel_secs,
                                        opname_ms: opname_toetsduur(&release_meta, release_key),
                                        fade_ms,
                                        grens_ms,
                                        natuurlijk,
                                    }, sample_rate);
                                    spawns.push(rv);
                                    spawned.insert(vpipe & !TREM_FLAG);
                                }
                            }
                            // Loslaten: het ventiel gaat dicht, de lade krijgt een
                            // opstoot (0,4x de inzetstoot, Fisk's 'positive pulse').
                            stoot_acc[voice.c_div.min(31)] -= 0.4 * voice.c_wind_flow;
                            // De pijp zwijgt: wat nog klinkt is uitsterven en galm, en dat volgt
                            // de wind niet meer. Bevries de afwijking (de staart erft hem mee).
                            voice.c_dev_a = 0.0;
                            voice.release_ms(fade_ms, sample_rate);
                        }
                        // ATOMAIR houden: een half uitgevoerde ReleaseStop zou bij
                        // pedaaljitter rond een trapgrens (hysterese H=2) door de
                        // direct volgende NoteOn van hetzelfde register worden
                        // ingehaald — de nieuwe stem raakt dan in de lopende
                        // release verstrikt en de noot valt dood. Wel telt het
                        // gedane werk mee, zodat de rest van de queue naar de
                        // volgende callback doorschuift.
                        //
                        // Boeking net als bij NoteOff: één eenheid voor het
                        // bericht ZELF plus één per gespawnde staart. De
                        // verzendkant stuurt ReleaseStop onvoorwaardelijk bij
                        // elke registerwissel, dus een ReleaseStop die niets
                        // loslaat is de regel — en die doet wél de volledige
                        // O(stemmen)-scan hierboven onder de write-lock. Op 0
                        // boeken liet een crescendo-trapwissel (tientallen
                        // registers ineens) gratis door de callback glippen.
                        spawns_done += 1 + spawns.len();
                        for rv in spawns.drain(..) {
                            budget_release_voices_met(&mut voices_lock, sample_rate, live_cap, one_shot_count);
                            one_shot_count += rv.one_shot as usize;
                            if push_voice_capped(&mut voices_lock, rv, sample_rate, live_cap, &mut gc) { one_shot_count = one_shot_count.saturating_sub(1); }
                        }
                    }
                    AudioCommand::RegisterPercussiveStops(set) => {
                        *percussive_stops_clone.write() = set;
                    }
                    AudioCommand::RegisterOdfVoicings(map) => {
                        *odf_voicing_clone.write() = map;
                    }
                    AudioCommand::RegisterOdfRetune(map) => {
                        *odf_retune_clone.write() = map;
                    }
                    AudioCommand::RegisterProjectTuning(map) => {
                        let oud = std::mem::replace(&mut *project_tuning_clone.write(), map);
                        gc.send_arc(oud);
                    }
                    AudioCommand::RegisterOdfLoops(map) => {
                        // Oude kaart (een pad per sleutel) naar de janitor, niet hier vrijgeven (D1).
                        let oud = std::mem::replace(&mut *odf_loops_clone.write(), map);
                        gc.send_arc(oud);
                    }
                    AudioCommand::AllNotesOff => {
                        for voice in voices_clone.write().iter_mut() {
                            voice.release();
                        }
                        pulsen.wis();
                    }
                    AudioCommand::PulsLos { toets } => { pulsen.los(toets); }
                    // Hierboven al omgezet in een NoteOn.
                    AudioCommand::NoteOnPuls { .. } => {}
                    AudioCommand::SetMasterGain(db) => {
                        *master_gain_clone.write() = 10.0_f32.powf(db / 20.0);
                    }
                    AudioCommand::SetMasterExpression(factor) => {
                        *master_expression_clone.write() = factor.clamp(0.0, 1.0);
                    }
                    AudioCommand::SetReverbMix(mix) => {
                        *reverb_mix_clone.write() = mix;
                        if let Some(ref mut rev) = *reverb_clone.write() {
                            rev.set_mix(mix);
                        }
                    }
                    AudioCommand::SetReverbPositionFactor(f) => {
                        *reverb_pos_factor_clone.write() = f.clamp(0.0, 2.0);
                    }
                    AudioCommand::RegisterPreloadBuffers(buffers) => {
                        let n_buffers = buffers.len();
                        // Clear previous and register new preload buffers.
                        // Oude maps naar de janitor: dit is
                        // het orgelwissel-pad — na uren spelen zaten hier GB's.
                        //
                        // Eerst de wachtende laadverzoeken weg (D1): die houden paden van de oude preloads vast. Zolang
                        // de oude preload-kaart nog hier is, valt bij het opruimen geen laatste verwijzing in de callback.
                        load_generation += 1;
                        inflight_loads.clear();
                        pending_loads.clear();
                        // Lege opslag van de laadthread (D1, `VerseOpslag`): de oude samples en stemmen gaan in
                        // dezelfde Box terug naar de janitor, dus geen aanvraag in de callback. Zonder (oude route,
                        // bijvoorbeeld een los commando uit een test) worden ze hier gemaakt.
                        let mut vers = verse_opslag.take();
                        {
                            let samples_lock = samples_clone.write();
                            match vers.as_mut() {
                                Some(v) => std::mem::swap(&mut *samples_lock, &mut v.samples),
                                None => {
                                    let old = std::mem::replace(&mut *samples_lock, lege_samplesmap());
                                    gc.send_boxed(old);
                                }
                            }
                            // Ruimte voor de volledige WAV's die straks per
                            // achtergrond-load IN de callback worden ingevoegd
                            // (met `VerseOpslag` is de plaats er al: dan geen aanvraag).
                            samples_lock.reserve(n_buffers);
                            samples_bytes = 0;
                            sample_fifo.clear();
                        }
                        {
                            // F3: de kaart uit het commando wordt de nieuwe generatie (alleen een `Arc`-wissel;
                            // tot nu toe werd hij hier element voor element gekopieerd).
                            let old = std::mem::replace(&mut *preloads_clone.write(), buffers);
                            gc.send_arc(old);
                        }
                        {
                            let voices_lock = voices_clone.write();
                            match vers.as_mut() {
                                Some(v) => std::mem::swap(&mut *voices_lock, &mut v.stemmen),
                                None => {
                                    let old = std::mem::replace(&mut *voices_lock, lege_stemmenlijst());
                                    gc.send_boxed(old);
                                }
                            }
                        }
                        if let Some(v) = vers {
                            gc.send_box(v);
                        }
                        // Vooraf reserveren zodat de callback niet rehasht
                        // (de set is al op PENDING_LOADS_CAP gereserveerd).
                        inflight_loads.reserve(n_buffers.min(PENDING_LOADS_CAP));
                        missing_sample_warned.clear();
                        // Vers orgel = verse limiter-staat (geen ingehouden gain
                        // van een luide passage op het vorige orgel).
                        master_limiter.reset();
                    }
                    AudioCommand::VerseOpslag(v) => {
                        if let Some(oud) = verse_opslag.replace(v) {
                            gc.send_box(oud);
                        }
                    }
                    AudioCommand::RegisterTremStops(set) => {
                        *stops_with_trem_clone.write() = set;
                    }
                    AudioCommand::RegisterReleaseCrossfade(map) => {
                        release_xfade = map;
                    }
                    AudioCommand::SetTremulant { stop_ids, active } => {
                        crate::rt_toezicht::plek(13);
                        // Crossfade: for currently playing voices on these stops,
                        // fade out old source and start new voice from alternate buffer
                        // Vooraf gereserveerde kladbuffer (D1): geen nieuwe Vec per tremulantwissel.
                        let new_voices = &mut trem_spawn_scratch;
                        new_voices.clear();
                        // Aantal daadwerkelijk gestarte crossfade-stemmen; gaat
                        // na afloop als werkeenheden op `spawns_done`.
                        let spawned_count;
                        {
                            let mut voices_lock = voices_clone.write();
                            for voice in voices_lock.iter_mut() {
                                if stop_ids.contains(&voice.stop_id) && !voice.releasing && !voice.one_shot {
                                    // Andere stand van DEZELFDE pijp: aan → TREM-vlag
                                    // erbij, uit → eraf. Staat de voice al in de
                                    // gevraagde stand, dan is er niets te doen.
                                    let alt_pipe = if active {
                                        voice.pipe_num | TREM_FLAG
                                    } else {
                                        voice.pipe_num & !TREM_FLAG
                                    };
                                    if alt_pipe == voice.pipe_num {
                                        continue;
                                    }
                                    let key = (voice.stop_id, alt_pipe);
                                    let alt_buffer = preloads_clone.read().get(&key).cloned();
                                    if let Some(alt_buf) = alt_buffer {
                                        // Niveau van de klinkende stem BEWAREN vóór
                                        // de uitfade: crossfade_release() zet
                                        // target_envelope op 0, en dat veld ging
                                        // daarna als startniveau naar de nieuwe stem
                                        // — die fadete dus naar stilte in plaats van
                                        // naar het niveau van de oude (tremulant
                                        // omschakelen tijdens het klinken maakte de
                                        // noot stil; bestond al vóór 0.7.39, maar was
                                        // pas meetbaar met echte tremulant-opnamen).
                                        let level = voice.target_envelope.max(voice.envelope);
                                        // Startpositie in het domein van de DOEL-
                                        // buffer: de positie van de klinkende stem
                                        // staat in de coördinaten van zijn eigen
                                        // bron (volledige sample op uitgangsrate,
                                        // óf preload op bronrate mét trim). Ruw
                                        // doorgeven liet de nieuwe stem op een
                                        // willekeurige plek of voorbij het einde
                                        // landen — zie crossfade_position_in.
                                        let start_pos =
                                            voice.crossfade_position_in(&alt_buf, sample_rate);
                                        // Fade out current voice slowly
                                        voice.crossfade_release();
                                        // Create new voice from alternate buffer at same position.
                                        // De nieuwe voice draagt de ALT-sleutel: zijn
                                        // achtergrond-load landt daardoor onder de
                                        // juiste (trem- of droge) key.
                                        let mut nv = PlayingVoice::new_crossfade(
                                            alt_buf, voice.stop_id, alt_pipe, voice.midi_note,
                                            level, start_pos, sample_rate
                                        );
                                        // Perspectief-gain overerven: de trem-laag van
                                        // een rear-perspectief blijft op rear-niveau.
                                        nv.persp_slot = voice.persp_slot;
                                        nv.verschuiving = voice.verschuiving;
                                        nv.erf_wind(&*voice, false);
                                        // Refcount meenemen: houdt een koppel de
                                        // pijp ook vast, dan mag de eerste NoteOff
                                        // hem niet al loslaten.
                                        nv.note_on_count = voice.note_on_count;
                                        // Request background load for new voice (met dedup)
                                        if let Some((path, shelf, stap)) = nv.needs_background_load() {
                                            let odf_lp = odf_loops_clone.read().get(&*path).copied();
                                            if inflight_loads.contains(&key) {
                                                nv.mark_load_requested();
                                            } else if stuur_laadverzoek(&mut pending_loads, (key, path, sample_rate, load_generation, odf_lp, shelf, std::time::Instant::now(), stap)) {
                                                inflight_loads.insert(key);
                                                nv.mark_load_requested();
                                            }
                                        }
                                        new_voices.push(nv);
                                    }
                                }
                            }
                            // Nieuwe crossfade-stemmen erbij, mét staartbudget —
                            // net als bij NoteOff en ReleaseStop. Juist hier kan
                            // het stemmenaantal in één klap VERDUBBELEN (elke
                            // klinkende pijp houdt zijn uitfadende oude stem én
                            // krijgt een nieuwe uit de andere buffer), dus dit
                            // was de laatste plek waar de kap ongeremd overschreden
                            // kon worden: een tremulant aanzetten op vol werk
                            // duwde de staarten voorbij hun budget.
                            spawned_count = push_voices_budgeted(
                                &mut voices_lock, new_voices, sample_rate, live_cap, &mut gc,
                            );
                        }
                        // Update tremulant state for future notes. De guard in een
                        // eigen blok: hij mag NIET openstaan tijdens het loggen
                        // (zie hieronder) — elke NoteOn leest deze map.
                        {
                            let trem = trem_active_clone.write();
                            for id in stop_ids {
                                if active {
                                    trem.insert(id);
                                } else {
                                    trem.remove(&id);
                                }
                            }
                            TREMULANT_ACTIVE_STOPS.store(trem.len() as u64, Ordering::Relaxed);
                        }
                        // Geen info!() in dit hete pad: de logschrijver is
                        // ongebufferd en zit achter een mutex, dus één regel kan
                        // de realtime-deadline opeten. Alleen tellen; de
                        // watchdog-thread meldt de stand (zelfde patroon als
                        // RELEASE_PRELOAD_EDGE_HITS).
                        TREMULANT_SWITCHES.fetch_add(1, Ordering::Relaxed);
                        // Werkbudget: één eenheid voor het bericht zelf (de
                        // O(stemmen)-scan hierboven onder de write-lock gebeurt
                        // ook als er niets te wisselen valt) plus één per gestarte
                        // crossfade-stem. Dit was het ENIGE stemstart-pad in de
                        // commandolus zonder boeking: een tremulant-wissel midden
                        // in een tutti startte ongelimiteerd stemmen binnen één
                        // callback. Het bericht blijft ATOMAIR — half uitgevoerd
                        // zou een deel van de pijpen in de verkeerde stand
                        // achterlaten; we boeken alleen het gedane werk, zodat de
                        // rest van de wachtrij FIFO naar de volgende callback
                        // doorschuift.
                        spawns_done += 1 + spawned_count;
                    }
                    AudioCommand::SetDivisionGain { division_index, gain } => {
                        // Index ≥ 128 = zwelkast uit de akoestische configuratie (0.8.92).
                        let division_index = bus_index_voor(division_index, enclosure_bus_base, n_enclosure_buses).map_or(255u8, |i| i as u8);
                        // Alleen de DOELstand; de render-lus loopt er per blok
                        // gesmootheerd naartoe en leidt volume + cutoff daaruit af.
                        let gains = division_gains_clone.write();
                        if (division_index as usize) < gains.len() {
                            gains[division_index as usize] = gain.clamp(0.0, 1.0);
                        }
                    }
                    AudioCommand::SetSwellConfig { division_index, min_db, filter_cutoff_closed } => {
                        let division_index = bus_index_voor(division_index, enclosure_bus_base, n_enclosure_buses).map_or(255u8, |i| i as u8);
                        let configs = swell_configs_clone.write();
                        if (division_index as usize) < configs.len() {
                            configs[division_index as usize] = (min_db, filter_cutoff_closed);
                            // Volume + cutoff bij de huidige stand herberekenen.
                            swell_dirty[division_index as usize] = true;
                            if ruimte.is_some() { swell_dirty = [true; 32]; }
                        }
                    }
                    AudioCommand::SetTremulantLFO { division_index, active, rate, amp_depth, pitch_depth } => {
                        let lfos = trem_lfos_clone.write();
                        if let Some(trem) = lfos.get_mut(division_index as usize) {
                            trem.active = active;
                            trem.set_speed(rate, sample_rate);
                            trem.amp_depth = amp_depth;
                            trem.pitch_depth = pitch_depth;
                        }
                    }
                    AudioCommand::SetWindModel { division_index, instelling } => {
                        // `division_index` is de GROEP-index. De balg krijgt de
                        // trage parameters; de laden van alle divisies in de
                        // groep de snelle (kanaal) en de aan/uit-stand.
                        let g = (division_index as usize).min(31);
                        wind_instel[g] = instelling;
                        {
                            let wm = wind_models_clone.write();
                            if let Some(model) = wm.get_mut(g) {
                                model.enabled = instelling.enabled;
                                // Windwerk van de set (D4): de knop schaalt de waarde van de set (factor 1 = gewoon).
                                model.configure(instelling.reservoir_size * wind_set_balg[g], instelling.damping,
                                                instelling.max_sag * wind_set_daling[g], sample_rate);
                            }
                        }
                        {
                            let wg = wind_groups_clone.read();
                            for d in 0..32 {
                                if wg.get(d).copied().unwrap_or(d as u8) as usize == g {
                                    laden[d].enabled = instelling.enabled;
                                    laden[d].configure(instelling.kanaal, sample_rate);
                                }
                            }
                        }
                        // Verschil per pijp en tongwerk-apart zitten in de
                        // stemconstanten: klinkende speelstemmen krijgen ze
                        // meteen (staarten houden wat ze hadden). Commando-
                        // fase, dus de stemmenlock is hier op zijn plaats.
                        {
                            let wg = wind_groups_clone.read();
                            let vl = voices_clone.write();
                            for v in vl.iter_mut() {
                                if v.one_shot { continue; }
                                let d = v.c_div.min(31);
                                if wg.get(d).copied().unwrap_or(d as u8) as usize != g { continue; }
                                if let Some(p) = wind_profielen.get(&v.stop_id) {
                                    let pw = pijp_constanten(p, v.midi_note, v.stop_id, base_pipe(v.pipe_num),
                                                             sample_rate, instelling.verschil, instelling.tongwerk_apart);
                                    v.c_kp = pw.kp;
                                    v.c_kg = pw.kg;
                                }
                            }
                        }
                    }
                    AudioCommand::SetDivisionWindGroup { division_index, group } => {
                        let d = division_index as usize;
                        {
                            let wg = wind_groups_clone.write();
                            if d < wg.len() {
                                wg[d] = group.min(31);
                            }
                        }
                        // De lade van deze divisie volgt voortaan haar nieuwe groep.
                        if d < 32 {
                            let wi = wind_instel[(group as usize).min(31)];
                            laden[d].enabled = wi.enabled;
                            laden[d].configure(wi.kanaal, sample_rate);
                        }
                    }
                    AudioCommand::RegisterStopWindProfiles(map, pleno) => {
                        // Eén Arc-swap; de oude tabel is klein en mag hier vallen.
                        wind_profielen = map;
                        wind_pleno = pleno;
                        if let Some(old) = project_wind.take() { gc.send_box(old); }
                        clear_project_wind_diagnostics();
                        // Windwerk van de set van het vorige orgel weg (D4); het nieuwe stuurt het zijne hierna.
                        if !wind_set_verbruik.is_empty() {
                            let oud = std::mem::replace(&mut wind_set_verbruik, lege_set_verbruik.clone());
                            gc.send_arc(oud);
                        }
                        wind_set_balg = [1.0; 32];
                        wind_set_daling = [1.0; 32];
                        // Tremulant-golfvormen van het vorige orgel weg (C5); het nieuwe stuurt de zijne hierna.
                        if !trem_set_diepte.is_empty() {
                            let oud = std::mem::replace(&mut trem_set_diepte, lege_trem_diepte.clone());
                            gc.send_arc(oud);
                        }
                        {
                            let lfos = trem_lfos_clone.write();
                            for trem in lfos.iter_mut() {
                                if let Some(oud) = trem.zet_golf(None, sample_rate) {
                                    gc.send_arc(oud.tabel);
                                }
                            }
                        }
                        // Nieuw orgel: alle windstaat van het vórige orgel weg,
                        // net als de tremulanten in RegisterStopDivisionMap.
                        // De UI stuurt daarna de opgeslagen groepen opnieuw;
                        // een orgel zonder opgeslagen windinstelling begint
                        // met het model uit (balg en laden lopen netjes vol).
                        wind_instel = [WindInstelling::default(); 32];
                        for l in laden.iter_mut() { l.enabled = false; }
                        for m in wind_models_clone.write().iter_mut() { m.enabled = false; }
                        stoot_acc = [0.0; 32];
                        lade_hold = [1.0; 32];
                        lade_hold_t = [0; 32];
                        wind_tilt = [0.0; 32];
                        {
                            // Op hun plek terugzetten (D1): geen nieuwe Vec in de callback.
                            let wg = wind_groups_clone.write();
                            wg.resize(32, 0);
                            for (i, g) in wg.iter_mut().enumerate() { *g = i as u8; }
                        }
                    }
                    AudioCommand::RegisterTremGolf { golven, diepte } => {
                        let oud = std::mem::replace(&mut trem_set_diepte, diepte);
                        gc.send_arc(oud);
                        {
                            let lfos = trem_lfos_clone.write();
                            for (d, trem) in lfos.iter_mut().enumerate() {
                                let nieuw = golven.get(d).cloned().flatten();
                                if let Some(oud) = trem.zet_golf(nieuw, sample_rate) {
                                    gc.send_arc(oud.tabel);
                                }
                            }
                        }
                        gc.send_arc(golven);
                    }
                    AudioCommand::RegisterWindwerkSet { verbruik, balg, daling } => {
                        let oud = std::mem::replace(&mut wind_set_verbruik, verbruik);
                        gc.send_arc(oud);
                        wind_set_balg = balg;
                        wind_set_daling = daling;
                        // Balgen die al ingesteld zijn opnieuw, met de factoren van de set.
                        let wm = wind_models_clone.write();
                        for (g, model) in wm.iter_mut().enumerate().take(32) {
                            let wi = wind_instel[g];
                            model.configure(wi.reservoir_size * wind_set_balg[g], wi.damping, wi.max_sag * wind_set_daling[g], sample_rate);
                        }
                    }
                    AudioCommand::RegisterProjectWind(prepared) => {
                        if let Some(old) = std::mem::replace(&mut project_wind, prepared) { gc.send_box(old); }
                        clear_project_wind_diagnostics();
                        if let Some(model) = &project_wind {
                            publish_project_wind_diagnostics(model);
                        }
                    }
                    AudioCommand::SetProjectWindEnabled(enabled) => {
                        if let Some(model) = &mut project_wind { model.set_enabled(enabled); }
                    }
                    AudioCommand::SetProjectWindControl { index, value } => {
                        if let Some(model) = &mut project_wind { model.set_control(index, value); }
                    }
                    AudioCommand::SetProjectWindStop { stop_id, drawn } => {
                        if let Some(model) = &mut project_wind { model.set_stop_drawn(stop_id, drawn); }
                    }
                    AudioCommand::RegisterStopDivisionMap(map) => {
                        *stop_to_division_clone.write() = map;
                        if let Some(oud) = ruimte.take() { gc.send_box(oud); }
                        // Kasten van het vorige orgel weg; het nieuwe orgel
                        // registreert de zijne hierna opnieuw.
                        let oud = std::mem::replace(&mut pipe_enclosures, lege_kasten.clone());
                        gc.send_arc(oud);
                        bus_ouder = std::array::from_fn(|i| i);
                        n_enclosure_buses = 0;
                        enclosure_bus_base = 0;
                        // Reset all division gains to 1.0 (fully open) — inclusief
                        // de gesmoothede stand en de zwelfilters (die bleven anders
                        // op de cutoff van het vórige orgel staan: doffe divisie).
                        // Op hun plek terugzetten in plaats van nieuwe Vec's (D1).
                        {
                            let g = division_gains_clone.write();
                            g.clear();
                            g.resize(32, 1.0);
                        }
                        swell_g = [1.0; 32];
                        swell_vol = [1.0; 32];
                        swell_bypass = [true; 32];
                        swell_dirty = [false; 32];
                        for (fl, fr) in swell_filters_clone.write().iter_mut() {
                            fl.set_cutoff(20000.0, sample_rate); fl.reset();
                            fr.set_cutoff(20000.0, sample_rate); fr.reset();
                        }
                        // Reset alle tremulant-LFO active-vlaggen: anders blijft een
                        // tremulant die op het vórige orgel aanstond doormoduleren op
                        // dezelfde divisie-index van het nieuwe orgel (stale state).
                        {
                            let lfos = trem_lfos_clone.write();
                            for trem in lfos.iter_mut() { trem.active = false; }
                        }
                        trem_active_clone.write().clear();
                        // Reset per-divisie output-routing + C/Cis-spreiding naar default,
                        // zodat divisie-index i van het nieuwe orgel niet de routing/C-Cis
                        // van het vorige orgel erft. De frontend past hierna de opgeslagen
                        // routing van dít orgel opnieuw toe.
                        {
                            let oc = output_channels_clone.write();
                            for k in oc.iter_mut() { k.clear(); }
                            oc.resize_with(32, Vec::new);
                            let cc = ccis_enabled_clone.write();
                            cc.clear();
                            cc.resize(32, false);
                        }
                    }
                    AudioCommand::LaadRuimte(nieuw) => {
                        if let Some(oud) = ruimte.replace(nieuw) { gc.send_box(oud); }
                        swell_dirty = [true; 32];
                    }
                    AudioCommand::RegisterPipeEnclosures { kaart, ouder } => {
                        let n_div = stop_to_division_clone.read().values().map(|&d| d as usize + 1).max().unwrap_or(0);
                        n_enclosure_buses = ouder.len().min(32usize.saturating_sub(n_div));
                        enclosure_bus_base = n_div;
                        bus_ouder = std::array::from_fn(|i| i);
                        for (slot, &d) in ouder.iter().enumerate().take(n_enclosure_buses) {
                            bus_ouder[n_div + slot] = (d as usize).min(31);
                        }
                        let oud = std::mem::replace(&mut pipe_enclosures, if n_enclosure_buses > 0 { kaart } else { lege_kasten.clone() });
                        gc.send_arc(oud);
                    }
                    AudioCommand::SetTemperament { note_offsets, fine_tune, retune } => {
                        let mut ratios = [0.0f64; 12];
                        for i in 0..12 {
                            let total_cents = note_offsets[i] as f64 + fine_tune as f64;
                            ratios[i] = 2.0_f64.powf(total_cents / 1200.0);
                        }
                        *temperament_clone.write() = (ratios, retune);
                        // retune=false is NIET "bijstemmen uit": de render-lus
                        // combineert hem met automatisch bijstemmen (OR).
                    }
                    AudioCommand::LoadImpulseResponse(rev) => {
                        // Kant-en-klaar aangeleverd; hier alleen inpluggen.
                        let mut rev = *rev;
                        rev.set_mix(*reverb_mix_clone.read());
                        *reverb_clone.write() = Some(rev);
                    }
                    AudioCommand::SetAlgorithmicReverb { preset, rt60, pre_delay_ms, damping, room_size, mix } => {
                        // Mix centraal bijhouden: de render-lus vermenigvuldigt het
                        // wet-signaal met reverb_mix, voor FDN én convolutie gelijk.
                        *reverb_mix_clone.write() = mix.clamp(0.0, 1.0);
                        let fdn = fdn_reverb_clone.write();
                        if let Some(p) = preset {
                            fdn.apply_preset(p, mix);
                        } else {
                            fdn.configure(rt60, pre_delay_ms, damping, room_size, mix);
                        }
                    }
                    AudioCommand::SetReverbType { algorithmic } => {
                        *use_algo_reverb_clone.write() = algorithmic;
                    }
                    AudioCommand::SetPipeVoicing { stop_id, pipe_num, volume_db, pitch_cents } => {
                        let v = voicing_clone.write();
                        if volume_db.abs() < 0.01 && pitch_cents.abs() < 0.01 {
                            v.remove(&(stop_id, pipe_num));
                        } else {
                            v.insert((stop_id, pipe_num), (volume_db, pitch_cents));
                        }
                    }
                    AudioCommand::SetDivisionPan { division_index, pan } => {
                        let pans = division_pans_clone.write();
                        if (division_index as usize) < pans.len() {
                            pans[division_index as usize] = pan.clamp(-1.0, 1.0);
                        }
                    }
                    AudioCommand::SetDivisionOutputChannels { division_index, channels } => {
                        let chans = output_channels_clone.write();
                        if (division_index as usize) < chans.len() {
                            chans[division_index as usize] = channels;
                        }
                    }
                    AudioCommand::SetCcisSpread { strength, falloff, swap } => {
                        *ccis_params_clone.write() = (strength.clamp(0.0, 1.0), falloff.clamp(0.0, 1.0), swap);
                    }
                    AudioCommand::SetDivisionCcis { division_index, enabled } => {
                        let en = ccis_enabled_clone.write();
                        if (division_index as usize) < en.len() {
                            en[division_index as usize] = enabled;
                        }
                    }
                    AudioCommand::SetEqBands { enabled, preamp_db, bands } => {
                        *eq_enabled_clone.write() = enabled;
                        // Per fysiek uitgangskanaal de keten bijwerken (0.7.76):
                        // zelfde structuur → alleen coëfficiënten, filterstaat
                        // blijft (geen tik bij schuiven); anders opnieuw bouwen.
                        let chains = eq_channels_clone.write();
                        if chains.len() == channels {
                            for (ci, chain) in chains.iter_mut().enumerate() {
                                chain.update(&bands, ci as u8, sample_rate, preamp_db);
                            }
                        } else {
                            *chains = (0..channels)
                                .map(|ci| ChannelEq::build(&bands, ci as u8, sample_rate, preamp_db))
                                .collect();
                        }
                    }
                    AudioCommand::SetOutputEq { enabled, preamp_db, bands } => {
                        *uit_eq_aan_clone.write() = enabled;
                        let chains = uit_eq_ketens_clone.write();
                        if chains.len() == channels {
                            for (ci, chain) in chains.iter_mut().enumerate() {
                                chain.update(&bands, ci as u8, sample_rate, preamp_db);
                            }
                        } else {
                            *chains = (0..channels)
                                .map(|ci| ChannelEq::build(&bands, ci as u8, sample_rate, preamp_db))
                                .collect();
                        }
                    }
                    AudioCommand::SetBasManagement(instelling) => {
                        bas.stel_in(&instelling, channels);
                    }
                    AudioCommand::Shutdown => {
                        running_clone.store(false, Ordering::Relaxed);
                    }
                }
            }
            seg_t[2] = std::time::Instant::now();
            crate::rt_toezicht::plek(3);

            if !running_clone.load(Ordering::Relaxed) {
                data.fill(0.0);
                return;
            }

            // Recorder-tap: bouw alleen een interleaved stereo-buffer als er een
            // actieve opname loopt. Het checken is goedkoop (Arc::clone + atomic bool).
            // D1 fase 4: eenmalig gezet (`OnceLock`), lezen is zonder lock; `is_recording` is een atomaire vlag.
            let rec_active = RECORDER.get().filter(|rc| rc.is_recording());
            // Vaste buffer van de closure (D1): alleen leegmaken, niet nieuw maken.
            let rec_buf = &mut rec_buf_vast;
            rec_buf.clear();

            // Generate audio.
            // Deze config-locks worden UITSLUITEND geschreven in de command-fase
            // hierboven (zelfde thread, vóór dit punt). Tijdens het renderen is er
            // dus geen enkele schrijver — we houden read-guards vast i.p.v. elke
            // callback zes Vecs te klonen (incl. de geneste Vec<Vec<u16>> van de
            // routing). Dat scheelt zes heap-allocaties per callback; op ASIO4ALL
            // (zeer hoge callback-frequentie) is dat merkbaar minder allocatie-
            // jitter op de audio-thread — precies wat gekraak veroorzaakt.
            lw[1] = seg_t[2].elapsed().as_nanos() as u64;
            let gain_doel = *master_gain_clone.read() * *master_expression_clone.read();
            if master_gain_nu < 0.0 { master_gain_nu = gain_doel; }
            let div_gains = division_gains_clone.read();
            let div_pans = division_pans_clone.read();
            let out_chans_lock = output_channels_clone.read();
            let ccis_en_lock = ccis_enabled_clone.read();
            let (ccis_strength, ccis_falloff, ccis_swap) = *ccis_params_clone.read();
            let wind_group_assignment = wind_groups_clone.read();
            let swell_cfgs = swell_configs_clone.read();
            let stop_div_map = stop_to_division_clone.read();
            // Galm-gewichten per kanaal: de galm moet over DEZELFDE kanalen
            // lopen als het droge signaal (testorgel-feedback: op het
            // hoofdtelefoonprofiel [0,1] klonk de galm door op de speaker-
            // kanalen [2..7]). Eén keer per callback afgeleid uit de effectieve
            // routing van de ÉCHTE divisies (aantal uit de stop→divisie-map);
            // vaste arrays, dus geen allocatie op de audio-thread.
            let n_real_divs = stop_div_map.values().map(|&d| d as usize + 1).max().unwrap_or(0);
            let (wet_w_l, wet_w_r, wet_ch) = wet_channel_weights(&out_chans_lock, n_real_divs, channels);
            let (temp_ratios, retune_from_temp) = *temperament_clone.read();
            // Auto-retune (0.8.85): standaard aan. Alleen uit als expliciet
            // gezet door de gebruiker. OR-combinatie met de temperament-vlag:
            // Origineel-stemming + auto-retune uit = helemaal geen retune.
            // 0.9.23: een set zonder originele orgeltoonhoogte (Hauptwerk
            // EnablePlayingAtOriginalOrganPitch = N) heeft geen opnametoon om op
            // terug te vallen en speelt altijd op de getempereerde doeltoon.
            let retune_on = retune_from_temp || *auto_retune_on_clone.read() || *force_tempered_on_clone.read();
            let mut peak_l = 0.0f32;
            let mut peak_r = 0.0f32;

            {
                let mut voices_lock = voices_clone.write();
                let swell_flt = swell_filters_clone.write();
                let pipe_voicing_map = voicing_clone.read();
                let odf_voicing_map = odf_voicing_clone.read();
                let odf_retune_map = odf_retune_clone.read();
                let project_tuning_map = project_tuning_clone.read();
                let wm = wind_models_clone.write();
                let trem_lfo = trem_lfos_clone.write();
                let stops_with_trem = stops_with_trem_clone.read();

                // De telling van het windverbruik zit sinds 0.7.51 in de
                // pre-pass hieronder (één iteratie over de stemmen i.p.v. twee,
                // en dus één HashMap-lookup per stem per callback minder).
                let mut q_div = [0.0f32; 32];
                let mut n_div = [0u32; 32];
                let mut q_project = [0.0f64; MAX_PROJECT_WIND_NODES];

                // C/Cis-spreiding is globaal actief zodra de sterkte > 0; per-divisie
                // aan/uit wordt per voice gecheckt.
                let ccis_on = ccis_strength > 1e-4;

                // Galm + EQ: locks één keer per callback nemen (niet per sample).
                let (use_algo, reverb_mix_now) = (*use_algo_reverb_clone.read(),
                    *reverb_mix_clone.read() * *reverb_pos_factor_clone.read());
                let fdn_lock = fdn_reverb_clone.write();
                let conv_lock = reverb_clone.write();
                let eq_on = *eq_enabled_clone.read();
                // Testsignaal dóór de EQ (soort 2): één keer per callback lezen.
                let testsig_door_eq = test_signal().filter(|t| t.1 == 2);
                let testsig_freq = test_signal_freq();
                let eq_chains = eq_channels_clone.write();
                let uit_eq_on = *uit_eq_aan_clone.read();
                let uit_eq_ketens = uit_eq_ketens_clone.write();
                let t_na_locks = std::time::Instant::now();

                // Galm-bypass-overgang: zodra de mix naar 0 gaat wordt het
                // galmblok in de frame-lus overgeslagen (rekenwerk besparen),
                // maar de interne vertragingslijnen bevriezen dan met de oude
                // staart erin. Eén keer wissen bij de overgang, zodat her-
                // inschakelen met een schone (stille) galm begint.
                let reverb_audible = reverb_mix_now > 1e-6;
                if !reverb_audible && reverb_was_audible {
                    if let Some(r) = ruimte.as_deref_mut() { r.reset(); }
                    fdn_lock.clear();
                    if let Some(ref mut rev) = *conv_lock {
                        rev.reset();
                    }
                }
                reverb_was_audible = reverb_audible;
                let t_g1 = std::time::Instant::now();
                lw[2] = t_g1.saturating_duration_since(t_na_locks).as_nanos() as u64;

                // ── Voorrekenen per voice (één keer per callback, niet per sample) ──
                // De divisie-index, de gestapelde voicing (gebruiker + ODF-intonatie)
                // en of de LFO-tremulant meedoet zijn constant over deze callback.
                // Vroeger deed de per-sample-lus hiervoor 4 HashMap-lookups + tot 2
                // powf PER VOICE PER SAMPLE — bij ~200 voices op 44,1 kHz zijn dat
                // tientallen miljoenen bewerkingen per seconde op één kern, wat het
                // buffer-budget oversteeg en gekraak gaf. Nu gebeurt het één keer per
                // voice per callback (~6 ms), dus honderden malen minder vaak.
                // Voicing/temperament-wijzigingen worden zo de volgende callback
                // (onhoorbaar snel) opgepakt — live bijregelen blijft dus werken.
                //
                // Laadverzoeken doorzetten (0.8.92): `gewenst` is de stand van
                // de vorige callback. Vervallen verzoeken (stem weg) eruit,
                // verse verzoeken (nog zonder stand) één ronde laten staan,
                // sorteren op resterende startbuffer en zoveel doorsturen als
                // het werkerskanaal aankan — geen alloc, geen wachten.
                if !pending_loads.is_empty() {
                    pending_loads.retain_mut(|(dl, req)| match gewenst.get(&req.0) {
                        Some(&rest) => { *dl = rest; true }
                        None if *dl == LOAD_DEADLINE_VERS => { *dl = LOAD_DEADLINE_VERS / 2.0; true }
                        None => { inflight_loads.remove(&req.0); false }
                    });
                    let t_ld1 = std::time::Instant::now();
                    lw[7] = t_ld1.saturating_duration_since(t_g1).as_nanos() as u64;
                    lw[10] = pending_loads.len() as u64;
                    // Alleen de k meest urgente verzoeken naar voren halen, met
                    // k = de vrije plaatsen in het kanaal naar de laders
                    // (0.9.31). Tot 0.9.30 werd de HELE wachtrij elke callback
                    // stabiel gesorteerd: tijdens zwaar spel staan er 600-1100
                    // verzoeken klaar, terwijl het kanaal (~28 plaatsen) vrijwel
                    // altijd vol zit — dat kostte 4-11 ms per callback en de
                    // stabiele sort alloceerde ook nog een hulpbuffer op de
                    // audio-thread. Gemeten de hoofdoorzaak van de piek-
                    // callbacks boven 100%. Nu: kanaal vol → niets doen; anders
                    // select_nth_unstable (O(n), in-place, geen allocatie) plus
                    // een sort van alleen die k stuks.
                    let vrij = load_tx_clone.capacity().unwrap_or(usize::MAX)
                        .saturating_sub(load_tx_clone.len());
                    let k = vrij.min(pending_loads.len());
                    if k > 0 {
                        let urgentie = |a: &(f64, LoadRequest), b: &(f64, LoadRequest)| {
                            a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
                        };
                        let rij = pending_loads.make_contiguous();
                        if k < rij.len() {
                            rij.select_nth_unstable_by(k - 1, urgentie);
                        }
                        rij[..k].sort_unstable_by(urgentie);
                    }
                    let t_ld2 = std::time::Instant::now();
                    lw[8] = t_ld2.saturating_duration_since(t_ld1).as_nanos() as u64;
                    for _ in 0..k {
                        let Some((dl, req)) = pending_loads.pop_front() else { break };
                        if let Err(e) = load_tx_clone.try_send(req) {
                            pending_loads.push_front((dl, e.into_inner()));
                            break;
                        }
                    }
                    lw[9] = t_ld2.elapsed().as_nanos() as u64;
                }
                let t_g2 = std::time::Instant::now();
                lw[3] = t_g2.saturating_duration_since(t_g1).as_nanos() as u64;
                gewenst.clear();
                let mut herhaal_budget = 8usize;
                for voice in voices_lock.iter_mut() {
                    if let Some(rest) = voice.preload_rest_frames() {
                        let e = gewenst.entry((voice.stop_id, voice.pipe_num)).or_insert(f64::INFINITY);
                        if rest < *e { *e = rest; }
                    }
                    voice.c_div = stop_div_map.get(&voice.stop_id).copied().unwrap_or(0) as usize;
                    let source_wind = project_wind.as_ref().and_then(|model| model.pipe(voice.stop_id, voice.pipe_num & !RELEASE_KEY_MASK));
                    voice.c_project_wind_node = source_wind.map(|pipe| pipe.node);
                    // Mengbus (0.8.92): kastbus wanneer de pijp (ook haar
                    // release- en tremulantlaag: release-bits gestript) in
                    // een zwelkast uit de akoestische configuratie zit.
                    voice.c_bus = if n_enclosure_buses == 0 { voice.c_div } else {
                        match pipe_enclosures.get(&(voice.stop_id, voice.pipe_num & !RELEASE_KEY_MASK)) {
                            Some(&slot) if (slot as usize) < n_enclosure_buses => (enclosure_bus_base + slot as usize).min(31),
                            _ => voice.c_div,
                        }
                    };
                    // Ook bij galm op 0%: van bus wisselen tijdens het klinken zou de zwelkastfilters laten verspringen.
                    if let Some(bus) = ruimte.as_deref().and_then(|r| r.bus(voice.stop_id, voice.pipe_num & !RELEASE_KEY_MASK)) {
                        voice.c_bus = bus;
                    }
                    // Laadverzoek dat eerder niet in de wachtrij paste (vol bij
                    // een tutti) alsnog insturen — hooguit 8 per callback (0.8.92).
                    // Tot 0.8.91 bleef zo'n stem voorgoed op zijn startbuffer
                    // hangen zolang er geen nieuwe NoteOn op die pijp kwam.
                    if herhaal_budget > 0 {
                        if let Some((path, shelf, stap)) = voice.needs_background_load() {
                            let key = (voice.stop_id, voice.pipe_num);
                            if inflight_loads.contains(&key) {
                                voice.mark_load_requested();
                            } else {
                                let odf_lp = odf_loops_clone.read().get(&*path).copied();
                                if stuur_laadverzoek(&mut pending_loads, (key, path, sample_rate, load_generation, odf_lp, shelf, std::time::Instant::now(), stap)) {
                                    inflight_loads.insert(key);
                                    voice.mark_load_requested();
                                    herhaal_budget -= 1;
                                    LOAD_RETRIES.fetch_add(1, Ordering::Relaxed);
                                } else {
                                    // Wachtrij vol: deze callback niet verder
                                    // proberen (anders één try_send per stem per
                                    // callback — bij 900 stemmen ~90 000/s).
                                    herhaal_budget = 0;
                                }
                            }
                        }
                    }
                    // Gewogen windverbruik (0.7.51): alleen klinkende speelstemmen
                    // trekken wind. Release-staarten zijn one_shot met
                    // releasing=false tot het einde van de opname: die telden
                    // tot 0.7.50 mee, zodat de balg op een natte set seconden
                    // ingezakt bleef ná het loslaten en nooit terugveerde.
                    if !voice.releasing && !voice.one_shot && voice.c_div < 32 {
                        if let Some(pipe) = source_wind {
                            // Imported kg/s is authoritative; it must not
                            // depend on the legacy family/foot-size estimate.
                            if persp_gain[(voice.persp_slot as usize) & (MAX_LAYERS - 1)] > 0.01 {
                                q_project[pipe.node] += f64::from(pipe.kg_s);
                            }
                        } else {
                            q_div[voice.c_div] += voice.c_wind_flow;
                            n_div[voice.c_div] += 1;
                        }
                    }

                    // Gebruikers-voicing (VoicingPanel) keyt op de KALE pijp en
                    // geldt dus voor álle lagen van die toets; ODF-intonatie en
                    // hertemper-tabel staan per laag (laagsleutel zonder
                    // release-bits).
                    let ukey = (voice.stop_id, base_pipe(voice.pipe_num));
                    let (user_vol, user_pitch) = pipe_voicing_map.get(&ukey).copied().unwrap_or((0.0, 0.0));
                    let project_pitch = project_tuning_map.get(&voice.stop_id);
                    let (odf_vol, odf_pitch) = odf_voicing_for_voice(
                        voice.stop_id, voice.pipe_num, project_pitch.is_some(), &odf_voicing_map,
                    );
                    // Hertemper-modus: de gemeten-toonhoogte-correctie van deze
                    // pijp VERVANGT de ODF-PitchTuning; zonder meting blijft
                    // PitchTuning staan. Eén HashMap-lookup per voice per
                    // callback (zelfde orde als de bestaande lookups); okey
                    // maskeert de release-vlag, dus release- en tremulantlaag-
                    // voices volgen dezelfde correctie.
                    // Tremulant-laag (0.8.87): eerst de eigen correctie onder
                    // de TREM-sleutel (eigen opname, eigen stemming); pas als
                    // die ontbreekt de correctie van de droge pijp. Voor een
                    // droge voice is tkey == okey, dus geen extra lookup.
                    let use_retune = project_pitch.map_or(retune_on, |p| p.force_tempered);
                    let retuned_pitch = if use_retune {
                        retune_pitch_for_voice(voice.stop_id, voice.pipe_num, &odf_retune_map)
                    } else { None };
                    let voicing_vol = user_vol + odf_vol;
                    voice.c_voicing_gain = if voicing_vol.abs() > 1e-6 {
                        10.0_f32.powf(voicing_vol / 20.0)
                    } else {
                        1.0
                    };
                    // Perspectief-volume (live, per slot): één array-read + mul.
                    voice.c_voicing_gain *= persp_gain[(voice.persp_slot as usize) & (MAX_LAYERS - 1)];

                    let note_class = (voice.midi_note % 12) as usize;
                    let temp = temp_ratios[note_class];
                    // Doorlopend klavier (0.8.4): de dichtstbijzijnde pijp
                    // verschoven naar de gespeelde toon.
                    let schuif = if voice.verschuiving != 0 {
                        2.0_f64.powf(voice.verschuiving as f64 / 12.0)
                    } else {
                        1.0
                    };
                    voice.c_pitch_mul = voice_pitch_ratio(
                        project_pitch, retune_on, odf_pitch, retuned_pitch,
                        user_pitch, temp, schuif,
                    );

                    voice.c_use_lfo_trem = !stops_with_trem.contains(&voice.stop_id);
                }

                // Verbruik per windgroep, de referentie "vol werk" van die groep
                // (het pleno van haar divisies × balggrootte), en de stoten die
                // de commando's van deze callback opleverden.
                let t_g3 = std::time::Instant::now();
                lw[4] = t_g3.saturating_duration_since(t_g2).as_nanos() as u64;
                let mut q_grp = [0.0f32; 32];
                if let Some(model) = &mut project_wind {
                    model.set_demands(&q_project);
                    publish_project_wind_diagnostics(model);
                }
                let mut q_ref = [0.0f32; 32];
                let mut n_grp = [0u32; 32];
                for d in 0..32 {
                    let grp = wind_group_assignment.get(d).copied().unwrap_or(d as u8) as usize;
                    if grp < 32 {
                        q_grp[grp] += q_div[d];
                        q_ref[grp] += wind_pleno[d];
                        n_grp[grp] += n_div[d];
                    }
                }
                let mut wind_onder = [0.90f32; 32];
                for (i, model) in wm.iter_mut().enumerate() {
                    // Bij balggrootte 50 % is het pleno van de groep precies
                    // "vol werk" (q = 1: halve inzakking); een grotere balg
                    // kan meer hebben. Zo zakken een kistorgel en een domorgel
                    // bij hún pleno even ver.
                    let r = (q_ref[i] * wind_instel[i].reservoir_size / 0.5).max(0.5);
                    model.set_verbruik(q_grp[i], r);
                    WIND_STEMMEN[i].store(n_grp[i], Ordering::Relaxed);
                    WIND_Q_PM[i].store((q_grp[i] * 100.0).clamp(0.0, 4.0e9) as u32, Ordering::Relaxed);
                    // Ondergrens van wat de stemmen zien: de balg mag tot
                    // 1 − 1,6·daling, de lade daar 8 % onder; bij de standaard
                    // (5 %) is dat 0,90, bij 20 % 0,66 — de schuif boven 10 %
                    // was in 0.7.51 dood door een vaste klem op 0,90.
                    wind_onder[i] = (1.0 - (1.6 * wind_instel[i].max_sag).max(0.08) - 0.02).max(0.60);
                }
                // Stoten op de laden: de eigen lade vol, de andere laden van
                // dezelfde groep gedempt (de drukgolf loopt door het gedeelde
                // kanaal naar alle laden). Per callback geklemd, zodat een
                // registratiewissel van twintig registers niet als één
                // reuzenstoot binnenkomt.
                for d in 0..32 {
                    let dq = stoot_acc[d].clamp(-12.0, 12.0);
                    stoot_acc[d] = 0.0;
                    if dq == 0.0 { continue; }
                    let grp = wind_group_assignment.get(d).copied().unwrap_or(d as u8) as usize;
                    let sterkte = wind_instel[grp.min(31)].stoot;
                    if sterkte <= 0.0 { continue; }
                    for e in 0..n_real_divs.min(32) {
                        let grp_e = wind_group_assignment.get(e).copied().unwrap_or(e as u8) as usize;
                        if grp_e != grp { continue; }
                        let w = if e == d { 1.0 } else { 0.65 };
                        laden[e].stoot(dq * w, sterkte);
                    }
                }

                // Per-divisie basis-pan → constant-power L/R (cos/sin), één keer per
                // callback. div_pans wordt elke callback opnieuw gelezen, dus een
                // divisie live verpannen blijft direct hoorbaar. Alleen wanneer de
                // C/Cis-spreiding voor een divisie aanstaat wijkt de pan per noot af
                // en rekenen we cos/sin daar in de lus opnieuw uit.
                let t_g4 = std::time::Instant::now();
                lw[5] = t_g4.saturating_duration_since(t_g3).as_nanos() as u64;
                let mut div_pan_cos = [0.0f32; 32];
                let mut div_pan_sin = [0.0f32; 32];
                for d in 0..32 {
                    let bp = div_pans.get(d).copied().unwrap_or(0.0);
                    let angle = (bp + 1.0) * 0.25 * std::f32::consts::PI;
                    div_pan_cos[d] = angle.cos();
                    div_pan_sin[d] = angle.sin();
                }

                // ── Mengloop, stem-major in blokken (0.7.36) ─────────────────────
                // Voorheen frame-major: per frame langs álle stemmen. Bij honderden
                // stemmen raakt elke frame honderden verschillende samplebuffers →
                // cache-/TLB-thrash: de rendertijd groeide véél sneller dan lineair
                // (45 stemmen 7%, 900 stemmen 500% van de buffertijd). Nu per blok
                // van MIX_BLOCK frames: (1) wind/trem per frame vooruit rekenen,
                // (2) elke stem zijn hele blok sequentieel laten lezen, (3) daarna
                // per frame de bestaande keten (zwel → routing → galm → EQ →
                // limiter). Optelvolgorde per (frame, divisie) is ongewijzigd, dus
                // het resultaat is identiek — alleen het geheugenpatroon verschilt.
                let n_frames = data.len() / channels.max(1);
                // Hoeveel stukken voor deze callback? Onder de drempel blijft
                // alles op één stuk: de reductie kost dan meer dan het
                // verdelen oplevert. Eén keer per callback bepaald, zodat het
                // aantal binnen de callback niet kan wisselen.
                let stukken = {
                    let n = voices_lock.len();
                    if n < MENG_DREMPEL_STEMMEN { 1 } else { meng_stukken().min(n) }
                };
                // De pool één keer per callback ophalen (één atomaire
                // Arc-verhoging), niet per blok.
                let pool = if stukken > 1 { mengpool() } else { None };
                // Dynamische interpolatie (0.9.30): deed de VORIGE callback meer
                // dan 80% van de buffertijd aan renderwerk, dan dreigt een
                // underrun en schakelen we deze callback over op lichte
                // (lineaire) interpolatie — ~2× lichter per stem. Normaal (ruim
                // onder de grens) blijft alles 4-punts cubisch. Zo verdwijnen de
                // piek-callbacks bij een bijna-vol surround-orgel zonder dat het
                // normale spel aan kwaliteit inlevert.
                // Hysterese: aanzetten boven 80% van de buffertijd, pas weer
                // uit onder 60%. Zo blijft een zwaar stuk doorlopend op lichte
                // interpolatie i.p.v. elke callback om te schakelen.
                let grens = if licht_vorig { 60 } else { 80 };
                let licht_interp = periode_ns > 0
                    && prev_mix_ns.saturating_mul(100) > periode_ns.saturating_mul(grens);
                licht_vorig = licht_interp;
                if !voices_lock.is_empty() {
                    INTERP_CALLBACKS_MET_STEMMEN.fetch_add(1, Ordering::Relaxed);
                }
                if licht_interp {
                    LICHT_INTERP_CALLBACKS.fetch_add(1, Ordering::Relaxed);
                    LICHT_LAATSTE_MS.store(licht_ms_nu(), Ordering::Relaxed);
                }
                // Tijdmeting per pas (fase 1). Opgeteld over alle blokken van
                // deze callback; aan het eind omgerekend naar promille van de
                // buffertijd.
                seg_t[3] = std::time::Instant::now();
            crate::rt_toezicht::plek(4);
                lw[0] = seg_t[3].saturating_duration_since(t_na_locks).as_nanos() as u64;
                lw[6] = seg_t[3].saturating_duration_since(t_g4).as_nanos() as u64;
                let mut ns_pass = [0u128; 4];
                let mut fi = 0usize;
                while fi < n_frames {
                    let bn = (n_frames - fi).min(MIX_BLOCK);
                    let t_pas = std::time::Instant::now();
                    // Begin van dit blok in de opnamebuffer: de bijgeluiden
                    // worden er na de pijpen bij opgeteld (0.8.95).
                    let rec_begin = rec_buf.len();

                    // ── Zwelkast per blok: doelstand → gesmoothede stand → volume + filter ──
                    // Eén exp per blok + per gewijzigde divisie één powf en één
                    // set_cutoff (exp); niets hiervan meer in de per-frame-lus.
                    {
                        let alpha = swell_dsp::block_alpha(bn, sample_rate, swell_dsp::TAU_S);
                        for idx in 0..32 {
                            let bron = ruimte.as_deref().map_or(idx, |r| r.ouder(idx));
                            let target = div_gains.get(bron).copied().unwrap_or(1.0);
                            let g_prev = swell_g[idx];
                            let moved = g_prev != target;
                            if moved {
                                swell_g[idx] = swell_dsp::smooth_step(g_prev, target, alpha);
                            }
                            if moved || swell_dirty[idx] {
                                swell_dirty[idx] = false;
                                let g = swell_g[idx];
                                // 0.9.49: default `cutoff_closed` van 800 → 1500 Hz. Bij 800 Hz
                                // deed het eerste stuk van de pedaalweg vooral filter (niet volume)
                                // en liep volume+filter pas samen op in de bovenste helft, wat
                                // voelt als "onderaan niets, bovenaan ineens veel". 1500 Hz houdt
                                // de voorgaande dB-mapping intact en laat het volume-effect eerder
                                // doorkomen; HW/GO-conventie is overwegend dB-sturing.
                                let (min_db, cutoff_closed) = swell_cfgs.get(bron).copied().unwrap_or((-20.0, 1500.0));
                                swell_vol[idx] = swell_dsp::volume(min_db, g);
                                let bypass = g >= swell_dsp::BYPASS_ABOVE;
                                swell_bypass[idx] = bypass;
                                if !bypass {
                                    if let Some((fl, fr)) = swell_flt.get_mut(idx) {
                                        let c = swell_dsp::cutoff_hz(cutoff_closed, g);
                                        fl.set_cutoff(c, sample_rate);
                                        fr.set_cutoff(c, sample_rate);
                                    }
                                }
                            }
                        }
                    }

                    // ── Pass 1: wind/tremulant per frame (modellen in volgorde stappen) ──
                    // Alleen de echte divisies en de actieve balgen doen mee: een
                    // orgel met drie divisies betaalde tot 0.7.50 voor 32 balgen
                    // en 32 tremulanten per frame.
                    let nd = n_real_divs.min(32);
                    for f in 0..bn {
                        if let Some(model) = &mut project_wind { model.process_frame(&mut blk_project_wind_dev[f]); }
                        let mut group_pressures = [1.0f32; 32];
                        for (i, model) in wm.iter_mut().enumerate() {
                            if model.actief() {
                                group_pressures[i] = model.process();
                            }
                        }
                        let wd = &mut blk_wind_dev[f];
                        let tr = &mut blk_trem_rate[f];
                        let ta = &mut blk_trem_amp[f];
                        for d in 0..32 {
                            if d < nd {
                                // Druk op deze lade = balg van de groep × eigen
                                // snelle lade; de stem krijgt de afwijking (p - 1).
                                let grp = wind_group_assignment.get(d).copied().unwrap_or(d as u8) as usize;
                                let p = group_pressures[grp.min(31)] * laden[d].process();
                                wd[d] = p.clamp(wind_onder[grp.min(31)], LADE_BOVENGRENS + 0.01) - 1.0;
                                let (amp, tp) = trem_lfo[d].process();
                                tr[d] = if tp.abs() > 0.01 { 2.0_f64.powf(tp as f64 / 1200.0) } else { 1.0 };
                                ta[d] = amp;
                            } else {
                                wd[d] = 0.0;
                                tr[d] = 1.0;
                                ta[d] = 1.0;
                            }
                        }
                        blk_div_l[f] = [0.0f32; 32];
                        blk_div_r[f] = [0.0f32; 32];
                    }
                    // Meters (één keer per blok): balgdruk per groep, ladedruk per
                    // divisie met een vastgehouden dip — een schrik van 50-150 ms
                    // valt anders tussen twee schermverversingen.
                    for (i, model) in wm.iter().enumerate() {
                        WIND_DRUK_PM[i].store(
                            (model.druk() * 10_000.0).clamp(0.0, 20_000.0) as u32,
                            Ordering::Relaxed);
                    }
                    for d in 0..nd {
                        let p = laden[d].druk();
                        WIND_LADE_PM[d].store((p * 10_000.0).clamp(0.0, 20_000.0) as u32, Ordering::Relaxed);
                        if p < lade_hold[d] {
                            lade_hold[d] = p;
                            lade_hold_t[d] = 0;
                        } else {
                            lade_hold_t[d] = lade_hold_t[d].saturating_add(bn as u32);
                            if lade_hold_t[d] > sample_rate * 3 / 5 {
                                lade_hold[d] += (p - lade_hold[d]) * 0.03;
                            }
                        }
                        WIND_DIP_PM[d].store((lade_hold[d] * 10_000.0).clamp(0.0, 20_000.0) as u32, Ordering::Relaxed);
                    }
                    // Doffer bij inzakking (0.7.51): per blok een tilt-factor per
                    // divisie uit de druk aan het begin van het blok, zacht
                    // meelopend zodat een stoot geen trapje in de klankkleur geeft.
                    for d in 0..32 {
                        // Project pressure is per pipe, so a legacy division
                        // filter may not recolour another source on that bus.
                        let k = if d < nd && project_wind.is_none() {
                            let grp = wind_group_assignment.get(d).copied().unwrap_or(d as u8) as usize;
                            let g = 6.0 * wind_instel[grp.min(31)].doffer;
                            (-blk_wind_dev[0][d] * g).clamp(0.0, 0.6)
                        } else {
                            0.0
                        };
                        wind_tilt[d] += (k - wind_tilt[d]) * 0.3;
                        if wind_tilt[d] < 1e-4 { wind_tilt[d] = 0.0; }
                    }
                    // Deel-opteltabellen van de stukken 1.. wissen. Alleen de
                    // stukken die deze callback echt gebruikt worden. Wissen
                    // gebeurt vóór het mengen, dus op basis van het GEVRAAGDE
                    // aantal; de pool kan er daarna minder gebruiken en die
                    // blijven dan nul.
                    for k in 0..stukken.saturating_sub(1) {
                        for f in 0..bn {
                            blk_part_l[k][f] = [0.0f32; 32];
                            blk_part_r[k][f] = [0.0f32; 32];
                        }
                    }
                    ns_pass[0] += t_pas.elapsed().as_nanos();

                    // ── Pass 2: stemmen, elk zijn hele blok ──
                    // Verdeeld over `stukken` aaneengesloten stukken, elk met
                    // een eigen opteltabel. Bij één stuk is dit letterlijk de
                    // oude lus over alle stemmen met blk_div_l/r als doel.
                    let t_pas = std::time::Instant::now();
                    let blok = MengBlok {
                        bn,
                        wind_dev: &blk_wind_dev,
                        project_wind_dev: project_wind.as_ref().map(|_| blk_project_wind_dev.as_slice()),
                        trem_rate: &blk_trem_rate,
                        trem_amp: &blk_trem_amp,
                        pan_cos: &div_pan_cos,
                        pan_sin: &div_pan_sin,
                        div_pans: &div_pans,
                        ccis_on,
                        ccis_en: &ccis_en_lock,
                        ccis_strength,
                        ccis_falloff,
                        ccis_swap,
                        pitch_offset_mul: *pitch_offset_mul_clone.read(),
                        licht: licht_interp,
                    };
                    // Met pool: de werkers doen de stukken 1.., de audiothread
                    // stuk 0, en we keren pas terug als iedereen klaar is.
                    // Zonder pool (instelling 1, of pool net in herbouw): de
                    // oude lus over alle stemmen.
                    let echte_stukken = match pool.as_ref() {
                        Some(p) => {
                            p.verdeel_en_meng(
                                &mut voices_lock, &mut blk_div_l, &mut blk_div_r,
                                &mut blk_part_l, &mut blk_part_r, stukken, &blok,
                            );
                            stukken.min(p.werkers() + 1)
                        }
                        None => {
                            meng_stemmen_blok(&mut voices_lock, &mut blk_div_l, &mut blk_div_r, &blok);
                            1
                        }
                    };
                    ns_pass[1] += t_pas.elapsed().as_nanos();

                    // ── Pass 4: de deeltabellen optellen ──
                    // In VASTE stukvolgorde, zodat het resultaat bij een gelijk
                    // aantal stukken reproduceerbaar is. Bij één stuk gebeurt
                    // hier niets. Alleen de divisies die dit orgel heeft.
                    let t_pas = std::time::Instant::now();
                    reduceer_deeltabellen(
                        &mut blk_div_l, &mut blk_div_r,
                        &blk_part_l, &blk_part_r,
                        echte_stukken, (n_real_divs + n_enclosure_buses).max(ruimte.as_deref().map_or(0, |r| r.eind())).clamp(1, 32), bn,
                    );
                    ns_pass[3] += t_pas.elapsed().as_nanos();

                    // ── Pass 3: per frame de bestaande keten ──
                    let t_pas = std::time::Instant::now();
                    for f in 0..bn {
                        let frame = &mut data[(fi + f) * channels..(fi + f + 1) * channels];
                        let div_l = &blk_div_l[f];
                        let div_r = &blk_div_r[f];
                        // Hoofdvolume voor dit frame (zie master_glij_k).
                        let gain = glij_gain(&mut master_gain_nu, gain_doel, master_glij_k);
                        // Reset frame
                        for s in frame.iter_mut() { *s = 0.0; }

                        // Per divisie: zwelkast (stereo low-pass + gain) + master gain, dan routen
                        // naar de toegewezen fysieke kanalen. Som ook tot mono voor de galm.
                        let mut sum_l = 0.0f32;
                        let mut sum_r = 0.0f32;
                        if ruimte.is_some() { ruimte_invoer = [[0.0; 2]; 32]; }
                        for idx in 0..32 {
                            let l_raw = div_l[idx];
                            let r_raw = div_r[idx];
                            if l_raw.abs() < 1e-10 && r_raw.abs() < 1e-10 { continue; }
                            // NaN/Inf hier al afvangen, vóór de stateful keten (zwel-
                            // filters/FDN/EQ): een niet-eindige som vergiftigt anders
                            // de filter-staat blijvend — het vangnet aan het einde
                            // schoont alleen het uitgangsframe (auditbevinding 14).
                            let l_raw = if l_raw.is_finite() { l_raw } else { 0.0 };
                            let r_raw = if r_raw.is_finite() { r_raw } else { 0.0 };
                            // Zwelkast: volume + cutoff zijn per blok voorgerekend.
                            // Kast (vrijwel) open → filter overslaan, maar wel
                            // 'primen' zodat het zonder sprong invalt zodra de
                            // trede weer sluit.
                            // Kastbus: routing en wind van de ouderdivisie (0.8.92).
                            let pidx = bus_ouder[ruimte.as_deref().map_or(idx, |r| r.ouder(idx))];
                            let (lf, rf) = match swell_flt.get_mut(idx) {
                                Some((fl, fr)) if swell_bypass[idx] => {
                                    fl.prime(l_raw);
                                    fr.prime(r_raw);
                                    (l_raw, r_raw)
                                }
                                Some((fl, fr)) => (fl.process(l_raw), fr.process(r_raw)),
                                None => (l_raw, r_raw),
                            };
                            // Doffer bij inzakking (0.7.51): bij lagere druk vallen
                            // de hogere boventonen het eerst weg (Fletcher; Hauptwerk
                            // HarmonicShaping). Eén one-pole-paar op 1,5 kHz per
                            // divisie; bij volle druk overgeslagen maar geprimed,
                            // zodat het zonder sprong invalt.
                            let (lf, rf) = {
                                let k = wind_tilt[pidx];
                                let (fl, fr) = &mut wind_flt[idx];
                                if k <= 0.0 {
                                    fl.prime(lf);
                                    fr.prime(rf);
                                    (lf, rf)
                                } else {
                                    let al = fl.process(lf);
                                    let ar = fr.process(rf);
                                    (lf - k * (lf - al), rf - k * (rf - ar))
                                }
                            };
                            let vol = swell_vol[idx];
                            let l = lf * vol * gain;
                            let r = rf * vol * gain;
                            if ruimte.is_some() { ruimte_invoer[idx] = [l, r]; }
                            sum_l += l;
                            sum_r += r;

                            // Route naar kanalen: opeenvolgende kanalen vormen (L,R)-paren; een los
                            // laatste kanaal krijgt mono. Lege lijst = standaard voorste paar (0/1).
                            match out_chans_lock.get(pidx) {
                                Some(list) if !list.is_empty() => {
                                    let mut i = 0;
                                    let mut routed = false;
                                    while i < list.len() {
                                        let lc = list[i] as usize;
                                        if i + 1 < list.len() {
                                            let rc = list[i + 1] as usize;
                                            if lc < channels { frame[lc] += l; routed = true; }
                                            if rc < channels { frame[rc] += r; routed = true; }
                                            i += 2;
                                        } else {
                                            if lc < channels { frame[lc] += (l + r) * 0.5; routed = true; }
                                            i += 1;
                                        }
                                    }
                                    // Alle geconfigureerde kanalen vallen buiten dit
                                    // apparaat (bv. 8-kanaals routing op een stereo-
                                    // uitgang na een profielwissel): val terug op het
                                    // voorste paar i.p.v. het droge signaal geluidloos
                                    // te laten verdwijnen terwijl de galm wél klinkt
                                    // (auditbevinding 37).
                                    if !routed {
                                        if channels >= 2 {
                                            frame[0] += l; frame[1] += r;
                                        } else if channels >= 1 {
                                            frame[0] += (l + r) * 0.5;
                                        }
                                    }
                                }
                                _ => {
                                    if channels >= 2 {
                                        frame[0] += l; frame[1] += r;
                                    } else if channels >= 1 {
                                        frame[0] += (l + r) * 0.5;
                                    }
                                }
                            }
                        }

                        // Galm: stereo, puur WET, additief op het droge signaal (geen
                        // dry/wet-aftrek meer — die dempte het droge signaal en maakte
                        // de galm nauwelijks hoorbaar). FDN levert gedecorreleerd L/R.
                        // Convolutie (mono-IR) alleen wanneer er echt een IR geladen is;
                        // anders valt de engine terug op de FDN zodat er ALTIJD galm
                        // beschikbaar is zodra de mix > 0 staat.
                        let (mut wet_l, mut wet_r) = (0.0f32, 0.0f32);
                        // Staat de galm op 0 (of uit), sla dan het HELE galm-blok over:
                        // de FDN/convolutie draaide voorheen elke sample door, zelfs bij
                        // mix 0 — puur weggegooid rekenwerk. Bij mix 0 is er ook geen
                        // staart om te bewaren, dus overslaan is klik-vrij.
                        if reverb_mix_now > 1e-6 {
                            if let Some(r) = ruimte.as_deref_mut() {
                                let (l, r) = r.galm(&ruimte_invoer);
                                wet_l = l * reverb_mix_now;
                                wet_r = r * reverb_mix_now;
                            } else if use_algo || conv_lock.is_none() {
                                let (l, r) = fdn_lock.process_stereo(sum_l, sum_r);
                                wet_l = l * reverb_mix_now;
                                wet_r = r * reverb_mix_now;
                            } else if let Some(ref mut rev) = *conv_lock {
                                let (l, r) = rev.process_wet(sum_l, sum_r);
                                wet_l = l * reverb_mix_now;
                                wet_r = r * reverb_mix_now;
                            }
                        }

                        // Galm over dezelfde kanalen als het droge signaal, gewogen
                        // naar het aandeel dat elke luidspreker droog krijgt (zie
                        // wet_channel_weights). De oude vaste routering (altijd 0/1
                        // + center-fill op kanaal 2) stuurde op het testorgel de galm
                        // naar de hoofdtelefoon terwijl de speakers droog speelden —
                        // en andersom lekte hij naar de speakers bij spelen op de
                        // hoofdtelefoon.
                        if wet_l != 0.0 || wet_r != 0.0 {
                            for c in 0..wet_ch {
                                let w_l = wet_w_l[c];
                                let w_r = wet_w_r[c];
                                if w_l != 0.0 { frame[c] += wet_l * w_l; }
                                if w_r != 0.0 { frame[c] += wet_r * w_r; }
                            }
                        }

                        // Testsignaal DÓÓR de EQ (0.7.78, soort 2): een sinus op één
                        // kanaal, opgeteld vóór de orgel-EQ. Zo bewijst een meting via
                        // de piekmeters de hele keten (orgel-EQ, uitgangscorrectie,
                        // limiter), niet alleen de berekende respons.
                        if let Some((tch, _, gain)) = testsig_door_eq {
                            if (tch as usize) < frame.len() {
                                frame[tch as usize] += testsignaal.sinus(testsig_freq, sample_rate) * gain;
                            }
                        }

                        // Vrije multi-band EQ: per fysiek uitgangskanaal een eigen keten,
                        // toegepast op de volledige mix (droog + galm) van dat kanaal.
                        if eq_on {
                            for (ci, s) in frame.iter_mut().enumerate() {
                                if let Some(chain) = eq_chains.get_mut(ci) {
                                    if !chain.is_identity() {
                                        *s = chain.process(*s);
                                    }
                                }
                            }
                        }
                        // Uitgangscorrectie (0.7.77): hoofdtelefoon/luidsprekers,
                        // ná de orgel-EQ, vóór de limiter.
                        if uit_eq_on {
                            for (ci, s) in frame.iter_mut().enumerate() {
                                if let Some(chain) = uit_eq_ketens.get_mut(ci) {
                                    if !chain.is_identity() {
                                        *s = chain.process(*s);
                                    }
                                }
                            }
                        }
                        // Basmanagement (F6): het laag van de hoofdkanalen naar de sub. Staat het
                        // uit, dan wordt dit overgeslagen en blijft de uitvoer bit-identiek.
                        if !bas.is_identiteit() {
                            bas.verwerk_frame(&mut frame[..]);
                        }

                        // Master-limiter + peak-meters (voorste paar). Dit verving de
                        // kale tanh-per-kanaal: bij een vol werk (honderden stemmen,
                        // som ver boven 1.0) betekende tanh diepe saturatie — hoorbare
                        // vervorming ("overstuur") én platgeslagen dynamiek ("gedempt"),
                        // waarbij elk kanaal onafhankelijk vervormde en het stereobeeld
                        // instortte. De limiter verlaagt in plaats daarvan de TOTALE
                        // gain: attack direct (piek kan nooit boven het plafond uit),
                        // release ~250 ms terug naar 1.0. Geen vervorming, de onderlinge
                        // balans en het stereobeeld blijven intact, en na de piek veert
                        // het niveau vanzelf terug.
                        let mut frame_peak = 0.0f32;
                        for s in frame.iter() {
                            frame_peak = frame_peak.max(s.abs());
                        }
                        // NaN/Inf-vangnet (dit deed de oude tanh impliciet: tanh(±inf)=±1).
                        // Zonder deze guard zou een niet-eindige sample (defect bestand,
                        // instabiel filter) via threshold/inf → gain 0 → inf×0 = NaN de
                        // hele uitgang vergiftigen.
                        if !frame_peak.is_finite() {
                            for s in frame.iter_mut() {
                                if !s.is_finite() { *s = 0.0; }
                            }
                            frame_peak = frame.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                        }
                        let limiter_gain = master_limiter.process(frame_peak);
                        for (ci, s) in frame.iter_mut().enumerate() {
                            *s = (*s * limiter_gain).clamp(-1.0, 1.0);
                            if ci == 0 { peak_l = peak_l.max(s.abs()); }
                            else if ci == 1 { peak_r = peak_r.max(s.abs()); }
                        }
                        // Recorder-tap: neem de VOLLEDIGE stereo-downmix op (alle divisies +
                        // galm), onafhankelijk van de fysieke kanaalrouting. Anders zou een
                        // klavier dat naar surround-kanalen geroutet is niet in de opname
                        // belanden. sum_l/sum_r bevatten alle divisies vóór kanaalroutering.
                        // Zelfde limiter-gain als de uitgang, zodat de opname klinkt als
                        // wat er gespeeld werd.
                        if rec_active.is_some() {
                            let l = ((sum_l + wet_l) * limiter_gain).clamp(-1.0, 1.0);
                            let r = ((sum_r + wet_r) * limiter_gain).clamp(-1.0, 1.0);
                            rec_buf.push(l);
                            rec_buf.push(r);
                        }
                    }
                    ns_pass[2] += t_pas.elapsed().as_nanos();
                    // Achtergrondgeluiden (0.7.97): direct na alle registervoices
                    // en effecten erbovenop. Ze gaan buiten galm/limiter om; de
                    // clamping-stap heeft het eindframe al afgevangen. Een lege
                    // engine kost twee lees-vergelijkingen (is_actief), dus
                    // geen meetbare belasting voor sets zonder bijgeluiden.
                    // Ook in de MP3-opname (0.8.95): tot nu toe tapte de recorder
                    // vóór deze stap, zodat motor en klikken ontbraken.
                    let rec_blok = if rec_active.is_some() { Some(&mut rec_buf[rec_begin..]) } else { None };
                    bg_engine.mix_interleaved_met_opname(data, fi, bn, channels, rec_blok);
                    fi += bn;
                }
                seg_t[4] = std::time::Instant::now();
            crate::rt_toezicht::plek(5);
                // Tijdmeting per pas wegschrijven (fase 1): promille van de
                // buffertijd, zelfde EMA-venster (16 callbacks) als de totale
                // belastingsmeter zodat de getallen vergelijkbaar zijn.
                if frames_now > 0 && sample_rate > 0 {
                    let budget_ns = frames_now as f64 * 1_000_000_000.0 / sample_rate as f64;
                    for i in 0..4 {
                        let pm = ((ns_pass[i] as f64 / budget_ns) * 10_000.0).clamp(0.0, 99_999.0) as u32;
                        let prev = RENDER_PASS_PM[i].load(Ordering::Relaxed);
                        RENDER_PASS_PM[i].store((prev * 15 + pm) / 16, Ordering::Relaxed);
                    }
                    mix_ns_dit = (ns_pass[0] + ns_pass[1] + ns_pass[2] + ns_pass[3]).min(u64::MAX as u128) as u64;
                }
                // Push naar recorder (try_send — audio mag niet blokkeren).
                if let Some(rc) = rec_active {
                    if !rec_buf.is_empty() { rc.push_stereo(&rec_buf); }
                }

                // Uitgeklonken stemmen verwijderen. Niet met een kale `retain`:
                // die liet de laatste Arc van een (boven de RAM-kap geëvicte)
                // sample ín de callback vallen — 1-3 MB per stem terug naar het
                // systeem, bij een akkoordloslating 0,5-3 ms. De bron gaat nu
                // langs de janitor-check.
                remove_finished_voices(&mut voices_lock, &mut gc);

                // Update voice count
                voice_count_clone.store(voices_lock.len(), Ordering::Relaxed);
            }

            // Luidspreker-testsignaal: overschrijft de uitgang volledig, zodat
            // er gegarandeerd uit precies één kanaal geluid komt. Bewust hier en
            // niet met een vroege return: de commandowachtrij en de stemmen
            // worden gewoon afgehandeld, zodat aan- en uitzetten geen
            // opgespaarde berichten achterlaat. Tijdens het uitzoeken van
            // luidsprekers speelt er toch niets.
            if let Some((tch, kind, gain)) = test_signal().filter(|t| t.1 != 2) {
                let tch = tch as usize;
                peak_l = 0.0;
                peak_r = 0.0;
                for frame in data.chunks_mut(channels.max(1)) {
                    let v = testsignaal.sample(kind, sample_rate) * gain;
                    for (ci, s) in frame.iter_mut().enumerate() {
                        *s = if ci == tch { v.clamp(-1.0, 1.0) } else { 0.0 };
                        // De niveaumeter moet het testsignaal tonen; anders lijkt
                        // het alsof er niets gebeurt terwijl de ruis loopt.
                        if ci == 0 { peak_l = peak_l.max(s.abs()); }
                        else if ci == 1 { peak_r = peak_r.max(s.abs()); }
                    }
                }
            }

            // Update peak meters with decay
            // Zelfde rekenwerk als vroeger; de stand leeft in de closure, de meter krijgt een kopie (geen lock).
            piek_l_staat = piek_l_staat * 0.95 + peak_l * 0.05;
            piek_r_staat = piek_r_staat * 0.95 + peak_r * 0.05;
            peak_left_clone.store(piek_l_staat.to_bits(), Ordering::Relaxed);
            peak_right_clone.store(piek_r_staat.to_bits(), Ordering::Relaxed);

            // Mengtijd van deze callback als voorspeller voor de afvoer van de
            // volgende (zonder stemmen is hij 0: dan mag de afvoer vol gas).
            prev_mix_ns = mix_ns_dit;

            // Belastingsmeter: rendertijd t.o.v. de buffertijd van deze callback.
            // (frames_now is bovenaan de callback bepaald — zie werkbudget.)
            if frames_now > 0 && sample_rate > 0 {
                let budget = frames_now as f64 / sample_rate as f64;
                let load = render_t0.elapsed().as_secs_f64() / budget;
                let pm = (load * 1000.0).clamp(0.0, 9999.0) as u32;
                // Segmentmeting: waar gaat de tijd van DEZE callback heen?
                seg_t[5] = std::time::Instant::now();
            crate::rt_toezicht::plek(6);
                let budget_ns = budget * 1e9;
                let mut seg_tt = [0u32; 5];
                for i in 0..5 {
                    let ns = seg_t[i + 1].saturating_duration_since(seg_t[i]).as_nanos() as f64;
                    let v = ((ns / budget_ns) * 10_000.0).clamp(0.0, 999_999.0) as u32;
                    seg_tt[i] = v;
                    let prev = SEG_EMA[i].load(Ordering::Relaxed);
                    SEG_EMA[i].store((prev * 15 + v) / 16, Ordering::Relaxed);
                    let piek = SEG_PIEK[i].load(Ordering::Relaxed);
                    SEG_PIEK[i].store(v.max(piek.saturating_sub(piek / 200 + 1)), Ordering::Relaxed);
                }
                let totaal_tt = (load * 10_000.0).clamp(0.0, 999_999.0) as u32;
                if totaal_tt > SLECHTSTE_TOTAAL.load(Ordering::Relaxed) {
                    SLECHTSTE_TOTAAL.store(totaal_tt, Ordering::Relaxed);
                    for i in 0..5 { SLECHTSTE_SEG[i].store(seg_tt[i], Ordering::Relaxed); }
                    SLECHTSTE_STEMMEN.store(voice_count_clone.load(Ordering::Relaxed) as u32, Ordering::Relaxed);
                    SLECHTSTE_STARTS.store(spawns_done as u32, Ordering::Relaxed);
                    SLECHTSTE_CMDS.store(cmds_done, Ordering::Relaxed);
                    for i in 0..11 { SLECHTSTE_LOCK[i].store(lw[i], Ordering::Relaxed); }
                }
                let prev = RENDER_LOAD_PM.load(Ordering::Relaxed);
                // EMA met alpha 1/16: het venster is 16 CALLBACKS, niet een vaste
                // tijd — bij 32 frames ≈ 11 ms, bij 512 frames ≈ 170 ms. Een
                // getoond percentage vlak na een zware callback is dus een
                // momentopname, geen volgehouden gemiddelde. Piek met traag verval.
                RENDER_LOAD_PM.store((prev * 15 + pm) / 16, Ordering::Relaxed);
                let peak_prev = RENDER_PEAK_PM.load(Ordering::Relaxed);
                RENDER_PEAK_PM.store(pm.max(peak_prev.saturating_sub(peak_prev / 200 + 1)), Ordering::Relaxed);
                if pm > 800 {
                    overload_callbacks += 1;
                    RENDER_OVERLOAD_COUNT.store(overload_callbacks, Ordering::Relaxed);
                    let stemmen = voice_count_clone.load(Ordering::Relaxed);
                    // Geen advies bij een callback zonder stemmen: dat is de
                    // laadcallback (duizenden map-inserts, geen klank), geen
                    // speelbelasting. Het advies past bij de buffergrootte:
                    // onder 128 frames is dát de knop, daarboven niet meer.
                    if stemmen > 0 && last_overload_warn.is_none_or(|t: std::time::Instant| t.elapsed().as_secs() >= 5) {
                        // Uitsplitsing per pas (gemiddelde over 16 callbacks),
                        // in % van de buffertijd: zo is in het log te zien waar
                        // de tijd heen gaat — het mengen van de stemmen
                        // (stemafhankelijk) of de serieele nabewerking (galm/EQ,
                        // vrijwel vast). Dat stuurt het advies (0.9.30).
                        // Segmenten van DEZE (zware) callback (0.9.31): welk
                        // deel liep uit — laden, stemstarts, voorrekenen of het
                        // mengen zelf. De tekst (met advies en laadstand) maakt
                        // de meldingenthread (D1: geen opmaak in de callback).
                        crate::rt_melding::meld(crate::rt_melding::RtMelding::ZwaarBelast {
                            pm: pm as u32,
                            gem_pm: RENDER_LOAD_PM.load(Ordering::Relaxed) as u32,
                            frames: frames_now as u32,
                            sample_rate,
                            stemmen: stemmen as u32,
                            kap: live_cap as u32,
                            seg: [seg_tt[0] / 100, seg_tt[1] / 100, seg_tt[2] / 100, seg_tt[3] / 100],
                            meng: (RENDER_PASS_PM[1].load(Ordering::Relaxed) / 100) as u32,
                            keten: (RENDER_PASS_PM[2].load(Ordering::Relaxed) / 100) as u32,
                            wind: (RENDER_PASS_PM[0].load(Ordering::Relaxed) / 100) as u32,
                            wachtend: pending_loads.len() as u32,
                            zware: overload_callbacks,
                        });
                        last_overload_warn = Some(std::time::Instant::now());
                    }
                }
            }
    };

    // Build the output stream in the device's native sample format. WASAPI is
    // typically F32; ASIO drivers (e.g. ASIO4ALL) are often I32/I16. For non-f32
    // formats we render into an f32 scratch buffer and convert.
    //
    // De render-closure staat achter een Arc<Mutex<..>> zodat de watchdog de
    // stream kan HERBOUWEN met dezelfde render-staat: een WASAPI-stream sterft
    // wanneer Windows het default-apparaat wisselt of een apparaat verdwijnt
    // (bv. bluetooth-koptelefoon verbindt) — zonder herstel blijft de app dan
    // geluidloos tot een herstart.
    // Diagnose: tel callbacks zodat de watchdog kan zien of de driver
    // überhaupt audio komt ophalen — een stream kan "starten" zonder ooit een
    // callback te leveren (bv. ASIO4ALL met bezet/offline apparaat) → stilte.
    // De teller is gedeeld met AudioPlayer::new, die de eerste callback
    // afwacht voordat de wissel als geslaagd geldt.
    let cb_count = callbacks_seen;
    let stream_error = Arc::new(AtomicBool::new(false));
    let render_shared: Arc<parking_lot::Mutex<dyn FnMut(&mut [f32]) + Send>> =
        Arc::new(parking_lot::Mutex::new(render));

    // Herbruikbare stream-bouwer: bouwt (opnieuw) een output-stream op `device`
    // rond de gedeelde render-closure.
    let build_stream = |device: &cpal::Device,
                        stream_config: &cpal::StreamConfig,
                        sample_format: cpal::SampleFormat,
                        render_shared: &Arc<parking_lot::Mutex<dyn FnMut(&mut [f32]) + Send>>,
                        cb_count: &Arc<AtomicU64>,
                        stream_error: &Arc<AtomicBool>|
     -> Result<cpal::Stream, String> {
        let err_flag = stream_error.clone();
        let err_cb = move |err| {
            error!("Audio stream error: {}", err);
            err_flag.store(true, Ordering::Relaxed);
        };
        let build = match sample_format {
            cpal::SampleFormat::F32 => {
                let r = render_shared.clone();
                let c = cb_count.clone();
                device.build_output_stream(
                    stream_config,
                    move |d: &mut [f32], _: &cpal::OutputCallbackInfo| {
                        c.fetch_add(1, Ordering::Relaxed);
                        // D1: nooit wachten op de closure (alleen bij een apparaatwissel kan hij bezet zijn): dan één blok stilte.
                        if let Some(mut f) = r.try_lock() { f(d) } else { d.fill(0.0) }
                    },
                    err_cb,
                    None,
                )
            }
            cpal::SampleFormat::I32 => {
                let r = render_shared.clone();
                let c = cb_count.clone();
                let mut scratch: Vec<f32> = Vec::new();
                device.build_output_stream(
                    stream_config,
                    move |d: &mut [i32], _: &cpal::OutputCallbackInfo| {
                        c.fetch_add(1, Ordering::Relaxed);
                        if scratch.len() != d.len() { scratch.resize(d.len(), 0.0); }
                        // D1: nooit wachten op de closure (alleen bij een apparaatwissel kan hij bezet zijn): dan één blok stilte.
                        if let Some(mut f) = r.try_lock() { f(&mut scratch) } else { scratch.fill(0.0) }
                        for (o, s) in d.iter_mut().zip(scratch.iter()) {
                            *o = ((*s).clamp(-1.0, 1.0) * 2_147_483_647.0) as i32;
                        }
                    },
                    err_cb,
                    None,
                )
            }
            cpal::SampleFormat::I16 => {
                let r = render_shared.clone();
                let c = cb_count.clone();
                let mut scratch: Vec<f32> = Vec::new();
                device.build_output_stream(
                    stream_config,
                    move |d: &mut [i16], _: &cpal::OutputCallbackInfo| {
                        c.fetch_add(1, Ordering::Relaxed);
                        if scratch.len() != d.len() { scratch.resize(d.len(), 0.0); }
                        // D1: nooit wachten op de closure (alleen bij een apparaatwissel kan hij bezet zijn): dan één blok stilte.
                        if let Some(mut f) = r.try_lock() { f(&mut scratch) } else { scratch.fill(0.0) }
                        for (o, s) in d.iter_mut().zip(scratch.iter()) {
                            *o = ((*s).clamp(-1.0, 1.0) * 32_767.0) as i16;
                        }
                    },
                    err_cb,
                    None,
                )
            }
            other => return Err(format!("Unsupported sample format: {:?}", other)),
        };
        build.map_err(|e| format!("Failed to build audio stream: {}", e))
    };

    let mut _stream = match build_stream(&device, &stream_config, sample_format, &render_shared, &cb_count, &stream_error) {
        Ok(s) => s,
        Err(msg) => {
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    if let Err(e) = _stream.play() {
        let msg = format!("Failed to start audio: {}", e);
        let _ = ready_tx.send(Err(msg.clone()));
        return Err(msg);
    }
    // Signal successful startup to AudioPlayer::new.
    let _ = ready_tx.send(Ok(()));
    info!("Audio stream started");

    // Keep thread alive while running.
    // Watchdog: meet callbacks op t=3s en t=6s (init-diagnose) en daarna elke 30s
    // een delta-check. Een driver kan een init-burst leveren en daarna stoppen
    // (ASIO4ALL na een koude start), of zelfs pas na minuten uitvallen: de stream
    // lijkt dan actief maar is stil. Alleen een positieve delta bewijst audio.
    // Bij een stream-fout (apparaat verdwenen/gewisseld) of stilgevallen
    // callbacks probeert de watchdog de stream elke ~2s opnieuw op te bouwen op
    // het (dan geldende) standaardapparaat.
    let mut ticks = 0u64;
    let mut prev_count = 0u64;
    let mut was_flowing = false;
    let mut rebuild_pending = false;
    let mut rebuild_failures = 0u32;
    // Verificatievenster na een herbouw: (start-tick, callback-baseline).
    // Een herbouwde stream telt pas als hersteld wanneer er écht callbacks
    // komen — ASIO4ALL kan bouwen+starten en toch stil blijven.
    let mut verify_since: Option<(u64, u64)> = None;
    // Een enkele stream-fout is onder piekbelasting vaak een kortstondige
    // ASIO-underrun: de driver meldt een fout maar blíjft callbacks leveren.
    // De stream dán meteen afbreken maakt een korte hapering juist een langere
    // stilte (en kan op ASIO4ALL escaleren naar een volledige herstart +
    // orgel-herlaad). We markeren de fout daarom als "verdacht" en herbouwen
    // pas als de callbacks ook echt stoppen. (start-tick, callback-baseline)
    let mut error_suspect: Option<(u64, u64)> = None;
    // Laatst gemelde stand van de preload-rand-teller (release-staarten die op
    // de preload afliepen omdat de volledige WAV nog niet geladen was).
    let mut preload_edge_prev = RELEASE_PRELOAD_EDGE_HITS.load(Ordering::Relaxed);
    let mut underrun_prev = PRELOAD_UNDERRUNS.load(Ordering::Relaxed);
    // Idem voor de tremulantwissels: de callback telt, deze thread meldt.
    let mut trem_switch_prev = TREMULANT_SWITCHES.load(Ordering::Relaxed);
    while running.load(Ordering::Relaxed) {
        thread::sleep(std::time::Duration::from_millis(100));
        ticks += 1;

        // Orgel-load bezig: callback-stilte is dan verwacht (zware disk/CPU kan
        // ASIO4ALL laten haperen). Niet meten en zeker niet escaleren; alle
        // tellers schoon zodat er na de load met een verse lei gemeten wordt.
        // Dit stopt de watchdog-amplificatie die bij een orgelwissel "soms de
        // ASIO kwijt" raakte (herbouw-spiraal → volledige herstart → WASAPI).
        if watchdog_hold.load(Ordering::Relaxed) {
            rebuild_pending = false;
            rebuild_failures = 0;
            verify_since = None;
            error_suspect = None;
            was_flowing = false;
            prev_count = cb_count.load(Ordering::Relaxed);
            let _ = stream_error.swap(false, Ordering::Relaxed);
            continue;
        }

        if stream_error.swap(false, Ordering::Relaxed)
            && error_suspect.is_none()
            && verify_since.is_none()
        {
            error_suspect = Some((ticks, cb_count.load(Ordering::Relaxed)));
        }
        // Verdachte stream-fout uitzoeken: lopen de callbacks door → tijdelijke
        // glitch, negeren. Staan ze ~0,8 s later nog stil → echte uitval, herbouw.
        if let Some((t0, baseline)) = error_suspect {
            if cb_count.load(Ordering::Relaxed) > baseline + 1 {
                error_suspect = None;
            } else if ticks.saturating_sub(t0) >= 8 {
                error_suspect = None;
                rebuild_pending = true;
                warn!("Audio-watchdog: stream-fout + callbacks gestopt — herbouw volgt");
            }
        }

        // Loopt er een verificatievenster? Callbacks gezien → herstel bevestigd;
        // na ~2,5 s zonder callbacks → als mislukking tellen en opnieuw proberen.
        if let Some((t0, baseline)) = verify_since {
            if cb_count.load(Ordering::Relaxed) > baseline {
                verify_since = None;
                rebuild_failures = 0;
                info!("Audio-watchdog: herstel bevestigd — callbacks stromen weer");
            } else if ticks.saturating_sub(t0) >= 25 {
                verify_since = None;
                rebuild_pending = true;
                rebuild_failures += 1;
                warn!("Audio-watchdog: herbouwde stream blijft stil ({} mislukte pogingen)", rebuild_failures);
                if rebuild_failures >= 5 && rebuild_failures.is_multiple_of(5) && rebuild_failures <= 15 {
                    warn!("Audio-watchdog: volledige audio-herstart aangevraagd");
                    restart_needed.store(true, Ordering::Relaxed);
                }
            }
        }

        // Herbouwpoging (elke ~2s zolang nodig): zelfde host, apparaat opnieuw
        // resolven (het oorspronkelijke apparaat kan weg zijn → default).
        if rebuild_pending && ticks.is_multiple_of(20) {
            warn!("Audio-watchdog: stream herbouwen (apparaat weggevallen of callbacks gestopt)...");
            let mut attempt_ok = false;
            // ASIO: altijd via de driver-cache — een verse host-enumeratie zou
            // de al geladen driver niet vinden (her-init faalt) en de rebuild
            // structureel laten mislukken.
            let new_device = if host_is_asio {
                asio_get_or_load_device_checked(cfg.device_name.as_deref()).ok()
            } else {
                let host = resolve_host(cfg.host_name.as_deref());
                cfg.device_name.as_deref()
                    .and_then(|want| {
                        host.output_devices().ok().and_then(|mut devs| {
                            devs.find(|d| d.name().map(|n| n == want).unwrap_or(false))
                        })
                    })
                    .or_else(|| host.default_output_device())
            };
            if let Some(new_device) = new_device {
                match new_device.default_output_config() {
                    Ok(new_supported) => {
                        // De render-closure is gebouwd op het oorspronkelijke
                        // kanaalaantal en de oorspronkelijke samplerate (samples
                        // zijn daarop geresampled). Forceer die config op het
                        // nieuwe apparaat — lukt dat niet, dan proberen we het
                        // over 2s opnieuw (garbled interleave of een systematische
                        // pitch-shift is erger dan even geen geluid).
                        let mut new_config: cpal::StreamConfig = new_supported.config();
                        new_config.channels = stream_config.channels;
                        new_config.sample_rate = cpal::SampleRate(sample_rate);
                        new_config.buffer_size = stream_config.buffer_size;
                        let dev_name = new_device.name().unwrap_or_default();
                        match build_stream(&new_device, &new_config, new_supported.sample_format(), &render_shared, &cb_count, &stream_error) {
                            Ok(new_stream) => match new_stream.play() {
                                Ok(()) => {
                                    _stream = new_stream;
                                    *device_out.write() = dev_name.clone();
                                    rebuild_pending = false;
                                    was_flowing = false;
                                    attempt_ok = true;
                                    prev_count = cb_count.load(Ordering::Relaxed);
                                    // Nog niet als geslaagd tellen: eerst
                                    // verifiëren dat er callbacks komen.
                                    verify_since = Some((ticks, prev_count));
                                    info!("Audio-watchdog: stream herbouwd op '{}' — wachten op callbacks", dev_name);
                                }
                                Err(e) => warn!("Audio-watchdog: herstelde stream start niet: {}", e),
                            },
                            Err(e) => warn!("Audio-watchdog: herbouwen mislukt ({}); nieuwe poging over 2s", e),
                        }
                    }
                    Err(e) => warn!("Audio-watchdog: geen apparaat-config: {}", e),
                }
            } else {
                warn!("Audio-watchdog: geen uitvoerapparaat beschikbaar; nieuwe poging over 2s");
            }

            // Noodrem: in-thread herbouwen kan structureel falen wanneer het
            // vervangende apparaat een ander mix-formaat (samplerate/kanalen)
            // heeft dan waarop deze render-thread gebouwd is. Elke 5 mislukte
            // pogingen (~10 s) vragen we een VOLLEDIGE audio-herstart aan
            // (herhaalbaar, met plafond tegen eindeloos flapperen); de
            // herstel-thread (main.rs) bouwt dan een nieuwe player op de dan
            // geldende apparaat-config en herlaadt het orgel.
            // NB: bij een geslaagde build wordt de teller pas gereset zodra het
            // verificatievenster hierboven echte callbacks heeft gezien.
            if !attempt_ok {
                rebuild_failures += 1;
                if rebuild_failures >= 5 && rebuild_failures.is_multiple_of(5) && rebuild_failures <= 15 {
                    warn!("Audio-watchdog: {} herbouwpogingen mislukt — volledige audio-herstart aangevraagd", rebuild_failures);
                    restart_needed.store(true, Ordering::Relaxed);
                }
            }
        }

        // Laadlatentie-diagnose: hooguit 1x per 5 s, en alleen als er iets te
        // melden valt. De telling zelf gebeurt in de callback (één atomaire
        // optelling per afgekapte staart), het loggen hier.
        if ticks.is_multiple_of(50) {
            let hits = RELEASE_PRELOAD_EDGE_HITS.load(Ordering::Relaxed);
            if hits > preload_edge_prev {
                info!("Release-staarten afgekapt op de preload-rand (volledige sample nog niet geladen): +{} (totaal {})",
                      hits - preload_edge_prev, hits);
                preload_edge_prev = hits;
            }
            // Startbuffer-tekorten (0.8.92): idem, met de laderstand erbij.
            let under = PRELOAD_UNDERRUNS.load(Ordering::Relaxed);
            if under > underrun_prev {
                let st = loader_stats();
                warn!("Startbuffer-tekorten: +{} (totaal {}); lader: {} verzoeken, {} klaar, {} wachtrij vol, {} herhaald, latentie gem. {:.0} ms / max {:.0} ms",
                      under - underrun_prev, under, st.requests, st.done, st.queue_full, st.retries, st.latency_avg_ms, st.latency_max_ms);
                underrun_prev = under;
            }
            // Tremulantwissels: idem — geteld in de callback, hier gemeld.
            let trem_hits = TREMULANT_SWITCHES.load(Ordering::Relaxed);
            if trem_hits > trem_switch_prev {
                info!("Tremulant gewisseld: +{} (nu {} registers met tremulant)",
                      trem_hits - trem_switch_prev,
                      TREMULANT_ACTIVE_STOPS.load(Ordering::Relaxed));
                trem_switch_prev = trem_hits;
            }
        }

        let check = ticks == 30 || ticks == 60 || ticks.is_multiple_of(300);
        if !check { continue; }
        let n = cb_count.load(Ordering::Relaxed);
        let delta = n - prev_count;
        prev_count = n;
        if ticks == 30 {
            if n == 0 {
                warn!("Audio-watchdog: 0 callbacks in 3s op host '{}' ({}) — driver levert geen audio (apparaat bezet/offline?)",
                      host_name, device_name);
            }
            was_flowing = n > 0;
        } else if delta == 0 && was_flowing {
            warn!("Audio-watchdog: callbacks GESTOPT ({} totaal) op host '{}' ({}) — herbouwpoging volgt",
                  n, host_name, device_name);
            was_flowing = false;
            rebuild_pending = true;
        } else if delta > 0 && !was_flowing {
            info!("Audio-watchdog: callbacks (weer) op gang ({} in dit venster)", delta);
            was_flowing = true;
        } else if ticks == 60 && delta > 0 {
            info!("Audio-watchdog: audio stroomt stabiel ({} callbacks in 3-6s)", delta);
        }
    }

    info!("Audio thread stopping");
    Ok(())
}

#[cfg(test)]
#[path = "audio_tests/veel_kanalen_tests.rs"]
mod veel_kanalen_tests;

#[cfg(test)]
#[path = "audio_tests/mengloop_stukken_tests.rs"]
mod mengloop_stukken_tests;

#[cfg(test)]
#[path = "audio_tests/meng_verdeling_tests.rs"]
mod meng_verdeling_tests;

#[cfg(test)]
mod tweestap_tests {
    use super::*;

    fn buffer(len: usize, totaal: usize) -> Arc<PreloadBuffer> {
        let golf = |f: f64| (0..len).map(|i| ((i as f64) * f).sin() as f32 * 0.3).collect::<Vec<f32>>();
        Arc::new(PreloadBuffer {
            attack_data: golf(0.031).into(),
            attack_right: Some(golf(0.037).into()),
            sample_rate: 44100,
            total_samples: totaal,
            loop_start: Some(150_000),
            loop_end: Some(170_000),
            source_path: Arc::from(std::path::Path::new("proef.wav")),
            channels: 2,
            bits_per_sample: 16,
            data_offset: 44,
            align_table: None,
            trim_start: 0,
            smpl_unity_note: None,
            smpl_pitch_fraction_cents: None,
            harm_shelf: None,
        })
    }

    fn speel(stem: &mut PlayingVoice, n: usize) -> Vec<(u32, u32)> {
        (0..n).map(|_| { let (l, r) = stem.next_sample(false); (l.to_bits(), r.to_bits()) }).collect()
    }

    /// Een stem die halverwege op de verlengde startbuffer overstapt, klinkt bit voor bit als een stem die van het
    /// begin af de lange had. Zonder overstap is er wel verschil: de korte buffer raakt op.
    #[test]
    fn overstap_verandert_geen_monster() {
        let (kort, lang) = (buffer(22_050, 176_400), buffer(66_150, 176_400));
        for uitklank in [false, true] {
            let start = |b: &Arc<PreloadBuffer>| {
                let mut v = PlayingVoice::new_from_preload(b.clone(), 1, 60, 60, 1.0, 48000);
                v.one_shot = uitklank;
                v
            };
            let mut goed = start(&lang);
            let verwacht = speel(&mut goed, 40_000);

            let mut stem = start(&kort);
            let mut uit = speel(&mut stem, 10_000);
            let voor = stem.preload_rest_frames().unwrap();
            let los = stem.upgrade_to_langer(lang.clone());
            assert!(Arc::ptr_eq(&los, &kort));
            assert!(stem.preload_rest_frames().unwrap() > voor + 47_000.0);
            uit.extend(speel(&mut stem, 30_000));
            assert!(uit == verwacht);

            let mut zonder = start(&kort);
            assert!(speel(&mut zonder, 40_000) != verwacht);
        }
    }

    /// Een kortere buffer, of een met een ander begin, wordt niet overgenomen.
    #[test]
    fn verkeerde_buffer_wordt_geweigerd() {
        let (kort, lang) = (buffer(22_050, 176_400), buffer(66_150, 176_400));
        let mut stem = PlayingVoice::new_from_preload(lang.clone(), 1, 60, 60, 1.0, 48000);
        assert!(Arc::ptr_eq(&stem.upgrade_to_langer(kort.clone()), &kort));
        let mut ander = Arc::try_unwrap(buffer(88_200, 176_400)).unwrap_or_else(|_| unreachable!());
        ander.trim_start = 5;
        let ander = Arc::new(ander);
        assert!(Arc::ptr_eq(&stem.upgrade_to_langer(ander.clone()), &ander));
    }

    /// Een lopende staart-decay die door de korte buffer was versneld, krijgt zijn eigen tempo terug.
    #[test]
    fn staart_krijgt_zijn_tempo_terug() {
        let (kort, lang) = (buffer(22_050, 176_400), buffer(110_250, 176_400));
        let mut stem = PlayingVoice::new_from_preload(kort, 1, 60, 60, 1.0, 44100);
        speel(&mut stem, 1000);
        stem.releasing = true;
        stem.target_envelope = 0.0;
        stem.decay_end_age = Some(1000 + 66_150);
        stem.envelope_speed = 1.0 / 66_150.0;
        stem.clamp_release_to_buffer();
        let versneld = stem.envelope_speed;
        let _ = stem.upgrade_to_langer(lang);
        assert!(stem.envelope_speed < versneld * 0.5);
        assert!((stem.envelope_speed - 1.0 / 66_150.0).abs() < 1e-7);
    }
}
