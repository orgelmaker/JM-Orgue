//! Tauri commands - API between frontend and backend

use std::path::{Path, PathBuf};
use tauri::State;
use serde::{Serialize, Deserialize};
use tracing::{info, warn};

use crate::audio::AudioCommand;
use crate::state::AppState;
use crate::library::{self, OrganLibraryEntry, OrganSettings, PresetBindingSaved, SwellBindingSaved, CrescendoBindingSaved, DivisionTremulantSaved, MidiMappingSaved, PresetData};
use vpo_sampler::{OrganDefinition, clean_stop_name, strip_pitch_from_name, voetmaat_uit_naam, kale_voetmaat_achteraan, alleen_voetmaat, zonder_vastgeplakte_voetmaat,
                  gedeeld_voorvoegsel, strip_voorvoegsel, clean_division_name,
                  splits_koren, Koren};

// App action IDs are not MIDI bytes. Separate namespaces let large projects
// retain their stable register IDs without colliding with setzer/functions,
// couplers, or shortcut pistons. Legacy small-organ values remain unchanged.
const PROJECT_STOP_ACTION_BASE: u32 = 65_536;
const EXTENDED_COUPLER_ACTION_BASE: u32 = 262_144;

pub(crate) fn project_stop_action(stop_id: u32) -> u32 {
    PROJECT_STOP_ACTION_BASE + stop_id
}

pub(crate) fn assign_project_coupler_actions(couplers: &mut [CouplerDto]) {
    for (index, coupler) in couplers.iter_mut().enumerate() {
        coupler.midi_action_code = EXTENDED_COUPLER_ACTION_BASE + index as u32;
    }
}

fn coupler_action(ordinal: u32) -> u32 {
    if ordinal < 50 { 100 + ordinal } else { EXTENDED_COUPLER_ACTION_BASE + ordinal }
}

fn next_coupler_action(previous: u32) -> u32 {
    if previous < 149 || previous >= EXTENDED_COUPLER_ACTION_BASE {
        previous.saturating_add(1)
    } else { EXTENDED_COUPLER_ACTION_BASE }
}

/// Audio device info for frontend
#[derive(Debug, Serialize)]
pub struct AudioDeviceDto {
    pub name: String,
    pub is_default: bool,
    pub sample_rates: Vec<u32>,
    pub channels: Vec<u16>,
}

/// MIDI device info for frontend
#[derive(Debug, Serialize)]
pub struct MidiDeviceDto {
    pub name: String,
    pub is_input: bool,
    pub is_output: bool,
    /// True if device name suggests Bluetooth/BLE MIDI
    pub is_bluetooth: bool,
}

/// Detect Bluetooth/BLE MIDI devices by name patterns
fn is_bluetooth_midi(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("bluetooth") ||
    lower.contains("ble") ||
    lower.contains("bt-") ||
    lower.contains("bt midi") ||
    lower.contains("esp32") ||
    lower.contains("widi") ||
    lower.contains("midiair") ||
    lower.contains("cme") ||
    lower.contains("yamaha md-bt") ||
    lower.contains("mi.1")
}

/// MIDI channel mapping for frontend
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct MidiMappingDto {
    pub division: String,
    pub channel: Option<u8>,
    pub transpose: i8,
    pub first_midi_note: Option<u8>,
    pub last_midi_note: Option<u8>,
    pub short_octave: bool,
}

/// Coupler info for frontend
#[derive(Debug, Clone, Serialize)]
pub struct CouplerDto {
    pub id: String,
    pub name: String,
    pub source_division: String,
    pub destination_division: String,
    pub active: bool,
    pub display_in_division: String,
    pub midi_action_code: u32,
    /// "unison", "super", "sub", "ta" (tongwerken af)
    pub coupler_type: String,
    /// Pitch offset in semitones: 0=unison, +12=super, -12=sub
    pub pitch_offset: i32,
    /// Koppel met een bijzondere werking uit de sampleset: GrandOrgue
    /// UnisonOff, of CouplerType Melody/Bass. In de DTO heten die gewoon
    /// "unison"; het crescendovoorstel (0.7.67) mag ze nooit aanzetten (een
    /// Unison Off zet het klavier stil).
    #[serde(skip_serializing)]
    pub speciaal: bool,
    /// Mag dit koppel in een transitieve keten worden opgenomen? GrandOrgue
    /// koppelt door (Sw→Gt + Gt→Ped ⇒ Sw klinkt mee op pedaal), Hauptwerk
    /// Custom Organ (CODM) doet dat volgens de gids niet.
    #[serde(skip_serializing)]
    pub cascade_toegestaan: bool,
    /// Pizzicatokoppel: duur van de korte aanslag in ms; 0 bij elk ander koppel.
    pub puls_ms: u16,
}

/// Schakelaargedrag uit de definitie (CODM): wat niet in een combinatie hoort,
/// wat na het laden aan staat en welke pistons een object bedienen. `None` bij
/// orgels zonder zulke bepalingen (alle GrandOrgue- en gewone Hauptwerk-sets).
#[derive(Debug, Clone, Serialize, Default)]
pub struct SchakelaarsDto {
    /// Stop-id's (DTO-id) die NIET in een combinatie (setzer) worden opgenomen.
    pub stops_buiten_combinatie: Vec<String>,
    pub koppels_buiten_combinatie: Vec<String>,
    /// Registers/koppels die na het eerste laden van dit orgel aan staan.
    pub stops_standaard_aan: Vec<String>,
    pub koppels_standaard_aan: Vec<String>,
    pub pistons: Vec<PistonDto>,
}

/// Een shortcutpiston: tweede bediening van een bestaand register of koppel.
#[derive(Debug, Clone, Serialize)]
pub struct PistonDto {
    pub index: usize,
    pub naam: String,
    pub label: String,
    /// "stop", "koppel" of "tremulant".
    pub doel: String,
    pub doel_id: String,
    /// true = alleen aan zolang de piston ingedrukt is; false = omschakelen.
    pub vasthouden: bool,
    /// MIDI-actiecode zodat de piston inleerbaar is als eigen bediening naast de
    /// register-/koppelknop. Geldig > 0; 0 = geen code toegekend.
    pub midi_action_code: u32,
}

/// Organ info for frontend
#[derive(Debug, Clone, Serialize)]
pub struct OrganInfoDto {
    pub id: String,
    pub name: String,
    pub builder: String,
    pub location: String,
    pub year: Option<String>,
    pub stop_count: usize,
    pub divisions: Vec<DivisionDto>,
    pub couplers: Option<Vec<CouplerDto>>,
    /// Hertemperen: aantal speelbare pijpen met een plausibele gemeten
    /// toonhoogte (smpl-chunk/ODF/HW) — 0 bij JM-Rec/eigen sets.
    #[serde(default)]
    pub retune_pipes: usize,
    /// Totaal aantal speelbare pijp-keys (exclusief release-keys).
    #[serde(default)]
    pub retune_total: usize,
    /// Microfoonperspectieven van dit orgel (0.7.38); leeg = één perspectief.
    #[serde(default)]
    pub perspectives: Vec<PerspectiveDto>,
    /// Aantal registers met ≥1 echte extra rank (laag zonder perspectief,
    /// bv. mixtuurkoren) — die klinken altijd volledig.
    #[serde(default)]
    pub layered_stops: usize,
    /// Aantal pijpen met een RELEASE-opname. Een release is de uitklank van de
    /// pijp ín de ruimte: staat die erin, dan heeft de sampleset de akoestiek
    /// van de kerk zelf al meegenomen ("nat"). De frontend zet daar geen
    /// kunstmatige galm overheen (zie de nagalm-instellingen).
    #[serde(default)]
    pub release_pipes: usize,
    /// Doorlopende achtergrondgeluiden (0.7.96): orgelmotor, blaasbalg en
    /// ruimtegeluid uit de sampleset. In deze versie alleen inventarisatie
    /// voor de UI; het continu afspelen (met motor-knop en volumeschuif)
    /// komt in 0.7.97. Hauptwerk-sets (met pijpen op switches i.p.v. stops)
    /// vullen deze lijst nog niet; GrandOrgue-sets wel.
    #[serde(default)]
    pub background_sounds: Vec<BackgroundSoundDto>,
    /// Aantal toetsen met een opgenomen toetsklik (0.8.1): 0 = de set heeft
    /// geen toetsmechaniek, dan verbergt de UI het vinkje.
    #[serde(default)]
    pub key_click_count: usize,
    /// Aantal registers met een opgenomen registerklik (0.8.94); 0 = de UI
    /// verbergt de schuif en de uitgangsrij voor registerklikken.
    #[serde(default)]
    pub stop_click_count: usize,
    /// Akoestische configuratie (0.8.92); None = het orgel heeft er geen.
    #[serde(default)]
    pub acoustics: Option<crate::acoustics::AcousticsSummaryDto>,
    /// Schakelaargedrag uit de definitie (0.9.42); None = geen bepalingen.
    #[serde(default)]
    pub schakelaars: Option<SchakelaarsDto>,
}

/// DTO voor één doorlopend achtergrondgeluid uit de sampleset (0.7.96).
#[derive(Debug, Clone, Serialize)]
pub struct BackgroundSoundDto {
    /// "blower" (motor/blaasbalg) of "ambient" (ruimtegeluid).
    pub kind: String,
    /// Mensvriendelijke naam uit de orgeldefinitie.
    pub name: String,
    /// Tremulantruis (0.8.5): de divisie waarvan de tremulant deze ruis
    /// bedient; None = volgt elke tremulant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub division: Option<String>,
}

/// Microfoonperspectief voor de frontend (Orgel-Instellingen → Perspectieven).
#[derive(Debug, Clone, Serialize)]
pub struct PerspectiveDto {
    pub name: String,
    /// Gewenst: laden bij de volgende (her)load.
    pub enabled: bool,
    pub gain_db: f32,
    /// Nu daadwerkelijk geladen.
    pub loaded: bool,
    pub pipe_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DivisionDto {
    pub name: String,
    pub display_name: String,
    pub stops: Vec<StopDto>,
    /// True when the source organ defines a tremulant for this division (ODF
    /// tremulant ref or trem sample folders). The UI uses it to make the
    /// LFO-tremulant available by default so the tremulant isn't "missing".
    #[serde(default)]
    pub has_tremulant: bool,
    /// Soort tremulant van deze divisie, voor de UI-default van de synth-LFO:
    /// `"wave"` = de sampleset heeft echte tremulant-OPNAMEN (GrandOrgue
    /// `TremulantType=Wave`), `"samples"` = trem-opnamen zonder ODF-tremulant
    /// (Hauptwerk "tremmed"-laag, JM-Rec `_trem`-map), `"synth"` = alleen een
    /// ODF-tremulant met LFO-parameters. `None` = geen tremulant.
    #[serde(default)]
    pub tremulant_kind: Option<String>,
    /// True when this division sits in a swell box (GrandOrgue Enclosure). The UI
    /// enables the swell box (expression) for it by default.
    #[serde(default)]
    pub has_swell: bool,
    /// Het pedaal (0.7.67). GrandOrgue/Hauptwerk: manuaal 0; eigen sets: de
    /// naam. Vervangt de naamregel bij het maken van koppels en is nodig voor
    /// het crescendovoorstel.
    #[serde(default)]
    pub is_pedal: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StopDto {
    pub id: String,
    pub name: String,
    pub pitch: String,
    pub drawn: bool,
    /// Registergroep voor de registertinten (0.7.69): "grond", "vul", "tong"
    /// of "overig" (koppel, tremulant, effect, percussie).
    pub groep: &'static str,
    /// Pijpfamilie ("principaal", "fluit", "gedekt", "strijker", "mixtuur",
    /// "tongwerk") voor de sorteerlijst en de afstandsbediening.
    pub familie: &'static str,
    /// Whether this stop has tremulant samples available
    pub has_tremulant: bool,
    /// MIDI action code for this stop (for MIDI learn, 150+)
    pub midi_action_code: u32,
    /// Internal stop ID (numeric) for audio lookup
    pub internal_stop_id: u32,
    /// First MIDI note this stop responds to
    pub first_midi_note: u8,
    /// Last MIDI note this stop responds to
    pub last_midi_note: u8,
    /// Whether this is a reed (tongwerk) stop — for T.A. coupler
    #[serde(skip_serializing)]
    pub is_reed: bool,
    /// Aantal koren van een mengwerk (0.7.66), uit de naam of het
    /// JM-Rec-manifest. De UI zet het per taal onder de naam ("4 st.",
    /// "4fach", "IV"); `pitch` blijft alleen de voetmaat, want die wordt op
    /// meerdere plekken als getal gelezen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub koren: Option<Koren>,
    /// Hoort tot de mengwerkfamilie (Mixtuur, Scherp, Cornet …), ook als het
    /// aantal koren onbekend is. De UI sorteert zo'n register zonder voetmaat
    /// hoog en toont in de platte stand alleen het aantal; een register dat
    /// geen mengwerk is maar wel "2 st." in de naam heeft, houdt zijn voetmaat.
    #[serde(default)]
    pub mengwerk: bool,
    /// Voetmaat uit de set voor het windmodel, los van wat er onder de knop
    /// staat: bij een mengwerk met alleen een aantal is `pitch` leeg, maar het
    /// windverbruik hangt wel van de voetmaat af.
    #[serde(skip_serializing)]
    pub wind_voet: f32,
    /// GrandOrgue Percussive=Y (klok, Zimbelstern …): nooit in een
    /// crescendovoorstel (0.7.67).
    #[serde(skip_serializing)]
    pub percussief: bool,
    /// Doorlopend klavier (0.9.12): laagste toets tot waar dit register ónder
    /// zijn laagste pijp mag worden doorgetrokken. 0 = vrij; een discanthelft
    /// krijgt haar eigen eerste toets (daar begint de bashelft). Gezet door
    /// `state::markeer_registerhelften`; intern.
    #[serde(skip_serializing)]
    pub doorloop_onder: u8,
    /// … en de hoogste toets bóven zijn hoogste pijp. 127 = vrij; een bashelft
    /// krijgt de toets vlak onder haar discanthelft.
    #[serde(skip_serializing)]
    pub doorloop_boven: u8,
}

/// Division volume info for frontend
#[derive(Debug, Clone, Serialize)]
pub struct DivisionVolumeDto {
    pub division: String,
    pub volume: f32,
}

/// Swell binding info for frontend
#[derive(Debug, Clone, Serialize)]
pub struct SwellBindingDto {
    pub division: String,
    pub channel: u8,
    pub cc_num: u8,
    pub min_val: u8,
    pub max_val: u8,
    pub invert: bool,
}

/// Application status
#[derive(Debug, Serialize)]
pub struct StatusDto {
    pub audio_running: bool,
    pub midi_connected: bool,
    pub organ_loaded: bool,
    pub voice_count: usize,
    pub peak_left: f32,
    pub peak_right: f32,
    pub sample_rate: u32,
    /// Actual audio host/driver in use (e.g. "WASAPI", "ASIO")
    pub audio_host: String,
    /// Actual audio output device in use
    pub audio_device: String,
    /// Actual buffer size in frames (0 = driver default)
    pub buffer_frames: u32,
    /// Actual number of output channels of the open stream
    pub channels: u16,
    /// Ingestelde polyfonie-kap (max. gelijktijdige stemmen).
    pub polyphony: usize,
    /// Belasting van de render-thread (0..1+, EMA) en piek.
    pub render_load: f32,
    pub render_peak: f32,
    /// Aantal callbacks dat sinds het starten van de stream over 80 % van zijn
    /// buffertijd ging (cumulatief). Loopt deze op tijdens een crescendo-sweep,
    /// dan is de buffer te klein voor het werk per trapwissel.
    pub render_overloads: u64,
    /// De dynamische ontlasting (0.9.30) schakelde in de laatste twee seconden
    /// over op lichte (lineaire) interpolatie; voor de melding in de statusbalk.
    pub licht_interp_actief: bool,
    /// Gedropte realtime audio-commando's (volle queue) — sluit een volle
    /// commandowachtrij uit als oorzaak van haperen/ontbrekende noten.
    pub rt_drops: u64,
    /// Stereo-samples als twee kanalen laden (instelling).
    pub stereo_samples: bool,
    /// Automatisch MIDI-archief legt op dit moment een take vast.
    pub midi_archiving: bool,
    /// Uitgangscorrectie (0.7.78): aan voor de actieve profielsoort, en de
    /// presetnaam — voor de EQ-badge op de profielknop.
    pub output_eq_enabled: bool,
    pub output_eq_name: Option<String>,
    /// Audio-uitgang definitief (uitgestelde ASIO-wissel afgerond of niet
    /// nodig); de frontend wacht hierop met het autoladen van het laatste orgel.
    pub audio_ready: bool,
    /// Naam van de ASIO-driver die in deze sessie niet meer kan starten; de UI
    /// toont dan de balk met de herstart-knop. None = geen advies.
    pub asio_restart_advice: Option<String>,
    /// Interne orgel-herladingen sinds de start (ASIO-wissel, noodherstel).
    pub backend_reloads: u32,
    /// Werkelijke framegrootte van de laatste audio-callback (ook wanneer de
    /// driver zijn eigen buffer aanhoudt en buffer_frames 0 is).
    pub render_frames: u32,
    /// Welk deel van de rendertijd het mengen van de stemmen is (0..1). Dat is
    /// precies het werk dat over de rekenkernen verdeeld wordt; de rest (wind,
    /// tremulant, zwelkast, galm, EQ, limiter) blijft op één kern.
    pub mix_voice_load: f32,
}

// ============ Commands ============

/// Polyfonie-kap instellen (256..=4096), direct actief én opgeslagen in de
/// audio-voorkeuren. Hoger = meer CPU op de (ene) render-kern; de status
/// toont de belasting zodat de gebruiker onder ~80% kan blijven.
#[tauri::command]
pub fn set_polyphony(state: State<AppState>, voices: u32) -> Result<usize, String> {
    let n = (voices as usize).clamp(crate::audio::MIN_LIVE_VOICES, crate::audio::MAX_LIVE_VOICES);
    crate::audio::set_polyphony_target(n);
    crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| prefs.polyphony = Some(n as u32));
    info!("Polyfonie-kap ingesteld op {} stemmen", n);
    Ok(n)
}

/// Stand van één windgroep (balg) voor de meter in de instellingen.
#[derive(Debug, Clone, Serialize)]
pub struct WindGroupStatusDto {
    /// Groep-index (0-based).
    pub group: u8,
    /// Balgdruk nu, als fractie van de volle druk.
    pub pressure: f32,
    /// Klinkende pijpen op deze groep.
    pub voices: u32,
    /// Gewogen windverbruik (8'-C-eenheden; een 16'-C is 4, een 2'-c''' 0,03).
    pub verbruik: f32,
    /// Toonhoogteverschil van de referentiepijp (8'-prestant c') in cent.
    pub cents: f32,
}

/// Stand van één lade (divisie): de snelle laag, met de vastgehouden dip.
#[derive(Debug, Clone, Serialize)]
pub struct WindDivisionStatusDto {
    pub division: u8,
    /// Druk op de lade nu (balg × lade), fractie.
    pub pressure: f32,
    /// Laagste druk van de laatste ~0,3 s, zodat een schrik van 50-150 ms
    /// ook op het scherm te zien is.
    pub dip: f32,
    /// Wat die druk doet met een prestant 8' c', een fluit c''' en een
    /// tongwerk, in cent.
    pub cents_prestant: f32,
    pub cents_fluit: f32,
    pub cents_tongwerk: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct WindStatusDto {
    pub groups: Vec<WindGroupStatusDto>,
    pub divisions: Vec<WindDivisionStatusDto>,
}

/// Live winddruk per groep en per lade. Antwoordt op "werkt het windmodel
/// eigenlijk wel?": zolang je speelt is hier te zien hoe ver balg en lade
/// inzakken en wat dat per pijpfamilie in cent scheelt. Alleen opgevraagd
/// zolang het instellingenscherm open staat.
#[tauri::command]
pub fn get_wind_status(state: State<AppState>) -> WindStatusDto {
    let drukken = crate::audio::wind_drukken();
    let stemmen = crate::audio::wind_stemmen();
    let verbruik = crate::audio::wind_verbruik();
    let laden = crate::audio::wind_laden();
    let dips = crate::audio::wind_dips();
    let n_div = state.loaded_organ_info.read().as_ref().map(|o| o.divisions.len()).unwrap_or(0).min(32);
    let toewijzing = state.division_wind_groups.read().clone();
    let cents = vpo_audio::WIND_CENTS_PER_EENHEID;
    let groups = (0..8usize)
        .map(|g| {
            let p = drukken.get(g).copied().unwrap_or(1.0);
            WindGroupStatusDto {
                group: g as u8,
                pressure: p,
                voices: stemmen.get(g).copied().unwrap_or(0),
                verbruik: verbruik.get(g).copied().unwrap_or(0.0),
                cents: (p - 1.0) * cents,
            }
        })
        .collect();
    let divisions = (0..n_div)
        .map(|d| {
            let g = toewijzing.get(d).copied().unwrap_or(d as u8) as usize;
            let balg = drukken.get(g).copied().unwrap_or(1.0);
            let p = balg * laden.get(d).copied().unwrap_or(1.0);
            let dip = balg * dips.get(d).copied().unwrap_or(1.0);
            WindDivisionStatusDto {
                division: d as u8,
                pressure: p,
                dip,
                cents_prestant: (p - 1.0) * cents,
                cents_fluit: (p - 1.0) * cents * 1.75,
                cents_tongwerk: 0.0,
            }
        })
        .collect();
    WindStatusDto { groups, divisions }
}

/// Hoeveel rekenkernen de mengloop gebruikt (0.7.49). 1 = alles op de
/// audiothread, zoals vóór deze versie. Meer kernen verdelen het stemwerk —
/// dat is 97 % van de rendertijd bij veel klinkende pijpen.
///
/// De pool wordt hier herbouwd (buiten de audiothread) en de keuze wordt per
/// pc bewaard, niet per orgel.
#[tauri::command]
pub fn set_mix_cores(state: State<AppState>, cores: u32) -> Result<usize, String> {
    let n = (cores as usize).clamp(1, crate::audio::MAX_MENG_STUKKEN);
    crate::audio::set_meng_stukken(n);
    crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| prefs.mix_cores = Some(n as u32));
    Ok(n)
}

/// Stand van zaken voor de instelling: gekozen kernen, wat deze pc heeft, en
/// wat de app zou aanraden.
#[derive(Debug, Clone, Serialize)]
pub struct MixCoresDto {
    /// Nu in gebruik.
    pub cores: usize,
    /// Fysieke rekenkernen van deze pc.
    pub physical: usize,
    /// Hoogste keuze die de app aanbiedt.
    pub max: usize,
    /// Wat de app zelf zou kiezen.
    pub recommended: usize,
    /// Realtime-prioriteit van de mengwerkers (D2): de instelling en wat het
    /// besturingssysteem ervan terechtbracht.
    pub realtime: crate::rt_prioriteit::RtStatus,
}

#[tauri::command]
pub fn get_mix_cores() -> MixCoresDto {
    MixCoresDto {
        cores: crate::audio::meng_stukken(),
        physical: crate::mengpool::fysieke_kernen(),
        max: crate::audio::MAX_MENG_STUKKEN,
        recommended: crate::mengpool::aanbevolen_kernen(),
        realtime: crate::rt_prioriteit::status(),
    }
}

/// Realtime-prioriteit voor de mengwerkers aan of uit (D2). Aan = de klasse
/// van het platform (Windows MMCSS, Linux SCHED_FIFO, macOS time-constraint);
/// uit = normale prioriteit. Elke werker zet dit bij zijn start, dus de pool
/// wordt hier (buiten de audiothread) opnieuw gebouwd. Per pc bewaard.
#[tauri::command]
pub fn set_realtime_prioriteit(state: State<AppState>, on: bool) -> Result<MixCoresDto, String> {
    crate::rt_prioriteit::zet_aan(on);
    crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| prefs.realtime_prioriteit = Some(on));
    crate::audio::herbouw_mengpool();
    info!("Realtime-prioriteit van de mengwerkers: {}", if on { "aan" } else { "uit" });
    // De werkers hebben hun klasse hooguit een paar milliseconden na hun start
    // gezet; even wachten zodat het antwoord de nieuwe stand toont.
    std::thread::sleep(std::time::Duration::from_millis(50));
    Ok(get_mix_cores())
}

/// Luidspreker-testsignaal op één uitgangskanaal (0.7.47). `channel = None`
/// zet hem uit. `kind`: 0 = roze ruis, 1 = sinus 440 Hz. `level_db` is het
/// piekniveau t.o.v. volle schaal (-60..0 dB; standaard -20 dB, luid genoeg om
/// te horen en zacht genoeg om niet te schrikken).
///
/// Waarom: wie zes of acht kanalen aansluit weet daarna nog niet welke stekker
/// in welke kast zit. Dit stuurt geluid naar precies één uitgang.
#[tauri::command]
pub fn set_output_test_signal(channel: Option<u8>, kind: Option<u8>, level_db: Option<f32>, freq: Option<f32>) -> Result<(), String> {
    match channel {
        Some(ch) => {
            let db = level_db.unwrap_or(-20.0).clamp(-60.0, 0.0);
            let gain = 10f32.powf(db / 20.0);
            // Soort 2 (0.7.78): sinus op `freq` dóór de EQ-keten.
            if let Some(f) = freq { crate::audio::set_test_signal_freq(f); }
            crate::audio::set_test_signal(Some(ch), kind.unwrap_or(0), gain);
            info!("Testsignaal AAN op kanaal {} ({}, {:.0} dB)", ch + 1,
                if kind.unwrap_or(0) == 1 { "sinus 440 Hz" } else { "roze ruis" }, db);
        }
        None => {
            crate::audio::set_test_signal(None, 0, 0.0);
            info!("Testsignaal uit");
        }
    }
    Ok(())
}

/// Stereo-samples als twee kanalen laden (aan) of naar mono mengen (uit).
/// Geldt voor het volgende (her)laden van een orgel.
#[tauri::command]
pub fn set_stereo_samples(state: State<AppState>, on: bool) -> Result<(), String> {
    vpo_sampler::set_stereo_loading(on);
    crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| prefs.stereo_samples = Some(on));
    info!("Stereo-samples laden: {}", if on { "aan" } else { "uit (mono-mix)" });
    Ok(())
}

/// Gedrag van de set voor het geladen orgel (E1 niveaus, D3 overgangen, F7
/// koppelketen): bestaande orgels houden het oude gedrag, nieuwe orgels hebben
/// het standaard aan, en wat de gebruiker koos wordt per orgel bewaard.
#[tauri::command]
pub fn get_orgel_vlaggen(state: State<AppState>) -> crate::orgelvlaggen::OrgelVlaggen {
    *state.orgel_vlaggen.read()
}

/// Het voorstel voor de zwelkast uit de waarden van de set, per divisie (E5). Leeg als
/// de set geen bruikbare waarden geeft.
#[tauri::command]
pub fn get_zwelkast_voorstel(state: State<AppState>) -> Vec<crate::zwelkast_set::ZwelkastVoorstel> {
    state.zwelkast_voorstel.read().clone()
}

/// Zet één vlag (`niveaus_van_set`, `overgangen_van_set`, `koppels_volgen_set`,
/// `staart_afkap`, `zwelkast_van_set`, `koppels_klavier`, `windwerk_van_set`, `tremulant_golf_van_set`, `galm_stereo`, `natuurlijke_uitklank`, `schakelgeluiden_van_set` of `ruimte_van_set`)
/// voor het geladen orgel. De importers lezen ze bij het laden, dus de wijziging
/// werkt na een herlaad; de natuurlijke uitklank werkt meteen. Wordt meteen in de opgeslagen instellingen van het orgel
/// gezet als die al bestaan; een orgel zonder opgeslagen instellingen bewaart ze
/// bij de eerstvolgende gewone opslag (we maken hier geen instellingen aan: dat
/// zou het orgel ten onrechte als "bestaand" laten tellen).
#[tauri::command]
pub fn set_orgel_vlag(state: State<AppState>, naam: String, aan: bool) -> Result<crate::orgelvlaggen::OrgelVlaggen, String> {
    let huidig = *state.orgel_vlaggen.read();
    let nieuw = huidig.met(&naam, aan).ok_or_else(|| format!("Onbekende vlag: {}", naam))?;
    *state.orgel_vlaggen.write() = nieuw;
    crate::audio::zet_natuurlijke_uitklank(nieuw.natuurlijke_uitklank);
    if let Some(id) = state.current_organ_id.read().clone() {
        let bewaard = {
            let mut lib = state.organ_library.write();
            match settings_library_key(&id).and_then(|key| lib.settings.get_mut(&key)) {
                Some(s) => { nieuw.schrijf_in(s); true }
                None => false,
            }
        };
        if bewaard {
            state.save_library();
        }
    }
    info!("Gedrag van de set ({}): {}", naam, if aan { "aan" } else { "uit" });
    Ok(nieuw)
}

/// Drempel in dBFS waaronder de staart van een release-sample wordt afgekapt
/// (D7), voor orgels waarvoor dat aan staat. Standaard −90.
#[tauri::command]
pub fn get_staart_drempel() -> f32 { vpo_sampler::staart_drempel() }

/// Zet die drempel (geklemd op −120…−60 dBFS) en bewaar hem. Werkt bij het
/// opnieuw laden van het orgel, net als de vlag zelf.
#[tauri::command]
pub fn set_staart_drempel(state: State<AppState>, db: f32) -> f32 {
    vpo_sampler::set_staart_drempel(db);
    let gekozen = vpo_sampler::staart_drempel();
    crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| prefs.staart_drempel_db = Some(gekozen));
    info!("Drempel voor het afkappen van stille staarten: {} dBFS", gekozen);
    gekozen
}

/// Startbuffer per opname in ms (0.8.92); actief bij de volgende orgel-load.
#[tauri::command]
pub fn get_preload_ms() -> u32 { crate::audio::preload_ms() }

/// Map van de schijfcache (C2 fase 2): de cachemap van het systeem (Windows: AppData\Local), niet de zwervende
/// gegevensmap, want de cache kan groot worden.
pub fn schijfcache_map(app_data_dir: &std::path::Path) -> std::path::PathBuf {
    dirs::cache_dir()
        .map(|d| d.join("nl.jm-orgue.app"))
        .unwrap_or_else(|| app_data_dir.to_path_buf())
        .join("samplecache")
}

/// Standaard: aan, maximum 20 GB (besluit 11-11-2026).
pub fn pas_schijfcache_toe(app_data_dir: &std::path::Path, prefs: &crate::state::AudioPrefs) {
    let max_gb = prefs.schijfcache_max_gb.unwrap_or(20).clamp(1, 1000) as u64;
    vpo_sampler::schijfcache::stel_in(schijfcache_map(app_data_dir), prefs.schijfcache.unwrap_or(true), max_gb << 30);
}

#[derive(serde::Serialize)]
pub struct SchijfcacheInfo {
    pub aan: bool,
    pub max_gb: u32,
    pub bytes: u64,
    pub bestanden: usize,
    pub map: String,
}

fn schijfcache_info_van(app_data_dir: &std::path::Path) -> SchijfcacheInfo {
    let prefs = crate::state::load_audio_prefs(app_data_dir);
    let (bytes, bestanden) = vpo_sampler::schijfcache::tel();
    SchijfcacheInfo {
        aan: prefs.schijfcache.unwrap_or(true),
        max_gb: prefs.schijfcache_max_gb.unwrap_or(20),
        bytes,
        bestanden,
        map: schijfcache_map(app_data_dir).display().to_string(),
    }
}

/// Stand en grootte van de schijfcache, voor Instellingen.
#[tauri::command]
pub fn get_schijfcache(state: State<AppState>) -> SchijfcacheInfo {
    schijfcache_info_van(&state.app_data_dir)
}

/// Schijfcache aan/uit en het maximum zetten; wordt bewaard in de audio-voorkeuren.
#[tauri::command]
pub fn set_schijfcache(state: State<AppState>, aan: bool, max_gb: u32) -> SchijfcacheInfo {
    let (prefs, ()) = crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| {
        prefs.schijfcache = Some(aan);
        prefs.schijfcache_max_gb = Some(max_gb.clamp(1, 1000));
    });
    pas_schijfcache_toe(&state.app_data_dir, &prefs);
    info!("Schijfcache: {}, maximum {} GB", if aan { "aan" } else { "uit" }, max_gb);
    schijfcache_info_van(&state.app_data_dir)
}

/// Knop Cache legen.
#[tauri::command]
pub fn schijfcache_legen(state: State<AppState>) -> SchijfcacheInfo {
    let weg = vpo_sampler::schijfcache::legen();
    info!("Schijfcache geleegd: {} bestanden", weg);
    schijfcache_info_van(&state.app_data_dir)
}

/// Hoe samples in het geheugen staan (C2): 0 = f32 zoals vroeger, 1 = 16-bit compact (standaard), 2 = ook 24-bit.
#[tauri::command]
pub fn get_sample_opslag() -> u8 { crate::audio::sample_opslag() }

/// Zet de opslag van samples (C2); geldt bij het volgende laden van een orgel. Wordt bewaard in de audio-voorkeuren.
#[tauri::command]
pub fn set_sample_opslag(state: State<AppState>, opslag: u8) -> u8 {
    crate::audio::set_sample_opslag(opslag);
    crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| prefs.sample_opslag = Some(crate::audio::sample_opslag()));
    info!("Samples in het geheugen: stand {} (actief na herladen van het orgel)", crate::audio::sample_opslag());
    crate::audio::sample_opslag()
}

/// Geheugen (bytes) dat het geladen orgel voor het begin van de opnamen vraagt bij elk van de gegeven
/// startbuffers in ms (F2), met dezelfde telling als het laden en de geheugenwaarschuwing. Leeg als er
/// geen schatting is (nog geen orgel geladen, of een samplemap).
/// Advies voor de startbuffer uit de gemeten laadtijden van volledige opnamen (C2 fase 3); None zolang er te weinig
/// gemeten is.
#[tauri::command]
pub fn get_startbuffer_advies(keuzes: Vec<u32>) -> Option<crate::audio::StartbufferAdvies> {
    crate::audio::startbuffer_advies(&keuzes)
}

#[tauri::command]
pub fn get_preload_geheugen(keuzes: Vec<u32>) -> Vec<u64> {
    preload_geheugen_voor(&keuzes, crate::geheugen::laatste_buffers())
}

/// Alle echte registers van het geladen orgel met het geheugen dat elk vooraf vraagt (F2), ook de registers die
/// bij de laatste lading zijn weggelaten, zodat ze weer aangezet kunnen worden. Het geheugen telt de opnameposities
/// die nu aan staan, bij de ingestelde startbuffer, en komt uit dezelfde telling als de schatting van het laden.
#[tauri::command]
pub fn get_register_geheugen(state: State<AppState>) -> Vec<crate::register_filter::RegisterGeheugenDto> {
    let posities: Vec<(String, bool)> = state.perspectives.read().iter().map(|p| (p.name.clone(), p.enabled)).collect();
    let label_telt = |label: &str| posities.is_empty() || posities.iter().any(|(n, aan)| *aan && n == label);
    crate::register_filter::voor_interface(&state.register_geheugen.read(), &label_telt, preload_bytes_per_buffer())
}

/// Bewaar de keuze van registers die bij het volgende laden worden overgeslagen (F2). De keuze wordt met de
/// andere instellingen van dit orgel opgeslagen en geldt na het herladen van het orgel.
#[tauri::command]
pub fn set_niet_geladen_registers(state: State<AppState>, ids: Vec<String>) -> Vec<String> {
    let schoon = crate::register_filter::schoon(ids);
    info!("Registers niet laden bij het volgende laden: {} gekozen", schoon.len());
    *state.niet_geladen_registers.write() = schoon.clone();
    schoon
}

fn preload_geheugen_voor(keuzes: &[u32], buffers: u64) -> Vec<u64> {
    if buffers == 0 {
        return Vec::new();
    }
    keuzes.iter().map(|ms| buffers * preload_bytes_per_buffer_bij(*ms)).collect()
}

#[tauri::command]
pub fn set_preload_ms(state: State<AppState>, ms: u32) -> Result<u32, String> {
    crate::audio::set_preload_ms(ms);
    crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| prefs.preload_ms = Some(crate::audio::preload_ms()));
    info!("Startbuffer per opname: {} ms (actief na herladen van het orgel)", crate::audio::preload_ms());
    Ok(crate::audio::preload_ms())
}

/// Laden in twee stappen (zie `audio::laad_tweestap`); werkt meteen, ook voor het geladen orgel.
#[tauri::command]
pub fn get_laad_tweestap() -> bool { crate::audio::laad_tweestap() }

#[tauri::command]
pub fn set_laad_tweestap(state: State<AppState>, aan: bool) -> bool {
    crate::audio::set_laad_tweestap(aan);
    crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| prefs.laad_tweestap = Some(aan));
    info!("Laden in twee stappen: {}", if aan { "aan" } else { "uit" });
    aan
}

// ============ Gestapelde ranks en microfoonperspectieven (0.7.38) ============

use crate::state::{PerspectiveRuntime, RankSummary, RankLayerSummary};
use crate::library::PerspectiveSaved;

/// Opgeslagen instellingen van een orgel: bibliotheek (exact, dan case-/
/// slash-ongevoelig — zelfde orgel, andere pad-notatie, audit 49), anders de
/// `.jm-settings.json` naast het orgel; die wordt dan in de bibliotheek
/// geïmporteerd zodat álle herstel-paden hem daarna zien (auditbevinding 17).
/// Bepaalt het gedrag van de set voor het orgel dat nu geladen wordt (E1, D3, F7,
/// D7, E5): een orgel met opgeslagen instellingen houdt het oude gedrag, een nieuw
/// orgel krijgt het standaard aan (behalve de zwelkast van de set), en een eigen keuze
/// wint (zie `orgelvlaggen.rs`). Zet de proces-brede schakelaars van de importers en
/// de laadthreads en bewaart de vlaggen in de staat voor dit orgel.
///
/// Dit moet bij ÉLKE orgellading gebeuren, ook bij een samplemap: anders houdt de staat
/// de vlaggen van het vorige orgel en komen die bij het opslaan in de instellingen van
/// het nieuwe terecht.
fn zet_orgelvlaggen_voor(state: &AppState, path: &str) {
    let forceer = state.vlag_overrides.read().get(&crate::library::pad_sleutel(path)).copied();
    let vlaggen = crate::orgelvlaggen::OrgelVlaggen::bepaal(saved_settings_for(state, path).as_ref(), forceer);
    vlaggen.zet_importers();
    *state.orgel_vlaggen.write() = vlaggen;
    crate::audio::zet_natuurlijke_uitklank(vlaggen.natuurlijke_uitklank);
    info!(
        "Gedrag van de set voor dit orgel: {}{}",
        vlaggen.logregel(),
        if forceer.is_some() { " (geforceerd)" } else { "" },
    );
}

/// Grootste instellingenbestand dat de app inleest. Echte bestanden zijn tientallen
/// kilobytes; een `.jm-settings.json` kan uit een gedownloade set komen en een
/// geïmporteerd bestand van overal, dus zonder grens kon een gigantisch bestand
/// het geheugen vullen. Het formaat zelf is al getypeerd (serde), en er staan geen
/// bestandspaden in de instellingen.
const MAX_INSTELLINGEN_BYTES: u64 = 8 * 1024 * 1024;

/// Leest een instellingenbestand, mits het een gewoon bestand is en niet groter
/// dan `MAX_INSTELLINGEN_BYTES`.
fn lees_instellingenbestand(pad: &Path) -> Result<String, String> {
    lees_beperkt(pad, MAX_INSTELLINGEN_BYTES)
}

fn lees_beperkt(pad: &Path, max: u64) -> Result<String, String> {
    let meta = std::fs::metadata(pad).map_err(|e| format!("Kan niet lezen: {}", e))?;
    if !meta.is_file() {
        return Err("Dit is geen bestand".to_string());
    }
    if meta.len() > max {
        return Err(format!(
            "Instellingenbestand is te groot ({} MB, het maximum is {} MB)",
            meta.len() / 1_000_000, max / 1_000_000
        ));
    }
    std::fs::read_to_string(pad).map_err(|e| format!("Kan niet lezen: {}", e))
}

/// A project's settings belong to its validated UUID, never its current path.
/// This deliberately does not fall back to old path-keyed project settings:
/// another project at the same filename must not inherit those settings.
fn project_settings_key(organ_id: &str) -> Option<String> {
    if !organ_id.to_lowercase().ends_with(".jmorgan") { return None; }
    let project = crate::organ_project::load_project(organ_id).ok()?;
    Some(format!("jm-project:{}", project.id.to_ascii_lowercase()))
}

fn settings_library_key(organ_id: &str) -> Option<String> {
    if organ_id.to_lowercase().ends_with(".jmorgan") {
        project_settings_key(organ_id)
    } else {
        Some(organ_id.to_owned())
    }
}

fn instellingen_in_bibliotheek<'a>(lib: &'a library::OrganLibrary, organ_id: &str) -> Option<&'a OrganSettings> {
    let key = settings_library_key(organ_id)?;
    lib.settings.get(&key).or_else(|| {
        if organ_id.to_lowercase().ends_with(".jmorgan") { return None; }
        let want = crate::library::pad_sleutel(organ_id);
        lib.settings.iter()
            .find(|(k, _)| crate::library::pad_sleutel(k) == want)
            .map(|(_, v)| v)
    })
}

pub(crate) fn instellingen_uit_bibliotheek(state: &AppState, organ_id: &str) -> Option<OrganSettings> {
    instellingen_in_bibliotheek(&state.organ_library.read(), organ_id).cloned()
}

fn saved_settings_for(state: &AppState, organ_id: &str) -> Option<OrganSettings> {
    let from_lib = instellingen_uit_bibliotheek(state, organ_id);
    if from_lib.is_some() {
        return from_lib;
    }
    let from_file = lees_eigen_zijbestand(organ_id).ok()??;
    info!("Instellingen geïmporteerd uit het eigen zijbestand (geen bibliotheek-entry)");
    // 0.8.91: een orgel dat (opnieuw) in de bibliotheek komt met alleen een
    // zijbestand zonder wizard-vlag geldt als nieuw → de instelwizard
    // aanbieden, met de geïmporteerde waarden al ingevuld. Zonder dit bleef
    // de wizard uit na "uit bibliotheek verwijderen" en opnieuw laden.
    if from_file.setup_wizard_done != Some(true) {
        *state.setup_wizard_pending.write() = true;
    }
    let key = settings_library_key(organ_id)?;
    state.organ_library.write().settings.insert(key, from_file.clone());
    state.save_library();
    Some(from_file)
}

/// Perspectief-voorkeuren (naam, aan/uit, gain) voor de komende load. Bij een
/// herlaad van HETZELFDE orgel de runtime-staat (de gebruiker heeft net op een
/// vinkje geklikt; de 800 ms-autosave kan later komen dan de "Orgel opnieuw
/// laden"-klik → geen save/reload-race), anders de opgeslagen instellingen.
fn perspective_prefs_for(state: &AppState, organ_id: &str) -> Vec<PerspectiveSaved> {
    let same = state.current_organ_id.read().as_deref() == Some(organ_id) && !migratie_wacht_op_laden(organ_id);
    if same {
        let rt = state.perspectives.read();
        if !rt.is_empty() {
            return rt.iter()
                .map(|p| PerspectiveSaved { name: p.name.clone(), enabled: p.enabled, gain_db: p.gain_db })
                .collect();
        }
    }
    saved_settings_for(state, organ_id).map(|s| s.perspectives).unwrap_or_default()
}

/// Laadplan voor perspectieven uit waarnemingen `(label, is-laag-0, #pijpen)`
/// in stop-/laagvolgorde. Labels in eerste-voorkomen-volgorde; `enabled` =
/// opgeslagen waarde, anders aan als het label ergens als PRIMAIR perspectief
/// (laag 0) voorkomt — labels die alléén als extra laag voorkomen staan
/// standaard uit, anders klinkt een ongelabelde laag 0 dubbel met een
/// gelabelde extra laag. Hoogstens 15 labels (gain-slots 1..15); daarboven
/// warn + overslaan (die lagen worden niet geladen). `loaded` blijft false;
/// de laadroute zet hem gelijk aan `enabled`.
fn plan_perspectives_from<I>(obs: I, saved: &[PerspectiveSaved]) -> Vec<PerspectiveRuntime>
where
    I: IntoIterator<Item = (String, bool, usize)>,
{
    let mut out: Vec<PerspectiveRuntime> = Vec::new();
    let mut primary_seen: Vec<bool> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for (label, primary, pipes) in obs {
        if let Some(i) = out.iter().position(|p| p.name == label) {
            out[i].pipe_count += pipes;
            primary_seen[i] |= primary;
        } else if out.len() < crate::audio::MAX_LAYERS - 1 {
            out.push(PerspectiveRuntime {
                name: label,
                enabled: false,
                gain_db: 0.0,
                loaded: false,
                slot: (out.len() + 1) as u8,
                pipe_count: pipes,
            });
            primary_seen.push(primary);
        } else if !skipped.contains(&label) {
            skipped.push(label);
        }
    }
    if !skipped.is_empty() {
        warn!("Meer dan 15 perspectieven: {:?} worden niet geladen", skipped);
    }
    // Nieuwe orgels (geen opgeslagen voorkeur): alle posities aan, zodat de
    // luisterpositie-schuif (0.7.95) ze kan mengen — MITS er ten minste één
    // label als primaire laag voorkomt. Komt géén label als laag 0 voor (GO-
    // set met een ongelabelde laag 0 en een "(rear)"-rank als extra laag),
    // dan staat de ongelabelde laag 0 altijd op vol en zou een ingeschakelde
    // rear er dubbel overheen klinken; die blijven dan uit zoals vóór 0.7.95
    // (de gebruiker kan ze in de instellingen aanzetten).
    let any_primary = primary_seen.iter().any(|&b| b);
    for p in out.iter_mut() {
        match saved.iter().find(|s| s.name == p.name) {
            Some(s) => {
                p.enabled = s.enabled;
                p.gain_db = s.gain_db.clamp(-40.0, 12.0);
            }
            None => p.enabled = any_primary,
        }
    }
    out
}

/// Fysiek geheugen van deze pc in bytes (Windows, Linux en macOS, zie
/// `geheugen.rs`). None bij een mislukte aanroep → geen RAM-rem.
pub(crate) fn fysiek_geheugen_bytes() -> Option<u64> {
    crate::geheugen::stand().map(|s| s.totaal)
}

/// Preload per BUFFER (bytes): het geladen begin van één opname, gemeten op
/// grote sets (0,79 MB per ingang; zie geheugenonderzoek). Een pijp heeft
/// meerdere buffers: attack, tot drie releases en de tremulantlaag. Op een
/// surround-set van 4146 pijpen waren dat 20 168 buffers = 15,4 GB — ruim
/// vier keer het aantal pijpen. De rem rekent daarom in buffers.
const PRELOAD_BYTES_PER_BUFFER_2000MS: u64 = 790_000;

/// Idem, geschaald naar een startbuffer van `ms` milliseconden (0.8.92), met een vaste
/// ondergrens voor header en boekhouding per buffer.
fn preload_bytes_per_buffer_bij(ms: u32) -> u64 {
    (PRELOAD_BYTES_PER_BUFFER_2000MS * ms as u64 / 2000).max(40_000)
}

/// Idem, voor de ingestelde startbuffer.
fn preload_bytes_per_buffer() -> u64 {
    preload_bytes_per_buffer_bij(crate::audio::preload_ms())
}

/// Sleutel in `preload_buffers_per_label` voor lagen zonder perspectief-label:
/// die worden altijd geladen en horen bij geen enkele positie.
pub(crate) const GEEN_PERSPECTIEF: &str = "";

/// Sleutel van één voorgeladen buffer: (bestand, cue-punt, is release). Dezelfde sleutel als
/// de laadroute gebruikt ("GrandOrgue-stops delen vaak één rank"): wat dezelfde sleutel heeft,
/// wordt één keer geladen en gedeeld.
pub(crate) type BufferSleutel = (std::path::PathBuf, Option<u32>, bool);

/// Voeg de buffers van één pijp toe aan de unieke sleutels van een label (F2). Een `Reference`
/// kan niet worden opgelost zonder de pijp waarnaar ze verwijst; die telt als één buffer extra
/// (voorzichtig: nooit te weinig).
pub(crate) fn voeg_pijp_buffers_toe(p: &vpo_sampler::PipeDef, unieke: &mut std::collections::HashSet<BufferSleutel>, referenties: &mut usize) {
    use vpo_sampler::PipeDef;
    match p {
        PipeDef::Sample { path, extra } => {
            unieke.insert((path.clone(), None, false));
            for r in &extra.releases {
                unieke.insert((r.path.clone(), r.cue_point, true));
            }
            if let Some(t) = &extra.tremulant_attack {
                unieke.insert((t.path.clone(), None, false));
                for r in &extra.tremulant_releases {
                    unieke.insert((r.path.clone(), r.cue_point, true));
                }
            }
        }
        PipeDef::Reference { .. } => *referenties += 1,
        PipeDef::Empty => {}
    }
}

/// Aantal preload-buffers per perspectief-label: de UNIEKE (bestand, segment)-paren van de
/// attacks, releases en tremulantlaag. De laadroute laadt elk uniek paar één keer en deelt de
/// buffer over alle pijpen die het gebruiken; de schatting telt dus ook zo. Vroeger telde ze per
/// pijp en schatte ze sets waarin pijpen of registers bestanden delen te hoog (tot ×2,4 en ×3,4).
/// Lagen zonder label staan onder `GEEN_PERSPECTIEF`.
fn preload_buffers_per_label(definition: &OrganDefinition) -> HashMap<String, usize> {
    use std::collections::HashSet;
    let mut per_label: HashMap<String, (HashSet<BufferSleutel>, usize)> = HashMap::new();
    for s in definition.stops.iter().filter(|s| !s.is_noise_or_mechanical()) {
        for (_idx, persp, pipes) in s.all_layers() {
            let label = persp.map(|l| l.to_string()).unwrap_or_else(|| GEEN_PERSPECTIEF.to_string());
            let (unieke, referenties) = per_label.entry(label).or_default();
            for p in pipes {
                voeg_pijp_buffers_toe(p, unieke, referenties);
            }
        }
    }
    per_label.into_iter().map(|(label, (unieke, referenties))| (label, unieke.len() + referenties)).collect()
}

/// Schatting van wat alle ingeschakelde posities in dit plan aan preload-RAM
/// zouden kosten, in bytes (0.9.13). Gebruikt door `rem_op_geheugen` en door
/// de nieuwe geheugen-waarschuwing in `bereken_geheugen_waarschuwing`.
fn schatting_preload_bytes(plan: &[PerspectiveRuntime], buffers: &HashMap<String, usize>) -> u64 {
    schatting_preload_bytes_voor(plan, buffers, false)
}

/// Preload die bij geen enkele positie hoort: lagen zonder perspectief-label,
/// die altijd geladen worden (F1). De bestaande schatting hierboven telt alleen
/// posities; bij een set zonder labels was die dus 0.
fn vaste_preload_bytes(buffers: &HashMap<String, usize>) -> u64 {
    buffers.get(GEEN_PERSPECTIEF).copied().unwrap_or(0) as u64 * preload_bytes_per_buffer()
}

/// Aantal preload-buffers van de posities in dit plan, met `alle_posities` ook de uitgeschakelde
/// ("alles laden"). De bytes hieronder zijn dit aantal maal de grootte per buffer.
fn schatting_preload_buffers_voor(plan: &[PerspectiveRuntime], buffers: &HashMap<String, usize>, alle_posities: bool) -> u64 {
    plan.iter().filter(|p| alle_posities || p.enabled)
        .map(|p| buffers.get(&p.name).copied().unwrap_or(p.pipe_count) as u64)
        .sum()
}

/// Idem, in bytes voor de ingestelde startbuffer.
fn schatting_preload_bytes_voor(plan: &[PerspectiveRuntime], buffers: &HashMap<String, usize>, alle_posities: bool) -> u64 {
    schatting_preload_buffers_voor(plan, buffers, alle_posities) * preload_bytes_per_buffer()
}

/// Laatste geheugen-waarschuwing van een orgellaadbeurt (0.9.13). De UI
/// (`get_memory_warning`) leest die eenmalig uit zodat we vóór de laadbalk
/// stoppen een nette melding kunnen tonen in plaats van alleen een stille
/// `warn!`-regel in het log. Veilig vrij te laten tussen laadbeurten: elke
/// start van een nieuwe laadbeurt schrijft hem opnieuw.
pub(crate) static LAATSTE_GEHEUGEN_WAARSCHUWING: parking_lot::RwLock<Option<String>> =
    parking_lot::RwLock::new(None);

/// Vult `LAATSTE_GEHEUGEN_WAARSCHUWING` als de preload-schatting dicht bij of
/// over het beschikbare RAM komt (0.9.13):
/// - Ingrepen door `rem_op_geheugen` → beschrijft wat de app zelf heeft
///   teruggeschakeld, zodat de organist dat niet achteraf zelf ziet in het log.
/// - Niet ingegrepen (opgeslagen voorkeur) maar schatting > 75 % van RAM →
///   nette "ruimte-krap"-melding; de keuze blijft staan, zonder actie.
/// Boven het RAM wordt het een nadrukkelijke waarschuwing: zonder zal de
/// laadbeurt bijna zeker vastlopen of de rest van Windows wegduwen.
fn bereken_geheugen_waarschuwing(plan: &[PerspectiveRuntime], buffers: &HashMap<String, usize>, ingegrepen: bool) {
    let mb = |n: u64| n / 1_000_000;
    let schatting = schatting_preload_bytes(plan, buffers);
    let ram = fysiek_geheugen_bytes();
    let melding: Option<String> = match (ram, ingegrepen) {
        (Some(ram), true) => Some(format!(
            "Alle opnameposities samen zouden ongeveer {} MB geheugen vragen; deze computer heeft {} MB. Om vastlopen te voorkomen staat nu alleen de dichtstbijzijnde positie aan. In de Orgel-instellingen kies je zelf welke posities je wilt laden.",
            mb(schatting), mb(ram),
        )),
        (Some(ram), false) if schatting * 4 > ram * 3 => Some(format!(
            "Deze keuze van posities vraagt ongeveer {} MB geheugen van de {} MB die deze computer heeft. Dat kan tijdens het spelen krap worden; overweeg in de Orgel-instellingen een positie minder.",
            mb(schatting), mb(ram),
        )),
        _ => None,
    };
    // Past het niet in wat er NU vrij is (F1)? Het totaal zegt niets als een
    // ander programma al de helft heeft; dit is de melding die vóór het laden
    // laat zien wat het orgel gaat kosten.
    let melding = melding.or_else(|| {
        let s = crate::geheugen::stand()?;
        let totaal_schatting = schatting + vaste_preload_bytes(buffers);
        if crate::geheugen::past_in_vrij(s, totaal_schatting) { return None; }
        Some(format!(
            "Dit orgel vraagt ongeveer {} MB geheugen voor het begin van de opnamen; er is nu {} MB vrij, waarvan {} MB als reserve voor het systeem wordt aangehouden. Sluit andere programma's of kies in de Orgel-instellingen een positie minder, anders kan het laden of spelen vastlopen of haperen.",
            mb(totaal_schatting), mb(s.beschikbaar), mb(crate::geheugen::reserve_bytes(s.totaal)),
        ))
    });
    *LAATSTE_GEHEUGEN_WAARSCHUWING.write() = melding;
}

/// Haal (en wis) de laatste geheugen-waarschuwing op (0.9.13). De UI vraagt
/// hem één keer op na een orgellaadbeurt.
#[tauri::command]
pub fn get_memory_warning() -> Option<String> {
    LAATSTE_GEHEUGEN_WAARSCHUWING.write().take()
}

/// Geheugenstand en plafonds voor Instellingen (F1).
#[tauri::command]
pub fn get_geheugen() -> crate::geheugen::GeheugenDto {
    crate::geheugen::dto()
}

/// Laat het plafond voor volledig geladen samples het vrije geheugen volgen
/// (aan) of alleen de instelling gelden (uit). Werkt meteen en wordt per pc
/// bewaard.
#[tauri::command]
pub fn set_geheugen_volgt_vrij(state: State<AppState>, on: bool) -> Result<crate::geheugen::GeheugenDto, String> {
    crate::geheugen::zet_volgt_vrij(on);
    crate::geheugen::herbereken();
    crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| prefs.geheugenplafond_volgt_vrij = Some(on));
    info!("Geheugenplafond volgt het vrije geheugen: {}", if on { "aan" } else { "uit" });
    Ok(crate::geheugen::dto())
}

/// RAM-rem (0.8.1) op "alles laden": past de schatting van álle ingeschakelde
/// posities niet in de helft van het fysieke geheugen, dan blijft alleen de
/// positie het dichtst bij het orgel aan (dry/close/front…). Alleen zonder
/// opgeslagen voorkeur: wie zelf vinkjes heeft gezet, weet wat hij doet (en
/// krijgt daarvoor in de plaats een waarschuwing, zie `rem_op_geheugen_check`).
/// `buffers` = preload-buffers per label (zie `preload_buffers_per_label`);
/// ontbreekt een label, dan telt het aantal pijpen. Geeft true terug als er
/// is ingegrepen (voor de logregel/UI).
fn rem_op_geheugen(plan: &mut [PerspectiveRuntime], heeft_opslag: bool, buffers: &HashMap<String, usize>) -> bool {
    if heeft_opslag || plan.len() < 2 { return false; }
    let Some(ram) = fysiek_geheugen_bytes() else { return false };
    let schatting = schatting_preload_bytes(plan, buffers);
    if schatting * 2 <= ram { return false; }
    // Dichtstbijzijnde positie op de as houden; de rest uit.
    let dichtst = plan.iter().enumerate()
        .min_by_key(|(i, p)| (luister_as_rang(&p.name), *i))
        .map(|(i, _)| i);
    for (i, p) in plan.iter_mut().enumerate() {
        p.enabled = Some(i) == dichtst;
    }
    warn!(
        "Perspectieven: schatting {} MB voor alle posities past niet in de helft van {} MB RAM — alleen de dichtstbijzijnde positie geladen (aan te passen in Orgel-instellingen)",
        schatting / 1_000_000, ram / 1_000_000
    );
    true
}

/// Mag "alle opnameposities laden" ook de UITGESCHAKELDE posities in het
/// geheugen zetten (0.9.34)? Alleen als álle posities samen binnen de helft
/// van het fysieke geheugen blijven — dezelfde grens als `rem_op_geheugen`.
/// Zonder bekende RAM-grootte (niet-Windows) blijft het gedrag zoals het was.
fn alle_posities_passen(plan: &[PerspectiveRuntime], buffers: &HashMap<String, usize>, ram: Option<u64>) -> bool {
    let Some(ram) = ram else { return true };
    let alles: Vec<PerspectiveRuntime> = plan.iter().cloned()
        .map(|mut p| { p.enabled = true; p })
        .collect();
    schatting_preload_bytes(&alles, buffers) * 2 <= ram
}

/// Laadplan voor een GrandOrgue/Hauptwerk-definitie (niet-ruis-stops).
fn plan_perspectives(definition: &OrganDefinition, saved: &[PerspectiveSaved]) -> Vec<PerspectiveRuntime> {
    use vpo_sampler::PipeDef;
    let obs = definition.stops.iter()
        .filter(|s| !s.is_noise_or_mechanical())
        .flat_map(|s| s.all_layers().filter_map(|(idx, persp, pipes)| {
            persp.map(|p| (
                p.to_string(),
                idx == 0,
                pipes.iter().filter(|x| !matches!(x, PipeDef::Empty)).count(),
            ))
        }).collect::<Vec<_>>());
    plan_perspectives_from(obs, saved)
}

/// Laadplan voor een eigen sample-map (labels = submapnamen).
fn plan_perspectives_custom(organ: &CustomOrgan, saved: &[PerspectiveSaved]) -> Vec<PerspectiveRuntime> {
    let obs = organ.divisions.iter().flat_map(|d| d.stops.iter()).flat_map(|s| {
        let mut v: Vec<(String, bool, usize)> = Vec::new();
        if let Some(p) = &s.primary_perspective {
            v.push((p.clone(), true, s.pipes.len()));
        }
        for p in &s.perspectives {
            v.push((p.name.clone(), false, p.pipes.len()));
        }
        v
    });
    plan_perspectives_from(obs, saved)
}

fn perspective_dtos(list: &[PerspectiveRuntime]) -> Vec<PerspectiveDto> {
    list.iter().map(|p| PerspectiveDto {
        name: p.name.clone(),
        enabled: p.enabled,
        gain_db: p.gain_db,
        loaded: p.loaded,
        pipe_count: p.pipe_count,
    }).collect()
}

/// Lagen-samenvatting van een GO/HW-stop (diagnose: /ranks, layered_stops).
fn rank_summary_of(stop: &vpo_sampler::StopDef, dto_id: String) -> RankSummary {
    use vpo_sampler::PipeDef;
    RankSummary {
        stop_id: stop.id,
        dto_id,
        name: clean_stop_name(&stop.name),
        layers: stop.all_layers().map(|(idx, persp, pipes)| RankLayerSummary {
            index: idx,
            name: if idx == 0 {
                stop.name.clone()
            } else {
                stop.layers.iter().find(|l| l.index == idx).map(|l| l.name.clone()).unwrap_or_default()
            },
            perspective: persp.map(|s| s.to_string()),
            pipes_nonempty: pipes.iter().filter(|x| !matches!(x, PipeDef::Empty)).count(),
        }).collect(),
    }
}

/// Spiegel de runtime-perspectieven naar de bewaarde DTO, zodat de 300 ms-
/// organ-poll van de frontend (en GET /organ) geen verouderde enabled/gain-
/// waarden terugzet over de zojuist gezette (zelfde patroon als de drawn-vlaggen).
fn sync_perspective_dto(state: &AppState) {
    let dto = perspective_dtos(&state.perspectives.read());
    if let Some(o) = state.loaded_organ_info.write().as_mut() {
        o.perspectives = dto;
    }
}

/// Kern (niet-Tauri; ook de test-API): perspectief aan/uit. Retourneert true
/// als herladen nodig is (enabled != loaded voor ≥1 perspectief). Slaat NIET
/// direct op: de reguliere autosave bewaart `state.perspectives`, en een
/// herlaad van hetzelfde orgel leest de runtime-staat (perspective_prefs_for).
/// Koppels die de app uit de divisie-indeling kan afleiden maar die in de
/// huidige koppellijst ontbreken (0.7.47). Een sampleset die zelf koppels
/// meebrengt onderdrukte tot nu toe de afgeleide lijst volledig: had het orgel
/// geen sub- of superoctaafkoppel, dan was die ook niet te krijgen. Dit geeft
/// precies de ontbrekende terug, zodat de organist ze kan bijschakelen.
///
/// "Ontbreekt" wordt op betekenis bepaald (bron, doel, soort), niet op id: een
/// ODF-koppel met een eigen naam is hetzelfde koppel als het afgeleide.
fn ontbrekende_koppels(huidig: &[CouplerDto], divisions: &[DivisionDto]) -> Vec<CouplerDto> {
    let bestaat = |k: &CouplerDto| huidig.iter().any(|h| {
        h.source_division == k.source_division
            && h.destination_division == k.destination_division
            && h.coupler_type == k.coupler_type
            && h.pitch_offset == k.pitch_offset
    });
    generate_couplers(divisions).into_iter().filter(|k| !bestaat(k)).collect()
}

/// Stelt de koppellijst van het geladen orgel opnieuw samen: de koppels van de
/// sampleset plus de bijgeschakelde extra's. Actiecodes van de originele
/// koppels blijven ongemoeid (ingeleerde MIDI-knoppen mogen niet verspringen);
/// de extra's krijgen codes bóven de hoogste bestaande.
fn koppellijst_herbouwen(state: &AppState) {
    let basis = state.base_couplers.read().clone();
    let eigen = state.eigen_koppels.read().clone();
    if basis.is_empty() && eigen.is_empty() { return; }
    let gewenst = state.extra_coupler_ids.read().clone();
    let divisions = match state.loaded_organ_info.read().as_ref() {
        Some(o) => o.divisions.clone(),
        None => return,
    };
    let mut lijst = basis.clone();
    let mut code = next_coupler_action(lijst.iter().map(|c| c.midi_action_code).max().unwrap_or(100));
    for mut k in ontbrekende_koppels(&basis, &divisions) {
        if !gewenst.contains(&k.id) { continue; }
        k.midi_action_code = code;
        code = next_coupler_action(code);
        lijst.push(k);
    }
    // Eigen koppels: eigen id en eigen actiecode (zie `eigen_koppel.rs`). Een koppel van een werk dat
    // dit orgel niet heeft blijft bewaard maar doet niet mee.
    for k in &eigen {
        let heeft = |naam: &String| divisions.iter().any(|d| &d.name == naam);
        if heeft(&k.source_division) && heeft(&k.destination_division) {
            lijst.push(k.als_dto());
        }
    }
    // Koppels die zijn weggehaald mogen niet actief blijven staan.
    let ids: Vec<String> = lijst.iter().map(|c| c.id.clone()).collect();
    let nog_actief: Vec<String> = state.get_active_couplers().into_iter()
        .filter(|a| ids.contains(a)).collect();
    if let Some(o) = state.loaded_organ_info.write().as_mut() {
        o.couplers = Some(lijst);
    }
    state.set_active_couplers(nog_actief);
}

/// De extra koppels die voor dit orgel te krijgen zijn, met de stand of ze nu
/// bijgeschakeld zijn (`active` wordt hier gebruikt als "staat aan in de lijst").
#[tauri::command]
pub fn get_extra_coupler_options(state: State<AppState>) -> Vec<CouplerDto> {
    let basis = state.base_couplers.read().clone();
    let divisions = match state.loaded_organ_info.read().as_ref() {
        Some(o) => o.divisions.clone(),
        None => return Vec::new(),
    };
    let gekozen = state.extra_coupler_ids.read().clone();
    ontbrekende_koppels(&basis, &divisions).into_iter()
        .map(|mut k| { k.active = gekozen.contains(&k.id); k })
        .collect()
}

/// Welke extra koppels wil de organist erbij? Meteen actief, geen herlaad.
#[tauri::command]
pub fn set_extra_couplers(state: State<AppState>, ids: Vec<String>) -> Result<(), String> {
    *state.extra_coupler_ids.write() = ids;
    koppellijst_herbouwen(&state);
    let n = state.extra_coupler_ids.read().len();
    info!("Extra koppels: {} bijgeschakeld", n);
    Ok(())
}

/// De eigen koppels van het geladen orgel.
#[tauri::command]
pub fn get_eigen_koppels(state: State<AppState>) -> Vec<crate::eigen_koppel::EigenKoppel> {
    state.eigen_koppels.read().clone()
}

/// Id en werken van het geladen orgel, voor het bewaren van eigen koppels.
fn eigen_koppel_orgel(state: &AppState) -> Result<(String, Vec<String>), String> {
    let organ = state.loaded_organ_info.read();
    let o = organ.as_ref().ok_or("Er is geen orgel geladen")?;
    Ok((o.id.clone(), o.divisions.iter().map(|d| d.name.clone()).collect()))
}

/// Zet een koppel uit vóór hij verandert of verdwijnt, langs het gewone pad: zo krijgen noten die
/// via dit koppel klinken hun NoteOff nog met de oude route.
fn eigen_koppel_uitzetten(state: &AppState, id: &str) {
    let actief = state.get_active_couplers();
    if actief.iter().any(|a| a == id) {
        let _ = set_active_couplers_inner(state, actief.into_iter().filter(|a| a != id).collect());
    }
}

/// Bij een Orgelbouwer-project hoort de lijst ook in het projectbestand, met de werken op hun blijvende
/// project-ID.
fn eigen_koppels_naar_project(state: &AppState, organ_id: &str, lijst: &[crate::eigen_koppel::EigenKoppel]) -> Result<(), String> {
    if !crate::organ_project::is_project_path(Path::new(organ_id)) { return Ok(()); }
    let divisies = state.project_midi_divisions.read().clone().unwrap_or_default();
    let id_van = |naam: &str| divisies.iter().find(|d| d.name == naam).map(|d| d.id);
    let project: Vec<crate::organ_project::ProjectCustomCoupler> = lijst.iter().filter_map(|k| {
        Some(crate::organ_project::ProjectCustomCoupler {
            number: k.nummer,
            name: k.name.clone(),
            source_division_id: id_van(&k.source_division)?,
            destination_division_id: id_van(&k.destination_division)?,
            keyshift: k.keyshift,
            pizzicato: k.pizzicato,
            pulse_ms: k.pulse_ms,
        })
    }).collect();
    crate::organ_project::update_custom_couplers(organ_id, project)
}

/// De eigen koppels uit een projectbestand, met de werknamen van nu.
pub(crate) fn eigen_koppels_uit_project(project: &crate::organ_project::OrganProject) -> Vec<crate::eigen_koppel::EigenKoppel> {
    let naam_van = |id: u32| project.divisions.iter().find(|d| d.id == id).map(|d| d.name.clone());
    project.custom_couplers.iter().filter_map(|c| {
        Some(crate::eigen_koppel::EigenKoppel {
            nummer: c.number,
            name: c.name.clone(),
            source_division: naam_van(c.source_division_id)?,
            destination_division: naam_van(c.destination_division_id)?,
            keyshift: c.keyshift,
            pizzicato: c.pizzicato,
            pulse_ms: c.pulse_ms,
        })
    }).collect()
}

/// Kern (ook voor de test-API): een eigen koppel toevoegen of bijwerken. Meteen in de koppellijst.
pub fn eigen_koppel_bewaren(state: &AppState, koppel: crate::eigen_koppel::EigenKoppel) -> Result<crate::eigen_koppel::EigenKoppel, String> {
    let (organ_id, divisies) = eigen_koppel_orgel(state)?;
    let mut lijst = state.eigen_koppels.read().clone();
    let opgeslagen = crate::eigen_koppel::bewaar(&mut lijst, koppel, &divisies)?;
    eigen_koppels_naar_project(state, &organ_id, &lijst)?;
    eigen_koppel_uitzetten(state, &opgeslagen.id());
    *state.eigen_koppels.write() = lijst;
    koppellijst_herbouwen(state);
    info!("Eigen koppel bewaard: {} ({} → {}, {:+}, {})", opgeslagen.id(), opgeslagen.source_division,
        opgeslagen.destination_division, opgeslagen.keyshift,
        if opgeslagen.pizzicato { format!("pizzicato {} ms", opgeslagen.pulse_ms) } else { "aangehouden".into() });
    Ok(opgeslagen)
}

/// Kern (ook voor de test-API): een eigen koppel verwijderen.
pub fn eigen_koppel_verwijderen(state: &AppState, nummer: u32) -> Result<(), String> {
    let (organ_id, _) = eigen_koppel_orgel(state)?;
    let mut lijst = state.eigen_koppels.read().clone();
    if !lijst.iter().any(|k| k.nummer == nummer) {
        return Err("Onbekend eigen koppel".into());
    }
    lijst.retain(|k| k.nummer != nummer);
    eigen_koppels_naar_project(state, &organ_id, &lijst)?;
    eigen_koppel_uitzetten(state, &crate::eigen_koppel::koppel_id(nummer));
    *state.eigen_koppels.write() = lijst;
    koppellijst_herbouwen(state);
    info!("Eigen koppel verwijderd: {}", crate::eigen_koppel::koppel_id(nummer));
    Ok(())
}

#[tauri::command]
pub fn save_eigen_koppel(state: State<AppState>, koppel: crate::eigen_koppel::EigenKoppel) -> Result<crate::eigen_koppel::EigenKoppel, String> {
    eigen_koppel_bewaren(&state, koppel)
}

#[tauri::command]
pub fn delete_eigen_koppel(state: State<AppState>, nummer: u32) -> Result<(), String> {
    eigen_koppel_verwijderen(&state, nummer)
}

/// Gain waarmee een geladen maar uitgeschakelde opnamepositie wordt stilgezet.
/// Ruim onder de hoorgrens; de samples blijven staan zodat aanzetten geen
/// herlaad kost.
pub const PERSPECTIEF_STIL_DB: f32 = -120.0;
/// "Uit": de audio-thread maakt voor dit slot géén stem aan (gain exact 0).
/// Zie `luisterpositie_toepassen` en de NoteOn-lus in audio.rs.
pub const PERSPECTIEF_UIT_DB: f32 = -400.0;

pub fn do_set_perspective_enabled(state: &AppState, name: &str, enabled: bool) -> Result<bool, String> {
    let (slot, gain_db, loaded, reload_needed) = {
        let mut list = state.perspectives.write();
        let p = list.iter_mut().find(|p| p.name == name)
            .ok_or_else(|| format!("Onbekend perspectief: {}", name))?;
        p.enabled = enabled;
        let (slot, gain_db, loaded) = (p.slot, p.gain_db, p.loaded);
        // Herladen is alléén nodig voor een positie die de organist WIL horen
        // maar die niet in het geheugen staat. Uitzetten kan altijd live: de
        // samples blijven staan en de positie wordt stilgezet (0.7.47; tot dan
        // vroeg elke wijziging om een herlaad).
        (slot, gain_db, loaded, list.iter().any(|p| p.enabled && !p.loaded))
    };
    let _ = (slot, gain_db);                // vallen door naar luisterpositie
    if loaded {
        // Vanaf 0.7.95 rekent de luisterpositie-schuif de slot-gains uit;
        // een enable/disable schuift die as en moet de gains dus herbereken.
        luisterpositie_toepassen(state);
    }
    sync_perspective_dto(state);
    info!("Opnamepositie '{}' {} ({}, herladen nodig: {})", name,
        if enabled { "aan" } else { "uit" },
        if loaded { "live" } else { "niet geladen" }, reload_needed);
    Ok(reload_needed)
}

/// Kern: live volume van een perspectief (clamp -40..+12 dB), zonder herlaad.
pub fn do_set_perspective_gain(state: &AppState, name: &str, gain_db: f32) -> Result<(), String> {
    let g = if gain_db.is_finite() { gain_db.clamp(-40.0, 12.0) } else { 0.0 };
    {
        let mut list = state.perspectives.write();
        let p = list.iter_mut().find(|p| p.name == name)
            .ok_or_else(|| format!("Onbekend perspectief: {}", name))?;
        p.gain_db = g;
    }
    // Trim-wijziging telt bovenop de crossfade: luisterpositie opnieuw
    // toepassen om de effectieve slot-gain te sturen.
    luisterpositie_toepassen(state);
    sync_perspective_dto(state);
    Ok(())
}

#[tauri::command]
pub fn get_perspectives(state: State<AppState>) -> Vec<PerspectiveDto> {
    perspective_dtos(&state.perspectives.read())
}

/// Zet een perspectief aan/uit; true = herladen nodig. Geen schijf-I/O
/// (de UI triggert de autosave via de bestaande debounce).
#[tauri::command]
pub fn set_perspective_enabled(state: State<AppState>, name: String, enabled: bool) -> Result<bool, String> {
    do_set_perspective_enabled(&state, &name, enabled)
}

/// Doorlopend klavier (0.7.47): toetsen buiten het opgenomen bereik van een
/// register spelen de pijp een octaaf hoger of lager in plaats van te zwijgen.
/// Alle klinkende noten gaan uit bij het omzetten: NoteOn en NoteOff moeten
/// dezelfde pijp uitrekenen, anders blijft er een noot hangen.
#[tauri::command]
pub fn set_continuous_keyboard(state: State<AppState>, enabled: bool) -> Result<(), String> {
    crate::state::DOORLOPEND_KLAVIER.store(enabled, std::sync::atomic::Ordering::Relaxed);
    // Paniek buiten de wachtrij om (0.7.74): anders zendt de overloopbuffer
    // ná het AllNotesOff nog NoteOns na waarvan de toets al gewist is (hanger).
    state.paniek();
    info!("Doorlopend klavier: {}", if enabled { "aan" } else { "uit" });
    Ok(())
}

/// Staat het doorlopende klavier aan?
#[tauri::command]
pub fn get_continuous_keyboard() -> bool {
    crate::state::DOORLOPEND_KLAVIER.load(std::sync::atomic::Ordering::Relaxed)
}

/// Alle opnameposities in het geheugen houden (0.7.47), zodat wisselen
/// ogenblikkelijk gaat. Kost geheugen: ruwweg maal het aantal posities. Werkt
/// vanaf de volgende (her)load, dus geeft `true` terug als er nu nog posities
/// ontbreken en een herlaad dus nog nodig is.
#[tauri::command]
pub fn set_load_all_perspectives(state: State<AppState>, enabled: bool) -> Result<bool, String> {
    *state.load_all_perspectives.write() = enabled;
    let ontbreekt = state.perspectives.read().iter().any(|p| !p.loaded);
    info!("Alle opnameposities laden: {} (herladen nodig: {})",
        if enabled { "aan" } else { "uit" }, enabled && ontbreekt);
    Ok(enabled && ontbreekt)
}

/// Staat "alle opnameposities laden" aan voor het geladen orgel?
#[tauri::command]
pub fn get_load_all_perspectives(state: State<AppState>) -> bool {
    *state.load_all_perspectives.read()
}

// ========================================================================
// Luisterpositie-schuif (0.7.95)
// ========================================================================

/// Canonieke volgorde-sleutel voor een opnamepositie-label op de luisteras:
/// dry → close → front → rear → diffuse → micN (nummer) → onbekend
/// (`u8::MAX`, komt in doc-volgorde achteraan). Overeenkomend met de labels
/// uit `perspective.rs::detect_perspective`.
fn luister_as_rang(label: &str) -> u8 {
    match label.to_lowercase().as_str() {
        "dry" => 0,
        "close" => 1,
        "front" => 2,
        // "middle" (0.8.4): een set met vier posities zet er een tussen
        // front en rear.
        "middle" => 3,
        "rear" => 4,
        "diffuse" => 5,
        s if s.starts_with("mic") => 6,
        _ => u8::MAX,
    }
}

/// Indexen in `perspectives` op de as, van dichtbij naar ver, alleen de
/// geladen en ingeschakelde posities (de rest telt niet mee op de schuif).
/// Micrangen worden onderling op het nummer gesorteerd; gelijke rangen
/// behouden de documentvolgorde.
fn luisteras_indices(persp: &[crate::state::PerspectiveRuntime]) -> Vec<usize> {
    let mut v: Vec<(u8, u32, usize)> = persp.iter().enumerate()
        .filter(|(_, p)| p.loaded && p.enabled)
        .map(|(i, p)| {
            let rang = luister_as_rang(&p.name);
            // Micrangen op nummer sorteren: "mic1" vóór "mic10". Overige: 0.
            let subrang = if rang == 6 {
                p.name[3..].trim_start_matches(|c: char| !c.is_ascii_digit())
                    .parse::<u32>().unwrap_or(0)
            } else { 0 };
            (rang, subrang, i)
        })
        .collect();
    v.sort_by_key(|(r, s, i)| (*r, *s, *i));
    v.into_iter().map(|(_, _, i)| i).collect()
}

/// Equal-power crossfade: lineaire gain voor een positie op index `idx` van de
/// as (0..N-1), gegeven schuifwaarde `pos` ∈ [0, 1]. Op een merkstreep klinkt
/// precies één positie (gain = 1); tussen twee buurposities verdeelt de
/// crossfade sin²+cos²=1. Posities verder dan één segment van `pos`: gain 0.
fn luister_gain_lineair(pos: f32, idx: usize, n: usize) -> f32 {
    if n == 0 { return 0.0; }
    if n == 1 { return 1.0; }
    let p = pos.clamp(0.0, 1.0);
    let x = p * (n - 1) as f32;             // positie op de as (0..N-1)
    let d = (x - idx as f32).abs();
    if d >= 1.0 { return 0.0; }              // niet-buurpositie
    let t = 1.0 - d;                         // 1 = op merkstreep, 0 = op buur
    (t * std::f32::consts::FRAC_PI_2).sin()
}

/// Stuur per slot de effectieve gain (crossfade × user-trim) naar de audio-
/// thread, en zet niet-actieve posities op `PERSPECTIEF_STIL_DB`. Wordt vanaf
/// elke plek aangeroepen die de slot-gain opnieuw moet toepassen: schuif,
/// enable-toggle, trim-schuif, na een load.
pub fn luisterpositie_toepassen(state: &AppState) {
    let pos = state.listening_position.read().clamp(0.0, 1.0);
    let persp_snapshot: Vec<_> = state.perspectives.read().iter().cloned().collect();
    let as_idx = luisteras_indices(&persp_snapshot);
    let n = as_idx.len();
    // Galm volgt de luisterpositie (0.7.100, bijgesteld 0.8.1): alleen als
    // er écht iets te schuiven valt (≥ 2 posities). Een set met één positie
    // hield anders stilletjes 20 % van zijn galm over, zonder zichtbare
    // schuif om dat te herstellen. Verloop 0.5 (bij het orgel) → 1.0
    // (achter in de kerk), multiplicatief op de user-reverb-mix; galm uit
    // blijft uit.
    let reverb_factor = if n >= 2 { 0.5 + 0.5 * pos } else { 1.0 };
    state.send_audio_command(AudioCommand::SetReverbPositionFactor(reverb_factor));
    // Posities buiten de as (uitgezet, niet geladen): UIT = gain exact 0,
    // dus géén stem bij NoteOn.
    for p in &persp_snapshot {
        state.send_audio_command(AudioCommand::SetPerspectiveGain {
            slot: p.slot,
            gain_db: PERSPECTIEF_UIT_DB,
        });
    }
    let (actief, buren) = luister_actief_en_buren(pos, n);
    for (i, &persp_i) in as_idx.iter().enumerate() {
        let p = &persp_snapshot[persp_i];
        let lineair = luister_gain_lineair(pos, i, n);
        let gain_db = if actief.contains(&i) && lineair >= 1e-6 {
            // User-trim komt bovenop, in dB; sommeren = lineair × lineair in
            // de audiothread, want slot-gain is één scalar.
            p.gain_db + 20.0 * lineair.log10()
        } else if buren.contains(&i) {
            // Buurpositie: onhoorbaar maar mét stem, zodat een vastgehouden
            // akkoord meteen meegaat zodra de schuif die kant op gaat.
            PERSPECTIEF_STIL_DB
        } else {
            PERSPECTIEF_UIT_DB
        };
        state.send_audio_command(AudioCommand::SetPerspectiveGain { slot: p.slot, gain_db });
    }
}

/// Welke as-indices zijn bij schuifwaarde `pos` actief (hoorbaar: hoogstens
/// twee), en welke zijn hun directe buren (onhoorbaar maar mét stem)? Alle
/// overige posities krijgen géén stem — dat begrenst de polyfonie op ten
/// hoogste vier posities, hoe veel een set er ook heeft.
fn luister_actief_en_buren(pos: f32, n: usize) -> (Vec<usize>, Vec<usize>) {
    if n == 0 { return (Vec::new(), Vec::new()); }
    if n == 1 { return (vec![0], Vec::new()); }
    let actief: Vec<usize> = (0..n).filter(|&i| luister_gain_lineair(pos, i, n) >= 1e-6).collect();
    let lo = actief.iter().copied().min().unwrap_or(0);
    let hi = actief.iter().copied().max().unwrap_or(0);
    let mut buren = Vec::new();
    if lo > 0 { buren.push(lo - 1); }
    if hi + 1 < n { buren.push(hi + 1); }
    (actief, buren)
}

/// Zet de luisterpositie-schuif en pas de slot-gains onmiddellijk toe.
/// `pos` wordt geklemd op [0, 1]. Werkt live, zonder herlaad.
#[tauri::command]
pub fn set_listening_position(state: State<AppState>, pos: f32) -> Result<(), String> {
    let p = if pos.is_finite() { pos.clamp(0.0, 1.0) } else { 0.0 };
    *state.listening_position.write() = p;
    luisterpositie_toepassen(&state);
    Ok(())
}

/// Huidige luisterpositie (0..1).
#[tauri::command]
pub fn get_listening_position(state: State<AppState>) -> f32 {
    *state.listening_position.read()
}

/// Namen van de posities op de luisteras in canonieke volgorde: dichtbij
/// eerst. De UI gebruikt dit voor de merkstreepjes onder de schuif.
#[tauri::command]
pub fn get_listening_axis(state: State<AppState>) -> Vec<String> {
    let persp = state.perspectives.read();
    luisteras_indices(&persp).into_iter().map(|i| persp[i].name.clone()).collect()
}

// ========================================================================
// Bijgeluiden-afspeel (0.7.97): laad WAV's en stuur ze als loop-voices naar
// de audio-engine. Motor-knop en volumeschuif staan los van de registratie.
// ========================================================================

/// Laad de toetsmechaniek-WAV's (0.7.102) als de voorkeur `toetsmechaniek_aan`
/// aan staat; anders wissen we voorgaande klikken. Werkt per orgellaad.
fn laad_en_stuur_toetsmechaniek(
    state: &AppState,
    definition: &vpo_sampler::OrganDefinition,
    organ_id: &str,
) {
    use crate::audio::KeyboardClickBuffer;
    use std::sync::Arc;
    // Prefix-mapping altijd bijwerken, ook als uit (anders raakt die muf bij
    // het volgend orgel).
    *state.toetsmechaniek_prefix.write() = definition.klavier_prefix_mapping();
    // Aan of uit? Bij een herlaad van HETZELFDE orgel geldt de runtime-stand
    // (net omgezet in de instellingen); anders de opgeslagen voorkeur van dit
    // orgel. Tot 0.8.3 keek dit alleen naar de runtime-stand, die pas ná de
    // load uit de instellingen werd hersteld — na een herstart van de app
    // bleef het klikkende klavier daardoor stil tot een handmatig herladen.
    let zelfde = state.current_organ_id.read().as_deref() == Some(organ_id) && !migratie_wacht_op_laden(organ_id);
    let aan = if zelfde {
        *state.toetsmechaniek_aan.read()
    } else {
        saved_settings_for(state, organ_id).and_then(|s| s.toetsmechaniek_aan).unwrap_or(false)
    };
    *state.toetsmechaniek_aan.write() = aan;
    crate::state::TOETSMECHANIEK_AAN.store(aan, std::sync::atomic::Ordering::Relaxed);
    if !aan {
        state.send_audio_command(AudioCommand::RegisterKeyboardClicks(Arc::new(std::collections::HashMap::new())));
        return;
    }
    let output_sr = state.audio_player.read().as_ref()
        .map(|p| *p.sample_rate.read()).unwrap_or(48_000);
    let mut buf_map: std::collections::HashMap<(String, u8), KeyboardClickBuffer>
        = std::collections::HashMap::new();
    let mut geladen = 0usize;
    let mut misgelopen = 0usize;
    // Toetsklikken worden tot 300 ms afgekapt (0.7.105): bijna alle aanslag-
    // en loslaat-opnamen zijn na die tijd uitgeklonken, en de RAM-besparing
    // is factor 3 à 10 tegenover full-length opnamen. Als een set lange,
    // galmrijke mechaniek-opnamen heeft (zeldzaam), eindigen die iets
    // vroeger — nog altijd klikloos door de bestaande staartstop.
    const MAX_KLIK_SECONDEN: f32 = 0.3;
    let laad = |pad: &std::path::PathBuf| -> Option<(Arc<Vec<f32>>, Option<Arc<Vec<f32>>>, f64)> {
        match vpo_sampler::loader::load_wav(pad) {
            Ok(sd) => {
                let rate = (sd.sample_rate as f64 / output_sr as f64).max(0.01);
                let max_frames = (MAX_KLIK_SECONDEN * sd.sample_rate as f32) as usize;
                let l = if sd.data.len() > max_frames {
                    let mut v = sd.data.into_f32(); v.truncate(max_frames); v
                } else { sd.data.into_f32() };
                let r = sd.right.map(|r| {
                    let mut rv = r.into_f32();
                    if rv.len() > max_frames { rv.truncate(max_frames); }
                    Arc::new(rv)
                });
                Some((Arc::new(l), r, rate))
            }
            Err(e) => {
                warn!("Toetsklik niet geladen: {} ({:?})", e, pad);
                None
            }
        }
    };
    // prefix → divisienaam: via de stopnamen, anders via de divisienaam zelf
    // (0.8.3). Per prefix één keer opzoeken, niet per toets.
    let mut prefix_naar_div: std::collections::HashMap<String, Option<String>> = std::collections::HashMap::new();
    for ((prefix, note), paths) in &definition.keyboard_clicks {
        let div_opt = prefix_naar_div.entry(prefix.clone())
            .or_insert_with(|| definition.divisie_voor_prefix(prefix));
        let Some(div) = div_opt.clone() else { misgelopen += 1; continue };
        let mut buf = KeyboardClickBuffer::default();
        if let Some(p) = paths.attack.as_ref() {
            if let Some((l, r, rate)) = laad(p) {
                buf.attack_l = Some(l); buf.attack_r = r; buf.attack_rate = rate;
            }
        }
        if let Some(p) = paths.release.as_ref() {
            if let Some((l, r, rate)) = laad(p) {
                buf.release_l = Some(l); buf.release_r = r; buf.release_rate = rate;
            }
        }
        if buf.attack_l.is_some() || buf.release_l.is_some() {
            buf_map.insert((div.clone(), *note), buf);
            geladen += 1;
        } else {
            misgelopen += 1;
        }
    }
    if geladen > 0 || misgelopen > 0 {
        let mut koppeling: Vec<String> = prefix_naar_div.iter()
            .map(|(p, d)| format!("{}→{}", p, d.as_deref().unwrap_or("?")))
            .collect();
        koppeling.sort();
        info!("Toetsmechaniek: {} toetsen geladen ({} misgelopen); prefix→klavier {:?}",
              geladen, misgelopen, koppeling);
    }
    state.send_audio_command(AudioCommand::RegisterKeyboardClicks(Arc::new(buf_map)));
}

// ========================================================================
// MIDI-leren voor losse CC-regelaars (0.7.104): luisterpositie en
// bijgeluiden-master.
// ========================================================================

/// Begin met leren: het eerstvolgende MIDI CC-bericht wordt gebonden aan
/// dit doel. "listening_position" of "background_gain".
#[tauri::command]
pub fn misc_cc_learn(state: State<AppState>, doel: String) -> Result<(), String> {
    let t = match doel.as_str() {
        "listening_position" => crate::state::MiscCcTarget::ListeningPosition,
        "background_gain" => crate::state::MiscCcTarget::BackgroundGain,
        _ => return Err(format!("Onbekend doel: {}", doel)),
    };
    // Eerst-gezien-waarden wissen: het jitterfilter in de MIDI-handler
    // begint dan met een schone lei (zie misc_cc_learn_seen).
    crate::state::misc_cc_learn_seen().write().clear();
    *crate::state::misc_cc_learning().write() = Some(t);
    *state.misc_cc_learning.write() = Some(t);
    info!("MIDI-leren: wachten op CC voor {:?}", t);
    Ok(())
}

/// Stop met leren zonder iets te binden.
#[tauri::command]
pub fn misc_cc_learn_cancel(state: State<AppState>) -> Result<(), String> {
    *crate::state::misc_cc_learning().write() = None;
    *state.misc_cc_learning.write() = None;
    Ok(())
}

/// Wacht de app nog op een regelaar? Ook onwaar als dezelfde regelaar opnieuw is ingeleerd en de koppeling dus
/// gelijk bleef.
#[tauri::command]
pub fn misc_cc_learn_actief() -> bool {
    crate::state::misc_cc_learning().read().is_some()
}

/// Wis de binding voor een doel.
#[tauri::command]
pub fn misc_cc_clear(state: State<AppState>, doel: String) -> Result<(), String> {
    let t = match doel.as_str() {
        "listening_position" => crate::state::MiscCcTarget::ListeningPosition,
        "background_gain" => crate::state::MiscCcTarget::BackgroundGain,
        _ => return Err(format!("Onbekend doel: {}", doel)),
    };
    crate::state::misc_cc_bindings().write().retain(|b| b.target != t);
    state.misc_cc_bindings.write().retain(|b| b.target != t);
    Ok(())
}

/// Huidige bindingen voor de UI, als lijst `[{target, channel, cc}]`.
#[tauri::command]
pub fn misc_cc_get_bindings(_state: State<AppState>) -> Vec<crate::state::MiscCcBinding> {
    crate::state::misc_cc_bindings().read().clone()
}

/// Haal openstaande CC-wijzigingen op en wis ze; de UI roept dit elke paar
/// honderd ms aan en past de corresponderende schuif aan.
#[tauri::command]
pub fn get_and_clear_misc_cc_pending() -> std::collections::HashMap<String, f32> {
    let mut m = crate::state::misc_cc_pending().write();
    let out = m.iter().map(|(k, v)| {
        let s = match k {
            crate::state::MiscCcTarget::ListeningPosition => "listening_position",
            crate::state::MiscCcTarget::BackgroundGain => "background_gain",
        };
        (s.to_string(), *v)
    }).collect();
    m.clear();
    out
}

/// Toetsmechaniek aan/uit (0.7.102): werkt vanaf de volgende orgellaad
/// (anders zouden we tientallen MB's moeten laden tijdens het spelen).
#[tauri::command]
pub fn set_toetsmechaniek_aan(state: State<AppState>, aan: bool) -> Result<bool, String> {
    let huidige = *state.toetsmechaniek_aan.read();
    *state.toetsmechaniek_aan.write() = aan;
    // Globale atomic voor de MIDI-handler die hem zonder state-arg leest.
    crate::state::TOETSMECHANIEK_AAN.store(aan, std::sync::atomic::Ordering::Relaxed);
    let herladen_nodig = huidige != aan;
    info!("Toetsmechaniek: {} (herladen nodig: {})",
          if aan { "aan" } else { "uit" }, herladen_nodig);
    Ok(herladen_nodig)
}

#[tauri::command]
pub fn get_toetsmechaniek_aan(state: State<AppState>) -> bool {
    *state.toetsmechaniek_aan.read()
}

/// Laad de registermechaniek-WAV's (0.7.99) en stuur ze als klaar-om-te-
/// spelen samples naar de audio-engine. Een lege map wist voorgaande klikken.
fn laad_en_stuur_register_mechaniek(
    state: &AppState,
    clicks: &std::collections::HashMap<u32, vpo_sampler::grandorgue::StopActionClickDef>,
) {
    use crate::audio::StopClickBuffers;
    let output_sr = state.audio_player.read().as_ref()
        .map(|p| *p.sample_rate.read()).unwrap_or(48_000);
    let mut buf_map: std::collections::HashMap<u32, StopClickBuffers> = std::collections::HashMap::new();
    for (stop_id, def) in clicks {
        let (attack_l, attack_r, attack_rate) = match def.attack.as_ref() {
            Some(p) => match vpo_sampler::loader::load_wav(p) {
                Ok(sd) => {
                    let rate = (sd.sample_rate as f64 / output_sr as f64).max(0.01);
                    (Some(std::sync::Arc::new(sd.data.into_f32())),
                     sd.right.map(|r| std::sync::Arc::new(r.into_f32())), rate)
                }
                Err(e) => {
                    warn!("Register-klik (attack) niet geladen voor stop {}: {} ({:?})", stop_id, e, p);
                    (None, None, 1.0)
                }
            },
            None => (None, None, 1.0),
        };
        let (release_l, release_r, release_rate) = match def.release.as_ref() {
            Some(p) => match vpo_sampler::loader::load_wav(p) {
                Ok(sd) => {
                    let rate = (sd.sample_rate as f64 / output_sr as f64).max(0.01);
                    (Some(std::sync::Arc::new(sd.data.into_f32())),
                     sd.right.map(|r| std::sync::Arc::new(r.into_f32())), rate)
                }
                Err(e) => {
                    warn!("Register-klik (release) niet geladen voor stop {}: {} ({:?})", stop_id, e, p);
                    (None, None, 1.0)
                }
            },
            None => (None, None, 1.0),
        };
        buf_map.insert(*stop_id, StopClickBuffers {
            attack_l, attack_r, attack_rate,
            release_l, release_r, release_rate,
        });
    }
    state.send_audio_command(AudioCommand::RegisterStopClicks(std::sync::Arc::new(buf_map)));
}

/// Laad de bijgeluiden-WAV's van `defs` en stuur ze als loop-voices naar de
/// audio-engine. Een lege `defs` wist voorgaande bijgeluiden (orgelwissel).
fn laad_en_stuur_bijgeluiden(state: &AppState, defs: &[vpo_sampler::grandorgue::BackgroundSoundDef], organ_id: &str) {
    let output_sr = state.audio_player.read().as_ref()
        .map(|p| *p.sample_rate.read()).unwrap_or(48_000);
    let mut voices: Vec<crate::background_sounds::BackgroundVoice> = Vec::new();
    for d in defs {
        match vpo_sampler::loader::load_wav(&d.path) {
            Ok(sd) => {
                let data_l = std::sync::Arc::new(sd.data.into_f32());
                let data_r = sd.right.map(|r| std::sync::Arc::new(r.into_f32()));
                let bron_sr = sd.sample_rate as f64;
                let rate = (bron_sr / output_sr as f64).max(0.01);
                voices.push(crate::background_sounds::BackgroundVoice {
                    kind: d.kind,
                    name: d.name.clone(),
                    data_l,
                    data_r,
                    rate,
                    // Blower en ambient opnamen zijn vaak behoorlijk zacht
                    // bedoeld; -12 dB per voice houdt ze onder de registratie.
                    // Speelgoedregisters daarentegen willen vaak behoorlijk
                    // uitkomen (0 dB), zoals je ze in een kerk ook hoort.
                    voice_gain: match d.kind {
                        vpo_sampler::grandorgue::BackgroundSoundKind::Toy => 1.0,
                        _ => 10f32.powf(-12.0 / 20.0),
                    },
                    // Loopgebied uit de smpl-chunk (0.8.86): een motor-opname
                    // is aanloop + loop + staart; alleen het loopgebied mag
                    // rondlopen, anders start de motor elke cyclus opnieuw.
                    loop_start: sd.loop_start.map(|v| v as usize),
                    loop_end: sd.loop_end.map(|v| v as usize),
                });
            }
            Err(e) => {
                warn!("Bijgeluid '{}' niet geladen: {} ({:?})", d.name, e, d.path);
            }
        }
    }
    // Motor standaard UIT bij het laden (0.8.86), zoals op een echt orgel:
    // de organist zet eerst de wind aan. Alleen als de set een motor-opname
    // heeft — zonder blower-voice bestaat de sleutel niet en moet het orgel
    // gewoon klinken (sinds 0.8.81 blokkeert motor-uit nieuwe noten). Vóór de
    // voices sturen, zodat de blower-voice meteen met target 0 start.
    let heeft_blower = voices.iter()
        .any(|v| matches!(v.kind, vpo_sampler::grandorgue::BackgroundSoundKind::Blower));
    // Herlaad van hetzelfde orgel (0.8.89: ASIO-wissel, noodherstel, opnieuw
    // openen) → de motor-stand van de sessie blijft staan; anders stond het
    // orgel na een apparaatwissel stil tot de sleutel weer werd omgezet.
    let herlaad = {
        let mut vorige = state.bijgeluiden_orgel_id.write();
        let zelfde = vorige.as_deref() == Some(organ_id);
        *vorige = Some(organ_id.to_string());
        zelfde
    };
    // 0.8.98: motor standaard AAN bij een nieuw orgel met een blower-opname
    // (Piotr-feedback: "there is blower switch, but I hear nothing"). 0.9.19:
    // ook zonder blower-opname start de (virtuele) sleutel AAN — motor uit
    // blokkeert nieuwe noten (0.8.81), dus een set zonder motor-opname klonk
    // na het laden helemaal niet. Herlaad behoudt de stand van de organist.
    let motor_aan = motor_start_aan(herlaad, *state.blower_active.read());
    *state.blower_active.write() = motor_aan;
    state.send_audio_command(AudioCommand::SetBlowerActive(motor_aan));
    let n_loops = voices.iter().filter(|v| v.loop_start.is_some() && v.loop_end.is_some()).count();
    {
        info!("Bijgeluiden: {} voices, {} met loop-punten; motor start {}",
            voices.len(), n_loops,
            match (herlaad, motor_aan) {
                (true, true) => "aan (herlaad, stand behouden)",
                (true, false) => "uit (herlaad, stand behouden)",
                (false, _) => if heeft_blower { "aan" } else { "aan (geen motor-opname, sleutel virtueel)" },
            });
    }
    // Altijd sturen, ook leeg — anders blijven de bijgeluiden van een
    // vorig orgel doorlopen bij een wissel.
    state.send_audio_command(AudioCommand::SetBackgroundVoices(Box::new(crate::background_sounds::actief_maken(voices))));
}

/// Startstand van de motor bij het laden: een herlaad van hetzelfde orgel
/// behoudt de stand van de sessie, een nieuw orgel start altijd aan (ook
/// zonder blower-opname; met motor uit zou geen enkele noot klinken).
pub(crate) fn motor_start_aan(herlaad: bool, huidige_stand: bool) -> bool {
    if herlaad { huidige_stand } else { true }
}

/// Bijgeluiden-master-volume (0.7.97): lineaire gain op alle bijgeluiden
/// samen. 0.0 = helemaal stil, 1.0 = volledig, max 4.0 (+12 dB) voor
/// gebruikers die liever een duidelijke motor horen.
#[tauri::command]
pub fn set_background_gain(state: State<AppState>, gain_lineair: f32) -> Result<(), String> {
    let g = if gain_lineair.is_finite() { gain_lineair.clamp(0.0, 4.0) } else { 1.0 };
    *state.background_gain.write() = g;
    state.send_audio_command(AudioCommand::SetBackgroundGain { gain_lineair: g });
    Ok(())
}

/// Huidige bijgeluiden-master-volume (0..4, lineair).
#[tauri::command]
pub fn get_background_gain(state: State<AppState>) -> f32 {
    *state.background_gain.read()
}

/// Eigen volumes (0.8.94) voor motor, toetsmechaniek en registerklikken,
/// lineair 0..4 en relatief t.o.v. de bijgeluiden-schuif. Zo kan een motor
/// die in de opname veel luider staat dan de toetsklikken apart zachter.
pub fn set_mechanics_gains_inner(state: &AppState, motor: f32, keys: f32, stops: f32) -> [f32; 3] {
    let schoon = |g: f32| if g.is_finite() { g.clamp(0.0, 4.0) } else { 1.0 };
    let mg = [schoon(motor), schoon(keys), schoon(stops)];
    *state.mechanics_gains.write() = mg;
    state.send_audio_command(AudioCommand::SetMechanicsGains { motor: mg[0], keys: mg[1], stops: mg[2] });
    mg
}

#[tauri::command]
pub fn set_mechanics_gains(state: State<AppState>, motor: f32, keys: f32, stops: f32) -> [f32; 3] {
    set_mechanics_gains_inner(&state, motor, keys, stops)
}

#[tauri::command]
pub fn get_mechanics_gains(state: State<AppState>) -> [f32; 3] {
    *state.mechanics_gains.read()
}

/// Motor-knop (0.7.97): true = blower-voices actief, false = fade uit.
/// Ambient blijft altijd aan.
#[tauri::command]
pub fn set_blower_active(state: State<AppState>, active: bool) -> Result<(), String> {
    *state.blower_active.write() = active;
    state.send_audio_command(AudioCommand::SetBlowerActive(active));
    Ok(())
}

/// Staat de motor aan?
#[tauri::command]
pub fn get_blower_active(state: State<AppState>) -> bool {
    *state.blower_active.read()
}

/// Speelgoedregister aan/uit (0.7.98): Cymbelstern, Vogelsang, Cuculus en
/// soortgelijke. Werkt live, zonder herlaad. State wordt per orgel bewaard.
#[tauri::command]
pub fn set_toy_active(state: State<AppState>, name: String, active: bool) -> Result<(), String> {
    state.toys_active.write().insert(name.clone(), active);
    state.send_audio_command(AudioCommand::SetToyActive { name, active });
    Ok(())
}

/// Aan/uit-staat van alle speelgoedregisters van dit orgel.
#[tauri::command]
pub fn get_toys_active(state: State<AppState>) -> std::collections::HashMap<String, bool> {
    state.toys_active.read().clone()
}

/// Audio-uitgangen per bijgeluid-soort (0.8.82). kind:
/// 0=motor (blower), 1=omgevingsruis (ambient), 2=effectregisters (toy),
/// 3=tremulantruis. `channels` is 0-gebaseerde kanaalindexen (meestal [0,1]
/// voor front L/R; op surround-opstellingen kies je bv. [2,3]). Leeg of
/// ongeldig valt terug op [0,1]. Wordt per orgel opgeslagen.
#[tauri::command]
pub fn set_background_channels(state: State<AppState>, kind: u8, channels: Vec<u16>) -> Result<(), String> {
    if kind as usize >= 4 { return Err("Onbekend bijgeluid-soort".into()); }
    let kept = if channels.is_empty() { vec![0, 1] } else { channels.clone() };
    state.background_channels.write()[kind as usize] = kept.clone();
    state.send_audio_command(AudioCommand::SetBackgroundChannels { kind, channels: kept });
    Ok(())
}

#[tauri::command]
pub fn get_background_channels(state: State<AppState>) -> [Vec<u16>; 4] {
    state.background_channels.read().clone()
}

/// Globale toonhoogte-correctie in cents (0.8.84). Range -200..+200.
/// Nul = geen correctie. Werkt op elke klinkende en komende noot door
/// de voice.rate met 2^(cents/1200) te vermenigvuldigen. Vooral bedoeld
/// voor samplesets met een afwijkende base-pitch die niet in de ODF staat
/// (Landau-demo gaf valse noten die hiermee rechtgezet kunnen worden).
#[tauri::command]
pub fn set_pitch_offset_cents(state: State<AppState>, cents: f32) -> Result<(), String> {
    let c = if cents.is_finite() { cents.clamp(-200.0, 200.0) } else { 0.0 };
    *state.pitch_offset_cents.write() = c;
    state.send_audio_command(AudioCommand::SetPitchOffsetCents(c));
    Ok(())
}

#[tauri::command]
pub fn get_pitch_offset_cents(state: State<AppState>) -> f32 {
    *state.pitch_offset_cents.read()
}

/// Nagalm inkorten: de uitklank van een losgelaten pijp dooft binnen `ms` milliseconden uit (200 tot
/// 8000). 0 = uit. Geldt meteen voor elke toets die daarna wordt losgelaten; per orgel bewaard.
#[tauri::command]
pub fn set_uitklank_ms(ms: u32) -> u32 {
    let waarde = crate::audio::zet_uitklank_ms(ms);
    info!("Nagalm inkorten: {}", if waarde == 0 { "uit".to_string() } else { format!("{waarde} ms") });
    waarde
}

#[tauri::command]
pub fn get_uitklank_ms() -> u32 {
    crate::audio::uitklank_ms()
}

/// Automatisch bijstemmen (0.8.85). Standaard aan: elke pijp wordt via de
/// retune-tabel op zijn gelijkzwevende target gebracht, los van de
/// temperament-vlag. Nodig voor samplesets zonder expliciete pitch-info in de
/// ODF (Landau-demo); daar klonken anders veel pijpen vals omdat de WAV-
/// smpl-chunk de enige meting was en de retune-vlag daar standaard uit stond.
/// Alleen uitzetten als je bewust de bestandstoon wil horen.
#[tauri::command]
pub fn set_auto_retune(state: State<AppState>, on: bool) -> Result<(), String> {
    *state.auto_retune.write() = on;
    state.send_audio_command(AudioCommand::SetAutoRetune(on));
    Ok(())
}

#[tauri::command]
pub fn get_auto_retune(state: State<AppState>) -> bool {
    *state.auto_retune.read()
}

/// Instelwizard (0.8.90): moet de UI de wizard starten voor het zojuist
/// geladen orgel? Eénmalig: de vlag wordt bij het lezen gewist.
#[tauri::command]
pub fn take_setup_wizard_pending(state: State<AppState>) -> bool {
    let mut p = state.setup_wizard_pending.write();
    let was = *p;
    *p = false;
    info!("Instelwizard-vlag opgevraagd: {}", was);
    was
}

/// Diagnoseregel vanuit de UI in het app-log (0.8.90).
#[tauri::command]
pub fn ui_log(msg: String) { info!("UI: {}", msg); }

/// Wizard doorlopen of overgeslagen: bij de volgende opslag gaat dit mee.
#[tauri::command]
pub fn set_setup_wizard_done(state: State<AppState>) -> Result<(), String> {
    *state.setup_wizard_done.write() = true;
    Ok(())
}

/// Live volume van een perspectief in dB.
#[tauri::command]
pub fn set_perspective_gain(state: State<AppState>, name: String, gain_db: f32) -> Result<(), String> {
    do_set_perspective_gain(&state, &name, gain_db)
}

#[tauri::command]
pub fn get_audio_devices(state: State<AppState>) -> Result<Vec<AudioDeviceDto>, String> {
    let devices = state.list_audio_devices();
    Ok(devices.into_iter().map(|d| AudioDeviceDto {
        name: d.name,
        is_default: d.is_default,
        sample_rates: d.sample_rates,
        channels: d.channels,
    }).collect())
}

/// De opgeslagen keuze voor de audio-uitgang, zoals de app hem bij de start gebruikt.
#[derive(Debug, Serialize, PartialEq)]
pub struct AudioOutputPrefsDto {
    pub host: Option<String>,
    /// Welke driver de audio-engine bij een lege host kiest.
    pub default_host: String,
    pub device: Option<String>,
    /// None = de standaard van de driver.
    pub buffer_frames: Option<u32>,
    /// None = de standaard van het apparaat.
    pub sample_rate: Option<u32>,
}

impl AudioOutputPrefsDto {
    fn uit(prefs: &crate::state::AudioPrefs) -> Self {
        Self {
            host: prefs.host.clone().filter(|h| !h.is_empty()),
            default_host: cpal::default_host().id().name().to_string(),
            device: prefs.device.clone().filter(|d| !d.is_empty()),
            buffer_frames: prefs.buffer_frames.filter(|&b| b > 0),
            sample_rate: prefs.sample_rate.filter(|&r| r > 0),
        }
    }
}

/// De opgeslagen audio-uitgang uit `audio_config.json`: de enige bron voor wat het
/// instellingenscherm als gekozen uitgang toont. Dit is niet hetzelfde als de status
/// (`get_status`): vlak na de start draait een ASIO-keuze nog even op de standaarduitgang.
/// Tot nu toe hield de interface een eigen kopie bij in localStorage, die kon afwijken
/// van wat de app werkelijk start.
#[tauri::command]
pub fn get_audio_output_prefs(state: State<AppState>) -> AudioOutputPrefsDto {
    AudioOutputPrefsDto::uit(&crate::state::load_audio_prefs(&state.app_data_dir))
}

/// List available audio hosts/drivers (e.g. "WASAPI"; "ASIO" when built with the asio feature).
#[tauri::command]
pub fn list_audio_hosts(state: State<AppState>) -> Vec<String> {
    state.list_audio_hosts()
}

/// List output devices for a given host (None = default host).
#[tauri::command]
pub fn list_output_devices(state: State<AppState>, host: Option<String>) -> Result<Vec<AudioDeviceDto>, String> {
    let devices = state.list_audio_devices_for_host(host.as_deref());
    Ok(devices.into_iter().map(|d| AudioDeviceDto {
        name: d.name,
        is_default: d.is_default,
        sample_rates: d.sample_rates,
        channels: d.channels,
    }).collect())
}

/// Switch the audio output host/device/buffer and persist the choice.
/// Retourneert een eerlijke `SwitchOutcome`: de frontend herlaadt het orgel
/// wanneer `player_rebuilt` en markeert het profiel pas actief bij `switched`.
/// Async + spawn_blocking: de wissel kan (met retry-ladder en orgel-herlaad)
/// seconden duren en mag de webview-IPC niet bevriezen.
#[tauri::command]
pub async fn set_audio_output(
    state: State<'_, AppState>,
    host: Option<String>,
    device: Option<String>,
    buffer_frames: Option<u32>,
    // sample_rate: gevraagde samplerate in Hz (0.7.48); None = apparaatstandaard.
    sample_rate: Option<u32>,
) -> Result<crate::state::SwitchOutcome, String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        st.switch_audio_output(crate::audio::AudioOutputConfig {
            host_name: host,
            device_name: device,
            buffer_frames,
            sample_rate,
        })
    })
    .await
    .map_err(|e| format!("audio-wissel-taak mislukt: {}", e))?
}

/// Scan a sample folder for leading silence in WAV/MP3 files (read-only report).
#[tauri::command]
pub async fn scan_sampleset_silence(directory: String, threshold_db: Option<f32>) -> Result<crate::silence::ScanReport, String> {
    let thr = threshold_db.unwrap_or(-60.0);
    tokio::task::spawn_blocking(move || crate::silence::scan(&directory, thr))
        .await
        .map_err(|e| format!("scan task failed: {}", e))
}

/// Trim leading silence from all WAV/MP3 files in a sample folder.
/// Originals are backed up to a sibling "<name>_backup" folder first.
#[tauri::command]
pub async fn trim_sampleset_silence(directory: String, threshold_db: Option<f32>, preroll_ms: Option<f32>) -> Result<crate::silence::TrimReport, String> {
    let thr = threshold_db.unwrap_or(-60.0);
    let pre = preroll_ms.unwrap_or(5.0);
    tokio::task::spawn_blocking(move || crate::silence::trim(&directory, thr, pre))
        .await
        .map_err(|e| format!("trim task failed: {}", e))
}

/// Scan a sample folder: which WAVs lack a loop and which can get one (read-only).
#[tauri::command]
pub async fn scan_sampleset_loops(directory: String) -> Result<crate::loop_tool::LoopScanReport, String> {
    tokio::task::spawn_blocking(move || crate::loop_tool::scan(&directory))
        .await
        .map_err(|e| format!("loop scan task failed: {}", e))
}

/// Detect a sustain loop in each WAV, bake a crossfade at the seam, and write the
/// loop into the WAV `smpl` chunk. Originals are backed up to "<name>_loopbackup".
/// `only_missing` (default true) skips files that already have a loop.
#[tauri::command]
pub async fn apply_sampleset_loops(directory: String, only_missing: Option<bool>) -> Result<crate::loop_tool::LoopApplyReport, String> {
    let only = only_missing.unwrap_or(true);
    tokio::task::spawn_blocking(move || crate::loop_tool::apply(&directory, only))
        .await
        .map_err(|e| format!("loop apply task failed: {}", e))
}

#[tauri::command]
pub async fn get_midi_devices(state: State<'_, AppState>) -> Result<Vec<MidiDeviceDto>, String> {
    let st = state.inner().clone();
    let devices = tokio::task::spawn_blocking(move || st.list_midi_devices())
        .await
        .map_err(|e| format!("MIDI-apparaten opvragen mislukt: {}", e))?;
    info!("Found {} MIDI devices", devices.len());
    Ok(devices.into_iter().map(|d| {
        let bt = is_bluetooth_midi(&d.name);
        info!("  MIDI device: {} (input={}, output={}, bluetooth={})", d.name, d.is_input, d.is_output, bt);
        MidiDeviceDto {
            name: d.name,
            is_input: d.is_input,
            is_output: d.is_output,
            is_bluetooth: bt,
        }
    }).collect())
}

// === Bluetooth LE MIDI commands ===

/// Bluetooth LE MIDI device DTO for frontend
#[derive(Debug, Clone, Serialize)]
pub struct BleMidiDeviceDto {
    pub id: String,
    pub name: String,
    pub address: String,
    pub rssi: Option<i16>,
    pub connected: bool,
}

/// Initialize BLE MIDI manager (lazy)
fn ensure_ble_manager(state: &State<AppState>) -> Result<(), String> {
    let mut ble = state.ble_midi.write();
    if ble.is_none() {
        let manager = vpo_midi::BleMidiManager::new(state.ble_message_tx.clone())?;
        *ble = Some(manager);
        info!("BLE MIDI manager initialized");
    }
    Ok(())
}

/// Scan for BLE MIDI devices for ~5 seconds
/// Async to avoid blocking the UI during the scan duration.
#[tauri::command]
pub async fn scan_ble_midi(state: State<'_, AppState>) -> Result<Vec<BleMidiDeviceDto>, String> {
    ensure_ble_manager(&state)?;
    // Clone manager handle so we can move into spawn_blocking
    let ble_handle = state.ble_midi.clone();
    let result = tokio::task::spawn_blocking(move || {
        let ble = ble_handle.read();
        let manager = ble.as_ref().ok_or("BLE manager not initialized")?;
        manager.scan(5000)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))??;

    Ok(result.into_iter().map(|d| BleMidiDeviceDto {
        id: d.id, name: d.name, address: d.address, rssi: d.rssi, connected: d.connected,
    }).collect())
}

/// Connect to a BLE MIDI device by ID
#[tauri::command]
pub async fn connect_ble_midi(state: State<'_, AppState>, device_id: String) -> Result<String, String> {
    ensure_ble_manager(&state)?;
    let ble_handle = state.ble_midi.clone();
    tokio::task::spawn_blocking(move || {
        let ble = ble_handle.read();
        let manager = ble.as_ref().ok_or("BLE manager not initialized")?;
        manager.connect(&device_id)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Disconnect a BLE MIDI device
#[tauri::command]
pub async fn disconnect_ble_midi(state: State<'_, AppState>, device_id: String) -> Result<(), String> {
    let ble_handle = state.ble_midi.clone();
    tokio::task::spawn_blocking(move || {
        let ble = ble_handle.read();
        if let Some(manager) = ble.as_ref() {
            manager.disconnect(&device_id)?;
        }
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Get list of currently connected BLE MIDI devices
#[tauri::command]
pub fn get_connected_ble_midi(state: State<AppState>) -> Vec<(String, String)> {
    let ble = state.ble_midi.read();
    ble.as_ref().map(|m| m.connected_devices()).unwrap_or_default()
}

/// Get the BLE MIDI message counter (for activity indicator)
#[tauri::command]
pub fn get_ble_midi_count(state: State<AppState>) -> u64 {
    state.ble_message_count.load(std::sync::atomic::Ordering::Relaxed)
}

/// Refresh MIDI device list and reconnect any newly available devices
/// Useful after pairing a Bluetooth MIDI device while the app is running
#[tauri::command]
pub fn refresh_midi_devices(state: State<AppState>) -> Result<usize, String> {
    info!("Refreshing MIDI device list...");
    // Reconnect to all available devices (this will pick up newly paired BLE devices)
    let count = state.connect_all_midi()?;
    info!("Refreshed: {} MIDI devices connected", count);
    Ok(count)
}

#[tauri::command]
pub fn start_audio(_state: State<AppState>, device_name: Option<String>) -> Result<(), String> {
    if let Some(name) = device_name {
        info!("Starting audio with device: {}", name);
    }
    // Audio is already running (started in AppState::new())
    info!("Audio already running");
    Ok(())
}

#[tauri::command]
pub fn stop_audio(state: State<AppState>) -> Result<(), String> {
    // Paniek buiten de wachtrij om (0.7.74); wist ook de
    // ingedrukte-toetsen-administratie (spooktoetsen zouden bij de volgende
    // trapwissel weer stemmen starten die nooit een NoteOff krijgen).
    state.paniek();
    info!("Audio stopped (all notes off)");
    Ok(())
}

/// Vlak vóór het starten van de update-installer (0.7.40).
///
/// De updater-plugin start de installer en beëindigt het proces daarna met
/// `std::process::exit(0)` — dat draait GEEN Drop-handlers. Zonder deze stap
/// houdt het stervende proces het ASIO/WASAPI-endpoint vast terwijl de
/// installer de exe vervangt en de app herstart: precies het zombie-scenario
/// van sessie 2026-07-18 (nieuwe instantie zonder geluid, apparaat bezet).
///
/// Async + spawn_blocking: `shutdown_and_wait` blokkeert tot ~1,5 s en een
/// sync-command draait op de UI-thread (les 2026-07-29).
#[tauri::command]
pub async fn prepare_for_update(state: State<'_, AppState>) -> Result<(), String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        // Lopende MIDI-take nog wegschrijven: de app sluit hierna niet via het
        // kruisje, dus de close-handler in App.svelte komt er niet meer aan te pas.
        if st.midi_archive.archiving.load(std::sync::atomic::Ordering::Relaxed) {
            if let Some(p) = st.midi_archive_flush(std::time::Duration::from_millis(800)) {
                info!("MIDI-archief vóór de update geschreven: {:?}", p);
            }
        }
        st.paniek();
        let guard = st.audio_player.read();
        if let Some(p) = guard.as_ref() {
            p.shutdown_and_wait(std::time::Duration::from_millis(1500));
            // Vangnet: mislukt het starten van de installer alsnog, dan blijft
            // de app draaien mét een dode audio-thread. Met deze vlag bouwt de
            // bestaande noodherstel-thread (main.rs) de player opnieuw op.
            //
            // De vlag gaat BEWUST pas na 10 seconden aan. Meteen zetten liet de
            // noodherstel-thread (die elke 3 s kijkt) de hele player én alle
            // samples opnieuw opbouwen precies terwijl de installer de
            // bestanden vervangt: zware schijf- en geheugendruk op het moment
            // dat het proces juist netjes moet afsluiten. Bij een geslaagde
            // update is het proces binnen die 10 seconden allang weg en gebeurt
            // er dus niets.
            let vlag = p.restart_needed.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(10));
                vlag.store(true, std::sync::atomic::Ordering::Relaxed);
            });
        }
        drop(guard);
        info!("Klaar voor de update-installer: audio-thread gestopt, apparaat vrij");
        // De updater beëindigt het proces hierna met exit(0): de wachtrij van het
        // logbestand moet dan leeg zijn, anders mist juist deze laatste regel.
        crate::logging::laat_leeglopen(std::time::Duration::from_millis(300));
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))
}

/// Frontend is opgestart (0.7.43): startsein voor de uitgestelde ASIO-wissel
/// in main.rs, die tot nu toe op een vaste 10 s na de processtart wachtte.
#[tauri::command]
pub fn frontend_ready(state: State<AppState>) {
    info!("Frontend gereed gemeld (startsein voor de uitgestelde ASIO-wissel)");
    let (lock, cv) = &*state.frontend_ready;
    *lock.lock() = true;
    cv.notify_all();
}

/// Herstart op verzoek van de gebruiker om de ASIO-driver terug te krijgen
/// (balk "JM-Orgue herstarten"). Tot 0.7.42 deed de backend dit ongevraagd.
#[tauri::command]
pub async fn restart_for_asio(state: State<'_, AppState>) -> Result<(), String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || st.herstart_voor_asio())
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn connect_midi(state: State<'_, AppState>, device_name: String) -> Result<(), String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        info!("Connecting to MIDI device: {}", device_name);
        st.connect_midi(&device_name)?;
        info!("Connected to MIDI device: {}", device_name);
        Ok(())
    })
    .await
    .map_err(|e| format!("MIDI-verbinding mislukt: {}", e))?
}

#[tauri::command]
pub async fn connect_all_midi(state: State<'_, AppState>) -> Result<usize, String> {
    info!("Connecting to all MIDI devices...");
    let st = state.inner().clone();
    let count = tokio::task::spawn_blocking(move || st.connect_all_midi())
        .await
        .map_err(|e| format!("MIDI-verbinding mislukt: {}", e))??;
    info!("Connected to {} MIDI devices", count);
    Ok(count)
}

#[tauri::command]
pub fn disconnect_midi(state: State<AppState>) -> Result<(), String> {
    info!("Disconnecting MIDI devices");
    state.disconnect_midi();
    Ok(())
}

/// Waar draait deze kopie vandaan, en is dat de geïnstalleerde?
///
/// Bedoeld voor één hardnekkige verwarring bij het bijwerken: een update van de
/// Windows-installer schrijft ALTIJD naar de map van de installatie voor de
/// huidige gebruiker (%LOCALAPPDATA%\JM-Orgue). Start je de app vanaf een
/// snelkoppeling die naar een ándere kopie wijst — een oudere installatie voor
/// de hele computer, of een map die iemand ooit heeft gekopieerd — dan lijkt
/// het bijwerken te lukken (de nieuwe versie start zelfs even op), maar bij de
/// volgende start staat het oude versienummer er weer. Met deze gegevens is dat
/// in één oogopslag te zien in Algemene Instellingen.
#[derive(serde::Serialize)]
pub struct InstallatieInfo {
    /// Volledig pad van het draaiende programma.
    pub pad: String,
    /// Pad waar de installer voor deze gebruiker naartoe schrijft (alleen Windows).
    pub installatie_pad: Option<String>,
    /// Draait deze kopie op die plek? None wanneer we het niet kunnen bepalen.
    pub is_installatie: Option<bool>,
}

#[tauri::command]
pub fn installatie_info() -> InstallatieInfo {
    let pad = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    #[cfg(target_os = "windows")]
    {
        // De NSIS-installer van deze app installeert per gebruiker in
        // %LOCALAPPDATA%\JM-Orgue (zie bundle-instellingen); dat is ook waar de
        // updater naartoe schrijft.
        let installatie_pad = std::env::var("LOCALAPPDATA").ok().map(|l| {
            std::path::Path::new(&l)
                .join("JM-Orgue")
                .join("vpo-app.exe")
                .to_string_lossy()
                .to_string()
        });
        let is_installatie = installatie_pad.as_ref().map(|verwacht| {
            // Windows-paden vergelijken zonder op hoofdletters te struikelen.
            pad.to_lowercase() == verwacht.to_lowercase()
        });
        InstallatieInfo { pad, installatie_pad, is_installatie }
    }

    #[cfg(not(target_os = "windows"))]
    {
        // Op Linux en macOS is er geen vaste installatieplek om tegen af te
        // zetten; het pad alleen zegt genoeg.
        InstallatieInfo { pad, installatie_pad: None, is_installatie: None }
    }
}

/// Open een https-URL in de standaardbrowser van de gebruiker (feedback-knop,
/// release-pagina bij een update). Bewust via rundll32 FileProtocolHandler:
/// geen shell-parsing van de URL (cmd /C start zou &-tekens interpreteren) en
/// geen extra plugin-dependency. Alleen https:// toegestaan.
#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Alleen https-URL's kunnen geopend worden".into());
    }
    // Per platform de eigen opener. Windows bewust via rundll32 (geen
    // shell-parsing van &-tekens in de URL); macOS `open`, Linux `xdg-open`.
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", &url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(&url);
        c
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&url);
        c
    };
    cmd.spawn().map_err(|e| format!("Browser openen mislukt: {}", e))?;
    Ok(())
}

// ===== MIDI-uit terugkoppeling (fase 1): registerlampen/display =====

/// Beschikbare MIDI-uitgangspoorten (voor de terugkoppel-poortkeuze).
#[tauri::command]
pub fn feedback_list_outputs(state: State<AppState>) -> Vec<String> {
    state.feedback.lock().list_outputs()
}

/// Eén register-slot uit de UI: id (stop/koppel) + nootnummer (NoteOnOff).
#[derive(serde::Deserialize)]
pub struct FeedbackSlotDto {
    pub id: String,
    #[serde(default)]
    pub note: u8,
}

/// Protocol + poort + kanaal + slot-lijst instellen. `protocol`: "off"/"note"/
/// "lcd"/"johannus". Volgorde van `slots` = register-index (LCD/Johannus).
#[tauri::command]
pub fn feedback_configure(
    state: State<AppState>,
    protocol: String,
    port: Option<String>,
    channel: u8,
    slots: Vec<FeedbackSlotDto>,
    organ_name: String,
) -> Result<(), String> {
    let proto = crate::feedback::FeedbackProtocol::parse(&protocol);
    let slots = slots.into_iter()
        .map(|s| crate::feedback::FeedbackSlot { id: s.id, note: s.note })
        .collect();
    state.feedback.lock().configure(proto, port, channel, slots, organ_name)
}

/// Nieuwe actieve registratie (stop- + koppel-id's) — diff'd en gebatcht gestuurd.
#[tauri::command]
pub fn feedback_apply(state: State<AppState>, active_ids: Vec<String>) {
    state.feedback.lock().apply(&active_ids);
}

/// Alles uit op de console (bij Johannus incl. JOHAS-reset).
#[tauri::command]
pub fn feedback_all_off(state: State<AppState>) {
    state.feedback.lock().all_off();
}

#[tauri::command]
pub fn set_midi_mapping(state: State<AppState>, division: String, channel: Option<u8>, transpose: i8) -> Result<(), String> {
    info!("Setting MIDI mapping for {}: channel={:?}, transpose={}", division, channel, transpose);
    state.set_midi_mapping(&division, channel, transpose);
    Ok(())
}

/// Kort octaaf (C/E) aan of uit voor één klavier (0.7.47). Zie
/// `MidiChannelMapping::short_octave`.
#[tauri::command]
pub fn set_short_octave(state: State<AppState>, division: String, enabled: bool) -> Result<(), String> {
    info!("Kort octaaf voor {}: {}", division, if enabled { "aan" } else { "uit" });
    state.set_short_octave(&division, enabled);
    Ok(())
}

#[tauri::command]
pub fn get_midi_mappings(state: State<AppState>) -> Vec<MidiMappingDto> {
    state.get_midi_mappings().into_iter().map(|m| MidiMappingDto {
        division: m.division,
        channel: m.channel,
        transpose: m.transpose,
        first_midi_note: m.first_midi_note,
        last_midi_note: m.last_midi_note,
        short_octave: m.short_octave,
    }).collect()
}

#[tauri::command]
pub async fn learn_midi_channel(state: State<'_, AppState>, division: String) -> Result<Option<u8>, String> {
    info!("Learning MIDI channel for division: {}", division);
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || st.learn_midi_channel(&division))
        .await
        .map_err(|e| format!("Kanaal inleren mislukt: {}", e))?
}

/// Per MIDI-invoerapparaat een vast kanaal instellen (0.9.26): apparaatnaam →
/// kanaal 0-15. Zo bedienen klavieren die fysiek op hetzelfde kanaal zenden toch
/// verschillende werken. Globaal bewaard.
#[tauri::command]
pub fn set_midi_device_channels(state: State<AppState>, channels: std::collections::HashMap<String, u8>) -> Result<(), String> {
    info!("MIDI per-apparaat kanaaltoewijzing: {} apparaten", channels.len());
    state.set_midi_device_channels(channels);
    Ok(())
}

/// De huidige per-apparaat kanaaltoewijzing (voor de instellingen-UI).
#[tauri::command]
pub fn get_midi_device_channels(state: State<AppState>) -> std::collections::HashMap<String, u8> {
    state.get_midi_device_channels()
}

/// Result of learning a keyboard range
#[derive(Debug, Clone, Serialize)]
pub struct LearnedKeyboardRangeDto {
    pub channel: u8,
    pub first_note: u8,
    pub last_note: u8,
    pub transpose: i8,
}

/// Learn keyboard range for a division (two-note)
/// Press lowest key, then highest key
#[tauri::command]
pub async fn learn_keyboard_range(state: State<'_, AppState>, division: String, first_sample_note: u8) -> Result<Option<LearnedKeyboardRangeDto>, String> {
    info!("Learning keyboard range for division: {} (first_sample_note={})", division, first_sample_note);
    info!("Press the LOWEST key on your keyboard, then the HIGHEST key");

    let st = state.inner().clone();
    let result = tokio::task::spawn_blocking(move || st.learn_keyboard_range(&division, first_sample_note))
        .await
        .map_err(|e| format!("Klavierinleren mislukt: {}", e))??;

    Ok(result.map(|r| LearnedKeyboardRangeDto {
        channel: r.channel,
        first_note: r.first_note,
        last_note: r.last_note,
        transpose: r.transpose,
    }))
}

/// Wacht op een pedaalstand (voor de stapsgewijze trede-inleer-popup): de
/// gebruiker beweegt de trede en houdt hem stil → (kanaal, cc, waarde).
/// `channel`/`cc_num` beperken fase 2 tot dezelfde trede.
#[tauri::command]
pub async fn learn_pedal_position(state: State<'_, AppState>, channel: Option<u8>, cc_num: Option<u8>) -> Result<Option<(u8, u8, u8)>, String> {
    let filter = match (channel, cc_num) {
        (Some(ch), Some(cc)) => Some((ch, cc)),
        _ => None,
    };
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || st.learn_pedal_position(filter))
        .await
        .map_err(|e| format!("Trede-inleren mislukt: {}", e))?
}

/// Pas een via de popup ingeleerde ZWELTREDE toe. Inversie wordt automatisch
/// gedetecteerd (laagste stand gaf hogere CC-waarde dan hoogste stand).
/// Wederzijds exclusief met de generaal crescendo (laatst ingeleerd wint) —
/// via de gedeelde helper `claim_pedal_cc`; de verdrongen koppeling gaat terug
/// naar de UI zodat de popup meldt wat er is overgenomen.
#[tauri::command]
pub fn apply_learned_swell(state: State<AppState>, division: String, division_index: u8, channel: u8, cc_num: u8, low_val: u8, high_val: u8) -> Result<Vec<crate::state::DisplacedPedalBinding>, String> {
    use crate::state::{PedalCcKind, SwellBinding};
    let (min_val, max_val, invert) = if low_val <= high_val {
        (low_val, high_val, false)
    } else {
        (high_val, low_val, true)
    };
    let verdrongen = state.claim_pedal_cc(PedalCcKind::Swell, channel, cc_num);
    let binding = SwellBinding {
        division_name: division.clone(),
        division_index,
        channel,
        cc_num,
        min_val,
        max_val,
        invert,
        // De trede staat nu in de hoogste stand (laatste inleerstap).
        last_value: Some(high_val),
    };
    let mut bindings = state.swell_bindings.write();
    bindings.retain(|b| b.division_name != division);
    bindings.push(binding);
    info!("Zweltrede ingeleerd via popup: {} → CC{} kanaal {} bereik {}-{}{}",
        division, cc_num, channel + 1, min_val, max_val, if invert { " (geïnverteerd)" } else { "" });
    Ok(verdrongen)
}

/// Pas een via de popup ingeleerde CRESCENDOTREDE toe (zelfde inversie-detectie).
/// Verdringt zwelkoppelingen op dezelfde (kanaal, CC) via de gedeelde helper en
/// meldt ze terug aan de UI.
#[tauri::command]
pub fn apply_learned_crescendo(state: State<AppState>, channel: u8, cc_num: u8, low_val: u8, high_val: u8) -> Result<Vec<crate::state::DisplacedPedalBinding>, String> {
    use crate::state::PedalCcKind;
    let (min_val, max_val, invert) = if low_val <= high_val {
        (low_val, high_val, false)
    } else {
        (high_val, low_val, true)
    };
    *state.crescendo_binding.write() = Some((channel, cc_num, min_val, max_val, invert));
    // Wederzijds exclusief (gedeelde helper, logt zelf) + expressie-reset
    // (zie learn_crescendo_pedal).
    let verdrongen = state.claim_pedal_cc(PedalCcKind::Crescendo, channel, cc_num);
    // Via de kern: claims los, trede-registers weg, DTO-vlaggen en voice-sync
    // (een ruwe stage-write liet trede-registers met lege teller staan).
    let _ = state.apply_crescendo_stage(0);
    state.send_audio_command(AudioCommand::SetMasterExpression(1.0));
    info!("Crescendotrede ingeleerd via popup: CC{} kanaal {} bereik {}-{}{}",
        cc_num, channel + 1, min_val, max_val, if invert { " (geïnverteerd)" } else { "" });
    Ok(verdrongen)
}

/// Wacht op één toetsaanslag (voor de stapsgewijze klavier-inleer-popup).
/// Geeft (kanaal, noot) terug, of None bij time-out (20 s).
#[tauri::command]
pub async fn learn_keyboard_note(state: State<'_, AppState>) -> Result<Option<(u8, u8)>, String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || st.learn_single_note())
        .await
        .map_err(|e| format!("Klavierinleren mislukt: {}", e))?
}

/// Breekt het wachten op een toets af (Annuleren bij "Speel twee toetsen").
#[tauri::command]
pub fn cancel_keyboard_note_learn() {
    crate::state::een_toets_leren_afbreken();
}

/// Pas een via de popup ingeleerd toetsbereik toe: zelfde transpose-logica als
/// het klassieke twee-noten-inleren (laagste noot → first_sample_note).
#[tauri::command]
pub fn apply_learned_keyboard_range(state: State<AppState>, division: String, channel: u8, low: u8, high: u8, first_sample_note: u8) -> Result<LearnedKeyboardRangeDto, String> {
    use crate::state::MidiChannelMapping;
    let (low, high) = if low <= high { (low, high) } else { (high, low) };
    let transpose = (first_sample_note as i16 - low as i16) as i8;
    let mut mappings = state.get_midi_mappings();
    if let Some(m) = mappings.iter_mut().find(|m| m.division == division) {
        m.channel = Some(channel);
        m.first_midi_note = Some(low);
        m.last_midi_note = Some(high);
        m.transpose = transpose;
    } else {
        mappings.push(MidiChannelMapping {
            division: division.clone(),
            channel: Some(channel),
            transpose,
            first_midi_note: Some(low),
            last_midi_note: Some(high),
            short_octave: false,
        });
    }
    state.set_midi_mappings(mappings);
    info!("Klavier ingeleerd via popup: {} ch={} bereik {}-{} transpose={}", division, channel + 1, low, high, transpose);
    Ok(LearnedKeyboardRangeDto { channel, first_note: low, last_note: high, transpose })
}

/// Preset binding info for frontend
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct PresetBindingDto {
    pub preset_num: u32,
    pub trigger_type: String,  // "note", "cc", "program"
    pub trigger_value: String, // human readable description
}

#[tauri::command]
pub fn get_preset_bindings(state: State<AppState>) -> Vec<PresetBindingDto> {
    use crate::state::MidiPresetTrigger;

    state.get_preset_bindings().into_iter().map(|b| {
        let (trigger_type, trigger_value) = match b.trigger {
            MidiPresetTrigger::Note { channel, note } => {
                let ch = channel.map_or("elk".to_string(), |c| format!("{}", c + 1));
                ("note".to_string(), format!("Note {} (kan. {})", note, ch))
            }
            MidiPresetTrigger::ControlChange { channel, controller, value } => {
                let ch = channel.map_or("Any".to_string(), |c| format!("{}", c + 1));
                ("cc".to_string(), format!("CC{} >= {} (ch {})", controller, value, ch))
            }
            MidiPresetTrigger::ProgramChange { channel, program } => {
                let ch = channel.map_or("Any".to_string(), |c| format!("{}", c + 1));
                ("program".to_string(), format!("PC{} (ch {})", program, ch))
            }
            MidiPresetTrigger::SysEx { ref data } => {
                ("sysex".to_string(), format!("SysEx {}", crate::library::sysex_naar_hex(data)))
            }
            MidiPresetTrigger::ControlChangeBit { channel, controller, bit } => {
                let ch = channel.map_or("Any".to_string(), |c| format!("{}", c + 1));
                ("ccbit".to_string(), format!("CC{} bit {} (ch {})", controller, bit, ch))
            }
        };
        PresetBindingDto {
            preset_num: b.preset_num,
            trigger_type,
            trigger_value,
        }
    }).collect()
}

#[tauri::command]
pub async fn learn_preset_binding(state: State<'_, AppState>, preset_num: u32) -> Result<Option<String>, String> {
    // Buiten de hoofdthread wachten: anders staat het venster stil en ziet de gebruiker de aanwijzing niet.
    info!("Learning MIDI binding for preset: {}", preset_num);
    let st = state.inner().clone();
    let result = tokio::task::spawn_blocking(move || st.learn_preset_binding(preset_num))
        .await
        .map_err(|e| format!("Knop inleren mislukt: {}", e))??;
    Ok(result.map(|_| "Learned".to_string()))
}

#[tauri::command]
pub fn clear_preset_binding(state: State<AppState>, preset_num: u32) {
    info!("Clearing all MIDI bindings for action: {}", preset_num);
    state.clear_preset_bindings_for(preset_num);
}

#[tauri::command]
pub fn poll_preset_trigger(state: State<AppState>) -> Option<u32> {
    // Heartbeat voor de afstandsbediening: zolang SetzerBar (Orgel-tabblad)
    // gemount is komt deze poll elke 100 ms; /action weigert anders met 409.
    *state.preset_poll_seen.write() = Some(std::time::Instant::now());
    state.poll_preset_trigger()
}

/// Setzerstand van een venster vastleggen en aan de andere vensters melden. `bron` is het venster dat meldt, zodat
/// het zijn eigen bericht kan overslaan. Met `alleen_data` zijn alleen de bezette cijfers veranderd (voor de
/// afstandsbediening); dan blijft de stand zoals hij is en gaat er geen bericht uit.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn report_setzer_state(app: tauri::AppHandle, state: State<AppState>, organ: String, level: u8, preset: i32,
    set_mode: bool, data: Vec<bool>, bron: String, alleen_data: bool) {
    use tauri::Emitter;
    if alleen_data {
        state.setzer_mirror.write().data = data;
        return;
    }
    let stand = crate::state::SetzerMirror { organ, level, preset, set_mode, data };
    *state.setzer_mirror.write() = stand.clone();
    let _ = app.emit("jm-orgue:setzer-stand", serde_json::json!({ "stand": stand, "bron": bron }));
}

/// De gedeelde setzerstand, voor een setzerbalk die net in beeld komt.
#[tauri::command]
pub fn get_setzer_state(state: State<AppState>) -> crate::state::SetzerMirror {
    state.setzer_mirror.read().clone()
}

// ============ Handmatig beheer van MIDI-koppelingen ============
// get_preset_bindings geeft alleen een mens-leesbare string; voor de
// bewerken-UI zijn de structurele velden nodig. PresetBindingSaved (het
// opslagformaat) is daarvoor het natuurlijke DTO.

pub(crate) fn preset_binding_to_saved(b: &crate::state::MidiPresetBinding) -> PresetBindingSaved {
    use crate::state::MidiPresetTrigger;
    match b.trigger {
        MidiPresetTrigger::Note { channel, note } => PresetBindingSaved {
            preset_num: b.preset_num,
            trigger_type: "note".to_string(),
            note: Some(note),
            channel,
            controller: None,
            value: None,
            program: None,
            sysex_hex: None,
            bit: None,
        },
        MidiPresetTrigger::ControlChange { channel, controller, value } => PresetBindingSaved {
            preset_num: b.preset_num,
            trigger_type: "cc".to_string(),
            note: None,
            channel,
            controller: Some(controller),
            value: Some(value),
            program: None,
            sysex_hex: None,
            bit: None,
        },
        MidiPresetTrigger::ProgramChange { channel, program } => PresetBindingSaved {
            preset_num: b.preset_num,
            trigger_type: "program".to_string(),
            note: None,
            channel,
            controller: None,
            value: None,
            program: Some(program),
            sysex_hex: None,
            bit: None,
        },
        MidiPresetTrigger::SysEx { ref data } => PresetBindingSaved {
            preset_num: b.preset_num,
            trigger_type: "sysex".to_string(),
            note: None,
            channel: None,
            controller: None,
            value: None,
            program: None,
            sysex_hex: Some(crate::library::sysex_naar_hex(data)),
            bit: None,
        },
        MidiPresetTrigger::ControlChangeBit { channel, controller, bit } => PresetBindingSaved {
            preset_num: b.preset_num,
            trigger_type: "ccbit".to_string(),
            note: None,
            channel,
            controller: Some(controller),
            value: None,
            program: None,
            sysex_hex: None,
            bit: Some(bit),
        },
    }
}

pub(crate) fn saved_to_preset_binding(b: &PresetBindingSaved) -> Result<crate::state::MidiPresetBinding, String> {
    use crate::state::{MidiPresetBinding, MidiPresetTrigger};
    let trigger = match b.trigger_type.as_str() {
        "note" => MidiPresetTrigger::Note {
            channel: b.channel.map(|c| c.min(15)),
            note: b.note.ok_or("Nootnummer ontbreekt")?.min(127),
        },
        "cc" => MidiPresetTrigger::ControlChange {
            channel: b.channel.map(|c| c.min(15)),
            controller: b.controller.ok_or("CC-nummer ontbreekt")?.min(127),
            value: b.value.unwrap_or(64).min(127),
        },
        "program" => MidiPresetTrigger::ProgramChange {
            channel: b.channel.map(|c| c.min(15)),
            program: b.program.ok_or("Programmanummer ontbreekt")?.min(127),
        },
        "sysex" => MidiPresetTrigger::SysEx {
            data: crate::library::hex_naar_sysex(
                b.sysex_hex.as_deref().ok_or("SysEx-inhoud ontbreekt")?)?,
        },
        "ccbit" => MidiPresetTrigger::ControlChangeBit {
            channel: b.channel.map(|c| c.min(15)),
            controller: b.controller.ok_or("CC-nummer ontbreekt")?.min(127),
            bit: b.bit.unwrap_or(0).min(6),
        },
        other => return Err(format!("Onbekend triggertype '{}'", other)),
    };
    Ok(MidiPresetBinding { preset_num: b.preset_num, trigger })
}

/// Alle actie-koppelingen structureel (voor de handmatige bewerken-UI).
#[tauri::command]
pub fn get_preset_bindings_full(state: State<AppState>) -> Vec<PresetBindingSaved> {
    state.get_preset_bindings().iter().map(preset_binding_to_saved).collect()
}

/// Voeg handmatig een koppeling toe (zelfde regels als inleren: max 4 per
/// actie, duplicaten geweigerd). Retourneert de bijgewerkte volledige lijst.
#[tauri::command]
pub fn add_preset_binding_manual(state: State<AppState>, binding: PresetBindingSaved) -> Result<Vec<PresetBindingSaved>, String> {
    let b = saved_to_preset_binding(&binding)?;
    info!("Handmatige MIDI-koppeling toevoegen voor actie {}: {:?}", b.preset_num, b.trigger);
    state.add_preset_binding(b)?;
    Ok(state.get_preset_bindings().iter().map(preset_binding_to_saved).collect())
}

/// Verwijder één koppeling: de `index`-de (0-based) binding van deze actiecode.
#[tauri::command]
pub fn remove_preset_binding(state: State<AppState>, preset_num: u32, index: usize) -> Result<Vec<PresetBindingSaved>, String> {
    info!("MIDI-koppeling #{} voor actie {} verwijderen", index + 1, preset_num);
    state.remove_preset_binding_at(preset_num, index)?;
    Ok(state.get_preset_bindings().iter().map(preset_binding_to_saved).collect())
}

/// Vervang één koppeling in-place (bewerken in de UI).
#[tauri::command]
pub fn update_preset_binding(state: State<AppState>, preset_num: u32, index: usize, binding: PresetBindingSaved) -> Result<Vec<PresetBindingSaved>, String> {
    let b = saved_to_preset_binding(&binding)?;
    info!("MIDI-koppeling #{} voor actie {} bijwerken naar {:?}", index + 1, preset_num, b.trigger);
    state.replace_preset_binding_at(preset_num, index, b)?;
    Ok(state.get_preset_bindings().iter().map(preset_binding_to_saved).collect())
}

/// Zet handmatig kanaal + CC voor de zwelkast van een divisie (het handmatige
/// alternatief voor 'Leer pedaal'). Kanaal is 0-based (wire), zoals overal.
/// Dezelfde exclusiviteit als de inleer-popup (claim_pedal_cc): een crescendo
/// op deze CC vervalt en wordt aan de UI gemeld — vroeger ontstonden hier twee
/// koppelingen op dezelfde CC waarvan er stilletjes één dood was.
#[tauri::command]
pub fn set_swell_binding_manual(state: State<AppState>, division: String, division_index: u8, channel: u8, cc_num: u8) -> Result<Vec<crate::state::DisplacedPedalBinding>, String> {
    info!("Handmatige zwelkast-koppeling voor {}: kanaal {} CC{}", division, channel + 1, cc_num);
    Ok(state.set_swell_binding_manual(&division, division_index, channel.min(15), cc_num.min(127)))
}

/// Zet handmatig kanaal + CC voor de generaal-crescendo. Bestaand bereik en
/// invert blijven behouden. Verdringt zwelkoppelingen op dezelfde (kanaal, CC)
/// via de gedeelde helper en meldt ze terug aan de UI.
#[tauri::command]
pub fn set_crescendo_binding_manual(state: State<AppState>, channel: u8, cc_num: u8) -> Result<Vec<crate::state::DisplacedPedalBinding>, String> {
    use crate::state::PedalCcKind;
    let (ch, cc) = (channel.min(15), cc_num.min(127));
    info!("Handmatige crescendo-koppeling: kanaal {} CC{}", ch + 1, cc);
    {
        let mut b = state.crescendo_binding.write();
        // Bereik en spiegelbeeld horen bij een fysieke trede: alleen behouden
        // als (kanaal, CC) gelijk blijft; een andere trede begint op 0..127
        // zonder spiegel (0.7.44 — erfde eerder het bereik van de vorige trede).
        let (mn, mx, inv) = match *b {
            Some((och, occ, mn, mx, inv)) if och == ch && occ == cc => (mn, mx, inv),
            _ => (0, 127, false),
        };
        *b = Some((ch, cc, mn, mx, inv));
    }
    let verdrongen = state.claim_pedal_cc(PedalCcKind::Crescendo, ch, cc);
    // Deze CC is vanaf nu exclusief crescendo; een eerdere expressie-demping
    // van dezelfde pedaal (CC7/11-fallback) zou anders blijvend hangen.
    state.send_audio_command(AudioCommand::SetMasterExpression(1.0));
    Ok(verdrongen)
}

/// Zet handmatig het toetsenbereik (laagste/hoogste MIDI-noot) van een divisie.
#[tauri::command]
pub fn set_midi_mapping_range(state: State<AppState>, division: String, first_midi_note: Option<u8>, last_midi_note: Option<u8>) -> Result<(), String> {
    info!("Handmatig toetsenbereik voor {}: {:?}..{:?}", division, first_midi_note, last_midi_note);
    state.set_midi_mapping_range(&division, first_midi_note.map(|n| n.min(127)), last_midi_note.map(|n| n.min(127)));
    Ok(())
}

/// Async + spawn_blocking (zoals set_audio_output): een load duurt bij een
/// grote set 30-60 s en nam voorheen als sync-command de UI-thread in beslag —
/// alle vensters "Niet reagerend", geen voortgangs-events, en samen met de
/// load_switch_gate bevroor dat de hele app tijdens audio-wissels.
#[tauri::command]
pub async fn load_organ(state: State<'_, AppState>, path: String) -> Result<OrganInfoDto, String> {
    let st = state.inner().clone();
    // Nieuwe load begint zonder annuleringsverzoek. Een eerdere stale `true`
    // zou anders meteen weer afbreken.
    st.load_annulering.store(false, std::sync::atomic::Ordering::Relaxed);
    tokio::task::spawn_blocking(move || do_load_organ(&st, &path))
        .await
        .map_err(|e| format!("orgel-laadtaak mislukt: {}", e))?
}

/// Source inspection uses the same deterministic importer options as project
/// compilation, while restoring the running organ's process-wide parser flags.
fn project_import<T>(state: &AppState, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    struct Restore(crate::orgelvlaggen::OrgelVlaggen);
    impl Drop for Restore { fn drop(&mut self) { self.0.zet_importers(); } }
    let _restore = Restore(*state.orgel_vlaggen.read());
    crate::orgelvlaggen::OrgelVlaggen::NIEUW.zet_importers();
    work()
}

pub fn inspect_organ_project_source_inner(state: &AppState, path: &str, package_root: Option<&str>) -> Result<crate::organ_project::SourceCatalog, String> {
    let _gate = state.load_switch_gate.lock();
    let saved = crate::import_pakketroot::opgeslagen(&state.app_data_dir, path);
    let saved = saved.as_ref().map(|p| p.to_string_lossy());
    let root = package_root.or(saved.as_deref());
    project_import(state, || crate::organ_project::inspect_source(path, root)).map_err(|reason| {
        let length = std::fs::metadata(path).map(|meta| meta.len().to_string())
            .unwrap_or_else(|_| "onbekend".into());
        format!("{reason}\nJM-Orgue {} · bron: {path} · bytes: {length} · pakketmap: {}",
            env!("CARGO_PKG_VERSION"), root.unwrap_or("automatisch zoeken"))
    })
}

#[tauri::command]
pub async fn inspect_organ_project_source(state: State<'_, AppState>, path: String, package_root: Option<String>) -> Result<crate::organ_project::SourceCatalog, String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || inspect_organ_project_source_inner(&st, &path, package_root.as_deref()))
        .await.map_err(|e| format!("Brononderzoek mislukt: {e}"))?
}

#[tauri::command]
pub async fn read_organ_project(path: String) -> Result<crate::organ_project::OrganProject, String> {
    tokio::task::spawn_blocking(move || crate::organ_project::load_project(&path))
        .await.map_err(|e| format!("Project openen mislukt: {e}"))?
}

fn apply_saved_package_roots(state: &AppState, project: &mut crate::organ_project::OrganProject, project_path: &str) {
    let parent = Path::new(project_path).parent().unwrap_or(Path::new("."));
    for source in &mut project.sources {
        if source.package_root.is_none() {
            let path = parent.join(&source.path);
            source.package_root = crate::import_pakketroot::opgeslagen(&state.app_data_dir, &path.to_string_lossy())
                .map(|p| p.to_string_lossy().into_owned());
        }
    }
}

pub fn save_organ_project_inner(state: &AppState, path: &str, mut project: crate::organ_project::OrganProject) -> Result<crate::organ_project::OrganProject, String> {
    let _gate = state.load_switch_gate.lock();
    apply_saved_package_roots(state, &mut project, path);
    project_import(state, || crate::organ_project::save_project(path, project))
}

#[tauri::command]
pub async fn save_organ_project(state: State<'_, AppState>, path: String, project: crate::organ_project::OrganProject) -> Result<crate::organ_project::OrganProject, String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || save_organ_project_inner(&st, &path, project))
        .await.map_err(|e| format!("Project opslaan mislukt: {e}"))?
}

/// Signaleer de lopende orgelload om af te breken. Werkt alleen zolang de
/// lader nog in zijn eigen voorbereiding zit (parse + pakketresolutie); zodra
/// de audio-engine wordt omgezet (eerste `AllNotesOff`) kan er niet meer
/// veilig teruggedraaid worden en wordt het verzoek genegeerd.
#[tauri::command]
pub fn cancel_load(state: State<AppState>) {
    state.load_annulering.store(true, std::sync::atomic::Ordering::Relaxed);
    info!("Annulering van orgelload gevraagd");
}

/// Standaardfout wanneer een load tussen fasen is afgebroken.
pub(crate) fn melding_geannuleerd() -> String {
    "[geannuleerd] Laden afgebroken op jouw verzoek".to_string()
}

/// Importverslag vooraf (geen orgel wordt vervangen): wat belooft de definitie,
/// welke samplepakketten zijn er, en wat zou er laden? De UI toont dit vóór het
/// laden wanneer een essentiële klankafhankelijkheid ontbreekt.
#[tauri::command]
pub async fn import_preflight(state: State<'_, AppState>, path: String) -> Result<vpo_sampler::ImportReport, String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || preflight_verslag(&st, &path))
        .await
        .map_err(|e| format!("preflight mislukt: {}", e))
}

/// Verslag zonder iets te laden of te vervangen. Alleen Hauptwerk/CODM kent
/// pakketafhankelijkheden; andere formaten (GrandOrgue, map) zijn altijd volledig.
pub fn preflight_verslag(state: &AppState, path: &str) -> vpo_sampler::ImportReport {
    let path = crate::library::pad_notatie(path);
    let odf_path = Path::new(&path);
    // Alleen CODM kent pakketafhankelijkheden die vooraf te controleren zijn;
    // voor GrandOrgue en volledige Hauptwerk-ODF's zou een preflight de (soms
    // 50 MB grote) definitie twee keer bouwen. Die geven hun verslag bij het laden.
    let is_codm = vpo_sampler::is_hauptwerk_path(odf_path)
        && std::fs::File::open(odf_path)
            .and_then(|mut f| {
                use std::io::Read;
                let mut kop = vec![0u8; 4096];
                let n = f.read(&mut kop)?;
                kop.truncate(n);
                Ok(vpo_sampler::hauptwerk_codm::is_codm(&String::from_utf8_lossy(&kop)))
            })
            .unwrap_or(false);
    if !is_codm {
        return vpo_sampler::ImportReport::uit_definitie("niet-gecontroleerd", "", &path, "", 0, 0, 0);
    }
    let root = crate::import_pakketroot::opgeslagen(&state.app_data_dir, &path);
    // Snelle variant: zonder de markers van elk samplebestand te lezen.
    vpo_sampler::voorcontrole_hauptwerk(odf_path, root.as_deref())
}

/// Het verslag van de laatste import (opnieuw te openen).
#[tauri::command]
pub fn get_import_report(state: State<AppState>) -> Option<vpo_sampler::ImportReport> {
    state.laatste_importverslag.read().clone()
}

/// Bewaar (of wis, bij `None`) een handmatig gekozen pakketmap voor dit orgel en
/// geef het bijgewerkte verslag terug. De map wordt gecontroleerd; er worden
/// geen bestanden gekopieerd of omgezet.
#[tauri::command]
pub async fn set_import_pakketroot(
    state: State<'_, AppState>,
    path: String,
    root: Option<String>,
) -> Result<vpo_sampler::ImportReport, String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        let sleutel = crate::library::pad_notatie(&path);
        match root {
            Some(r) => {
                let genormaliseerd = crate::import_pakketroot::normaliseer_keuze(Path::new(&r))?;
                crate::import_pakketroot::bewaar(&st.app_data_dir, &sleutel, Some(&genormaliseerd));
            }
            None => crate::import_pakketroot::bewaar(&st.app_data_dir, &sleutel, None),
        }
        Ok(preflight_verslag(&st, &sleutel))
    })
    .await
    .map_err(|e| format!("pakketmap instellen mislukt: {}", e))?
}

/// Herbruikbare load-organ logic die zowel vanuit Tauri commands als vanuit de test API
/// kan worden aangeroepen. Neemt een `&AppState` (niet `State<AppState>`).
/// GrandOrgue AmplitudeLevel (procent; 100 = neutraal, 0-1000) → dB.
/// 0 of afwezig behandelen we als "niet gezet" → neutraal (0 dB).
fn ampl_to_db(ampl: f32) -> f32 {
    if ampl > 0.0 && (ampl - 100.0).abs() > f32::EPSILON {
        20.0 * (ampl / 100.0).log10()
    } else {
        0.0
    }
}

/// MIDI-noot van pijp-index 0 van een stop. Hauptwerk zet de eerste noot
/// direct (first_midi_note); GrandOrgue: eerste toets van het manual +
/// (FirstAccessiblePipeLogicalKeyNumber − 1) — zo komt een discant-helft op
/// bv. MIDI 60 i.p.v. op de 36 van het manual. Zonder manual (stop niet in
/// een stoplijst): terugval op 36.
fn stop_first_midi(definition: &OrganDefinition, stop: &vpo_sampler::StopDef) -> u32 {
    if let Some(n) = stop.first_midi_note {
        return n;
    }
    let manual_first = definition
        .manuals
        .iter()
        .find(|m| m.stop_ids.contains(&stop.id))
        .map(|m| m.first_accessible_key_midi_note)
        .unwrap_or(36);
    manual_first + stop.first_accessible_pipe_logical_key.saturating_sub(1)
}

/// Manifest dat JM-Rec naast de `.organ` schrijft (`<stem>.jm-rec.json`) —
/// alleen de velden die de bibliotheeknaam bepalen. Dit is de PRIMAIRE bron:
/// het bevat precies wat de gebruiker in de wizard invoerde. De ODF-velden
/// zijn de terugval, want JM-Rec schrijft de MAPCODE als `ChurchName` zodra de
/// kerknaam leeg bleef (bv. "PuttBätz").
#[derive(Debug, Clone, Default, Deserialize)]
struct JmRecManifest {
    #[serde(default)]
    kerk: String,
    #[serde(default)]
    plaats: String,
    #[serde(default)]
    bouwer: String,
    /// Klavieren met hun registers, als losse JSON-waarden: in oudere
    /// manifesten zijn het kale namen, en een registerlijst die niet in het
    /// verwachte formaat staat mag de naamregel (kerk, bouwer, plaats) nooit
    /// laten mislukken.
    #[serde(default)]
    keyboards: Vec<serde_json::Value>,
    #[serde(default)]
    pedal_registers: Vec<serde_json::Value>,
}

/// Aantal koren per (klaviermap, registermap) uit het JM-Rec-manifest
/// (0.7.66). De JM-Rec-export schrijft een mengwerk als HarmonicNumber=8 in de
/// .organ (dan stond er "Mixtuur 8'"); het manifest ernaast heeft het echte
/// aantal ("6st"). JM-Rec maakt registernamen alleen binnen één klavier
/// uniek, dus de sleutel is (klavier, register) in kleine letters. Daarnaast
/// ("", register) voor een registernaam die in het hele manifest maar één
/// keer voorkomt: dan maakt het klavier niet uit.
type ManifestKoren = std::collections::HashMap<(String, String), Koren>;

fn jm_rec_koren_van(m: &JmRecManifest) -> ManifestKoren {
    // (klavier, register, aantal of niets)
    let mut alle: Vec<(String, String, Option<Koren>)> = Vec::new();
    let mut lees = |klavier: &str, registers: &[serde_json::Value]| {
        for r in registers {
            let naam = r.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
            if naam.is_empty() {
                continue;
            }
            let foot = r.get("foot").and_then(|v| v.as_str()).unwrap_or("");
            // Het voetveld is nooit een registernaam: een Romeins aantal of
            // "4f" telt hier dus gewoon mee.
            let koren = splits_koren(&format!("Register {}", foot.trim()), true).koren;
            alle.push((klavier.trim().to_lowercase(), naam, koren));
        }
    };
    for kb in &m.keyboards {
        let klavier = kb.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if let Some(regs) = kb.get("registers").and_then(|v| v.as_array()) {
            lees(klavier, regs);
        }
    }
    lees("pedaal", &m.pedal_registers);

    let mut uit = ManifestKoren::new();
    for (klavier, register, koren) in &alle {
        if let Some(k) = koren {
            uit.insert((klavier.clone(), register.clone()), *k);
            if alle.iter().filter(|(_, r, _)| r == register).count() == 1 {
                uit.insert((String::new(), register.clone()), *k);
            }
        }
    }
    uit
}

/// Het aantal koren voor een register uit de manifestkaart, op basis van het
/// pad van een van zijn opnamen. JM-Rec zet de opnamen in klavier/register/,
/// maar soms een niveau dieper: per microfoon een submap, of bij een bas/
/// discant-splitsing register/register_bas/. Daarom de voorouders aflopen.
fn manifest_koren_voor_pad(pad: &Path, kaart: &ManifestKoren) -> Option<Koren> {
    if kaart.is_empty() {
        return None;
    }
    let tekst = pad.to_string_lossy().replace('\\', "/").to_lowercase();
    let delen: Vec<&str> = tekst.split('/').filter(|d| !d.is_empty()).collect();
    if delen.len() < 2 {
        return None;
    }
    let zonder_helft = |d: &str| -> String {
        for staart in ["_bas", "_bass", "_dis", "_disc", "_discant", "_disk", "_treble"] {
            if let Some(kop) = d.strip_suffix(staart) {
                return kop.to_string();
            }
        }
        d.to_string()
    };
    // De bestandsnaam zelf (laatste deel) overslaan.
    for i in (1..delen.len() - 1).rev() {
        if let Some(k) = kaart.get(&(delen[i - 1].to_string(), zonder_helft(delen[i]))) {
            return Some(*k);
        }
    }
    for i in (0..delen.len() - 1).rev() {
        if let Some(k) = kaart.get(&(String::new(), zonder_helft(delen[i]))) {
            return Some(*k);
        }
    }
    None
}

/// Naam, regel (voetmaat) en aantal koren van een GrandOrgue/Hauptwerk-
/// register (0.7.66). `schoon` is de naam zonder divisieaanduiding,
/// `harmonic` de klinkende harmonische uit de set, `manifest` het aantal uit
/// het JM-Rec-manifest. De divisieaanduiding staat al boven de kolom en de
/// voetmaat al onder de knop: allebei niet nog een keer in de naam.
fn registerweergave(schoon: &str, mengwerk: bool, harmonic: u32, manifest: Option<Koren>)
    -> (String, String, Option<Koren>)
{
    let van_set = OrganDefinition::harmonic_to_footage(harmonic);
    let schoon = &zonder_vastgeplakte_voetmaat(schoon);
    let splitsing = splits_koren(schoon, mengwerk);
    if let Some(k) = splitsing.koren {
        // Voetmaat: met voetteken uit de naam ("… 2 2/3'"). Anders die van de
        // set, als hij KAAL achter de naam stond ("Mixtur 4fach 2" → naam
        // "Mixtur", 2') of als het register geen mengwerk is ("Prestant 2 st."
        // houdt zijn 8'). Bij een mengwerk zonder voetmaat in de naam is die
        // van de set geen betrouwbare aanduiding: dan niets.
        let naam = strip_pitch_from_name(&splitsing.naam, &van_set);
        let pitch = match splitsing.voetmaat {
            Some(v) => v,
            None if naam != splitsing.naam || !mengwerk => van_set,
            None => String::new(),
        };
        return (naam, pitch, Some(k));
    }
    if let Some(k) = manifest {
        // Bij een mengwerk schrijft JM-Rec HarmonicNumber=8 als terugval: die
        // 8' is dan geen voetmaat. Een andere waarde (Sesquialter "2 2/3 2st")
        // of een register dat geen mengwerk is, houdt zijn voetmaat.
        let pitch = if mengwerk && harmonic == 8 { String::new() } else { van_set };
        return (strip_pitch_from_name(schoon, &pitch), pitch, Some(k));
    }
    // Mengwerk zonder bekende sterkte (0.8.71): geen voetmaat tonen. Een
    // kale "4'" bij een Mixtuur zonder koor-aanduiding is óf toeval (de
    // laagste pijp van de rang is op 4') óf zelfs misleidend (klinkt
    // helemaal niet op 4'). Alleen een niet-mengwerk krijgt de voetmaat uit
    // de set.
    // Een voetmaat met voetteken in de naam wint van de afgeleide, behalve
    // als ze maar een kleine afstand (hoogstens zo'n hele toon) verschillen:
    // dat is een historische schrijfwijze voor dezelfde pijp ("Quint 3'"
    // klinkt op 2 2/3'), en dan is de precieze voetmaat onder de knop juist
    // nuttig. Bij een groter verschil noteert de definitie de rang anders dan
    // de naam (een set die elke rang als 8' opgeeft gaf "Contrabass 16'" met
    // "8'" eronder); dan geldt het label van de maker.
    if !mengwerk {
        // Naam die alleen een voetmaat is (klavecimbel "4"): die voetmaat,
        // niet de 8' die een set zonder opgave overal krijgt.
        if let Some(v) = alleen_voetmaat(schoon) {
            return (v.clone(), v, None);
        }
        // Kale voetmaat achter de naam ("FIFTEENTH 2") telt als die met
        // voetteken, onder dezelfde afstandsregel.
        if let Some((naam, voetmaat)) = voetmaat_uit_naam(schoon).or_else(|| kale_voetmaat_achteraan(schoon)) {
            if let (Some(a), Some(b)) = (voet_waarde(&voetmaat), voet_waarde(&van_set)) {
                let afstand_cent = (1200.0 * (a / b).log2()).abs();
                if !(1.0..=250.0).contains(&afstand_cent) {
                    return (naam, voetmaat, None);
                }
            }
        }
    }
    let pitch = if mengwerk { String::new() } else { van_set };
    (strip_pitch_from_name(schoon, &pitch), pitch, None)
}

/// "5 1/3'" → 5,333; None als het geen voetmaat is.
fn voet_waarde(s: &str) -> Option<f64> {
    let kaal = s.trim().trim_end_matches(['\'', '\u{2032}', '\u{2019}']);
    let mut som = 0.0;
    for deel in kaal.split_whitespace() {
        som += match deel.split_once('/') {
            Some((t, n)) => t.parse::<f64>().ok()? / n.parse::<f64>().ok().filter(|n| *n > 0.0)?,
            None => deel.parse::<f64>().ok()?,
        };
    }
    (som > 0.0).then_some(som)
}

#[cfg(test)]
#[path = "commands_tests/registerweergave_tests.rs"]
mod registerweergave_tests;

/// Het pad van de eerste opname van een register (voor de manifestkaart).
fn eerste_pijppad(stop: &vpo_sampler::StopDef) -> Option<PathBuf> {
    stop.pipes.iter().find_map(|p| match p {
        vpo_sampler::PipeDef::Sample { path, .. } => Some(path.clone()),
        _ => None,
    })
}

/// Lees `<stem>.jm-rec.json` naast een orgelbestand (None als het er niet is
/// of niet te lezen valt).
fn read_jm_rec_manifest(odf_path: &Path) -> Option<JmRecManifest> {
    let stem = odf_path.file_stem()?.to_string_lossy().to_string();
    let manifest = odf_path.with_file_name(format!("{}.jm-rec.json", stem));
    let txt = std::fs::read_to_string(&manifest).ok()?;
    serde_json::from_str::<JmRecManifest>(&txt).ok()
}

/// De JM-Rec-naamregel: "Kerknaam - Orgelbouwer - Plaats", lege delen weg.
/// None als er niets bruikbaars overblijft.
fn jm_rec_naam(kerk: &str, bouwer: &str, plaats: &str) -> Option<String> {
    let delen: Vec<&str> = [kerk.trim(), bouwer.trim(), plaats.trim()]
        .into_iter()
        .filter(|d| !d.is_empty())
        .collect();
    if delen.is_empty() {
        None
    } else {
        Some(delen.join(" - "))
    }
}

/// Naam/bouwer/plaats uit een JM-Rec-manifest in een SAMPLE-MAP: een
/// projectmap waarvan de gebruiker (nog) geen .organ exporteerde, die dus via
/// de mapscan geladen wordt. Zonder dit zou zo'n set als mapcode ("PuttBätz")
/// in de bibliotheek komen.
/// Het JM-Rec-manifest (`*.jm-rec.json`) in een projectmap, als die er is.
fn jm_rec_manifest_in_dir(dir: &Path) -> Option<JmRecManifest> {
    let manifest = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase().ends_with(".jm-rec.json"))
            .unwrap_or(false)
    })?;
    serde_json::from_str(&std::fs::read_to_string(&manifest).ok()?).ok()
}

fn jm_rec_identity_for_dir(dir: &Path) -> Option<(String, String, String)> {
    let m = jm_rec_manifest_in_dir(dir)?;
    let naam = jm_rec_naam(&m.kerk, &m.bouwer, &m.plaats)?;
    Some((naam, m.bouwer.trim().to_string(), m.plaats.trim().to_string()))
}

/// Naam, bouwer en plaats voor bibliotheek + kopregel.
///
/// * JM-Rec-set (manifest ernaast óf `OrganComments` begint met "Opgenomen met
///   JM-Rec"): **"Kerknaam - Orgelbouwer - Plaats"**. Lege delen vallen weg, en
///   zónder manifest valt een `ChurchName` die gelijk is aan de bestandsstam
///   (de mapcode van JM-Rec) ook weg.
/// * Andere sets (GrandOrgue/Hauptwerk): naam en bouwer ongewijzigd — die namen
///   bevatten de plaats vaak al ("Lędziny, St. Clement").
///
/// `location` is voor álle orgeldefinities de PLAATS (`ChurchAddress`, bij
/// Hauptwerk `OrganInfo_Location`); alleen als die leeg is valt hij terug op
/// `RecordingDetails` — dat stond er vroeger altijd ("Recorded by ...").
pub fn display_identity(odf_path: &Path, organ: &vpo_sampler::OrganInfo) -> (String, String, String) {
    let address = organ.church_address.trim();
    let location = if address.is_empty() {
        organ.recording_details.trim().to_string()
    } else {
        address.to_string()
    };

    let manifest = read_jm_rec_manifest(odf_path);
    let is_jm_rec = manifest.is_some() || organ.organ_comments.starts_with("Opgenomen met JM-Rec");
    if !is_jm_rec {
        return (organ.church_name.clone(), organ.organ_builder.clone(), location);
    }

    let (kerk, bouwer, plaats) = match &manifest {
        Some(m) => (m.kerk.trim().to_string(), m.bouwer.trim().to_string(), m.plaats.trim().to_string()),
        None => {
            let stem = odf_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let kerk = organ.church_name.trim();
            // Mapcode als kerknaam: niet tonen.
            let kerk = if kerk.eq_ignore_ascii_case(&stem) { "" } else { kerk };
            (kerk.to_string(), organ.organ_builder.trim().to_string(), address.to_string())
        }
    };

    let naam = jm_rec_naam(&kerk, &bouwer, &plaats).unwrap_or_else(|| organ.church_name.clone());
    let builder = if bouwer.is_empty() { organ.organ_builder.clone() } else { bouwer };
    let plek = if plaats.is_empty() { location } else { plaats };
    (naam, builder, plek)
}

/// Is dit orgel-id een orgel-definitiebestand (GrandOrgue .organ of Hauptwerk
/// .Organ_Hauptwerk_xml) — en dus voor do_load_organ — of een sample-map (voor
/// do_load_samples_from_directory)? Gebruikt door alle herlaad-routes.
pub fn is_organ_file_id(id: &str) -> bool {
    let l = id.to_lowercase();
    l.ends_with(".jmorgan") || l.ends_with(".organ") || l.ends_with(".organ_hauptwerk_xml") || l.ends_with(".customorgan_hauptwerk_xml")
}

/// Map waarin de per-orgel `.jm-settings.json` hoort: naast het orgelbestand
/// (GrandOrgue én Hauptwerk, hoofdletter-ongevoelig) of de sample-map zelf.
/// De oude check (`ends_with(".organ")`, hoofdlettergevoelig) behandelde een
/// Hauptwerk-bestand — en elk `.Organ`-bestand — als map, waardoor instellingen
/// naast zulke orgels nooit werden weggeschreven of teruggelezen.
fn organ_settings_dir(organ_id: &str) -> Option<std::path::PathBuf> {
    if is_organ_file_id(organ_id) && !Path::new(organ_id).is_dir() {
        std::path::Path::new(organ_id).parent().map(|p| p.to_path_buf())
    } else {
        Some(std::path::PathBuf::from(organ_id))
    }
}

/// Het zijbestand heeft een identiteit die met de map mee kan verhuizen.
/// Een oude `.jm-settings.json` bevat deze identiteit niet en wordt daarom
/// uitsluitend na een expliciete keuze van de gebruiker geïmporteerd.
#[derive(Serialize, Deserialize)]
struct EigenOrgelinstellingen {
    versie: u8,
    soort: String,
    naam: String,
    instellingen: OrganSettings,
}

fn zijbestand_identiteit(organ_id: &str) -> Option<(PathBuf, String, String)> {
    let dir = organ_settings_dir(organ_id)?;
    if organ_id.to_lowercase().ends_with(".jmorgan") {
        let project = crate::organ_project::load_project(organ_id).ok()?;
        let id = project.id.to_ascii_lowercase();
        return Some((dir.join(format!(".jm-settings-project-{id}.json")), "project".into(), id));
    }
    if is_organ_file_id(organ_id) && !Path::new(organ_id).is_dir() {
        let naam = Path::new(organ_id).file_name()?.to_str()?.to_string();
        // Gebruik overal de exacte naam op schijf. Zo reist de identiteit mee
        // tussen Windows en Linux, waar twee namen in hoofdletters kunnen verschillen.
        let sleutel = if cfg!(windows) {
            std::fs::read_dir(&dir).ok()?.filter_map(Result::ok)
                .find_map(|entry| {
                    let gevonden = entry.file_name().to_str()?.to_string();
                    if gevonden.to_lowercase() == naam.to_lowercase() { Some(gevonden) } else { None }
                })?
        } else { naam };
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for byte in sleutel.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Some((dir.join(format!(".jm-settings-organ-{hash:016x}.json")), "bestand".into(), sleutel))
    } else {
        Some((dir.join(".jm-settings-samplemap.json"), "samplemap".into(), String::new()))
    }
}

fn lees_eigen_zijbestand(organ_id: &str) -> Result<Option<OrganSettings>, String> {
    let (pad, soort, naam) = zijbestand_identiteit(organ_id).ok_or("Geen geldig orgelpad")?;
    if !pad.try_exists().map_err(|e| e.to_string())? { return Ok(None); }
    let tekst = lees_instellingenbestand(&pad)?;
    let bestand: EigenOrgelinstellingen = serde_json::from_str(&tekst)
        .map_err(|e| format!("Ongeldig zijbestand {:?}: {}", pad, e))?;
    if bestand.versie != 1 || bestand.soort != soort || bestand.naam != naam {
        return Err(format!("Zijbestand {:?} hoort niet bij dit orgel", pad));
    }
    Ok(Some(bestand.instellingen))
}

static ZIJBESTAND_SCHRIJVER: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
static MIGRATIES_IN_AF_WACHTING: std::sync::OnceLock<parking_lot::Mutex<std::collections::HashSet<String>>> = std::sync::OnceLock::new();

fn migraties_in_afwachting() -> &'static parking_lot::Mutex<std::collections::HashSet<String>> {
    MIGRATIES_IN_AF_WACHTING.get_or_init(|| parking_lot::Mutex::new(std::collections::HashSet::new()))
}

fn migratie_wacht_op_laden(organ_id: &str) -> bool {
    migraties_in_afwachting().lock().contains(&library::pad_sleutel(organ_id))
}

fn schrijf_eigen_zijbestand(organ_id: &str, settings: &OrganSettings) -> Result<(), String> {
    let _guard = ZIJBESTAND_SCHRIJVER.lock();
    schrijf_eigen_zijbestand_vergrendeld(organ_id, settings)
}

fn schrijf_eigen_zijbestand_vergrendeld(organ_id: &str, settings: &OrganSettings) -> Result<(), String> {
    let (pad, soort, naam) = zijbestand_identiteit(organ_id).ok_or("Geen geldig orgelpad")?;
    // Een beschadigd bestand of een hashbotsing nooit stil overschrijven.
    let _ = lees_eigen_zijbestand(organ_id)?;
    let inhoud = serde_json::to_string_pretty(&EigenOrgelinstellingen {
        versie: 1, soort, naam, instellingen: settings.clone(),
    }).map_err(|e| e.to_string())?;
    crate::library::schrijf_atomair(&pad, &inhoud).map_err(|e| format!("Kan {:?} niet schrijven: {}", pad, e))
}

/// Reserveer een nieuwe bestandsnaam zonder ooit een eerdere kopie aan te raken.
fn bewaar_migratie_reserve(pad: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    use std::io::Write;
    for volgnummer in 0..10000 {
        let mut naam = pad.as_os_str().to_owned();
        naam.push(format!(".voor-migratie-{volgnummer}.bak"));
        let doel = PathBuf::from(naam);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&doel) {
            Ok(mut bestand) => {
                if let Err(e) = bestand.write_all(bytes).and_then(|_| bestand.sync_all()) {
                    drop(bestand);
                    let _ = std::fs::remove_file(&doel);
                    return Err(format!("Reservekopie maken mislukt: {}", e));
                }
                return Ok(doel);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Reservekopie maken mislukt: {}", e)),
        }
    }
    Err("Geen vrije naam voor reservekopie".into())
}

/// De mapkiezer en de migratiecontrole moeten precies hetzelfde orgel kiezen.
fn organ_bestand_in_map(path: &Path) -> Option<(PathBuf, usize)> {
    let mut bestanden: Vec<PathBuf> = std::fs::read_dir(path).ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().map(|x| x.eq_ignore_ascii_case("organ")).unwrap_or(false))
        .collect();
    let aantal = bestanden.len();
    let mapnaam = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    bestanden.sort_by_key(|p| {
        let naam = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let gelijk = p.file_stem().map(|s| s.to_string_lossy().to_lowercase() == mapnaam).unwrap_or(false);
        (!gelijk, naam.len(), naam)
    });
    bestanden.into_iter().next().map(|p| (p, aantal))
}

#[derive(Serialize)]
pub struct OudeOrgelinstellingenKandidaat {
    organ_id: String,
    legacy_path: String,
    has_settings: bool,
    deferred: bool,
}

#[tauri::command]
pub fn inspect_legacy_settings(state: State<AppState>, path: String, directory: bool) -> Result<Option<OudeOrgelinstellingenKandidaat>, String> {
    // A project has its own UUID and never inherits legacy source-folder settings.
    if !directory && path.to_lowercase().ends_with(".jmorgan") { return Ok(None); }
    let doel = if directory {
        organ_bestand_in_map(Path::new(&path)).map(|(p, _)| p.to_string_lossy().to_string()).unwrap_or(path)
    } else { path };
    let doel = crate::library::pad_notatie(&doel);
    let oud = organ_settings_dir(&doel).ok_or("Geen orgelmap")?.join(".jm-settings.json");
    if !oud.try_exists().map_err(|e| e.to_string())? { return Ok(None); }
    let eigen = zijbestand_identiteit(&doel).ok_or("Geen geldig orgelpad")?.0;
    let has_settings = instellingen_uit_bibliotheek(&state, &doel).is_some()
        || eigen.try_exists().map_err(|e| e.to_string())?;
    let deferred = state.organ_library.read().legacy_settings_is_deferred(&doel);
    // Een defect oud bestand mag bestaande instellingen niet blokkeren.
    // Na uitstellen controleert pas de expliciete import de oude inhoud: een
    // later beschadigd bestand mag geen terugkerende automatische melding geven.
    let controle = if deferred { Ok(()) } else { lees_instellingenbestand(&oud).and_then(|tekst| {
        serde_json::from_str::<OrganSettings>(&tekst).map(|_| ())
            .map_err(|e| format!("Oude instellingen onleesbaar: {}", e))
    }) };
    if let Err(e) = controle {
        if has_settings {
            warn!("Oud zijbestand genegeerd: {}", e);
            return Ok(None);
        }
        return Err(e);
    }
    Ok(Some(OudeOrgelinstellingenKandidaat {
        organ_id: doel, legacy_path: oud.to_string_lossy().to_string(), has_settings, deferred,
    }))
}

/// Bewaar 'Later beslissen' apart van de instellingen van het orgel. Een
/// mislukte opslag mag de beslissing niet alleen in het geheugen onthouden.
#[tauri::command]
pub fn defer_legacy_settings(state: State<AppState>, organ_id: String) -> Result<(), String> {
    let mut lib = state.organ_library.write();
    bewaar_migratie_uitstel(&state.app_data_dir, &mut lib, &organ_id)
}

fn bewaar_migratie_uitstel(app_data_dir: &Path, lib: &mut library::OrganLibrary, organ_id: &str) -> Result<(), String> {
    if lib.legacy_settings_is_deferred(organ_id) { return Ok(()); }
    let mut bijgewerkt = lib.clone();
    bijgewerkt.legacy_settings_deferred.insert(library::pad_sleutel(organ_id));
    library::probeer_bibliotheek_op_te_slaan(app_data_dir, &bijgewerkt)?;
    *lib = bijgewerkt;
    Ok(())
}

/// Wordt uitsluitend na expliciete bevestiging vóór het laden aangeroepen.
#[tauri::command]
pub fn import_legacy_settings(state: State<AppState>, organ_id: String) -> Result<Option<String>, String> {
    let organ_id = crate::library::pad_notatie(&organ_id);
    if organ_id.to_lowercase().ends_with(".jmorgan") {
        return Err("Een orgelproject gebruikt eigen instellingen en neemt geen oude mapinstellingen over".into());
    }
    let _load_gate = state.load_switch_gate.lock();
    let _guard = ZIJBESTAND_SCHRIJVER.lock();
    let oud = organ_settings_dir(&organ_id).ok_or("Geen orgelmap")?.join(".jm-settings.json");
    let settings: OrganSettings = serde_json::from_str(&lees_instellingenbestand(&oud)?)
        .map_err(|e| format!("Oude instellingen onleesbaar: {}", e))?;
    // Eerst een volledige lokale reservekopie, vervolgens de gewijzigde
    // bibliotheek werkelijk naar schijf. Bij een fout blijft de state onveranderd.
    {
        let mut lib = state.organ_library.write();
        bewaar_migratie_in_bibliotheek(&state.app_data_dir, &mut lib, &organ_id, &settings)?;
    }
    migraties_in_afwachting().lock().insert(library::pad_sleutel(&organ_id));
    // De sampleset kan alleen-lezen zijn. De bibliotheek is dan veilig
    // gemigreerd, en het ongewijzigde zijbestand blijft beschikbaar.
    match bewaar_gemigreerd_zijbestand(&organ_id, &settings, &state.app_data_dir) {
        Ok(()) => Ok(None),
        Err(e) => {
            warn!("Migratie opgeslagen in bibliotheek; zijbestand niet bijgewerkt: {}", e);
            Ok(Some(e))
        }
    }
}

fn bewaar_migratie_in_bibliotheek(app_data_dir: &Path, lib: &mut library::OrganLibrary, organ_id: &str, settings: &OrganSettings) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(&lib).map_err(|e| e.to_string())?;
    bewaar_migratie_reserve(&app_data_dir.join("organ_library.json"), &bytes)?;
    let mut bijgewerkt = lib.clone();
    let sleutel = library::pad_sleutel(organ_id);
    bijgewerkt.settings.retain(|id, _| library::pad_sleutel(id) != sleutel);
    bijgewerkt.settings.insert(organ_id.to_owned(), settings.clone());
    bijgewerkt.legacy_settings_deferred.retain(|id| library::pad_sleutel(id) != sleutel);
    library::probeer_bibliotheek_op_te_slaan(app_data_dir, &bijgewerkt)?;
    *lib = bijgewerkt;
    Ok(())
}

fn bewaar_gemigreerd_zijbestand(organ_id: &str, settings: &OrganSettings, backup_dir: &Path) -> Result<(), String> {
    let (eigen, _, _) = zijbestand_identiteit(organ_id).ok_or("Geen geldig orgelpad")?;
    // Controleer identiteit vóór we een bestaand zijbestand mogen vervangen.
    let _ = lees_eigen_zijbestand(organ_id)?;
    if eigen.try_exists().map_err(|e| e.to_string())? {
        let bytes = std::fs::read(&eigen).map_err(|e| e.to_string())?;
        let naam = eigen.file_name().ok_or("Geen zijbestandsnaam")?;
        bewaar_migratie_reserve(&backup_dir.join(naam), &bytes)?;
    }
    schrijf_eigen_zijbestand_vergrendeld(organ_id, settings)
}

#[cfg(test)]
mod zijbestand_tests {
    use super::*;

    fn map(naam: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jm_zijbestand_{}_{}", naam, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn met_volume(volume: f32) -> OrganSettings {
        OrganSettings { master_volume_db: Some(volume), ..Default::default() }
    }

    #[test]
    fn migratie_uitstellen_blijft_na_herstart_per_orgel_bewaard() {
        let d = map("uitstel_herstart");
        let a = d.join("A.organ").to_string_lossy().to_string();
        let b = d.join("B.organ").to_string_lossy().to_string();
        let mut lib = library::OrganLibrary::default();
        bewaar_migratie_uitstel(&d, &mut lib, &a).unwrap();
        assert!(lib.settings.is_empty(), "uitstellen maakt geen orgelinstellingen aan");

        let mut herstart = library::load_library(&d);
        assert!(herstart.legacy_settings_is_deferred(&a));
        assert!(!herstart.legacy_settings_is_deferred(&b), "tweede definitie blijft een eigen keuze");
        bewaar_migratie_uitstel(&d, &mut herstart, &b).unwrap();
        // Een latere expliciete import blijft mogelijk en wist alleen het uitstel
        // voor dat orgel. De andere beslissing en de instellingen blijven intact.
        bewaar_migratie_in_bibliotheek(&d, &mut herstart, &a, &met_volume(-13.0)).unwrap();
        let na_import = library::load_library(&d);
        assert!(!na_import.legacy_settings_is_deferred(&a));
        assert!(na_import.legacy_settings_is_deferred(&b));
        assert_eq!(na_import.settings[&a].master_volume_db, Some(-13.0));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn mislukte_opslag_van_uitstel_laat_bibliotheek_ongewijzigd() {
        let d = map("uitstel_fout");
        std::fs::create_dir(d.join("organ_library.json")).unwrap();
        let mut lib = library::OrganLibrary::default();
        lib.settings.insert("B.organ".into(), met_volume(-4.0));
        let voor = serde_json::to_value(&lib).unwrap();
        assert!(bewaar_migratie_uitstel(&d, &mut lib, "A.organ").is_err());
        assert_eq!(serde_json::to_value(&lib).unwrap(), voor);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn migratie_uitstel_verdraagt_oude_bibliotheken_en_padnotaties() {
        let oud: library::OrganLibrary = serde_json::from_str(r#"{"organs":[],"settings":{}}"#).unwrap();
        assert!(oud.legacy_settings_deferred.is_empty());
        let d = map("uitstel_paden");
        let mut lib = oud;
        bewaar_migratie_uitstel(&d, &mut lib, "C:/Orgels/A.organ").unwrap();
        let herstart = library::load_library(&d);
        assert!(herstart.legacy_settings_is_deferred("C:/Orgels/A.organ"));
        if cfg!(windows) {
            assert!(herstart.legacy_settings_is_deferred(r"c:\orgels\a.ORGAN"));
            bewaar_migratie_uitstel(&d, &mut lib, r"c:\orgels\a.ORGAN").unwrap();
            assert_eq!(lib.legacy_settings_deferred.len(), 1);
        } else {
            assert!(!herstart.legacy_settings_is_deferred("C:/Orgels/a.organ"));
        }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn bestanden_en_samplemap_in_een_map_blijven_gescheiden_en_verhuizen_mee() {
        let d = map("gescheiden");
        let a = d.join("A.organ"); let b = d.join("B.organ");
        std::fs::write(&a, "a").unwrap(); std::fs::write(&b, "b").unwrap();
        let a = a.to_str().unwrap(); let b = b.to_str().unwrap(); let map_id = d.to_str().unwrap();
        schrijf_eigen_zijbestand(a, &met_volume(1.0)).unwrap();
        schrijf_eigen_zijbestand(b, &met_volume(2.0)).unwrap();
        schrijf_eigen_zijbestand(map_id, &met_volume(3.0)).unwrap();
        assert_eq!(lees_eigen_zijbestand(a).unwrap().unwrap().master_volume_db, Some(1.0));
        assert_eq!(lees_eigen_zijbestand(b).unwrap().unwrap().master_volume_db, Some(2.0));
        assert_eq!(lees_eigen_zijbestand(map_id).unwrap().unwrap().master_volume_db, Some(3.0));
        let ander = map("verhuisd");
        std::fs::write(ander.join("A.organ"), "a").unwrap();
        std::fs::copy(zijbestand_identiteit(a).unwrap().0, ander.join(zijbestand_identiteit(a).unwrap().0.file_name().unwrap())).unwrap();
        assert_eq!(lees_eigen_zijbestand(ander.join("A.organ").to_str().unwrap()).unwrap().unwrap().master_volume_db, Some(1.0));
        let _ = std::fs::remove_dir_all(d); let _ = std::fs::remove_dir_all(ander);
    }

    #[test]
    fn anoniem_bestand_alleen_explicit_migreren_met_reservekopie() {
        let d = map("migratie"); let p = d.join("A.organ"); std::fs::write(&p, "a").unwrap();
        let id = p.to_str().unwrap();
        let oud = d.join(".jm-settings.json");
        let oude_inhoud = serde_json::to_string(&met_volume(-5.0)).unwrap();
        std::fs::write(&oud, &oude_inhoud).unwrap();
        assert!(lees_eigen_zijbestand(id).unwrap().is_none());
        schrijf_eigen_zijbestand(id, &met_volume(-2.0)).unwrap();
        let vorig = met_volume(-3.0);
        let _guard = ZIJBESTAND_SCHRIJVER.lock();
        let mut lib = library::OrganLibrary::default();
        lib.settings.insert(id.into(), vorig);
        let settings: OrganSettings = serde_json::from_str(&oude_inhoud).unwrap();
        bewaar_migratie_in_bibliotheek(&d, &mut lib, id, &settings).unwrap();
        bewaar_gemigreerd_zijbestand(id, &settings, &d).unwrap();
        assert_eq!(std::fs::read_to_string(&oud).unwrap(), oude_inhoud);
        let eigen = zijbestand_identiteit(id).unwrap().0;
        let backups: Vec<_> = std::fs::read_dir(&d).unwrap().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.to_string_lossy().contains("voor-migratie")).collect();
        assert_eq!(backups.len(), 2);
        assert!(backups.iter().any(|p| std::fs::read_to_string(p).unwrap().contains("-3.0")));
        assert_eq!(lees_eigen_zijbestand(id).unwrap().unwrap().master_volume_db, Some(-5.0));
        assert!(eigen.exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn mislukte_bibliotheekmigratie_bewaart_oude_instellingen() {
        let d = map("bibliotheekfout");
        std::fs::write(d.join("organ_library.json"), "kapot").unwrap();
        let mut lib = library::OrganLibrary::default();
        lib.settings.insert("orgel".into(), met_volume(-3.0));
        assert!(bewaar_migratie_in_bibliotheek(&d, &mut lib, "orgel", &met_volume(-5.0)).is_err());
        assert_eq!(lib.settings["orgel"].master_volume_db, Some(-3.0));
        assert_eq!(std::fs::read_to_string(d.join("organ_library.json")).unwrap(), "kapot");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn migratie_vervangt_gelijkwaardige_padnotaties() {
        let d = map("padnotatie");
        let mut lib = library::OrganLibrary::default();
        #[cfg(windows)]
        let (oud, nieuw) = ("C:/Orgels/A.organ", "c:\\orgels\\a.organ");
        #[cfg(not(windows))]
        let (oud, nieuw) = ("/Orgels/A.organ", "/Orgels/A.organ");
        lib.settings.insert(oud.into(), met_volume(-3.0));
        bewaar_migratie_in_bibliotheek(&d, &mut lib, nieuw, &met_volume(-5.0)).unwrap();
        assert_eq!(lib.settings.len(), 1);
        assert_eq!(lib.settings[nieuw].master_volume_db, Some(-5.0));
        let herlezen = library::load_library(&d);
        assert_eq!(herlezen.settings.len(), 1);
        assert_eq!(herlezen.settings[nieuw].master_volume_db, Some(-5.0));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn migratie_blijft_beschermd_tot_een_geslaagde_herlaad() {
        let id = "speciaal-testorgel-voor-migratie.organ";
        migraties_in_afwachting().lock().insert(library::pad_sleutel(id));
        assert!(migratie_wacht_op_laden(id));
        // Een mislukte load wist de vlag niet; enkel het succespad doet dat.
        assert!(migratie_wacht_op_laden(id));
        migraties_in_afwachting().lock().remove(&library::pad_sleutel(id));
        assert!(!migratie_wacht_op_laden(id));
    }

    #[test]
    fn beschadigd_of_vreemd_eigen_bestand_blijft_behouden() {
        let d = map("beschadigd"); let p = d.join("A.organ"); std::fs::write(&p, "a").unwrap();
        let id = p.to_str().unwrap(); let eigen = zijbestand_identiteit(id).unwrap().0;
        std::fs::write(&eigen, "kapot").unwrap();
        assert!(schrijf_eigen_zijbestand(id, &met_volume(1.0)).is_err());
        assert_eq!(std::fs::read_to_string(&eigen).unwrap(), "kapot");
        let vreemd = EigenOrgelinstellingen { versie: 1, soort: "bestand".into(), naam: "andere.organ".into(), instellingen: met_volume(4.0) };
        let tekst = serde_json::to_string(&vreemd).unwrap(); std::fs::write(&eigen, &tekst).unwrap();
        assert!(lees_eigen_zijbestand(id).is_err());
        assert!(schrijf_eigen_zijbestand(id, &met_volume(1.0)).is_err());
        assert_eq!(std::fs::read_to_string(&eigen).unwrap(), tekst);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn mapkeuze_is_gedeeld_en_deterministisch() {
        let d = map("keuze");
        std::fs::write(d.join("bb.organ"), "").unwrap(); std::fs::write(d.join("aa.organ"), "").unwrap();
        let (best, aantal) = organ_bestand_in_map(&d).unwrap();
        assert_eq!(best.file_name().unwrap(), "aa.organ"); assert_eq!(aantal, 2);
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Welke soort tremulant meldt deze divisie aan de UI?
///
/// * `"wave"` — er zijn ECHTE trem-opnamen én de ODF noemt het een
///   golfvormtremulant (`TremulantType=Wave`). De UI zet de synth-LFO dan uit:
///   de tremulant zit al in het geluid.
/// * `"samples"` — echte trem-opnamen zonder die vlag (o.a. Hauptwerk-"tremmed").
/// * `"synth"` — de ODF kent wel een tremulant, maar er is geen enkele opname:
///   alleen de synthetische LFO kan hem dan laten horen.
/// * `None` — deze divisie heeft geen tremulant.
///
/// De vlag alléén was eerder genoeg voor `"wave"`. Een set die
/// `TremulantType=Wave` zet maar waarvan wij geen trem-opname laden (bv. omdat
/// de pijpen geen `IsTremulant=1`-attack hebben) hield daardoor helemaal géén
/// tremulant over: de LFO stond uit en er viel niets te horen.
fn tremulant_kind_voor_divisie(
    heeft_trem_opnamen: bool,
    odf_zegt_wave: bool,
    heeft_odf_tremulant: bool,
) -> Option<&'static str> {
    if heeft_trem_opnamen {
        if odf_zegt_wave { Some("wave") } else { Some("samples") }
    } else if heeft_odf_tremulant {
        Some("synth")
    } else {
        None
    }
}

/// Stuur laad-voortgang naar de frontend (LoadingOverlay). Headless (test-API
/// vóór Tauri-setup) is er geen AppHandle — dan stilletjes overslaan.

/// Eén event per onbekende audio-container tijdens het laden (0.9.20): de UI
/// toont dan een korte banner zodat de gebruiker weet dat de set WavPack of
/// FLAC gebruikt in plaats van WAV, in plaats van alleen stille pijpen.
fn emit_container_warning(state: &AppState, container: &str, count: usize) {
    if let Some(app) = state.app_handle.read().as_ref() {
        use tauri::Emitter;
        let _ = app.emit("load-warning", serde_json::json!({
            "kind": "container",
            "container": container,
            "count": count,
        }));
    }
}

fn emit_load_progress(state: &AppState, loaded: usize, total: usize, message: &str) {
    if let Some(app) = state.app_handle.read().as_ref() {
        use tauri::Emitter;
        let _ = app.emit("load-progress", serde_json::json!({
            "loaded": loaded,
            "total": total,
            "message": message,
        }));
    }
}

pub fn do_load_organ(state: &AppState, path: &str) -> Result<OrganInfoDto, String> {
    // Serialiseer t.o.v. audio-wissels en andere loads (zie load_switch_gate):
    // een wissel midden in een load zou de net-geregistreerde preload-buffers
    // weggooien en het herladen missen (current_organ_id nog niet gezet).
    let _gate = state.load_switch_gate.lock();
    do_load_organ_locked(state, path)
}

/// Variant ZONDER gate — voor aanroepers die de load_switch_gate al bezitten
/// (uitgestelde ASIO-wissel en audio-noodherstel in main.rs). parking_lot-
/// mutexen zijn niet re-entrant: dezelfde gate op dezelfde thread opnieuw
/// nemen is een PERMANENTE deadlock. Dat gebeurde hier: main.rs nam de gate
/// en riep do_load_organ aan, die hem opnieuw nam → audio-wissel voorgoed
/// vast en elke volgende load/autosave bevroor de hele app.
pub fn do_load_organ_locked(state: &AppState, path: &str) -> Result<OrganInfoDto, String> {
    // Watchdog pauzeren voor de duur van de load (RAII: ook bij een vroege
    // ?-return gaat de vlag weer uit). Een zware load kan ASIO4ALL-callbacks
    // tijdelijk laten haperen; zonder pauze escaleerde de watchdog dat tot een
    // volledige audio-herstart waarbij ASIO soms verloren ging (→ WASAPI).
    struct WatchdogHoldGuard(Option<std::sync::Arc<std::sync::atomic::AtomicBool>>);
    impl Drop for WatchdogHoldGuard {
        fn drop(&mut self) {
            if let Some(f) = &self.0 { f.store(false, std::sync::atomic::Ordering::Relaxed); }
        }
    }
    let _watchdog_hold = {
        let guard = state.audio_player.read();
        let flag = guard.as_ref().map(|p| p.watchdog_hold.clone());
        if let Some(f) = &flag { f.store(true, std::sync::atomic::Ordering::Relaxed); }
        WatchdogHoldGuard(flag)
    };

    // Normaliseer de pad-notatie (test-API/scripts leveren soms forward
    // slashes): orgel-id, bibliotheek en per-orgel-settings zien zo altijd
    // dezelfde vorm — voorkomt dubbele bibliotheek-entries. ALLEEN op Windows:
    // op Linux en macOS is de backslash een gewoon teken in een bestandsnaam
    // en maakt omzetten van het pad een naam die niet bestaat.
    let path = &crate::library::pad_notatie(path);
    info!("Loading organ from: {}", path);

    // Compile and validate every source before changing the running organ's
    // state. Project files reference sources; they never write to those sources.
    let is_project = path.to_lowercase().ends_with(".jmorgan");
    let (mut compiled_project, project_divisions, project_eigen_koppels, project_galm) = if is_project {
        let (compiled, divisions, eigen, galm) = project_import(state, || {
            let mut project = crate::organ_project::load_project(path)?;
            apply_saved_package_roots(state, &mut project, path);
            let compiled = crate::organ_project::compile_project(path, &project)?;
            // Eigen koppels reizen mee in het projectbestand; hier al uitlezen, vóór de orgelwissel.
            let eigen = eigen_koppels_uit_project(&project);
            Ok((compiled, project.divisions, eigen, project.room))
        })?;
        (Some(compiled), divisions, eigen, galm)
    } else { (None, Vec::new(), Vec::new(), None) };
    // Registers van bronnen met "Automatisch gelijkstemmen": register -> volgnummer van de bron.
    let project_auto_bron: std::collections::HashMap<u32, usize> = compiled_project.as_ref()
        .map(|p| p.per_stop_tuning.iter()
            .filter(|(_, pitch)| matches!(pitch.policy, crate::organ_project::TuningPolicy::Auto))
            .map(|(&stop, pitch)| (stop, pitch.source_index)).collect())
        .unwrap_or_default();
    let project_acoustics = compiled_project.as_mut().and_then(|project| project.acoustics.take());
    // Registers die de zwelkast van JM-Orgue volgen in plaats van de rankkast van hun set.
    let project_jm_zwel = compiled_project.as_mut().map(|project| std::mem::take(&mut project.jm_swell_stops)).unwrap_or_default();
    let project_wind_plan = compiled_project.as_mut().and_then(|project| project.wind.take());
    let project_wind_runtime = {
        let sample_rate = state.audio_player.read().as_ref().map(|player| *player.sample_rate.read()).unwrap_or(48_000);
        project_wind_plan.as_ref().map(|plan| crate::windwerk_set::ProjectWindRuntime::new(plan, sample_rate))
            .transpose()?.map(Box::new)
    };
    let project_tuning: std::collections::HashMap<u32, crate::audio::ProjectSourcePitch> = compiled_project.as_ref()
        .map(|p| p.per_stop_tuning.iter().map(|(&stop, pitch)| {
            crate::audio::ProjectSourcePitch::new(
                !matches!(pitch.policy, crate::organ_project::TuningPolicy::Original),
                pitch.reference_a4_hz, pitch.target_a4_hz, pitch.cents,
                // Automatisch gelijkstemmen: per pijp via de hertemper-tabel (A440),
                // daarna naar de projectreferentie.
                matches!(pitch.policy, crate::organ_project::TuningPolicy::Auto),
            ).map(|value| (stop, value.met_uitklank(pitch.tail_ms)))
        }).collect::<Result<_, String>>()).transpose()?.unwrap_or_default();

    // Gedrag van de set voor DIT orgel (E1/D3/F7/D7/E5), vóór het parsen.
    zet_orgelvlaggen_voor(state, path);

    let odf_path = Path::new(path);
    // Hauptwerk sets (*.Organ_Hauptwerk_xml) use a different format; route them to
    // the Hauptwerk importer, which translates to the same OrganDefinition so the
    // streaming-load + DTO + noise-filter below are shared with GrandOrgue.
    // Veilig annuleerpunt 1: direct bij het begin van de load. Dit dekt het
    // scenario dat de gebruiker heel snel annuleert nadat ze op het verkeerde
    // orgel klikten.
    if state.load_annulering.load(std::sync::atomic::Ordering::Relaxed) {
        info!("Orgelload geannuleerd vóór parse");
        return Err(melding_geannuleerd());
    }
    let mut definition = if let Some(project) = compiled_project {
        *state.laatste_importverslag.write() = Some(project.import_report);
        project.definition
    } else if vpo_sampler::is_hauptwerk_path(odf_path) {
        info!("Detected Hauptwerk organ definition");
        // Een door de gebruiker gekozen pakketmap (per orgel onthouden) gaat voor.
        let root = crate::import_pakketroot::opgeslagen(&state.app_data_dir, path);
        let (res, verslag) = vpo_sampler::load_hauptwerk_met_verslag(odf_path, root.as_deref());
        *state.laatste_importverslag.write() = Some(verslag);
        res.map_err(|e| format!("Failed to parse Hauptwerk ODF: {}", e))?
    } else {
        let d = OrganDefinition::load(odf_path)
            .map_err(|e| format!("Failed to parse ODF: {}", e))?;
        // GrandOrgue kent geen losse pakketten: wat de definitie bevat is geladen.
        *state.laatste_importverslag.write() = Some(vpo_sampler::ImportReport::uit_definitie(
            "grandorgue", "", path, &d.organ.church_name, d.stops.len(), d.manuals.len(), d.couplers.len(),
        ));
        d
    };

    // Tidy division/manual names (strip "N. " ordinals like "2. Hauptwerk"). The
    // name is the routing key for divisions AND couplers, so cleaning it here keeps
    // everything downstream consistent. (Hauptwerk names are already clean → no-op.)
    if !is_project {
        for manual in &mut definition.manuals {
            manual.name = clean_division_name(&manual.name);
        }
    }

    // Registers die de gebruiker voor dit orgel niet wil laden (F2): eerst uit de definitie halen, voordat er iets
    // van gemaakt wordt, zodat de schatting van het geheugen, de laadroute en de knoppen een kleiner orgel zien.
    // Een orgel zonder bewaarde keuze laadt alles.
    {
        let gekozen = crate::register_filter::schoon(
            saved_settings_for(state, path).map(|s| s.niet_geladen_registers).unwrap_or_default());
        let (tabel, weggelaten) = crate::register_filter::pas_toe(&mut definition, &gekozen);
        if weggelaten > 0 {
            info!("Registers niet geladen op verzoek: {} van de {}", weggelaten, tabel.len());
        }
        *state.niet_geladen_registers.write() = gekozen;
        *state.register_geheugen.write() = tabel;
    }

    // GrandOrgue registermechaniek (0.7.101): "Stop attack noise {naam}" en
    // "Stop release noise {naam}" matchen aan hun echte stop en in
    // `stop_action_clicks` zetten. Hauptwerk-sets vullen die map al in de
    // importer; verzamel_go_registermechaniek overschrijft daar niets.
    definition.verzamel_go_registermechaniek();
    // GrandOrgue toetsmechaniek (0.8.4): "Key action {klavier} Attack/Release"
    // als stops in het manual zelf; vult `keyboard_clicks` zoals de
    // Hauptwerk-importer dat uit de "Key action noises"-ranks doet.
    definition.verzamel_go_toetsmechaniek();

    info!("Parsed organ: {} by {}", definition.organ.church_name, definition.organ.organ_builder);

    // Divisions sitting in a swell box: een divisie is 'enclosed' wanneer de
    // meerderheid van haar échte registers op een windchest staat die een
    // Enclosure refereert. Structureel (geen naam-match): fixt sets waar de
    // windchest-naam afwijkt van de divisienaam (bv. Bureå "Enclosed Manual
    // wind-chest") en dekt ook de Hauptwerk-import (enclosure-per-windchest).
    let enclosed_divs: std::collections::HashSet<String> = definition.manuals.iter()
        .filter(|m| {
            let (enclosed, total) = m.stop_ids.iter()
                .filter_map(|sid| definition.stops.iter().find(|s| s.id == *sid))
                .filter(|s| !s.is_noise_or_mechanical())
                .fold((0usize, 0usize), |(e, t), s| {
                    let enc = project_jm_zwel.contains(&s.id) || definition.windchests.iter()
                        .any(|w| w.number == s.windchest_group && !w.enclosure_ids.is_empty());
                    (e + enc as usize, t + 1)
                });
            total > 0 && enclosed * 2 >= total
        })
        .map(|m| m.name.clone())
        .collect();
    if !enclosed_divs.is_empty() {
        info!("Swell-enclosed divisions: {:?}", enclosed_divs);
    }
    // Voorstel voor de zwelkast uit de waarden van de set (E5); alleen gebruikt
    // als het orgel "Zwelkast van de set gebruiken" aan heeft. Pas na
    // `reset_division_settings` in de staat gezet: die wist de oude orgelgebonden
    // gegevens.
    let zwelkast_voorstel = {
        let voorstel = crate::zwelkast_set::voorstel_uit_definitie(&definition);
        if !voorstel.is_empty() {
            info!(
                "Zwelkastwaarden van de set: {}",
                voorstel.iter().map(|v| format!("{} {:.1} dB / {:.0} Hz", v.division, v.min_db, v.filter_cutoff)).collect::<Vec<_>>().join(", ")
            );
        }
        voorstel
    };

    // Load samples via het preload + achtergrond-stream-mechanisme (zelfde route
    // als de custom sample-mappen, do_load_samples_from_directory). We laden NIET
    // eager elke sample volledig in RAM — dat liet grote GrandOrgue-sets vastlopen
    // (honderden lange samples ineens → geheugendruk/swapping → app onresponsief).
    // In plaats daarvan: alleen de attack (de ingestelde startbuffer, audio::preload_ms) per uniek
    // bestand inlezen voor directe respons; de audio-thread streamt de volledige
    // sample op de achtergrond zodra een noot gespeeld wordt.
    // Hertemper-indicator voor de DTO: aantal pijpen met plausibele gemeten
    // toonhoogte / aantal speelbare pijpen (gevuld in het laadblok hieronder).
    let retune_pipes: usize;
    let retune_total: usize;
    // Pijpen met een release-opname (= opgenomen kerkakoestiek). Zie
    // OrganInfoDto::release_pipes.
    let release_pipes: usize;
    // Perspectieven-plan (gevuld in het laadblok; ná reset_organ_scoped_state
    // in state.perspectives gezet — anders wist de reset hem direct weer).
    let persp: Vec<PerspectiveRuntime>;
    // Registers met échte tremulant-opnamen (GO `IsTremulant=1`, Hauptwerk
    // "tremmed"-laag): vult StopDto.has_tremulant en de engine-set die de
    // synth-LFO voor die registers uitschakelt.
    let mut stops_with_trem: std::collections::HashSet<u32> = std::collections::HashSet::new();
    // F3: vanaf hier gaat alles voor de audio-engine in één bundel, die pas aan het eind verstuurd wordt (zie
    // `orgelbundel.rs`). Annuleren of een fout onderweg: de engine houdt het vorige orgel, heel.
    let orgel_bundel = crate::orgelbundel::OrgelBundel::begin();
    {
        use std::collections::{HashMap, HashSet};
        use std::path::PathBuf;
        use std::sync::Arc;
        use rayon::prelude::*;
        use vpo_sampler::{load_audio_preload_ms, load_wav_preload_segment_ms, PipeDef, PreloadBuffer, PreloadSegment};
        let preload_ms = crate::audio::preload_ms();

        /// Welke uitsnede van een bestand geladen moet worden — attacks en
        /// release-segmenten van hetzélfde bestand zijn verschillende buffers.
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        enum SegKey {
            Attack,
            /// `require_cue`: same-file release (moet loop+cue hebben, anders
            /// bestaat er geen release); anders apart release-bestand (start op
            /// cue-marker als die er is, anders frame 0).
            Release { cue_override: Option<u32>, require_cue: bool },
        }

        // (stop_id, pipe_num) → concreet samplepad. Referenties (REF:...) worden
        // hier al opgelost zodat de achtergrond-loader rechtstreeks van het bestand
        // kan streamen. pipe_num = pijp-index+1 (zoals de NoteOn-route verwacht:
        // midi_note - first_midi_note + 1).
        let mut load_tasks: Vec<((u32, u32), PathBuf)> = Vec::new();
        // HarmonicShaping per pijp-laagsleutel (0.9.41): het high-shelf-filter
        // dat op de aanslag, de releases én de tremulantlaag van deze pijp moet.
        // De release-/trem-sleutels leiden terug naar deze sleutel door
        // RELEASE_KEY_MASK weg te maskeren (zie de fan-out verderop).
        let mut harm_shelves: HashMap<(u32, u32), vpo_sampler::HarmShelf> = HashMap::new();
        let codm_random_aan = state.codm_random_stemming.load(std::sync::atomic::Ordering::Relaxed);
        // Percussieve stops (one-shot: klok e.d.) en ODF-looppunten per bestand.
        // GrandOrgue-regel: zodra de ODF een loop opgeeft, winnen die van de
        // smpl-chunk in de WAV (override, geen fallback).
        let mut percussive_stops: HashSet<u32> = HashSet::new();
        let mut odf_loops: HashMap<PathBuf, (u32, u32)> = HashMap::new();
        // ODF-intonatie per pijp: de volledige GrandOrgue-hiërarchie
        // Organ × Windchest × Stop/Rank × Pipe. AmplitudeLevel% en Gain-dB
        // stapelen als dB-som; PitchTuning (cents) wordt gesommeerd.
        // PitchCorrection blijft hier bewust BUITEN: dat is in GrandOrgue een
        // bewuste, OPGETELDE afwijking (zwever van een celeste) die alléén in
        // hertemper-modus meetelt — zie `retune_inputs` hieronder / retune.rs.
        // In "Origineel" telt alléén PitchTuning (anders zweeft een Voix
        // Céleste dubbel).
        let mut odf_voicings: HashMap<(u32, u32), (f32, f32)> = HashMap::new();
        // Hertemperen op gemeten pijptoonhoogte: per speelbare pijp de invoer
        // voor retune::retune_cents + het attack-pad (voor de smpl-meting uit
        // de preload-buffer) + de HW-terugval (originele pijptoon).
        let mut retune_inputs: Vec<((u32, u32), PathBuf, crate::retune::PipePitchInput, Option<f32>)> = Vec::new();
        // Origineel-route voor pijpen waarvan de definitie de samplepitch aan
        // de WAV overlaat: (sleutel, bestand, originele pijptoon, dB).
        let mut origineel_na_wav: Vec<((u32, u32), PathBuf, f32, f32)> = Vec::new();
        let mut zwevende_registers: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        // Hauptwerk "Original organ tuning" op pijpniveau (0.7.94): tellers
        // voor de logregel over hoeveel pijpen een `origineel − bestandstoon`-
        // correctie meekrijgen (vervangen of hergestemde opnamen).
        let mut hw_origineel_toegepast: usize = 0;
        let mut hw_origineel_verworpen: usize = 0;
        // Door de sampleset opgegeven crossfade-duur per release-key (ms):
        // GrandOrgue `ReleaseCrossfadeLength`, 1-3000 ms.
        let mut release_xfade: HashMap<(u32, u32), u32> = HashMap::new();
        // Aantal pijpen met een aparte tremulant-opname (voor de logregel).
        let mut trem_pipe_count = 0usize;
        // Release-samples (opgenomen kerkakoestiek), onder de gemarkeerde key
        // (pipe_num | RELEASE_PIPE_FLAG). Twee vormen: een apart release-bestand,
        // of het release-segment ná de loop in het attack-bestand zelf
        // (cue-marker, GrandOrgue-model voor oudere natte sets).
        let mut release_tasks: Vec<((u32, u32), PathBuf, SegKey)> = Vec::new();
        // Toetsduur-release-metadata: (stop, pijp) → gesorteerde (max_ms, key).
        let mut release_meta: Vec<((u32, u32), Vec<(i32, u32)>)> = Vec::new();

        /// Zet de release-bestanden van één pijp om in laadtaken + toetsduur-meta.
        /// `key_pipe` is de pijpsleutel (met laagbits en, voor de tremulantstand,
        /// `TREM_FLAG`); de release-keys krijgen daar `RELEASE_PIPE_FLAG` en —
        /// voor de kortere MaxKeyPressTime-varianten — een index in bits 24-26 bij.
        ///
        /// Alle losse release-bestanden (R0/R1/…, toetsduur-varianten): oplopend
        /// op MaxKeyPressTime, de default (-1/None, langste) achteraan op de
        /// klassieke index-loze key — sets met één release gedragen zich exact als
        /// voorheen. De audio-thread kiest per NoteOff op de gespeelde duur
        /// (RegisterReleaseMeta, 0.7.26). Zonder losse bestanden: het
        /// release-segment ná de loop in het attack-bestand zelf (cue-marker).
        #[allow(clippy::too_many_arguments)]
        fn push_pipe_releases(
            stop_id: u32,
            key_pipe: u32,
            attack_path: &PathBuf,
            attack_cue: Option<u32>,
            load_release: Option<bool>,
            percussive: bool,
            releases: &[vpo_sampler::ReleaseDef],
            release_tasks: &mut Vec<((u32, u32), PathBuf, SegKey)>,
            release_meta: &mut Vec<((u32, u32), Vec<(i32, u32)>)>,
            release_xfade: &mut HashMap<(u32, u32), u32>,
        ) {
            let default_key = (stop_id, key_pipe | crate::audio::RELEASE_PIPE_FLAG);
            let mut file_releases: Vec<&vpo_sampler::ReleaseDef> = releases
                .iter()
                .filter(|r| r.path != *attack_path)
                .collect();
            if !file_releases.is_empty() {
                file_releases.sort_by_key(|r| match r.max_key_press_time_ms {
                    None | Some(-1) => i64::MAX,
                    Some(t) => t as i64,
                });
                // Alleen releases mét toetsduurgrens (Palo-sets: 150/300/450/600
                // ms; CODM korte/middellange release)? Dan is de release in het
                // aanslagbestand zelf de onbegrensde standaard, zoals bij
                // GrandOrgue (0.9.40). Tot nu toe werd de langste getimede
                // release de standaard en klonk een lang aangehouden noot met
                // de staart van een korte. Heeft het aanslagbestand geen
                // cue-marker, dan valt de engine terug op die langste.
                let alleen_getimed = !percussive && load_release.unwrap_or(true)
                    && file_releases.iter().all(|r| matches!(r.max_key_press_time_ms, Some(t) if t >= 0));
                file_releases.truncate(if alleen_getimed { 7 } else { 8 }); // idx past in 3 bits + default
                let n = file_releases.len();
                let mut meta: Vec<(i32, u32)> = Vec::with_capacity(n + 1);
                for (idx, rel) in file_releases.iter().enumerate() {
                    let kp = if idx + 1 == n && !alleen_getimed {
                        default_key.1 // default/langste → klassieke key
                    } else {
                        key_pipe | crate::audio::RELEASE_PIPE_FLAG | (((idx as u32) + 1) << 24)
                    };
                    release_tasks.push((
                        (stop_id, kp),
                        rel.path.clone(),
                        SegKey::Release { cue_override: rel.cue_point, require_cue: false },
                    ));
                    if let Some(ms) = rel.crossfade_ms {
                        release_xfade.insert((stop_id, kp), ms);
                    }
                    meta.push((
                        match rel.max_key_press_time_ms { None | Some(-1) => -1, Some(t) => t },
                        kp,
                    ));
                }
                if alleen_getimed {
                    release_tasks.push((
                        default_key,
                        attack_path.clone(),
                        SegKey::Release { cue_override: attack_cue, require_cue: true },
                    ));
                    meta.push((-1, default_key.1));
                }
                if meta.len() > 1 {
                    release_meta.push(((stop_id, key_pipe), meta));
                }
            } else if !percussive && load_release.unwrap_or(true) {
                // Geen apart release-bestand: probeer het release-segment uit het
                // attack-bestand zelf (loop + cue). De loader slaat dit stil over
                // als het bestand geen cue-marker/loop heeft.
                release_tasks.push((
                    default_key,
                    attack_path.clone(),
                    SegKey::Release { cue_override: attack_cue, require_cue: true },
                ));
            }
        }

        let organ_db = ampl_to_db(definition.organ.amplitude_level) + definition.organ.gain_db;
        let organ_cents = definition.organ.pitch_tuning_cents;
        // Windchest-niveau inschaling per groepsnummer: (dB, PitchTuning,
        // PitchCorrection).
        let windchest_voicing: HashMap<u32, (f32, f32, f32)> = definition.windchests.iter()
            .map(|w| (w.number, (ampl_to_db(w.amplitude_level) + w.gain_db, w.pitch_tuning_cents, w.pitch_correction_cents)))
            .collect();
        // Perspectieven (0.7.38): welke labels laden (opgeslagen/runtime-
        // voorkeur; standaard alleen het primaire) en het laadplan per stop
        // voor de NoteOn-fan-out in de audio-thread. Echte extra ranks
        // (laag zonder perspectief) worden altijd geladen.
        let saved_persp = perspective_prefs_for(state, path);
        let mut persp_plan = plan_perspectives(&definition, &saved_persp);
        let buffer_map = preload_buffers_per_label(&definition);
        // RAM-rem (0.8.1): alles laden mag niet meer dan de helft van het
        // geheugen kosten; anders alleen de dichtstbijzijnde positie. Zet een
        // mens-leesbare waarschuwing klaar voor de UI (0.9.13), ook als de
        // organist zelf vinkjes heeft gezet maar de schatting dicht bij het
        // RAM-plafond komt.
        let ingegrepen = rem_op_geheugen(&mut persp_plan, !saved_persp.is_empty(), &buffer_map);
        bereken_geheugen_waarschuwing(&persp_plan, &buffer_map, ingegrepen);
        // "Alles laden" (0.7.47): ook de uitgeschakelde posities komen in het
        // geheugen, zodat wisselen ogenblikkelijk is in plaats van een herlaad.
        // Uitgeschakelde posities worden na het laden stilgezet (gain), niet
        // weggelaten.
        // De keuze van DÍT orgel: `restore_organ_settings` zet de vlag in
        // `state` pas ná de load, dus bij de eerste load na het opstarten
        // stond daar nog de standaardwaarde (aan) of die van het vorige orgel
        // → een orgel met "alleen front" laadde toch alle posities (0.9.34).
        // Nieuw orgel zonder instellingen: uit (niet de stand van het vorige).
        let alles_laden_keuze = saved_settings_for(state, path)
            .map(|s| s.load_all_perspectives)
            .unwrap_or(false);
        let alles_laden = alles_laden_keuze
            && alle_posities_passen(&persp_plan, &buffer_map, fysiek_geheugen_bytes());
        if alles_laden_keuze && !alles_laden {
            warn!("Alle opnameposities laden: past niet in de helft van het RAM — alleen de ingeschakelde posities geladen");
        }
        // Plafond voor volledig geladen samples afstemmen op wat er nu vrij is
        // (F1), met de preload van precies de posities die nu geladen worden.
        crate::geheugen::zet_laatste_buffers(
            schatting_preload_buffers_voor(&persp_plan, &buffer_map, alles_laden)
                + buffer_map.get(GEEN_PERSPECTIEF).copied().unwrap_or(0) as u64);
        crate::geheugen::pas_plafond_toe(
            schatting_preload_bytes_voor(&persp_plan, &buffer_map, alles_laden) + vaste_preload_bytes(&buffer_map));
        let enabled_labels: HashSet<String> = persp_plan.iter()
            .filter(|p| alles_laden || p.enabled)
            .map(|p| p.name.clone())
            .collect();
        let mut rank_layout: HashMap<u32, Vec<(u8, u8)>> = HashMap::new();
        let mut skipped_layers = 0usize;
        for stop in &definition.stops {
            // Sla mechaniek-/ruisopnamen over (klep-/registergeluid, blaasbalg,
            // ambient) — die horen geen speelbaar register te zijn.
            if stop.is_noise_or_mechanical() {
                continue;
            }
            if stop.percussive {
                percussive_stops.insert(stop.id);
            }
            let (wc_db, wc_cents, _wc_pc) = windchest_voicing.get(&stop.windchest_group)
                .copied()
                .unwrap_or((0.0, 0.0, 0.0));
            let stop_db = ampl_to_db(stop.amplitude_level) + stop.gain_db;
            let stop_cents = stop.pitch_tuning_cents;
            for (layer_idx, layer_persp, layer_pipes) in stop.all_layers() {
            if let Some(p) = layer_persp {
                if !enabled_labels.contains(p) {
                    skipped_layers += 1;
                    continue;
                }
            }
            let slot = persp_plan.iter()
                .position(|x| Some(x.name.as_str()) == layer_persp)
                .map(|i| i as u8 + 1)
                .unwrap_or(0);
            let mut layer_any = false;
            for (pipe_idx, pipe) in layer_pipes.iter().enumerate() {
                // Engine-sleutel: pijpindex in bits 0-15, laag in bits 16-23.
                let pipe_num = crate::audio::layer_key((pipe_idx + 1) as u32, layer_idx);
                let resolved_opt = definition.resolve_reference(pipe);
                if resolved_opt.is_none() && matches!(pipe, PipeDef::Reference { .. }) {
                    // Onopgeloste REF was voorheen VOLLEDIG stil — de toets deed
                    // het gewoon niet, zonder één logregel (de bekende
                    // "stille toetsen"-klacht bij GO-imports). Nu benoemen we
                    // precies welke pijp van welk register geen sample kreeg.
                    warn!(
                        "Stop {} ('{}') pijp {}: REF-verwijzing onopgelost — deze toets blijft stil ({:?})",
                        stop.id, stop.name, pipe_num, pipe
                    );
                }
                if let Some(resolved) = resolved_opt {
                    if let PipeDef::Sample { path, extra } = resolved {
                        let effective_percussive = extra.percussive.unwrap_or(stop.percussive);
                        if extra.percussive == Some(true) {
                            percussive_stops.insert(stop.id);
                        }
                        // Is de PRIMAIRE opname de tremulantvariant (ODF
                        // `{key}IsTremulant=1`), dan staat de droge in een extra
                        // attack — die wint dan als attack-bestand van deze pijp.
                        let (path, attack_loop, attack_cue, attack_load_release) = match &extra.dry_attack {
                            Some(a) => (&a.path, (a.loop_start, a.loop_end), a.cue_point, a.load_release),
                            None => (path, (extra.loop_start, extra.loop_end), extra.cue_point, extra.load_release),
                        };
                        if let (Some(ls), Some(le)) = attack_loop {
                            if le > ls {
                                odf_loops.entry(path.clone()).or_insert((ls, le));
                            }
                        }
                        let pipe_db = extra.amplitude_level.map(ampl_to_db).unwrap_or(0.0)
                            + extra.gain_db.unwrap_or(0.0);
                        let total_db = organ_db + wc_db + stop_db + pipe_db;
                        // Hauptwerk-"Original organ tuning" op pijpniveau: als
                        // het bestand bekend is én de originele orgeltoon, zet
                        // de pijp op de originele toon door `origineel −
                        // bestandstoon` aan de ODF-PitchTuning toe te voegen.
                        // Voor de ~95 % van de pijpen waar origineel exact gelijk
                        // is aan de bestandstoon is deze delta 0 en blijft het
                        // sample bit-identiek klinken. Voor Hauptwerks truc
                        // "pijp 79 ← bestand 77-f" wordt het de verschuiving
                        // naar de echte orgeltoon (ongeveer +200 ct). In
                        // hertemper-modus telt deze offset NIET mee: daar wordt
                        // odf_retune_map gebruikt (audio.rs:5202), dat intern
                        // zelf met `original_cents` werkt (retune.rs). Grens:
                        // |delta| ≤ 600 ct (GO-plausibiliteitsgrens).
                        // Samplepitch volgens de gekozen methode: staat hij
                        // niet in de definitie, dan beslist de smpl-chunk van
                        // de WAV en volgt de correctie ná het laden.
                        let odf_measured = crate::retune::odf_measured_cents(extra);
                        let hw_origineel_delta = match (extra.original_pitch_cents, odf_measured) {
                            (Some(orig), Some(sample)) => match crate::retune::origineel_delta(orig, sample) {
                                Some(d) => {
                                    // Alleen échte correcties tellen in het log;
                                    // bij de meeste pijpen is origineel exact de
                                    // bestandstoon (delta 0).
                                    if d.abs() > 0.5 { hw_origineel_toegepast += 1; }
                                    d
                                }
                                None => {
                                    hw_origineel_verworpen += 1;
                                    0.0
                                }
                            },
                            (Some(orig), None) => {
                                origineel_na_wav.push(((stop.id, pipe_num), path.clone(), orig, total_db));
                                0.0
                            }
                            _ => 0.0,
                        };
                        // CODM: vaste willekeurige stemafwijking per pijp (alleen met het effect aan).
                        let rnd_cents = if codm_random_aan { extra.random_tuning_cents.unwrap_or(0.0) } else { 0.0 };
                        let total_cents = organ_cents + wc_cents + stop_cents
                            + extra.pitch_tuning_cents.unwrap_or(0.0)
                            + hw_origineel_delta
                            + rnd_cents;
                        if total_db.abs() > 0.01 || total_cents.abs() > 0.01 {
                            odf_voicings.insert((stop.id, pipe_num), (total_db, total_cents));
                        }
                        // A project preserves original tuning per source. A
                        // separately recorded tremulant may need its OWN
                        // original-pipe minus sample-pitch correction.
                        if is_project {
                            if let Some(trem) = &extra.tremulant_attack {
                                let key = (stop.id, pipe_num | crate::audio::TREM_FLAG);
                                let delta = match (extra.original_pitch_cents, trem.sample_pitch_cents) {
                                    (Some(original), Some(sample)) => crate::retune::origineel_delta(original, sample).unwrap_or(0.0),
                                    (Some(original), None) => {
                                        origineel_na_wav.push((key, trem.path.clone(), original, total_db));
                                        0.0
                                    }
                                    _ => 0.0,
                                };
                                // Keep a zero entry too: it must shadow a
                                // nonzero dry-sample correction for this pipe.
                                odf_voicings.insert(key, (total_db, total_cents - hw_origineel_delta + delta));
                            }
                        }
                        // Hertemper-invoer met EIGENAAR-semantiek: bij een REF
                        // (Octaaf 4' → Prestant 8') gelden toets, HarmonicNumber,
                        // PitchCorrection en windchest van de eigenaar-stop, zodat
                        // de geleende pijp exact dezelfde correctie krijgt als het
                        // origineel (GO: GOReferencePipe speelt de eigenaar-pijp).
                        if let Some((owner, owner_idx, _)) = definition.resolve_reference_owner(stop, pipe_idx, pipe) {
                            let owner_wc_pc = windchest_voicing.get(&owner.windchest_group).map(|v| v.2).unwrap_or(0.0);
                            let key_midi = extra.key_midi_note
                                .unwrap_or(stop_first_midi(&definition, owner) + owner_idx as u32);
                            // Zwevende stem (0.8.91): eigen afwijking behouden
                            // als de definitie niets zegt (keep 100 %). Een
                            // opgave in de definitie (HW-schemacode, GO-
                            // PitchCorrection) gaat altijd voor.
                            let zwevend = crate::retune::is_zwevend_naam(&stop.name)
                                || (layer_idx > 0 && stop.layers.get(layer_idx as usize - 1)
                                    .is_some_and(|l| crate::retune::is_zwevend_naam(&l.name)));
                            if zwevend && extra.retune_keep_pct.is_none() {
                                zwevende_registers.insert(stop.name.clone());
                            }
                            let hierarchie_pc = definition.organ.pitch_correction_cents
                                + owner_wc_pc
                                + owner.pitch_correction
                                + rnd_cents;
                            retune_inputs.push((
                                (stop.id, pipe_num),
                                path.clone(),
                                crate::retune::pipe_pitch_input(
                                    extra, key_midi, owner.harmonic_number, hierarchie_pc,
                                    zwevend, odf_measured, total_cents,
                                ),
                                // Terugval als de WAV geen smpl-pitch draagt:
                                // de originele pijptoon (Hauptwerk), anders de
                                // nominale toon van de gekozen opname (CODM).
                                extra.original_pitch_cents.or(extra.keuze_sample_cents),
                            ));
                            // Tremulant-opname van deze pijp (0.8.87): een
                            // eigen hertemper-invoer onder de TREM-sleutel. De
                            // tremmed-laag is bij Hauptwerk-sets een aparte
                            // opname (AlternateRankID) met haar eigen stemming;
                            // tot 0.8.86 erfde ze de correctie van de droge
                            // pijp (`& !RELEASE_KEY_MASK` strips bit 30) en
                            // klonk ze met tremulant aan vals. Zonder ODF-
                            // meting valt de lus hieronder terug op de smpl-
                            // chunk van het tremulant-bestand zelf.
                            if let Some(trem) = &extra.tremulant_attack {
                                retune_inputs.push((
                                    (stop.id, pipe_num | crate::audio::TREM_FLAG),
                                    trem.path.clone(),
                                    crate::retune::pipe_pitch_input(
                                        // De tremulantlaag is een eigen opname met
                                        // een eigen toonhoogte: geef háár ODF-
                                        // samplepitch door (0.9.24). Is die er niet,
                                        // dan valt de lus hieronder terug op de
                                        // smpl-chunk van het trem-bestand zelf.
                                        extra, key_midi, owner.harmonic_number, hierarchie_pc,
                                        zwevend, trem.sample_pitch_cents, total_cents,
                                    ),
                                    extra.original_pitch_cents,
                                ));
                            }
                        }
                        push_pipe_releases(
                            stop.id, pipe_num, path, attack_cue, attack_load_release,
                            effective_percussive, &extra.releases,
                            &mut release_tasks, &mut release_meta, &mut release_xfade,
                        );
                        load_tasks.push(((stop.id, pipe_num), path.clone()));
                        if let Some(shelf) = extra.harm_shelf {
                            harm_shelves.insert((stop.id, pipe_num), shelf);
                        }
                        // Tremulant-OPNAME van deze pijp (GrandOrgue
                        // `{key}Attack{jjj}IsTremulant=1`, Hauptwerk "tremmed"-laag):
                        // een gewone preload onder dezelfde sleutel + TREM_FLAG.
                        // Attack, achtergrond-load, full sample en release staan zo
                        // per tremulantstand apart — NoteOn kiest de sleutel op de
                        // stand van het register.
                        if let Some(trem) = &extra.tremulant_attack {
                            let trem_pipe = pipe_num | crate::audio::TREM_FLAG;
                            if let (Some(ls), Some(le)) = (trem.loop_start, trem.loop_end) {
                                if le > ls {
                                    odf_loops.entry(trem.path.clone()).or_insert((ls, le));
                                }
                            }
                            // Releases van de tremulantstand. Is `tremulant_releases`
                            // leeg (geen trem-specifieke releases), dan blijft alleen
                            // de same-file-terugval over en valt NoteOff verder
                            // vanzelf terug op de droge release van dezelfde pijp.
                            push_pipe_releases(
                                stop.id, trem_pipe, &trem.path, trem.cue_point, trem.load_release,
                                effective_percussive, &extra.tremulant_releases,
                                &mut release_tasks, &mut release_meta, &mut release_xfade,
                            );
                            load_tasks.push(((stop.id, trem_pipe), trem.path.clone()));
                            stops_with_trem.insert(stop.id);
                            trem_pipe_count += 1;
                        }
                        layer_any = true;
                    }
                }
            }
            if layer_any {
                rank_layout.entry(stop.id).or_default().push((layer_idx, slot));
            }
            } // for layer
        }
        let multi_layer_stops = rank_layout.values().filter(|v| v.len() > 1).count();
        if multi_layer_stops > 0 || skipped_layers > 0 {
            info!(
                "Lagen: {} stops met meerdere lagen geladen, {} perspectief-lagen overgeslagen (uitgeschakeld); perspectieven: {:?}",
                multi_layer_stops, skipped_layers,
                persp_plan.iter().map(|p| format!("{}={}", p.name, if p.enabled { "aan" } else { "uit" })).collect::<Vec<_>>()
            );
        }

        // GrandOrgue-stops delen vaak één rank: meerdere (stop,pijp)-keys wijzen
        // dan naar hetzelfde bestand. Laad elke UNIEKE (bestand, segment)-combinatie
        // maar één keer en deel de Arc<PreloadBuffer> over alle keys (minder
        // disk-I/O en minder geheugen).
        let mut seen: HashSet<(PathBuf, SegKey)> = HashSet::new();
        let unique_loads: Vec<(PathBuf, SegKey)> = load_tasks
            .iter()
            .map(|(_, p)| (p.clone(), SegKey::Attack))
            .chain(release_tasks.iter().map(|(_, p, seg)| (p.clone(), *seg)))
            .filter(|entry| seen.insert(entry.clone()))
            .collect();

        info!(
            "GrandOrgue: {} pijp-keys, {} unieke (bestand, segment)-loads — attack-preloads laden...",
            load_tasks.len(),
            unique_loads.len()
        );
        let start_time = std::time::Instant::now();
        // Voortgang naar de frontend: zonder events blijft de laad-overlay op 0%
        // staan en oogt een grote set (30-60s koud van schijf) als vastgelopen.
        let progress_total = unique_loads.len();
        let progress_count = std::sync::atomic::AtomicUsize::new(0);
        emit_load_progress(state, 0, progress_total, "Samples laden");
        // Gebruik één gedeelde teller per onbekend formaat (WavPack/FLAC/Ogg)
        // zodat we één samenvatting kunnen loggen in plaats van N × "Failed to
        // preload": een set van 4000 WavPack-samples spamde eerder het log en
        // de gebruiker zag niet dat het aan het bestandsformaat lag.
        let container_counts: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, (usize, PathBuf)>>> =
            std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
        let compact_preloads = std::sync::atomic::AtomicUsize::new(0);
        let mut path_buffers: HashMap<(PathBuf, SegKey), Arc<PreloadBuffer>> = unique_loads
            .par_iter()
            .filter_map(|entry| {
                let (p, seg) = entry;
                let n = progress_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if n.is_multiple_of(100) || n == progress_total {
                    emit_load_progress(state, n, progress_total, "Samples laden");
                }
                let result = match seg {
                    SegKey::Attack => load_audio_preload_ms(p, preload_ms),
                    SegKey::Release { cue_override, require_cue } => load_wav_preload_segment_ms(
                        p,
                        preload_ms,
                        PreloadSegment::Release { cue_override: *cue_override, require_cue: *require_cue },
                    ),
                };
                match result {
                    Ok(mut buf) => {
                        // C2: direct na het decoderen in de bitdiepte van de bron bewaren als dat exact kan
                        // (bit-identiek); de waarden zitten dan nog in de cache en het werk is over de kernen
                        // verdeeld. Wat later nog bewerkt wordt (harmonische plank) zet zichzelf terug naar f32.
                        let rechts = buf.attack_right.as_mut();
                        if vpo_sampler::Monsters::compacteer_paar_tot(&mut buf.attack_data, rechts, crate::audio::sample_opslag_max()) != vpo_sampler::monsters::Soort::F32 {
                            compact_preloads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        }
                        Some((entry.clone(), Arc::new(buf)))
                    }
                    Err(e) => {
                        // Same-file release zonder cue/loop is geen fout: dat
                        // bestand heeft simpelweg geen release-segment.
                        if matches!(seg, SegKey::Release { require_cue: true, .. }) {
                            return None;
                        }
                        // Alternatieve audio-container? Dan één keer samen-
                        // vatten per container-naam i.p.v. per bestand.
                        let msg = e.to_string();
                        let container = ["WavPack", "FLAC", "Ogg", "MP3", "CAF", "AIFF"]
                            .iter()
                            .find(|naam| msg.contains(**naam))
                            .copied();
                        match container {
                            Some(naam) => {
                                if let Ok(mut map) = container_counts.lock() {
                                    let entry = map.entry(naam.to_string())
                                        .or_insert_with(|| (0usize, p.clone()));
                                    entry.0 += 1;
                                }
                            }
                            None => {
                                warn!("Failed to preload {:?}: {}", p, e);
                            }
                        }
                        None
                    }
                }
            })
            .collect();
        // Samenvatting per container-formaat: één duidelijke melding, niet
        // duizenden. WavPack wordt sinds 0.9.35 gelezen; alleen wat de decoder
        // weigert (hybride, >2 kanalen) komt hier nog terecht.
        if let Ok(map) = container_counts.lock() {
            for (naam, (aantal, voorbeeld)) in map.iter() {
                warn!(
                    "{} samples in {}-formaat niet gelezen en overgeslagen. Voorbeeld: {:?}",
                    aantal, naam, voorbeeld
                );
                emit_container_warning(state, naam, *aantal);
            }
        }

        // ODF-looppunten: GrandOrgue-regel — heeft de ODF een loop, dan winnen
        // die van de smpl-chunk (override). Looppunten zijn bestandsframes; de
        // buffer is onset-getrimd, dus verschuiven met trim_start. De Arc's zijn
        // hier nog uniek (net gebouwd), dus get_mut werkt.
        let mut odf_loops_applied = 0usize;
        for (path, (ls, le)) in &odf_loops {
            if let Some(buf) = path_buffers.get_mut(&(path.clone(), SegKey::Attack)) {
                if let Some(b) = Arc::get_mut(buf) {
                    let trim = b.trim_start as u64;
                    let (ls, le) = (*ls as u64, *le as u64);
                    // Loop-begin vóór de trim = loopgebied aangetast → geen
                    // (verschoven) looppunten zetten; de engine-fallback is
                    // dan betrouwbaarder dan een fout loop-begin.
                    if ls >= trim && le > ls {
                        let a = ls - trim;
                        let mut e = le - trim;
                        // Zelfde fase-uitlijning als het smpl-pad: de eerste
                        // ~2 s van elke noot loopt op deze buffer.
                        if (e as usize) <= b.attack_data.len() {
                            let l = b.attack_data.naar_f32();
                            let r = b.attack_right.as_ref().map(|r| r.naar_f32());
                            if let Some(better) = vpo_sampler::optimize_loop_end_lr(
                                &l, r.as_deref(), a as usize, e as usize,
                            ) {
                                e = better as u64;
                            }
                        }
                        b.loop_start = Some(a);
                        b.loop_end = Some(e);
                        odf_loops_applied += 1;
                    }
                }
            }
        }
        if odf_loops_applied > 0 {
            info!("ODF-looppunten toegepast op {} bestanden (override op smpl)", odf_loops_applied);
        }
        info!(
            "Loaded {} unieke preload-buffers in {:.2}s ({} compact opgeslagen)",
            path_buffers.len(),
            start_time.elapsed().as_secs_f32(),
            compact_preloads.load(std::sync::atomic::Ordering::Relaxed)
        );

        // Hertemper-tabel: per pijp de correctie in cents die in hertemper-
        // modus de ODF-PitchTuning VERVANGT. Meting (prioriteit): ODF/HW-
        // sampleveld > smpl-chunk van het attack-bestand > HW originele
        // pijptoon. Onplausibele metingen (> 600 ct t.o.v. PitchTuning, GO's
        // waarschuwingsgrens) vallen af — die pijp blijft op PitchTuning.
        for (key, path, orig, total_db) in origineel_na_wav {
            let gemeten = path_buffers
                .get(&(path, SegKey::Attack))
                .and_then(|b| crate::retune::measured_from_smpl(b.smpl_unity_note, b.smpl_pitch_fraction_cents));
            let Some(sample) = gemeten else { continue };
            match crate::retune::origineel_delta(orig, sample) {
                Some(d) if d.abs() > 0.01 => {
                    if d.abs() > 0.5 { hw_origineel_toegepast += 1; }
                    let e = odf_voicings.entry(key).or_insert((total_db, 0.0));
                    e.1 += d;
                }
                Some(_) => {}
                None => hw_origineel_verworpen += 1,
            }
        }

        // Samengesteld orgel met "Automatisch gelijkstemmen": de toonhoogtegegevens
        // van een bron zijn niet altijd te vertrouwen. Ontbreken ze, of vermelden de
        // opnamen gewoon de nominale noot terwijl het orgel hoger of lager staat, dan
        // bleef die bron op zijn eigen toonhoogte. Meet daarom per bron aan de opnamen
        // zelf hoeveel de werkelijke toon afwijkt van wat de gegevens zeggen (mediaan
        // over hooguit 64 pijpen in het middengebied). Vanaf 5 cent telt die afwijking
        // mee; bronnen met kloppende gegevens blijven ongemoeid.
        let mut bron_afwijking: HashMap<usize, f32> = HashMap::new();
        if !project_auto_bron.is_empty() {
            let mut kandidaten: std::collections::BTreeMap<usize, Vec<(&PathBuf, f32, f32)>> = Default::default();
            for (key, path, inp, original_cents) in &retune_inputs {
                let Some(&bron) = project_auto_bron.get(&key.0) else { continue };
                if key.1 & crate::audio::TREM_FLAG != 0 { continue; }
                let target = crate::retune::target_cents(inp.key_midi, inp.harmonic);
                if !(4800.0..=8400.0).contains(&target) { continue; }
                // Dezelfde volgorde als de hertemper-lus hieronder.
                let volgens_gegevens = inp.measured_cents
                    .or_else(|| path_buffers.get(&(path.clone(), SegKey::Attack))
                        .and_then(|b| crate::retune::measured_from_smpl_for_target(b.smpl_unity_note, b.smpl_pitch_fraction_cents, target)))
                    .or(*original_cents)
                    .unwrap_or(target);
                kandidaten.entry(bron).or_default().push((path, target, volgens_gegevens));
            }
            for (bron, lijst) in kandidaten {
                let stap = (lijst.len() / 64).max(1);
                let mut afwijkingen: Vec<f32> = lijst.iter().step_by(stap).filter_map(|(path, target, volgens_gegevens)| {
                    let b = path_buffers.get(&((*path).clone(), SegKey::Attack))?;
                    // Voorbij de aanspraak meten: het laatste deel van de startbuffer.
                    let n = b.attack_data.len();
                    let van = n * 2 / 5;
                    let tot = n.min(van + 16_384);
                    let mono: Vec<f32> = (van..tot).map(|i| b.attack_data.at(i)).collect();
                    crate::retune::geschatte_cents(&mono, b.sample_rate, *target).map(|c| c - volgens_gegevens)
                }).collect();
                if afwijkingen.len() < 8 {
                    info!("Samengesteld orgel: bron {}: te weinig meetbare pijpen ({}) om de toonhoogte te controleren", bron + 1, afwijkingen.len());
                    continue;
                }
                afwijkingen.sort_by(|a, b| a.total_cmp(b));
                let mediaan = afwijkingen[afwijkingen.len() / 2];
                let spreiding = afwijkingen[afwijkingen.len() * 3 / 4] - afwijkingen[afwijkingen.len() / 4];
                if mediaan.abs() >= 5.0 {
                    info!("Samengesteld orgel: bron {} klinkt {:+.1} cent anders dan de toonhoogtegegevens zeggen (gemeten aan {} pijpen, spreiding {:.1} cent); meegenomen bij het gelijkstemmen",
                        bron + 1, mediaan, afwijkingen.len(), spreiding);
                    bron_afwijking.insert(bron, mediaan);
                } else {
                    info!("Samengesteld orgel: bron {}: toonhoogtegegevens kloppen met de opnamen ({:+.1} cent, {} pijpen)", bron + 1, mediaan, afwijkingen.len());
                }
            }
        }

        let mut odf_retune: HashMap<(u32, u32), f32> = HashMap::new();
        let mut retune_rejected = 0usize;
        for (key, path, mut inp, original_cents) in retune_inputs {
            if inp.measured_cents.is_none() {
                let target = crate::retune::target_cents(inp.key_midi, inp.harmonic);
                inp.measured_cents = path_buffers
                    .get(&(path, SegKey::Attack))
                    .and_then(|b| crate::retune::measured_from_smpl_for_target(b.smpl_unity_note, b.smpl_pitch_fraction_cents, target))
                    .or(original_cents)
                    // Geen meting (MP3-pijpen, WAV zonder smpl): zoals GrandOrgue
                    // de pijp als nominaal zuiver beschouwen — de temperament-
                    // offsets gelden dan t.o.v. de nominale toon en de ODF-
                    // PitchCorrection wordt wél toegepast. Anders viel bij
                    // JM-Rec-sets in MP3 het hele hertemperen stilletjes weg.
                    .or(Some(target));
            }
            let had_measurement = inp.measured_cents.is_some();
            match crate::retune::retune_cents(&inp) {
                Some(c) => {
                    // Gemeten bronafwijking (alleen samengesteld orgel): ook een zwevende
                    // stem schuift mee en houdt zo haar zweving t.o.v. de rest.
                    let bron = project_auto_bron.get(&key.0).and_then(|bron| bron_afwijking.get(bron)).copied().unwrap_or(0.0);
                    odf_retune.insert(key, c - bron);
                }
                None if had_measurement => retune_rejected += 1,
                None => {}
            }
        }
        retune_pipes = odf_retune.len();
        retune_total = load_tasks.len();
        // Unieke FYSIEKE pijpen met release-opname: toetsduur-varianten,
        // tremulantstand en perspectief-lagen van dezelfde pijp tellen als één
        // (base_pipe haalt die bits eraf).
        release_pipes = release_tasks.iter()
            .map(|(key, _, _)| (key.0, crate::audio::base_pipe(key.1)))
            .collect::<std::collections::HashSet<_>>()
            .len();
        info!(
            "Hertemperen: {} van {} pijpen met gemeten toonhoogte ({} onplausibel verworpen)",
            retune_pipes, retune_total, retune_rejected
        );
        if !zwevende_registers.is_empty() {
            info!("Zwevende stemmen houden hun eigen stemming: {}",
                zwevende_registers.iter().cloned().collect::<Vec<_>>().join(", "));
        }
        if hw_origineel_toegepast > 0 || hw_origineel_verworpen > 0 {
            info!(
                "Hauptwerk originele pijptoon toegepast op {} pijpen (vervangen/hergestemde opnamen; {} onplausibel verworpen)",
                hw_origineel_toegepast, hw_origineel_verworpen
            );
        }

        // Fan-out naar per-key buffers (gedeelde Arc). Release-keys (gemarkeerd
        // met RELEASE_PIPE_FLAG) gaan mee in dezelfde preload-map: NoteOff zoekt
        // ze daar op en de background-load/upgrade werkt er ongewijzigd mee
        // (PreloadBuffer.trim_start = segment-start voor release-uitsneden).
        // HarmonicShaping (0.9.41): een pijp met shaping krijgt zijn EIGEN
        // gefilterde kopie (geen gedeelde Arc), want de gefilterde klank wijkt af
        // van de gedeelde opname die andere pijpen zonder shaping gebruiken. De
        // achtergrondlader legt hetzelfde filter op de volledige opname (de
        // buffer draagt `harm_shelf` mee). Release-/trem-sleutels vinden hun
        // shelf door RELEASE_KEY_MASK weg te maskeren.
        let mut harm_geshaped = 0usize;
        let preload_buffers: HashMap<(u32, u32), Arc<PreloadBuffer>> = load_tasks
            .iter()
            .map(|(key, p)| (key, p.clone(), SegKey::Attack))
            .chain(release_tasks.iter().map(|(key, p, seg)| (key, p.clone(), *seg)))
            .filter_map(|(key, p, seg)| path_buffers.get(&(p, seg)).map(|buf| {
                let basis = (key.0, key.1 & !crate::audio::RELEASE_KEY_MASK);
                match harm_shelves.get(&basis) {
                    Some(shelf) => {
                        let mut pb = (**buf).clone();
                        let rechts = pb.attack_right.as_mut().map(|r| r.f32_mut().as_mut_slice());
                        shelf.apply(pb.attack_data.f32_mut(), rechts, pb.sample_rate);
                        pb.harm_shelf = Some(*shelf);
                        harm_geshaped += 1;
                        (*key, Arc::new(pb))
                    }
                    None => (*key, buf.clone()),
                }
            }))
            .collect();
        if harm_geshaped > 0 {
            info!("HarmonicShaping: {} pijp-samples met high-shelf op de boventonen", harm_geshaped);
        }
        let release_count = preload_buffers.keys()
            .filter(|(_, pn)| pn & crate::audio::RELEASE_PIPE_FLAG != 0)
            .count();
        if release_count > 0 {
            info!("Release-samples: {} pijpen met opgenomen kerkakoestiek bij note-off", release_count);
        }

        info!("Registering {} preload buffers for instant playback", preload_buffers.len());
        {
            let player_lock = state.audio_player.read();
            if let Some(ref player) = *player_lock {
                // D1: lege opslag voor het nieuwe orgel hier maken, niet in de audio-callback.
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::VerseOpslag(crate::audio::VerseOpslag::nieuw(preload_buffers.len())));
                crate::orgelbundel::stuur(
                    player, crate::audio::AudioCommand::RegisterPreloadBuffers(Arc::new(preload_buffers)))
                    .map_err(|e| format!("Failed to register preload buffers: {}", e))?;
                // Altijd sturen (ook leeg): vervangt de sets van het vorige orgel.
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterPercussiveStops(percussive_stops));
                if trem_pipe_count > 0 {
                    info!(
                        "Tremulant-samplelaag: {} pijpen in {} registers (echte trem-opnamen)",
                        trem_pipe_count, stops_with_trem.len()
                    );
                }
                // Altijd sturen (ook leeg): vervangt de set van het vorige orgel.
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterTremStops(stops_with_trem.clone()));
                if !release_xfade.is_empty() {
                    info!("ReleaseCrossfadeLength: {} releases met eigen crossfade-duur", release_xfade.len());
                }
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterReleaseCrossfade(Arc::new(release_xfade)));
                if !odf_voicings.is_empty() {
                    info!("ODF-intonatie: {} pijpen met gain/pitch uit de sampleset", odf_voicings.len());
                }
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterOdfVoicings(Arc::new(odf_voicings)));
                // Altijd sturen (ook leeg): vervangt de hertemper-tabel van het
                // vorige orgel (botsende (stop_id, pipe_num)-keys!).
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterOdfRetune(Arc::new(odf_retune)));
                // Set zonder originele orgeltoonhoogte (0.9.23, Hauptwerk
                // EnablePlayingAtOriginalOrganPitch = N): dwing effectief
                // hertemperen af, ook in "Origineel + bijstemmen uit". Zonder dit
                // speelt een geleende opname (Cracow: f-klein leent de e-klein-
                // opname) op de ruwe bestandstoon en klinken e en f identiek.
                *state.geen_originele_toonhoogte.write() = definition.organ.geen_originele_toonhoogte;
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::SetForceTempered(definition.organ.geen_originele_toonhoogte));
                // Ook de ODF-looppunten registreren: de achtergrond-full-sample-
                // load gebruikt dan dezelfde loop als de preload (geen versprong
                // op het upgrademoment bij WAVs zonder/met afwijkende smpl-chunk).
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterOdfLoops(Arc::new(odf_loops.clone())));
                // Toetsduur-releases (altijd sturen, ook leeg — vervangt de map
                // van het vorige orgel): NoteOff kiest hiermee de R0/R1-variant
                // die bij de gespeelde duur hoort (MaxKeyPressTime, 0.7.26).
                if !release_meta.is_empty() {
                    info!("Toetsduur-releases: {} pijpen met meerdere release-varianten", release_meta.len());
                }
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterReleaseMeta(
                    release_meta.iter().cloned().collect()));
                // Laadplan per stop (altijd sturen, ook leeg — vervangt de map
                // van het vorige orgel) + live gains per perspectief-slot.
                let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterRankLayout(Arc::new(rank_layout)));
            }
        }
        for p in persp_plan.iter_mut() {
            p.loaded = alles_laden || p.enabled;
        }
        persp = persp_plan;
        // Perspectieven vast in state zetten, dan de luisterpositie-schuif
        // (0.7.95) toepassen: dat stuurt per slot de equal-power-crossfade +
        // user-trim als één SetPerspectiveGain. Doe dit NA het zetten van
        // `state.perspectives` zodat `luisterpositie_toepassen` de lijst
        // van zojuist ziet.
        *state.perspectives.write() = persp.clone();
        luisterpositie_toepassen(state);
    }

    // GrandOrgue past een tremulant via de WINDCHEST toe; de [Manual]-
    // verwijzing gebruikt hij alleen voor de divisionals. Een ODF die zijn
    // tremulant alléén op de windchest noemt gaf daardoor has_tremulant=false.
    // Neem dus beide bronnen mee.
    let manual_trem_ids = |manual: &vpo_sampler::ManualDef| -> Vec<u32> {
        let mut ids: Vec<u32> = manual.tremulant_ids.clone();
        for sid in &manual.stop_ids {
            if let Some(stop) = definition.stops.iter().find(|s| s.id == *sid) {
                if let Some(wc) = definition.windchests.iter().find(|w| w.number == stop.windchest_group) {
                    for t in &wc.tremulant_ids {
                        if !ids.contains(t) {
                            ids.push(*t);
                        }
                    }
                }
            }
        }
        ids
    };

    // Build organ info for UI
    let mut divisions: Vec<DivisionDto> = Vec::new();
    let mut stop_action_code: u32 = 150; // App action codes; u32 is independent of MIDI message bytes
    let mut skipped_noise = 0usize;
    let mut rank_summary: Vec<RankSummary> = Vec::new();

    // Aantallen koren uit het JM-Rec-manifest naast de orgeldefinitie (0.7.66).
    let manifest_koren = read_jm_rec_manifest(odf_path).map(|m| jm_rec_koren_van(&m)).unwrap_or_default();
    for manual in &definition.manuals {
        let mut stops: Vec<StopDto> = Vec::new();

        // Sommige sets zetten een klaviernummer of een afkorting vóór elke
        // registernaam ("4 Gedekt 8", "CB Clarin 2"). Of dat een aanduiding is
        // zie je pas als je de hele divisie overziet, dus eerst alle namen van
        // dit klavier langs.
        let namen_van_divisie: Vec<&str> = manual
            .stop_ids
            .iter()
            .filter_map(|id| definition.stops.iter().find(|s| s.id == *id))
            .filter(|s| !s.is_noise_or_mechanical())
            .map(|s| s.name.as_str())
            .collect();
        let voorvoegsel = gedeeld_voorvoegsel(&namen_van_divisie);

        for stop_id in &manual.stop_ids {
            if let Some(stop) = definition.stops.iter().find(|s| s.id == *stop_id) {
                // Mechaniek/ruis (klep-/registergeluid, blaasbalg, ambient) is geen
                // speelbaar register — niet als registerknop tonen.
                if stop.is_noise_or_mechanical() {
                    skipped_noise += 1;
                    continue;
                }
                rank_summary.push(rank_summary_of(stop, if is_project { format!("project_{}", stop.id) } else { format!("{}_{}", manual.number, stop.id) }));

                // Naam en de regel eronder. De divisieaanduiding staat al boven
                // de kolom en de voetmaat al onder de knop: allebei niet nog een
                // keer in de naam. Bij een mengwerk komt onder de knop het
                // aantal koren (0.7.66): uit de naam, anders uit het
                // JM-Rec-manifest.
                let zonder_voorvoegsel = match &voorvoegsel {
                    Some(v) => strip_voorvoegsel(&stop.name, v),
                    None => stop.name.clone(),
                };
                let schoon = clean_stop_name(&zonder_voorvoegsel);
                let mengwerk = vpo_audio::familie_van_naam(&schoon, is_reed_stop(&stop.name))
                    == vpo_audio::PijpFamilie::Mixtuur;
                let (name, pitch, koren) = registerweergave(
                    &schoon,
                    mengwerk,
                    stop.sounding_harmonic,
                    eerste_pijppad(stop).and_then(|p| manifest_koren_voor_pad(&p, &manifest_koren)),
                );

                // MIDI range. Hauptwerk sets the stop's own first note directly.
                // For GrandOrgue, a stop can start partway up the keyboard (bass/
                // discant-split stops): its first pipe sounds at the manual's first
                // key + (FirstAccessiblePipeLogicalKeyNumber - 1). Honoring that puts
                // a discant half at e.g. MIDI 60 instead of wrongly at the manual's 36.
                let first_midi = stop_first_midi(&definition, stop) as u8;
                let last_midi = first_midi.saturating_add(stop.number_of_pipes.saturating_sub(1) as u8);

                let wind_voet = if stop.sounding_harmonic > 0 { 64.0 / stop.sounding_harmonic as f32 } else { 8.0 };
                let (groep, familie) = groep_en_familie(&name, &pitch, wind_voet, mengwerk, koren.as_ref(),
                    is_reed_stop(&stop.name), stop.percussive, manual.number == 0);
                stops.push(StopDto {
                    // Moving a project register to another manual must keep
                    // its console, preset and MIDI identity intact.
                    id: if is_project { format!("project_{}", stop.id) } else { format!("{}_{}", manual.number, stop.id) },
                    name,
                    pitch,
                    koren,
                    mengwerk,
                    wind_voet,
                    percussief: stop.percussive,
                    drawn: false,
                    groep,
                    familie,
                    // Echte tremulant-opnamen van dit register (gevuld in het
                    // laadblok). Stond hier hard op false — daardoor stuurde
                    // set_tremulant nooit een SetTremulant en was ook het
                    // Hauptwerk-"tremmed"-pad in de praktijk dood.
                    has_tremulant: stops_with_trem.contains(&stop.id),
                    midi_action_code: if is_project { project_stop_action(stop.id) } else { stop_action_code },
                    internal_stop_id: stop.id,
                    first_midi_note: first_midi,
                    last_midi_note: last_midi,
                    is_reed: is_reed_stop(&stop.name),
                    doorloop_onder: 0,
                    doorloop_boven: 127,
                });
                stop_action_code = stop_action_code.saturating_add(1);
            }
        }

        let display_name = if manual.number == 0 {
            pedaal_schermnaam(&manual.name)
        } else {
            format!("{} ({})", manual.name, roman_numeral(manual.number as usize))
        };

        // Bas-/discanthelften: niet doortrekken over het deelpunt (0.9.12).
        crate::state::markeer_registerhelften(&mut stops, manual.number == 0);

        // Tremulant van deze divisie: een ODF-verwijzing (manual óf windchest)
        // en/of registers met echte trem-opnamen.
        let trem_ids = manual_trem_ids(manual);
        let stops_have_trem = stops.iter().any(|s| s.has_tremulant);
        let trem_wave = trem_ids.iter().any(|tid| {
            definition.tremulants.iter().any(|t| t.number == *tid && t.wave)
        });
        let tremulant_kind = tremulant_kind_voor_divisie(stops_have_trem, trem_wave, !trem_ids.is_empty());
        if trem_wave && !stops_have_trem {
            warn!(
                "Manuaal '{}': TremulantType=Wave maar geen enkele trem-opname geladen → synthetische tremulant",
                manual.name
            );
        }
        // Een divisie zonder één speelbaar register en zonder koppel van of
        // naar haar is geen klavier om te tonen: bv. een apart "NOISES"-
        // klavier waarop alleen het motorgeluid hangt (dat krijgt de
        // motorknop). Een koppelklavier zonder eigen registers blijft staan.
        if stops.is_empty() && !definition.couplers.iter().any(|c|
            c.source_manual == manual.number || c.destination_manual == manual.number)
        {
            info!("Divisie '{}' overgeslagen: geen speelbare registers en geen koppels", manual.name);
            continue;
        }
        divisions.push(DivisionDto {
            name: manual.name.clone(),
            display_name,
            stops,
            // ODF defines a tremulant for this manual (or its windchest), or the
            // sample set has real tremulant recordings for one of its stops.
            has_tremulant: !trem_ids.is_empty() || stops_have_trem,
            tremulant_kind: tremulant_kind.map(str::to_string),
            // Division sits in a swell box (its windchest references an Enclosure).
            has_swell: enclosed_divs.contains(&manual.name),
            is_pedal: manual.number == 0,
        });
    }

    let stop_count: usize = divisions.iter().map(|d| d.stops.len()).sum();
    if skipped_noise > 0 {
        info!("Skipped {} mechaniek/ruis-'stops' (klep/register/blaasbalg/ambient) — {} echte registers", skipped_noise, stop_count);
    }
    // Prefer the organ's real couplers (from the ODF/Hauptwerk file); only fall
    // back to generic ones when the source defines none.
    let mut real_couplers = build_couplers_from_definition(&definition);
    if is_project { assign_project_coupler_actions(&mut real_couplers); }
    let couplers = if real_couplers.is_empty() && !is_project {
        generate_couplers(&divisions)
    } else {
        info!("Using {} real couplers from the organ definition", real_couplers.len());
        real_couplers
    };

    // Naam/bouwer/plaats: JM-Rec-sets krijgen "Kerknaam - Orgelbouwer - Plaats",
    // en `location` is voortaan de PLAATS (ChurchAddress) i.p.v. RecordingDetails.
    let (display_name, display_builder, display_location) =
        display_identity(odf_path, &definition.organ);
    // Akoestische configuratie (0.8.92): optioneel JM-ACOUSTICS.json naast de
    // definitie; gevalideerd tegen de geladen stops/pijpen.
    let odf_stop_lagen: std::collections::HashMap<u32, Vec<usize>> = definition.stops.iter()
        .map(|s| (s.id, s.all_layers().map(|(_, _, p)| p.len()).collect()))
        .collect();
    let (acoustics_cfg, acoustics_dto) = if is_project {
        let summary = project_acoustics.as_ref().map(|config| crate::acoustics::samenvatting(config, &odf_stop_lagen));
        (project_acoustics, summary)
    } else {
        crate::acoustics::laad_voor_odf(std::path::Path::new(path), &odf_stop_lagen)
    };
    let schakelaars = schakelaars_dto(&definition, &divisions, &couplers);
    let mut bijgeluiden = definition.verzamel_bijgeluiden();
    let mut schakelklikken = definition.stop_action_clicks.clone();
    if let Some(c) = acoustics_cfg.as_ref().filter(|_| !is_project && state.orgel_vlaggen.read().schakelgeluiden_van_set) {
        let koppels: Vec<&str> = couplers.iter().map(|c| c.id.as_str()).collect();
        let klavieren = definition.manuals.iter()
            .filter_map(|m| divisions.iter().position(|d| d.name == m.name).map(|i| (m.number, (i, m.name.clone())))).collect();
        crate::ruimte::schakelgeluiden(c, &koppels, &klavieren, &mut schakelklikken, &mut bijgeluiden);
    }
    let mut organ_info = OrganInfoDto {
        id: path.to_string(),
        name: display_name,
        acoustics: acoustics_dto,
        schakelaars,
        builder: display_builder,
        location: display_location,
        year: if definition.organ.organ_build_date.is_empty() {
            None
        } else {
            Some(definition.organ.organ_build_date.clone())
        },
        stop_count,
        divisions,
        couplers: Some(couplers),
        retune_pipes,
        retune_total,
        perspectives: perspective_dtos(&persp),
        layered_stops: rank_summary.iter().filter(|r| r.is_stacked()).count(),
        release_pipes,
        // Bijgeluiden (0.7.96): inventarisatie uit de GrandOrgue-definitie.
        // Alleen de kind + naam gaan naar de UI; het pad hoort niet thuis in
        // een DTO (sampleset-interne info). Hauptwerk-sets geven nu een
        // lege lijst — HW's blower/ambient zit op switches, niet in stops.
        background_sounds: {
            let bg = bijgeluiden;
            if !bg.is_empty() {
                info!("Bijgeluiden gevonden: {}", bg.iter()
                    .map(|b| format!("{:?} '{}'", b.kind, b.name)).collect::<Vec<_>>().join(", "));
            }
            // Laad de WAV's en stuur ze naar de audio-engine (0.7.97). Lege
            // Vec wist eerdere bijgeluiden uit (bij orgelwissel), dus altijd
            // sturen, ook wanneer er niets gevonden is.
            laad_en_stuur_bijgeluiden(state, &bg, path);
            // Registermechaniek (0.7.99): klik-WAV's per stop vooruit laden
            // in de audio-engine. Altijd sturen (ook leeg), zodat de klikken
            // van een vorig orgel niet blijven liggen.
            laad_en_stuur_register_mechaniek(state, &schakelklikken);
            // Toetsmechaniek (0.7.102): aanslag-klikken per klavier. Alleen
            // laden wanneer de voorkeur aan staat.
            laad_en_stuur_toetsmechaniek(state, &definition, path);
            bg.into_iter().map(|b| BackgroundSoundDto {
                kind: match b.kind {
                    vpo_sampler::grandorgue::BackgroundSoundKind::Blower => "blower".into(),
                    vpo_sampler::grandorgue::BackgroundSoundKind::Ambient => "ambient".into(),
                    vpo_sampler::grandorgue::BackgroundSoundKind::Toy => "toy".into(),
                    vpo_sampler::grandorgue::BackgroundSoundKind::TremulantNoise => "tremulant_noise".into(),
                },
                name: b.name,
                division: b.division,
            }).collect()
        },
        key_click_count: definition.keyboard_clicks.len(),
        stop_click_count: schakelklikken.len(),
    };

    // Koppels zoals de sampleset ze levert onthouden: vertrekpunt voor het
    // bij- en afschakelen van extra koppels (0.7.47).
    *state.base_couplers.write() = organ_info.couplers.clone().unwrap_or_default();
    state.extra_coupler_ids.write().clear();
    state.eigen_koppels.write().clear();

    // Reset bij orgelwissel: stop alle klinkende noten en wis de getrokken registratie +
    // crescendo-stops + koppels, zodat geen geluid of registratie van het vórige orgel
    // achterblijft (anders het symptoom "geluid is actief maar de knop niet"). De
    // "laatste stand" van dít orgel wordt hierna via restore_organ_settings hersteld.
    // Eerst de overloopbuffer legen (0.7.74): anders zendt de MIDI-lus
    // tussen het AllNotesOff en het legen nog oude NoteOns na die tegen de
    // preload-map van het nieuwe orgel pijpen starten zonder NoteOff.
    //
    // Veilig annuleerpunt 2: dit is het laatste moment waarop we zonder schade
    // kunnen terugkeren — hierna wordt de audio-engine omgezet (AllNotesOff,
    // drawn_stops gewist, nieuwe orgel-ID in state.current_organ_id) en kan het
    // oude orgel niet meer goed teruggezet worden.
    if state.load_annulering.load(std::sync::atomic::Ordering::Relaxed) {
        info!("Orgelload geannuleerd vóór audio-wissel (parse was klaar)");
        return Err(melding_geannuleerd());
    }
    crate::state::rt_overloop_leeg();
    state.send_audio_command(AudioCommand::AllNotesOff);
    state.drawn_stops.write().clear();
    // Spooktoetsen van het vorige orgel wissen: die zouden anders bij elke
    // registerwissel/crescendotrap van het nieuwe orgel stemmen starten die
    // nooit meer een NoteOff krijgen (hangers).
    state.held_notes.write().clear();
    *state.crescendo_active_stops.write() = Vec::new();
    *state.crescendo_stage.write() = 0;
    *state.setzer_mirror.write() = Default::default();
    crate::state::CRESCENDO_HERSTART_VANAF_NUL.store(false, std::sync::atomic::Ordering::Relaxed);
    crate::state::zwel_nazending_leeg();
    crate::state::trede_filter_leeg();
    state.set_active_couplers(Vec::new());
    reset_organ_scoped_state(state);
    state.send_audio_command(AudioCommand::RegisterProjectTuning(std::sync::Arc::new(project_tuning)));
    *state.project_galm.write() = project_galm;
    *state.project_galm_toegepast.write() = instellingen_uit_bibliotheek(state, path).and_then(|s| s.project_galm);
    // Perspectieven + lagen-samenvatting van dít orgel (altijd zetten, ook
    // leeg — vervangt die van het vorige orgel).
    *state.perspectives.write() = persp;
    *state.rank_summary.write() = rank_summary;
    // Luisterpositie (0.7.95) toepassen: equal-power crossfade + user-trim
    // over de actieve posities. Zie `luisterpositie_toepassen`.
    luisterpositie_toepassen(state);

    // Build stop→division map and register with audio thread
    let stop_div_map = build_stop_division_map(&organ_info.divisions);
    // Zwelkasten per rank (0.8.92): ná de divisiekaart (die reset de kasten).
    let kast_kaart = acoustics_cfg.as_ref().map(|c| crate::acoustics::bouw_engine_kaart(c, &stop_div_map));
    // Ruimtelijke galm van de set: hier opbouwen, zodat de audiothread alleen het kant-en-klare geheel overneemt.
    let ruimte = match (&acoustics_cfg, &kast_kaart) {
        (Some(c), Some(k)) if !is_project && state.orgel_vlaggen.read().ruimte_van_set && crate::ruimte::beschikbaar(c) => {
            let sr = state.audio_player.read().as_ref().map(|p| *p.sample_rate.read()).filter(|&r| r > 0).unwrap_or(48_000);
            Some(crate::ruimte::Ruimte::maak(c, &stop_div_map, k, sr))
        }
        _ => None,
    };
    state.send_audio_command(AudioCommand::RegisterStopDivisionMap(stop_div_map));
    *state.acoustics.write() = acoustics_cfg.map(std::sync::Arc::new);
    if let Some(k) = kast_kaart {
        if !k.names.is_empty() {
            info!("Zwelkasten uit de akoestische configuratie: {}", k.names.join(", "));
        }
        state.send_audio_command(AudioCommand::RegisterPipeEnclosures { kaart: std::sync::Arc::new(k.pipe_slots), ouder: k.parent_division });
    }
    if let (Some(uitkomst), Some(dto)) = (ruimte, organ_info.acoustics.as_mut()) {
        match uitkomst {
            Ok(r) => { dto.spatial_active = true; state.send_audio_command(AudioCommand::LaadRuimte(r)); }
            Err(e) => { warn!("Ruimtelijke galm van de set niet actief: {}", e); dto.spatial_error = Some(e); }
        }
    }
    let (wind_profielen, wind_pleno) = build_stop_wind_profiles(&organ_info.divisions);
    // Windwerk van de set (D4, fase 1): alleen met de vlag aan en een bruikbaar windwerk; anders niets.
    let windwerk_afleiding = if !is_project && state.orgel_vlaggen.read().windwerk_van_set {
        let w = state.laatste_importverslag.read().as_ref().and_then(|v| v.windwerk.clone());
        w.and_then(|w| crate::windwerk_set::afleiden(&definition, &organ_info.divisions, &wind_profielen, &w))
    } else {
        None
    };
    state.send_audio_command(AudioCommand::RegisterStopWindProfiles(std::sync::Arc::new(wind_profielen), wind_pleno));
    state.reset_division_gains(organ_info.divisions.len());
    state.reset_division_settings(organ_info.divisions.len());
    if let Some(a) = &windwerk_afleiding {
        let namen: Vec<String> = organ_info.divisions.iter().map(|d| d.name.clone()).collect();
        crate::windwerk_set::toepassen(state, a, &namen);
    }
    // Tremulant-golfvorm van de set (C5, stap 2): alleen met de vlag aan en een bruikbare golfvorm; anders niets.
    if state.orgel_vlaggen.read().tremulant_golf_van_set {
        let golfvormen = state.laatste_importverslag.read().as_ref().map(|v| v.tremulant_golfvormen.clone()).unwrap_or_default();
        if let Some(set) = crate::tremulant_golf_set::afleiden(
            &definition, &organ_info.divisions, &golfvormen, &vpo_sampler::tremulant_golf::lees_golftabel,
        ) {
            crate::tremulant_golf_set::toepassen(state, set);
        }
    }
    *state.zwelkast_voorstel.write() = zwelkast_voorstel;

    // ODF-tremulantparameters als default voor de per-divisie LFO: rate uit
    // Period (ms), diepte uit AmpModDepth (%). Eventueel per orgel opgeslagen
    // gebruikersinstellingen overschrijven dit daarna via de normale restore.
    for manual in &definition.manuals {
        // Index in de getoonde divisielijst (lege divisies vallen daar weg).
        let Some(div_idx) = organ_info.divisions.iter().position(|d| d.name == manual.name) else { continue };
        if let Some(tid) = manual_trem_ids(manual).first() {
            if let Some(trem) = definition.tremulants.iter().find(|t| t.number == *tid) {
                if trem.wave {
                    // TremulantType=Wave: de set heeft echte tremulant-opnamen;
                    // GrandOrgue leest Period/AmpModDepth dan niet en er hoort
                    // geen synth-LFO overheen.
                    info!("ODF-tremulant '{}': golfvorm (echte opnamen) — geen synth-LFO", manual.name);
                } else if trem.period > 1.0 {
                    let rate = (1000.0 / trem.period).clamp(0.5, 12.0);
                    let amp_depth = if trem.amp_mod_depth > 0.0 {
                        trem.amp_mod_depth.clamp(1.0, 50.0)
                    } else {
                        10.0
                    };
                    info!("ODF-tremulant '{}': {:.1} Hz, amp-diepte {:.0}%", manual.name, rate, amp_depth);
                    state.send_audio_command(AudioCommand::SetTremulantLFO {
                        division_index: div_idx as u8,
                        active: false,
                        rate,
                        amp_depth,
                        pitch_depth: 15.0,
                    });
                }
            }
        }
    }

    // Source graphs are already prepared outside the callback. Register after
    // profiles and division resets, which intentionally clear previous graphs.
    let source_wind_on = state.orgel_vlaggen.read().windwerk_van_set;
    state.send_audio_command(AudioCommand::RegisterProjectWind(if source_wind_on { project_wind_runtime } else { None }));
    *state.project_wind_plan.write() = project_wind_plan;

    // F3: het nieuwe orgel in één keer naar de engine (preloads, kaarten, resets en de standaardwaarden hierboven).
    if let Some(bundel) = orgel_bundel.sluit() {
        state.send_audio_command(bundel);
    }

    // current_organ_id EERST zetten, dan pas de DTO publiceren: de 300ms-poll
    // van de frontend kan het nieuwe orgel anders zien terwijl get_organ_settings
    // nog de OUDE id leest — en dan instellingen van het vorige orgel toepassen
    // (auditbevinding 41).
    {
        let mut id = state.current_organ_id.write();
        *id = Some(path.to_string());
    }
    {
        let mut current = state.loaded_organ_info.write();
        *current = Some(organ_info.clone());
    }

    {
        let mut def = state.organ_definition.write();
        *def = Some(definition);
    }

    {
        // We houden geen volledig in-RAM LoadedOrgan meer aan (samples streamen nu
        // via preload-buffers + achtergrond-load). Wis een eventueel eerder geladen
        // orgel zodat zijn samples vrijkomen.
        let mut loaded = state.loaded_organ.write();
        *loaded = None;
    }

    info!("Organ loaded: {} stops in {} divisions", stop_count, organ_info.divisions.len());

    // Add to library if not already present
    add_or_refresh_library_entry(state, &organ_info, path, "organ_file");

    // current_organ_id is al vóór de DTO-publicatie gezet (auditbevinding 41).
    restore_organ_settings(state, path);
    if is_project {
        apply_project_midi_mappings(state, path, &project_divisions);
        // Het projectbestand is de bron voor de eigen koppels, ook zonder opgeslagen instellingen
        // (een project dat net is verhuisd of op een andere computer wordt geopend).
        if !project_eigen_koppels.is_empty() {
            info!("{} eigen koppels uit het project", project_eigen_koppels.len());
            *state.eigen_koppels.write() = project_eigen_koppels;
            koppellijst_herbouwen(state);
        }
    }
    // Nieuw orgel (nog geen opgeslagen stand) met "standaard aan"-schakelaars uit
    // de definitie: die zetten we aan. Een eerder gebruikte stand wint altijd.
    if saved_settings_for(state, path).is_none() {
        pas_standaard_aan_toe(state, &organ_info);
    }
    apply_pending_registration(state, &organ_info);
    restore_project_wind_controls(state, path);
    // Zwelstand terugzetten (RegisterStopDivisionMap zette de audio op open).
    apply_swell_positions(state);

    migraties_in_afwachting().lock().remove(&library::pad_sleutel(path));
    Ok(fill_live_registration_flags(state, organ_info))
}

/// Schakelaargedrag van een definitie vertalen naar DTO-id's. `None` als de
/// definitie niets bijzonders bepaalt (zodat gewone orgels ongewijzigd blijven).
fn schakelaars_dto(definition: &OrganDefinition, divisions: &[DivisionDto], couplers: &[CouplerDto]) -> Option<SchakelaarsDto> {
    use vpo_sampler::PistonDoel;
    let r = &definition.schakelaars;
    if r.stops_buiten_combinatie.is_empty() && r.koppels_buiten_combinatie.is_empty()
        && r.stops_standaard_aan.is_empty() && r.koppels_standaard_aan.is_empty() && r.pistons.is_empty() {
        return None;
    }
    let stop_id = |code: u32| divisions.iter().flat_map(|d| d.stops.iter())
        .find(|s| s.internal_stop_id == code).map(|s| s.id.clone());
    let koppel_id = |n: u32| {
        let id = format!("real_coupler_{n}");
        couplers.iter().any(|c| c.id == id).then_some(id)
    };
    Some(SchakelaarsDto {
        stops_buiten_combinatie: r.stops_buiten_combinatie.iter().filter_map(|c| stop_id(*c)).collect(),
        koppels_buiten_combinatie: r.koppels_buiten_combinatie.iter().filter_map(|n| koppel_id(*n)).collect(),
        stops_standaard_aan: r.stops_standaard_aan.iter().filter_map(|c| stop_id(*c)).collect(),
        koppels_standaard_aan: r.koppels_standaard_aan.iter().filter_map(|n| koppel_id(*n)).collect(),
        pistons: {
            // Codes starten net ná de hoogste register-code zodat de ranges
            // (koppels 100..149, registers 150+, pistons daarna) niet botsen.
            let mut code: u32 = divisions.iter()
                .flat_map(|d| d.stops.iter())
                .map(|s| s.midi_action_code)
                .chain(couplers.iter().map(|c| c.midi_action_code))
                .max().unwrap_or(199)
                .saturating_add(1)
                .max(200);
            // Leave the extended coupler namespace room for later extra
            // couplers. Small legacy organs keep their original piston IDs.
            if code >= EXTENDED_COUPLER_ACTION_BASE { code = code.max(1_048_576); }
            r.pistons.iter().enumerate().filter_map(|(index, p)| {
                let (doel, doel_id) = match p.doel {
                    PistonDoel::Stop(c) => ("stop", stop_id(c)?),
                    PistonDoel::Koppel(n) => ("koppel", koppel_id(n)?),
                    PistonDoel::Tremulant(n) => ("tremulant", n.to_string()),
                };
                let eigen_code = if code >= 200 { let c = code; code = code.saturating_add(1); c } else { 0 };
                Some(PistonDto { index, naam: p.naam.clone(), label: p.label.clone(), doel: doel.into(), doel_id, vasthouden: p.vasthouden, midi_action_code: eigen_code })
            }).collect()
        },
    })
}

/// "Standaard aan" volgens de definitie (DefaultToEngaged) toepassen op een
/// zojuist geladen, nog ongebruikt orgel.
fn pas_standaard_aan_toe(state: &AppState, organ_info: &OrganInfoDto) {
    let Some(s) = &organ_info.schakelaars else { return };
    if !s.stops_standaard_aan.is_empty() {
        if let Err(e) = set_drawn_stops_inner(state, s.stops_standaard_aan.clone()) {
            warn!("Standaard aan: registers zetten mislukt: {}", e);
        }
    }
    if !s.koppels_standaard_aan.is_empty() {
        if let Err(e) = set_active_couplers_inner(state, s.koppels_standaard_aan.clone()) {
            warn!("Standaard aan: koppels zetten mislukt: {}", e);
        }
    }
    info!("Standaard aan toegepast: {} registers, {} koppels", s.stops_standaard_aan.len(), s.koppels_standaard_aan.len());
}

/// Pistons die op dit moment door een vasthoud-piston zijn aangezet (zodat het
/// loslaten alleen uitzet wat de piston zelf aanzette).
static PISTONS_VAST_AAN: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

/// Bedien een shortcutpiston. Omschakelen: een druk (`ingedrukt`) schakelt het
/// doel om, loslaten doet niets. Vasthouden: indrukken zet het doel aan (als het
/// uit stond), loslaten zet het weer uit. Geeft de nieuwe stand van het doel.
pub fn piston_druk_inner(state: &AppState, index: usize, ingedrukt: bool) -> Result<bool, String> {
    let piston = state.loaded_organ_info.read().as_ref()
        .and_then(|o| o.schakelaars.as_ref())
        .and_then(|s| s.pistons.get(index).cloned())
        .ok_or_else(|| format!("Onbekende piston: {}", index))?;
    let huidig = || -> Result<bool, String> {
        let org = state.loaded_organ_info.read();
        let o = org.as_ref().ok_or("Geen orgel geladen")?;
        match piston.doel.as_str() {
            "stop" => o.divisions.iter().flat_map(|d| d.stops.iter()).find(|s| s.id == piston.doel_id)
                .map(|s| s.drawn).ok_or_else(|| format!("Register niet gevonden: {}", piston.doel_id)),
            "koppel" => o.couplers.as_ref().and_then(|l| l.iter().find(|c| c.id == piston.doel_id))
                .map(|c| c.active).ok_or_else(|| format!("Koppel niet gevonden: {}", piston.doel_id)),
            _ => Err("Pistons voor een tremulant worden niet bediend".into()),
        }
    };
    let schakel = |nu: bool| -> Result<bool, String> {
        match piston.doel.as_str() {
            "stop" => { let _ = nu; toggle_stop_inner(state, &piston.doel_id, false) }
            _ => toggle_coupler_inner(state, &piston.doel_id),
        }
    };
    let aan = huidig()?;
    if !piston.vasthouden {
        return if ingedrukt { schakel(aan) } else { Ok(aan) };
    }
    let mut vast = PISTONS_VAST_AAN.lock().map_err(|_| "piston-staat vergiftigd".to_string())?;
    if ingedrukt {
        if !aan {
            let nieuw = schakel(aan)?;
            vast.push(index);
            return Ok(nieuw);
        }
        Ok(aan)
    } else if let Some(pos) = vast.iter().position(|i| *i == index) {
        vast.remove(pos);
        if aan { schakel(aan) } else { Ok(aan) }
    } else {
        Ok(aan)
    }
}

/// Wat een MIDI-actiecode (100 en hoger) bedient: een register, koppel of piston van het geladen orgel. Dezelfde regel
/// als `midiActionTargets` in de interface: een code die bij twee onderdelen hoort, bedient niets.
fn midi_actie_doel(o: &OrganInfoDto, code: u32) -> Option<(&'static str, String, usize)> {
    if code < 100 {
        return None;
    }
    let mut doelen = o.divisions.iter().flat_map(|d| &d.stops).filter(|s| s.midi_action_code == code).map(|s| ("stop", s.id.clone(), 0))
        .chain(o.couplers.iter().flatten().filter(|c| c.midi_action_code == code).map(|c| ("koppel", c.id.clone(), 0)))
        .chain(o.schakelaars.iter().flat_map(|s| &s.pistons).filter(|p| p.midi_action_code == code).map(|p| ("piston", String::new(), p.index)));
    let doel = doelen.next()?;
    doelen.next().is_none().then_some(doel)
}

/// Een MIDI-actie die binnenkomt terwijl de setzerbalk niet zichtbaar is. Registers, koppels en pistons worden
/// uitgevoerd, net als door de balk; andere acties (presets, SET, tremulanten) vervallen.
pub fn midi_actie_zonder_setzer(state: &AppState, code: u32) -> Result<(), String> {
    let doel = state.loaded_organ_info.read().as_ref().and_then(|o| midi_actie_doel(o, code));
    match doel {
        Some(("stop", id, _)) => toggle_stop_inner(state, &id, true).map(|_| ()),
        Some(("koppel", id, _)) => toggle_coupler_inner(state, &id).map(|_| ()),
        Some((_, _, index)) => piston_druk_inner(state, index, true).map(|_| ()),
        None => {
            info!("MIDI-actie {} vervalt: hoort bij de setzerbalk en die is niet zichtbaar", code);
            Ok(())
        }
    }
}

#[tauri::command]
pub fn piston_druk(state: State<AppState>, index: usize, ingedrukt: bool) -> Result<bool, String> {
    piston_druk_inner(&state, index, ingedrukt)
}

/// Vul de drawn/active-vlaggen van een zojuist gebouwde OrganInfoDto vanuit de
/// backend-state. De DTO wordt gebouwd vóórdat restore_organ_settings en
/// apply_pending_registration draaien; zonder deze sync geeft de load-command
/// een "alles uit"-beeld terug terwijl de registratie wél hersteld is. De
/// organInfo-poll in de frontend dedupliceert op JSON-inhoud en corrigeerde dit
/// niet wanneer de herstelde stand gelijk is aan die van vóór de audio-wissel.
fn fill_live_registration_flags(state: &AppState, mut organ_info: OrganInfoDto) -> OrganInfoDto {
    {
        let drawn = state.drawn_stops.read();
        for div in organ_info.divisions.iter_mut() {
            for s in div.stops.iter_mut() {
                s.drawn = drawn.contains(&s.id);
            }
        }
    }
    // restore_organ_settings kan de koppellijst al hebben uitgebreid met de
    // bewaarde extra koppels (koppellijst_herbouwen); die lijst wint. Anders
    // schreef deze functie de vooraf gebouwde lijst terug en waren de extra
    // koppels na elke start weg, terwijl ze in de keuzelijst "aan" stonden.
    if let Some(huidig) = state.loaded_organ_info.read().as_ref().and_then(|o| o.couplers.clone()) {
        organ_info.couplers = Some(huidig);
    }
    let active = state.get_active_couplers();
    if let Some(ref mut couplers) = organ_info.couplers {
        for c in couplers.iter_mut() {
            c.active = active.contains(&c.id);
        }
    }
    // Ook de bewaarde DTO bijwerken zodat directe lezers (test-API /organ)
    // dezelfde vlaggen zien; get_organ_info vult ze sowieso per aanroep.
    {
        let mut current = state.loaded_organ_info.write();
        *current = Some(organ_info.clone());
    }
    organ_info
}

/// Pas na een BACKEND-geïnitieerde herlaad (noodherstel of de uitgestelde
/// ASIO-wissel, main.rs) de per-orgel DSP toe op de verse audio-thread. De
/// frontend doet dit normaal bij een load, maar merkt deze herlaad niet op —
/// de organ-poll dedupliceert op JSON en de DTO is identiek. Zonder dit bleef
/// de nieuwe audio-thread op alle defaults staan (auditbevinding 18).
pub fn apply_dsp_after_backend_reload(state: &AppState) {
    let n = apply_saved_output_channels_inner(state);
    eq_uitgang_toepassen(state);
    if let Some(db) = *state.master_volume_db.read() {
        state.send_audio_command(AudioCommand::SetMasterGain(db));
    }
    if let Some(t) = state.temperament_settings.read().clone() {
        if let Some(cents) = t.custom_cents {
            state.send_audio_command(AudioCommand::SetTemperament {
                note_offsets: cents, fine_tune: t.fine_tune_cents,
                // Bestand van vóór het retune-veld = Origineel (geen klankverandering).
                retune: t.retune.unwrap_or(false),
            });
        }
    }
    // Sinds 0.8.82-0.8.86 toegevoegde engine-standen: een nieuwe audio-
    // thread start op zijn defaults, dus de state-spiegel moet opnieuw mee
    // (anders is na een apparaatwissel de motor weer "aan", de routing weer
    // front en het bijstemmen weer de engine-default).
    state.send_audio_command(AudioCommand::SetBlowerActive(*state.blower_active.read()));
    for (i, ch) in state.background_channels.read().iter().enumerate() {
        state.send_audio_command(AudioCommand::SetBackgroundChannels { kind: i as u8, channels: ch.clone() });
    }
    state.send_audio_command(AudioCommand::SetPitchOffsetCents(*state.pitch_offset_cents.read()));
    state.send_audio_command(AudioCommand::SetAutoRetune(*state.auto_retune.read()));
    state.send_audio_command(AudioCommand::SetForceTempered(*state.geen_originele_toonhoogte.read()));
    if let Some(r) = state.reverb_settings.read().clone() {
        state.send_audio_command(AudioCommand::SetAlgorithmicReverb {
            preset: None, rt60: r.rt60, pre_delay_ms: r.pre_delay_ms,
            damping: r.damping, room_size: r.room_size, mix: r.mix,
        });
        let algorithmic = r.reverb_type != "convolution";
        if !algorithmic {
            if let Some(ref irp) = r.ir_path {
                // Een IR die met de set wordt meegeleverd, staat op elke computer op een ander
                // absoluut pad; daarom wordt een RELATIEF ir_path opgelost t.o.v. de setmap
                // (organ_settings_dir). Een absoluut pad (zelf gekozen IR) blijft ongemoeid.
                let rel = std::path::PathBuf::from(irp);
                let path = if rel.is_absolute() {
                    rel
                } else {
                    state.loaded_organ_info.read().as_ref()
                        .and_then(|o| organ_settings_dir(&o.id))
                        .map(|dir| dir.join(irp))
                        .unwrap_or(rel)
                };
                if path.exists() {
                    let target_rate = state.audio_player.read().as_ref()
                        .map(|p| *p.sample_rate.read()).filter(|&x| x > 0).unwrap_or(44100);
                    let stereo = state.orgel_vlaggen.read().galm_stereo;
                    match vpo_audio::ConvolutionReverb::galm_uit_wav(&path, vpo_audio::ConvolutionReverb::aanbevolen_partitie(), target_rate, stereo) {
                        Ok(rev) => {
                            state.send_audio_command(AudioCommand::LoadImpulseResponse(Box::new(rev)));
                            info!("Set-galm: impulsrespons geladen van {:?} ({} Hz)", path, target_rate);
                        }
                        Err(e) => warn!("Set-galm: impulsrespons {:?} niet te laden: {}", path, e),
                    }
                } else {
                    warn!("Set-galm: impulsrespons niet gevonden op {:?} (ir_path={:?})", path, irp);
                }
            }
        }
        state.send_audio_command(AudioCommand::SetReverbType { algorithmic });
    }
    // Per-divisie pan + zwel-config uit de mirrors (op divisienaam).
    let organ = state.loaded_organ_info.read();
    if let Some(ref o) = *organ {
        for (name, pan) in state.division_pans.read().iter() {
            if let Some(idx) = o.divisions.iter().position(|d| &d.name == name) {
                state.send_audio_command(AudioCommand::SetDivisionPan {
                    division_index: idx as u8, pan: *pan,
                });
            }
        }
        for (name, (min_db, cutoff)) in state.division_swell_configs.read().iter() {
            if let Some(idx) = o.divisions.iter().position(|d| &d.name == name) {
                state.send_audio_command(AudioCommand::SetSwellConfig {
                    division_index: idx as u8, min_db: *min_db, filter_cutoff_closed: *cutoff,
                });
            }
        }
    }
    drop(organ);
    // Laatst bekende zwelstand per divisie (de verse audio-thread staat op open).
    apply_swell_positions(state);
    info!("DSP hersteld na backend-herlaad ({} kanaal-routes)", n);
}

/// Wis bij een orgelwissel álle orgel-gebonden koppelingen en DSP-spiegels,
/// vóórdat restore_organ_settings de opgeslagen waarden van het NIEUWE orgel
/// terugzet. Zonder deze reset erfde (en persisteerde via de autosave!) een
/// orgel zonder eigen instellingen de MIDI-klavier-mappings, zwel-/preset-/
/// crescendo-koppelingen, het mastervolume en de galm van het vórige orgel —
/// de zwelpedaal stuurde dan bv. via een geërfde division_index het verkeerde
/// klavier aan (audit 2026-07-18, bevindingen 1, 2 en 23).
fn reset_organ_scoped_state(state: &AppState) {
    *state.project_wind_plan.write() = None;
    state.project_wind_controls.write().clear();
    state.send_audio_command(AudioCommand::RegisterProjectWind(None));
    // A subsequent ordinary organ/sample-folder must never inherit a project's
    // source pitch policy. The project loader replaces this in the same bundle.
    state.send_audio_command(AudioCommand::RegisterProjectTuning(std::sync::Arc::new(std::collections::HashMap::new())));
    state.set_midi_mappings(Vec::new());
    *state.project_midi_divisions.write() = None;
    state.set_preset_bindings_replace(Vec::new());
    // Laatste zwelstanden van het VORIGE orgel (loaded_organ_info is hier nog
    // het oude) bewaren voor een herlaad/wissel van hetzelfde orgel.
    {
        let prev_id = state.loaded_organ_info.read().as_ref().map(|o| o.id.clone());
        let stash: Vec<(String, u8)> = state.get_swell_bindings().iter()
            .filter_map(|b| b.last_value.map(|v| (b.division_name.clone(), v)))
            .collect();
        *state.swell_last_stash.write() = prev_id.filter(|_| !stash.is_empty()).map(|id| (id, stash));
    }
    state.set_swell_bindings_replace(Vec::new());
    *state.acoustics.write() = None;
    *state.crescendo_binding.write() = None;
    // Crescendo-matrix + aan/uit zijn per orgel (stop-IDs verschillen); zonder
    // deze reset duwde een pedaalbeweging in het venster tussen wissel en
    // restore stop-IDs van het vórige orgel in drawn_stops.
    state.crescendo_stages.write().clear();
    *state.crescendo_enabled.write() = false;
    *state.crescendo_num_stages.write() = 15;
    // DSP-spiegels: None = "dit orgel heeft nog niets gezet". De frontend past
    // bij load zijn defaults toe; bewust geen audio-commando's hier (zelfde
    // afspraak als in restore_organ_settings).
    *state.master_volume_db.write() = None;
    *state.temperament_settings.write() = None;
    *state.reverb_settings.write() = None;
    *state.eq_settings.write() = None;
    // Globale C/Cis-spreiding en windgroep-aantal terug naar default (deze
    // vielen buiten reset_division_settings en lekten door).
    *state.num_wind_groups.write() = 8;
    *state.ccis_spread.write() = (0.7, 0.6, false);
    state.send_audio_command(AudioCommand::SetCcisSpread { strength: 0.7, falloff: 0.6, swap: false });
}

/// Herstel de live registratie die vlak vóór een audio-uitvoer-wissel is
/// vastgelegd (AppState::pending_registration_restore). Alleen wanneer
/// hetzélfde orgel opnieuw geladen is; een load van een ander orgel laat het
/// snapshot bewust vallen. Onafhankelijk van de "herstel laatste registratie"-
/// toggle: dit gaat om de LIVE stand van zojuist, niet om een opgeslagen stand.
fn apply_pending_registration(state: &AppState, organ_info: &OrganInfoDto) {
    let pending = state.pending_registration_restore.write().take();
    // Trap altijd verbruiken (ook bij een vroege return: een ander orgel of
    // geen snapshot betekent dat er niets te herstellen valt).
    let trap = state.pending_crescendo_stage.swap(0, std::sync::atomic::Ordering::Relaxed);
    if migratie_wacht_op_laden(&organ_info.id) { return; }
    let Some((snap_organ, stops, couplers)) = pending else { return; };
    if snap_organ.is_none() || snap_organ != *state.current_organ_id.read() {
        return;
    }
    let valid_stops: std::collections::HashSet<&str> = organ_info.divisions.iter()
        .flat_map(|d| d.stops.iter().map(|s| s.id.as_str()))
        .collect();
    let restored: Vec<String> = stops.into_iter()
        .filter(|s| valid_stops.contains(s.as_str()))
        .collect();
    let valid_couplers: std::collections::HashSet<&str> = organ_info.couplers.as_ref()
        .map(|cl| cl.iter().map(|c| c.id.as_str()).collect())
        .unwrap_or_default();
    let restored_couplers: Vec<String> = couplers.into_iter()
        .filter(|c| valid_couplers.contains(c.as_str()))
        .collect();
    if !restored.is_empty() || !restored_couplers.is_empty() {
        info!(
            "Registratie hersteld na audio-wissel: {} registers, {} koppels",
            restored.len(), restored_couplers.len()
        );
        if !restored.is_empty() {
            *state.drawn_stops.write() = restored;
        }
        if !restored_couplers.is_empty() {
            state.set_active_couplers(restored_couplers);
        }
    }
    // Crescendotrap van vóór de wissel opnieuw toepassen: het snapshot bevatte
    // de trede-registers bewust niet (zie registratie_snapshot_zonder_crescendo),
    // zodat ze hier weer als claims terugkomen en straks gewoon terugveren.
    // Alleen als het crescendo (na het herstel van de instellingen) aan staat;
    // uitgeschakeld hoort de trap op 0 zonder claims.
    if trap > 0 && *state.crescendo_enabled.read() {
        *state.crescendo_stage.write() = 0;
        state.crescendo_active_stops.write().clear();
        let (bij, _) = state.apply_crescendo_stage(trap);
        info!("Crescendotrap {} hersteld na audio-wissel ({} trede-registers)", trap, bij.len());
    }
}

/// Gecachte orgel-DTO met actuele drawn-/koppelvlaggen (gedeeld door het
/// Tauri-commando get_organ_info en GET /organ van test-API/afstandsbediening).
pub fn organ_info_merged(state: &AppState) -> Option<OrganInfoDto> {
    let organ = state.loaded_organ_info.read();
    match organ.clone() {
        Some(mut o) => {
            // Fill coupler active states from backend
            let active = state.get_active_couplers();
            if let Some(ref mut couplers) = o.couplers {
                for c in couplers.iter_mut() {
                    c.active = active.contains(&c.id);
                }
            }
            // Fill stop drawn states from the audio-authoritative drawn set, so the
            // UI's engaged display always matches what is actually sounding. (The
            // cached DTO can otherwise drift out of sync — e.g. its drawn flags are
            // rebuilt to false on a reload while the drawn set / audio keep playing.)
            {
                let drawn = state.drawn_stops.read();
                for div in o.divisions.iter_mut() {
                    for s in div.stops.iter_mut() {
                        s.drawn = drawn.contains(&s.id);
                    }
                }
            }
            Some(o)
        }
        None => None,
    }
}

#[tauri::command]
pub fn get_organ_info(state: State<AppState>) -> Result<Option<OrganInfoDto>, String> {
    Ok(organ_info_merged(&state))
}

#[tauri::command]
pub fn set_stop(state: State<AppState>, stop_id: String, active: bool) -> Result<(), String> {
    let changed = {
        let mut organ = state.loaded_organ_info.write();
        let Some(ref mut o) = *organ else {
            return Err(format!("Stop not found: {}", stop_id));
        };
        let mut found = false;
        let mut changed = false;
        for division in &mut o.divisions {
            if let Some(stop) = division.stops.iter_mut().find(|s| s.id == stop_id) {
                changed = stop.drawn != active;
                stop.drawn = active;
                found = true;
                break;
            }
        }
        if !found {
            return Err(format!("Stop not found: {}", stop_id));
        }
        changed
    };

    state.set_stop_drawn(&stop_id, active);
    if changed {
        // Direct hoorbaar tijdens het spelen (zie toggle_stop).
        state.sync_stop_voices(&stop_id, active);
    }
    info!("Stop {} set to {}", stop_id, active);
    Ok(())
}

/// Register omschakelen (kern van het Tauri-commando toggle_stop; ook gebruikt
/// door de test-API en de afstandsbediening). Werkt de DTO-vlag, de drawn-set
/// en de klinkende stemmen bij.
pub fn toggle_stop_inner(state: &AppState, stop_id: &str, play_click: bool) -> Result<bool, String> {
    let (drawn, internal_id) = {
        let mut organ = state.loaded_organ_info.write();
        let Some(ref mut o) = *organ else {
            return Err(format!("Stop not found: {}", stop_id));
        };
        let mut found = None;
        for division in &mut o.divisions {
            if let Some(stop) = division.stops.iter_mut().find(|s| s.id == stop_id) {
                stop.drawn = !stop.drawn;
                found = Some((stop.drawn, stop.internal_stop_id));
                break;
            }
        }
        match found {
            Some(d) => d,
            None => return Err(format!("Stop not found: {}", stop_id)),
        }
    }; // organ-write-lock vrijgeven vóór sync (die neemt zelf read-locks)

    // Registermechaniek (0.7.99): klik bij aan of uit. Negeert zichzelf stil
    // wanneer de sampleset geen klik heeft voor deze stop.
    // 0.8.98: play_click=false als de UI de klik al vroeger heeft gespeeld
    // (play_stop_click_now bij pointerdown), anders klinkt elke registerwissel
    // dubbel met ~60 ms vertraging.
    if play_click {
        state.send_audio_command(AudioCommand::PlayStopClick {
            internal_stop_id: internal_id,
            is_attack: drawn,
        });
    }
    state.set_stop_drawn(stop_id, drawn);
    // Handmatig omgezet → geen trede-claim meer (zie note_manual_change).
    state.note_manual_change(stop_id);
    // Direct hoorbaar tijdens het spelen: AAN speelt ingedrukte toetsen (incl.
    // koppels) meteen door dit register, UIT laat alle pijpen direct los.
    state.sync_stop_voices(stop_id, drawn);
    info!("Stop {} → {}", stop_id, if drawn { "AAN" } else { "UIT" });
    Ok(drawn)
}

#[tauri::command]
pub fn toggle_stop(state: State<AppState>, stop_id: String, play_click: Option<bool>) -> Result<bool, String> {
    toggle_stop_inner(&state, &stop_id, play_click.unwrap_or(true))
}

/// Speel alvast de registerklik af, zonder op `toggle_stop` te wachten
/// (0.8.76). De UI roept dit vlak voor `toggle_stop` aan zodat de klik
/// hoorbaar is op het moment van de muisklik, niet pas na het DTO-rondje
/// (dat per registratiewijziging een paar milliseconden lock + sync kost).
#[tauri::command]
pub fn play_stop_click_now(state: State<AppState>, internal_stop_id: u32, is_attack: bool) {
    state.send_audio_command(AudioCommand::PlayStopClick { internal_stop_id, is_attack });
}

/// Set all drawn stops at once (for setzer/preset recall)
/// Stops in the list become drawn=true, all others become drawn=false
#[tauri::command]
pub fn set_drawn_stops(state: State<AppState>, stop_ids: Vec<String>) -> Result<(), String> {
    set_drawn_stops_inner(&state, stop_ids)
}

/// Kern van set_drawn_stops (setzer-oproep / General Cancel), ook voor de
/// test-API (POST /stops/set).
pub fn set_drawn_stops_inner(state: &AppState, stop_ids: Vec<String>) -> Result<(), String> {
    // Verzamel de wijzigingen onder de write-lock, synchroniseer daarna de
    // klinkende voices per gewijzigd register: een preset-oproep of setzer
    // tijdens het spelen moet direct hoorbaar zijn (bijgetrokken registers
    // spelen de ingedrukte toetsen mee, weggetrokken registers zwijgen).
    // De diff kijkt naar BEIDE bronnen: de UI-spiegel (organ_info.drawn) én de
    // échte routeringsbron (drawn_stops). Die twee kunnen uiteenlopen wanneer
    // de crescendotrede (MIDI-thread) en dit command elkaar kruisen; diffen op
    // alleen de spiegel miste dan een ReleaseStop → register bleef doorklinken
    // zolang de toets lag. Voices alleen (her)starten als de échte bron
    // wijzigde, anders verdubbelt een al-klinkend register zijn stemmen.
    let currently: std::collections::HashSet<String> =
        state.drawn_stops.read().iter().cloned().collect();
    let mut turned_on: Vec<(String, bool)> = Vec::new(); // (id, voices starten?)
    let mut turned_off: Vec<String> = Vec::new();
    {
        let mut organ = state.loaded_organ_info.write();
        let Some(ref mut o) = *organ else {
            return Err("Geen orgel geladen".into());
        };
        for division in &mut o.divisions {
            for stop in &mut division.stops {
                let should_draw = stop_ids.contains(&stop.id);
                let flag_changed = stop.drawn != should_draw;
                let truth_changed = currently.contains(&stop.id) != should_draw;
                if flag_changed {
                    stop.drawn = should_draw;
                }
                if flag_changed || truth_changed {
                    if should_draw {
                        turned_on.push((stop.id.clone(), truth_changed));
                    } else {
                        turned_off.push(stop.id.clone());
                    }
                }
            }
        }
    }
    for id in &turned_off {
        state.set_stop_drawn(id, false);
        state.note_manual_change(id);
        // ReleaseStop is onschuldig als het register al stil was.
        state.sync_stop_voices(id, false);
    }
    for (id, start_voices) in &turned_on {
        state.set_stop_drawn(id, true);
        state.note_manual_change(id);
        if *start_voices {
            state.sync_stop_voices(id, true);
        }
    }
    // Alles wat de preset expliciet bevat is handregistratie — ook registers
    // die de trede al had geclaimd (anders trekt terugveren een preset-register
    // weg).
    for id in &stop_ids {
        state.note_manual_change(id);
    }
    // Zijn daarmee álle trede-claims handregistratie geworden terwijl de trap
    // nog op N stond, dan begint het crescendo opnieuw vanaf de bodem (0.7.44):
    // anders trok het terugnemen van de trede de registers van de lagere trap
    // bíj in plaats van weg. (Ook aan het eind van set_active_couplers: een
    // koppel-claim verdwijnt pas daar.)
    state.crescendo_herstart_indien_claims_leeg();
    info!("set_drawn_stops: {} aan, {} uit (van {} gevraagd)",
          turned_on.len(), turned_off.len(), stop_ids.len());
    Ok(())
}

/// Play a note for a specific stop (UI-klavier). Dezelfde pijpkeuze als de
/// MIDI-route (0.9.12): bereik van het register, doorlopend klavier en de
/// grenzen van bas-/discanthelften — tot nu toe rekende dit op de eerste
/// toets van het manuaal, waardoor een discanthelft (vanaf c') twee octaven
/// te hoog of helemaal niet klonk.
#[tauri::command]
pub fn play_note(state: State<AppState>, stop_id: String, note: u8, velocity: f32) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    let Some(stop) = organ.as_ref().and_then(|o| o.divisions.iter().flat_map(|d| d.stops.iter()).find(|s| s.id == stop_id)) else {
        return Err(format!("Onbekend register: {}", stop_id));
    };
    if let Some((pipe_num, verschuiving)) = crate::state::pijp_voor_register(note as u32, stop) {
        state.send_audio_command(AudioCommand::NoteOn {
            stop_id: stop.internal_stop_id,
            pipe_num,
            midi_note: note,
            velocity,
            verschuiving,
        });
    }
    Ok(())
}

/// Stop a note for a specific stop (UI-klavier).
#[tauri::command]
pub fn stop_note(state: State<AppState>, stop_id: String, note: u8) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    let Some(stop) = organ.as_ref().and_then(|o| o.divisions.iter().flat_map(|d| d.stops.iter()).find(|s| s.id == stop_id)) else {
        return Err(format!("Onbekend register: {}", stop_id));
    };
    if let Some((pipe_num, verschuiving)) = crate::state::pijp_voor_register(note as u32, stop) {
        state.send_audio_command(AudioCommand::NoteOff {
            stop_id: stop.internal_stop_id,
            pipe_num,
            verschuiving,
        });
    }
    Ok(())
}

/// Play a note for all drawn stops (UI-klavier, notatievoorbeeld).
#[tauri::command]
pub fn play_note_all_stops(state: State<AppState>, note: u8, velocity: f32, only_division: Option<String>) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    let drawn_stops = state.drawn_stops.read();
    info!("play_note_all_stops: note={}, velocity={}, drawn_stops={:?}", note, velocity, *drawn_stops);
    if let Some(ref o) = *organ {
        for division in &o.divisions {
            // 0.7.87: alleen de getrokken registers van één divisie (geluid bij invoer).
            if let Some(d) = &only_division { if &division.name != d { continue; } }
            for stop in &division.stops {
                if !drawn_stops.contains(&stop.id) { continue; }
                if let Some((pipe_num, verschuiving)) = crate::state::pijp_voor_register(note as u32, stop) {
                    state.send_audio_command(AudioCommand::NoteOn {
                        stop_id: stop.internal_stop_id,
                        pipe_num,
                        midi_note: note,
                        velocity,
                        verschuiving,
                    });
                }
            }
        }
    }
    Ok(())
}

/// Stop a note for all drawn stops (UI-klavier, notatievoorbeeld).
#[tauri::command]
pub fn stop_note_all_stops(state: State<AppState>, note: u8, only_division: Option<String>) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    let drawn_stops = state.drawn_stops.read();
    if let Some(ref o) = *organ {
        for division in &o.divisions {
            if let Some(d) = &only_division { if &division.name != d { continue; } }
            for stop in &division.stops {
                if !drawn_stops.contains(&stop.id) { continue; }
                if let Some((pipe_num, verschuiving)) = crate::state::pijp_voor_register(note as u32, stop) {
                    state.send_audio_command(AudioCommand::NoteOff {
                        stop_id: stop.internal_stop_id,
                        pipe_num,
                        verschuiving,
                    });
                }
            }
        }
    }
    Ok(())
}

/// Bereik van het hoofdvolume in dB. De bovengrens was tot 0.9.57 +6 dB; sets die zelf een laag niveau opgeven
/// (tot -20 dB) bleven daarmee te zacht. +20 dB compenseert dat volledig. De master-limiter erachter voorkomt
/// clippen; het volume wordt per orgel bewaard, dus een zachte set harder zetten raakt een andere set niet.
/// Dezelfde grenzen staan in `VolumeRegelaar.svelte`, de schuif onder Klank en `remote/index.html`.
pub const HOOFDVOLUME_MIN_DB: f32 = -40.0;
pub const HOOFDVOLUME_MAX_DB: f32 = 20.0;

/// Een gevraagd hoofdvolume binnen het bereik; geen getal (NaN, oneindig) geeft de standaard van -6 dB.
pub fn begrens_hoofdvolume(db: f32) -> f32 {
    if db.is_finite() { db.clamp(HOOFDVOLUME_MIN_DB, HOOFDVOLUME_MAX_DB) } else { -6.0 }
}

#[cfg(test)]
mod hoofdvolume_tests {
    use super::*;

    #[test]
    fn bereik_loopt_van_min_40_tot_plus_20() {
        assert_eq!(begrens_hoofdvolume(-6.0), -6.0);
        assert_eq!(begrens_hoofdvolume(6.0), 6.0, "het oude maximum blijft een gewone waarde");
        assert_eq!(begrens_hoofdvolume(12.5), 12.5);
        assert_eq!(begrens_hoofdvolume(20.0), 20.0);
        assert_eq!(begrens_hoofdvolume(21.0), 20.0);
        assert_eq!(begrens_hoofdvolume(999.0), 20.0);
        assert_eq!(begrens_hoofdvolume(-40.0), -40.0);
        assert_eq!(begrens_hoofdvolume(-41.0), -40.0);
    }

    #[test]
    fn geen_getal_geeft_de_standaard() {
        assert_eq!(begrens_hoofdvolume(f32::NAN), -6.0);
        assert_eq!(begrens_hoofdvolume(f32::INFINITY), -6.0);
        assert_eq!(begrens_hoofdvolume(f32::NEG_INFINITY), -6.0);
    }
}

/// Hoofdvolume zetten: de enige kern voor de schuiven in de app (instellingen
/// en setzerbalk, in elk venster), de afstandsbediening en de test-API.
/// Begrenst op het schuifbereik (`begrens_hoofdvolume`) en meldt de nieuwe waarde aan
/// ALLE vensters (`jm-orgue:master-volume` {db, bron}), zodat elke schuif
/// meeloopt. `bron` is het venster-label (of "remote"/"test"); het venster dat
/// de wijziging zelf deed, negeert het event.
pub fn set_master_volume_inner(state: &AppState, db: f32, bron: &str) -> f32 {
    let db = begrens_hoofdvolume(db);
    state.send_audio_command(AudioCommand::SetMasterGain(db));
    // Onthoud voor per-orgel opslag (save_current_organ_settings leest dit veld).
    *state.master_volume_db.write() = Some(db);
    if let Some(h) = state.app_handle.read().as_ref() {
        use tauri::Emitter;
        let _ = h.emit("jm-orgue:master-volume", serde_json::json!({ "db": db, "bron": bron }));
    }
    db
}

#[tauri::command]
pub fn set_master_volume(window: tauri::Window, state: State<AppState>, db: f32) -> Result<(), String> {
    set_master_volume_inner(&state, db, window.label());
    Ok(())
}

#[tauri::command]
pub fn set_reverb_mix(state: State<AppState>, mix: f32) -> Result<(), String> {
    state.send_audio_command(AudioCommand::SetReverbMix(mix.clamp(0.0, 1.0)));
    Ok(())
}

/// Configure algorithmic FDN reverb
#[tauri::command]
pub fn set_algorithmic_reverb(state: State<AppState>, preset: Option<u8>, rt60: f32, pre_delay_ms: f32, damping: f32, room_size: f32, mix: f32) -> Result<(), String> {
    state.send_audio_command(AudioCommand::SetAlgorithmicReverb { preset, rt60, pre_delay_ms, damping, room_size, mix });
    Ok(())
}

/// Crescendo-matrix + aan/uit (+ optioneel kolomaantal) zetten. De backend is
/// de bron van waarheid (per orgel opgeslagen); de huidige trap wordt direct
/// opnieuw toegepast zodat een editor-wijziging live hoorbaar is, een krimp
/// van de matrix de trap clampt en uitschakelen de trede-registers wegtrekt.
#[tauri::command]
pub fn set_crescendo_config(state: State<AppState>, stages: Vec<Vec<String>>, enabled: bool, num_stages: Option<u8>) -> Result<(), String> {
    set_crescendo_config_inner(&state, stages, enabled, num_stages);
    Ok(())
}

pub fn set_crescendo_config_inner(state: &AppState, mut stages: Vec<Vec<String>>, enabled: bool, num_stages: Option<u8>) {
    if let Some(n) = num_stages {
        *state.crescendo_num_stages.write() = n.max(1);
    } else if !stages.is_empty() {
        // Zonder expliciet aantal (test-API, oudere aanroepers) bepaalt de
        // matrix het aantal trappen.
        *state.crescendo_num_stages.write() = stages.len().clamp(1, 255) as u8;
    }
    // Matrix tot num_stages padden met lege trappen (een lege trap erft de
    // dichtstbijzijnde lagere), zodat pedaal (len()) en balk/editor
    // (num_stages) hetzelfde bereik hebben.
    let n = *state.crescendo_num_stages.read() as usize;
    if stages.len() < n {
        stages.resize(n, Vec::new());
    }
    *state.crescendo_stages.write() = stages;
    set_crescendo_enabled_inner(state, enabled);
}

/// Alleen aan/uit (piston 41, checkbox, paneel) — zonder de (mogelijk
/// verouderde) matrix van dat venster mee te sturen.
#[tauri::command]
pub fn set_crescendo_enabled(state: State<AppState>, enabled: bool) -> Result<(), String> {
    set_crescendo_enabled_inner(&state, enabled);
    Ok(())
}

/// Kern van aan/uit: uit → trap 0 (trede-registers weg, claims leeg);
/// aan → de huidige trap (geclamped) opnieuw toepassen.
pub fn set_crescendo_enabled_inner(state: &AppState, enabled: bool) {
    let was = *state.crescendo_enabled.read();
    *state.crescendo_enabled.write() = enabled;
    if !enabled {
        if was || !state.crescendo_active_stops.read().is_empty() || *state.crescendo_stage.read() != 0 {
            state.apply_crescendo_stage(0);
        }
    } else {
        let stage = *state.crescendo_stage.read();
        state.apply_crescendo_stage(stage);
    }
}

/// Trap zetten vanuit de UI (klik op een trap/kolomkop) of de test-API:
/// 0 = uit, 1..N. Zelfde kern als het pedaal; de aanroeper ververst daarna
/// alleen get_organ_info.
#[tauri::command]
pub fn set_crescendo_stage(state: State<AppState>, stage: u8) -> Result<(), String> {
    set_crescendo_stage_inner(&state, stage)
}

pub fn set_crescendo_stage_inner(state: &AppState, stage: u8) -> Result<(), String> {
    if !*state.crescendo_enabled.read() {
        return Err("Crescendo staat uit".to_string());
    }
    if state.crescendo_stages.read().is_empty() {
        return Err("Geen crescendo-stappen ingesteld".to_string());
    }
    // Een bewuste trapkeuze (UI/piston) heft de "eerst terug naar 0"-stand
    // na een setzer op.
    crate::state::CRESCENDO_HERSTART_VANAF_NUL.store(false, std::sync::atomic::Ordering::Relaxed);
    state.apply_crescendo_stage(stage);
    Ok(())
}

/// Crescendo-config voor de frontend (bron van waarheid: backend).
#[derive(Debug, Clone, Serialize)]
pub struct CrescendoConfigDto {
    pub enabled: bool,
    pub stage: u8,
    pub stages: Vec<Vec<String>>,
    pub num_stages: u8,
    /// Registers/koppels die de trede nu bijgetrokken heeft (claims).
    pub active_stops: Vec<String>,
    /// Pedaalbinding (channel, cc, min, max, invert) — zodat andere vensters
    /// een elders ingeleerde trede zien zonder extra IPC.
    pub binding: Option<(u8, u8, u8, u8, bool)>,
}

/// Voorstel voor de crescendotrappen (0.7.67): van zacht naar vol, met
/// koppels. Puur een voorstel; de frontend vraagt bevestiging en bewaart het
/// via set_crescendo_config. Zie crescendo_voorstel.rs.
#[tauri::command]
pub fn crescendo_voorstel(
    state: State<AppState>,
    num_stages: usize,
    opties: Option<crate::crescendo_voorstel::VoorstelOpties>,
) -> Result<Vec<Vec<String>>, String> {
    crescendo_voorstel_inner(&state, num_stages, opties.unwrap_or_default())
}

pub fn crescendo_voorstel_inner(
    state: &AppState,
    num_stages: usize,
    opties: crate::crescendo_voorstel::VoorstelOpties,
) -> Result<Vec<Vec<String>>, String> {
    let info = state.loaded_organ_info.read();
    let info = info.as_ref().ok_or_else(|| "Geen orgel geladen".to_string())?;
    let (divisies, koppels) = crate::crescendo_voorstel::uit_orgel(info);
    Ok(crate::crescendo_voorstel::stel_voor(&divisies, &koppels, num_stages.clamp(1, 255), &opties))
}

/// De crescendo die de set zelf meebrengt (E4), samengevat voor dit orgel. `None` als het
/// orgel geen leesbare crescendo van de set heeft of er voor dit orgel niets van overblijft.
#[tauri::command]
pub fn get_set_crescendo(state: State<AppState>) -> Option<crate::set_crescendo::SetCrescendoInfo> {
    set_crescendo_info_inner(&state)
}

pub fn set_crescendo_info_inner(state: &AppState) -> Option<crate::set_crescendo::SetCrescendoInfo> {
    let verslag = state.laatste_importverslag.read();
    let c = verslag.as_ref()?.set_crescendo.as_ref()?;
    let info = state.loaded_organ_info.read();
    let info = info.as_ref()?;
    let kaart = crate::set_crescendo::id_kaart(info.divisions.iter().flat_map(|d| d.stops.iter().map(|s| s.id.as_str())));
    let samenvatting = crate::set_crescendo::info_voor(c, &kaart);
    if samenvatting.trappen_voor_orgel == 0 { None } else { Some(samenvatting) }
}

/// De crescendo van de set als voorstel voor `num_stages` trappen (E4): de trappen van de set
/// voor de registers die dit orgel heeft, gelijkmatig verdeeld. Puur een voorstel; de
/// frontend vraagt bevestiging en bewaart het via set_crescendo_config.
#[tauri::command]
pub fn set_crescendo_voorstel(state: State<AppState>, num_stages: usize) -> Result<Vec<Vec<String>>, String> {
    set_crescendo_voorstel_inner(&state, num_stages)
}

pub fn set_crescendo_voorstel_inner(state: &AppState, num_stages: usize) -> Result<Vec<Vec<String>>, String> {
    let verslag = state.laatste_importverslag.read();
    let c = verslag.as_ref().and_then(|v| v.set_crescendo.as_ref())
        .ok_or_else(|| "Deze set heeft geen leesbare crescendo".to_string())?;
    let info = state.loaded_organ_info.read();
    let info = info.as_ref().ok_or_else(|| "Geen orgel geladen".to_string())?;
    let kaart = crate::set_crescendo::id_kaart(info.divisions.iter().flat_map(|d| d.stops.iter().map(|s| s.id.as_str())));
    let trappen = crate::set_crescendo::trappen_voor_orgel(c, &kaart);
    if trappen.is_empty() {
        return Err("Van de crescendo van de set staat geen register in dit orgel".to_string());
    }
    Ok(crate::set_crescendo::verdeel_over(&trappen, num_stages.clamp(1, 255)))
}

/// Get current crescendo config
#[tauri::command]
pub fn get_crescendo_config(state: State<AppState>) -> CrescendoConfigDto {
    crescendo_config_dto(&state)
}

pub fn crescendo_config_dto(state: &AppState) -> CrescendoConfigDto {
    CrescendoConfigDto {
        enabled: *state.crescendo_enabled.read(),
        stage: *state.crescendo_stage.read(),
        stages: state.crescendo_stages.read().clone(),
        num_stages: *state.crescendo_num_stages.read(),
        active_stops: state.crescendo_active_stops.read().clone(),
        binding: *state.crescendo_binding.read(),
    }
}

/// Registers/koppels die de crescendotrede nu geclaimd heeft — de setzer-SET
/// trekt ze af zodat een preset geen trede-registers bevat.
#[tauri::command]
pub fn get_crescendo_claims(state: State<AppState>) -> Vec<String> {
    state.crescendo_active_stops.read().clone()
}

/// Breek de lopende trede-inleer af wanneer de speler Annuleren of Opnieuw kiest.
#[tauri::command]
pub async fn cancel_pedal_learn(state: State<'_, AppState>) -> Result<(), String> {
    state.learn_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    state.midi_tx.send(crate::state::MidiCommand::CancelLearn).map_err(|e| e.to_string())?;
    Ok(())
}

/// Lightweight poll for crescendo live state (enabled, current stage, total stages)
#[tauri::command]
pub fn get_crescendo_state(state: State<AppState>) -> (bool, u8, u8) {
    let enabled = *state.crescendo_enabled.read();
    let stage = *state.crescendo_stage.read();
    let total = state.crescendo_stages.read().len() as u8;
    (enabled, stage, total)
}

/// Learn crescendo pedal MIDI binding.
/// Stille leer-modus: tijdens het luisteren staat de bestaande crescendo-binding
/// even uit en stoppen we alle klinkende noten + crescendo-stops. Anders zou de
/// bewegende pedaal tijdens het leren een al-gebonden crescendo activeren
/// (registers worden gestoken/teruggetrokken), wat het settle-detectie-algoritme
/// verstoort. De oude binding wordt PAS vervangen bij een geslaagde inleer: bij
/// een time-out of afbreken komt hij ongeschonden terug (voorheen was je hem
/// dan kwijt).
#[tauri::command]
pub fn learn_crescendo_pedal(state: State<AppState>) -> Result<Option<(u8, u8)>, String> {
    use crate::state::PedalCcKind;
    // Stille leer-modus: trede-registers netjes wegtrekken (zelfde kern als
    // het pedaal, incl. voice-sync en DTO-vlaggen) en de binding parkeren.
    let vorige = state.crescendo_binding.write().take();
    state.apply_crescendo_stage(0);
    state.send_audio_command(AudioCommand::AllNotesOff);

    let (tx, rx) = crossbeam_channel::bounded(1);
    state.midi_tx.send(crate::state::MidiCommand::LearnCrescendoPedal(tx))
        .map_err(|e| {
            *state.crescendo_binding.write() = vorige;
            e.to_string()
        })?;
    match rx.recv_timeout(std::time::Duration::from_secs(20)) {
        Ok(result) => {
            if let Some((ch, cc)) = result {
                // Behoud bestaande invert-keuze als die er was; nieuwe binding
                // (channel, cc, min=0, max=127, invert=false)
                *state.crescendo_binding.write() = Some((ch, cc, 0, 127, false));
                // Wederzijds exclusief via de gedeelde helper: een zwel-koppeling
                // op dezelfde CC zou door de crescendo-claim toch dood zijn.
                let _ = state.claim_pedal_cc(PedalCcKind::Crescendo, ch, cc);
                // Tijdens het inleren was de binding gewist, dus een CC7/11-pedaal
                // heeft dan via de expressie-fallback het mastervolume gedempt.
                // Nu de CC exclusief crescendo is komt er nooit meer een
                // expressie-update op deze CC — zet de demping expliciet terug.
                state.send_audio_command(AudioCommand::SetMasterExpression(1.0));
            } else {
                // Time-out in de MIDI-thread: oude koppeling terug.
                *state.crescendo_binding.write() = vorige;
            }
            Ok(result)
        }
        Err(_) => {
            *state.crescendo_binding.write() = vorige;
            Ok(None)
        }
    }
}

/// Clear crescendo pedal binding
#[tauri::command]
pub fn clear_crescendo_binding(state: State<AppState>) {
    // Eerst trap 0 (claims los, trede-registers weg), dan de koppeling weg:
    // anders bleven de door de trede getrokken registers als "handmatig"
    // staan, zonder trede om ze nog terug te nemen (0.7.44).
    let _ = state.apply_crescendo_stage(0);
    *state.crescendo_binding.write() = None;
}

/// Start MIDI recording
#[tauri::command]
pub fn start_midi_recording(state: State<AppState>) {
    let mut rec = state.midi_recording.write();
    *rec = Some(crate::state::MidiRecording {
        events: Vec::new(),
        start_time: std::time::Instant::now(),
        active: true,
        stopped_elapsed: None,
    });
    info!("MIDI recording started");
}

/// Status van de huidige MIDI-opname — voor de UI-poll (live teller events + tijd).
#[derive(serde::Serialize)]
pub struct MidiRecordingStatus {
    pub recording: bool,
    pub event_count: usize,
    pub seconds: f64,
}

/// Geef de live status van de MIDI-opname terug (loopt er een opname, hoeveel events, hoe lang).
#[tauri::command]
pub fn midi_recording_status(state: State<AppState>) -> MidiRecordingStatus {
    let rec = state.midi_recording.read();
    match rec.as_ref() {
        Some(r) => MidiRecordingStatus {
            recording: r.active,
            event_count: r.events.len(),
            // Na stop: bevroren duur i.p.v. eeuwig doorlopende wandkloktijd.
            seconds: r.stopped_elapsed.unwrap_or_else(|| r.start_time.elapsed().as_secs_f64()),
        },
        None => MidiRecordingStatus { recording: false, event_count: 0, seconds: 0.0 },
    }
}

/// Stop MIDI recording
#[tauri::command]
pub fn stop_midi_recording(state: State<AppState>) -> usize {
    // Zet de capture echt uit (anders belanden noten die tijdens de opslag-
    // dialoog gespeeld worden alsnog in het .mid-bestand); de events blijven
    // beschikbaar voor save/afspelen tot clear of een nieuwe opname.
    let mut rec = state.midi_recording.write();
    let count = match rec.as_mut() {
        Some(r) => {
            if r.active {
                r.active = false;
                r.stopped_elapsed = Some(r.start_time.elapsed().as_secs_f64());
            }
            r.events.len()
        }
        None => 0,
    };
    info!("MIDI recording stopped, {} events captured", count);
    count
}

/// Stel een standaard-opslagpad voor een MIDI-opname voor: tijdgestempeld .mid in
/// Documenten/JM-Orgue-opnames (zelfde map als de MP3-opnames). Maakt de map alvast aan
/// zodat de opslagdialoog er direct naartoe kan navigeren.
#[tauri::command]
pub fn suggest_midi_recording_path() -> String {
    let dir = recordings_default_dir();
    let _ = std::fs::create_dir_all(&dir);
    make_timestamped_recording_path("mid").to_string_lossy().to_string()
}

/// Codeer opgenomen events naar een Standard MIDI File (formaat 0, 480 PPQ, vast 120 BPM).
/// `events` = (timestamp_us, status, data1, data2, channel) zoals vastgelegd in de MIDI-thread.
/// Byte-identiek aan `encode_smf_with_name(events, None)`.
pub fn encode_smf(events: &[(u64, u8, u8, u8, u8)]) -> Vec<u8> {
    encode_smf_with_name(events, None)
}

/// Als `encode_smf`, optioneel met een Track-Name-meta (FF 03) direct na de
/// tempo-meta — het automatische MIDI-archief zet daar de orgelnaam in. midly
/// slaat dit meta-event bij het afspelen/noteren gewoon over.
pub fn encode_smf_with_name(events: &[(u64, u8, u8, u8, u8)], name: Option<&str>) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();

    // Header chunk: MThd
    data.extend_from_slice(b"MThd");
    data.extend_from_slice(&6u32.to_be_bytes()); // chunk length
    data.extend_from_slice(&0u16.to_be_bytes()); // format 0
    data.extend_from_slice(&1u16.to_be_bytes()); // 1 track
    data.extend_from_slice(&480u16.to_be_bytes()); // 480 ticks per quarter note

    // Track chunk
    let mut track_data: Vec<u8> = Vec::new();

    // Tempo: 120 BPM = 500000 us/quarter
    track_data.extend_from_slice(&[0x00, 0xFF, 0x51, 0x03]);
    track_data.extend_from_slice(&500000u32.to_be_bytes()[1..4]);

    // Optionele Track-Name-meta (FF 03). Afkappen op TEKENS, niet op bytes,
    // zodat een UTF-8-teken ('Bätz') nooit gesplitst wordt.
    if let Some(n) = name {
        let n: String = n.chars().take(120).collect();
        let b = n.as_bytes();
        if !b.is_empty() {
            track_data.extend_from_slice(&[0x00, 0xFF, 0x03]);
            write_var_len(&mut track_data, b.len() as u32);
            track_data.extend_from_slice(b);
        }
    }

    let mut prev_tick: u32 = 0;
    for &(timestamp_us, status, data1, data2, _ch) in events {
        // Convert microseconds to ticks (at 120 BPM, 480 ticks/quarter = 960 ticks/ms)
        let tick = (timestamp_us as f64 / 1_000_000.0 * 120.0 / 60.0 * 480.0) as u32;
        let delta = tick.saturating_sub(prev_tick);
        prev_tick = tick;

        // Write variable-length delta time
        write_var_len(&mut track_data, delta);
        // Write MIDI event
        track_data.push(status);
        track_data.push(data1);
        if status & 0xF0 != 0xC0 && status & 0xF0 != 0xD0 {
            track_data.push(data2);
        }
    }

    // End of track
    track_data.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

    // Track header
    data.extend_from_slice(b"MTrk");
    data.extend_from_slice(&(track_data.len() as u32).to_be_bytes());
    data.extend_from_slice(&track_data);

    data
}

/// Save MIDI recording as SMF (Standard MIDI File)
#[tauri::command]
pub fn save_midi_recording(state: State<AppState>, path: String) -> Result<(), String> {
    let rec = state.midi_recording.read();
    let recording = rec.as_ref().ok_or("Geen opname actief")?;

    if recording.events.is_empty() {
        return Err("Geen events opgenomen".into());
    }

    let data = encode_smf(&recording.events);

    // Zorg dat de doelmap bestaat (bv. JM-Orgue-opnames bij eerste gebruik).
    if let Some(parent) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&path, &data)
        .map_err(|e| format!("Kan niet schrijven: {}", e))?;

    info!("MIDI recording saved to {} ({} bytes)", path, data.len());
    Ok(())
}

/// Clear MIDI recording
#[tauri::command]
pub fn clear_midi_recording(state: State<AppState>) {
    *state.midi_recording.write() = None;
}

// ============ Automatisch MIDI-archief ============
// Zie midi_archive.rs. De instellingen staan in <app_data_dir>/midi_archive.json;
// de live status komt uit de atomics in state.midi_archive. Gedeelde logica
// (config-DTO opbouwen/toepassen) wordt ook door de test-API gebruikt.

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MidiArchiveConfigDto {
    pub enabled: bool,
    /// Feitelijke archiefmap (eigen keuze of standaard).
    pub dir: String,
    /// true = er is geen eigen map gekozen (standaardmap in gebruik).
    pub dir_is_default: bool,
    pub silence_secs: u32,
    pub min_notes: u32,
    pub min_secs: u32,
}

#[derive(Debug, Serialize, Clone)]
pub struct MidiArchiveStatusDto {
    pub enabled: bool,
    pub archiving: bool,
    pub event_count: u32,
    /// Verstreken tijd van de lopende take (0 als er geen take loopt).
    pub seconds: f64,
    pub files_written: u32,
    pub last_file: Option<String>,
    pub last_error: Option<String>,
}

/// Huidige archief-instellingen als DTO (uit midi_archive.json).
pub(crate) fn midi_archive_config_dto(state: &AppState) -> MidiArchiveConfigDto {
    let prefs = crate::midi_archive::load_prefs(&state.app_data_dir);
    MidiArchiveConfigDto {
        enabled: prefs.enabled,
        dir: prefs.effective_dir().to_string_lossy().to_string(),
        dir_is_default: prefs.dir.is_none(),
        silence_secs: prefs.silence_secs,
        min_notes: prefs.min_notes,
        min_secs: prefs.min_secs,
    }
}

/// Nieuwe archief-instellingen toepassen: begrenzen, map aanmaken, bewaren en
/// naar de MIDI-thread doorzetten. Uitzetten terwijl een take loopt: de
/// MIDI-thread sluit die zelf af via ArchiveRecorder::poll (enabled=false).
pub(crate) fn apply_midi_archive_config(state: &AppState, cfg: MidiArchiveConfigDto) -> Result<MidiArchiveConfigDto, String> {
    let dir = cfg.dir.trim();
    let prefs = crate::midi_archive::MidiArchivePrefs {
        enabled: cfg.enabled,
        dir: if dir.is_empty() { None } else { Some(dir.to_string()) },
        silence_secs: cfg.silence_secs,
        min_notes: cfg.min_notes,
        min_secs: cfg.min_secs,
    }.clamped();
    std::fs::create_dir_all(prefs.effective_dir())
        .map_err(|e| format!("Archiefmap niet aan te maken: {}", e))?;
    crate::midi_archive::save_prefs(&state.app_data_dir, &prefs);
    state.midi_archive.apply(&prefs);
    info!(
        "MIDI-archief: enabled={} dir={:?} stilte={}s min_noten={} min_lengte={}s",
        prefs.enabled, prefs.effective_dir(), prefs.silence_secs, prefs.min_notes, prefs.min_secs
    );
    Ok(midi_archive_config_dto(state))
}

/// Live status van het archief als DTO (ook door de test-API gebruikt).
pub(crate) fn midi_archive_status_dto(state: &AppState) -> MidiArchiveStatusDto {
    use std::sync::atomic::Ordering;
    let sh = &state.midi_archive;
    let archiving = sh.archiving.load(Ordering::Relaxed);
    let seconds = if archiving {
        let started = sh.take_started_epoch_ms.load(Ordering::Relaxed);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        now.saturating_sub(started) as f64 / 1000.0
    } else {
        0.0
    };
    MidiArchiveStatusDto {
        enabled: sh.enabled.load(Ordering::Relaxed),
        archiving,
        event_count: sh.event_count.load(Ordering::Relaxed),
        seconds,
        files_written: sh.files_written.load(Ordering::Relaxed),
        last_file: sh.last_file.read().as_ref().map(|p| p.to_string_lossy().to_string()),
        last_error: sh.last_error.read().clone(),
    }
}

#[tauri::command]
pub fn get_midi_archive_config(state: State<AppState>) -> MidiArchiveConfigDto {
    midi_archive_config_dto(&state)
}

/// JS: invoke('set_midi_archive_config', { config })
#[tauri::command]
pub fn set_midi_archive_config(state: State<AppState>, config: MidiArchiveConfigDto) -> Result<MidiArchiveConfigDto, String> {
    apply_midi_archive_config(&state, config)
}

#[tauri::command]
pub fn midi_archive_status(state: State<AppState>) -> MidiArchiveStatusDto {
    midi_archive_status_dto(&state)
}

/// De 10 nieuwste archiefbestanden (nieuwste eerst).
#[tauri::command]
pub fn midi_archive_list(state: State<AppState>) -> Vec<crate::midi_archive::ArchiveFileInfo> {
    let dir = state.midi_archive.dir.read().clone();
    crate::midi_archive::list_recent(&dir, 10)
}

/// Verwijder een archiefbestand — alleen .mid-bestanden direct in de archiefmap.
#[tauri::command]
pub fn midi_archive_delete(state: State<AppState>, path: String) -> Result<(), String> {
    let dir = state.midi_archive.dir.read().clone();
    let file = std::path::Path::new(&path);
    if !crate::midi_archive::is_inside_archive_dir(&dir, file) {
        return Err("Alleen bestanden in de archiefmap kunnen verwijderd worden".into());
    }
    std::fs::remove_file(file).map_err(|e| format!("Verwijderen mislukt: {}", e))?;
    let mut last = state.midi_archive.last_file.write();
    if last.as_ref().map(|p| p.as_path() == file).unwrap_or(false) {
        *last = None;
    }
    info!("MIDI-archief: bestand verwijderd: {}", path);
    Ok(())
}

/// Archiefmap in de Verkenner openen (zonder shell-parsing, zoals open_external_url).
#[tauri::command]
pub fn midi_archive_open_dir(state: State<AppState>) -> Result<(), String> {
    let dir = state.midi_archive.dir.read().clone();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Archiefmap niet aan te maken: {}", e))?;
    std::process::Command::new("explorer")
        .arg(dir.as_os_str())
        .spawn()
        .map_err(|e| format!("Verkenner openen mislukt: {}", e))?;
    Ok(())
}

/// Open de map waarin `path` staat in de bestandsbeheerder (na een opname: "naar de
/// opslaglocatie gaan"). Opent de bovenliggende map, per platform de eigen beheerder.
#[tauri::command]
pub fn onthul_bestand(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    let map = p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(p);
    #[cfg(target_os = "windows")]
    let mut cmd = { let mut c = std::process::Command::new("explorer"); c.arg(map.as_os_str()); c };
    #[cfg(target_os = "macos")]
    let mut cmd = { let mut c = std::process::Command::new("open"); c.arg(map); c };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = { let mut c = std::process::Command::new("xdg-open"); c.arg(map); c };
    cmd.spawn().map_err(|e| format!("Map openen mislukt: {}", e))?;
    Ok(())
}

/// Lopende take nu afsluiten en wegschrijven (afsluiten app); antwoord = pad of null.
/// Async + spawn_blocking (patroon set_audio_output): het wachten op de
/// MIDI-thread (tot 1,5 s, bv. midden in een leermodus) mag de UI-thread
/// niet blokkeren.
#[tauri::command]
pub async fn midi_archive_flush(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        st.midi_archive_flush(std::time::Duration::from_millis(1500))
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("archief-flush-taak mislukt: {}", e))
}

// ============ Muzieknotatie (MIDI → MusicXML) ============

/// Zet een MIDI-bestand (de eigen opname of een willekeurige .mid) om naar
/// MusicXML voor het notatievenster. De noten worden per divisie op een eigen
/// notenbalk gezet via de kanaal→divisie-mapping van het geladen orgel
/// (inclusief transpose → klinkende toonhoogte; Pedaal krijgt een bassleutel).
/// Noten op kanalen zonder mapping komen op een eigen balk "Kanaal N".
#[tauri::command]
pub fn convert_midi_to_musicxml(
    state: State<AppState>,
    path: String,
    options: crate::notation::NotationOptions,
) -> Result<String, String> {
    let staves = staves_from_midi_file(&state, &path, &options)?;
    crate::notation::build_musicxml(&staves, &options)
}

/// Klavar-model voor een MIDI-bestand (bestandsmodus van het notatievenster,
/// 0.7.70): dezelfde balkindeling en kwantisatie als `convert_midi_to_musicxml`.
#[tauri::command]
pub fn convert_midi_to_klavar_model(
    state: State<AppState>,
    path: String,
    options: crate::notation::NotationOptions,
) -> Result<crate::klavar::KlavarModel, String> {
    let staves = staves_from_midi_file(&state, &path, &options)?;
    Ok(crate::klavar::klavar_model_from_staves(&staves, &options, None))
}

/// Balken uit een MIDI-bestand: noten per divisie via de kanaal→divisie-
/// mapping (transpose → klinkende toonhoogte), dan de balkindeling uit de
/// opties of één balk per divisie/kanaal.
fn staves_from_midi_file(
    state: &State<AppState>,
    path: &str,
    options: &crate::notation::NotationOptions,
) -> Result<Vec<crate::notation::Staff>, String> {
    use crate::notation::{is_pedal_name, NoteEv, Staff};

    let bytes = std::fs::read(path).map_err(|e| format!("Kan MIDI-bestand niet lezen: {}", e))?;
    let raw = crate::notation::extract_notes(&bytes)?;
    if raw.is_empty() {
        return Err("Geen noten gevonden in het MIDI-bestand".into());
    }

    // Stap 1: noten per divisie verzamelen (kanaal→divisie via de mappings,
    // transpose → klinkende toonhoogte). Onbekende kanalen krijgen een eigen
    // "Kanaal N"-groep.
    let mut group_names: Vec<String> = Vec::new(); // in orgel-volgorde
    let mut is_pedal: HashMap<String, bool> = HashMap::new();
    {
        let organ = state.loaded_organ_info.read();
        if let Some(ref o) = *organ {
            for d in &o.divisions {
                is_pedal.insert(d.name.clone(), is_pedal_name(&d.name));
                group_names.push(d.name.clone());
            }
        }
    }
    let mut notes_of: HashMap<String, Vec<NoteEv>> = HashMap::new();
    let mappings = state.midi_mappings.read().clone();
    for n in raw {
        // Eerste mapping (in orgel-volgorde) die dit kanaal + deze noot
        // accepteert bepaalt de divisie — zelfde regel als het spelen zelf.
        let target = mappings.iter().find(|m| m.accepts(n.channel, n.note));
        let (group, midi) = match target {
            Some(m) => (m.division.clone(), (n.note as i16 + m.transpose as i16).clamp(0, 127) as u8),
            None => (format!("Kanaal {}", n.channel + 1), n.note),
        };
        if !group_names.contains(&group) {
            group_names.push(group.clone());
        }
        notes_of.entry(group).or_default()
            .push(NoteEv::anoniem(midi, n.start_sec, n.end_sec));
    }

    // Stap 2: balk-indeling. Met een door de gebruiker samengestelde indeling
    // (notatievenster: vinkjes per balk) worden de aangevinkte divisies per
    // balk samengevoegd; anders automatisch één balk per divisie/kanaal.
    let mut staves: Vec<Staff> = Vec::new();
    match options.staves.as_ref().filter(|s| !s.is_empty()) {
        Some(specs) => {
            for spec in specs {
                let mut notes: Vec<NoteEv> = Vec::new();
                for div in &spec.divisions {
                    if let Some(ns) = notes_of.get(div) {
                        notes.extend(ns.iter().cloned());
                    }
                }
                let bass = spec.bass_clef.unwrap_or_else(|| {
                    spec.divisions.iter().any(|d| *is_pedal.get(d).unwrap_or(&false))
                });
                let name = match &spec.name {
                    Some(n) if !n.trim().is_empty() => n.clone(),
                    _ => spec.divisions.join(" + "),
                };
                let pedal = spec.divisions.iter().any(|d| *is_pedal.get(d).unwrap_or(&false));
                staves.push(Staff {
                    name, bass_clef: bass, notes, pedal,
                    hand: spec.klavar_hand, split_midi: spec.klavar_split,
                    ..Default::default()
                });
            }
        }
        None => {
            for group in &group_names {
                let Some(notes) = notes_of.get(group) else { continue; };
                staves.push(Staff {
                    name: group.clone(),
                    bass_clef: *is_pedal.get(group).unwrap_or(&false),
                    pedal: *is_pedal.get(group).unwrap_or(&false),
                    notes: notes.clone(),
                    ..Default::default()
                });
            }
        }
    }

    Ok(staves)
}

/// Sla MusicXML op (doel gekozen via de save-dialoog in de frontend).
#[tauri::command]
pub fn save_musicxml(path: String, xml: String) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&path, xml.as_bytes()).map_err(|e| format!("Kan niet schrijven: {}", e))?;
    info!("MusicXML opgeslagen naar {}", path);
    Ok(())
}

// ============ Live-notatie: Score-lifecycle + edits ============
// Elke Score is een aparte partituur (één per notatievenster). De opname is
// gebonden aan de armed_score + armed_layer + armed_take. Wijzigingen aan de
// Score gaan via editing-commands; de UI ontvangt bij elke wijziging een
// generation-bump + `score-changed`-event (de frontend regenereert dan de XML).

fn with_score_mut<T>(
    state: &State<AppState>,
    score_id: u32,
    f: impl FnOnce(&mut crate::notation::Score) -> T,
) -> Result<T, String> {
    let mut scores = state.notation_scores.write();
    match scores.get_mut(&score_id) {
        Some(sc) => Ok(f(sc)),
        None => Err(format!("Score {} niet gevonden", score_id)),
    }
}

async fn emit_score_changed(app: tauri::AppHandle, score_id: u32, generation: u64) {
    use tauri::Emitter;
    let _ = app.emit("jm-orgue:notation:score-changed", serde_json::json!({
        "score": score_id, "generation": generation,
    }));
}

/// Wat de wizard "Nieuw stuk" in één keer vastlegt (0.7.83). Zonder spec
/// maakt `notation_new_score` een stuk zoals vroeger: één balk per divisie.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct NewScoreSpec {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub composer: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default = "vier_u8")]
    pub beats_per_bar: u8,
    #[serde(default = "vier_u8")]
    pub beat_unit: u8,
    #[serde(default)]
    pub key_fifths: i8,
    #[serde(default)]
    pub minor: bool,
    #[serde(default = "negentig")]
    pub bpm: f64,
    #[serde(default)]
    pub min_measures: u32,
    #[serde(default = "vier_u8")]
    pub quantize: u8,
    #[serde(default)]
    pub layers: Vec<LayerSpecDto>,
}
fn vier_u8() -> u8 { 4 }
fn negentig() -> f64 { 90.0 }

/// Nieuwe (lege) Score aanmaken; geeft de score-ID terug. Met `spec` (de
/// wizard, 0.7.83) worden kop, maatsoort, toonsoort, tempo, raster, aantal
/// maten en balken meteen gezet.
#[tauri::command]
pub fn notation_new_score(state: State<AppState>, app: tauri::AppHandle, spec: Option<NewScoreSpec>) -> Result<u32, String> {
    let id = {
        let mut next = state.notation_next_id.write();
        let id = *next;
        *next = next.saturating_add(1);
        id
    };
    let mut sc = crate::notation::Score::new(id);
    if let Some(spec) = spec {
        // Een leeg titelveld blijft leeg (geen "Live opname" op het blad).
        sc.title = spec.title.trim().to_string();
        sc.composer = spec.composer.trim().to_string();
        sc.subtitle = spec.subtitle.trim().to_string();
        sc.beats_per_bar = spec.beats_per_bar.clamp(1, 12);
        sc.beat_unit = crate::notation::klem_beat_unit(spec.beat_unit);
        sc.key_fifths = spec.key_fifths.clamp(-7, 7);
        sc.minor = spec.minor;
        if spec.bpm.is_finite() && (20.0..=300.0).contains(&spec.bpm) { sc.bpm = spec.bpm; }
        sc.min_measures = spec.min_measures.min(crate::notation::MAX_MIN_MEASURES);
        sc.quantize = spec.quantize.clamp(1, 8);
        for l in spec.layers {
            let naam = if l.name.trim().is_empty() { format!("Balk {}", sc.layers.len() + 1) } else { l.name.trim().to_string() };
            sc.add_layer(naam, Some(l.bass_clef));
            if let Some(laag) = sc.layers.last_mut() {
                laag.divisions = l.divisions;
                laag.klavar_hand = l.klavar_hand;
                laag.klavar_split = l.klavar_split;
                laag.midi_channel = l.midi_channel;
            }
        }
    }
    // Startlagen: één laag per divisie in het geladen orgel (Pedaal → bas).
    // Zonder orgel: één generieke laag.
    if sc.layers.is_empty() {
        let organ = state.loaded_organ_info.read();
        if let Some(ref o) = *organ {
            for d in &o.divisions {
                let bass = crate::notation::is_pedal_name(&d.name);
                sc.add_layer(d.name.clone(), Some(bass));
                // Standaard-routering: elke balk krijgt zijn eigen divisie, zodat
                // inspelen meteen per divisie op de juiste balk landt (0.7.14).
                if let Some(l) = sc.layers.last_mut() { l.divisions = vec![d.name.clone()]; }
            }
        }
        if sc.layers.is_empty() {
            sc.add_layer("Balk 1".into(), Some(false));
        }
    }
    // Eerste laag standaard armed → gebruiker kan direct opnemen.
    sc.armed_layer = sc.layers.first().map(|l| l.id);
    state.notation_scores.write().insert(id, sc);
    // AppHandle-spiegel voor de MIDI-thread: eenmalig doorgeven.
    *state.notation_app_handle.write() = Some(app.clone());
    Ok(id)
}

/// Score-snapshot uitlezen (voor de UI: LayerBar + selectie-model).
#[tauri::command]
pub fn notation_get_score(state: State<AppState>, score_id: u32) -> Result<crate::notation::Score, String> {
    let scores = state.notation_scores.read();
    scores.get(&score_id).cloned().ok_or_else(|| format!("Score {} niet gevonden", score_id))
}

/// MusicXML voor het gerenderde beeld (zichtbare takes van alle lagen).
#[tauri::command]
pub fn notation_get_musicxml(state: State<AppState>, score_id: u32) -> Result<String, String> {
    let scores = state.notation_scores.read();
    let sc = scores.get(&score_id).ok_or_else(|| format!("Score {} niet gevonden", score_id))?;
    crate::notation::build_musicxml_from_score(sc)
}

/// Klavar-model voor het gerenderde beeld (0.7.70): dezelfde kwantisatie als
/// de MusicXML, maar polyfoon en met event-ID's. Een lege score geeft een
/// leeg model, geen fout.
#[tauri::command]
pub fn notation_get_klavar_model(state: State<AppState>, score_id: u32) -> Result<crate::klavar::KlavarModel, String> {
    let scores = state.notation_scores.read();
    let sc = scores.get(&score_id).ok_or_else(|| format!("Score {} niet gevonden", score_id))?;
    Ok(crate::klavar::klavar_model_from_score(sc))
}

/// Nieuwe laag toevoegen. Geeft de laag-ID terug.
#[tauri::command]
pub fn notation_add_layer(state: State<AppState>, score_id: u32, name: String, bass_clef: Option<bool>) -> Result<u32, String> {
    with_score_mut(&state, score_id, |sc| sc.add_layer(name, bass_clef))
}

/// Extra take onder een laag toevoegen (overdub). Geeft de nieuwe take-ID terug.
#[tauri::command]
pub fn notation_add_take(state: State<AppState>, score_id: u32, layer_id: u32) -> Result<u32, String> {
    with_score_mut(&state, score_id, |sc| sc.add_take(layer_id))?
        .ok_or_else(|| "Laag niet gevonden".into())
}

/// Zet of wis armed voor een laag (opname-doel). Slechts één laag tegelijk.
#[tauri::command]
pub fn notation_arm_layer(state: State<AppState>, score_id: u32, layer_id: Option<u32>) -> Result<(), String> {
    with_score_mut(&state, score_id, |sc| {
        sc.armed_layer = layer_id.filter(|id| sc.layers.iter().any(|l| l.id == *id));
    })
}

/// Zichtbaarheid van een take (overdub-vinkje).
#[tauri::command]
pub fn notation_set_take_visible(state: State<AppState>, score_id: u32, layer_id: u32, take_id: u32, visible: bool) -> Result<(), String> {
    with_score_mut(&state, score_id, |sc| {
        if let Some(l) = sc.layers.iter_mut().find(|l| l.id == layer_id) {
            if let Some(t) = l.takes.iter_mut().find(|t| t.id == take_id) {
                t.visible = visible;
                sc.bump_gen();
            }
        }
    })
}

/// Live-opname starten voor deze score: armed_score = score_id, starttijd
/// wordt door de MIDI-thread bij de eerste NoteOn gezet (geen count-in).
#[tauri::command]
pub fn notation_start_recording(state: State<AppState>, score_id: u32) -> Result<(), String> {
    // Verse open-notes + starttijd (die krijgt zijn waarde bij de eerste NoteOn).
    state.notation_open_notes.write().clear();
    *state.notation_start_time.write() = None;
    *state.notation_armed_score.write() = Some(score_id);
    Ok(())
}

/// Live-opname stoppen. Open notes worden op "nu" afgesloten (paniek-safe).
#[tauri::command]
pub fn notation_stop_recording(state: State<AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let handle = state.notation_app_handle.read().clone();
    let start = *state.notation_start_time.read();
    let armed = *state.notation_armed_score.read();
    if let (Some(handle), Some(start), Some(score_id)) = (handle, start, armed) {
        let end_us = std::time::Instant::now().saturating_duration_since(start).as_micros() as u64;
        // Alle openstaande NoteOns netjes afsluiten (voorkomt eeuwig-hangende
        // pedaalnoten in de notatie).
        let open: Vec<((u32, u32, u32, u8, u8), u64)> = state.notation_open_notes.write().drain().collect();
        let mut scores = state.notation_scores.write();
        for ((sid, lid, tid, ch, note), start_us) in open {
            if sid != score_id { continue; }
            if let Some(sc) = scores.get_mut(&sid) {
                let ev_id = sc.new_event_id();
                if let Some(layer) = sc.layers.iter_mut().find(|l| l.id == lid) {
                    let stem = layer.active_voice;
                    if let Some(take) = layer.takes.iter_mut().find(|t| t.id == tid) {
                        let end_us = end_us.max(start_us + 20_000);
                        take.events.push(crate::notation::LayerEv {
                            id: ev_id, midi: note, start_us, end_us,
                            channel: ch, locked: false, voice: stem, lyrics: Vec::new(), articulations: Vec::new(), spelling: None, hand: None,
                        });
                        let _ = handle.emit("jm-orgue:notation:note-added", serde_json::json!({
                            "score": sid, "layer": lid, "take": tid,
                            "id": ev_id, "midi": note, "channel": ch,
                            "start_us": start_us, "end_us": end_us,
                        }));
                    }
                }
                sc.bump_gen();
            }
        }
    }
    *state.notation_armed_score.write() = None;
    Ok(())
}

/// Bewerk-commando's toepassen (Delete/Transpose/…); geeft de nieuwe generation
/// terug zodat de UI weet dat regenereren nodig is.
#[tauri::command]
pub fn notation_delete_events(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>) -> Result<u64, String> {
    let events_to_delete = with_score_mut(&state, score_id, |sc| {
        // Verzamel (layer, take, LayerEv) voor het commando.
        let mut out = Vec::new();
        for id in &event_ids {
            if let Some((li, ti, ei)) = sc.locate(*id) {
                let l_id = sc.layers[li].id;
                let t_id = sc.layers[li].takes[ti].id;
                out.push((l_id, t_id, sc.layers[li].takes[ti].events[ei].clone()));
            }
        }
        out
    })?;
    if events_to_delete.is_empty() { return Err("Geen geldige notatie-events geselecteerd".into()); }
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::DeleteEvents { events: events_to_delete };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

#[tauri::command]
pub fn notation_transpose(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>, semitones: i8) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::Transpose { ids: event_ids, semitones };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Duur van geselecteerde noten wijzigen (halveren/verdubbelen/punt): de UI
/// rekent per event het nieuwe absolute eind (µs) uit en stuurt (id, end_us).
/// De backend zet het via SetEnds (exacte undo). Render kwantiseert de nieuwe
/// duur naar het raster.
#[tauri::command]
pub fn notation_set_durations(state: State<AppState>, app: tauri::AppHandle, score_id: u32, ends: Vec<(u64, u64)>) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::SetEnds { items: ends };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Eén te plakken noot (absolute tijden al door de UI berekend: cursor-relatief
/// en op het doelbalk-raster gesnapt).
#[derive(serde::Deserialize)]
pub struct PasteNote {
    pub midi: u8,
    pub start_us: u64,
    pub end_us: u64,
    #[serde(default)]
    pub channel: u8,
    /// Hand in klavar (0.7.70), zodat plakken de per-noot-hand niet verliest.
    #[serde(default)]
    pub hand: Option<crate::notation::KlavarHand>,
    /// Stem (0.7.86); 0 = de actieve stem van de doelbalk.
    #[serde(default)]
    pub voice: u8,
    /// Liedtekst (0.7.88), zodat plakken de lettergrepen niet verliest.
    #[serde(default)]
    pub lyrics: Vec<crate::notation::Lyric>,
    /// Tekens (0.7.89): articulaties en spelling gaan mee.
    #[serde(default)]
    pub articulations: Vec<crate::notation::Articulation>,
    #[serde(default)]
    pub spelling: Option<crate::notation::Spelling>,
}

/// Plak noten in een laag (armed take, of de eerste zichtbare take). De backend
/// kent verse id's toe en voegt ze via InsertEvents in (undo = verwijderen).
#[tauri::command]
pub fn notation_paste(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layer_id: u32, notes: Vec<PasteNote>) -> Result<u64, String> {
    if notes.is_empty() { return Err("Klembord is leeg".into()); }
    let gen = with_score_mut(&state, score_id, |sc| {
        // Doeltake bepalen: armed take, anders de eerste zichtbare, anders de eerste.
        let take_id = sc.layers.iter().find(|l| l.id == layer_id).and_then(|l| {
            l.armed_take
                .or_else(|| l.takes.iter().find(|t| t.visible).map(|t| t.id))
                .or_else(|| l.takes.first().map(|t| t.id))
        });
        let take_id = match take_id { Some(t) => t, None => return sc.generation };
        let stem = sc.layers.iter().find(|l| l.id == layer_id).map(|l| l.active_voice).unwrap_or(1);
        let mut events = Vec::with_capacity(notes.len());
        for n in notes.iter() {
            let id = sc.new_event_id();
            let start_us = n.start_us;
            let end_us = n.end_us.max(start_us + 1000);
            // Plakken behoudt de stem van de bron; zonder stem de actieve stem.
            let voice = if n.voice >= 1 { n.voice.min(4) } else { stem };
            events.push((layer_id, take_id, crate::notation::LayerEv {
                id, midi: n.midi, start_us, end_us, channel: n.channel, locked: true, voice, hand: n.hand,
                lyrics: n.lyrics.clone(), articulations: n.articulations.clone(), spelling: n.spelling,
            }));
        }
        let cmd = crate::notation::EditCommand::InsertEvents { events };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

#[tauri::command]
pub fn notation_set_tolerance(state: State<AppState>, app: tauri::AppHandle, score_id: u32, tolerance_pct: u8) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::SetTolerance { old: sc.tolerance_pct, new: tolerance_pct };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

#[tauri::command]
pub fn notation_set_bpm(state: State<AppState>, app: tauri::AppHandle, score_id: u32, bpm: f64) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::SetBpm { old: sc.bpm, new: bpm.max(20.0).min(300.0) };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

#[tauri::command]
pub fn notation_set_key(state: State<AppState>, app: tauri::AppHandle, score_id: u32, key_fifths: i8) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::SetKey { old: sc.key_fifths, new: key_fifths };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Hand en splitspunt van een balk in klavar (0.7.70). JS: {scoreId, layerId,
/// hand: "right"|"left"|"pedal"|null, splitMidi}. Gaat via EditCommand (undo).
#[tauri::command]
pub fn notation_set_layer_hand(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layer_id: u32, hand: Option<crate::notation::KlavarHand>, split_midi: Option<u8>) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::SetLayerHand { layer: layer_id, new: (hand, split_midi) };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Hand per noot in klavar (0.7.70): JS {scoreId, eventIds, hand}; hand null
/// = terug naar de balkregel. Gaat via EditCommand (undo).
#[tauri::command]
pub fn notation_set_hands(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>, hand: Option<crate::notation::KlavarHand>) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::SetHands { items: event_ids.iter().map(|&id| (id, hand)).collect() };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Eén balk-specificatie uit de wizard van het notatievenster.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct LayerSpecDto {
    pub name: String,
    pub bass_clef: bool,
    #[serde(default)]
    pub divisions: Vec<String>,
    /// Hand in klavar (0.7.70); None = standaardregel.
    #[serde(default)]
    pub klavar_hand: Option<crate::notation::KlavarHand>,
    #[serde(default)]
    pub klavar_split: Option<u8>,
    /// Rechtstreeks MIDI-kanaal van de balk (0.9.22, 0-15).
    #[serde(default)]
    pub midi_channel: Option<u8>,
}

/// Wizard: vervang de balkindeling van een nog lege score (aantal balken,
/// naam, sleutel, divisie-routering). Alleen toegestaan zolang er geen noten
/// zijn — daarna zou vervangen werk weggooien; wijzigingen gaan dan via
/// notation_set_layer_divisions / notation_add_layer.
#[tauri::command]
pub fn notation_configure_layers(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layers: Vec<LayerSpecDto>) -> Result<u64, String> {
    if layers.is_empty() { return Err("Minstens één balk is nodig".into()); }
    let gen = with_score_mut(&state, score_id, |sc| {
        let has_events = sc.layers.iter().any(|l| l.takes.iter().any(|t| !t.events.is_empty()));
        if has_events { return Err("De balkindeling kan alleen gewijzigd worden zolang de partituur leeg is".to_string()); }
        sc.layers.clear();
        for spec in layers {
            sc.add_layer(spec.name, Some(spec.bass_clef));
            if let Some(l) = sc.layers.last_mut() {
                l.divisions = spec.divisions;
                l.klavar_hand = spec.klavar_hand;
                l.klavar_split = spec.klavar_split;
                l.midi_channel = spec.midi_channel;
            }
        }
        sc.armed_layer = sc.layers.first().map(|l| l.id);
        Ok(sc.generation)
    })??;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Divisie-routering van één balk wijzigen (LayerBar-chips). Geen undo, maar
/// sinds 0.7.71 wél een generation-bump + score-changed: de pedaalbalk en de
/// legenda van klavar hangen van de routering af.
#[tauri::command]
pub fn notation_set_layer_divisions(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layer_id: u32, divisions: Vec<String>) -> Result<(), String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let mut veranderd = false;
        if let Some(l) = sc.layers.iter_mut().find(|l| l.id == layer_id) {
            l.divisions = divisions;
            veranderd = true;
        }
        if veranderd { sc.bump_gen(); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(())
}

/// MIDI-kanaal van één balk zetten of wissen (0.9.22). None = geen eigen
/// kanaal; de balk vangt dan weer via de divisies of als armed laag.
#[tauri::command]
pub fn notation_set_layer_midi_channel(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layer_id: u32, channel: Option<u8>) -> Result<(), String> {
    if let Some(c) = channel { if c > 15 { return Err("MIDI-kanaal moet 1-16 zijn".into()); } }
    let gen = with_score_mut(&state, score_id, |sc| {
        if let Some(l) = sc.layers.iter_mut().find(|l| l.id == layer_id) {
            l.midi_channel = channel;
            sc.bump_gen();
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(())
}

/// Inleerknop per balk (0.9.22): wacht op één toetsaanslag en geeft het
/// kanaal terug (0-15). Raakt de divisie-mapping niet aan; de UI zet het
/// kanaal daarna met notation_set_layer_midi_channel.
/// Wacht buiten de vensterthread: synchroon stonden alle vensters stil tot de toets of de time-out.
#[tauri::command]
pub async fn notation_learn_midi_channel(state: State<'_, AppState>) -> Result<Option<u8>, String> {
    Ok(learn_keyboard_note(state).await?.map(|(ch, _note)| ch))
}

/// Selectie in de tijd verschuiven (µs, mag negatief; klemt op 0). De UI stuurt
/// een raster-gesnapte delta (Shift+←/→ of slepen); via SetTimes → exacte undo.
#[tauri::command]
pub fn notation_shift_events(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>, delta_us: i64) -> Result<u64, String> {
    if event_ids.is_empty() || delta_us == 0 { return Err("Niets te verschuiven".into()); }
    let gen = with_score_mut(&state, score_id, |sc| {
        let mut items: Vec<(u64, u64, u64)> = Vec::new();
        for id in &event_ids {
            if let Some((li, ti, ei)) = sc.locate(*id) {
                let ev = &sc.layers[li].takes[ti].events[ei];
                let start = (ev.start_us as i64 + delta_us).max(0) as u64;
                let end = (ev.end_us as i64 + delta_us).max(1000) as u64;
                items.push((*id, start, end));
            }
        }
        let cmd = crate::notation::EditCommand::SetTimes { items };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Maatsoort (x/4) van een live-score wijzigen — met undo, zoals bpm/toonsoort.
#[tauri::command]
pub fn notation_set_meter(state: State<AppState>, app: tauri::AppHandle, score_id: u32, beats_per_bar: u8, beat_unit: Option<u8>) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let unit = beat_unit.unwrap_or(sc.beat_unit);
        let cmd = crate::notation::EditCommand::SetMeter { old: (sc.beats_per_bar, sc.beat_unit), new: (beats_per_bar, unit) };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Toongeslacht van een live-score (0.7.72): mineur geeft in klavar een ruit
/// om de grondtoon en `<mode>minor</mode>` in de MusicXML. Via EditCommand (undo).
#[tauri::command]
pub fn notation_set_mode(state: State<AppState>, app: tauri::AppHandle, score_id: u32, minor: bool) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::SetMode { old: sc.minor, new: minor };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Sla een tekstbestand op dat de frontend heeft opgebouwd (0.7.72: de
/// klavar-tekening als SVG). Doel gekozen via de save-dialoog.
#[tauri::command]
pub fn save_text_file(path: String, text: String) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&path, text.as_bytes()).map_err(|e| format!("Kan niet schrijven: {}", e))?;
    info!("Tekstbestand opgeslagen naar {}", path);
    Ok(())
}

/// Titel van een live-score (boven de partituur + bestandsnaam-suggestie);
/// sinds 0.7.83 een omweg via `notation_set_header` (undo-stap).
#[tauri::command]
pub fn notation_set_title(state: State<AppState>, app: tauri::AppHandle, score_id: u32, title: String) -> Result<u64, String> {
    let (composer, subtitle) = {
        let scores = state.notation_scores.read();
        let sc = scores.get(&score_id).ok_or_else(|| format!("Score {} niet gevonden", score_id))?;
        (sc.composer.clone(), sc.subtitle.clone())
    };
    notation_set_header(state, app, score_id, title, composer, subtitle)
}

/// Kop van het stuk (0.7.83): titel, componist, ondertitel — één undo-stap.
#[tauri::command]
pub fn notation_set_header(state: State<AppState>, app: tauri::AppHandle, score_id: u32, title: String, composer: String, subtitle: String) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::SetHeader {
            old: (sc.title.clone(), sc.composer.clone(), sc.subtitle.clone()),
            new: (title.trim().to_string(), composer.trim().to_string(), subtitle.trim().to_string()),
        };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Raster van een live-score (0.7.83, wizard "Stuk…"): rastereenheden per
/// kwart (1, 2, 4, 8). Geen undo-stap, wel een nieuwe generation.
#[tauri::command]
pub fn notation_set_quantize(state: State<AppState>, app: tauri::AppHandle, score_id: u32, quantize: u8) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let q = quantize.clamp(1, 8);
        if sc.quantize != q { sc.quantize = q; sc.bump_gen(); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Minimaal aantal maten op het blad (0.7.83). Geen undo-stap: de UI roept
/// dit aan zodra de invoercursor voorbij de laatste maat komt, en de wizard.
#[tauri::command]
pub fn notation_set_min_measures(state: State<AppState>, app: tauri::AppHandle, score_id: u32, min_measures: u32) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let n = min_measures.min(crate::notation::MAX_MIN_MEASURES);
        if sc.min_measures != n { sc.min_measures = n; sc.bump_gen(); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Balk hernoemen (0.7.83), met undo.
#[tauri::command]
pub fn notation_rename_layer(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layer_id: u32, name: String) -> Result<u64, String> {
    if name.trim().is_empty() { return Err("De naam van een balk mag niet leeg zijn".into()); }
    let gen = with_score_mut(&state, score_id, |sc| {
        let old = sc.layers.iter().find(|l| l.id == layer_id).map(|l| l.name.clone()).unwrap_or_default();
        let cmd = crate::notation::EditCommand::SetLayerName { layer: layer_id, old, new: name };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Balk verwijderen (0.7.83) via de bestaande `EditCommand::RemoveLayer`:
/// undo zet de balk met al zijn takes terug. De laatste balk blijft staan.
#[tauri::command]
pub fn notation_remove_layer(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layer_id: u32) -> Result<u64, String> {
    // Tijdens een opname houdt de MIDI-thread open noten vast op (laag, take);
    // een verdwenen laag zou die noten stil laten vallen. De UI stopt de
    // opname eerst; dit is het vangnet.
    if *state.notation_armed_score.read() == Some(score_id) {
        return Err("Stop eerst de opname voordat u een balk verwijdert".into());
    }
    let gen = with_score_mut(&state, score_id, |sc| {
        if sc.layers.len() <= 1 { return Err("Minstens één balk is nodig".to_string()); }
        let Some(pos) = sc.layers.iter().position(|l| l.id == layer_id) else { return Err("Balk niet gevonden".to_string()); };
        let snapshot = sc.layers[pos].clone();
        let cmd = crate::notation::EditCommand::RemoveLayer { snapshot, position: pos };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        Ok(sc.generation)
    })??;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Balk omhoog/omlaag in de volgorde (0.7.83): `delta` −1 of +1, met undo.
#[tauri::command]
pub fn notation_move_layer(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layer_id: u32, delta: i32) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let Some(from) = sc.layers.iter().position(|l| l.id == layer_id) else { return Err("Balk niet gevonden".to_string()); };
        let to = (from as i64 + delta as i64).clamp(0, sc.layers.len() as i64 - 1) as usize;
        let cmd = crate::notation::EditCommand::MoveLayer { from, to };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        Ok(sc.generation)
    })??;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Partituur opslaan als .jmscore (0.7.84), met de weergavevoorkeuren.
#[tauri::command]
pub fn notation_save_project(state: State<AppState>, score_id: u32, path: String, ui: crate::notation_file::UiPrefs) -> Result<u64, String> {
    // Kloon onder de lock, schrijf erbuiten: de MIDI-thread neemt dezelfde
    // lock per noot tijdens een opname en mag niet op de schijf wachten.
    let sc = {
        let scores = state.notation_scores.read();
        scores.get(&score_id).cloned().ok_or_else(|| format!("Score {} niet gevonden", score_id))?
    };
    crate::notation_file::save(&sc, &ui, std::path::Path::new(&path))?;
    info!("Partituur opgeslagen naar {}", path);
    // De generation van wat er op schijf staat: de UI rekent daarmee "vuil".
    Ok(sc.generation)
}

/// MusicXML of .mxl openen als nieuw stuk (0.7.90): (score-id, waarschuwingen).
/// Het oude stuk sluit de UI zelf, net als bij Openen.
#[tauri::command]
pub fn notation_import_musicxml(state: State<AppState>, app: tauri::AppHandle, path: String) -> Result<(u32, Vec<String>), String> {
    let r = crate::musicxml_in::read_musicxml_path(std::path::Path::new(&path))?;
    let id = {
        let mut next = state.notation_next_id.write();
        let id = *next;
        *next = next.saturating_add(1);
        id
    };
    let mut sc = r.score;
    sc.id = id;
    state.notation_scores.write().insert(id, sc);
    *state.notation_app_handle.write() = Some(app.clone());
    info!("MusicXML geopend uit {} ({} waarschuwingen)", path, r.warnings.len());
    Ok((id, r.warnings))
}

/// Partituur openen (0.7.84): nieuwe score in het geheugen; geeft
/// (score-id, weergavevoorkeuren). Het oude stuk sluit de UI zelf.
#[tauri::command]
pub fn notation_load_project(state: State<AppState>, app: tauri::AppHandle, path: String) -> Result<(u32, crate::notation_file::UiPrefs), String> {
    let (mut sc, ui) = crate::notation_file::load(std::path::Path::new(&path))?;
    let id = {
        let mut next = state.notation_next_id.write();
        let id = *next;
        *next = next.saturating_add(1);
        id
    };
    sc.id = id;
    state.notation_scores.write().insert(id, sc);
    *state.notation_app_handle.write() = Some(app.clone());
    info!("Partituur geopend uit {}", path);
    Ok((id, ui))
}

/// Reservekopie van een stuk (0.7.84): `<app-data>/notatie/autosave-<id>.jmscore`.
#[tauri::command]
pub fn notation_autosave(state: State<AppState>, score_id: u32, ui: crate::notation_file::UiPrefs) -> Result<String, String> {
    let pad = crate::notation_file::autosave_pad(&state.app_data_dir, score_id);
    let sc = {
        let scores = state.notation_scores.read();
        scores.get(&score_id).cloned().ok_or_else(|| format!("Score {} niet gevonden", score_id))?
    };
    crate::notation_file::save(&sc, &ui, &pad)?;
    Ok(pad.to_string_lossy().to_string())
}

/// Gevonden reservekopieën, nieuwste eerst (0.7.84).
#[tauri::command]
pub fn notation_list_autosaves(state: State<AppState>) -> Vec<crate::notation_file::AutosaveInfo> {
    crate::notation_file::list_autosaves(&state.app_data_dir)
}

/// Reservekopie verwijderen (0.7.84): op score-id of op pad, maar alleen
/// binnen onze eigen map. Een al verdwenen bestand is geen fout.
#[tauri::command]
pub fn notation_delete_autosave(state: State<AppState>, score_id: Option<u32>, path: Option<String>) -> Result<(), String> {
    let pad = match (score_id, path) {
        (Some(id), _) => crate::notation_file::autosave_pad(&state.app_data_dir, id),
        (None, Some(p)) => std::path::PathBuf::from(p),
        _ => return Err("Geen reservekopie opgegeven".into()),
    };
    if !crate::notation_file::is_autosave_pad(&state.app_data_dir, &pad) {
        return Err("Geen reservekopie van JM-Orgue".into());
    }
    match std::fs::remove_file(&pad) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Verwijderen mislukt ({}): {}", pad.display(), e)),
    }
}

/// Bestaan deze bestanden nog? (recent-lijst van het notatievenster, 0.7.84)
#[tauri::command]
pub fn paths_exist(paths: Vec<String>) -> Vec<bool> {
    paths.iter().map(|p| std::path::Path::new(p).is_file()).collect()
}

/// Notatie voor het scherm (0.7.86): MusicXML met stemkleuren plus de
/// notemap (part, maat, stem, positie, toon → event-id) waarmee het venster
/// elke OSMD-noot exact aan zijn event koppelt. `dim_other`: andere stemmen
/// dan de actieve lichtgrijs. De export (`notation_get_musicxml`) blijft kleurloos.
#[derive(serde::Serialize)]
pub struct NotationDto {
    pub xml: String,
    pub notemap: Vec<crate::notation::NoteRef>,
    /// Effectief raster (eenheden per kwart) waarin `NoteRef.pos` staat — bij
    /// /8 minstens 2, dus niet altijd gelijk aan `Score.quantize`.
    pub q: u8,
}

#[tauri::command]
pub fn notation_get_notation(state: State<AppState>, score_id: u32, dim_other: Option<bool>) -> Result<NotationDto, String> {
    let scores = state.notation_scores.read();
    let sc = scores.get(&score_id).ok_or_else(|| format!("Score {} niet gevonden", score_id))?;
    let (xml, notemap) = crate::notation::build_notation_from_score(sc, dim_other.unwrap_or(false))?;
    let (q, _) = crate::notation::raster_en_maatlengte(sc.quantize, sc.beats_per_bar, sc.beat_unit);
    Ok(NotationDto { xml, notemap, q: q as u8 })
}

/// Stem van geselecteerde noten (0.7.86), met undo.
#[tauri::command]
pub fn notation_set_voice(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>, voice: u8) -> Result<u64, String> {
    if !(1..=4).contains(&voice) { return Err("Stem moet 1 tot 4 zijn".into()); }
    let gen = with_score_mut(&state, score_id, |sc| {
        let cmd = crate::notation::EditCommand::SetVoice { items: event_ids.iter().map(|&id| (id, voice)).collect() };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Actieve stem van een balk (0.7.86): doel van opname, stapinvoer, klik en
/// plakken. Geen undo-stap en geen nieuwe generation (UI-toestand die wel
/// in het bestand meegaat).
#[tauri::command]
pub fn notation_set_active_voice(state: State<AppState>, score_id: u32, layer_id: u32, voice: u8) -> Result<(), String> {
    if !(1..=4).contains(&voice) { return Err("Stem moet 1 tot 4 zijn".into()); }
    with_score_mut(&state, score_id, |sc| {
        if let Some(l) = sc.layers.iter_mut().find(|l| l.id == layer_id) { l.active_voice = voice; }
    })
}

/// "Akkoord splitsen in stemmen" (0.7.86): per inzet de hoogste noot naar
/// stem 1, de rest naar stem 2 — één undo-stap.
#[tauri::command]
pub fn notation_split_chord_to_voices(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>) -> Result<u64, String> {
    if event_ids.is_empty() { return Err("Niets geselecteerd".into()); }
    let gen = with_score_mut(&state, score_id, |sc| {
        let mut noten: Vec<(u64, u8, u64)> = Vec::new();
        for &id in &event_ids {
            if let Some((li, ti, ei)) = sc.locate(id) {
                let e = &sc.layers[li].takes[ti].events[ei];
                noten.push((e.id, e.midi, e.start_us));
            }
        }
        // Hetzelfde akkoordvenster als het blad: effectief raster en de schuif.
        let (q_eff, _) = crate::notation::raster_en_maatlengte(sc.quantize, sc.beats_per_bar, sc.beat_unit);
        let bpm = if sc.bpm.is_finite() && sc.bpm >= 20.0 && sc.bpm <= 300.0 { sc.bpm } else { 90.0 };
        let venster_us = (crate::notation::akkoord_venster_sec(bpm, q_eff / crate::notation::FIJN, sc.tolerance_pct) * 1_000_000.0).round() as u64;
        let items = crate::notation::verdeel_akkoord_in_stemmen(&noten, venster_us);
        let cmd = crate::notation::EditCommand::SetVoice { items };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Liedtekst van één noot en strofe (0.7.88); lege tekst zonder melisma = weg.
#[tauri::command]
pub fn notation_set_lyric(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_id: u64, number: u8, text: Option<String>, syllabic: Option<crate::notation::Syllabic>, extend: Option<bool>) -> Result<u64, String> {
    let number = number.clamp(1, 3);
    let gen = with_score_mut(&state, score_id, |sc| {
        let tekst = text.unwrap_or_default().trim().to_string();
        let nieuw = if tekst.is_empty() && !extend.unwrap_or(false) { None } else {
            Some(crate::notation::Lyric { number, text: tekst, syllabic: syllabic.unwrap_or_default(), extend: extend.unwrap_or(false) })
        };
        let cmd = crate::notation::EditCommand::SetLyric { id: event_id, number, old: None, new: nieuw };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Aanwijzing toevoegen (0.7.88); geeft het id terug.
#[tauri::command]
pub fn notation_add_text(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layer_id: u32, start_us: u64, kind: crate::notation::TextKind, text: String, placement: crate::notation::Placement) -> Result<u64, String> {
    let tekst = text.trim().to_string();
    if tekst.is_empty() { return Err("De tekst is leeg".into()); }
    let (gen, id) = with_score_mut(&state, score_id, |sc| {
        if !sc.layers.iter().any(|l| l.id == layer_id) { return Err("Balk niet gevonden".to_string()); }
        let id = sc.new_text_id();
        let mark = crate::notation::TextMark { id, layer_id, start_us, kind, text: tekst, placement };
        let cmd = crate::notation::EditCommand::AddText { mark };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        Ok((sc.generation, id))
    })??;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(id)
}

/// Aanwijzing wijzigen (0.7.88): tekst, soort, plaats en/of tijdstip.
#[tauri::command]
pub fn notation_edit_text(state: State<AppState>, app: tauri::AppHandle, score_id: u32, id: u64, text: Option<String>, kind: Option<crate::notation::TextKind>, placement: Option<crate::notation::Placement>, start_us: Option<u64>) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let Some(oud) = sc.texts.iter().find(|t| t.id == id).cloned() else { return Err("Aanwijzing niet gevonden".to_string()); };
        let mut nieuw = oud.clone();
        if let Some(t) = text { let t = t.trim().to_string(); if t.is_empty() { return Err("De tekst is leeg".to_string()); } nieuw.text = t; }
        if let Some(k) = kind { nieuw.kind = k; }
        if let Some(p) = placement { nieuw.placement = p; }
        if let Some(s) = start_us { nieuw.start_us = s; }
        let cmd = crate::notation::EditCommand::EditText { id, old: oud, new: nieuw };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        Ok(sc.generation)
    })??;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Aanwijzing verwijderen (0.7.88), met undo.
#[tauri::command]
pub fn notation_remove_text(state: State<AppState>, app: tauri::AppHandle, score_id: u32, id: u64) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let Some(mark) = sc.texts.iter().find(|t| t.id == id).cloned() else { return Err("Aanwijzing niet gevonden".to_string()); };
        let cmd = crate::notation::EditCommand::RemoveText { mark };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        Ok(sc.generation)
    })??;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Getrokken registers per divisie (0.7.88): voor de registratie-aanwijzing
/// "Hw: Prestant 8', Octaaf 4'". Alleen divisies met getrokken registers.
/// Articulatie aan/uit op noten (0.7.89): hebben ze hem allemaal, dan gaat
/// hij eraf, anders komt hij erbij.
#[tauri::command]
pub fn notation_toggle_articulation(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>, articulation: crate::notation::Articulation) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let mut huidige: Vec<(u64, Vec<crate::notation::Articulation>)> = Vec::new();
        for id in &event_ids {
            if let Some((li, ti, ei)) = sc.locate(*id) { huidige.push((*id, sc.layers[li].takes[ti].events[ei].articulations.clone())); }
        }
        if huidige.is_empty() { return sc.generation; }
        let allemaal = huidige.iter().all(|(_, a)| a.contains(&articulation));
        let items: Vec<(u64, Vec<crate::notation::Articulation>)> = huidige.into_iter().map(|(id, mut a)| {
            if allemaal { a.retain(|x| *x != articulation); } else if !a.contains(&articulation) { a.push(articulation); }
            (id, a)
        }).collect();
        let cmd = crate::notation::EditCommand::SetArticulations { items };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Enharmonisch omspellen (0.7.89): kruis ↔ mol (E ↔ Fes enz.); na de ronde
/// weer de spelling van de toonsoort.
#[tauri::command]
pub fn notation_toggle_spelling(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let key = sc.key_fifths;
        let mut items: Vec<(u64, Option<crate::notation::Spelling>)> = Vec::new();
        for id in &event_ids {
            if let Some((li, ti, ei)) = sc.locate(*id) {
                let ev = &sc.layers[li].takes[ti].events[ei];
                items.push((*id, crate::notation::enharmonisch_wissel(ev.midi, key, ev.spelling)));
            }
        }
        let cmd = crate::notation::EditCommand::SetSpelling { items };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Boog, haarspeld of octavering over de gegeven noten (0.7.89): van de
/// hoogste noot op de eerste inzet tot de hoogste op de laatste, op dezelfde
/// balk. Bestaat precies die al, dan gaat hij weg.
#[tauri::command]
pub fn notation_toggle_span(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>, kind: crate::notation::SpanKind) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        // (start, id, laag, midi, stem)
        let mut noten: Vec<(u64, u64, u32, u8, u8)> = Vec::new();
        for id in &event_ids {
            if let Some((li, ti, ei)) = sc.locate(*id) {
                let e = &sc.layers[li].takes[ti].events[ei];
                noten.push((e.start_us, e.id, sc.layers[li].id, e.midi, e.voice.clamp(1, 4)));
            }
        }
        noten.sort();
        noten.dedup_by_key(|n| n.1);
        if noten.len() < 2 { return Err("Selecteer minstens twee noten".to_string()); }
        let laag = noten[0].2;
        if noten.iter().any(|n| n.2 != laag) { return Err("De noten moeten op dezelfde balk staan".to_string()); }
        let stem = noten[0].4;
        if noten.iter().any(|n| n.4 != stem) { return Err("De noten moeten in dezelfde stem staan".to_string()); }
        let eerste = noten[0].0;
        let laatste = noten[noten.len() - 1].0;
        if eerste == laatste { return Err("Selecteer noten op twee verschillende inzetten".to_string()); }
        let from = noten.iter().filter(|n| n.0 == eerste).max_by_key(|n| n.3).map(|n| n.1).unwrap_or(0);
        let to = noten.iter().filter(|n| n.0 == laatste).max_by_key(|n| n.3).map(|n| n.1).unwrap_or(0);
        let bestaand = sc.spans.iter().find(|s| s.kind == kind && s.from_event == from && s.to_event == to).cloned();
        let cmd = match bestaand {
            Some(span) => crate::notation::EditCommand::RemoveSpan { span },
            None => {
                let id = sc.new_span_id();
                crate::notation::EditCommand::AddSpan { span: crate::notation::Span { id, layer_id: laag, kind, from_event: from, to_event: to } }
            }
        };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        Ok(sc.generation)
    })??;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Alle bogen, haarspelden en octaveringen aan de gegeven noten weg (0.7.89).
#[tauri::command]
pub fn notation_remove_spans(state: State<AppState>, app: tauri::AppHandle, score_id: u32, event_ids: Vec<u64>) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        let set: std::collections::HashSet<u64> = event_ids.iter().copied().collect();
        let weg: Vec<crate::notation::Span> = sc.spans.iter().filter(|s| set.contains(&s.from_event) || set.contains(&s.to_event)).cloned().collect();
        if weg.is_empty() { return sc.generation; }
        let cmd = crate::notation::EditCommand::Batch { cmds: weg.into_iter().map(|span| crate::notation::EditCommand::RemoveSpan { span }).collect() };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Maatteken aan/uit op een maat (0.7.89): repeat_start, repeat_end, double,
/// final, ending1, ending2.
#[tauri::command]
pub fn notation_toggle_bar(state: State<AppState>, app: tauri::AppHandle, score_id: u32, measure: u32, wat: String) -> Result<u64, String> {
    use crate::notation::{BarAttr, BarStyle};
    let gen = with_score_mut(&state, score_id, |sc| {
        let huidig = sc.bars.iter().find(|b| b.measure == measure).cloned();
        let mut b = huidig.clone().unwrap_or(BarAttr { measure, left: None, right: None, ending: None });
        fn zet(slot: &mut Option<BarStyle>, stijl: BarStyle) { *slot = if *slot == Some(stijl) { None } else { Some(stijl) }; }
        match wat.as_str() {
            "repeat_start" => zet(&mut b.left, BarStyle::RepeatStart),
            "repeat_end" => zet(&mut b.right, BarStyle::RepeatEnd),
            "double" => zet(&mut b.right, BarStyle::Double),
            "final" => zet(&mut b.right, BarStyle::Final),
            "ending1" => b.ending = if b.ending == Some(1) { None } else { Some(1) },
            "ending2" => b.ending = if b.ending == Some(2) { None } else { Some(2) },
            _ => return Err(format!("Onbekend maatteken: {}", wat)),
        }
        let cmd = crate::notation::EditCommand::SetBar { measure, new: Some(b) };
        if let Some(inv) = cmd.apply(sc) { sc.push_undo(inv); }
        Ok(sc.generation)
    })??;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

#[tauri::command]
pub fn get_drawn_stop_names(state: State<AppState>) -> Vec<(String, Vec<String>)> {
    let organ = state.loaded_organ_info.read();
    let drawn = state.drawn_stops.read();
    let mut uit: Vec<(String, Vec<String>)> = Vec::new();
    if let Some(ref o) = *organ {
        for d in &o.divisions {
            let namen: Vec<String> = d.stops.iter().filter(|s| drawn.contains(&s.id)).map(|s| s.name.clone()).collect();
            if !namen.is_empty() { uit.push((d.name.clone(), namen)); }
        }
    }
    uit
}

/// Stuk sluiten (0.7.83): weg uit het geheugen; een lopende opname of
/// stapinvoer op dít stuk stopt mee (open noten vervallen).
#[tauri::command]
pub fn notation_close_score(state: State<AppState>, score_id: u32) -> Result<(), String> {
    {
        let mut armed = state.notation_armed_score.write();
        if *armed == Some(score_id) {
            *armed = None;
            state.notation_open_notes.write().retain(|(sid, ..), _| *sid != score_id);
        }
    }
    {
        let mut step = state.notation_step_input.write();
        if *step == Some(score_id) { *step = None; }
    }
    let verwijderd = state.notation_scores.write().remove(&score_id).is_some();
    if verwijderd { Ok(()) } else { Err(format!("Score {} niet gevonden", score_id)) }
}

/// "Opslaan als MIDI…": exporteer de zichtbare takes als .mid-bestand.
#[tauri::command]
pub fn notation_export_midi(state: State<AppState>, score_id: u32, path: String) -> Result<(), String> {
    let bytes = {
        let scores = state.notation_scores.read();
        let sc = scores.get(&score_id).ok_or_else(|| format!("Score {} niet gevonden", score_id))?;
        // Kanaal 0 (stapinvoer/klik) → ingeleerd kanaal van de eerste divisie van de laag (0.7.82).
        let maps = state.midi_mappings.read().clone();
        let kanaal = |laag: &crate::notation::Layer| -> Option<u8> {
            // 0.9.22: eigen kanaal van de balk gaat voor.
            laag.midi_channel.or_else(|| laag.divisions.iter().find_map(|d| maps.iter().find(|m| &m.division == d).and_then(|m| m.channel)))
        };
        crate::notation::score_to_smf_bytes(sc, &kanaal)?
    };
    std::fs::write(&path, bytes).map_err(|e| format!("MIDI-bestand opslaan mislukt: {}", e))
}

/// Stapinvoer aan/uit voor een score. Met stapinvoer aan stuurt de midi-thread
/// step-note-events naar het notatievenster (de toets klinkt gewoon mee);
/// het venster plaatst de noot op de invoercursor. Live-opname gaat altijd vóór.
#[tauri::command]
pub fn notation_set_step_input(state: State<AppState>, score_id: u32, enabled: bool) -> Result<(), String> {
    *state.notation_step_input.write() = if enabled { Some(score_id) } else { None };
    Ok(())
}

/// Stapinvoer/muisplaatsing: voeg één noot of akkoord toe op een absolute tijd
/// met een expliciete duur (beide µs). Gaat via InsertEvents → undo werkt.
/// Geeft (generation, nieuwe event-ids) terug zodat de stapinvoer de zojuist
/// geplaatste noot kan alteren (↑/↓ = kruis/mol, MuseScore-conventie).
#[tauri::command]
pub fn notation_insert_notes(state: State<AppState>, app: tauri::AppHandle, score_id: u32, layer_id: u32, notes: Vec<u8>, start_us: u64, dur_us: u64) -> Result<(u64, Vec<u64>), String> {
    if notes.is_empty() { return Err("Geen noten om in te voegen".into()); }
    let (gen, ids) = with_score_mut(&state, score_id, |sc| {
        let take_id = sc.layers.iter().find(|l| l.id == layer_id).and_then(|l| {
            l.armed_take
                .or_else(|| l.takes.iter().find(|t| t.visible).map(|t| t.id))
                .or_else(|| l.takes.first().map(|t| t.id))
        });
        let take_id = match take_id { Some(t) => t, None => return (sc.generation, Vec::new()) };
        let stem = sc.layers.iter().find(|l| l.id == layer_id).map(|l| l.active_voice).unwrap_or(1);
        let dur = dur_us.max(1000);
        let mut events = Vec::with_capacity(notes.len());
        let mut ids = Vec::with_capacity(notes.len());
        for midi in notes.iter() {
            let id = sc.new_event_id();
            ids.push(id);
            events.push((layer_id, take_id, crate::notation::LayerEv {
                id, midi: *midi, start_us, end_us: start_us + dur, channel: crate::notation::KANAAL_ONBEKEND, locked: true, voice: stem, lyrics: Vec::new(), articulations: Vec::new(), spelling: None, hand: None,
            }));
        }
        let cmd = crate::notation::EditCommand::InsertEvents { events };
        if let Some(inv) = cmd.apply(sc) {
            sc.push_undo(inv);
        }
        (sc.generation, ids)
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok((gen, ids))
}

/// Metronoom-configuratie per score (aan/uit + aantal count-in-tellen). Puur
/// een afspeel-hulp in het notatievenster (aparte WebAudio-klik, geen orgelpijp)
/// en dus géén notatie-wijziging: geen undo, geen generation-bump — de UI houdt
/// zijn eigen toggle-stand bij en persist't hem hiermee in het Score-model.
#[tauri::command]
pub fn notation_set_metronome(state: State<AppState>, score_id: u32, click_on: bool, count_in_beats: u8) -> Result<(), String> {
    with_score_mut(&state, score_id, |sc| {
        sc.metronome = crate::notation::MetronomeCfg { click_on, count_in_beats: count_in_beats.min(8) };
    })?;
    Ok(())
}

#[tauri::command]
pub fn notation_undo(state: State<AppState>, app: tauri::AppHandle, score_id: u32) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        if let Some(cmd) = sc.pop_undo() {
            if let Some(redo_cmd) = cmd.apply(sc) {
                sc.push_redo(redo_cmd);
            }
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Importeer een MIDI-bestand in een bepaalde take van een score. De noten
/// worden toegewezen aan lagen via de kanaal→divisie-mapping (zelfde regel als
/// bij het spelen); noten op een niet-gemapt kanaal komen in de opgegeven
/// standaard-laag (`fallback_layer`). Als `into_take` `None` is, wordt een
/// nieuwe take aangemaakt in de armed laag. Gebruikt voor "Openen…" in het
/// notatievenster: het bestand komt binnen zonder de bestaande opname te wissen.
#[tauri::command]
pub fn notation_import_midi(
    state: State<AppState>,
    app: tauri::AppHandle,
    score_id: u32,
    path: String,
    into_take: Option<u32>,
) -> Result<u64, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("Kan MIDI-bestand niet lezen: {}", e))?;
    let raw = crate::notation::extract_notes(&bytes)?;
    if raw.is_empty() {
        return Err("Geen noten gevonden in het MIDI-bestand".into());
    }

    // Kanaal → divisienaam (voor de layer-toewijzing).
    let mappings = state.midi_mappings.read().clone();

    let gen = {
        let mut scores = state.notation_scores.write();
        let sc = scores.get_mut(&score_id).ok_or_else(|| format!("Score {} niet gevonden", score_id))?;

        // Divisie → laag: eerst de divisie-routering van de laag (dezelfde
        // regel als het inspelen, 0.7.70), dan de laagnaam als terugval;
        // anders de armed laag (zoals bij het inspelen), anders de eerste.
        let division_to_layer = crate::notation::division_layer_map(sc);
        let fallback_layer = sc.armed_layer
            .filter(|id| sc.layers.iter().any(|l| l.id == *id))
            .or_else(|| sc.layers.first().map(|l| l.id))
            .ok_or("Score heeft geen enkele laag")?;

        // Doel-take per laag: bij expliciet `into_take` gaat álles daar naartoe
        // (op de laag waar die take bij hoort); anders per laag een nieuwe take
        // "Import (bestandsnaam)".
        let file_stem = std::path::Path::new(&path).file_stem()
            .and_then(|s| s.to_str()).unwrap_or("import").to_string();
        let mut take_for_layer: HashMap<u32, u32> = HashMap::new();

        if let Some(tid) = into_take {
            // Zoek de laag waar deze take bij hoort en gebruik hem als algemene doelbak.
            let owner_layer = sc.layers.iter()
                .find(|l| l.takes.iter().any(|t| t.id == tid))
                .map(|l| l.id)
                .ok_or("Take niet gevonden in deze score")?;
            take_for_layer.insert(owner_layer, tid);
        }

        for n in raw {
            // Kanaal → divisienaam (eerste mapping die deze noot accepteert).
            let target_layer = mappings.iter()
                .find(|m| m.accepts(n.channel, n.note))
                .and_then(|m| division_to_layer.get(&m.division).copied())
                .unwrap_or(fallback_layer);

            // Voor deze laag een take reserveren (bij ontbreken van into_take:
            // maak per laag een nieuwe take zodat de import naast bestaande
            // opnames staat en er niets over elkaar heen komt).
            let take_id = match take_for_layer.get(&target_layer) {
                Some(id) => *id,
                None => {
                    // Nieuwe take aanmaken via sc.add_take (die bump't gen).
                    let new_take = sc.add_take(target_layer).ok_or("Kan geen take toevoegen")?;
                    // Naam mooier maken dan "Take N": pak de zojuist toegevoegde take en hernoem.
                    if let Some(layer) = sc.layers.iter_mut().find(|l| l.id == target_layer) {
                        if let Some(take) = layer.takes.iter_mut().find(|t| t.id == new_take) {
                            take.name = format!("Import ({})", file_stem);
                        }
                    }
                    take_for_layer.insert(target_layer, new_take);
                    new_take
                }
            };

            // Klinkende toonhoogte via de mapping-transpose, gelijk aan spelen.
            let transpose = mappings.iter()
                .find(|m| m.accepts(n.channel, n.note))
                .map(|m| m.transpose).unwrap_or(0);
            let midi = (n.note as i16 + transpose as i16).clamp(0, 127) as u8;

            let ev_id = sc.new_event_id();
            let start_us = (n.start_sec * 1_000_000.0) as u64;
            let end_us = ((n.end_sec * 1_000_000.0) as u64).max(start_us + 20_000);
            if let Some(layer) = sc.layers.iter_mut().find(|l| l.id == target_layer) {
                let stem = layer.active_voice;
                if let Some(take) = layer.takes.iter_mut().find(|t| t.id == take_id) {
                    take.events.push(crate::notation::LayerEv {
                        id: ev_id, midi, start_us, end_us,
                        channel: n.channel, locked: false, voice: stem, lyrics: Vec::new(), articulations: Vec::new(), spelling: None, hand: None,
                    });
                }
            }
        }
        sc.bump_gen();
        sc.generation
    };
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

#[tauri::command]
pub fn notation_redo(state: State<AppState>, app: tauri::AppHandle, score_id: u32) -> Result<u64, String> {
    let gen = with_score_mut(&state, score_id, |sc| {
        if let Some(cmd) = sc.pop_redo() {
            if let Some(undo_cmd) = cmd.apply(sc) {
                sc.push_undo_no_clear_redo(undo_cmd);
            }
        }
        sc.generation
    })?;
    tauri::async_runtime::spawn(emit_score_changed(app, score_id, gen));
    Ok(gen)
}

/// Helper: write variable-length quantity
fn write_var_len(buf: &mut Vec<u8>, mut value: u32) {
    if value == 0 {
        buf.push(0);
        return;
    }
    let mut bytes = Vec::new();
    while value > 0 {
        bytes.push((value & 0x7F) as u8);
        value >>= 7;
    }
    bytes.reverse();
    for (i, b) in bytes.iter().enumerate() {
        if i < bytes.len() - 1 {
            buf.push(b | 0x80);
        } else {
            buf.push(*b);
        }
    }
}

/// Set per-pipe voicing adjustment (also stored in state for persistence)
#[tauri::command]
pub fn set_pipe_voicing(state: State<AppState>, stop_id: u32, pipe_num: u32, volume_db: f32, pitch_cents: f32) -> Result<(), String> {
    let v_db = volume_db.clamp(-20.0, 20.0);
    let p_cents = pitch_cents.clamp(-100.0, 100.0);
    // Store in state
    {
        let mut voicings = state.pipe_voicings.write();
        if v_db == 0.0 && p_cents == 0.0 {
            voicings.remove(&(stop_id, pipe_num));
        } else {
            voicings.insert((stop_id, pipe_num), (v_db, p_cents));
        }
    }
    // Apply to audio thread
    state.send_audio_command(AudioCommand::SetPipeVoicing {
        stop_id, pipe_num,
        volume_db: v_db,
        pitch_cents: p_cents,
    });
    Ok(())
}

/// Get all pipe voicings for current organ
#[tauri::command]
pub fn get_pipe_voicings(state: State<AppState>) -> Vec<(u32, u32, f32, f32)> {
    state.pipe_voicings.read()
        .iter()
        .map(|(&(s, p), &(v, c))| (s, p, v, c))
        .collect()
}

/// Pas opgeslagen divisie-naar-wind-groep toewijzing toe vanuit OrganSettings
#[tauri::command]
pub fn apply_saved_wind_groups(state: State<AppState>) -> Result<usize, String> {
    let organ_id = match state.current_organ_id.read().clone() {
        Some(id) => id,
        None => return Ok(0),
    };
    let (saved_groups, saved_num) = {
        let lib = state.organ_library.read();
        match instellingen_in_bibliotheek(&lib, &organ_id) {
            Some(s) => (s.division_wind_groups.clone(), s.num_wind_groups),
            None => (Vec::new(), 0),
        }
    };
    let organ = state.loaded_organ_info.read();
    let organ = match organ.as_ref() {
        Some(o) => o,
        None => return Ok(0),
    };
    // Eerst aantal groepen restoren (indien opgeslagen, niet 0)
    if (1..=8).contains(&saved_num) {
        *state.num_wind_groups.write() = saved_num;
    }
    // Windwerk van de set (D4): de balgen van de set bepalen de indeling, niet de opgeslagen keuze.
    let set_groepen = state.windwerk_set_groepen.read().clone();
    if let Some(g) = set_groepen {
        crate::windwerk_set::zet_groepen(&state, &g);
        return Ok(g.len());
    }
    let mut applied = 0;
    for entry in &saved_groups {
        if let Some(idx) = organ.divisions.iter().position(|d| d.name == entry.division) {
            let grp = entry.group.min(31);
            {
                let mut wg = state.division_wind_groups.write();
                if idx < wg.len() {
                    wg[idx] = grp;
                }
            }
            state.send_audio_command(AudioCommand::SetDivisionWindGroup {
                division_index: idx as u8,
                group: grp,
            });
            applied += 1;
        }
    }
    Ok(applied)
}

/// Migreer een oude output-pair-index (0..3) naar fysieke kanalen (gangbare 7.1-ordening).
fn migrate_pair_to_channels(pair: u8) -> Vec<u16> {
    match pair {
        1 => vec![4, 5], // Achter L/R
        2 => vec![6, 7], // Zij L/R
        3 => vec![2, 3], // Center/LFE als paar
        _ => vec![0, 1], // Voor L/R
    }
}

/// Pas opgeslagen divisie-naar-output-kanaal routing + C/Cis-spreiding toe vanuit OrganSettings
#[tauri::command]
pub fn apply_saved_output_channels(state: State<AppState>) -> Result<usize, String> {
    Ok(apply_saved_output_channels_inner(&state))
}

/// Kern van apply_saved_output_channels, ook aanroepbaar zonder Tauri-State
/// (backend-geïnitieerde herlaad in main.rs).
pub fn apply_saved_output_channels_inner(state: &AppState) -> usize {
    let organ_id = match state.current_organ_id.read().clone() {
        Some(id) => id,
        None => return 0,
    };
    let (saved_routing, saved_ccis, saved_spread) = {
        let lib = state.organ_library.read();
        match instellingen_in_bibliotheek(&lib, &organ_id) {
            Some(s) => (s.division_output_pairs.clone(), s.division_ccis.clone(), s.ccis_spread.clone()),
            None => (Vec::new(), Vec::new(), None),
        }
    };
    let organ = state.loaded_organ_info.read();
    let organ = match organ.as_ref() {
        Some(o) => o,
        None => return 0,
    };
    let mut applied = 0;
    for entry in &saved_routing {
        if let Some(idx) = organ.divisions.iter().position(|d| d.name == entry.division) {
            // Nieuw model = vrije kanaallijst; oude opslag: migreer pair → kanalen.
            let channels = entry.channels.clone().unwrap_or_else(|| migrate_pair_to_channels(entry.pair));
            {
                let mut chans = state.division_output_channels.write();
                if idx < chans.len() { chans[idx] = channels.clone(); }
            }
            state.send_audio_command(AudioCommand::SetDivisionOutputChannels {
                division_index: idx as u8,
                channels,
            });
            applied += 1;
        }
    }
    // Kanaal-override van het actieve uitvoerprofiel wint van de per-orgel
    // opgeslagen routing: als laatste toepassen, alleen voor divisienamen die
    // in dit orgel bestaan (andere divisies houden hun opgeslagen routing).
    let override_channels = state.profile_channel_override.read().clone();
    if let Some(ov) = override_channels {
        for (division, channels) in &ov {
            if let Some(idx) = organ.divisions.iter().position(|d| &d.name == division) {
                {
                    let mut chans = state.division_output_channels.write();
                    if idx < chans.len() { chans[idx] = channels.clone(); }
                }
                state.send_audio_command(AudioCommand::SetDivisionOutputChannels {
                    division_index: idx as u8,
                    channels: channels.clone(),
                });
                applied += 1;
            }
        }
        info!("Profiel-kanaaloverride toegepast op {} divisies", ov.len());
    }
    // C/Cis globale parameters
    if let Some(sp) = saved_spread {
        *state.ccis_spread.write() = (sp.strength, sp.falloff, sp.swap);
        state.send_audio_command(AudioCommand::SetCcisSpread {
            strength: sp.strength, falloff: sp.falloff, swap: sp.swap,
        });
    }
    // C/Cis per-divisie aan/uit
    for entry in &saved_ccis {
        if let Some(idx) = organ.divisions.iter().position(|d| d.name == entry.division) {
            {
                let mut en = state.division_ccis_enabled.write();
                if idx < en.len() { en[idx] = entry.enabled; }
            }
            state.send_audio_command(AudioCommand::SetDivisionCcis {
                division_index: idx as u8, enabled: entry.enabled,
            });
        }
    }
    applied
}

/// Apply saved voicings from organ settings to state + audio thread
#[tauri::command]
pub fn apply_saved_voicings(state: State<AppState>) -> Result<usize, String> {
    let organ_id = match state.current_organ_id.read().clone() {
        Some(id) => id,
        None => return Ok(0),
    };

    let saved = {
        let lib = state.organ_library.read();
        instellingen_in_bibliotheek(&lib, &organ_id)
            .map(|s| s.pipe_voicings.clone())
            .unwrap_or_default()
    };

    {
        let mut voicings = state.pipe_voicings.write();
        voicings.clear();
        for v in &saved {
            voicings.insert((v.stop_id, v.pipe_num), (v.volume_db, v.pitch_cents));
        }
    }

    for v in &saved {
        state.send_audio_command(AudioCommand::SetPipeVoicing {
            stop_id: v.stop_id,
            pipe_num: v.pipe_num,
            volume_db: v.volume_db,
            pitch_cents: v.pitch_cents,
        });
    }

    Ok(saved.len())
}

/// Reset voicing for a single pipe
#[tauri::command]
pub fn reset_pipe_voicing(state: State<AppState>, stop_id: u32, pipe_num: u32) -> Result<(), String> {
    state.pipe_voicings.write().remove(&(stop_id, pipe_num));
    state.send_audio_command(AudioCommand::SetPipeVoicing {
        stop_id, pipe_num,
        volume_db: 0.0,
        pitch_cents: 0.0,
    });
    Ok(())
}

/// Reset voicing for all pipes of a stop
#[tauri::command]
pub fn reset_stop_voicing(state: State<AppState>, stop_id: u32) -> Result<(), String> {
    let pipes_to_reset: Vec<u32> = {
        let voicings = state.pipe_voicings.read();
        voicings.keys()
            .filter(|&&(s, _)| s == stop_id)
            .map(|&(_, p)| p)
            .collect()
    };
    {
        let mut voicings = state.pipe_voicings.write();
        for &p in &pipes_to_reset {
            voicings.remove(&(stop_id, p));
        }
    }
    for &p in &pipes_to_reset {
        state.send_audio_command(AudioCommand::SetPipeVoicing {
            stop_id, pipe_num: p,
            volume_db: 0.0,
            pitch_cents: 0.0,
        });
    }
    Ok(())
}

/// Route een divisie naar een vrije set fysieke output-kanalen.
/// `channels`: lijst kanaalindices (leeg = standaard voorste paar 0/1). Opeenvolgende
/// kanalen vormen (L,R)-paren; een los laatste kanaal krijgt mono. Zo kan een klavier
/// uit 1 t/m alle beschikbare kanalen klinken (eigen ideale mapping).
#[tauri::command]
pub fn set_division_output_channels(state: State<AppState>, division: String, channels: Vec<u16>, expected_organ_id: Option<String>) -> Result<(), String> {
    set_division_output_channels_inner(&state, &division, channels, expected_organ_id.as_deref())
}

/// Kern van set_division_output_channels, ook aanroepbaar zonder Tauri-State
/// (test-API: POST /division_channels).
pub fn set_division_output_channels_inner(state: &AppState, division: &str, channels: Vec<u16>, expected_organ_id: Option<&str>) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    if let Some(ref o) = *organ {
        if expected_organ_id.is_some_and(|id| id != o.id) {
            return Err("Het geladen orgel is gewijzigd.".to_string());
        }
        if let Some(idx) = o.divisions.iter().position(|d| d.name == division) {
            {
                let mut chans = state.division_output_channels.write();
                if idx < chans.len() { chans[idx] = channels.clone(); }
            }
            // Handmatige wijziging terwijl een profiel-kanaaloverride actief is:
            // de override mee-updaten, anders draait de eerstvolgende orgel-load
            // de wijziging stilletjes terug naar de oude profielwaarde.
            {
                let mut ov = state.profile_channel_override.write();
                if let Some(ref mut entries) = *ov {
                    if let Some(e) = entries.iter_mut().find(|(name, _)| name == division) {
                        e.1 = channels.clone();
                    } else {
                        entries.push((division.to_string(), channels.clone()));
                    }
                }
            }
            state.send_audio_command(AudioCommand::SetDivisionOutputChannels {
                division_index: idx as u8,
                channels,
            });
            return Ok(());
        }
    }
    Err(format!("Division not found: {}", division))
}

/// Lees alle divisie output-kanaal instellingen (in volgorde van de divisies)
#[tauri::command]
pub fn get_division_output_channels(state: State<AppState>) -> Vec<Vec<u16>> {
    state.division_output_channels.read().clone()
}

/// Zet (of wis) de kanaal-override van het actieve uitvoerprofiel:
/// lijst van (divisienaam, kanaallijst). Wordt door de frontend gepusht bij
/// het wisselen van uitvoerprofiel (speakers ↔ hoofdtelefoon) en bij opstart.
/// - `Some(..)`: direct toepassen op de geladen divisies; elke volgende
///   `apply_saved_output_channels` (orgel-load/audio-wissel) past hem opnieuw
///   als laatste toe, bovenop de per-orgel opgeslagen routing.
/// - `None`: override weg; de per-orgel opgeslagen routing komt terug (divisies
///   zonder opgeslagen entry vallen terug op het standaard voorste paar).
#[tauri::command]
pub fn set_profile_channel_override(state: State<AppState>, channels: Option<Vec<(String, Vec<u16>)>>) -> Result<(), String> {
    info!("Profiel-kanaaloverride: {}",
        channels.as_ref().map(|c| format!("{} divisies", c.len())).unwrap_or_else(|| "gewist".to_string()));
    *state.profile_channel_override.write() = channels.clone();

    let organ = state.loaded_organ_info.read();
    let Some(ref o) = *organ else { return Ok(()); };

    match channels {
        Some(ov) => {
            for (division, chans) in &ov {
                if let Some(idx) = o.divisions.iter().position(|d| &d.name == division) {
                    {
                        let mut all = state.division_output_channels.write();
                        if idx < all.len() { all[idx] = chans.clone(); }
                    }
                    state.send_audio_command(AudioCommand::SetDivisionOutputChannels {
                        division_index: idx as u8,
                        channels: chans.clone(),
                    });
                }
            }
        }
        None => {
            // Terug naar de per-orgel opgeslagen routing voor ALLE divisies
            // (ook divisies die alleen door de override waren gezet).
            let saved_routing = {
                let organ_id = state.current_organ_id.read().clone();
                let lib = state.organ_library.read();
                organ_id.and_then(|id| instellingen_in_bibliotheek(&lib, &id).map(|s| s.division_output_pairs.clone()))
                    .unwrap_or_default()
            };
            for (idx, d) in o.divisions.iter().enumerate() {
                let target = saved_routing.iter().find(|e| e.division == d.name)
                    .map(|e| e.channels.clone().unwrap_or_else(|| migrate_pair_to_channels(e.pair)))
                    .unwrap_or_default();
                {
                    let mut all = state.division_output_channels.write();
                    if idx < all.len() { all[idx] = target.clone(); }
                }
                state.send_audio_command(AudioCommand::SetDivisionOutputChannels {
                    division_index: idx as u8,
                    channels: target,
                });
            }
        }
    }
    Ok(())
}

/// C/Cis-lade spreiding: globale parameters (sterkte 0..1, afval-met-toonhoogte 0..1, swap).
#[tauri::command]
pub fn set_ccis_spread(state: State<AppState>, strength: f32, falloff: f32, swap: bool) -> Result<(), String> {
    *state.ccis_spread.write() = (strength, falloff, swap);
    state.send_audio_command(AudioCommand::SetCcisSpread { strength, falloff, swap });
    Ok(())
}

/// Lees de globale C/Cis-spreiding parameters: (sterkte, afval, swap).
#[tauri::command]
pub fn get_ccis_spread(state: State<AppState>) -> (f32, f32, bool) {
    *state.ccis_spread.read()
}

/// Zet de C/Cis-lade spreiding aan/uit voor één divisie.
#[tauri::command]
pub fn set_division_ccis(state: State<AppState>, division: String, enabled: bool) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    if let Some(ref o) = *organ {
        if let Some(idx) = o.divisions.iter().position(|d| d.name == division) {
            {
                let mut en = state.division_ccis_enabled.write();
                if idx < en.len() { en[idx] = enabled; }
            }
            state.send_audio_command(AudioCommand::SetDivisionCcis { division_index: idx as u8, enabled });
            return Ok(());
        }
    }
    Err(format!("Division not found: {}", division))
}

/// Lees de C/Cis-aan/uit per divisie (in volgorde van de divisies).
#[tauri::command]
pub fn get_division_ccis(state: State<AppState>) -> Vec<bool> {
    state.division_ccis_enabled.read().clone()
}

/// Kanaalaantal van de GEOPENDE audio-stream (= StatusDto.channels).
///
/// Vóór 0.7.37 enumereerde dit een verse cpal-host en las het
/// `default_output_config()` van het apparaat. Twee problemen: (1) onder ASIO
/// laadt een verse host de driver opnieuw (ASIOInit) en bij het opruimen van
/// dat tijdelijke Device volgt ASIOExit — de SPELENDE driver wordt geëxit
/// (asio-sys houdt `loaded_driver` per Asio-instantie) — dat gebeurde bij elk
/// extra scherm en bij de knop "Ondersteunde sample rates"; (2) faalde de
/// enumeratie, dan bleef de UI op 2 kanalen staan, terwijl de stream (ASIO:
/// alle driver-uitgangen) al lang meer had. Nu: de waarde van de lopende
/// stream, zonder enumeratie. Zonder player: 0 — de UI neemt binnen 100 ms de
/// waarde uit get_status over zodra er wél een stream is.
#[tauri::command]
pub fn query_audio_channel_count(state: State<AppState>) -> Result<u16, String> {
    // Eén read-guard, direct laten vallen (deadlock-les audit 44/59).
    let live = {
        let g = state.audio_player.read();
        g.as_ref().map(|p| *p.current_channels.read())
    };
    Ok(live.unwrap_or(0))
}

/// Set per-division stereo pan
#[tauri::command]
pub fn set_division_pan(state: State<AppState>, division: String, pan: f32) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    if let Some(ref o) = *organ {
        if let Some(idx) = o.divisions.iter().position(|d| d.name == division) {
            let clamped = pan.clamp(-1.0, 1.0);
            state.send_audio_command(AudioCommand::SetDivisionPan {
                division_index: idx as u8,
                pan: clamped,
            });
            // Per-orgel opslag-spiegel (verzameld door do_save_organ_settings).
            state.division_pans.write().insert(division.clone(), clamped);
            return Ok(());
        }
    }
    Err(format!("Division not found: {}", division))
}

/// Wire-DTO voor één EQ-band (frontend ↔ backend).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqBandDto {
    #[serde(default = "dto_waar")]
    pub enabled: bool,
    /// "peak" | "lowpass" | "highpass" | "bandpass" | "lowshelf" | "highshelf"
    #[serde(alias = "type")]
    pub band_type: String,
    pub freq: f32,
    #[serde(default)]
    pub gain_db: f32,
    /// Bandbreedte in octaven (ontbreekt in een test-API-body = 1 octaaf)
    #[serde(default = "dto_een")]
    pub bandwidth: f32,
    /// Q (0.7.76); None = bandbreedte-route (oude banden, bit-identiek).
    #[serde(default)]
    pub q: Option<f32>,
    /// None = alle kanalen; anders 0-based fysiek uitgangskanaal
    #[serde(default)]
    pub channel: Option<u8>,
}

fn dto_waar() -> bool { true }
fn dto_een() -> f32 { 1.0 }

fn eq_bands_to_specs(bands: &[EqBandDto]) -> Vec<vpo_audio::EqBandSpec> {
    bands.iter().map(|b| vpo_audio::EqBandSpec {
        enabled: b.enabled,
        band_type: vpo_audio::EqBandType::from_str(&b.band_type),
        freq: b.freq,
        gain_db: b.gain_db,
        bandwidth_oct: b.bandwidth,
        q: b.q,
        channel: b.channel,
    }).collect()
}

/// Sterkte (0.7.80): 0–100 % schaalt de gain van elke band lineair in dB;
/// None = 100 %. De banden in de opslag blijven ongeschaald (de preset).
pub(crate) fn sterkte_factor(strength: Option<f32>) -> f32 {
    strength.unwrap_or(100.0).clamp(0.0, 100.0) / 100.0
}
pub(crate) fn schaal_specs(specs: &mut [vpo_audio::EqBandSpec], strength: Option<f32>) {
    let f = sterkte_factor(strength);
    if (f - 1.0).abs() > 1e-6 {
        for s in specs.iter_mut() { s.gain_db *= f; }
    }
}

pub(crate) fn eq_saved_to_specs(bands: &[library::EqBandSaved]) -> Vec<vpo_audio::EqBandSpec> {
    bands.iter().map(|b| vpo_audio::EqBandSpec {
        enabled: b.enabled,
        band_type: vpo_audio::EqBandType::from_str(&b.band_type),
        freq: b.freq,
        gain_db: b.gain_db,
        bandwidth_oct: b.bandwidth,
        q: b.q,
        channel: b.channel,
    }).collect()
}

/// Samplerate en kanaaltal van de draaiende uitvoer (terugval 48 kHz / 2).
pub(crate) fn audio_samplerate_en_kanalen(state: &AppState) -> (u32, usize) {
    match state.audio_player.read().as_ref() {
        Some(p) => (*p.sample_rate.read(), (*p.current_channels.read() as usize).max(1)),
        None => (48_000, 2),
    }
}

/// Effectieve voorversterking: Auto = −(grootste opgetelde versterking van
/// de banden); anders de opgegeven waarde (ontbreekt = 0 dB, bit-identiek
/// met 0.7.75).
pub(crate) fn effectieve_preamp_db(state: &AppState, specs: &[vpo_audio::EqBandSpec], preamp_db: Option<f32>, preamp_auto: bool) -> f32 {
    if preamp_auto {
        let (sr, kanalen) = audio_samplerate_en_kanalen(state);
        vpo_audio::auto_preamp_db(specs, kanalen, sr)
    } else {
        preamp_db.unwrap_or(0.0).clamp(-24.0, 6.0)
    }
}

/// Vrije multi-band EQ (GrandOrgue-stijl): per band type, frequentie, gain,
/// bandbreedte of Q, en doelkanaal (null = alle kanalen). Sinds 0.7.76 met
/// voorversterking: `preamp_auto` = volgt de banden; anders `preamp_db`
/// (beide weggelaten = 0 dB, zoals vóór 0.7.76). Geeft `(effectief, auto)`
/// terug: de toegepaste voorversterking én de Auto-waarde van deze banden,
/// ook in handmatige stand, zodat de UI kan waarschuwen als de hand hoger
/// staat dan wat de banden verdragen.
#[tauri::command]
pub fn set_eq_bands(state: State<AppState>, enabled: bool, bands: Vec<EqBandDto>, preamp_db: Option<f32>, preamp_auto: Option<bool>, strength: Option<f32>) -> Result<(f32, f32), String> {
    Ok(set_eq_bands_inner(&state, enabled, bands, preamp_db, preamp_auto, strength))
}

/// Kern van set_eq_bands, ook voor de test-API (JSON-body met een hele preset).
pub(crate) fn set_eq_bands_inner(state: &AppState, enabled: bool, bands: Vec<EqBandDto>, preamp_db: Option<f32>, preamp_auto: Option<bool>, strength: Option<f32>) -> (f32, f32) {
    let mut specs = eq_bands_to_specs(&bands);
    schaal_specs(&mut specs, strength);
    let auto = preamp_auto.unwrap_or(false);
    let eff = effectieve_preamp_db(state, &specs, preamp_db, auto);
    let auto_waarde = if auto { eff } else {
        let (sr, kanalen) = audio_samplerate_en_kanalen(state);
        vpo_audio::auto_preamp_db(&specs, kanalen, sr)
    };
    state.send_audio_command(AudioCommand::SetEqBands {
        enabled,
        preamp_db: eff,
        bands: specs,
    });
    // Onthoud voor per-orgel opslag (save_current_organ_settings leest dit veld).
    *state.eq_settings.write() = Some(library::EqSettingsSaved {
        enabled,
        bands: bands.into_iter().map(|b| library::EqBandSaved {
            enabled: b.enabled,
            band_type: b.band_type,
            freq: b.freq,
            gain_db: b.gain_db,
            bandwidth: b.bandwidth,
            q: b.q,
            channel: b.channel,
        }).collect(),
        preamp_db: eff,
        preamp_auto: auto,
        strength,
        ..Default::default()
    });
    (eff, auto_waarde)
}

// ---------- Uitgangscorrectie per uitvoerprofiel (0.7.77) ----------

/// Wire-DTO van de uitgangscorrectie van één profielsoort.
#[derive(Debug, Clone, Serialize)]
pub struct OutputEqDto {
    pub enabled: bool,
    pub preamp_db: f32,
    pub preamp_auto: bool,
    pub preset_id: Option<String>,
    pub preset_naam: Option<String>,
    pub bands: Vec<EqBandDto>,
    /// Auto-waarde van deze banden, ook in handmatige stand (waarschuwing).
    pub preamp_auto_waarde: f32,
    /// Welke soort nu geldt ("speakers" | "headphones" | null).
    pub active: Option<String>,
    /// Sterkte 0–100 % (0.7.80).
    pub strength: f32,
}

fn output_eq_kind(kind: &str) -> Result<String, String> {
    match kind {
        "speakers" | "headphones" => Ok(kind.to_string()),
        _ => Err(format!("Onbekende profielsoort: {}", kind)),
    }
}

fn output_eq_naar_dto(state: &AppState, cfg: &crate::state::OutputEqSaved, active: Option<String>) -> OutputEqDto {
    let mut specs = eq_saved_to_specs(&cfg.bands);
    schaal_specs(&mut specs, cfg.strength);
    let (sr, kanalen) = audio_samplerate_en_kanalen(state);
    OutputEqDto {
        enabled: cfg.enabled,
        preamp_db: cfg.preamp_db,
        preamp_auto: cfg.preamp_auto,
        preset_id: cfg.preset_id.clone(),
        preset_naam: cfg.preset_naam.clone(),
        bands: cfg.bands.iter().map(|b| EqBandDto {
            enabled: b.enabled, band_type: b.band_type.clone(), freq: b.freq, gain_db: b.gain_db,
            bandwidth: b.bandwidth, q: b.q, channel: b.channel,
        }).collect(),
        preamp_auto_waarde: vpo_audio::auto_preamp_db(&specs, kanalen, sr),
        active,
        strength: sterkte_factor(cfg.strength) * 100.0,
    }
}

/// Stuur de uitgangscorrectie van de actieve profielsoort naar de audiothread
/// (of een lege, uitgeschakelde keten als er geen soort actief is). Bij de
/// start, na elke audio-herbouw (SwitchOutcome met player_rebuilt) en na elke
/// wijziging. Rust is de eigenaar: werkt ook zonder frontend.
/// Het basmanagement (F6) zoals het in de audio-voorkeuren staat.
pub(crate) fn bas_instelling_uit(prefs: &crate::state::AudioPrefs) -> vpo_audio::BasInstelling {
    vpo_audio::BasInstelling {
        aan: prefs.bas_aan.unwrap_or(false),
        kruisfrequentie_hz: prefs.bas_kruis_hz.unwrap_or(vpo_audio::KRUIS_STANDAARD_HZ),
        sub_kanaal: prefs.bas_sub_uitgang.unwrap_or(3).max(1) as usize - 1,
        sub_niveau_db: prefs.bas_sub_niveau_db.unwrap_or(0.0),
        hoofdkanalen: Vec::new(), // alle uitgangen behalve de sub
    }
}

/// Stuurt het basmanagement naar de audio-thread. Gebeurt op dezelfde momenten als de
/// uitgangscorrectie (start, nieuw apparaat, herstel van de audio), omdat beide bij de
/// uitgang horen en niet bij het orgel.
pub(crate) fn bas_toepassen(state: &AppState, prefs: &crate::state::AudioPrefs) {
    state.send_audio_command(AudioCommand::SetBasManagement(bas_instelling_uit(prefs)));
}

/// Wat de interface van het basmanagement nodig heeft.
#[derive(serde::Serialize)]
pub struct BasDto {
    pub aan: bool,
    pub kruis_hz: f32,
    /// 1-gebaseerd.
    pub sub_uitgang: u32,
    pub sub_niveau_db: f32,
    pub kruis_min_hz: f32,
    pub kruis_max_hz: f32,
}

fn bas_dto(prefs: &crate::state::AudioPrefs) -> BasDto {
    BasDto {
        aan: prefs.bas_aan.unwrap_or(false),
        kruis_hz: prefs.bas_kruis_hz.unwrap_or(vpo_audio::KRUIS_STANDAARD_HZ),
        sub_uitgang: prefs.bas_sub_uitgang.unwrap_or(3).max(1),
        sub_niveau_db: prefs.bas_sub_niveau_db.unwrap_or(0.0),
        kruis_min_hz: vpo_audio::KRUIS_MIN_HZ,
        kruis_max_hz: vpo_audio::KRUIS_MAX_HZ,
    }
}

#[tauri::command]
pub fn get_basmanagement(state: State<AppState>) -> BasDto {
    bas_dto(&crate::state::load_audio_prefs(&state.app_data_dir))
}

/// Zet het basmanagement. De waarden worden begrensd (kruisfrequentie 30 tot 250 Hz, niveau
/// −24 tot +12 dB, uitgang minstens 1); `persist` bewaart ze in de audio-voorkeuren.
pub(crate) fn set_basmanagement_inner(
    state: &AppState, aan: bool, kruis_hz: f32, sub_uitgang: u32, sub_niveau_db: f32, persist: bool,
) -> BasDto {
    let zet = |prefs: &mut crate::state::AudioPrefs| {
        prefs.bas_aan = Some(aan);
        prefs.bas_kruis_hz = Some(if kruis_hz.is_finite() { kruis_hz } else { vpo_audio::KRUIS_STANDAARD_HZ }
            .clamp(vpo_audio::KRUIS_MIN_HZ, vpo_audio::KRUIS_MAX_HZ));
        prefs.bas_sub_uitgang = Some(sub_uitgang.clamp(1, 1024));
        prefs.bas_sub_niveau_db = Some(if sub_niveau_db.is_finite() { sub_niveau_db } else { 0.0 }.clamp(-24.0, 12.0));
    };
    let prefs = if persist {
        crate::state::wijzig_audio_prefs(&state.app_data_dir, zet).0
    } else {
        let mut prefs = crate::state::load_audio_prefs(&state.app_data_dir);
        zet(&mut prefs);
        prefs
    };
    bas_toepassen(state, &prefs);
    info!(
        "Basmanagement ingesteld: {}, kruisfrequentie {:.0} Hz, sub op uitgang {}, niveau {:.1} dB{}",
        if aan { "aan" } else { "uit" }, prefs.bas_kruis_hz.unwrap_or(0.0), prefs.bas_sub_uitgang.unwrap_or(0),
        prefs.bas_sub_niveau_db.unwrap_or(0.0), if persist { "" } else { " (niet bewaard)" }
    );
    bas_dto(&prefs)
}

#[tauri::command]
pub fn set_basmanagement(state: State<AppState>, aan: bool, kruis_hz: f32, sub_uitgang: u32, sub_niveau_db: f32) -> BasDto {
    set_basmanagement_inner(&state, aan, kruis_hz, sub_uitgang, sub_niveau_db, true)
}

pub(crate) fn eq_uitgang_toepassen(state: &AppState) {
    let prefs = crate::state::load_audio_prefs(&state.app_data_dir);
    bas_toepassen(state, &prefs);
    let cfg = prefs.active_output_profile.as_ref().and_then(|k| prefs.output_eq.get(k)).cloned();
    match cfg {
        Some(c) => {
            let mut specs = eq_saved_to_specs(&c.bands);
            schaal_specs(&mut specs, c.strength);
            let eff = effectieve_preamp_db(state, &specs, Some(c.preamp_db), c.preamp_auto);
            // Badge (0.7.78): "aan" = ingeschakeld én er gebeurt iets (een
            // actieve band of een voorversterking ≠ 0).
            let actief = c.enabled && (c.bands.iter().any(|b| b.enabled) || eff.abs() > 0.05);
            *state.output_eq_badge.write() = (actief, if actief { c.preset_naam.clone() } else { None });
            state.send_audio_command(AudioCommand::SetOutputEq { enabled: c.enabled, preamp_db: eff, bands: specs });
        }
        None => {
            *state.output_eq_badge.write() = (false, None);
            state.send_audio_command(AudioCommand::SetOutputEq { enabled: false, preamp_db: 0.0, bands: Vec::new() });
        }
    }
}

pub(crate) fn get_output_eq_inner(state: &AppState, kind: &str) -> Result<OutputEqDto, String> {
    let kind = output_eq_kind(kind)?;
    let prefs = crate::state::load_audio_prefs(&state.app_data_dir);
    let cfg = prefs.output_eq.get(&kind).cloned()
        .unwrap_or_else(|| crate::state::OutputEqSaved { preamp_auto: true, ..Default::default() });
    Ok(output_eq_naar_dto(state, &cfg, prefs.active_output_profile.clone()))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn set_output_eq_inner(state: &AppState, kind: &str, enabled: bool, bands: Vec<EqBandDto>, preamp_db: Option<f32>,
                                  preamp_auto: Option<bool>, preset_id: Option<String>, preset_naam: Option<String>,
                                  strength: Option<f32>, persist: bool) -> Result<OutputEqDto, String> {
    let kind = output_eq_kind(kind)?;
    let auto = preamp_auto.unwrap_or(true);
    let mut specs = eq_bands_to_specs(&bands);
    schaal_specs(&mut specs, strength);
    let eff = effectieve_preamp_db(state, &specs, preamp_db, auto);
    let cfg = crate::state::OutputEqSaved {
        enabled, preamp_db: eff, preamp_auto: auto, preset_id, preset_naam, strength,
        bands: bands.into_iter().map(|b| library::EqBandSaved {
            enabled: b.enabled, band_type: b.band_type, freq: b.freq, gain_db: b.gain_db,
            bandwidth: b.bandwidth, q: b.q, channel: b.channel,
        }).collect(),
    };
    if !persist {
        let prefs = crate::state::load_audio_prefs(&state.app_data_dir);
        // Voorvertoning tijdens slepen in de grafiek (0.7.79): alleen naar de
        // audiothread als deze soort actief is; niets op schijf, badge ongemoeid.
        if prefs.active_output_profile.as_deref() == Some(kind.as_str()) {
            state.send_audio_command(AudioCommand::SetOutputEq { enabled: cfg.enabled, preamp_db: eff, bands: specs });
        }
        return Ok(output_eq_naar_dto(state, &cfg, prefs.active_output_profile.clone()));
    }
    let (prefs, _) = crate::state::wijzig_audio_prefs(&state.app_data_dir, |p| p.output_eq.insert(kind.clone(), cfg.clone()));
    let actief = prefs.active_output_profile.as_deref() == Some(kind.as_str());
    if actief { eq_uitgang_toepassen(state); }
    info!("Uitgangscorrectie {}: enabled={}, {} banden, voorversterking {:.1} dB{}", kind, enabled, cfg.bands.len(), eff,
          if actief { " (actief)" } else { "" });
    Ok(output_eq_naar_dto(state, &cfg, prefs.active_output_profile.clone()))
}

pub(crate) fn set_active_output_profile_inner(state: &AppState, kind: Option<String>) -> Result<(), String> {
    let kind = match kind { Some(k) => Some(output_eq_kind(&k)?), None => None };
    if crate::state::load_audio_prefs(&state.app_data_dir).active_output_profile != kind {
        crate::state::wijzig_audio_prefs(&state.app_data_dir, |p| p.active_output_profile = kind.clone());
        info!("Uitgangscorrectie volgt profielsoort: {}", kind.as_deref().unwrap_or("geen"));
    }
    eq_uitgang_toepassen(state);
    Ok(())
}

/// Uitgangscorrectie van een profielsoort ophalen (`kind` = "speakers" | "headphones").
#[tauri::command]
pub fn get_output_eq(state: State<AppState>, kind: String) -> Result<OutputEqDto, String> {
    get_output_eq_inner(&state, &kind)
}

/// Uitgangscorrectie van een profielsoort opslaan (audio_config.json) en, als
/// die soort actief is, direct toepassen. Geeft de opgeslagen stand terug
/// (incl. effectieve voorversterking en Auto-waarde).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn set_output_eq(state: State<AppState>, kind: String, enabled: bool, bands: Vec<EqBandDto>, preamp_db: Option<f32>,
                     preamp_auto: Option<bool>, preset_id: Option<String>, preset_naam: Option<String>,
                     strength: Option<f32>, persist: Option<bool>) -> Result<OutputEqDto, String> {
    set_output_eq_inner(&state, &kind, enabled, bands, preamp_db, preamp_auto, preset_id, preset_naam, strength, persist.unwrap_or(true))
}

/// De frontend meldt welk uitvoerprofiel actief is; de bijbehorende
/// uitgangscorrectie gaat naar de audiothread. `kind` null = geen correctie.
#[tauri::command]
pub fn set_active_output_profile(state: State<AppState>, kind: Option<String>) -> Result<(), String> {
    set_active_output_profile_inner(&state, kind)
}

/// Leest een presetbestand (AutoEq/Equalizer APO-tekst, .swes-preset of
/// eigen JSON) als bytes voor de parser in de frontend; plafond 1 MB.
#[tauri::command]
pub fn read_eq_file(path: String) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(&path).map_err(|e| format!("{}: {}", path, e))?;
    if meta.len() > 1_000_000 {
        return Err("Bestand groter dan 1 MB: dit is geen EQ-preset".to_string());
    }
    std::fs::read(&path).map_err(|e| format!("{}: {}", path, e))
}

/// MIDI-actie 44 (0.7.78): de uitgangscorrectie van de actieve profielsoort
/// aan/uit. Opslaan, toepassen, en de nieuwe stand teruggeven.
pub(crate) fn toggle_output_eq_inner(state: &AppState) -> Result<OutputEqDto, String> {
    let (_, gewisseld) = crate::state::wijzig_audio_prefs(&state.app_data_dir, |prefs| {
        let kind = prefs.active_output_profile.clone()?;
        let mut cfg = prefs.output_eq.get(&kind).cloned()
            .unwrap_or_else(|| crate::state::OutputEqSaved { preamp_auto: true, ..Default::default() });
        cfg.enabled = !cfg.enabled;
        prefs.output_eq.insert(kind.clone(), cfg.clone());
        Some((kind, cfg))
    });
    let (kind, cfg) = gewisseld.ok_or_else(|| "Geen uitvoerprofiel actief".to_string())?;
    eq_uitgang_toepassen(state);
    info!("Uitgangscorrectie {} via MIDI: {}", kind, if cfg.enabled { "aan" } else { "uit" });
    Ok(output_eq_naar_dto(state, &cfg, Some(kind)))
}

#[tauri::command]
pub fn toggle_output_eq(state: State<AppState>) -> Result<OutputEqDto, String> {
    toggle_output_eq_inner(&state)
}

// ---------- Eigen EQ-presets (0.7.80): <app_data_dir>/eq_presets_eigen.json ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnEqPreset {
    pub id: String,
    pub naam: String,
    #[serde(default)]
    pub preamp_db: f32,
    #[serde(default = "dto_waar")]
    pub preamp_auto: bool,
    #[serde(default)]
    pub bands: Vec<library::EqBandSaved>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct OwnEqPresetFile {
    #[serde(default)]
    presets: Vec<OwnEqPreset>,
}

fn eigen_presets_pad(state: &AppState) -> std::path::PathBuf { state.app_data_dir.join("eq_presets_eigen.json") }

/// Ontbrekend bestand = lege lijst; een lees- of parsefout is een FOUT
/// (reviewbevinding: anders zou de volgende save een onleesbaar bestand met
/// alle eerdere presets stil overschrijven).
fn lees_eigen_presets(state: &AppState) -> Result<Vec<OwnEqPreset>, String> {
    let pad = eigen_presets_pad(state);
    let s = match std::fs::read_to_string(&pad) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("Kan eigen presets niet lezen ({}): {}", pad.display(), e)),
    };
    serde_json::from_str::<OwnEqPresetFile>(&s).map(|f| f.presets)
        .map_err(|e| format!("Eigen presets onleesbaar ({}): {}", pad.display(), e))
}

fn schrijf_eigen_presets(state: &AppState, presets: &[OwnEqPreset]) -> Result<(), String> {
    let pad = eigen_presets_pad(state);
    let json = serde_json::to_string_pretty(&OwnEqPresetFile { presets: presets.to_vec() }).map_err(|e| e.to_string())?;
    let tmp = pad.with_extension("json.tmp");
    std::fs::write(&tmp, json).and_then(|_| std::fs::rename(&tmp, &pad))
        .map_err(|e| format!("Kan eigen presets niet opslaan: {}", e))
}

#[tauri::command]
pub fn list_own_eq_presets(state: State<AppState>) -> Result<Vec<OwnEqPreset>, String> {
    // De lijst mag leeg tonen bij een kapot bestand, maar de fout komt in het log;
    // opslaan/verwijderen weigeren dan (zie lees_eigen_presets).
    Ok(lees_eigen_presets(&state).unwrap_or_else(|e| { tracing::warn!("{}", e); Vec::new() }))
}

/// Huidige banden als eigen preset bewaren; naamconflict → " (2)", " (3)", …
#[tauri::command]
pub fn save_own_eq_preset(state: State<AppState>, naam: String, bands: Vec<EqBandDto>, preamp_db: Option<f32>, preamp_auto: Option<bool>) -> Result<OwnEqPreset, String> {
    let basis = naam.trim();
    if basis.is_empty() { return Err("Geef de preset een naam".to_string()); }
    let mut presets = lees_eigen_presets(&state)?;
    let mut naam = basis.to_string();
    let mut n = 2;
    while presets.iter().any(|p| p.naam == naam) { naam = format!("{} ({})", basis, n); n += 1; }
    let id = format!("eigen/{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
    let p = OwnEqPreset {
        id, naam, preamp_db: preamp_db.unwrap_or(0.0), preamp_auto: preamp_auto.unwrap_or(true),
        bands: bands.into_iter().map(|b| library::EqBandSaved {
            enabled: b.enabled, band_type: b.band_type, freq: b.freq, gain_db: b.gain_db,
            bandwidth: b.bandwidth, q: b.q, channel: b.channel,
        }).collect(),
    };
    presets.push(p.clone());
    schrijf_eigen_presets(&state, &presets)?;
    info!("Eigen EQ-preset opgeslagen: {} ({} banden)", p.naam, p.bands.len());
    Ok(p)
}

#[tauri::command]
pub fn delete_own_eq_preset(state: State<AppState>, id: String) -> Result<Vec<OwnEqPreset>, String> {
    let mut presets = lees_eigen_presets(&state)?;
    presets.retain(|p| p.id != id);
    schrijf_eigen_presets(&state, &presets)?;
    Ok(presets)
}

/// Luidsprekerpreset (0.7.81) ophalen van het spinorama-project, vastgepind op
/// de commit uit de gebundelde catalogus (ui/src/assets/luidsprekers-catalogus.json).
/// Alleen dat ene bestand; plafond 64 kB; time-out 15 s. De tekst (Equalizer
/// APO-formaat) gaat naar de parser in de frontend. De correctie wordt dus niet
/// door JM-Orgue verspreid; de gebruiker haalt hem zelf op, net als via de site.
#[tauri::command]
pub async fn fetch_speaker_eq(pad: String, commit: String) -> Result<String, String> {
    if commit.len() != 40 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Ongeldige commit".to_string());
    }
    if pad.is_empty() || pad.len() > 120 || pad.contains("..") || pad.contains('/') || pad.contains('\\')
        || pad.chars().any(|c| c.is_control()) {
        return Err("Ongeldig pad".to_string());
    }
    let pad_enc: String = pad.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
        _ => format!("%{:02X}", b),
    }).collect();
    let url = format!("https://raw.githubusercontent.com/pierreaubert/spinorama/{}/datas/eq/{}/iir-autoeq.txt", commit, pad_enc);
    // Netwerk buiten de hoofdthread (zelfde patroon als download_sampleset):
    // een hangende verbinding mag het venster niet tot 15 s bevriezen. De
    // foutteksten zijn kaal (zonder "Ophalen mislukt:"), de UI zet het
    // vertaalde voorvoegsel ervoor.
    tokio::task::spawn_blocking(move || -> Result<String, String> {
        use std::io::Read as _;
        let resp = ureq::get(&url).timeout(std::time::Duration::from_secs(15)).call()
            .map_err(|e| e.to_string())?;
        let mut tekst = String::new();
        resp.into_reader().take(64 * 1024).read_to_string(&mut tekst).map_err(|e| e.to_string())?;
        if !tekst.contains("Filter") {
            return Err("geen_filters".to_string());
        }
        info!("Luidsprekerpreset opgehaald: {} ({} tekens)", pad, tekst.len());
        Ok(tekst)
    }).await.map_err(|e| format!("afgebroken: {}", e))?
}

#[tauri::command]
pub fn rename_own_eq_preset(state: State<AppState>, id: String, naam: String) -> Result<Vec<OwnEqPreset>, String> {
    let naam = naam.trim().to_string();
    if naam.is_empty() { return Err("Geef de preset een naam".to_string()); }
    let mut presets = lees_eigen_presets(&state)?;
    if let Some(p) = presets.iter_mut().find(|p| p.id == id) { p.naam = naam; }
    schrijf_eigen_presets(&state, &presets)?;
    Ok(presets)
}

/// Respons van de huidige orgel-EQ in dB op een rij frequenties, puur uit de
/// opgeslagen banden (0.7.76): nooit uit de draaiende ketens, die zijn van de
/// audiothread. `channel` None = kanaal 0.
#[tauri::command]
pub fn eq_response_db(state: State<AppState>, freqs: Vec<f32>, channel: Option<u8>) -> Result<Vec<f32>, String> {
    let (sr, _) = audio_samplerate_en_kanalen(&state);
    let Some(eq) = state.eq_settings.read().clone() else { return Ok(vec![0.0; freqs.len()]); };
    if !eq.enabled { return Ok(vec![0.0; freqs.len()]); }
    let mut specs = eq_saved_to_specs(&eq.bands);
    schaal_specs(&mut specs, eq.strength);
    let ch = channel.unwrap_or(0);
    let keten = vpo_audio::ChannelEq::build(&specs, ch, sr, eq.preamp_db);
    Ok(freqs.iter().map(|&f| keten.respons_db(f.clamp(1.0, sr as f32 * 0.5), sr)).collect())
}

/// Legacy 3-band EQ (oude frontend/test-API): omgezet naar drie vrije banden.
#[tauri::command]
pub fn set_parametric_eq(state: State<AppState>, enabled: bool, low_freq: f32, low_gain: f32, mid_freq: f32, mid_gain: f32, mid_q: f32, high_freq: f32, high_gain: f32) -> Result<(), String> {
    // Q is sinds 0.7.76 de eenheid in de engine; de bandbreedte (analoge
    // benadering) blijft als afgeleide voor oudere lezers.
    let q = mid_q.max(0.05);
    let bw = vpo_audio::q_naar_bandbreedte(q);
    let bands = vec![
        EqBandDto { enabled: true, band_type: "lowshelf".into(), freq: low_freq, gain_db: low_gain, bandwidth: 1.0, q: None, channel: None },
        EqBandDto { enabled: true, band_type: "peak".into(), freq: mid_freq, gain_db: mid_gain, bandwidth: bw, q: Some(q), channel: None },
        EqBandDto { enabled: true, band_type: "highshelf".into(), freq: high_freq, gain_db: high_gain, bandwidth: 1.0, q: None, channel: None },
    ];
    set_eq_bands(state, enabled, bands, None, None, None).map(|_| ())
}

/// Bewaar de volledige reverb-configuratie van het huidige orgel voor per-orgel opslag.
/// Apart van de losse set_reverb_*-audio-commando's: de frontend roept dit aan met de
/// complete configuratie zodat save_current_organ_settings die kan opslaan. Stuurt zelf
/// GEEN audio (dat doen de bestaande set_reverb_*-commando's al).
#[tauri::command]
pub fn persist_reverb_config(state: State<AppState>, reverb_type: String, preset: Option<u8>, rt60: f32, pre_delay_ms: f32, damping: f32, room_size: f32, mix: f32, ir_path: Option<String>) -> Result<(), String> {
    *state.reverb_settings.write() = Some(library::ReverbSettingsSaved {
        reverb_type, mix, algorithmic_preset: preset, rt60, pre_delay_ms, damping, room_size, ir_path,
    });
    Ok(())
}

/// De gezamenlijke galm uit het geladen Orgelbouwer-project, als die nog niet is toegepast; anders None.
///
/// Het project geeft de beginstand: is de galm in het project gewijzigd sinds de vorige keer, dan geldt die. Wat de
/// gebruiker daarna bij Klank bijstelt, wint tot het project zelf weer verandert. `project_galm` in de instellingen
/// van het orgel onthoudt wat er het laatst is toegepast. Is de galm uit het project gehaald, dan is `ir_path` leeg.
#[tauri::command]
pub fn neem_project_galm(state: State<AppState>) -> Option<crate::organ_project::ProjectRoom> {
    neem_project_galm_inner(&state)
}

pub fn neem_project_galm_inner(state: &AppState) -> Option<crate::organ_project::ProjectRoom> {
    let organ_id = state.current_organ_id.read().clone()?;
    if !crate::organ_project::is_project_path(Path::new(&organ_id)) { return None; }
    // Pas hier als toegepast noteren: een opslag tijdens het laden mag de nieuwe galm niet overslaan.
    let project = state.project_galm.read().clone();
    let mut toegepast = state.project_galm_toegepast.write();
    let nieuw = te_nemen_galm(project.as_ref(), toegepast.as_ref());
    *toegepast = project;
    nieuw
}

fn te_nemen_galm(project: Option<&crate::organ_project::ProjectRoom>, toegepast: Option<&crate::organ_project::ProjectRoom>) -> Option<crate::organ_project::ProjectRoom> {
    match (project, toegepast) {
        (Some(p), t) if t != Some(p) => Some(p.clone()),
        (None, Some(_)) => Some(crate::organ_project::ProjectRoom { ir_path: String::new(), mix: 0.0 }),
        _ => None,
    }
}

/// Switch between convolution and algorithmic reverb
#[tauri::command]
pub fn set_reverb_type(state: State<AppState>, algorithmic: bool) -> Result<(), String> {
    state.send_audio_command(AudioCommand::SetReverbType { algorithmic });
    Ok(())
}

/// Set temperament: 12 cent offsets per note class [C..B] + global fine-tuning.
/// `name`/`a4_hz` zijn optioneel en dienen alleen voor per-orgel opslag (UI-herstel van de
/// gekozen stemming); de audio gebruikt note_offsets + fine_tune + retune.
/// `retune` (default false = Origineel): hertemperen per pijp vanaf de gemeten
/// toonhoogte (GrandOrgue-semantiek voor elke niet-"Original" stemming); false =
/// "Origineel (zoals opgenomen)" — alleen PitchTuning + offsets.
#[tauri::command]
pub fn set_temperament(state: State<AppState>, note_offsets: Vec<f32>, fine_tune: f32, name: Option<String>, a4_hz: Option<f32>, retune: Option<bool>) -> Result<(), String> {
    let mut offsets = [0.0f32; 12];
    for (i, &v) in note_offsets.iter().take(12).enumerate() {
        offsets[i] = v;
    }
    // Niet opgegeven = Origineel (geen hertemperen); de UI geeft retune expliciet mee.
    let retune_on = retune.unwrap_or(false);
    state.send_audio_command(AudioCommand::SetTemperament { note_offsets: offsets, fine_tune, retune: retune_on });
    // Onthoud voor per-orgel opslag (save_current_organ_settings leest dit veld).
    *state.temperament_settings.write() = Some(library::TemperamentSettingsSaved {
        name: name.unwrap_or_default(),
        custom_cents: Some(offsets),
        fine_tune_cents: fine_tune,
        a4_hz: a4_hz.unwrap_or(440.0),
        retune: Some(retune_on),
    });
    Ok(())
}

/// Export current scanned directory as .organ definition file
#[tauri::command]
pub fn export_organ_file(_state: State<AppState>, directory: String, output_path: String) -> Result<(), String> {
    let path = std::path::Path::new(&directory);
    if !path.exists() || !path.is_dir() {
        return Err(format!("Map niet gevonden: {}", directory));
    }
    let organ = scan_samples_directory(path, &path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Orgel".to_string()))
        .map_err(|e| format!("Scan mislukt: {}", e))?;

    let out = std::path::Path::new(&output_path);
    organ.export_organ_file(out)
        .map_err(|e| format!("Export mislukt: {}", e))?;

    info!("Exported organ definition to: {}", output_path);
    Ok(())
}

/// Load an impulse response WAV file for convolution reverb
#[tauri::command]
pub fn load_impulse_response(state: State<AppState>, path: String) -> Result<(), String> {
    // Een met de set meegeleverde IR heeft een RELATIEF pad (bv. "IR_ph.wav"); dat wordt opgelost
    // t.o.v. de setmap, zodat het op elke computer werkt. Een zelf gekozen IR is een absoluut pad.
    let rel = std::path::PathBuf::from(&path);
    let ir_path = if rel.is_absolute() {
        rel
    } else {
        state.loaded_organ_info.read().as_ref()
            .and_then(|o| organ_settings_dir(&o.id))
            .map(|dir| dir.join(&path))
            .filter(|p| p.exists())
            .unwrap_or(rel)
    };
    if !ir_path.exists() {
        return Err(format!("IR file not found: {}", path));
    }
    // Decode + FFT-partitionering hier (command-thread), niet in de audio-
    // callback; de callback plugt het kant-en-klare object alleen in.
    let target_rate = state.audio_player.read().as_ref()
        .map(|p| *p.sample_rate.read())
        .filter(|&r| r > 0)
        .unwrap_or(44100);
    let stereo = state.orgel_vlaggen.read().galm_stereo;
    let rev = vpo_audio::ConvolutionReverb::galm_uit_wav(&ir_path, vpo_audio::ConvolutionReverb::aanbevolen_partitie(), target_rate, stereo)
        .map_err(|e| format!("IR laden mislukt: {}", e))?;
    state.send_audio_command(AudioCommand::LoadImpulseResponse(Box::new(rev)));
    info!("Loaded impulse response: {} ({} Hz)", path, target_rate);
    Ok(())
}

/// Enable or disable tremulant for a division
/// Finds all stops in the division that have tremulant samples and toggles them
#[tauri::command]
pub fn set_tremulant(state: State<AppState>, division_name: String, active: bool) -> Result<(), String> {
    do_set_tremulant(&state, &division_name, active).map(|_| ())
}

/// Tremulantruis (0.8.4, per divisie sinds 0.8.5): het mechanische geluid
/// van de tremulant als eigen opname in de set. Een ruis met een bekende
/// divisie volgt de tremulant van dát werk; een ruis zonder divisie loopt
/// zolang ergens een tremulant aan staat. Wordt aangeroepen ná het bijwerken
/// van `tremulant_live`, bij zowel de sample-tremulant als de synth-LFO.
fn tremulantruis_bijwerken(state: &AppState, o: &OrganInfoDto, division_name: &str) {
    let live = state.tremulant_live.read();
    let ergens_aan = live.values().any(|&v| v);
    for b in o.background_sounds.iter().filter(|b| b.kind == "tremulant_noise") {
        let (betreft, aan) = match b.division.as_deref() {
            Some(d) => (d == division_name, live.get(d).copied().unwrap_or(false)),
            None => (true, ergens_aan),
        };
        if !betreft { continue; }
        info!("Tremulantruis '{}' {} ({})", b.name, if aan { "aan" } else { "uit" },
              b.division.as_deref().unwrap_or("volgt elke tremulant"));
        state.send_audio_command(AudioCommand::SetToyActive { name: b.name.clone(), active: aan });
    }
}

/// Onthoudt de stand van de tremulant van een divisie. De klik (als de set die heeft) klinkt alleen bij een echte
/// wijziging: de interface stuurt dezelfde stand soms langs twee wegen.
fn zet_tremulantstand(state: &AppState, o: &OrganInfoDto, division_name: &str, active: bool) {
    let vorige = state.tremulant_live.write().insert(division_name.to_string(), active).unwrap_or(false);
    if vorige != active {
        if let Some(i) = o.divisions.iter().position(|d| d.name == division_name) {
            state.send_audio_command(AudioCommand::PlayStopClick { internal_stop_id: crate::ruimte::klik_tremulant(i), is_attack: active });
        }
    }
    tremulantruis_bijwerken(state, o, division_name);
}

/// Kern van [`set_tremulant`], ook gebruikt door de test-API (POST /tremulant).
/// Geeft het aantal registers terug waarvan de tremulant-OPNAMEN geschakeld
/// zijn (0 = divisie bestaat, maar heeft geen trem-samples — dan doet alleen
/// de synth-LFO het werk).
pub fn do_set_tremulant(state: &AppState, division_name: &str, active: bool) -> Result<usize, String> {
    let organ = state.loaded_organ_info.read();

    if let Some(ref o) = *organ {
        if let Some(div) = o.divisions.iter().find(|d| d.name == division_name) {
            // Spiegel voor de afstandsbediening (GET /state) — ook zonder
            // trem-samples: de Console-stand is dan tóch 'aan' via de LFO.
            zet_tremulantstand(state, o, division_name, active);
            let stop_ids: Vec<u32> = div.stops.iter()
                .filter(|s| s.has_tremulant)
                .map(|s| s.internal_stop_id)
                .collect();

            if stop_ids.is_empty() {
                info!("No tremulant samples available for division '{}'", division_name);
                return Ok(0);
            }

            let n = stop_ids.len();
            info!("Tremulant {} for division '{}': {} stops",
                  if active { "ON" } else { "OFF" }, division_name, n);

            state.send_audio_command(AudioCommand::SetTremulant { stop_ids, active });
            return Ok(n);
        }
    }

    Err(format!("Division not found: {}", division_name))
}

#[tauri::command]
pub fn get_status(state: State<AppState>) -> Result<StatusDto, String> {
    let organ = state.loaded_organ_info.read();
    let usb_midi_connected = *state.midi_connected.read();
    let ble_midi_connected = state.ble_midi.read().as_ref()
        .map(|m| !m.connected_devices().is_empty())
        .unwrap_or(false);
    let peaks = state.peak_meters();
    let uit_eq_badge = state.output_eq_badge.read().clone();
    // Alles uit ÉÉN read-guard halen en die direct laten vallen. De oude code
    // nam audio_player.read() twee keer binnen dezelfde struct-expressie
    // (audio_running + voice_count): met parking_lot's eerlijke RwLock blokkeert
    // de tweede read zodra er een writer wacht — en dat is precies de
    // audio-wissel → recursieve read = permanente deadlock op de UI-thread.
    let (audio_running, voice_count, sample_rate, audio_host, audio_device, buffer_frames, channels) = {
        let guard = state.audio_player.read();
        match guard.as_ref() {
            Some(p) => (
                true,
                p.voice_count(),
                *p.sample_rate.read(),
                p.current_host.read().clone(),
                p.current_device.read().clone(),
                *p.current_buffer_frames.read(),
                *p.current_channels.read(),
            ),
            None => (false, 0, 0, String::new(), String::new(), 0, 0),
        }
    };

    Ok(StatusDto {
        audio_running,
        midi_connected: usb_midi_connected || ble_midi_connected,
        organ_loaded: organ.is_some(),
        voice_count,
        peak_left: peaks.0,
        peak_right: peaks.1,
        sample_rate,
        audio_host,
        audio_device,
        buffer_frames,
        channels,
        polyphony: crate::audio::polyphony_target(),
        render_load: crate::audio::render_load().0,
        render_peak: crate::audio::render_load().1,
        render_overloads: crate::audio::render_overload_count(),
        licht_interp_actief: crate::audio::licht_interp_actief(),
        rt_drops: crate::state::rt_drop_count(),
        stereo_samples: vpo_sampler::stereo_loading(),
        midi_archiving: state.midi_archive.archiving.load(std::sync::atomic::Ordering::Relaxed),
        output_eq_enabled: uit_eq_badge.0,
        output_eq_name: uit_eq_badge.1,
        audio_ready: state.audio_ready.load(std::sync::atomic::Ordering::Relaxed),
        asio_restart_advice: state.asio_restart_advice.read().as_ref().map(|a| a.device.clone()),
        backend_reloads: state.backend_reloads.load(std::sync::atomic::Ordering::Relaxed),
        render_frames: crate::audio::render_frames_now(),
        mix_voice_load: crate::audio::render_pass_load().1,
    })
}

// ============ MIDI File Playback ============

#[derive(Debug, Serialize)]
pub struct MidiPlayerStatus {
    pub state: String,         // "stopped" | "playing" | "paused"
    pub position_ms: u64,
    pub duration_ms: u64,
    pub loaded: bool,
}

#[tauri::command]
pub fn midi_play_file(state: State<AppState>, path: String) -> Result<(), String> {
    let player = state.midi_player.read();
    let p = player.as_ref().ok_or_else(|| "MIDI player niet beschikbaar".to_string())?;
    p.load_and_play(std::path::Path::new(&path))?;
    Ok(())
}

/// Eén kanaal met noten in een MIDI-bestand, voor het keuzemenu bij de
/// afspeelknop: het kanaal (1-16 voor de gebruiker), het notental en het bereik.
#[derive(Debug, Clone, serde::Serialize)]
pub struct MidiFileChannelDto {
    /// MIDI-kanaal zoals de gebruiker het ziet (1-16).
    pub channel: u8,
    pub note_count: u32,
    pub low: u8,
    pub high: u8,
}

/// Welke kanalen heeft dit MIDI-bestand (met notental en bereik)? Voert het
/// keuzemenu bij het afspelen: de UI zet per kanaal een klavier + octaaf.
#[tauri::command]
pub fn midi_player_scan_channels(path: String) -> Result<Vec<MidiFileChannelDto>, String> {
    let ks = vpo_midi::scan_channels(std::path::Path::new(&path))?;
    Ok(ks.into_iter().map(|k| MidiFileChannelDto {
        channel: k.channel + 1,
        note_count: k.note_count,
        low: k.low,
        high: k.high,
    }).collect())
}

/// Eén regel van het afspeel-keuzemenu: een kanaal van het bestand (1-16), het
/// doelklavier (leeg = niet laten klinken) en een octaafverschuiving (-2..+2).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PlayerRouteDto {
    pub channel: u8,
    #[serde(default)]
    pub division: Option<String>,
    #[serde(default)]
    pub octave: i8,
}

/// Zet de routering voor het afspelen van een MIDI-bestand (keuzemenu bij de
/// afspeelknop). Per kanaal van het bestand een klavier + octaaf, los van de
/// console-inleer. Een lege lijst (of alle kanalen zonder klavier) zet de
/// routering uit: dan geldt gewoon de console-inleer, net als bij live spel.
/// Bouwt uit de keuzes van het afspeel-keuzemenu de routeringstabel: per regel met een divisie één
/// `MidiChannelMapping` (kanaal 1-16 → 0-15, octaaf → transpose in halve tonen, geen bereikgrens). Regels
/// zonder divisie ("niet laten klinken") vallen weg. Pure functie, zodat ze zonder app te testen is.
pub fn bouw_speler_routering(routes: &[PlayerRouteDto]) -> Vec<crate::state::MidiChannelMapping> {
    routes.iter().filter_map(|r| {
        let division = r.division.clone().filter(|d| !d.is_empty())?;
        let channel = r.channel.saturating_sub(1).min(15);
        let transpose = (r.octave as i16 * 12).clamp(-120, 120) as i8;
        Some(crate::state::MidiChannelMapping {
            division,
            channel: Some(channel),
            transpose,
            first_midi_note: None, // geen bereikgrens: het octaaf brengt noten in bereik, de set heeft zelf geen pijp buiten bereik
            last_midi_note: None,
            short_octave: false,
        })
    }).collect()
}

#[tauri::command]
pub fn set_midi_player_routing(state: State<AppState>, routes: Vec<PlayerRouteDto>) -> Result<(), String> {
    let mappings = bouw_speler_routering(&routes);
    info!("Afspeel-routering: {} kanaal(en) toegewezen", mappings.len());
    *state.player_routing.write() = mappings;
    // Hangers voorkomen als de routering tijdens het spelen verandert: een
    // NoteOn die via de oude routering klonk, krijgt anders zijn NoteOff via de
    // nieuwe. paniek() stopt alles en wist held_notes.
    state.paniek();
    Ok(())
}

#[tauri::command]
pub fn midi_stop_playback(state: State<AppState>) -> Result<(), String> {
    if let Some(p) = state.midi_player.read().as_ref() {
        p.stop();
        // Paniek buiten de wachtrij om (0.7.74): de speler stuurt bij stoppen
        // geen NoteOffs, en de overloopbuffer zou anders ná een gewoon
        // AllNotesOff nog NoteOns nazenden zonder NoteOff (hangers). paniek()
        // wist ook held_notes (afgespeelde noten lopen door de MIDI-lus).
        state.paniek();
    }
    Ok(())
}

#[tauri::command]
pub fn midi_pause_playback(state: State<AppState>) -> Result<(), String> {
    if let Some(p) = state.midi_player.read().as_ref() {
        p.pause();
    }
    Ok(())
}

#[tauri::command]
pub fn midi_resume_playback(state: State<AppState>) -> Result<(), String> {
    if let Some(p) = state.midi_player.read().as_ref() {
        p.resume();
    }
    Ok(())
}

#[tauri::command]
pub fn midi_seek(state: State<AppState>, position_ms: u64) -> Result<(), String> {
    if let Some(p) = state.midi_player.read().as_ref() {
        p.seek_to(position_ms * 1000);
        // Veiligheid: alles stil op de nieuwe positie, buiten de wachtrij om
        // (zie midi_stop_playback).
        state.paniek();
    }
    Ok(())
}

#[tauri::command]
pub fn midi_set_speed(state: State<AppState>, speed: f32) -> Result<(), String> {
    if let Some(p) = state.midi_player.read().as_ref() {
        p.set_speed(speed);
    }
    Ok(())
}

#[tauri::command]
pub fn midi_player_status(state: State<AppState>) -> Result<MidiPlayerStatus, String> {
    let player = state.midi_player.read();
    let p = match player.as_ref() {
        Some(p) => p,
        None => return Ok(MidiPlayerStatus {
            state: "stopped".to_string(),
            position_ms: 0,
            duration_ms: 0,
            loaded: false,
        }),
    };
    let s = match p.state() {
        vpo_midi::PlayerState::Stopped => "stopped",
        vpo_midi::PlayerState::Playing => "playing",
        vpo_midi::PlayerState::Paused => "paused",
    };
    Ok(MidiPlayerStatus {
        state: s.to_string(),
        position_ms: p.position_micros() / 1000,
        duration_ms: p.duration_micros() / 1000,
        loaded: p.is_loaded(),
    })
}

/// Lijst van sample rates die het ACTUEEL gebruikte audio-device ondersteunt.
/// Onder ASIO wordt bewust NIET geënumereerd (een verse cpal-host exit de
/// spelende driver — zie query_audio_channel_count); daar geldt de rate uit het
/// ASIO-configuratiepaneel, dus geven we de lopende rate terug.
#[tauri::command]
pub fn query_supported_sample_rates(state: State<AppState>) -> Result<Vec<u32>, String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let (host_name, device_name, live_rate) = {
        let ap = state.audio_player.read();
        match ap.as_ref() {
            Some(p) => (p.current_host.read().clone(), p.current_device.read().clone(), *p.sample_rate.read()),
            None => (String::new(), String::new(), 0u32),
        }
    };
    if host_name.eq_ignore_ascii_case("asio") {
        return Ok(if live_rate > 0 { vec![live_rate] } else { Vec::new() });
    }
    let host = crate::audio::resolve_host(if host_name.is_empty() { None } else { Some(&host_name) });
    let device = (!device_name.is_empty())
        .then(|| {
            host.output_devices().ok().and_then(|mut devs| {
                devs.find(|d| d.name().map(|n| n == device_name).unwrap_or(false))
            })
        })
        .flatten()
        .or_else(|| host.default_output_device())
        .ok_or_else(|| "Geen output audio-device gevonden".to_string())?;

    let configs = device.supported_output_configs()
        .map_err(|e| format!("Kan ondersteunde configs niet ophalen: {}", e))?;

    let mut rates: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
    for cfg in configs {
        let min = cfg.min_sample_rate().0;
        let max = cfg.max_sample_rate().0;
        // Voeg gangbare rates toe die binnen min..=max vallen
        for &candidate in &[44100u32, 48000, 88200, 96000, 176400, 192000] {
            if candidate >= min && candidate <= max {
                rates.insert(candidate);
            }
        }
        // Plus de min/max zelf voor edge-cases
        rates.insert(min);
        rates.insert(max);
    }

    Ok(rates.into_iter().collect())
}

/// Koppel omschakelen (kern van het Tauri-commando toggle_coupler; ook voor de
/// afstandsbediening). Controleert eerst of de koppel bestaat, zodat een
/// willekeurige string nooit in active_couplers belandt.
pub fn toggle_coupler_inner(state: &AppState, coupler_id: &str) -> Result<bool, String> {
    let exists = state.loaded_organ_info.read().as_ref()
        .and_then(|o| o.couplers.as_ref())
        .map(|list| list.iter().any(|c| c.id == coupler_id))
        .unwrap_or(false);
    if !exists {
        return Err(format!("Onbekende koppel: {}", coupler_id));
    }
    info!("Toggle coupler: {}", coupler_id);
    let couplers_before: Vec<String> = state.active_couplers.read().clone();
    let active = state.toggle_coupler(coupler_id);
    // Schakelklik van de set, net als bij een register alleen bij los bedienen en niet bij het oproepen van een combinatie.
    if let Some(plaats) = crate::ruimte::klik_koppel(coupler_id) {
        state.send_audio_command(AudioCommand::PlayStopClick { internal_stop_id: plaats, is_attack: active });
    }
    state.note_manual_change(coupler_id);

    // Update coupler active state in organ info
    {
        let mut organ = state.loaded_organ_info.write();
        if let Some(ref mut o) = *organ {
            if let Some(ref mut couplers) = o.couplers {
                if let Some(c) = couplers.iter_mut().find(|c| c.id == coupler_id) {
                    c.active = active;
                }
            }
        }
    }

    // Stemmen synchroniseren met de nieuwe koppelstand: weggevallen routes
    // loslaten (anders hangers bij ingedrukte toetsen), nieuwe routes meeklinken.
    let couplers_after: Vec<String> = state.active_couplers.read().clone();
    state.sync_coupler_voices(&couplers_before, &couplers_after);

    Ok(active)
}

/// Toggle a coupler on/off
#[tauri::command]
pub fn toggle_coupler(state: State<AppState>, coupler_id: String) -> Result<bool, String> {
    toggle_coupler_inner(&state, &coupler_id)
}

/// Set all active couplers at once (for preset recall)
#[tauri::command]
pub fn set_active_couplers(state: State<AppState>, coupler_ids: Vec<String>) -> Result<(), String> {
    set_active_couplers_inner(&state, coupler_ids)
}

/// Kern van set_active_couplers (setzer/General Cancel), ook voor de test-API
/// (POST /couplers/set).
pub fn set_active_couplers_inner(state: &AppState, coupler_ids: Vec<String>) -> Result<(), String> {
    info!("set_active_couplers: {:?}", coupler_ids);
    let couplers_before: Vec<String> = state.active_couplers.read().clone();
    state.set_active_couplers(coupler_ids.clone());
    // Alle betrokken koppels zijn vanaf nu handmatig (trede-claim vervalt) —
    // ook koppels die de preset bevat én de trede al had geclaimd.
    for id in couplers_before.iter().chain(coupler_ids.iter()) {
        state.note_manual_change(id);
    }
    // Setzer/GC: de UI zet eerst de registers en dan de koppels; pas hier kan
    // de laatste (koppel-)claim verdwenen zijn (0.7.44, review P1).
    state.crescendo_herstart_indien_claims_leeg();

    // Update coupler active states in organ info
    {
        let mut organ = state.loaded_organ_info.write();
        if let Some(ref mut o) = *organ {
            if let Some(ref mut couplers) = o.couplers {
                for c in couplers.iter_mut() {
                    c.active = coupler_ids.contains(&c.id);
                }
            }
        }
    }

    // Stemmen synchroniseren met de nieuwe koppelstand (preset/crescendo vanuit
    // de UI): weggevallen routes loslaten — anders blijven gekoppelde stemmen
    // hangen wanneer een preset of trap de koppels wisselt met ingedrukte toetsen.
    state.sync_coupler_voices(&couplers_before, &coupler_ids);

    Ok(())
}

// ============ Swell Box (Zwelkast) Commands ============

/// Set division volume from UI (LED slider click)
#[tauri::command]
pub fn set_division_volume(state: State<AppState>, division: String, volume: f32) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    if let Some(ref o) = *organ {
        if let Some(idx) = o.divisions.iter().position(|d| d.name == division) {
            state.set_division_gain(idx as u8, volume.clamp(0.0, 1.0));
            return Ok(());
        }
    }
    Err(format!("Division not found: {}", division))
}

/// Get all division volumes (for LED display polling)
#[tauri::command]
pub fn get_division_volumes(state: State<AppState>) -> Vec<DivisionVolumeDto> {
    let organ = state.loaded_organ_info.read();
    let gains = state.get_division_gains();
    match *organ {
        Some(ref o) => o.divisions.iter().enumerate().map(|(i, d)| {
            DivisionVolumeDto {
                division: d.name.clone(),
                volume: gains.get(i).copied().unwrap_or(1.0),
            }
        }).collect(),
        None => Vec::new(),
    }
}

/// Configure tremulant LFO for a division (fallback when no trem samples)
#[tauri::command]
pub fn set_tremulant_lfo(state: State<AppState>, division: String, active: bool, rate: f32, amp_depth: f32, pitch_depth: f32) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    if let Some(ref o) = *organ {
        if let Some(idx) = o.divisions.iter().position(|d| d.name == division) {
            // Spiegel voor de afstandsbediening (GET /state).
            zet_tremulantstand(&state, o, &division, active);
            state.send_audio_command(AudioCommand::SetTremulantLFO {
                division_index: idx as u8,
                active,
                rate: rate.clamp(3.0, 10.0),
                amp_depth: amp_depth.clamp(0.0, 0.3),
                pitch_depth: pitch_depth.clamp(0.0, 50.0),
            });
            return Ok(());
        }
    }
    Err(format!("Division not found: {}", division))
}

/// Bewaar de tremulant-LFO-config van een divisie voor per-orgel opslag (beschikbaarheid +
/// parameters; NIET de live aan/uit-stand). Stuurt zelf geen audio — set_tremulant_lfo doet dat.
#[tauri::command]
pub fn persist_tremulant_config(state: State<AppState>, division: String, enabled: bool, rate: f32, amp_depth: f32, pitch_depth: f32) -> Result<(), String> {
    state.division_tremulants.write().insert(division, (enabled, rate, amp_depth, pitch_depth));
    Ok(())
}

/// Publiceer de indeling van de afstandsbediening (welke divisies/registers/
/// koppels en welke onderdelen het externe scherm toont). Alleen het
/// HOOFDVENSTER schrijft dit (single writer, zoals de andere gedeelde
/// UI-voorkeuren); de waarde wordt met de orgel-instellingen bewaard.
/// Mirror-only: er gaat geen audio-commando uit.
#[tauri::command]
pub fn set_remote_layout(state: State<AppState>, layout: library::RemoteLayoutSaved) -> Result<(), String> {
    set_remote_layout_inner(&state, layout);
    Ok(())
}

/// Kern van set_remote_layout — ook gebruikt door de test-API.
pub fn set_remote_layout_inner(state: &AppState, layout: library::RemoteLayoutSaved) {
    state.set_remote_layout_mirror(Some(layout));
}

/// De diepten die bij een karakter horen: (stoot, kanaal, doffer, verschil,
/// tongwerk apart). Neutraal = magazijnbalg met ventilator: alles half zo
/// diep en een kort, wijd kanaal. Hollands = spaanbalgen en lange kanalen.
pub fn wind_karakter_waarden(karakter: u8) -> (f32, f32, f32, f32, bool) {
    match karakter {
        0 => (0.5, 0.2, 0.3, 0.5, true),
        1 => (1.2, 0.8, 0.7, 1.0, true),
        _ => (1.2, 0.8, 0.7, 1.0, true),
    }
}

/// Van de opgeslagen groepsconfig (schuiven in procenten) naar wat de
/// audiothread wil (fracties). Bij karakter 'eigen' tellen de eigen diepten,
/// anders die van het karakter.
pub fn wind_instelling_van(cfg: &library::WindGroupConfigSaved) -> vpo_audio::WindInstelling {
    let (stoot, kanaal, doffer, verschil, tongwerk) = if cfg.karakter == 2 {
        (cfg.stoot, cfg.kanaal, cfg.doffer, cfg.verschil, cfg.tongwerk_apart)
    } else {
        wind_karakter_waarden(cfg.karakter)
    };
    vpo_audio::WindInstelling {
        enabled: cfg.enabled,
        reservoir_size: cfg.reservoir_size,
        damping: cfg.damping,
        max_sag: cfg.max_sag / 100.0,
        stoot: stoot.clamp(0.0, 2.0),
        kanaal: kanaal.clamp(0.0, 1.0),
        doffer: doffer.clamp(0.0, 1.0),
        verschil: verschil.clamp(0.0, 1.0),
        tongwerk_apart: tongwerk,
    }
}

/// Bewaar de wind-model-config van een wind-groep voor per-orgel opslag. Stuurt zelf geen audio
/// — set_wind_model doet dat. `config.group` = wind-groep-index (0..31).
///
/// Let op: `max_sag` staat hier in PROCENT (zoals de schuif in het scherm);
/// `wind_instelling_van` deelt door 100 voor de audiothread.
#[tauri::command]
pub fn persist_wind_group_config(state: State<AppState>, config: library::WindGroupConfigSaved) -> Result<(), String> {
    state.wind_group_configs.write().insert(config.group, config);
    Ok(())
}

/// Windmodel van de groep waarin deze divisie zit instellen (audio).
#[tauri::command]
pub fn set_wind_model(state: State<AppState>, division: String, config: library::WindGroupConfigSaved) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    if let Some(ref o) = *organ {
        if let Some(idx) = o.divisions.iter().position(|d| d.name == division) {
            // Vertaal divisie-index naar groep-index via de huidige toewijzing.
            let group = state.division_wind_groups.read()
                .get(idx).copied().unwrap_or(idx as u8);
            state.send_audio_command(AudioCommand::SetWindModel {
                division_index: group, // audio thread interpreteert dit als groep-index
                instelling: wind_instelling_van(&config),
            });
            return Ok(());
        }
    }
    Err(format!("Division not found: {}", division))
}

/// Wijs een divisie aan een wind-groep toe (0..31).
/// Default identity: divisie i hoort bij groep i.
/// Twee divisies met dezelfde groep delen één wind-reservoir.
#[tauri::command]
pub fn set_division_wind_group(state: State<AppState>, division: String, group: u8) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    if let Some(ref o) = *organ {
        if let Some(idx) = o.divisions.iter().position(|d| d.name == division) {
            let clamped = group.min(31);
            {
                let mut wg = state.division_wind_groups.write();
                if idx < wg.len() {
                    wg[idx] = clamped;
                }
            }
            state.send_audio_command(AudioCommand::SetDivisionWindGroup {
                division_index: idx as u8,
                group: clamped,
            });
            return Ok(());
        }
    }
    Err(format!("Division not found: {}", division))
}

/// Lees per-divisie wind-groep toewijzing (in volgorde van organ.divisions).
#[tauri::command]
pub fn get_division_wind_groups(state: State<AppState>) -> Vec<u8> {
    state.division_wind_groups.read().clone()
}

/// Lees het aantal actieve wind-groepen (1..8).
#[tauri::command]
pub fn get_num_wind_groups(state: State<AppState>) -> u8 {
    *state.num_wind_groups.read()
}

/// Stel het aantal actieve wind-groepen in (1..8).
/// Divisies die boven het max liggen worden teruggeklemd naar de hoogste geldige groep.
#[tauri::command]
pub fn set_num_wind_groups(state: State<AppState>, count: u8) -> Result<(), String> {
    let clamped = count.clamp(1, 8);
    *state.num_wind_groups.write() = clamped;
    // Clamp bestaande toewijzingen naar het nieuwe max
    let mut wg = state.division_wind_groups.write();
    let max_idx = clamped - 1;
    for slot in wg.iter_mut() {
        if *slot > max_idx {
            *slot = max_idx;
        }
    }
    // Stuur de aangepaste toewijzingen naar de audio thread
    let snapshot: Vec<u8> = wg.clone();
    drop(wg);
    for (i, &grp) in snapshot.iter().enumerate() {
        state.send_audio_command(AudioCommand::SetDivisionWindGroup {
            division_index: i as u8,
            group: grp,
        });
    }
    Ok(())
}

/// Configure swell box parameters for a division
#[tauri::command]
pub fn set_swell_config(state: State<AppState>, division: String, min_db: f32, filter_cutoff: f32) -> Result<(), String> {
    let organ = state.loaded_organ_info.read();
    if let Some(ref o) = *organ {
        if let Some(idx) = o.divisions.iter().position(|d| d.name == division)
            .or_else(|| crate::acoustics::enclosure_index_from_name(&division, o.acoustics.as_ref()).map(|i| i as usize))
        {
            // 0.9.49: clamp-ondergrens −30 → −24 dB. −30 dB maakt een deel van
            // de pedaalweg praktisch stil (tot ~g=0.5 blijft volume onder
            // −12 dB), wat als "eerste stuk doet niets" voelt. −24 dB geeft
            // onderaan nog hoorbaar fond zonder de forte-vol kop te breken.
            let mdb = min_db.clamp(-24.0, -5.0);
            let cutoff = filter_cutoff.clamp(200.0, 5000.0);
            state.send_audio_command(AudioCommand::SetSwellConfig {
                division_index: idx as u8,
                min_db: mdb,
                filter_cutoff_closed: cutoff,
            });
            // Per-orgel opslag-spiegel (verzameld door do_save_organ_settings).
            state.division_swell_configs.write().insert(division.clone(), (mdb, cutoff));
            return Ok(());
        }
    }
    Err(format!("Division not found: {}", division))
}

/// Learn swell pedal MIDI binding for a division
#[tauri::command]
pub fn learn_swell_pedal(state: State<AppState>, division: String) -> Result<Option<SwellBindingDto>, String> {
    let organ = state.loaded_organ_info.read();
    let division_index = match *organ {
        // Zwelkast uit de akoestische configuratie (0.8.92): enclosure:<id> → 128 + slot.
        Some(ref o) => o.divisions.iter().position(|d| d.name == division)
            .or_else(|| crate::acoustics::enclosure_index_from_name(&division, o.acoustics.as_ref()).map(|i| i as usize)),
        None => None,
    };
    drop(organ);

    let idx = division_index.ok_or_else(|| format!("Division not found: {}", division))?;
    info!("Learning swell pedal for {} (index={})", division, idx);

    let result = state.learn_swell_pedal(&division, idx as u8)?;
    Ok(result.map(|b| SwellBindingDto {
        division: b.division_name,
        channel: b.channel,
        cc_num: b.cc_num,
        min_val: b.min_val,
        max_val: b.max_val,
        invert: b.invert,
    }))
}

/// Clear swell pedal MIDI binding for a division
#[tauri::command]
pub fn clear_swell_binding(state: State<AppState>, division: String) {
    info!("Clearing swell binding for {}", division);
    state.clear_swell_binding(&division);
}

/// Get all swell pedal bindings
#[tauri::command]
pub fn get_swell_bindings(state: State<AppState>) -> Vec<SwellBindingDto> {
    state.get_swell_bindings().into_iter().map(|b| SwellBindingDto {
        division: b.division_name,
        channel: b.channel,
        cc_num: b.cc_num,
        min_val: b.min_val,
        max_val: b.max_val,
        invert: b.invert,
    }).collect()
}

/// Zet/wissel het spiegelbeeld (invert) voor de zwelpedaal van één divisie.
#[tauri::command]
pub fn set_swell_invert(state: State<AppState>, division: String, invert: bool) -> Result<(), String> {
    let mut bindings = state.get_swell_bindings();
    let mut found = false;
    for b in bindings.iter_mut() {
        if b.division_name == division { b.invert = invert; found = true; }
    }
    if !found { return Err(format!("Geen zwelbinding voor {}", division)); }
    state.set_swell_bindings_replace(bindings);
    state.zwel_hertoepassen(&division); // meteen hoorbaar, niet pas bij de volgende beweging
    Ok(())
}

/// Zet/wissel het spiegelbeeld (invert) voor de generaal-crescendo pedaal.
#[tauri::command]
pub fn set_crescendo_invert(state: State<AppState>, invert: bool) -> Result<(), String> {
    let mut b = state.crescendo_binding.write();
    match *b {
        Some((ch, cc, mn, mx, _)) => { *b = Some((ch, cc, mn, mx, invert)); Ok(()) }
        None => Err("Nog geen crescendo-binding".to_string()),
    }
}

/// Stel het CC-bereik (min/max pedaalstand) voor de generaal-crescendo handmatig in.
#[tauri::command]
pub fn set_crescendo_range(state: State<AppState>, min_val: u8, max_val: u8) -> Result<(), String> {
    let mut b = state.crescendo_binding.write();
    match *b {
        Some((ch, cc, _, _, invert)) => { *b = Some((ch, cc, min_val.min(127), max_val.min(127), invert)); Ok(()) }
        None => Err("Nog geen crescendo-binding".to_string()),
    }
}

/// Stel het CC-bereik (min/max pedaalstand) voor de zwelpedaal van één divisie handmatig in.
/// De MIDI-thread leest min/max live per CC-bericht, dus de wijziging werkt direct.
#[tauri::command]
pub fn set_swell_range(state: State<AppState>, division: String, min_val: u8, max_val: u8) -> Result<(), String> {
    // Geordend: bij min > max werd de zwel een stapfunctie.
    let (lo, hi) = (min_val.min(max_val).min(127), max_val.max(min_val).min(127));
    let mut bindings = state.get_swell_bindings();
    let mut found = false;
    for b in bindings.iter_mut() {
        if b.division_name == division { b.min_val = lo; b.max_val = hi; found = true; }
    }
    if !found { return Err(format!("Geen zwelbinding voor {}", division)); }
    state.set_swell_bindings_replace(bindings);
    state.zwel_hertoepassen(&division);
    Ok(())
}

/// Lees de crescendo-binding (channel, cc, min, max, invert).
#[tauri::command]
pub fn get_crescendo_binding(state: State<AppState>) -> Option<(u8, u8, u8, u8, bool)> {
    *state.crescendo_binding.read()
}

// ============ Helper functions ============

/// Build a mapping from internal stop_id → division index
/// Used by the audio thread for per-division gain (swell box)
fn build_stop_division_map(divisions: &[DivisionDto]) -> std::collections::HashMap<u32, u8> {
    let mut map = std::collections::HashMap::new();
    for (div_idx, division) in divisions.iter().enumerate() {
        for stop in &division.stops {
            map.insert(stop.internal_stop_id, div_idx as u8);
        }
    }
    map
}

/// Windprofiel per stop (familie + voetmaat, 0.7.51) en per divisie het
/// verbruik van haar "pleno": alle registers op een vierklank een octaaf
/// boven de laagste toets. Dat pleno is de referentie voor "vol werk", zodat
/// een kistorgel en een domorgel bij hún pleno even ver inzakken.
fn build_stop_wind_profiles(divisions: &[DivisionDto])
    -> (std::collections::HashMap<u32, vpo_audio::StopWindProfiel>, [f32; 32])
{
    let mut map = std::collections::HashMap::new();
    let mut pleno = [0.0f32; 32];
    for (div_idx, division) in divisions.iter().enumerate() {
        // Een pedaal (korte omvang) speelt geen vierklank in het tenor: "vol
        // werk" is daar twee noten in het groot octaaf (C, F, G, c, elk half);
        // een manuaal een vierklank een octaaf boven de laagste toets.
        let omvang = division.stops.iter()
            .map(|s| s.last_midi_note.saturating_sub(s.first_midi_note))
            .max().unwrap_or(0);
        let pedaal = omvang < 40;
        let (intervallen, gewicht): ([i32; 4], f32) = if pedaal { ([0, 5, 7, 12], 0.5) } else { ([12, 16, 19, 24], 1.0) };
        for stop in &division.stops {
            let familie = vpo_audio::familie_van_naam(&stop.name, stop.is_reed);
            let mut voet = if stop.pitch.trim().is_empty() { stop.wind_voet } else { vpo_audio::voet_uit_pitch(&stop.pitch) };
            // Het aantal koren staat sinds 0.7.66 in een eigen veld (uit de
            // naam of het JM-Rec-manifest gehaald, niet meer uit de naam die nu
            // zonder aantal is).
            let mut koren = stop.koren.map(|k| k.max).unwrap_or(1);
            if familie == vpo_audio::PijpFamilie::Mixtuur {
                // Sets zonder voetmaat (GrandOrgue zonder HarmonicNumber, of een
                // mengwerk zonder bruikbare voetmaat) geven "8'" of niets terug;
                // een mixtuur klinkt op de hoogste koorpijp, niet op 8'.
                if voet > 4.0 { voet = if pedaal { 4.0 } else { 2.0 }; }
                // Niets bekend → 4, de gewone mixtuur.
                if stop.koren.is_none() { koren = 4; }
            }
            let profiel = vpo_audio::StopWindProfiel { familie, voet, koren };
            map.insert(stop.internal_stop_id, profiel);
            if div_idx < 32 {
                let laag = stop.first_midi_note.max(24) as i32;
                let hoog = stop.last_midi_note.max(stop.first_midi_note) as i32;
                for interval in intervallen {
                    let noot = (laag + interval).min(hoog).clamp(0, 127) as u8;
                    pleno[div_idx] += gewicht * vpo_audio::verbruik_van_pijp(&profiel, noot);
                }
            }
        }
    }
    (map, pleno)
}

/// Detect reed (tongwerk) stops by name
fn is_reed_stop(name: &str) -> bool {
    let lower = name.to_lowercase();
    // "Dulciana" en "Dulcet" (strijkers) bevatten "dulcian": geen tongwerk.
    if lower.contains("dulciana") || lower.contains("dulcet") { return false; }
    // Dutch, German, French, English reed stop names
    // "tompet(a)" (0.8.72): zeldzame typo bij een Spaanse Chamade — bv.
    // Rotterdam's "CB Tompeta brillante" (zonder r). Blijft tongwerk.
    lower.contains("trompet") || lower.contains("trumpet") || lower.contains("tompet") ||
    lower.contains("cornopean") || lower.contains("tromba") || lower.contains("ophicleide") ||
    lower.contains("euphonium") || lower.contains("bassetto") || lower.contains("zink") ||
    lower.contains("schalmey") ||
    lower.contains("bazuin") || lower.contains("posaune") ||
    lower.contains("hobo") || lower.contains("oboe") || lower.contains("hautbois") ||
    lower.contains("schalmei") || lower.contains("chalumeau") ||
    lower.contains("cromorne") || lower.contains("cromhorne") || lower.contains("krummhorn") ||
    lower.contains("fagot") || lower.contains("basson") || lower.contains("bassoon") ||
    lower.contains("dulcian") || lower.contains("dulciaan") ||
    lower.contains("ranket") || lower.contains("regal") ||
    lower.contains("bombard") || lower.contains("tuba") ||
    lower.contains("clairon") || lower.contains("clarion") ||
    lower.contains("trompette") || lower.contains("clarinette") || lower.contains("clarinet") ||
    lower.contains("vox humana") || lower.contains("voix humaine") ||
    lower.contains("serpent") || lower.contains("musette")
}

/// Registergroep (registertinten) en pijpfamilie (sorteerlijst,
/// afstandsbediening) van één register, als sleutels voor de UI (0.7.69).
/// Verving get_stop_color, dat alleen Nederlandse namen kende.
fn groep_en_familie(naam: &str, pitch: &str, wind_voet: f32, mengwerk: bool, koren: Option<&Koren>,
                    reed: bool, percussief: bool, pedaal: bool) -> (&'static str, &'static str) {
    use vpo_audio::{familie_van_naam, groep_voor_register, PijpFamilie, RegisterGroep};
    let groep = groep_voor_register(naam, pitch, wind_voet, mengwerk, koren.map(|k| k.max), reed, percussief, pedaal);
    let familie = if mengwerk { PijpFamilie::Mixtuur } else { familie_van_naam(naam, reed) };
    // De familie volgt de groep waar die slimmer is: een Kornett 5fach is
    // een mengwerk, een pedaal-Cornet 4' een tongwerk.
    let familie = match (groep, familie) {
        (RegisterGroep::Tongwerk, _) => PijpFamilie::Tongwerk,
        (RegisterGroep::Vulstem, PijpFamilie::Tongwerk) => PijpFamilie::Mixtuur,
        (_, f) => f,
    };
    (groep.sleutel(), familie.sleutel())
}

fn roman_numeral(n: usize) -> &'static str {
    match n {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        6 => "VI",
        7 => "VII",
        8 => "VIII",
        _ => "",
    }
}

/// Build the organ's REAL couplers from the parsed definition: each manual's
/// referenced couplers (GrandOrgue `CouplerDef`; the Hauptwerk importer fills the
/// same structures from its KeyAction routing). IDs are prefixed `real_coupler_`
/// so the UI shows them by default. Returns empty when the source defines no
/// couplers — the caller then falls back to the generic `generate_couplers`.
fn build_couplers_from_definition(definition: &OrganDefinition) -> Vec<CouplerDto> {
    let mut couplers = Vec::new();
    let mut action_code: u32 = 100;
    for manual in &definition.manuals {
        let src_name = manual.name.clone();
        for cid in &manual.coupler_ids {
            let cdef = match definition.couplers.iter().find(|c| c.number == *cid) {
                Some(c) => c,
                None => continue,
            };
            let dest_name = definition.manuals.iter()
                .find(|m| m.number == cdef.destination_manual)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| src_name.clone());
            let offset = cdef.destination_keyshift;
            // Melodie-/baskoppel uit de definitie (GrandOrgue CouplerType,
            // CODM-koppelcode): de engine kiest dan alleen de hoogste of
            // laagste noot. Anders bepaalt de toonsprong het soort.
            // Unison Off (GrandOrgue UnisonOff=Y, CODM-code x1 op het eigen
            // klavier): geen route, maar de directe route van de divisie uit.
            let coupler_type = if cdef.unison_off { "unison_off" }
                else if cdef.melodie_of_bas { if cdef.melodie { "melody" } else { "bass" } }
                else if offset >= 12 { "super" }
                else if offset <= -12 { "sub" }
                else { "unison" };
            // Many ODFs name couplers generically ("Coupler 1"); replace those with
            // a descriptive "source + destination" label (matching the app's own
            // coupler naming), keeping any meaningful ODF name as-is.
            let raw = cdef.name.trim();
            let rl = raw.to_lowercase();
            let is_generic = raw.is_empty()
                || rl.strip_prefix("coupler").is_some_and(|r| r.trim().chars().all(|c| c.is_ascii_digit()))
                || rl.strip_prefix("koppel").is_some_and(|r| r.trim().chars().all(|c| c.is_ascii_digit()));
            let suffix = if offset >= 12 { " 4'" } else if offset <= -12 { " 16'" } else { "" };
            let name = if is_generic {
                format!("{}{}\n+\n{}", src_name, suffix, dest_name)
            } else if offset == 0 {
                zonder_unison_voetmaat(raw)
            } else {
                raw.to_string()
            };
            couplers.push(CouplerDto {
                id: format!("real_coupler_{}", cdef.number),
                name,
                source_division: src_name.clone(),
                destination_division: dest_name,
                active: false,
                display_in_division: src_name.clone(),
                midi_action_code: coupler_action(action_code - 100),
                coupler_type: coupler_type.into(),
                pitch_offset: offset,
                speciaal: cdef.unison_off || cdef.melodie_of_bas,
                cascade_toegestaan: cdef.cascade_toegestaan, puls_ms: 0,
            });
            action_code = action_code.saturating_add(1);
        }
    }
    couplers
}

/// Koppel op gelijke toon: een "8" of "8'" achter de naam zegt niets
/// ("Grt. Ped.8" → "Grt. Ped."). Alleen een losstaande 8, geen "18".
fn zonder_unison_voetmaat(naam: &str) -> String {
    let n = naam.trim_end();
    let zonder_teken = n.trim_end_matches(['\'', '\u{2032}', '\u{2019}']);
    if let Some(kop) = zonder_teken.strip_suffix('8') {
        if !kop.trim().is_empty() && !kop.ends_with(|c: char| c.is_ascii_digit()) {
            return kop.trim_end().to_string();
        }
    }
    n.to_string()
}

/// Generate couplers based on division structure
fn generate_couplers(divisions: &[DivisionDto]) -> Vec<CouplerDto> {
    let mut couplers = Vec::new();
    let mut action_code: u32 = 100;

    // Het pedaal: het veld is_pedal, en anders (oude DTO's) de naam.
    let pedal_idx = divisions.iter().position(|d| d.is_pedal).or_else(|| divisions.iter().position(|d| {
        let lower = d.name.to_lowercase();
        lower.contains("pedal") || lower.contains("pedaal")
    }));

    // Manual (non-pedal) divisions
    let manual_indices: Vec<usize> = (0..divisions.len())
        .filter(|&i| Some(i) != pedal_idx)
        .collect();

    // Pedal couplers: pedal keyboard → each manual's stops
    if let Some(ped_idx) = pedal_idx {
        let ped_name = &divisions[ped_idx].name;
        for &man_idx in &manual_indices {
            let man_name = &divisions[man_idx].name;
            let id = format!("coupler_{}_{}",
                man_name.to_lowercase().replace(' ', "_"),
                ped_name.to_lowercase().replace(' ', "_"));
            couplers.push(CouplerDto {
                id,
                name: format!("{}\n+\n{}", ped_name, man_name),
                source_division: ped_name.clone(),
                destination_division: man_name.clone(),
                active: false,
                display_in_division: ped_name.clone(),
                midi_action_code: coupler_action(action_code - 100),
                coupler_type: "unison".into(),
                pitch_offset: 0,
                speciaal: false,
            cascade_toegestaan: true, puls_ms: 0,});
            action_code = action_code.saturating_add(1);
        }
    }

    // Manual couplers: each manual → each other manual (unison)
    for &src_idx in &manual_indices {
        for &dest_idx in &manual_indices {
            if src_idx == dest_idx { continue; }
            let src_name = &divisions[src_idx].name;
            let dest_name = &divisions[dest_idx].name;
            let id = format!("coupler_{}_{}",
                dest_name.to_lowercase().replace(' ', "_"),
                src_name.to_lowercase().replace(' ', "_"));
            couplers.push(CouplerDto {
                id,
                name: format!("{}\n+\n{}", src_name, dest_name),
                source_division: src_name.clone(),
                destination_division: dest_name.clone(),
                active: false,
                display_in_division: src_name.clone(),
                midi_action_code: coupler_action(action_code - 100),
                coupler_type: "unison".into(),
                pitch_offset: 0,
                speciaal: false,
            cascade_toegestaan: true, puls_ms: 0,});
            action_code = action_code.saturating_add(1);
        }
    }

    // Super-octave couplers (+12 semitones / 4') for each manual pair
    for &src_idx in &manual_indices {
        for &dest_idx in &manual_indices {
            if src_idx == dest_idx { continue; }
            let src_name = &divisions[src_idx].name;
            let dest_name = &divisions[dest_idx].name;
            let id = format!("coupler_super_{}_{}",
                dest_name.to_lowercase().replace(' ', "_"),
                src_name.to_lowercase().replace(' ', "_"));
            couplers.push(CouplerDto {
                id,
                name: format!("{} 4'\n+\n{}", src_name, dest_name),
                source_division: src_name.clone(),
                destination_division: dest_name.clone(),
                active: false,
                display_in_division: src_name.clone(),
                midi_action_code: coupler_action(action_code - 100),
                coupler_type: "super".into(),
                pitch_offset: 12,
                speciaal: false,
            cascade_toegestaan: true, puls_ms: 0,});
            action_code = action_code.saturating_add(1);
        }
    }

    // Sub-octave couplers (-12 semitones / 16') for each manual pair
    for &src_idx in &manual_indices {
        for &dest_idx in &manual_indices {
            if src_idx == dest_idx { continue; }
            let src_name = &divisions[src_idx].name;
            let dest_name = &divisions[dest_idx].name;
            let id = format!("coupler_sub_{}_{}",
                dest_name.to_lowercase().replace(' ', "_"),
                src_name.to_lowercase().replace(' ', "_"));
            couplers.push(CouplerDto {
                id,
                name: format!("{} 16'\n+\n{}", src_name, dest_name),
                source_division: src_name.clone(),
                destination_division: dest_name.clone(),
                active: false,
                display_in_division: src_name.clone(),
                midi_action_code: coupler_action(action_code - 100),
                coupler_type: "sub".into(),
                pitch_offset: -12,
                speciaal: false,
            cascade_toegestaan: true, puls_ms: 0,});
            action_code = action_code.saturating_add(1);
        }
    }

    // Intra-manual super/sub octave couplers (self-coupling at different pitch)
    for &man_idx in &manual_indices {
        let name = &divisions[man_idx].name;
        let lower = name.to_lowercase().replace(' ', "_");
        // Super 4'
        couplers.push(CouplerDto {
            id: format!("coupler_super_{0}_{0}", lower),
            name: format!("{} 4'", name),
            source_division: name.clone(),
            destination_division: name.clone(),
            active: false,
            display_in_division: name.clone(),
            midi_action_code: coupler_action(action_code - 100),
            coupler_type: "super".into(),
            pitch_offset: 12,
            speciaal: false,
        cascade_toegestaan: true, puls_ms: 0,});
        action_code = action_code.saturating_add(1);
        // Sub 16'
        couplers.push(CouplerDto {
            id: format!("coupler_sub_{0}_{0}", lower),
            name: format!("{} 16'", name),
            source_division: name.clone(),
            destination_division: name.clone(),
            active: false,
            display_in_division: name.clone(),
            midi_action_code: coupler_action(action_code - 100),
            coupler_type: "sub".into(),
            pitch_offset: -12,
            speciaal: false,
        cascade_toegestaan: true, puls_ms: 0,});
        action_code = action_code.saturating_add(1);
    }

    // Tongwerken Af (T.A.) per division — disables reed stops
    for div in divisions {
        let lower = div.name.to_lowercase().replace(' ', "_");
        couplers.push(CouplerDto {
            id: format!("ta_{}", lower),
            name: format!("T.A. {}", div.name),
            source_division: div.name.clone(),
            destination_division: div.name.clone(),
            active: false,
            display_in_division: div.name.clone(),
            midi_action_code: coupler_action(action_code - 100),
            coupler_type: "ta".into(),
            pitch_offset: 0,
            speciaal: false,
        cascade_toegestaan: true, puls_ms: 0,});
        action_code = action_code.saturating_add(1);
    }

    // Melodiekoppels (solo): de hoogste ingedrukte toets van het ene klavier
    // klinkt mee op de registers van het andere. Tot 0.9.12 koppelde dit een
    // klavier aan zichzelf — dat voegde niets toe, die toets klonk daar al.
    for &src_idx in &manual_indices {
        for &dest_idx in &manual_indices {
            if src_idx == dest_idx { continue; }
            let src_name = &divisions[src_idx].name;
            let dest_name = &divisions[dest_idx].name;
            couplers.push(CouplerDto {
                id: format!("melody_{}_{}",
                    dest_name.to_lowercase().replace(' ', "_"),
                    src_name.to_lowercase().replace(' ', "_")),
                name: format!("Melodie {}\n+\n{}", src_name, dest_name),
                source_division: src_name.clone(),
                destination_division: dest_name.clone(),
                active: false,
                display_in_division: src_name.clone(),
                midi_action_code: coupler_action(action_code - 100),
                coupler_type: "melody".into(),
                pitch_offset: 0,
                speciaal: false,
            cascade_toegestaan: true, puls_ms: 0,});
            action_code = action_code.saturating_add(1);
        }
    }

    // Bass couplers: only lowest held note coupled (per manual → pedal)
    if let Some(ped_idx) = pedal_idx {
        let ped_name = &divisions[ped_idx].name;
        for &man_idx in &manual_indices {
            let man_name = &divisions[man_idx].name;
            let lower = man_name.to_lowercase().replace(' ', "_");
            couplers.push(CouplerDto {
                id: format!("bass_{}_{}", lower, ped_name.to_lowercase().replace(' ', "_")),
                name: format!("Bas\n{}", man_name),
                source_division: man_name.clone(),
                destination_division: ped_name.clone(),
                active: false,
                display_in_division: man_name.clone(),
                midi_action_code: coupler_action(action_code - 100),
                coupler_type: "bass".into(),
                pitch_offset: 0,
                speciaal: false,
            cascade_toegestaan: true, puls_ms: 0,});
            action_code = action_code.saturating_add(1);
        }
    }

    couplers
}

// ============ Custom Organ Commands ============

use vpo_sampler::custom_organ::{CustomOrgan, scan_samples_directory};

/// DTO for custom organ info
#[derive(Debug, Clone, Serialize)]
pub struct CustomOrganDto {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub builder: String,
    pub stop_count: usize,
    pub pipe_count: usize,
}

/// Scan a directory for samples and create a custom organ
#[tauri::command]
pub fn scan_samples(directory: String) -> Result<CustomOrganDto, String> {
    let path = Path::new(&directory);
    if !path.exists() {
        return Err("Directory does not exist".to_string());
    }

    let organ_name = path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Custom Organ".to_string());

    let organ = scan_samples_directory(path, &organ_name)
        .map_err(|e| format!("Failed to scan directory: {}", e))?;

    Ok(CustomOrganDto {
        id: organ.id.clone(),
        name: organ.name.clone(),
        description: organ.description.clone(),
        builder: organ.builder.clone(),
        stop_count: organ.stop_count(),
        pipe_count: organ.pipe_count(),
    })
}

/// Create a new empty custom organ
#[tauri::command]
pub fn create_custom_organ(name: String) -> CustomOrganDto {
    let organ = CustomOrgan::new(&name);
    CustomOrganDto {
        id: organ.id.clone(),
        name: organ.name.clone(),
        description: organ.description.clone(),
        builder: organ.builder.clone(),
        stop_count: organ.stop_count(),
        pipe_count: organ.pipe_count(),
    }
}

/// Save a custom organ to a file
#[tauri::command]
pub fn save_custom_organ(organ_json: String, path: String) -> Result<(), String> {
    let organ: CustomOrgan = serde_json::from_str(&organ_json)
        .map_err(|e| format!("Invalid organ JSON: {}", e))?;

    organ.save(Path::new(&path))
        .map_err(|e| format!("Failed to save organ: {}", e))
}

/// Load a custom organ from a file
#[tauri::command]
pub fn load_custom_organ(path: String) -> Result<String, String> {
    let organ = CustomOrgan::load(Path::new(&path))
        .map_err(|e| format!("Failed to load organ: {}", e))?;

    serde_json::to_string(&organ)
        .map_err(|e| format!("Failed to serialize organ: {}", e))
}

/// Scan a directory and load preload buffers (attack portions) for instant playback
/// Full samples are loaded on-demand in the background when notes are played
/// Async + spawn_blocking — zie load_organ (zelfde UI-freeze-probleem).
#[tauri::command]
pub async fn load_samples_from_directory(state: State<'_, AppState>, directory: String) -> Result<OrganInfoDto, String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || do_load_samples_from_directory(&st, &directory))
        .await
        .map_err(|e| format!("sample-laadtaak mislukt: {}", e))?
}

/// Herbruikbare directory-scan + load voor zowel Tauri commands als test API.
pub fn do_load_samples_from_directory(state: &AppState, directory: &str) -> Result<OrganInfoDto, String> {
    // Serialiseer t.o.v. audio-wissels en andere loads (zie load_switch_gate).
    let _gate = state.load_switch_gate.lock();
    do_load_samples_from_directory_locked(state, directory)
}

/// Variant ZONDER gate — zie do_load_organ_locked (re-entrante lock = deadlock).
pub fn do_load_samples_from_directory_locked(state: &AppState, directory: &str) -> Result<OrganInfoDto, String> {
    // Normaliseer de pad-notatie (zie do_load_organ) — voorkomt dubbele
    // bibliotheek-entries en gesplitste per-orgel-settings. Alleen op Windows.
    let directory = &crate::library::pad_notatie(directory);
    // Ook een samplemap bepaalt zijn eigen vlaggen; anders blijven die van het vorige orgel staan.
    zet_orgelvlaggen_voor(state, directory);
    // Voor een samplemap wordt geen schatting gemaakt: niets tonen in plaats van het getal van het vorige orgel.
    crate::geheugen::zet_laatste_buffers(0);
    // Een samplemap kent geen lijst van registers om weg te laten: niets van het vorige orgel laten staan.
    state.niet_geladen_registers.write().clear();
    state.register_geheugen.write().clear();
    use std::collections::HashMap;
    use std::sync::Arc;
    use rayon::prelude::*;
    use vpo_sampler::{load_audio_preload_ms, PreloadBuffer};
    let preload_ms = crate::audio::preload_ms();

    let path = Path::new(&directory);
    if !path.exists() {
        return Err("Directory does not exist".to_string());
    }

    // JM-Rec (vanaf 3.x) exporteert naast de sample-mappen een .organ-
    // definitie met manualen, registernamen/voettallen, zwelkasten,
    // tremulanten én koppels. De mapscan hieronder leidt alles alleen uit
    // mapnamen af en kent geen koppels — bij zo'n projectmap dus de definitie
    // laden, niet de mappen scannen (melding gebruiker: "koppels en registers
    // komen niet goed over" bij een set uit de nieuwste JM-Rec). Alleen bij
    // precies één .organ in de map zelf; anders blijft het gedrag ongewijzigd
    // (Puttershoek-stijl mappen zonder definitie).
    if let Ok(entries) = std::fs::read_dir(path) {
        drop(entries);
        if let Some((chosen, aantal)) = organ_bestand_in_map(path) {
            // Bij meerdere definities (GrandOrgue-sets leveren vaak varianten
            // zoals "Naam FullImageResolution.organ"): eerst de definitie
            // waarvan de bestandsnaam gelijk is aan de mapnaam, anders de
            // kortste bestandsnaam — varianten voegen een achtervoegsel toe.
            let organ_path = chosen.to_string_lossy().to_string();
            if aantal > 1 {
                warn!("Map bevat {} .organ-bestanden; gekozen: {} (kies anders het gewenste bestand via de .organ-knop)", aantal, organ_path);
            } else {
                info!("Map bevat een .organ-definitie (JM-Rec-export): laden via {}", organ_path);
            }
            return do_load_organ_locked(state, &organ_path);
        }
        // Wel een JM-Rec-project, maar de .organ is (nog) niet geëxporteerd:
        // de mapscan kent geen koppels/voettallen — de gebruiker moet in JM-Rec
        // "Exporteer .organ (JM-Orgue)" doen.
        let has_jmrec_json = std::fs::read_dir(path).ok().into_iter().flatten()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".jm-rec.json"));
        if has_jmrec_json {
            warn!("JM-Rec-projectmap zonder .organ-definitie: mapscan gebruikt (geen koppels/voettallen). Exporteer in JM-Rec via Instellingen → Exporteer .organ (JM-Orgue).");
        }
    }

    let organ_name = path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Custom Organ".to_string());
    // JM-Rec-projectmap zonder .organ: naam/bouwer/plaats uit het manifest,
    // anders zou de mapCODE de bibliotheeknaam worden.
    let (organ_name, organ_builder, organ_location) = match jm_rec_identity_for_dir(path) {
        Some((naam, bouwer, plaats)) => {
            info!("JM-Rec-manifest gevonden: '{}'", naam);
            (naam, bouwer, plaats)
        }
        None => (organ_name, "Custom Samples".to_string(), directory.to_string()),
    };
    // Aantallen koren uit hetzelfde manifest (0.7.66), voor mengwerken waarvan
    // de mapnaam geen aantal draagt.
    let dir_manifest_koren: Option<ManifestKoren> = jm_rec_manifest_in_dir(path).map(|m| jm_rec_koren_van(&m));

    info!("Scanning directory for samples: {}", directory);

    let custom_organ = scan_samples_directory(path, &organ_name)
        .map_err(|e| format!("Failed to scan directory: {}", e))?;

    info!("Found {} stops with {} pipes", custom_organ.stop_count(), custom_organ.pipe_count());

    // Microfoonperspectieven (submappen per stop, 0.7.38): laadplan uit de
    // opgeslagen/runtime-voorkeur; standaard alleen de eerste positie.
    let saved_persp = perspective_prefs_for(state, directory);
    let mut persp = plan_perspectives_custom(&custom_organ, &saved_persp);
    let enabled_labels: std::collections::HashSet<String> = persp.iter()
        .filter(|p| p.enabled)
        .map(|p| p.name.clone())
        .collect();
    let mut rank_layout: HashMap<u32, Vec<(u8, u8)>> = HashMap::new();
    let mut rank_summary: Vec<RankSummary> = Vec::new();

    // Collect all sample paths with their keys
    let mut load_tasks: Vec<((u32, u32), std::path::PathBuf)> = Vec::new();
    // Registers met een `_trem`-map (echte tremulant-opnamen).
    let mut stops_with_trem: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut stop_id_counter = 1u32;
    let mut stop_action_code: u32 = 150; // App action codes; u32 is independent of MIDI message bytes

    // Build organ info for UI
    let mut divisions: Vec<DivisionDto> = Vec::new();

    for (div_idx, division) in custom_organ.divisions.iter().enumerate() {
        let mut stops: Vec<StopDto> = Vec::new();

        for stop in &division.stops {
            let internal_stop_id = stop_id_counter;
            stop_id_counter += 1;

            // Find the first and last MIDI note for THIS stop (not the division).
            // De eerste noot komt ALTIJD uit laag 0 (ook als die positie is
            // uitgeschakeld): de noot→pipe_num-uitlijning van alle lagen hangt
            // eraan. De laatste noot over alle posities.
            let stop_first_note = stop.pipes.first().map(|p| p.midi_note).unwrap_or(36);
            let stop_last_note = stop.pipes.last().map(|p| p.midi_note)
                .into_iter()
                .chain(stop.perspectives.iter().filter_map(|p| p.pipes.last().map(|x| x.midi_note)))
                .max()
                .unwrap_or(96);

            // Lagen: 0 = primair (pipes/tremulant_pipes), i = perspectives[i-1].
            let mut layers: Vec<(u8, Option<&str>, &[vpo_sampler::CustomPipe], &[vpo_sampler::CustomPipe])> = vec![
                (0u8, stop.primary_perspective.as_deref(), stop.pipes.as_slice(),
                 if stop.has_tremulant { stop.tremulant_pipes.as_slice() } else { &[] }),
            ];
            for (i, p) in stop.perspectives.iter().enumerate() {
                layers.push(((i + 1) as u8, Some(p.name.as_str()), p.pipes.as_slice(), p.tremulant_pipes.as_slice()));
            }
            let mut any_trem = false;
            for (layer_idx, label, lpipes, ltrem) in &layers {
                if let Some(l) = label {
                    if !enabled_labels.contains(*l) {
                        continue;
                    }
                }
                let slot = persp.iter()
                    .position(|x| Some(x.name.as_str()) == *label)
                    .map(|i| i as u8 + 1)
                    .unwrap_or(0);
                let mut layer_any = false;
                // Collect sample paths for preloading (dry samples)
                for pipe in lpipes.iter() {
                    if pipe.midi_note < stop_first_note {
                        warn!("Stop '{}' positie {:?}: noot {} ligt onder de eerste noot {} van de primaire positie — overgeslagen",
                              stop.name, label, pipe.midi_note, stop_first_note);
                        continue;
                    }
                    let full_path = path.join(&pipe.sample_path);
                    let base = (pipe.midi_note as u32) - stop_first_note as u32 + 1;
                    load_tasks.push(((internal_stop_id, crate::audio::layer_key(base, *layer_idx)), full_path));
                    layer_any = true;
                }
                // Collect tremulant sample paths (same key mapping as dry)
                for pipe in ltrem.iter() {
                    if pipe.midi_note < stop_first_note {
                        continue;
                    }
                    let full_path = path.join(&pipe.sample_path);
                    let base = (pipe.midi_note as u32) - stop_first_note as u32 + 1;
                    // Zelfde sleutel als droog + TREM_FLAG: NoteOn kiest hem op
                    // de tremulantstand van het register (0.7.39).
                    let key = crate::audio::layer_key(base, *layer_idx) | crate::audio::TREM_FLAG;
                    load_tasks.push(((internal_stop_id, key), full_path));
                    any_trem = true;
                }
                if layer_any {
                    rank_layout.entry(internal_stop_id).or_default().push((*layer_idx, slot));
                }
            }
            if any_trem {
                stops_with_trem.insert(internal_stop_id);
            }
            rank_summary.push(RankSummary {
                stop_id: internal_stop_id,
                dto_id: format!("{}_{}", div_idx, internal_stop_id),
                name: stop.name.clone(),
                layers: layers.iter().map(|(idx, label, lpipes, _)| RankLayerSummary {
                    index: *idx,
                    name: label.map(|s| s.to_string()).unwrap_or_else(|| stop.name.clone()),
                    perspective: label.map(|s| s.to_string()),
                    pipes_nonempty: lpipes.len(),
                }).collect(),
            });

            info!("Stop '{}': internal_id={}, MIDI range {}-{}, trem={}, posities={}",
                  stop.name, internal_stop_id, stop_first_note, stop_last_note, any_trem, layers.len());

            let reed = matches!(stop.family, vpo_sampler::custom_organ::StopFamily::Reed) || is_reed_stop(&stop.name);
            // Aantal koren (0.7.66): uit het label van de mapnaam ("Mixtuur_4st"),
            // anders uit de naam zelf ("Mixtuur IV").
            let mengwerk = matches!(stop.family, vpo_sampler::custom_organ::StopFamily::Mixture)
                || vpo_audio::familie_van_naam(&stop.name, reed) == vpo_audio::PijpFamilie::Mixtuur;
            let label_koren = stop.pitch_label.as_deref()
                .and_then(|l| splits_koren(&format!("Register {}", l), false).koren);
            let splitsing = splits_koren(&stop.name, mengwerk);
            let (naam, pitch, koren) = if let Some(k) = label_koren {
                (stop.name.clone(), String::new(), Some(k))
            } else if let Some(k) = splitsing.koren {
                // Geen mengwerk ("Prestant 2 st."): de eigen voetmaat blijft staan.
                let pitch = match splitsing.voetmaat {
                    Some(v) => v,
                    None if !mengwerk && stop.pitch_feet > 0.01 => format!("{}'", stop.pitch_feet as u32),
                    None => String::new(),
                };
                (splitsing.naam, pitch, Some(k))
            } else if let Some(k) = dir_manifest_koren.as_ref()
                .and_then(|kaart| stop.pipes.first().and_then(|p| manifest_koren_voor_pad(&p.sample_path, kaart))) {
                // JM-Rec-projectmap zonder .organ: de mapnaam komt uit de
                // weergavenaam, het aantal alleen uit het manifest.
                (stop.name.clone(), String::new(), Some(k))
            } else if stop.pitch_feet > 0.01 {
                (stop.name.clone(), format!("{}'", stop.pitch_feet as u32), None)
            } else {
                // Een label dat geen aantal is (of meer dan 12 koren): toon het
                // label zelf, nooit "0'".
                (stop.name.clone(), stop.pitch_label.clone().unwrap_or_default(), None)
            };
            let wind_voet = if stop.pitch_feet > 0.01 { stop.pitch_feet } else { 8.0 };
            let pedaal = { let l = division.name.to_lowercase(); l.contains("pedaal") || l.contains("pedal") };
            // De tekst onder de knop is uit pitch_feet afgeleid en kapt een
            // gebroken maat af ("2 2/3" -> "2'"); dan beslist de voet zelf.
            let pitch_voor_groep = if (stop.pitch_feet - stop.pitch_feet.round()).abs() > 0.01 { "" } else { pitch.as_str() };
            let (groep, familie) = groep_en_familie(&naam, pitch_voor_groep, wind_voet, mengwerk, koren.as_ref(), reed, false, pedaal);
            stops.push(StopDto {
                id: format!("{}_{}", div_idx, internal_stop_id),
                name: naam,
                pitch,
                koren,
                mengwerk,
                wind_voet,
                percussief: false,
                drawn: false,
                groep,
                familie,
                has_tremulant: any_trem,
                midi_action_code: stop_action_code,
                internal_stop_id,
                first_midi_note: stop_first_note,
                last_midi_note: stop_last_note,
                is_reed: reed,
                doorloop_onder: 0,
                doorloop_boven: 127,
            });
            stop_action_code = stop_action_code.saturating_add(1);
        }

        let display_name = if division.name.to_lowercase().contains("pedaal") ||
                             division.name.to_lowercase().contains("pedal") {
            pedaal_schermnaam(&division.name)
        } else {
            format!("{} (I)", division.name)
        };

        let div_has_trem = stops.iter().any(|s| s.has_tremulant);
        // Bas-/discanthelften: niet doortrekken over het deelpunt (0.9.12).
        let pedaal_divisie = { let l = division.name.to_lowercase(); l.contains("pedaal") || l.contains("pedal") };
        crate::state::markeer_registerhelften(&mut stops, pedaal_divisie);
        divisions.push(DivisionDto {
            name: division.name.clone(),
            display_name,
            stops,
            has_tremulant: div_has_trem,
            // Echte opnamen (`_trem`-map), geen ODF-tremulant.
            tremulant_kind: if div_has_trem { Some("samples".to_string()) } else { None },
            has_swell: false, // custom sample folders carry no enclosure info
            is_pedal: { let l = division.name.to_lowercase(); l.contains("pedaal") || l.contains("pedal") },
        });
    }

    // Load preload buffers in parallel (only attack portion ~200ms per sample)
    info!("Loading {} preload buffers (attack portions)...", load_tasks.len());
    let start_time = std::time::Instant::now();

    // Voortgang naar de frontend (zie do_load_organ): anders staat de
    // laad-overlay op 0% en oogt een koude load als vastgelopen.
    let progress_total = load_tasks.len();
    let progress_count = std::sync::atomic::AtomicUsize::new(0);
    emit_load_progress(state, 0, progress_total, "Samples laden");
    let preload_results: Vec<_> = load_tasks.par_iter()
        .filter_map(|(key, path)| {
            let n = progress_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if n.is_multiple_of(100) || n == progress_total {
                emit_load_progress(state, n, progress_total, "Samples laden");
            }
            match load_audio_preload_ms(path, preload_ms) {
                Ok(preload) => Some((*key, Arc::new(preload))),
                Err(e) => {
                    warn!("Failed to preload {:?}: {}", path, e);
                    None
                }
            }
        })
        .collect();

    let elapsed = start_time.elapsed();
    info!("Loaded {} preload buffers in {:.2}s", preload_results.len(), elapsed.as_secs_f32());

    // Convert to HashMap
    let preload_buffers: HashMap<(u32, u32), Arc<PreloadBuffer>> = preload_results.into_iter().collect();

    // Register preload buffers with audio player
    info!("Registering preload buffers for instant playback");
    // F3: alles voor de engine in één bundel (zie do_load_organ_locked en `orgelbundel.rs`).
    let orgel_bundel = crate::orgelbundel::OrgelBundel::begin();
    {
        let player_lock = state.audio_player.read();
        if let Some(ref player) = *player_lock {
            // D1: lege opslag voor het nieuwe orgel hier maken, niet in de audio-callback.
            let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::VerseOpslag(crate::audio::VerseOpslag::nieuw(preload_buffers.len())));
            crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterPreloadBuffers(Arc::new(preload_buffers)))
                .map_err(|e| format!("Failed to register preload buffers: {}", e))?;
            // Custom sample-mappen kennen geen percussieve stops of ODF-intonatie/loops:
            // wis de sets van een eventueel vorig (GrandOrgue/Hauptwerk-)orgel.
            let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterPercussiveStops(Default::default()));
            let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterOdfVoicings(Arc::new(Default::default())));
            // Ook de hertemper-tabel wissen: (stop_id, pipe_num)-keys van een
            // vorig GO-orgel zouden anders op deze set doorwerken.
            let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterOdfRetune(Arc::new(Default::default())));
            let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterOdfLoops(Arc::new(Default::default())));
            // Ook de tremulantregisters opnieuw zetten: had het vórige orgel
            // echte trem-opnamen en dit orgel niet, dan bleef die set staan en
            // zweeg de synth-LFO voor de verkeerde registers (auditbevinding 38).
            if !stops_with_trem.is_empty() {
                info!("Tremulant-samplelaag: {} registers met een _trem-map", stops_with_trem.len());
            }
            let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterTremStops(stops_with_trem.clone()));
            // Custom sample-mappen kennen geen toetsduur-releases of
            // ReleaseCrossfadeLength: wis de tabellen van een vorig ODF-orgel.
            let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterReleaseMeta(Default::default()));
            let _ = crate::orgelbundel::stuur(player, crate::audio::AudioCommand::RegisterReleaseCrossfade(Arc::new(Default::default())));
        }
    }

    // Laadplan per stop (altijd sturen, ook leeg — vervangt de map van het
    // vorige orgel) + live gains per perspectief-slot.
    {
        let multi = rank_layout.values().filter(|v| v.len() > 1).count();
        if multi > 0 {
            info!("Perspectieven: {} stops met meerdere posities geladen; {:?}", multi,
                  persp.iter().map(|p| format!("{}={}", p.name, if p.enabled { "aan" } else { "uit" })).collect::<Vec<_>>());
        }
        state.send_audio_command(crate::audio::AudioCommand::RegisterRankLayout(Arc::new(rank_layout)));
        for p in persp.iter_mut() {
            p.loaded = p.enabled;
        }
        // De slot-gains worden hieronder via `luisterpositie_toepassen` gezet,
        // nadat `state.perspectives` is bijgewerkt (zodat de helper de nieuwe
        // lijst ziet).
    }

    let stop_count: usize = divisions.iter().map(|d| d.stops.len()).sum();
    let couplers = generate_couplers(&divisions);

    let organ_info = OrganInfoDto {
        id: directory.to_string(),
        name: organ_name,
        builder: organ_builder,
        location: organ_location,
        year: None,
        stop_count,
        divisions,
        couplers: Some(couplers),
        retune_pipes: 0,
        retune_total: 0,
        perspectives: perspective_dtos(&persp),
        layered_stops: 0,
        // Eigen samplemappen kennen geen aparte release-opnamen.
        release_pipes: 0,
        // Eigen samplemappen hebben nog geen bijgeluiden-ondersteuning
        // (0.7.96 is alleen de GrandOrgue-import; JM-Rec krijgt dit later
        // via een manifestveld).
        background_sounds: Vec::new(),
        key_click_count: 0,
        stop_click_count: 0,
        schakelaars: None,
        acoustics: None,
    };
    // Een eigen map kent geen pakketten: wat er staat is geladen. Zonder dit
    // bleef het verslag van het vorige orgel staan.
    *state.laatste_importverslag.write() = Some(vpo_sampler::ImportReport::uit_definitie(
        "map", "", directory, &organ_info.name, stop_count, organ_info.divisions.len(),
        organ_info.couplers.as_ref().map_or(0, |c| c.len()),
    ));

    // Koppels zoals de sampleset ze levert onthouden: vertrekpunt voor het
    // bij- en afschakelen van extra koppels (0.7.47).
    *state.base_couplers.write() = organ_info.couplers.clone().unwrap_or_default();
    state.extra_coupler_ids.write().clear();
    state.eigen_koppels.write().clear();

    // Reset bij orgelwissel: stop alle klinkende noten en wis de getrokken registratie +
    // crescendo-stops + koppels, zodat geen geluid of registratie van het vórige orgel
    // achterblijft (anders het symptoom "geluid is actief maar de knop niet"). De
    // "laatste stand" van dít orgel wordt hierna via restore_organ_settings hersteld.
    // Eerst de overloopbuffer legen (0.7.74): anders zendt de MIDI-lus
    // tussen het AllNotesOff en het legen nog oude NoteOns na die tegen de
    // preload-map van het nieuwe orgel pijpen starten zonder NoteOff.
    //
    // Veilig annuleerpunt 2: dit is het laatste moment waarop we zonder schade
    // kunnen terugkeren — hierna wordt de audio-engine omgezet (AllNotesOff,
    // drawn_stops gewist, nieuwe orgel-ID in state.current_organ_id) en kan het
    // oude orgel niet meer goed teruggezet worden.
    if state.load_annulering.load(std::sync::atomic::Ordering::Relaxed) {
        info!("Orgelload geannuleerd vóór audio-wissel (parse was klaar)");
        return Err(melding_geannuleerd());
    }
    crate::state::rt_overloop_leeg();
    state.send_audio_command(AudioCommand::AllNotesOff);
    state.drawn_stops.write().clear();
    // Spooktoetsen van het vorige orgel wissen: die zouden anders bij elke
    // registerwissel/crescendotrap van het nieuwe orgel stemmen starten die
    // nooit meer een NoteOff krijgen (hangers).
    state.held_notes.write().clear();
    *state.crescendo_active_stops.write() = Vec::new();
    *state.crescendo_stage.write() = 0;
    *state.setzer_mirror.write() = Default::default();
    crate::state::CRESCENDO_HERSTART_VANAF_NUL.store(false, std::sync::atomic::Ordering::Relaxed);
    crate::state::zwel_nazending_leeg();
    crate::state::trede_filter_leeg();
    state.set_active_couplers(Vec::new());
    reset_organ_scoped_state(state);
    // Perspectieven + lagen-samenvatting van dít orgel (ná de reset).
    *state.perspectives.write() = persp;
    *state.rank_summary.write() = rank_summary;
    // Luisterpositie (0.7.95) toepassen: equal-power crossfade over de
    // actieve posities, user-trim bovenop. Komt vóór de settings-restore,
    // dus bij een eerste load zonder opgeslagen keuze gebruikt dit de
    // default (0.0 = dichtbij); zijn de settings erna gezet, dan roept
    // `load_organ_from_settings_or_restore` dit opnieuw aan.
    luisterpositie_toepassen(state);

    // Build stop→division map and register with audio thread
    let stop_div_map = build_stop_division_map(&organ_info.divisions);
    state.send_audio_command(AudioCommand::RegisterStopDivisionMap(stop_div_map));
    let (wind_profielen, wind_pleno) = build_stop_wind_profiles(&organ_info.divisions);
    state.send_audio_command(AudioCommand::RegisterStopWindProfiles(std::sync::Arc::new(wind_profielen), wind_pleno));
    state.reset_division_gains(organ_info.divisions.len());
    state.reset_division_settings(organ_info.divisions.len());

    // F3: het nieuwe orgel in één keer naar de engine.
    if let Some(bundel) = orgel_bundel.sluit() {
        state.send_audio_command(bundel);
    }

    // current_organ_id EERST (zie do_load_organ / auditbevinding 41).
    {
        let mut id = state.current_organ_id.write();
        *id = Some(directory.to_string());
    }
    {
        let mut current = state.loaded_organ_info.write();
        *current = Some(organ_info.clone());
    }

    info!("Loaded custom organ: {} stops (preload buffers ready)", stop_count);

    // Add to library if not already present
    add_or_refresh_library_entry(state, &organ_info, directory, "sample_directory");

    // current_organ_id is al vóór de DTO-publicatie gezet (auditbevinding 41).
    restore_organ_settings(state, directory);
    apply_pending_registration(state, &organ_info);
    // Zwelstand terugzetten (RegisterStopDivisionMap zette de audio op open).
    apply_swell_positions(state);

    migraties_in_afwachting().lock().remove(&library::pad_sleutel(directory));
    Ok(fill_live_registration_flags(state, organ_info))
}

// ============ Library Helper Functions ============

/// Zet dit orgel in de bibliotheek, of VERVERS de bestaande entry.
///
/// Verversen is nodig sinds de naamregel voor JM-Rec-sets: anders zou een set
/// die al in de bibliotheek staat zijn oude naam (de mapcode) houden. `id` en
/// `source_path` blijven ongemoeid — die zijn de sleutel van de opgeslagen
/// instellingen (`lib.settings`, `.jm-settings.json`, `current_organ_id`).
///
/// De afbeelding wordt alleen (her)gezocht als er nog geen is, het bestand
/// verdwenen is, of de zoekversie is opgehoogd — en NOOIT als de gebruiker er
/// zelf een koos (`image_manual`).
///
/// LOCKVOLGORDE (zoals get_organ_image): korte READ-lock om te beslissen, lock
/// LOS tijdens de diepe afbeeldingszoektocht (die loopt over de hele
/// sample-map en duurde seconden), dan een korte WRITE-lock om te schrijven.
/// Anders bevriest elk venster dat de bibliotheek leest tijdens die scan — en
/// bij de eerste start na een upgrade heeft élke entry nog image_searched=None.
fn add_or_refresh_library_entry(state: &AppState, organ_info: &OrganInfoDto, source_path: &str, source_type: &str) {
    let norm = crate::library::pad_sleutel;
    let key = norm(source_path);

    // 1) Korte read-lock: bestaat de entry al, en moet er gezocht worden?
    let (bestaat, moet_zoeken) = {
        let lib = state.organ_library.read();
        match lib.organs.iter().find(|o| norm(&o.source_path) == key) {
            Some(e) => {
                // 0.8.73: bij een nieuwere zoekversie óók entries die al een
                // afbeelding hebben opnieuw scannen — anders blijft iedereen
                // de slechte paneelachtergrond van 0.8.72 houden. Handmatig
                // gekozen afbeeldingen blijven altijd staan.
                let bestand_weg = e.image_path.as_ref().map(|p| !Path::new(p).is_file()).unwrap_or(true);
                let al_gezocht = e.image_searched == Some(library::IMAGE_SEARCH_VERSION);
                (true, !e.image_manual && !al_gezocht && (bestand_weg || e.image_searched.unwrap_or(0) < library::IMAGE_SEARCH_VERSION))
            }
            // Nieuw: afbeelding meteen zoeken (en het resultaat — ook "niets" —
            // vastleggen zodat de diepe scan niet elke keer herhaald wordt).
            None => (false, true),
        }
    };

    // 2) Zoeken ZONDER lock.
    let (gezocht, bron_leesbaar) = if moet_zoeken {
        let found = library::find_organ_image(source_path, source_type);
        let leesbaar = found.is_some() || afbeeldingsbron_leesbaar(source_path, source_type);
        info!(
            "Bibliotheek: afbeelding gezocht voor {} → {:?} (bronmap leesbaar: {})",
            source_path, found, leesbaar
        );
        (Some(found), leesbaar)
    } else {
        (None, false)
    };

    // 3) Korte write-lock om te schrijven. De entry kan intussen veranderd zijn
    //    (ander venster koos een afbeelding, of voegde hem net toe): opnieuw
    //    opzoeken en een handmatige keuze respecteren.
    let mut changed = false;
    {
        let mut lib = state.organ_library.write();
        match lib.organs.iter().position(|o| norm(&o.source_path) == key) {
            Some(idx) => {
                let e = &mut lib.organs[idx];
                for (veld, nieuw) in [
                    (&mut e.name, &organ_info.name),
                    (&mut e.builder, &organ_info.builder),
                    (&mut e.location, &organ_info.location),
                ] {
                    if *veld != *nieuw {
                        *veld = nieuw.clone();
                        changed = true;
                    }
                }
                if e.year != organ_info.year {
                    e.year = organ_info.year.clone();
                    changed = true;
                }
                if e.stop_count != organ_info.stop_count {
                    e.stop_count = organ_info.stop_count;
                    changed = true;
                }
                if let Some(found) = gezocht {
                    // Alleen vastleggen als er ook écht gezocht KON worden: op
                    // een losgekoppelde USB- of netwerkschijf levert de
                    // zoektocht óók None op, en dat mag geen blijvend "geen
                    // foto" worden (en het oude pad niet wissen).
                    if !e.image_manual && bron_leesbaar {
                        e.image_path = found;
                        e.image_searched = Some(library::IMAGE_SEARCH_VERSION);
                        changed = true;
                    }
                }
                if changed && bestaat {
                    info!("Bibliotheek-entry ververst: {}", source_path);
                }
            }
            None => {
                lib.organs.push(OrganLibraryEntry {
                    id: source_path.to_string(),
                    name: organ_info.name.clone(),
                    builder: organ_info.builder.clone(),
                    location: organ_info.location.clone(),
                    year: organ_info.year.clone(),
                    stop_count: organ_info.stop_count,
                    source_type: source_type.to_string(),
                    source_path: source_path.to_string(),
                    image_path: gezocht.flatten(),
                    image_manual: false,
                    // Onbereikbare bronmap → niet als "gezocht" wegschrijven,
                    // anders blijft dit orgel ook na het aankoppelen van de
                    // schijf voorgoed zonder foto.
                    image_searched: if bron_leesbaar { Some(library::IMAGE_SEARCH_VERSION) } else { None },
                    image_credit: None,
                });
                changed = true;
            }
        }
    }
    // parking_lot is niet re-entrant: save_library() neemt zelf een read-lock,
    // dus pas opslaan als de write-guard gevallen is.
    if changed {
        state.save_library();
    }
}

/// Pedaalkoppelingen uit opgeslagen instellingen, met dezelfde wederzijdse
/// uitsluiting als `AppState::claim_pedal_cc` (0.7.39). Die helper draait
/// alleen bij inleren/handmatig instellen; een .jm-settings.json uit 0.7.38 kan
/// nog een zwelbinding én de crescendobinding op dezelfde (kanaal, CC)
/// bevatten. Werden die allebei hersteld, dan won in de MIDI-lus
/// `cc_claimed_by_crescendo` — ongeacht of het crescendo aanstaat — en was de
/// zwelkast stil dood, zonder logregel ("als het één werkt, werkt het ander
/// niet"). Hier wint, consistent met de runtime-claim, de crescendobinding;
/// botsende zwelbindingen worden weggelaten met een warn!-regel (kanaal
/// 1-based, zoals de UI toont). De opgeschoonde set gaat bij de eerstvolgende
/// autosave mee naar schijf. Geeft (zwelbindingen, crescendobinding) terug
/// zoals ze hersteld worden.
fn pedaalbindingen_voor_herstel(settings: &OrganSettings) -> (Vec<SwellBindingSaved>, Option<CrescendoBindingSaved>) {
    let crescendo = settings.crescendo_binding.clone();
    let swell: Vec<SwellBindingSaved> = settings.swell_bindings.iter().filter(|b| {
        let botst = crescendo.as_ref()
            .is_some_and(|c| c.channel == b.channel && c.cc_num == b.cc_num);
        if botst {
            warn!(
                "Zwelbinding voor '{}' (kanaal {}, CC {}) weggelaten: dezelfde trede is als generaal crescendo gekoppeld",
                b.division_name, b.channel + 1, b.cc_num
            );
        }
        !botst
    }).cloned().collect();
    (swell, crescendo)
}

/// Heeft deze divisie echte tremulant-OPNAMEN? `tremulant_kind` "wave"
/// (GrandOrgue-golfvormtremulant) of "samples" (Hauptwerk-"tremmed"-laag,
/// JM-Rec `_trem`-map), óf een register met een trem-laag (stops_with_trem).
/// Daar hoort geen nagebootste LFO overheen: opname én nabootsing klinken dan
/// over elkaar.
fn divisie_heeft_tremulant_opnamen(div: &DivisionDto) -> bool {
    matches!(div.tremulant_kind.as_deref(), Some("wave") | Some("samples"))
        || div.stops.iter().any(|s| s.has_tremulant)
}

/// Opgeslagen LFO-voorkeuren afgestemd op het geladen orgel. Sinds 0.7.39 zet
/// de UI de nagebootste tremulant niet meer standaard aan voor divisies met
/// echte opnamen, maar een in 0.7.38 opgeslagen `enabled=true` kwam bij het
/// laden onverkort terug en zette via set_tremulant_lfo de LFO óver de
/// opnamen ("Tremulant LFO div X: active=true" naast de opname). Voor zulke
/// divisies wordt enabled=true hier op false gezet; de parameters (rate/
/// diepte) blijven staan, en voor divisies zonder opnamen blijft de voorkeur
/// ongemoeid. Geeft de aangepaste lijst terug plus de namen van de divisies
/// waarvoor de LFO is uitgezet (de aanroeper logt dat één keer).
fn nagebootste_tremulant_voor_herstel(
    saved: &[DivisionTremulantSaved],
    divisions: &[DivisionDto],
) -> (Vec<DivisionTremulantSaved>, Vec<String>) {
    let mut uitgezet: Vec<String> = Vec::new();
    let lijst = saved.iter().map(|t| {
        let mut t = t.clone();
        let echte_opnamen = divisions.iter()
            .any(|d| d.name == t.division && divisie_heeft_tremulant_opnamen(d));
        if t.enabled && echte_opnamen {
            t.enabled = false;
            uitgezet.push(t.division.clone());
        }
        t
    }).collect();
    (lijst, uitgezet)
}

/// Zet de per-orgel waarden die niet door `reset_organ_scoped_state` of
/// `reset_division_settings` gewist worden (luisterpositie, bijgeluiden, toonhoogte,
/// bijstemmen, toetsmechaniek, CC-bindingen, doorlopend klavier) op die van `settings`,
/// in de state en in de audio-engine.
///
/// Dit is de ENIGE plek waar deze waarden bij een orgellading gezet worden. Een nieuw
/// orgel (geen opgeslagen instellingen) komt hier langs met `OrganSettings::default()`,
/// zodat het niets erft van het vorige orgel. Een nieuwe per-orgel waarde hoort dus
/// hier, niet los in `restore_organ_settings`.
fn herstel_orgelwaarden(state: &AppState, settings: &OrganSettings) {
    // Alle opnameposities in het geheugen houden (per orgel).
    *state.load_all_perspectives.write() = settings.load_all_perspectives;

    // Luisterpositie-schuif (0.7.95): opgeslagen waarde terugzetten, of 0.0
    // (dichtstbijzijnde opname) wanneer dit orgel nog geen keuze heeft (ook
    // de upgrade-situatie vanaf 0.7.94 en eerder). De slot-gains worden
    // na de registratie van `persp` in `state` ineens goed gezet via
    // `luisterpositie_toepassen`.
    *state.listening_position.write() = settings.listening_position.unwrap_or(0.0).clamp(0.0, 1.0);

    // Bijgeluiden (0.7.97): opgeslagen master-volume en motor-stand terug.
    // Wordt daarna meteen naar de audio-engine gestuurd.
    let bg_gain = settings.background_gain.unwrap_or(1.0).clamp(0.0, 4.0);
    *state.background_gain.write() = bg_gain;
    state.send_audio_command(AudioCommand::SetBackgroundGain { gain_lineair: bg_gain });
    // Eigen volumes voor motor, toetsmechaniek en registerklikken (0.8.94).
    let mg = settings.mechanics_gains.unwrap_or([1.0; 3]).map(|g| if g.is_finite() { g.clamp(0.0, 4.0) } else { 1.0 });
    *state.mechanics_gains.write() = mg;
    state.send_audio_command(AudioCommand::SetMechanicsGains { motor: mg[0], keys: mg[1], stops: mg[2] });
    // Motor-stand wordt sinds 0.8.86 NIET meer hersteld: de motor start altijd
    // uit bij een set met motor-opname (zie laad_en_stuur_bijgeluiden), net
    // als de effectregisters sinds 0.8.80.

    // Effectregisters (0.8.80): starten altijd uit, ongeacht wat eerder is
    // opgeslagen. Een orgel dat met Cymbelstern of Cuculus "aan" wordt
    // geladen, speelt die direct af — ongewenst gedrag na een reset of een
    // app-herstart. De staat blijft wel bewaard op de sessie zelf (zodat
    // tijdens het spelen een registratie-wissel een toy niet onbedoeld
    // ongedaan maakt), maar is per orgel-laad leeg.
    state.toys_active.write().clear();

    // Audio-routing per bijgeluid-soort (0.8.82): opgeslagen kanalenlijst
    // per orgel terug naar de state én naar de audio-engine. Alleen voor
    // indexen 0..=3 (motor/omgeving/effect/trem); leeg of ongeldig valt
    // terug op [0, 1] = front L/R.
    {
        // 0.8.98 (Piotr-feedback): zonder opgeslagen keuze volgen de bijgeluiden
        // de kanalen van het eerste klavier — op een surround-opstelling
        // meestal het hoofdwerk, waar de motor en het omgevingsgeluid thuishoren.
        let default_bg: Vec<u16> = state.division_output_channels.read()
            .iter().find(|c| !c.is_empty()).cloned().unwrap_or_else(|| vec![0, 1]);
        let mut live = state.background_channels.write();
        for i in 0..4usize {
            let kept = settings
                .background_channels
                .get(i)
                .cloned()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| default_bg.clone());
            live[i] = kept.clone();
            state.send_audio_command(AudioCommand::SetBackgroundChannels { kind: i as u8, channels: kept });
        }
    }

    // Globale toonhoogte-correctie (0.8.84): opgeslagen cents terug naar de
    // state én naar de audio-engine. 0 = geen correctie.
    // Nagalm inkorten: per orgel; een orgel zonder instelling speelt zijn opnamen voluit.
    crate::audio::zet_uitklank_ms(settings.uitklank_ms.unwrap_or(0));
    let po = settings.pitch_offset_cents.unwrap_or(0.0).clamp(-200.0, 200.0);
    *state.pitch_offset_cents.write() = po;
    state.send_audio_command(AudioCommand::SetPitchOffsetCents(po));

    // Automatisch bijstemmen (0.8.85): opgeslagen stand terug. Default aan
    // (ook voor orgels van vóór dit veld), want zonder is Landau-achtige
    // sets vals.
    let ar = settings.auto_retune.unwrap_or(true);
    *state.auto_retune.write() = ar;
    state.send_audio_command(AudioCommand::SetAutoRetune(ar));

    // Toetsmechaniek (0.7.102) uit de opgeslagen settings terug. Vraagt
    // geen herladen hier: de settings worden tijdens de load aangeroepen,
    // dus `laad_en_stuur_toetsmechaniek` loopt eroverheen.
    let toetsmech = settings.toetsmechaniek_aan.unwrap_or(false);
    *state.toetsmechaniek_aan.write() = toetsmech;
    crate::state::TOETSMECHANIEK_AAN.store(toetsmech, std::sync::atomic::Ordering::Relaxed);

    // Misc CC-bindingen (0.7.104): opgeslagen bindings naar beide spiegels.
    *state.misc_cc_bindings.write() = settings.misc_cc_bindings.clone();
    *crate::state::misc_cc_bindings().write() = settings.misc_cc_bindings.clone();

    // Doorlopend klavier (per orgel).
    crate::state::DOORLOPEND_KLAVIER.store(
        settings.continuous_keyboard, std::sync::atomic::Ordering::Relaxed);
}

/// Snapshot of project targets, independent of their current numeric MIDI code.
/// Stop/coupler IDs are the same stable IDs used by the console and presets.
/// Division tremulants have no DTO ID: a renamed division deliberately loses
/// that old binding instead of silently operating another division by index.
fn project_midi_actions(organ: &OrganInfoDto) -> HashMap<String, u32> {
    let mut actions = HashMap::new();
    for (index, division) in organ.divisions.iter().enumerate() {
        if index < 16 {
            actions.insert(format!("division_trem:{}", division.name), 24 + index as u32);
        }
        for stop in &division.stops {
            if stop.midi_action_code >= 150 {
                actions.insert(stop.id.clone(), stop.midi_action_code);
            }
        }
    }
    for coupler in organ.couplers.iter().flatten() {
        if coupler.midi_action_code >= 100 {
            actions.insert(coupler.id.clone(), coupler.midi_action_code);
        }
    }
    actions
}

fn project_scoped_midi_action(code: u32) -> bool {
    code >= 100 || (24..40).contains(&code)
}

fn unchanged_project_division(
    previous: &crate::organ_project::ProjectDivision,
    current: &crate::organ_project::ProjectDivision,
) -> bool {
    previous.id == current.id && previous.name == current.name &&
        previous.midi_channel == current.midi_channel &&
        previous.first_midi_note == current.first_midi_note &&
        previous.key_count == current.key_count && previous.pedal == current.pedal
}

/// The builder is authoritative after any model edit. A deliberately learned
/// F2 override survives only for the exact same stable, unchanged division.
fn project_mappings_for_restore(
    divisions: &[crate::organ_project::ProjectDivision],
    previous: Option<&[crate::organ_project::ProjectDivision]>,
    saved: &[MidiMappingSaved],
) -> Vec<MidiMappingSaved> {
    divisions.iter().map(|division| {
        let same_model = previous.is_some_and(|previous| {
            let mut matching = previous.iter().filter(|old| old.id == division.id);
            matching.next().is_some_and(|old| unchanged_project_division(old, division)) && matching.next().is_none()
        });
        if same_model {
            let mut matching = saved.iter().filter(|mapping| mapping.division == division.name.trim());
            if let Some(mapping) = matching.next() {
                let valid_channel = mapping.channel.is_none_or(|channel| channel < 16);
                let valid_range = mapping.first_midi_note.is_none_or(|note| note < 128) &&
                    mapping.last_midi_note.is_none_or(|note| note < 128) &&
                    match (mapping.first_midi_note, mapping.last_midi_note) { (Some(first), Some(last)) => first <= last, _ => true };
                if matching.next().is_none() && valid_channel && valid_range { return mapping.clone(); }
            }
        }
        MidiMappingSaved {
            division: division.name.trim().to_string(), channel: Some(division.midi_channel - 1),
            transpose: 0, first_midi_note: Some(division.first_midi_note),
            last_midi_note: Some((u32::from(division.first_midi_note) + division.key_count - 1) as u8),
            short_octave: false,
        }
    }).collect()
}

/// Called with the validated model captured before the organ swap; no project
/// file is reparsed after the engine has already changed instruments.
pub(crate) fn apply_project_midi_mappings(
    state: &AppState,
    path: &str,
    divisions: &[crate::organ_project::ProjectDivision],
) {
    let settings = saved_settings_for(state, path);
    let mappings = project_mappings_for_restore(divisions,
        settings.as_ref().and_then(|settings| settings.project_midi_divisions.as_deref()),
        settings.as_ref().map(|settings| settings.midi_mappings.as_slice()).unwrap_or_default());
    state.set_midi_mappings(mappings.into_iter().map(|mapping| crate::state::MidiChannelMapping {
        division: mapping.division, channel: mapping.channel, transpose: mapping.transpose,
        first_midi_note: mapping.first_midi_note, last_midi_note: mapping.last_midi_note,
        short_octave: mapping.short_octave,
    }).collect());
    *state.project_midi_divisions.write() = Some(divisions.to_vec());
}

/// Saved numeric bindings are meaningful only together with their saved target
/// map. Missing/duplicate/removed targets are discarded, never guessed by their
/// old number. Non-project organs retain the established numeric behavior.
fn project_bindings_for_restore(
    is_project: bool,
    bindings: &[PresetBindingSaved],
    previous: Option<&HashMap<String, u32>>,
    current: &HashMap<String, u32>,
) -> Vec<PresetBindingSaved> {
    if !is_project { return bindings.to_vec(); }
    bindings.iter().filter_map(|binding| {
        if !project_scoped_midi_action(binding.preset_num) { return Some(binding.clone()); }
        let previous = previous?;
        let mut targets = previous.iter().filter(|(_, code)| **code == binding.preset_num);
        let (target, _) = targets.next()?;
        if targets.next().is_some() { return None; }
        let new_code = *current.get(target)?;
        if !project_scoped_midi_action(new_code) || current.values().filter(|code| **code == new_code).count() != 1 {
            return None;
        }
        let mut restored = binding.clone();
        restored.preset_num = new_code;
        Some(restored)
    }).collect()
}

fn restore_organ_settings(state: &AppState, organ_id: &str) {
    use crate::state::{MidiPresetBinding, MidiChannelMapping};

    // Bibliotheek (exact/case-ongevoelig, audit 49), anders .jm-settings.json
    // naast het orgel (wordt geïmporteerd, auditbevinding 17) — zie
    // saved_settings_for; dezelfde bron gebruikt de perspectieven-planning
    // vóór de load. Perspectief-gains zijn daar al toegepast (SetPerspectiveGain
    // bij de load), dus hier niets extra's voor perspectieven.
    let settings = match saved_settings_for(state, organ_id) {
        Some(s) => s,
        None => {
            // Nieuw orgel (0.8.90): de instelwizard aanbieden.
            info!("Nieuw orgel zonder instellingen: instelwizard aangeboden");
            *state.setup_wizard_pending.write() = true;
            *state.setup_wizard_done.write() = false;
            // Alles wat per orgel is op de standaard, niet op de stand van het vorige
            // orgel: alleen de aangevinkte posities (0.9.34), eigen volumes neutraal
            // (0.8.95), en ook luisterpositie, bijgeluiden, toonhoogtecorrectie,
            // bijstemmen, toetsmechaniek, CC-bindingen en doorlopend klavier.
            herstel_orgelwaarden(state, &OrganSettings::default());
            luisterpositie_toepassen(state);
            return;
        }
    };

    info!("Restoring settings for organ: {}", organ_id);
    // Vlag laten staan als de zijbestand-import hem net gezet heeft (0.8.91).
    let geimporteerd_zonder_vlag = *state.setup_wizard_pending.read() && settings.setup_wizard_done != Some(true);
    *state.setup_wizard_pending.write() = geimporteerd_zonder_vlag;
    *state.setup_wizard_done.write() = settings.setup_wizard_done.unwrap_or(!geimporteerd_zonder_vlag);

    // Per-orgel waarden (ook voor een nieuw orgel, zie herstel_orgelwaarden).
    herstel_orgelwaarden(state, &settings);

    // Extra koppels (per orgel): meteen in de koppellijst zetten.
    if !settings.extra_couplers.is_empty() {
        *state.extra_coupler_ids.write() = settings.extra_couplers.clone();
        koppellijst_herbouwen(state);
        info!("{} extra koppels hersteld", settings.extra_couplers.len());
    }
    // Eigen koppels uit de instellingen van dit orgel. Bij een Orgelbouwer-project komt de lijst uit
    // het projectbestand (zie het laden van het project): dat verhuist mee.
    let eigen = if crate::organ_project::is_project_path(Path::new(organ_id)) {
        Vec::new()
    } else {
        settings.eigen_koppels.clone()
    };
    if !eigen.is_empty() {
        info!("{} eigen koppels hersteld", eigen.len());
        *state.eigen_koppels.write() = eigen;
        koppellijst_herbouwen(state);
    }

    // Restore MIDI channel mappings
    if !settings.midi_mappings.is_empty() {
        let mappings: Vec<MidiChannelMapping> = settings.midi_mappings.iter().map(|m| {
            MidiChannelMapping {
                division: m.division.clone(),
                channel: m.channel,
                transpose: m.transpose,
                first_midi_note: m.first_midi_note,
                last_midi_note: m.last_midi_note,
                short_octave: m.short_octave,
            }
        }).collect();
        state.set_midi_mappings(mappings);
        info!("Restored {} MIDI mappings", settings.midi_mappings.len());
    }

    // Restore preset bindings
    if !settings.preset_bindings.is_empty() {
        let current_actions = state.loaded_organ_info.read().as_ref().map(project_midi_actions).unwrap_or_default();
        let restored = project_bindings_for_restore(
            crate::organ_project::is_project_path(Path::new(organ_id)), &settings.preset_bindings,
            settings.project_midi_actions.as_ref(), &current_actions);
        if restored.len() < settings.preset_bindings.len() {
            warn!("{} project-MIDI-koppelingen niet hersteld: doel ontbreekt of is niet eenduidig", settings.preset_bindings.len() - restored.len());
        }
        let bindings: Vec<MidiPresetBinding> = restored.iter().filter_map(|b| {
            // Eén omzetting voor alle triggersoorten (ook sysex en ccbit).
            saved_to_preset_binding(b).ok()
        }).collect();
        let count = bindings.len();
        state.set_preset_bindings_replace(bindings);
        info!("Restored {} preset bindings", count);
    }

    // Restore swell bindings — de divisie-index wordt herleid uit de
    // divisienaam (de opgeslagen index kan verschoven zijn na her-import).
    // Bij een herlaad/wissel van hetzelfde orgel wint de laatst ontvangen
    // pedaalstand (stash) van de opgeslagen waarde.
    // Exclusiviteit zwelkast <-> generaal crescendo ook hier: een
    // 0.7.38-bestand kan beide op dezelfde trede hebben (zie
    // pedaalbindingen_voor_herstel — de crescendobinding wint).
    let (swell_saved, crescendo_saved) = pedaalbindingen_voor_herstel(&settings);
    if !swell_saved.is_empty() {
        let mut bindings = swell_bindings_from_saved(state, &swell_saved);
        if let Some((prev_id, stash)) = state.swell_last_stash.write().take() {
            if !migratie_wacht_op_laden(organ_id) && library::pad_sleutel(&prev_id) == library::pad_sleutel(organ_id) {
                for b in bindings.iter_mut() {
                    if let Some((_, v)) = stash.iter().find(|(d, _)| *d == b.division_name) {
                        b.last_value = Some(*v);
                    }
                }
            }
        }
        let count = bindings.len();
        state.set_swell_bindings_replace(bindings);
        info!("Restored {} swell bindings", count);
    }
    // Stash is alleen voor déze herlaad; niet laten liggen voor een latere.
    *state.swell_last_stash.write() = None;

    // Generaal-crescendo matrix + aan/uit + kolomaantal (per orgel; de
    // load-reset heeft ze net gewist). De trede zelf staat na een load op 0;
    // de registers van de trede komen dus alleen via het pedaal terug.
    if !settings.crescendo_stages.is_empty() || settings.crescendo_enabled {
        *state.crescendo_stages.write() = settings.crescendo_stages.clone();
        *state.crescendo_enabled.write() = settings.crescendo_enabled;
        info!("Restored crescendo config: {} stages, enabled={}", settings.crescendo_stages.len(), settings.crescendo_enabled);
    }
    if settings.crescendo_num_stages > 0 {
        *state.crescendo_num_stages.write() = settings.crescendo_num_stages;
    }

    // Restore de "laatste stand": getrokken registratie + actieve koppels. Alleen de
    // registratie-set wordt gezet (geen audio getriggerd — er klinkt nog niets vlak na
    // het laden); zodra de gebruiker speelt klinken meteen de juiste registers.
    if !settings.drawn_stops.is_empty() && *state.restore_registration.read() {
        // Filter op registers die in dit orgel bestaan, voor het geval het bestand wijzigde.
        let valid: std::collections::HashSet<String> = {
            let organ = state.loaded_organ_info.read();
            match organ.as_ref() {
                Some(o) => o.divisions.iter().flat_map(|d| d.stops.iter().map(|s| s.id.clone())).collect(),
                None => std::collections::HashSet::new(),
            }
        };
        let restored: Vec<String> = settings.drawn_stops.iter()
            .filter(|id| valid.contains(*id))
            .cloned()
            .collect();
        let n = restored.len();
        let saved_count = settings.drawn_stops.len();
        *state.drawn_stops.write() = restored;
        info!("Restored {} drawn stops (laatste stand)", n);
        if n < saved_count {
            warn!("Registratie deels niet hersteld: {} van {} registers niet gevonden in dit orgel (gewijzigde sampleset?)", saved_count - n, saved_count);
        }
    }
    // Koppels vallen onder dezelfde "laatste stand"-toggle als de registers:
    // standaard (toggle uit) start een orgel volledig schoon — geen registers
    // én geen koppels aan. Voorheen kwamen koppels onvoorwaardelijk terug.
    if !settings.active_couplers.is_empty() && *state.restore_registration.read() {
        state.set_active_couplers(settings.active_couplers.clone());
        info!("Restored {} active couplers", settings.active_couplers.len());
    }

    // Crescendo-pedaalbinding herstellen (channel/cc/min/max/invert). Wint bij
    // een botsing met een zwelbinding (pedaalbindingen_voor_herstel).
    if let Some(b) = crescendo_saved {
        *state.crescendo_binding.write() = Some((b.channel, b.cc_num, b.min_val, b.max_val, b.invert));
        info!("Crescendo-koppeling hersteld: kanaal {} CC{} invert={}", b.channel + 1, b.cc_num, b.invert);
    }

    // Audio-DSP (master volume, temperament, reverb, EQ): zet ALLEEN de runtime-spiegels op
    // de waarde van DIT orgel (ook als None — zo lekt de waarde van het vorige orgel niet door
    // bij een opslag voordat de frontend pusht). We sturen hier bewust GEEN audio-commando's:
    //  - de frontend past deze vier toe bij load (loadAudioSettingsForOrgan), en
    //  - extra sends tijdens het laden geven onnodige contentie op het audio-commandokanaal.
    // Voor een orgel zonder opgeslagen waarde stuurt de frontend zijn default.
    *state.master_volume_db.write() = settings.master_volume_db;
    *state.temperament_settings.write() = settings.temperament.clone();
    *state.reverb_settings.write() = settings.reverb.clone();
    *state.eq_settings.write() = settings.eq.clone();
    if settings.master_volume_db.is_some() || settings.temperament.is_some()
        || settings.reverb.is_some() || settings.eq.is_some() {
        info!("Restored audio-DSP settings mirror (master/temperament/reverb/eq)");
    }

    // Per-divisie DSP-spiegels herstellen (mirror-only; de frontend past audio toe bij load).
    // De maps zijn net door reset_division_settings gewist, dus we vullen ze vers met DIT orgel.
    {
        let mut pans = state.division_pans.write();
        for p in &settings.division_pans { pans.insert(p.division.clone(), p.pan); }
    }
    {
        let mut sw = state.division_swell_configs.write();
        for s in &settings.division_swell_configs { sw.insert(s.division.clone(), (s.min_db, s.filter_cutoff)); }
    }
    {
        // Nagebootste tremulant (LFO) nooit over echte tremulant-opnamen heen:
        // een 0.7.38-bestand kan enabled=true hebben voor een wave/samples-
        // divisie (zie nagebootste_tremulant_voor_herstel). Eerst de lijst
        // bepalen onder alleen de orgel-read-lock, dan pas de spiegel schrijven.
        let (trems, uitgezet) = {
            let organ = state.loaded_organ_info.read();
            let divisions: &[DivisionDto] = organ.as_ref().map(|o| o.divisions.as_slice()).unwrap_or(&[]);
            nagebootste_tremulant_voor_herstel(&settings.division_tremulants, divisions)
        };
        for naam in &uitgezet {
            warn!("Nagebootste tremulant voor '{}' uitgezet: de set heeft echte tremulant-opnamen", naam);
        }
        let mut tr = state.division_tremulants.write();
        for t in &trems {
            tr.insert(t.division.clone(), (t.enabled, t.rate, t.amp_depth, t.pitch_depth));
        }
    }
    {
        let mut wg = state.wind_group_configs.write();
        for w in &settings.wind_group_configs {
            wg.insert(w.group, w.clone());
        }
    }
    // Indeling van de afstandsbediening van DIT orgel (reset_division_settings
    // zette hem net op None). De rev-bump laat de remote-pagina /organ opnieuw
    // ophalen; het hoofdvenster publiceert daarna dezelfde indeling opnieuw.
    if settings.remote_layout.is_some() {
        state.set_remote_layout_mirror(settings.remote_layout.clone());
        info!("Restored remote layout");
    }

    // Luisterpositie-schuif (0.7.95): opgeslagen waarde is al naar
    // `state.listening_position` geschreven, hierboven. Nu is `state.perspectives`
    // ook klaar en de slot-gains werden tijdens de load al toegepast met de
    // DEFAULT (0.0); hier opnieuw toepassen zodat de écht opgeslagen schuif
    // doorwerkt. Dit stuurt dezelfde SetPerspectiveGain-berichten voor élk slot,
    // dus geen flikker: enkel een update van gain-waarden.
    luisterpositie_toepassen(state);
}

// ============ Library Commands ============

/// Is de bibliotheek in dit proces al één keer opgefrist? (punt 8: bestaande
/// kaarten tonen anders hun oude naam — bv. de mapcode "PuttBätz" — totdat je
/// het orgel een keer opent.)
static BIB_NAMEN_VERVERST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Event naar de frontend zodra de achtergrondopfris kaartnamen heeft
/// gewijzigd; Console.svelte haalt de bibliotheek dan opnieuw op
/// (`loadLibrary`). Payload: `{ "updated": <aantal gewijzigde kaarten> }`.
pub const BIB_BIJGEWERKT_EVENT: &str = "jm-orgue:library-updated";

/// Lees ALLEEN de `[Organ]`-sectie van een GrandOrgue-`.organ`, zonder de rest
/// te parsen: de sectie staat vooraan, dus de eerste 64 kB volstaat. Zo blijft
/// een ODF van tientallen MB's buiten het geheugen en worden er geen samples
/// aangeraakt. `None` = bestand onleesbaar (schijf weg) of geen `[Organ]`.
fn lees_organ_sectie_licht(path: &Path) -> Option<vpo_sampler::OrganInfo> {
    use std::io::Read;
    let f = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    f.take(64 * 1024).read_to_end(&mut buf).ok()?;

    // Zelfde decodering als de volledige parser: UTF-8, anders Latin-1. Een
    // afgekapt laatste teken telt NIET als "dus Latin-1" (dat zou mojibake
    // geven), vandaar de marge van 4 bytes.
    let txt = match std::str::from_utf8(&buf) {
        Ok(s) => s.to_string(),
        Err(e) if e.valid_up_to() + 4 >= buf.len() => {
            String::from_utf8_lossy(&buf[..e.valid_up_to()]).into_owned()
        }
        Err(_) => buf.iter().map(|&b| b as char).collect(),
    };

    let mut info = vpo_sampler::OrganInfo::default();
    let mut in_organ = false;
    let mut gevonden = false;
    for regel in txt.lines() {
        let regel = regel.trim_start_matches('\u{feff}').trim();
        if regel.is_empty() || regel.starts_with(';') {
            continue;
        }
        if regel.starts_with('[') && regel.ends_with(']') {
            if in_organ {
                break; // volgende sectie: klaar
            }
            in_organ = regel[1..regel.len() - 1].eq_ignore_ascii_case("Organ");
            gevonden |= in_organ;
            continue;
        }
        if !in_organ {
            continue;
        }
        let Some(eq) = regel.find('=') else { continue };
        let (sleutel, waarde) = (regel[..eq].trim(), regel[eq + 1..].trim());
        match sleutel {
            "ChurchName" => info.church_name = waarde.to_string(),
            "ChurchAddress" => info.church_address = waarde.to_string(),
            "OrganBuilder" => info.organ_builder = waarde.to_string(),
            "OrganComments" => info.organ_comments = waarde.to_string(),
            "RecordingDetails" => info.recording_details = waarde.to_string(),
            _ => {}
        }
    }
    if gevonden { Some(info) } else { None }
}

/// Naam/bouwer/plaats van één bibliotheek-entry, LICHTGEWICHT: alleen het
/// JM-Rec-manifest (`<stem>.jm-rec.json`) en/of de `[Organ]`-sectie — geen
/// volledige ODF-parse en geen samples. `None` = niets te zeggen (pad weg,
/// Hauptwerk-XML, of een mapscan zonder manifest) → entry ongemoeid laten.
fn bibliotheek_identiteit_licht(source_path: &str, source_type: &str) -> Option<(String, String, String)> {
    let pad = Path::new(source_path);
    if is_organ_file_id(source_path) {
        // Hauptwerk-XML valt hier bewust buiten: dat bestand is niet in één
        // sectie te lezen en de naamregel van 0.7.39 raakt het niet.
        if source_path.to_lowercase().ends_with("_hauptwerk_xml") {
            return None;
        }
        let info = lees_organ_sectie_licht(pad)?;
        return Some(display_identity(pad, &info));
    }
    if source_type == "sample_directory" {
        // Mapscan: alleen een JM-Rec-manifest kan hier iets zinnigs zeggen.
        return jm_rec_identity_for_dir(pad);
    }
    None
}

/// Werk de naam/bouwer/plaats van alle bibliotheek-entries bij, LICHTGEWICHT
/// (zie [`bibliotheek_identiteit_licht`]). Draait op een achtergrondthread.
/// De snapshot en de bijwerking gebeuren elk onder een KORTE lock (alleen
/// geheugenwerk); het lezen van schijf en het opslaan gebeuren zonder lock —
/// een UI-thread die intussen de bibliotheek opent of wijzigt wacht dus
/// hooguit microseconden. Ontbrekende bestanden leveren `None` op en laten
/// de entry staan; er wordt nooit iets gewist. Geeft het aantal gewijzigde
/// entries terug (0 = niets veranderd, niets opgeslagen).
fn ververs_bibliotheek_namen(bibliotheek: &parking_lot::RwLock<library::OrganLibrary>, app_data_dir: &Path) -> usize {
    let norm = crate::library::pad_sleutel;
    // Snapshot onder een korte read-lock; het lezen van schijf gebeurt zonder lock.
    let entries: Vec<(String, String, String, String, String)> = {
        let lib = bibliotheek.read();
        lib.organs
            .iter()
            .map(|o| {
                (
                    o.source_path.clone(),
                    o.source_type.clone(),
                    o.name.clone(),
                    o.builder.clone(),
                    o.location.clone(),
                )
            })
            .collect()
    };
    let mut wijzigingen: Vec<(String, String, String, String)> = Vec::new();
    for (source_path, source_type, naam, bouwer, plaats) in entries {
        if let Some((n, b, p)) = bibliotheek_identiteit_licht(&source_path, &source_type) {
            if n != naam || b != bouwer || p != plaats {
                wijzigingen.push((source_path, n, b, p));
            }
        }
    }
    if wijzigingen.is_empty() {
        return 0;
    }

    // Bijwerken onder een korte write-lock; loggen pas daarna (buiten de lock).
    let mut gewijzigd: Vec<(String, String)> = Vec::new();
    {
        let mut lib = bibliotheek.write();
        for (source_path, n, b, p) in wijzigingen {
            let sleutel = norm(&source_path);
            // Opnieuw opzoeken: de entry kan intussen weg zijn of al door een
            // echte load zijn bijgewerkt.
            if let Some(e) = lib.organs.iter_mut().find(|o| norm(&o.source_path) == sleutel) {
                if e.name != n || e.builder != b || e.location != p {
                    gewijzigd.push((std::mem::replace(&mut e.name, n.clone()), n));
                    e.builder = b;
                    e.location = p;
                }
            }
        }
    }
    for (oud, nieuw) in &gewijzigd {
        info!("Bibliotheek opgefrist: '{}' → '{}'", oud, nieuw);
    }
    if !gewijzigd.is_empty() {
        // Opslaan van een KOPIE: `AppState::save_library()` houdt de read-lock
        // vast tijdens het schrijven naar schijf, en dat zou een write vanaf
        // de UI-thread (verwijderen, afbeelding kiezen) zolang laten wachten.
        let kopie: library::OrganLibrary = (*bibliotheek.read()).clone();
        library::save_library(app_data_dir, &kopie);
    }
    gewijzigd.len()
}

/// Start `werk` één keer per proces op een eigen thread en geef METEEN terug;
/// de aanroeper wacht er nooit op. `vlag` bewaakt de eenmaligheid (tweede
/// aanroep: `None`, er gebeurt niets). De JoinHandle is er alleen voor de
/// tests; wie hem laat vallen laat de thread gewoon doorlopen.
fn start_opfris_eenmalig<F>(vlag: &std::sync::atomic::AtomicBool, werk: F) -> Option<std::thread::JoinHandle<()>>
where
    F: FnOnce() + Send + 'static,
{
    if vlag.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return None;
    }
    std::thread::Builder::new()
        .name("bibliotheek-opfris".into())
        .spawn(werk)
        .ok()
}

/// Meld de frontend dat de achtergrondopfris kaartnamen heeft gewijzigd.
/// Headless (test-API vóór Tauri-setup) is er geen AppHandle — dan overslaan.
fn emit_bibliotheek_bijgewerkt(state: &AppState, aantal: usize) {
    if let Some(app) = state.app_handle.read().as_ref() {
        use tauri::Emitter;
        let _ = app.emit(BIB_BIJGEWERKT_EVENT, serde_json::json!({ "updated": aantal }));
    }
}

/// Fris de bibliotheekkaarten ÉÉN keer per proces op (punt 8), volledig op
/// een achtergrondthread. De aanroeper (de UI-thread, via `get_organ_library`)
/// wacht er NIET op — ook de snapshot van de entries wordt op de
/// achtergrondthread genomen: een weggehaalde USB-schijf of een trage
/// netwerkmap mag het openen van de bibliotheek nooit ophouden. Zijn er
/// namen veranderd, dan gaat [`BIB_BIJGEWERKT_EVENT`] naar de frontend, die
/// de lijst opnieuw ophaalt.
fn ververs_bibliotheek_namen_eenmalig(state: &AppState) {
    if BIB_NAMEN_VERVERST.load(std::sync::atomic::Ordering::SeqCst) {
        return; // snelle uitweg: geen AppState-kloon voor niets
    }
    let st = state.clone();
    start_opfris_eenmalig(&BIB_NAMEN_VERVERST, move || {
        let aantal = ververs_bibliotheek_namen(&st.organ_library, &st.app_data_dir);
        if aantal > 0 {
            emit_bibliotheek_bijgewerkt(&st, aantal);
        }
    });
}

/// Synchroon Tauri-commando (UI-thread): geeft de bibliotheek METEEN terug.
/// De enige lock hier is de read-lock voor de kloon van de entries —
/// microseconden; de opfris loopt op de achtergrond (zie hierboven).
#[tauri::command]
pub fn get_organ_library(state: State<AppState>) -> Vec<OrganLibraryEntry> {
    ververs_bibliotheek_namen_eenmalig(state.inner());
    state.organ_library.read().organs.clone()
}

/// De naam van het pedaal op het scherm: de naam uit de set ("Pedal", "Pédale", "PEDALE"), en alleen als de set er
/// geen geeft "Pedaal". Tot 0.9.56 stond er altijd "Pedaal", wat de set ook zei. Alleen de schermnaam: de interne
/// naam waaronder instellingen worden bewaard (`DivisionDto::name`) verandert niet.
pub(crate) fn pedaal_schermnaam(naam_uit_set: &str) -> String {
    let naam = naam_uit_set.trim();
    if naam.is_empty() { "Pedaal".to_string() } else { naam.to_string() }
}

#[cfg(test)]
mod pedaal_schermnaam_tests {
    use super::pedaal_schermnaam;

    #[test]
    fn de_naam_uit_de_set_gaat_voor() {
        assert_eq!(pedaal_schermnaam("Pedal"), "Pedal");
        assert_eq!(pedaal_schermnaam("  Pédale "), "Pédale");
        assert_eq!(pedaal_schermnaam("PEDALE"), "PEDALE");
        assert_eq!(pedaal_schermnaam("Pedaal"), "Pedaal");
    }

    #[test]
    fn zonder_naam_blijft_het_pedaal() {
        assert_eq!(pedaal_schermnaam(""), "Pedaal");
        assert_eq!(pedaal_schermnaam("   "), "Pedaal");
    }
}

/// Eén regel van het scherm naar het logboek, voor diagnose van wat alleen het scherm weet (bijvoorbeeld waarom een
/// set als downloadbaar wordt aangeboden). Begrensd en zonder regeleinden, zodat één aanroep één logregel is.
#[tauri::command]
pub fn log_scherm(tekst: String) {
    let regel: String = tekst.chars().map(|c| if c.is_control() { ' ' } else { c }).take(800).collect();
    info!("Scherm: {}", regel);
}

#[cfg(test)]
mod log_scherm_tests {
    #[test]
    fn regeleinden_en_lengte_worden_begrensd() {
        let lang = format!("a\nb\r\nc{}", "x".repeat(2000));
        let regel: String = lang.chars().map(|c| if c.is_control() { ' ' } else { c }).take(800).collect();
        assert!(!regel.contains('\n') && !regel.contains('\r'));
        assert_eq!(regel.chars().count(), 800);
    }
}

#[tauri::command]
pub fn remove_from_library(state: State<AppState>, id: String) {
    info!("Removing organ from library: {}", id);
    let settings_key = settings_library_key(&id);
    let mut lib = state.organ_library.write();
    // Een handmatig gekozen afbeelding staat als KOPIE in de app-datamap; die
    // hoort met de entry mee te verdwijnen.
    let kopie: Vec<String> = lib.organs.iter()
        .filter(|o| o.id == id)
        .filter_map(|o| o.image_path.clone())
        .collect();
    lib.organs.retain(|o| o.id != id);
    if let Some(key) = settings_key {
        // A second filename can still refer to this same project UUID.
        let shared_project = id.to_lowercase().ends_with(".jmorgan")
            && lib.organs.iter().any(|o| settings_library_key(&o.source_path).as_ref() == Some(&key));
        if !shared_project { lib.settings.remove(&key); }
    }
    drop(lib);
    let map = organ_images_dir(&state);
    for k in kopie {
        if Path::new(&k).starts_with(&map) {
            let _ = std::fs::remove_file(&k);
        }
    }
    state.save_library();
}

use std::collections::HashMap;

/// Async + spawn_blocking: de autosave (elke registratiewijziging, 800 ms
/// debounce) wacht tot 5 s op de load_switch_gate — dat was voorheen 5 s
/// UI-freeze per autosave zodra er een load/wissel bezig was.
#[tauri::command]
pub async fn save_current_organ_settings(
    state: State<'_, AppState>,
    presets: HashMap<String, PresetData>,
    niveaus: Option<HashMap<String, HashMap<String, PresetData>>>,
) -> Result<(), String> {
    let st = state.inner().clone();
    tokio::task::spawn_blocking(move || do_save_organ_settings(&st, presets, niveaus))
        .await
        .map_err(|e| format!("instellingen-opslaan-taak mislukt: {}", e))
}

/// Handregistratie = getrokken registers/koppels MINUS de claims van de
/// crescendotrede (lidmaatschap van de claimlijst, geen naamprefix). Gebruikt
/// door de autosave 'laatste stand' en de setzer-SET.
pub fn registration_without_crescendo(
    drawn: &[String],
    couplers: &[String],
    claims: &[String],
) -> (Vec<String>, Vec<String>) {
    let stops = drawn.iter().filter(|s| !claims.contains(s)).cloned().collect();
    let cpl = couplers.iter().filter(|c| !claims.contains(c)).cloned().collect();
    (stops, cpl)
}

/// Kern van het opslaan van per-orgel instellingen — herbruikbaar buiten de Tauri-command
/// (o.a. de test-API). Verzamelt de huidige state in OrganSettings en schrijft naar library
/// + .jm-settings.json. `niveaus` = setzergeheugens 2 t/m 8.
pub fn do_save_organ_settings(
    state: &AppState,
    presets: HashMap<String, PresetData>,
    niveaus: Option<HashMap<String, HashMap<String, PresetData>>>,
) {
    use crate::state::MidiPresetTrigger;

    // Serialiseer met orgel-loads/audio-wissels: een save die midden in een
    // load valt las halfgewiste state onder de key van het oude orgel
    // (auditbevinding 64). Best effort: bij een timeout (load die lang duurt)
    // gaan we door — niet erger dan het oude gedrag.
    let _gate = state.load_switch_gate.try_lock_for(std::time::Duration::from_secs(5));
    if _gate.is_none() {
        warn!("Instellingen opslaan zonder load-gate (load/wissel loopt al >5s)");
    }

    let organ_id = state.current_organ_id.read().clone();
    let organ_id = match organ_id {
        Some(id) => id,
        None => {
            warn!("No organ loaded, cannot save settings");
            return;
        }
    };

    // Een geïmporteerde bibliotheekentry mag niet door de nog oude runtime
    // overschreven worden; pas een geslaagde herlaad maakt opslaan weer vrij.
    if migratie_wacht_op_laden(&organ_id) {
        warn!("Instellingen nog niet opgeslagen: geïmporteerd orgel wacht op herladen");
        return;
    }

    let Some(settings_key) = settings_library_key(&organ_id) else {
        warn!("Instellingen niet opgeslagen: projectidentiteit is niet meer geldig");
        return;
    };

    info!("Saving settings for organ: {}", organ_id);

    // Gather current MIDI mappings
    let midi_mappings: Vec<MidiMappingSaved> = state.get_midi_mappings().into_iter().map(|m| {
        MidiMappingSaved {
            division: m.division,
            channel: m.channel,
            transpose: m.transpose,
            first_midi_note: m.first_midi_note,
            last_midi_note: m.last_midi_note,
            short_octave: m.short_octave,
        }
    }).collect();

    // Gather current preset bindings
    let preset_bindings: Vec<PresetBindingSaved> = state.get_preset_bindings().into_iter().map(|b| {
        match b.trigger {
            MidiPresetTrigger::Note { channel, note } => PresetBindingSaved {
                preset_num: b.preset_num,
                trigger_type: "note".to_string(),
                note: Some(note),
                channel,
                controller: None,
                value: None,
                program: None,
                sysex_hex: None,
                bit: None,
            },
            MidiPresetTrigger::ControlChange { channel, controller, value } => PresetBindingSaved {
                preset_num: b.preset_num,
                trigger_type: "cc".to_string(),
                note: None,
                channel,
                controller: Some(controller),
                value: Some(value),
                program: None,
                sysex_hex: None,
                bit: None,
            },
            other => preset_binding_to_saved(&crate::state::MidiPresetBinding {
                preset_num: b.preset_num,
                trigger: other,
            }),
        }
    }).collect();

    // Store numeric project actions together with the exact targets currently
    // loaded. The project file may already contain an edited division order;
    // therefore derive this from the live DTO, not by reparsing the new file.
    let project_midi_actions = if crate::organ_project::is_project_path(Path::new(&organ_id)) {
        state.loaded_organ_info.read().as_ref()
            .filter(|organ| library::pad_sleutel(&organ.id) == library::pad_sleutel(&organ_id))
            .map(project_midi_actions)
    } else { None };
    let project_midi_divisions = if crate::organ_project::is_project_path(Path::new(&organ_id)) {
        state.project_midi_divisions.read().clone()
    } else { None };

    // Gather current swell bindings
    let swell_bindings: Vec<SwellBindingSaved> = state.get_swell_bindings().into_iter().map(|b| {
        SwellBindingSaved {
            division_name: b.division_name,
            division_index: b.division_index,
            channel: b.channel,
            cc_num: b.cc_num,
            min_val: b.min_val,
            max_val: b.max_val,
            invert: b.invert,
            last_value: b.last_value,
        }
    }).collect();

    // Gather current pipe voicings
    let pipe_voicings: Vec<library::PipeVoicingSaved> = state.pipe_voicings.read()
        .iter()
        .map(|(&(stop_id, pipe_num), &(volume_db, pitch_cents))| library::PipeVoicingSaved {
            stop_id, pipe_num, volume_db, pitch_cents,
        })
        .collect();

    // Gather current division-output-channel routing.
    // Terwijl een profiel-kanaaloverride actief is bevat de live state de
    // (tijdelijke) profielrouting — die mag de per-orgel opslag niet
    // overschrijven; bewaar dan de bestaande opgeslagen routing.
    let division_output_pairs: Vec<library::DivisionOutputPairSaved> = if state.profile_channel_override.read().is_some() {
        let lib = state.organ_library.read();
        lib.settings.get(&settings_key)
            .map(|s| s.division_output_pairs.clone())
            .unwrap_or_default()
    } else {
        // Lock-volgorde: ALTIJD eerst loaded_organ_info, dan de divisie-lock
        // (zelfde volgorde als apply_saved_*), anders 3-thread-deadlock (audit 44).
        let organ = state.loaded_organ_info.read();
        let chans = state.division_output_channels.read();
        if let Some(ref o) = *organ {
            o.divisions.iter().enumerate()
                .filter_map(|(i, d)| {
                    chans.get(i).map(|c| library::DivisionOutputPairSaved {
                        division: d.name.clone(),
                        pair: 0,
                        channels: Some(c.clone()),
                    })
                })
                .collect()
        } else {
            Vec::new()
        }
    };

    // Gather current C/Cis-lade spreiding (per-divisie aan/uit + globale parameters)
    let division_ccis: Vec<library::DivisionCcisSaved> = {
        // Lock-volgorde: ALTIJD eerst loaded_organ_info, dan de divisie-lock
        // (zelfde volgorde als apply_saved_*), anders 3-thread-deadlock (audit 44).
        let organ = state.loaded_organ_info.read();
        let en = state.division_ccis_enabled.read();
        if let Some(ref o) = *organ {
            o.divisions.iter().enumerate()
                .filter_map(|(i, d)| {
                    en.get(i).map(|&e| library::DivisionCcisSaved {
                        division: d.name.clone(),
                        enabled: e,
                    })
                })
                .collect()
        } else {
            Vec::new()
        }
    };
    let ccis_spread = {
        let (strength, falloff, swap) = *state.ccis_spread.read();
        Some(library::CcisSpreadSaved { strength, falloff, swap })
    };

    // Laatste stand: getrokken registratie + actieve koppels (hersteld bij laden),
    // MINUS wat de crescendotrede bijtrok: die registers zijn geen
    // handregistratie en zouden na een herstart vast getrokken staan (de trede
    // begint dan op 0 en trekt ze nooit meer weg).
    let (drawn_stops, active_couplers) = registration_without_crescendo(
        &state.drawn_stops.read(), &state.get_active_couplers(), &state.crescendo_active_stops.read());

    // Generaal-crescendo pedaalbinding (channel/cc/min/max/invert) — persistent
    let crescendo_binding = state.crescendo_binding.read().map(|(ch, cc, mn, mx, inv)| library::CrescendoBindingSaved {
        channel: ch, cc_num: cc, min_val: mn, max_val: mx, invert: inv,
    });
    // Crescendo-matrix + aan/uit + kolomaantal (per orgel).
    let crescendo_stages = state.crescendo_stages.read().clone();
    let crescendo_enabled = *state.crescendo_enabled.read();
    let crescendo_num_stages = *state.crescendo_num_stages.read();

    // Gather current division-wind-group toewijzing
    let division_wind_groups: Vec<library::DivisionWindGroupSaved> = {
        // Lock-volgorde: ALTIJD eerst loaded_organ_info, dan de divisie-lock
        // (zelfde volgorde als apply_saved_*), anders 3-thread-deadlock (audit 44).
        let organ = state.loaded_organ_info.read();
        let groups = state.division_wind_groups.read();
        if let Some(ref o) = *organ {
            o.divisions.iter().enumerate()
                .filter_map(|(i, d)| {
                    groups.get(i).map(|&g| library::DivisionWindGroupSaved {
                        division: d.name.clone(),
                        group: g,
                    })
                })
                .collect()
        } else {
            Vec::new()
        }
    };

    let num_wind_groups = *state.num_wind_groups.read();
    // Windwerk van de set (D4): dan komt de indeling van de balgen van de set, niet van de gebruiker. De eigen
    // opgeslagen indeling blijft staan, zodat het vinkje uit weer precies de eigen keuze geeft.
    let (division_wind_groups, num_wind_groups) = if state.windwerk_set_groepen.read().is_some() {
        let lib = state.organ_library.read();
        match lib.settings.get(&settings_key) {
            Some(s) => (s.division_wind_groups.clone(), s.num_wind_groups),
            None => (Vec::new(), 0),
        }
    } else {
        (division_wind_groups, num_wind_groups)
    };

    // Alle audio-DSP-instellingen worden uit de runtime-mirrors verzameld (gezet door de
    // set_*/persist_*-commands); de reeds opgeslagen waarde dient als fallback wanneer
    // deze sessie nog niets gezet heeft (.or(existing_*)).
    let (existing_master, existing_reverb, existing_eq, existing_temperament, existing_remote_layout) = {
        let lib = state.organ_library.read();
        match lib.settings.get(&settings_key) {
            Some(s) => (s.master_volume_db, s.reverb.clone(), s.eq.clone(), s.temperament.clone(), s.remote_layout.clone()),
            None => (None, None, None, None, None),
        }
    };
    let master_volume_db = (*state.master_volume_db.read()).or(existing_master);
    let temperament = state.temperament_settings.read().clone().or(existing_temperament);
    let reverb = state.reverb_settings.read().clone().or(existing_reverb);
    let eq = state.eq_settings.read().clone().or(existing_eq);

    // Per-divisie DSP-spiegels → opslag (alleen divisies/groepen die de gebruiker zette;
    // de mirrors zijn per orgel gewist bij load, dus geen naam-collisie tussen orgels).
    let division_pans: Vec<library::DivisionPanSaved> = state.division_pans.read().iter()
        .map(|(division, &pan)| library::DivisionPanSaved { division: division.clone(), pan })
        .collect();
    let division_swell_configs: Vec<library::DivisionSwellConfigSaved> = state.division_swell_configs.read().iter()
        .map(|(division, &(min_db, filter_cutoff))| library::DivisionSwellConfigSaved {
            division: division.clone(), min_db, filter_cutoff,
        })
        .collect();
    let division_tremulants: Vec<library::DivisionTremulantSaved> = state.division_tremulants.read().iter()
        .map(|(division, &(enabled, rate, amp_depth, pitch_depth))| library::DivisionTremulantSaved {
            division: division.clone(), enabled, rate, amp_depth, pitch_depth,
        })
        .collect();
    let wind_group_configs: Vec<library::WindGroupConfigSaved> = state.wind_group_configs.read()
        .values().cloned().collect();

    // Microfoonperspectieven: aan/uit (laden) + volume per label.
    let perspectives: Vec<PerspectiveSaved> = state.perspectives.read().iter()
        .map(|p| PerspectiveSaved { name: p.name.clone(), enabled: p.enabled, gain_db: p.gain_db })
        .collect();

    // Indeling van de afstandsbediening: de spiegel van het hoofdvenster, met
    // de reeds opgeslagen indeling als terugval (een opslag vóórdat de Console
    // gepubliceerd heeft mag de bewaarde indeling niet wissen).
    let remote_layout = state.remote_layout.read().clone().or(existing_remote_layout);

    // Gedrag van de set (E1/D3/F7): wat nu staat, tenzij een proef via de test-API
    // het geforceerd heeft; zo'n geforceerde keuze wordt nooit bewaard.
    // De vlagvelden hieronder beginnen op None; `bewaar_in` zet ze na de opbouw.
    // Een niveau dat niet meekomt, blijft bewaard: een lege browseropslag mag niets wissen. Een bewust leeggemaakt
    // niveau komt als leeg mee.
    let mut preset_niveaus = instellingen_uit_bibliotheek(state, &organ_id).map(|s| s.preset_niveaus).unwrap_or_default();
    preset_niveaus.extend(niveaus.unwrap_or_default());
    let mut settings = OrganSettings {
        presets,
        preset_niveaus,
        preset_bindings,
        project_midi_actions,
        project_midi_divisions,
        project_wind_controls: HashMap::new(), // copied under the writer lock below
        swell_bindings,
        midi_mappings,
        pipe_voicings,
        division_output_pairs,
        division_wind_groups,
        num_wind_groups,
        master_volume_db,
        reverb,
        eq,
        temperament,
        division_ccis,
        ccis_spread,
        drawn_stops,
        active_couplers,
        crescendo_binding,
        crescendo_stages,
        crescendo_enabled,
        crescendo_num_stages,
        division_pans,
        division_swell_configs,
        division_tremulants,
        wind_group_configs,
        perspectives,
        load_all_perspectives: *state.load_all_perspectives.read(),
        niveaus_van_set: None,
        overgangen_van_set: None,
        koppels_volgen_set: None,
        staart_afkap: None,
        zwelkast_van_set: None,
        koppels_klavier: None,
        windwerk_van_set: None,
        tremulant_golf_van_set: None,
        galm_stereo: None,
        natuurlijke_uitklank: None,
        schakelgeluiden_van_set: None,
        ruimte_van_set: None,
        project_galm: state.project_galm_toegepast.read().clone(),
        niet_geladen_registers: state.niet_geladen_registers.read().clone(),
        listening_position: Some(*state.listening_position.read()),
        background_gain: Some(*state.background_gain.read()),
        mechanics_gains: Some(*state.mechanics_gains.read()),
        blower_active: Some(*state.blower_active.read()),
        toys_active: std::collections::HashMap::new(), // 0.8.80: niet opslaan; effectregisters starten altijd uit.
        background_channels: state.background_channels.read().iter().cloned().collect(), // 0.8.82
        pitch_offset_cents: Some(*state.pitch_offset_cents.read()), // 0.8.84
        uitklank_ms: Some(crate::audio::uitklank_ms()).filter(|&ms| ms > 0),
        auto_retune: Some(*state.auto_retune.read()), // 0.8.85
        setup_wizard_done: Some(*state.setup_wizard_done.read()), // 0.8.90
        toetsmechaniek_aan: Some(*state.toetsmechaniek_aan.read()),
        misc_cc_bindings: crate::state::misc_cc_bindings().read().clone(),
        extra_couplers: state.extra_coupler_ids.read().clone(),
        eigen_koppels: state.eigen_koppels.read().clone(),
        continuous_keyboard: crate::state::DOORLOPEND_KLAVIER.load(std::sync::atomic::Ordering::Relaxed),
        remote_layout,
        console_layout: None, // copied under the writer lock below, not from a stale snapshot
    };
    {
        let geforceerd = state.vlag_overrides.read().contains_key(&crate::library::pad_sleutel(&organ_id));
        let lib = state.organ_library.read();
        crate::orgelvlaggen::OrgelVlaggen::bewaar_in(
            &mut settings, geforceerd, *state.orgel_vlaggen.read(), lib.settings.get(&settings_key));
    }

    // Houd dezelfde lock als de migratie tot ook de bibliotheek is opgeslagen.
    // Een autosave kan na een timeout op de laad-gate toch al onderweg zijn.
    let _zijbestand_guard = ZIJBESTAND_SCHRIJVER.lock();
    if migratie_wacht_op_laden(&organ_id) {
        warn!("Instellingen niet opgeslagen: migratie wacht op herladen");
        return;
    }
    // Consolebouwer writes directly to the library. Read its latest committed
    // value only after acquiring the same writer lock: an autosave that started
    // before Apply must not erase the newly applied design (or resurrect reset).
    neem_console_layout_over(&mut settings, &state.organ_library.read(), &organ_id);
    // Valve changes commit directly, like the console layout. Read the latest
    // durable values here so a late autosave cannot undo a completed change.
    settings.project_wind_controls = instellingen_in_bibliotheek(&state.organ_library.read(), &organ_id)
        .map(|settings| settings.project_wind_controls.clone()).unwrap_or_default();
    // Eigen zijbestand per definitie of samplemap; de anonieme oude versie blijft intact.
    if let Err(e) = schrijf_eigen_zijbestand_vergrendeld(&organ_id, &settings) {
        warn!("Orgelinstellingen niet als zijbestand bewaard: {}", e);
    }

    {
        let mut lib = state.organ_library.write();
        lib.settings.insert(settings_key, settings);
    }
    state.save_library();
}

/// Get saved settings for the current organ (from library or organ directory),
/// afgestemd op het geladen orgel (instellingen_voor_frontend).
#[tauri::command]
pub fn get_organ_settings(state: State<AppState>) -> Option<OrganSettings> {
    let organ_id = state.current_organ_id.read().clone()?;
    let mut settings = lees_opgeslagen_instellingen(&state, &organ_id)?;
    // Het volume zoals het NU staat, niet zoals het laatst bewaard is: een
    // extra scherm dat opengaat na een nog niet bewaarde wijziging toonde
    // anders een verouderd getal. Bij het laden zijn beide gelijk (de
    // runtime-waarde komt dan uit dezelfde instellingen).
    if let Some(db) = *state.master_volume_db.read() {
        settings.master_volume_db = Some(db);
    }
    Some(instellingen_voor_frontend(&state, settings))
}

#[derive(Debug, Serialize)]
pub struct ConsoleLayoutSaveResult {
    pub warning: Option<String>,
}

fn restore_project_wind_controls(state: &AppState, organ_id: &str) {
    let saved = saved_settings_for(state, organ_id).unwrap_or_default().project_wind_controls;
    let plan = state.project_wind_plan.read();
    let Some(plan) = plan.as_ref() else { state.project_wind_controls.write().clear(); return; };
    let restored = crate::project_wind_controls::restore(plan, &saved);
    for (index, control) in plan.controls.iter().enumerate() {
        if let Some(value) = restored.get(&control.id) {
            state.send_audio_command(AudioCommand::SetProjectWindControl { index, value: *value });
        }
    }
    *state.project_wind_controls.write() = restored;
    let drawn = state.drawn_stops.read();
    for id in plan.controls.iter().flat_map(|control| control.project_stop_ids.iter()) {
        state.send_audio_command(AudioCommand::SetProjectWindStop { stop_id: *id, drawn: drawn.contains(&format!("project_{id}")) });
    }
}

#[tauri::command]
pub fn get_project_wind_controls(state: State<AppState>, organ_id: String) -> Result<serde_json::Value, String> {
    get_project_wind_controls_inner(&state, &organ_id)
}

pub fn get_project_wind_controls_inner(state: &AppState, organ_id: &str) -> Result<serde_json::Value, String> {
    let _gate = state.load_switch_gate.try_lock_for(std::time::Duration::from_secs(2))
        .ok_or("Het orgel wordt geladen. Probeer daarna opnieuw")?;
    let current = state.current_organ_id.read();
    if current.as_deref().map(library::pad_sleutel) != Some(library::pad_sleutel(organ_id)) {
        return Err("Het geladen orgel is gewijzigd. Vernieuw de klepbediening".into());
    }
    let plan = state.project_wind_plan.read();
    let saved = state.project_wind_controls.read();
    let drawn = state.drawn_stops.read();
    Ok(match plan.as_ref() {
        Some(plan) => {
            let live = crate::audio::project_wind_control_values();
            let values: HashMap<String, f32> = plan.controls.iter().enumerate().map(|(index, control)| {
                let value = if control.automatic { live.get(index).copied().unwrap_or(control.default_value) }
                    else if control.project_stop_ids.is_empty() { saved.get(&control.id).copied().unwrap_or(control.default_value) }
                    else if control.project_stop_ids.iter().any(|id| drawn.contains(&format!("project_{id}"))) { 1.0 } else { 0.0 };
                (control.id.clone(), value)
            }).collect();
            serde_json::json!({"controls": plan.controls, "values": values,
                "source_model_requested": state.orgel_vlaggen.read().windwerk_van_set})
        }
        None => serde_json::json!({"controls": [], "values": {}, "source_model_requested": false}),
    })
}

#[tauri::command]
pub fn set_project_wind_control(state: State<AppState>, organ_id: String, control_id: String, value: f32) -> Result<ConsoleLayoutSaveResult, String> {
    set_project_wind_control_inner(&state, &organ_id, &control_id, value)
}

/// Persist first, then publish the target to audio. A delayed slider response
/// cannot change a different organ, and a failed durable write changes no state.
pub fn set_project_wind_control_inner(state: &AppState, organ_id: &str, control_id: &str, value: f32) -> Result<ConsoleLayoutSaveResult, String> {
    let _gate = state.load_switch_gate.try_lock_for(std::time::Duration::from_secs(2))
        .ok_or("Het orgel wordt geladen. Probeer daarna opnieuw")?;
    let current = state.current_organ_id.read();
    let id = current.as_deref().ok_or("Geen orgel geladen")?;
    if library::pad_sleutel(id) != library::pad_sleutel(organ_id) {
        return Err("Het geladen orgel is gewijzigd. Vernieuw de klepbediening".into());
    }
    let plan = state.project_wind_plan.read();
    let plan = plan.as_ref().ok_or("Dit orgel heeft geen bronwindnetwerk")?;
    let (index, control) = plan.controls.iter().enumerate().find(|(_, control)| control.id == control_id)
        .ok_or("Deze klepbesturing bestaat niet in het geladen orgel")?;
    if control.automatic { return Err("Deze regelaar volgt automatisch de bronbalg of besturingsketen".into()); }
    if !control.project_stop_ids.is_empty() { return Err("Deze klep volgt de projectregisters. Bedien het gekoppelde register".into()); }
    let value = crate::project_wind_controls::normalise(control.kind, value)?;
    let mut values = state.project_wind_controls.read().clone();
    values.insert(control_id.to_owned(), value);
    let _writer = ZIJBESTAND_SCHRIJVER.lock();
    let settings = {
        let mut lib = state.organ_library.write();
        let mut updated = lib.clone();
        let fallback = if instellingen_in_bibliotheek(&lib, id).is_none() { lees_eigen_zijbestand(id)? } else { None };
        let mut settings = instellingen_in_bibliotheek(&lib, id).cloned().or(fallback).unwrap_or_default();
        settings.project_wind_controls = values.clone();
        let key = settings_library_key(id).ok_or("Geen geldige projectidentiteit voor de instellingen")?;
        updated.settings.retain(|old, _| library::pad_sleutel(old) != library::pad_sleutel(&key));
        updated.settings.insert(key, settings.clone());
        library::probeer_bibliotheek_op_te_slaan(&state.app_data_dir, &updated)
            .map_err(|error| format!("Klepstand niet opgeslagen; de vorige stand is behouden. {error}"))?;
        *lib = updated;
        settings
    };
    let warning = schrijf_eigen_zijbestand_vergrendeld(id, &settings).err()
        .map(|error| format!("Klepstand lokaal opgeslagen. De kopie bij het project kon niet worden bijgewerkt: {error}"));
    *state.project_wind_controls.write() = values;
    state.send_audio_command(AudioCommand::SetProjectWindControl { index, value });
    Ok(ConsoleLayoutSaveResult { warning })
}

/// Read only the requested loaded organ. Passing the expected ID prevents a
/// delayed frontend response from restoring the previous organ's design.
#[tauri::command]
pub fn get_console_layout(state: State<AppState>, organ_id: String) -> Result<Option<serde_json::Value>, String> {
    get_console_layout_inner(&state, &organ_id)
}

pub fn get_console_layout_inner(state: &AppState, organ_id: &str) -> Result<Option<serde_json::Value>, String> {
    let current = state.current_organ_id.read();
    let id = current.as_deref().ok_or("Geen orgel geladen")?;
    controleer_console_orgel(id, organ_id)?;
    Ok(lees_opgeslagen_instellingen(state, id).and_then(|s| s.console_layout))
}

fn controleer_console_orgel(current: &str, expected: &str) -> Result<(), String> {
    if library::pad_sleutel(current) != library::pad_sleutel(expected) {
        return Err("Het geladen orgel is gewijzigd. Open Consolebouwer opnieuw voordat u opslaat".into());
    }
    Ok(())
}

fn neem_console_layout_over(settings: &mut OrganSettings, lib: &library::OrganLibrary, organ_id: &str) {
    settings.console_layout = instellingen_in_bibliotheek(lib, organ_id)
        .and_then(|s| s.console_layout.clone());
}

fn valideer_console_voor_orgel(layout: &crate::console_layout::ConsoleLayout, organ: &OrganInfoDto) -> Result<(), String> {
    layout.validate()?;
    let stops = organ.divisions.iter().flat_map(|d| &d.stops).map(|s| s.id.as_str()).collect();
    let couplers = organ.couplers.as_deref().unwrap_or_default().iter().map(|c| c.id.as_str()).collect();
    layout.validate_targets(&stops, &couplers)
}

/// Transactional library update: a failed durable write leaves the in-memory
/// library and all unrelated organ settings untouched.
fn bewaar_console_layout_in_bibliotheek(
    app_data_dir: &Path,
    lib: &mut library::OrganLibrary,
    organ_id: &str,
    fallback: Option<OrganSettings>,
    layout: Option<crate::console_layout::ConsoleLayout>,
) -> Result<OrganSettings, String> {
    let storage_key = settings_library_key(organ_id).ok_or("Geen geldige projectidentiteit voor de instellingen")?;
    let key = library::pad_sleutel(&storage_key);
    let mut updated = lib.clone();
    let mut settings = instellingen_in_bibliotheek(lib, organ_id).cloned().or(fallback).unwrap_or_default();
    settings.console_layout = layout.map(serde_json::to_value).transpose().map_err(|e| e.to_string())?;
    updated.settings.retain(|id, _| library::pad_sleutel(id) != key);
    updated.settings.insert(storage_key, settings.clone());
    library::probeer_bibliotheek_op_te_slaan(app_data_dir, &updated)
        .map_err(|e| format!("Consoleontwerp niet opgeslagen; het vorige ontwerp is behouden. {}", e))?;
    *lib = updated;
    Ok(settings)
}

#[tauri::command]
pub fn set_console_layout(state: State<AppState>, organ_id: String, layout: Option<crate::console_layout::ConsoleLayout>) -> Result<ConsoleLayoutSaveResult, String> {
    set_console_layout_inner(&state, &organ_id, layout)
}

pub fn set_console_layout_inner(state: &AppState, organ_id: &str, layout: Option<crate::console_layout::ConsoleLayout>) -> Result<ConsoleLayoutSaveResult, String> {
    // Same lock order as loading and autosave. An Apply belongs to exactly one
    // loaded definition, even when its sibling definition uses the same folder.
    let _gate = state.load_switch_gate.try_lock_for(std::time::Duration::from_secs(2))
        .ok_or("Het orgel wordt geladen of de audio-uitgang wisselt. Probeer daarna opnieuw")?;
    let current = state.current_organ_id.read();
    let id = current.as_deref().ok_or("Geen orgel geladen")?;
    controleer_console_orgel(id, organ_id)?;
    {
        let loaded = state.loaded_organ_info.read();
        let organ = loaded.as_ref().ok_or("Geen orgel geladen")?;
        controleer_console_orgel(&organ.id, id)?;
        if let Some(ref layout) = layout { valideer_console_voor_orgel(layout, organ)?; }
    }
    let _writer = ZIJBESTAND_SCHRIJVER.lock();
    if migratie_wacht_op_laden(id) { return Err("Laad eerst het orgel opnieuw om de instellingenmigratie af te ronden".into()); }
    let settings = {
        let mut lib = state.organ_library.write();
        let fallback = if instellingen_in_bibliotheek(&lib, id).is_some() {
            None
        } else { lees_eigen_zijbestand(id)? };
        bewaar_console_layout_in_bibliotheek(&state.app_data_dir, &mut lib, id, fallback, layout)?
    };
    let warning = schrijf_eigen_zijbestand_vergrendeld(id, &settings).err().map(|error| {
        warn!("Consoleontwerp lokaal opgeslagen, zijbestand niet bijgewerkt: {}", error);
        format!("Het consoleontwerp is lokaal opgeslagen. De kopie bij de sampleset kon niet worden bijgewerkt: {}", error)
    });
    Ok(ConsoleLayoutSaveResult { warning })
}

#[cfg(test)]
mod console_layout_opslag_tests {
    use super::*;

    fn map(name: &str) -> PathBuf {
        static NUMBER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("jm-console-{name}-{}-{unique}-{}", std::process::id(), NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn console_ontwerpen_van_twee_definities_in_een_map_blijven_apart_na_herstart() {
        let dir = map("twee-definities");
        let data = dir.join("profile"); std::fs::create_dir(&data).unwrap();
        let a = dir.join("A.organ"); let b = dir.join("B.organ");
        std::fs::write(&a, "[Organ]\nChurchName=A").unwrap();
        std::fs::write(&b, "[Organ]\nChurchName=B").unwrap();
        let aid = a.to_string_lossy().to_string(); let bid = b.to_string_lossy().to_string();
        let mut lib = library::OrganLibrary::default();
        lib.settings.insert(aid.clone(), OrganSettings { master_volume_db: Some(-3.0), ..Default::default() });
        lib.settings.insert(bid.clone(), OrganSettings { master_volume_db: Some(-9.0), ..Default::default() });
        let la = crate::console_layout::tests::layout();
        let mut lb = la.clone(); lb.name = "Console B".into(); lb.theme = "ivory".into();
        {
            let _guard = ZIJBESTAND_SCHRIJVER.lock();
            let sa = bewaar_console_layout_in_bibliotheek(&data, &mut lib, &aid, None, Some(la.clone())).unwrap();
            let sb = bewaar_console_layout_in_bibliotheek(&data, &mut lib, &bid, None, Some(lb.clone())).unwrap();
            schrijf_eigen_zijbestand_vergrendeld(&aid, &sa).unwrap();
            schrijf_eigen_zijbestand_vergrendeld(&bid, &sb).unwrap();
        }
        assert_ne!(zijbestand_identiteit(&aid).unwrap().0, zijbestand_identiteit(&bid).unwrap().0);
        let reopened = library::load_library(&data);
        assert_eq!(reopened.settings[&aid].console_layout, Some(serde_json::to_value(&la).unwrap()));
        assert_eq!(reopened.settings[&bid].console_layout, Some(serde_json::to_value(&lb).unwrap()));
        assert_eq!(reopened.settings[&aid].master_volume_db, Some(-3.0));
        assert_eq!(reopened.settings[&bid].master_volume_db, Some(-9.0));
        assert_eq!(lees_eigen_zijbestand(&aid).unwrap().unwrap().console_layout, Some(serde_json::to_value(&la).unwrap()));
        assert_eq!(lees_eigen_zijbestand(&bid).unwrap().unwrap().console_layout, Some(serde_json::to_value(&lb).unwrap()));
        assert!(controleer_console_orgel(&aid, &bid).is_err());
    }

    #[test]
    fn mislukte_duurzame_opslag_verandert_geen_instellingen() {
        let dir = map("opslagfout");
        let blocked = dir.join("geen-map"); std::fs::write(&blocked, "bestand").unwrap();
        let mut lib = library::OrganLibrary::default();
        lib.settings.insert("A.organ".into(), OrganSettings { master_volume_db: Some(-6.0), ..Default::default() });
        let before = serde_json::to_value(&lib).unwrap();
        assert!(bewaar_console_layout_in_bibliotheek(&blocked, &mut lib, "A.organ", None, Some(crate::console_layout::tests::layout())).is_err());
        assert_eq!(serde_json::to_value(&lib).unwrap(), before);
        std::fs::write(dir.join("organ_library.json"), "beschadigd").unwrap();
        assert!(bewaar_console_layout_in_bibliotheek(&dir, &mut lib, "A.organ", None, Some(crate::console_layout::tests::layout())).is_err());
        assert_eq!(serde_json::to_value(&lib).unwrap(), before);
        assert_eq!(std::fs::read_to_string(dir.join("organ_library.json")).unwrap(), "beschadigd");
    }

    #[test]
    fn autosave_neemt_laatste_ontwerp_en_bewuste_reset_over() {
        let dir = map("autosave");
        let mut lib = library::OrganLibrary::default();
        // Represents an autosave whose runtime snapshot predates Apply.
        let mut snapshot = OrganSettings::default();
        let design = crate::console_layout::tests::layout();
        bewaar_console_layout_in_bibliotheek(&dir, &mut lib, "A.organ", None, Some(design.clone())).unwrap();
        neem_console_layout_over(&mut snapshot, &lib, "A.organ");
        assert_eq!(snapshot.console_layout, Some(serde_json::to_value(&design).unwrap()));
        // A later reset must not be undone by the same old snapshot.
        bewaar_console_layout_in_bibliotheek(&dir, &mut lib, "A.organ", None, None).unwrap();
        neem_console_layout_over(&mut snapshot, &lib, "A.organ");
        assert!(snapshot.console_layout.is_none());
        assert!(library::load_library(&dir).settings["A.organ"].console_layout.is_none());
    }

    #[test]
    fn bestaande_instellingen_zonder_ontwerp_blijven_leesbaar() {
        let original = OrganSettings { master_volume_db: Some(-4.0), ..Default::default() };
        let json = serde_json::to_string(&original).unwrap();
        assert!(!json.contains("console_layout"));
        let old: OrganSettings = serde_json::from_str(&json).unwrap();
        assert!(old.console_layout.is_none());
        assert_eq!(old.master_volume_db, Some(-4.0));
    }

    #[test]
    fn onbekend_of_beschadigd_consoleontwerp_beschadigt_geen_andere_instellingen() {
        for design in [serde_json::json!({"version": 99, "future": {"special": [1, 2, 3]}}), serde_json::json!(["ongeldig", 42])] {
            let mut settings = serde_json::to_value(OrganSettings { master_volume_db: Some(-4.0), ..Default::default() }).unwrap();
            settings["console_layout"] = design.clone();
            let read: OrganSettings = serde_json::from_value(settings).unwrap();
            assert_eq!(read.master_volume_db, Some(-4.0));
            assert_eq!(read.console_layout, Some(design.clone()));
            let serialized = serde_json::to_value(read).unwrap();
            assert_eq!(serialized["console_layout"], design);
        }
    }

    fn projectbestand(dir: &Path, filename: &str, uuid: &str) -> String {
        let source = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
        let project = serde_json::json!({
            "schema_version": 1, "id": uuid, "name": "Eigen orgel", "target_a4_hz": 440.0,
            "next_stop_id": 2, "next_division_id": 2,
            "sources": [{"id": source, "path": "Bron.organ", "fingerprint": "test-fixture"}],
            "divisions": [{"id": 1, "name": "Hoofdwerk", "midi_channel": 2, "first_midi_note": 36, "key_count": 61}],
            "stops": [{"id": 1, "source_id": source, "source_stop_id": 1, "division_id": 1}]
        });
        let path = dir.join(filename);
        std::fs::write(&path, serde_json::to_vec(&project).unwrap()).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn project_save_as_uses_one_uuid_settings_entry_for_both_filenames() {
        let dir = map("project-save-as");
        let data = dir.join("profile"); std::fs::create_dir(&data).unwrap();
        let uuid = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
        let first = projectbestand(&dir, "Eigen.jmorgan", uuid);
        let copy = projectbestand(&dir, "Andere naam.jmorgan", uuid);
        let mut lib = library::OrganLibrary::default();
        let key = settings_library_key(&first).unwrap();
        assert_eq!(key, format!("jm-project:{uuid}"));
        assert_eq!(settings_library_key(&copy), Some(key.clone()));
        lib.settings.insert(key.clone(), OrganSettings { master_volume_db: Some(-7.0), ..Default::default() });
        let layout = crate::console_layout::tests::layout();
        let saved = bewaar_console_layout_in_bibliotheek(&data, &mut lib, &copy, None, Some(layout.clone())).unwrap();
        schrijf_eigen_zijbestand(&copy, &saved).unwrap();
        assert_eq!(instellingen_in_bibliotheek(&lib, &first).unwrap().console_layout, Some(serde_json::to_value(&layout).unwrap()));
        assert_eq!(instellingen_in_bibliotheek(&lib, &copy).unwrap().master_volume_db, Some(-7.0));
        assert_eq!(lib.settings.len(), 1);
        let reopened = library::load_library(&data);
        assert_eq!(instellingen_in_bibliotheek(&reopened, &first).unwrap().master_volume_db, Some(-7.0));
        assert_eq!(zijbestand_identiteit(&first).unwrap().0, zijbestand_identiteit(&copy).unwrap().0);
        assert!(!lib.settings.contains_key(&first));
        assert!(!lib.settings.contains_key(&copy));
    }

    #[test]
    fn replacing_project_at_same_path_does_not_inherit_the_previous_uuid_settings() {
        let dir = map("project-replaced");
        let data = dir.join("profile"); std::fs::create_dir(&data).unwrap();
        let old_uuid = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
        let new_uuid = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
        let path = projectbestand(&dir, "Eigen.jmorgan", old_uuid);
        let old_key = settings_library_key(&path).unwrap();
        let old_sidecar = zijbestand_identiteit(&path).unwrap().0;
        let mut lib = library::OrganLibrary::default();
        let old = OrganSettings { master_volume_db: Some(-11.0), ..Default::default() };
        lib.settings.insert(old_key.clone(), old.clone());
        // Old versions might also have left a path-keyed project entry. It
        // must not be a fallback once the UUID at that path changes.
        lib.settings.insert(path.clone(), old.clone());
        schrijf_eigen_zijbestand(&path, &old).unwrap();
        projectbestand(&dir, "Eigen.jmorgan", new_uuid);
        assert!(instellingen_in_bibliotheek(&lib, &path).is_none());
        assert!(lees_eigen_zijbestand(&path).unwrap().is_none());
        assert_ne!(zijbestand_identiteit(&path).unwrap().0, old_sidecar);
        let layout = crate::console_layout::tests::layout();
        let saved = bewaar_console_layout_in_bibliotheek(&data, &mut lib, &path, None, Some(layout)).unwrap();
        assert_eq!(saved.master_volume_db, None);
        assert_eq!(lib.settings[&old_key].master_volume_db, Some(-11.0));
        assert!(lib.settings.contains_key(&format!("jm-project:{new_uuid}")));
        assert!(old_sidecar.is_file());
    }
}

/// Ruwe opgeslagen instellingen: bibliotheek (AppData), anders de
/// .jm-settings.json naast het orgel. Geen afstemming op het geladen orgel —
/// dat doet instellingen_voor_frontend.
fn lees_opgeslagen_instellingen(state: &AppState, organ_id: &str) -> Option<OrganSettings> {
    instellingen_uit_bibliotheek(state, organ_id)
        .or_else(|| lees_eigen_zijbestand(organ_id).ok().flatten())
}

/// Opgeslagen instellingen zoals de frontend ze mag TOEPASSEN: de nagebootste
/// tremulant staat uit voor divisies met echte opnamen. Zonder deze stap zette
/// Console.svelte (loadAudioSettingsForOrgan → tremLfoEnabled →
/// set_tremulant_lfo) een 0.7.38-`enabled=true` alsnog als LFO over de opnamen
/// heen en pushte hij die stand via persist_tremulant_config terug in de
/// spiegel. Zonder geladen orgel ongewijzigd. Logt niets: restore_organ_settings
/// meldde het al één keer bij de load.
fn instellingen_voor_frontend(state: &AppState, mut settings: OrganSettings) -> OrganSettings {
    let organ = state.loaded_organ_info.read();
    if let Some(o) = organ.as_ref() {
        let (trems, _) = nagebootste_tremulant_voor_herstel(&settings.division_tremulants, &o.divisions);
        settings.division_tremulants = trems;
        if crate::organ_project::is_project_path(Path::new(&o.id)) {
            let actions = project_midi_actions(o);
            settings.preset_bindings = project_bindings_for_restore(
                true, &settings.preset_bindings, settings.project_midi_actions.as_ref(), &actions);
            settings.project_midi_actions = Some(actions);
            settings.midi_mappings = state.get_midi_mappings().into_iter().map(|mapping| MidiMappingSaved {
                division: mapping.division, channel: mapping.channel, transpose: mapping.transpose,
                first_midi_note: mapping.first_midi_note, last_midi_note: mapping.last_midi_note,
                short_octave: mapping.short_octave,
            }).collect();
            settings.project_midi_divisions = state.project_midi_divisions.read().clone();
            settings.project_wind_controls = state.project_wind_controls.read().clone();
        }
    }
    settings
}

/// Export all settings to a JSON file
#[tauri::command]
pub fn export_settings(state: State<AppState>, path: String) -> Result<(), String> {
    let organ_id = state.current_organ_id.read().clone()
        .ok_or("Geen orgel geladen")?;
    let orgel = herkomst_geladen_orgel(&state)?.0;
    let lib = state.organ_library.read();
    let settings = instellingen_in_bibliotheek(&lib, &organ_id)
        .ok_or("Geen instellingen gevonden")?;
    let json = serde_json::to_string_pretty(&crate::import_herkomst::Export { orgel, instellingen: settings })
        .map_err(|e| format!("Serialisatie fout: {}", e))?;
    crate::library::schrijf_atomair(Path::new(&path), &json)
        .map_err(|e| format!("Kan niet schrijven naar {}: {}", path, e))?;
    info!("Exported settings to {}", path);
    Ok(())
}

/// Herkomst en klaviernamen van het geladen orgel, om een instellingenbestand mee te vergelijken.
fn herkomst_geladen_orgel(state: &AppState) -> Result<(crate::import_herkomst::Herkomst, Vec<String>), String> {
    let loaded = state.loaded_organ_info.read();
    let organ = loaded.as_ref().ok_or("Geen orgel geladen")?;
    Ok((crate::import_herkomst::Herkomst::van(&organ.name, &organ.id),
        organ.divisions.iter().map(|d| d.name.clone()).collect()))
}

/// Hoort dit instellingenbestand bij het geladen orgel? Verandert niets; de interface vraagt zo nodig bevestiging.
#[tauri::command]
pub fn check_settings_import(state: State<AppState>, path: String) -> Result<crate::import_herkomst::Oordeel, String> {
    let json = lees_instellingenbestand(Path::new(&path))?;
    let (huidig, divisies) = herkomst_geladen_orgel(&state)?;
    crate::import_herkomst::beoordeel(&json, &huidig, &divisies)
}

/// Import settings from a JSON file
#[tauri::command]
pub fn import_settings(state: State<AppState>, path: String, organ_id: String) -> Result<OrganSettings, String> {
    import_settings_inner(&state, &path, &organ_id)
}

pub fn import_settings_inner(state: &AppState, path: &str, organ_id: &str) -> Result<OrganSettings, String> {
    let json = lees_instellingenbestand(Path::new(&path))?;
    let mut settings: OrganSettings = serde_json::from_str(&json)
        .map_err(|e| format!("Ongeldig formaat: {}", e))?;

    // A portable console is validated against this organ before any settings
    // change. Keep the load gate until the checked library write completes.
    let _gate = state.load_switch_gate.lock();
    let current = state.current_organ_id.read();
    let loaded_id = current.as_deref().ok_or("Geen orgel geladen")?;
    controleer_console_orgel(loaded_id, &organ_id)?;
    {
        let plan = state.project_wind_plan.read();
        settings.project_wind_controls = match plan.as_ref() {
            Some(plan) => {
                for control in &plan.controls {
                    if let Some(value) = settings.project_wind_controls.get(&control.id) {
                        crate::project_wind_controls::normalise(control.kind, *value)?;
                    }
                }
                crate::project_wind_controls::restore(plan, &settings.project_wind_controls)
            }
            None => HashMap::new(),
        };
    }
    if let Some(ref raw_layout) = settings.console_layout {
        let layout: crate::console_layout::ConsoleLayout = serde_json::from_value(raw_layout.clone())
            .map_err(|e| format!("Ongeldig consoleontwerp in instellingen: {}", e))?;
        let loaded = state.loaded_organ_info.read();
        valideer_console_voor_orgel(&layout, loaded.as_ref().ok_or("Geen orgel geladen")?)?;
    }
    // Vinkjes per orgel die het bestand nog niet kent, blijven zoals ze nu staan (niet bij een geforceerde proef).
    if !state.vlag_overrides.read().contains_key(&library::pad_sleutel(loaded_id)) {
        state.orgel_vlaggen.read().vul_ontbrekende_in(&mut settings);
    }
    let _writer = ZIJBESTAND_SCHRIJVER.lock();
    let settings_key = settings_library_key(loaded_id).ok_or("Geen geldige projectidentiteit voor de instellingen")?;
    {
        let mut lib = state.organ_library.write();
        // Importeren vervangt alles van dit orgel: eerst een reservekopie van de bibliotheek.
        let bytes = serde_json::to_vec_pretty(&*lib).map_err(|e| e.to_string())?;
        bewaar_migratie_reserve(&state.app_data_dir.join("organ_library.json"), &bytes)?;
        let mut updated = lib.clone();
        updated.settings.retain(|id, _| library::pad_sleutel(id) != library::pad_sleutel(&settings_key));
        updated.settings.insert(settings_key, settings.clone());
        library::probeer_bibliotheek_op_te_slaan(&state.app_data_dir, &updated)?;
        *lib = updated;
    }
    // Het geladen orgel draait nog met de oude waarden. Tot het opnieuw is geladen mag geen enkele opslag
    // (ook niet uit een ander venster) die over de import heen zetten. Nog onder de load-gate gezet.
    migraties_in_afwachting().lock().insert(library::pad_sleutel(loaded_id));
    restore_project_wind_controls(state, loaded_id);
    info!("Imported settings from {}", path);
    Ok(settings)
}

/// Map waarin handmatig gekozen orgelafbeeldingen als kopie terechtkomen.
/// Kopiëren (i.p.v. het pad onthouden) is bewust: de bron kan een USB-stick of
/// een tijdelijke map zijn.
fn organ_images_dir(state: &AppState) -> std::path::PathBuf {
    state.app_data_dir.join("organ_images")
}

/// Korte, stabiele bestandsnaam voor de kopie (FNV-1a 64 over het orgel-id).
fn image_copy_stem(id: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.to_lowercase().as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{:016x}", h)
}

/// Was de bronmap waarin `find_organ_image` zoekt op dít moment leesbaar?
///
/// Nodig om de negatieve cache (`image_searched`) eerlijk te houden: de
/// zoektocht geeft None zowel bij "gezocht en niets gevonden" als bij "kon
/// niet zoeken" (USB eruit, netwerkschijf weg, geen rechten). Zonder dit
/// onderscheid zou zo'n orgel voorgoed als "geen foto" vastliggen, ook nadat
/// de schijf er weer is.
///
/// `read_dir` en niet alleen `is_dir()`: een netwerkpad kan bestaan en tóch
/// onleesbaar zijn. De mappaden volgen `find_organ_image`: bij een
/// orgelbestand de map eromheen, bij een sample-map het pad zelf.
///
/// Hauptwerk: de zoektocht loopt óók door `<pakketwortel>/OrganInstallationPackages/<pakket>/`
/// (daar staat de consolefoto, niet naast de definitie). Staan de pakketten op
/// een losgekoppelde schijf terwijl de definitiemap wél leesbaar is, dan is er
/// dus NIET doorzocht — anders lag "geen foto" voorgoed vast. Alleen als de
/// pakketmap leesbaar was, telt de zoektocht als gedaan; geen pakketwortel
/// (`find_package_root` = None, de pakketten zijn onvindbaar) telt evenmin.
fn afbeeldingsbron_leesbaar(source_path: &str, source_type: &str) -> bool {
    let src = Path::new(source_path);
    let is_organ_file = source_type == "organ_file";
    let dir = if is_organ_file {
        match src.parent() {
            Some(p) => p.to_path_buf(),
            None => return false,
        }
    } else {
        src.to_path_buf()
    };
    if std::fs::read_dir(&dir).is_err() {
        return false;
    }
    if is_organ_file && vpo_sampler::is_hauptwerk_path(src) {
        return match vpo_sampler::find_package_root(src) {
            Some(root) => std::fs::read_dir(vpo_sampler::padzoek::pakketten_map(&root)).is_ok(),
            None => false,
        };
    }
    true
}

/// Afbeelding voor een bibliotheekkaart, op ID (= genormaliseerd bronpad).
///
/// Gebruikt de afbeelding die in de bibliotheek is opgeslagen; alleen als die
/// er niet is én er met deze zoekversie nog niet gezocht is, wordt de
/// zoektocht gedaan — en het resultaat (ook "niets gevonden") in de entry
/// vastgelegd. Zonder die negatieve cache scande elke opening van de
/// bibliotheek, en élk extra registervenster, de hele sampleset opnieuw.
#[tauri::command]
pub fn get_organ_image(state: State<AppState>, id: String) -> Option<String> {
    let norm = crate::library::pad_sleutel;
    let key = norm(&id);

    let (pad, source_path, source_type, manual, al_gezocht, in_lib) = {
        let lib = state.organ_library.read();
        match lib.organs.iter().find(|o| norm(&o.id) == key || norm(&o.source_path) == key) {
            Some(e) => (
                e.image_path.clone(),
                e.source_path.clone(),
                e.source_type.clone(),
                e.image_manual,
                e.image_searched == Some(library::IMAGE_SEARCH_VERSION),
                true,
            ),
            None => (
                None,
                id.clone(),
                if is_organ_file_id(&id) { "organ_file".to_string() } else { "sample_directory".to_string() },
                false,
                false,
                false,
            ),
        }
    };

    if let Some(p) = pad.as_ref() {
        if Path::new(p).is_file() {
            return library::image_to_base64(p);
        }
    }
    // Handmatige keuze waarvan het bestand weg is: niet stilletjes een andere
    // afbeelding gaan zoeken — de gebruiker heeft bewust gekozen.
    if manual || al_gezocht {
        return None;
    }

    let found = library::find_organ_image(&source_path, &source_type);
    // "Niets gevonden" en "kon niet zoeken" zien er allebei uit als None. Alleen
    // het eerste mag in de negatieve cache: anders krijgt een orgel op een
    // losgekoppelde USB- of netwerkschijf voorgoed het stempel "geen foto".
    let bron_leesbaar = found.is_some() || afbeeldingsbron_leesbaar(&source_path, &source_type);
    if in_lib && bron_leesbaar {
        let mut lib = state.organ_library.write();
        if let Some(e) = lib.organs.iter_mut().find(|o| norm(&o.id) == key || norm(&o.source_path) == key) {
            e.image_path = found.clone();
            e.image_searched = Some(library::IMAGE_SEARCH_VERSION);
        }
        drop(lib); // save_library() neemt zelf een read-lock (parking_lot)
        state.save_library();
    }
    library::image_to_base64(&found?)
}

/// Kies handmatig een afbeelding voor een bibliotheekkaart, of zet hem terug
/// op automatisch zoeken (`path = None`). Het gekozen bestand wordt naar
/// `<app-data>/organ_images/` gekopieerd zodat de kaart blijft werken als de
/// bron (USB, Downloads) verdwijnt.
#[tauri::command]
pub fn set_organ_image(state: State<AppState>, id: String, path: Option<String>) -> Result<OrganLibraryEntry, String> {
    let norm = crate::library::pad_sleutel;
    let key = norm(&id);
    let map = organ_images_dir(&state);

    // Doelbestand eerst klaarzetten (buiten de lock — kopiëren kan traag zijn).
    let nieuw: Option<String> = match path.as_ref() {
        Some(src) => {
            let src_path = Path::new(src);
            if !library::has_image_extension(src_path) {
                return Err("Geen ondersteund afbeeldingsformaat (jpg, jpeg, png, bmp, webp)".to_string());
            }
            if !src_path.is_file() {
                return Err(format!("Bestand niet gevonden: {}", src));
            }
            let ext = src_path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "jpg".into());
            std::fs::create_dir_all(&map).map_err(|e| format!("Kan map niet maken: {}", e))?;
            let doel = map.join(format!("{}.{}", image_copy_stem(&key), ext));
            std::fs::copy(src_path, &doel).map_err(|e| format!("Kopiëren mislukt: {}", e))?;
            Some(doel.to_string_lossy().to_string())
        }
        None => None,
    };

    let (entry, oud) = {
        let mut lib = state.organ_library.write();
        let e = lib.organs.iter_mut()
            .find(|o| norm(&o.id) == key || norm(&o.source_path) == key)
            .ok_or_else(|| format!("Orgel niet in de bibliotheek: {}", id))?;
        let oud = e.image_path.clone();
        match &nieuw {
            Some(p) => {
                e.image_path = Some(p.clone());
                e.image_manual = true;
                e.image_searched = Some(library::IMAGE_SEARCH_VERSION);
            }
            None => {
                // Terug naar automatisch: de negatieve cache wissen zodat er
                // bij de volgende opening opnieuw gezocht wordt.
                e.image_path = None;
                e.image_manual = false;
                e.image_searched = None;
            }
        }
        (e.clone(), oud)
    };
    // Oude kopie opruimen (alleen in onze eigen map, nooit het origineel van
    // de gebruiker).
    if let Some(o) = oud {
        if Some(&o) != nieuw.as_ref() && Path::new(&o).starts_with(&map) {
            let _ = std::fs::remove_file(&o);
        }
    }
    state.save_library();
    info!("Orgelafbeelding ingesteld voor {}: {:?}", id, entry.image_path);
    Ok(entry)
}

/// Online zoeken naar orgelfoto's (0.8.74): opt-in schakelaar.
/// Standaardwaarde = uit, zodat we niet zonder toestemming naar externe
/// servers gaan.
#[tauri::command]
pub fn get_online_image_search_enabled(state: State<AppState>) -> bool {
    state.organ_library.read().online_image_search_enabled
}

#[tauri::command]
pub fn set_online_image_search_enabled(state: State<AppState>, enabled: bool) -> Result<(), String> {
    {
        let mut lib = state.organ_library.write();
        lib.online_image_search_enabled = enabled;
    }
    state.save_library();
    info!("Online zoeken naar orgelfoto's: {}", if enabled { "aan" } else { "uit" });
    Ok(())
}

/// Zoek bij Wikimedia Commons naar foto's voor dít orgel. Sinds 0.8.88 wordt
/// de zoekcontext uit álle beschikbare set-informatie opgebouwd: de
/// bibliotheek-entry, de ODF-kop (kerk, plaats, bouwer, opmerkingen), het
/// Hauptwerk info-HTML, readme-/info-bestanden naast de set en het JM-Rec-
/// manifest. Daaruit komen tot vier zoektermen (kerk + plaats, naam + plaats,
/// bouwer + plaats, oude combinatie); de treffers worden samengevoegd. Naar
/// buiten gaan alleen die zoektermen — nooit paden of bestandsinhoud.
/// Vereist dat de gebruiker [`set_online_image_search_enabled`] eerder aan
/// heeft gezet.
fn bibliotheek_entry(state: &AppState, id: &str) -> Result<crate::library::OrganLibraryEntry, String> {
    let norm = crate::library::pad_sleutel;
    let key = norm(id);
    state.organ_library.read().organs.iter()
        .find(|o| norm(&o.id) == key || norm(&o.source_path) == key)
        .cloned()
        .ok_or_else(|| format!("Orgel niet in de bibliotheek: {}", id))
}

/// Wat de set zelf over kerk, plaats en bouwer zegt (ODF-kop, manifest,
/// info-HTML en readme-teksten). Alleen lokaal gelezen.
fn online_zoek_context(entry: &crate::library::OrganLibraryEntry) -> crate::library_online::ZoekContext {
    use crate::library_online as lo;
    let mut ctx = lo::ZoekContext {
        naam: entry.name.clone(),
        bouwer: entry.builder.clone(),
        plaats: entry.location.clone(),
        ..Default::default()
    };
    let bron = Path::new(&entry.source_path);
    let lower = entry.source_path.to_lowercase();
    if lower.ends_with("_hauptwerk_xml") {
        let mut info_html: Option<PathBuf> = None;
        if let Some(g) = lo::lees_hw_general_licht(bron) {
            if ctx.plaats.trim().is_empty() { ctx.plaats = g.plaats.clone(); }
            if ctx.bouwer.trim().is_empty() { ctx.bouwer = g.bouwer.clone(); }
            ctx.kerk = g.naam.clone();
            ctx.opmerkingen = g.opmerkingen.clone();
            if let (Some(root), Some(pid)) = (vpo_sampler::hauptwerk::find_package_root(bron), g.pakket_id) {
                if !g.info_bestand.is_empty() {
                    if let Some(pkg) = vpo_sampler::hauptwerk::scan_package_dirs(&root).get(&pid) {
                        let p = pkg.join(g.info_bestand.replace('\\', "/"));
                        if p.is_file() { info_html = Some(p); }
                    }
                }
            }
        }
        ctx.teksten = lo::teksten_uit_map(bron.parent(), info_html.as_deref());
    } else if lower.ends_with(".organ") {
        if let Some(info) = lees_organ_sectie_licht(bron) {
            if ctx.plaats.trim().is_empty() { ctx.plaats = info.church_address.clone(); }
            if ctx.bouwer.trim().is_empty() { ctx.bouwer = info.organ_builder.clone(); }
            ctx.kerk = info.church_name.clone();
            ctx.opmerkingen = info.organ_comments.clone();
        }
        ctx.teksten = lo::teksten_uit_map(bron.parent(), None);
    } else {
        // Mapscan: het JM-Rec-manifest is de enige harde bron; verder
        // readme-/info-bestanden in de map.
        if let Some(m) = jm_rec_manifest_in_dir(bron) {
            if !m.kerk.trim().is_empty() { ctx.kerk = m.kerk.trim().to_string(); }
            if !m.bouwer.trim().is_empty() { ctx.bouwer = m.bouwer.trim().to_string(); }
            if !m.plaats.trim().is_empty() { ctx.plaats = m.plaats.trim().to_string(); }
        }
        ctx.teksten = lo::teksten_uit_map(Some(bron), None);
    }

    ctx
}

/// De zoekvelden (kerk, plaats, bouwer) zoals ze uit de set af te leiden
/// zijn; het zoekvenster toont ze bewerkbaar (0.9.38).
#[tauri::command]
pub async fn online_zoekvelden(state: State<'_, AppState>, id: String)
    -> Result<crate::library_online::ZoekVelden, String>
{
    let entry = bibliotheek_entry(&state, &id)?;
    tokio::task::spawn_blocking(move || crate::library_online::afgeleide_velden(&online_zoek_context(&entry)))
        .await
        .map_err(|e| format!("Zoektaak mislukt: {}", e))
}

#[tauri::command]
pub async fn search_online_image(
    state: State<'_, AppState>,
    id: String,
    query: Option<String>,
    velden: Option<crate::library_online::ZoekVelden>,
) -> Result<Vec<crate::library_online::OnlineImageHit>, String>
{
    use crate::library_online as lo;
    let entry = bibliotheek_entry(&state, &id)?;
    // Eigen zoekterm (0.8.92): wint van de automatische termen uit de set.
    let termen = match query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => vec![q.to_string(), lo::met_orgelwoord(q.to_string())],
        None => match velden {
            // Door de gebruiker bijgestuurde velden (0.9.38).
            Some(v) => lo::zoek_termen_uit_velden(&entry.name, &v),
            None => {
                let ctx = tokio::task::spawn_blocking({
                    let entry = entry.clone();
                    move || online_zoek_context(&entry)
                }).await.map_err(|e| format!("Zoektaak mislukt: {}", e))?;
                lo::zoek_termen(&ctx)
            }
        },
    };
    info!("Online zoeken naar orgelfoto: {:?}", termen);
    let hits = tokio::task::spawn_blocking(move || lo::zoek_commons_meervoudig(&termen))
        .await
        .map_err(|e| format!("Zoektaak mislukt: {}", e))?;
    Ok(hits)
}

/// Kies een online-treffer: download hem, bewaar in de app-datamap, en zet
/// hem als handmatige afbeelding + attributie bij de bibliotheek-entry.
#[tauri::command]
pub async fn apply_online_image(
    state: State<'_, AppState>,
    id: String,
    hit: crate::library_online::OnlineImageHit,
) -> Result<OrganLibraryEntry, String>
{
    let norm = crate::library::pad_sleutel;
    let key = norm(&id);
    let map = organ_images_dir(&state);
    let stem = image_copy_stem(&key);
    let hit_c = hit.clone();
    let doel = tokio::task::spawn_blocking(move || crate::library_online::download_naar(&map, &stem, &hit_c))
        .await
        .map_err(|e| format!("Downloadtaak mislukt: {}", e))??;
    let credit = crate::library_online::ImageCredit {
        source_url: hit.source_page.clone(),
        source_name: hit.source_name.clone(),
        author: hit.author.clone(),
        license: hit.license.clone(),
        title: Some(hit.title.clone()),
    };
    let (entry, oud) = {
        let mut lib = state.organ_library.write();
        let e = lib.organs.iter_mut()
            .find(|o| norm(&o.id) == key || norm(&o.source_path) == key)
            .ok_or_else(|| format!("Orgel niet in de bibliotheek: {}", id))?;
        let oud = e.image_path.clone();
        e.image_path = Some(doel.to_string_lossy().to_string());
        e.image_manual = true;
        e.image_searched = Some(library::IMAGE_SEARCH_VERSION);
        e.image_credit = Some(credit);
        (e.clone(), oud)
    };
    let eigen_map = organ_images_dir(&state);
    if let Some(o) = oud {
        if Path::new(&o).starts_with(&eigen_map) && Some(&o) != entry.image_path.as_ref() {
            let _ = std::fs::remove_file(&o);
        }
    }
    state.save_library();
    info!("Online orgelfoto toegepast voor {}: {:?}", id, entry.image_path);
    Ok(entry)
}

#[tauri::command]
pub fn get_saved_presets(state: State<AppState>) -> HashMap<String, PresetData> {
    let organ_id = state.current_organ_id.read().clone();
    let organ_id = match organ_id {
        Some(id) => id,
        None => return HashMap::new(),
    };
    let lib = state.organ_library.read();
    instellingen_in_bibliotheek(&lib, &organ_id).map(|s| s.presets.clone()).unwrap_or_default()
}

/// Bewaarde setzergeheugens 2 t/m 8 van het geladen orgel.
#[tauri::command]
pub fn get_saved_preset_niveaus(state: State<AppState>) -> HashMap<String, HashMap<String, PresetData>> {
    let Some(organ_id) = state.current_organ_id.read().clone() else { return HashMap::new() };
    let lib = state.organ_library.read();
    instellingen_in_bibliotheek(&lib, &organ_id).map(|s| s.preset_niveaus.clone()).unwrap_or_default()
}

#[tauri::command]
pub fn restore_preset_bindings(
    state: State<AppState>,
    bindings: Vec<PresetBindingSaved>,
    project_midi_actions: Option<HashMap<String, u32>>,
) {
    use crate::state::MidiPresetBinding;

    let organ = state.loaded_organ_info.read();
    let is_project = organ.as_ref().is_some_and(|organ| crate::organ_project::is_project_path(Path::new(&organ.id)));
    let current = organ.as_ref().map(self::project_midi_actions).unwrap_or_default();
    let bindings = project_bindings_for_restore(is_project, &bindings, project_midi_actions.as_ref(), &current);
    drop(organ);
    let midi_bindings: Vec<MidiPresetBinding> = bindings.into_iter().filter_map(|b| {
        saved_to_preset_binding(&b).ok()
    }).collect();
    state.set_preset_bindings_replace(midi_bindings);
}

#[tauri::command]
pub fn restore_swell_bindings(state: State<AppState>, bindings: Vec<SwellBindingSaved>) {
    let swell = swell_bindings_from_saved(&state, &bindings);
    state.set_swell_bindings_replace(swell);
    apply_swell_positions(&state);
}

/// Opgeslagen zwelbindingen → runtime-bindingen. De divisie-index wordt uit de
/// divisienaam van het geladen orgel herleid; een binding op een naam die dit
/// orgel niet (meer) kent wordt overgeslagen (met melding) — anders stuurde de
/// zweltrede na een her-import met verschoven divisievolgorde het verkeerde
/// klavier aan. Zonder geladen orgel blijft de opgeslagen index gelden.
fn swell_bindings_from_saved(state: &AppState, saved: &[SwellBindingSaved]) -> Vec<crate::state::SwellBinding> {
    use crate::state::SwellBinding;
    let (division_names, acoustics) = {
        let organ = state.loaded_organ_info.read();
        (organ.as_ref().map(|o| o.divisions.iter().map(|d| d.name.clone()).collect::<Vec<String>>()),
         organ.as_ref().and_then(|o| o.acoustics.clone()))
    };
    saved.iter().filter_map(|b| {
        let division_index = match &division_names {
            Some(names) => match names.iter().position(|n| *n == b.division_name) {
                Some(i) => i as u8,
                // Zwelkast uit de akoestische configuratie (0.8.94): de koppeling
                // heet enclosure:<id> en hoort bij kastslot 128 + slot. Zonder
                // deze tak viel elke ingeleerde kastpedaal weg bij herladen of
                // herstarten, en veranderde de pedaal het volume niet meer.
                None => match crate::acoustics::enclosure_index_from_name(&b.division_name, acoustics.as_ref()) {
                    Some(i) => i,
                    None => {
                        warn!("Zwelbinding voor '{}' overgeslagen: divisie of zwelkast bestaat niet in dit orgel", b.division_name);
                        return None;
                    }
                },
            },
            None => b.division_index,
        };
        Some(SwellBinding {
            division_name: b.division_name.clone(),
            division_index,
            channel: b.channel,
            cc_num: b.cc_num,
            min_val: b.min_val,
            max_val: b.max_val,
            invert: b.invert,
            last_value: b.last_value,
        })
    }).collect()
}

/// Zet de laatst bekende zwelstand per binding terug op de audio-thread én in
/// de UI-spiegel (division_gains). Nodig na elke orgel-(her)laad en audio-
/// wissel: RegisterStopDivisionMap/ClearSamples zetten de audio-gains hard op
/// 1.0 terwijl de fysieke trede dicht kan staan. Zonder bekende stand blijft
/// 1.0 (open) het veilige default.
pub fn apply_swell_positions(state: &AppState) {
    use crate::state::swell_gain_from_cc;
    let bindings = state.get_swell_bindings();
    let mut n = 0;
    for b in bindings.iter() {
        let Some(v) = b.last_value else { continue; };
        let gain = swell_gain_from_cc(v, b.min_val, b.max_val, b.invert);
        state.set_division_gain(b.division_index, gain);
        n += 1;
    }
    if n > 0 {
        info!("Zwelstand hersteld voor {} divisie(s)", n);
    }
}

// ============ MP3-recorder ============

/// Standaardmap voor opnames: ~/Documents/JM-Orgue-opnames (Windows: Mijn Documenten).
fn recordings_default_dir() -> std::path::PathBuf {
    if let Some(docs) = dirs::document_dir() {
        return docs.join("JM-Orgue-opnames");
    }
    std::path::PathBuf::from("JM-Orgue-opnames")
}

/// Genereer een tijdgestempeld bestandspad voor een nieuwe opname.
/// Formaat: jm-orgue-YYYYMMDD-HHMMSS.mp3 of .wav (UTC — zie epoch_to_ymdhms).
fn make_recording_path(custom: Option<String>, wav: bool) -> std::path::PathBuf {
    if let Some(p) = custom { return std::path::PathBuf::from(p); }
    make_timestamped_recording_path(if wav { "wav" } else { "mp3" })
}

/// Bouw een tijdgestempeld opnamepad met de gegeven extensie in de standaard opnamemap.
/// Formaat: jm-orgue-YYYYMMDD-HHMMSS.<ext> (UTC — epoch_to_ymdhms doet geen tijdzone).
fn make_timestamped_recording_path(ext: &str) -> std::path::PathBuf {
    // Geen chrono-afhankelijkheid: gebruik epoch-seconden + simpele kalender-conversie.
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // Converteer naar UTC datetime-componenten (eenvoudige Gregoriaanse conversie).
    let (y, mo, d, h, mi, s) = epoch_to_ymdhms(secs);
    let base = format!("jm-orgue-{:04}{:02}{:02}-{:02}{:02}{:02}", y, mo, d, h, mi, s);
    let dir = recordings_default_dir();
    // Voorkom overschrijven als twee opnames binnen dezelfde seconde starten: voeg een
    // teller toe (-1, -2, ...) als het bestand al bestaat.
    let mut path = dir.join(format!("{}.{}", base, ext));
    let mut counter = 1;
    while path.exists() && counter < 1000 {
        path = dir.join(format!("{}-{}.{}", base, counter, ext));
        counter += 1;
    }
    path
}

/// Zet epoch-seconden om naar (jaar, maand, dag, uur, min, sec) — UTC.
/// pub(crate): midi_archive.rs gebruikt dit als niet-Windows-fallback.
#[allow(dead_code)]
pub(crate) fn epoch_to_ymdhms(epoch: u64) -> (u32, u32, u32, u32, u32, u32) {
    let s = (epoch % 60) as u32;
    let m = ((epoch / 60) % 60) as u32;
    let h = ((epoch / 3600) % 24) as u32;
    let mut days = (epoch / 86400) as i64;
    // 1970-01-01 = donderdag, dag 0.
    let mut year = 1970i32;
    loop {
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dy = if leap { 366 } else { 365 };
        if days < dy { break; }
        days -= dy;
        year += 1;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let mdays = [31, if leap {29} else {28}, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 0usize;
    while month < 12 && days >= mdays[month] {
        days -= mdays[month];
        month += 1;
    }
    (year as u32, (month + 1) as u32, (days + 1) as u32, h, m, s)
}

/// Start een opname van de live audio-output: MP3, of WAV met `format` "wav". Default-pad indien `path` leeg.
#[tauri::command]
pub fn start_recording(state: State<AppState>, path: Option<String>, format: Option<String>) -> Result<String, String> {
    let out_path = make_recording_path(path, format.as_deref() == Some("wav"));

    // Sample rate uit de audio-player lezen (anders 48 kHz fallback).
    let sr: u32 = {
        let ap = state.audio_player.read();
        ap.as_ref().map(|p| *p.sample_rate.read()).unwrap_or(48000)
    };

    // Koppel de recorder aan de audio-thread (globaal static, één opname tegelijk).
    let _ = crate::audio::RECORDER.set(state.recorder.clone());

    state.recorder.start(out_path.clone(), sr)?;
    Ok(out_path.to_string_lossy().to_string())
}

/// Stop de actieve opname, flush + sluit het bestand.
#[tauri::command]
pub fn stop_recording(state: State<AppState>) -> Result<crate::recorder::RecorderStatus, String> {
    state.recorder.stop()?;
    let s = state.recorder.status();
    // Laat de globale RECORDER hangen — een vervolgopname herstart de sender opnieuw.
    Ok(s)
}

/// Status van de huidige (of laatste) opname — voor de UI-poll.
#[tauri::command]
pub fn get_recording_status(state: State<AppState>) -> crate::recorder::RecorderStatus {
    state.recorder.status()
}

/// Zet of de getrokken registratie ("laatste stand") bij orgel-load hersteld wordt.
/// Default = false (schone start). De frontend zet dit bij opstart op basis van een
/// gebruikersinstelling.
#[tauri::command]
pub fn set_restore_registration(state: State<AppState>, enabled: bool) {
    *state.restore_registration.write() = enabled;
}

#[tauri::command]
pub fn get_restore_registration(state: State<AppState>) -> bool {
    *state.restore_registration.read()
}

/// Lees de standaard-opnamemap zodat de UI hem kan tonen / openen.
#[tauri::command]
pub fn get_recordings_dir() -> String {
    recordings_default_dir().to_string_lossy().to_string()
}

// ============ Autostart bij Windows + Computer afsluiten ============

/// Naam waaronder we autostart registreren in HKCU\Software\Microsoft\Windows\CurrentVersion\Run.
#[cfg(target_os = "windows")]
const AUTOSTART_VALUE_NAME: &str = "JM-Orgue";

/// Bepaal het pad naar de geïnstalleerde vpo-app.exe (huidige executable).
/// GEEN letterlijke aanhalingstekens toevoegen: std::process::Command quote't de
/// argument zelf correct op de Windows-commandline, zodat reg.exe het BARE pad
/// (inclusief spaties) als registry-waarde opslaat. Zelf quotes toevoegen zou
/// letterlijke aanhalingstekens in de waarde zetten en autostart laten falen.
#[cfg(target_os = "windows")]
fn current_exe_path() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(exe.to_string_lossy().to_string())
}

/// Staart van het logbestand (en van de vorige sessie, zie de log-rotatie in
/// main.rs) voor de feedback-popup. max_kb begrenst de huidige log; de vorige
/// sessie krijgt de helft, zodat het totaal klein genoeg blijft voor de
/// mail-relay.
#[tauri::command]
pub fn get_log_tail(max_kb: Option<u32>) -> Result<String, String> {
    fn tail_of(path: &std::path::Path, max_bytes: usize) -> Option<String> {
        let data = std::fs::read(path).ok()?;
        if data.is_empty() { return None; }
        let start = data.len().saturating_sub(max_bytes);
        // Niet midden in een regel beginnen: doorschuiven tot na de eerstvolgende newline.
        let mut s = start;
        if s > 0 {
            while s < data.len() && data[s] != b'\n' { s += 1; }
            s = (s + 1).min(data.len());
        }
        Some(String::from_utf8_lossy(&data[s..]).into_owned())
    }
    let dir = dirs::data_dir()
        .map(|d| d.join("nl.jm-orgue.app"))
        .ok_or_else(|| "Geen data-map gevonden".to_string())?;
    let per_file = (max_kb.unwrap_or(24).clamp(1, 128) as usize) * 1024;
    let mut out = String::new();
    if let Some(t) = tail_of(&dir.join("jm-orgue.log"), per_file) {
        out.push_str("==== huidige sessie (jm-orgue.log) ====\n");
        out.push_str(&t);
    }
    if let Some(t) = tail_of(&dir.join("jm-orgue.log.1"), per_file / 2) {
        out.push_str("\n==== vorige sessie (jm-orgue.log.1) ====\n");
        out.push_str(&t);
    }
    if out.is_empty() { out.push_str("(geen logbestand gevonden)"); }
    Ok(out)
}

/// Pak een pakket (GrandOrgue `.orgue` of een RAR-archief, ook meerdelig) uit, of hergebruik een eerdere uitpakking, en geef het pad
/// van de orgeldefinitie terug (C6). De uitpakking staat in de map `pakketten` van de app. Voortgang
/// via het event "jm-orgue:pakket-uitpakken" ({pct}). Zie `pakket_uitpakken.rs`.
#[tauri::command]
pub async fn pak_pakket_uit(app: tauri::AppHandle, state: State<'_, AppState>, pad: String) -> Result<String, String> {
    use tauri::Emitter;
    let pakket = std::path::PathBuf::from(&pad);
    if crate::pakket_uitpakken::soort_van(&pakket).is_none() {
        return Err("Dit is geen .orgue- of .rar-pakket".to_string());
    }
    let basis = state.app_data_dir.join("pakketten");
    let uitkomst = tokio::task::spawn_blocking(move || {
        crate::pakket_uitpakken::pak_pakket_uit(
            &pakket,
            &basis,
            &mut |pct| { let _ = app.emit("jm-orgue:pakket-uitpakken", serde_json::json!({ "pct": pct })); },
            &|| false,
        )
    })
    .await
    .map_err(|e| format!("Uitpaktaak crashte: {}", e))??;
    info!(
        "Pakket {}: {:?}",
        if uitkomst.hergebruikt { "hergebruikt" } else { "uitgepakt" },
        uitkomst.map
    );
    Ok(uitkomst.organ.to_string_lossy().to_string())
}

/// Download de sampleset-zip van `url` en pak hem uit in `doel` (leeg/nieuw). Gedeeld door
/// `download_sampleset` (nieuwe set) en `update_sampleset` (bestaande set bijwerken). Voortgang
/// via `emit(fase, pct)`, afbreekbaar via `geannuleerd`. Uitpakken is zip-slip-veilig (`enclosed_name`).
fn haal_en_pak_sampleset_uit<A, E>(
    doel: &std::path::Path,
    url: &str,
    geannuleerd: &A,
    emit: &E,
) -> Result<(), String>
where
    A: Fn() -> bool,
    E: Fn(&str, u32),
{
    std::fs::create_dir_all(doel).map_err(|e| format!("Doelmap aanmaken mislukt: {}", e))?;
    let zip_pad = doel.join(".download.zip");
    // ---- Downloaden (streaming, met voortgang op content-length, lees-timeout,
    // volledigheidscontrole en annulering) ----
    crate::sampleset_download::download_naar_bestand(
        &crate::sampleset_download::standaard_agent(),
        url,
        &zip_pad,
        crate::sampleset_download::LEES_TIMEOUT,
        geannuleerd,
        &mut |pct| emit("download", pct),
    )?;
    // ---- Uitpakken (zip-slip-veilig via enclosed_name) ----
    emit("uitpakken", 0);
    let file = std::fs::File::open(&zip_pad).map_err(|e| e.to_string())?;
    let mut archief = zip::ZipArchive::new(file).map_err(|e| format!("Zip onleesbaar: {}", e))?;
    let n_entries = archief.len().max(1);
    for i in 0..archief.len() {
        if geannuleerd() {
            return Err(crate::sampleset_download::melding_geannuleerd());
        }
        let mut entry = archief.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else { continue; };
        let uit = doel.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&uit).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = uit.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut f = std::fs::File::create(&uit).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut f).map_err(|e| format!("Uitpakken mislukt: {}", e))?;
        }
        emit("uitpakken", ((i + 1) * 100 / n_entries) as u32);
    }
    let _ = std::fs::remove_file(&zip_pad);
    Ok(())
}

/// Download een sampleset-zip (GitHub-release-asset uit ons eigen
/// samplesets.json-manifest) en pak hem uit in `doel_map`. De map wordt
/// aangemaakt en moet nieuw of leeg zijn. Voortgang via het event
/// "jm-orgue:sampleset-download" ({id, fase: "download"|"uitpakken", pct}).
/// Bij een fout (ook bij annuleren) wordt de (door ons aangemaakte) doelmap
/// weer opgeruimd. Time-outs: 20 s verbinden, 45 s zonder data tijdens het
/// lezen; geen totale tijdsgrens. Zie `sampleset_download.rs`.
#[tauri::command]
pub async fn download_sampleset(app: tauri::AppHandle, state: State<'_, AppState>, id: String, url: String, doel_map: String) -> Result<String, String> {
    use tauri::Emitter;
    // Alleen onze eigen distributieroute: GitHub (release-assets redirecten
    // naar objects.githubusercontent.com — dat volgt ureq zelf).
    if !url.starts_with("https://github.com/") {
        return Err("Alleen GitHub-URL's uit het sampleset-manifest zijn toegestaan".to_string());
    }
    let doel = std::path::PathBuf::from(&doel_map);
    if doel.exists() && std::fs::read_dir(&doel).map(|mut d| d.next().is_some()).unwrap_or(true) {
        return Err(format!("Doelmap bestaat al en is niet leeg: {}", doel_map));
    }
    let emit = {
        let app = app.clone();
        let id = id.clone();
        move |fase: &str, pct: u32| {
            let _ = app.emit("jm-orgue:sampleset-download", serde_json::json!({
                "id": id, "fase": fase, "pct": pct.min(100),
            }));
        }
    };
    // Een nieuw verzoek begint zonder oud annuleringsverzoek voor dit id.
    let annulering = state.sampleset_download_annulering.clone();
    annulering.write().remove(&id);
    let geannuleerd = {
        let annulering = annulering.clone();
        let id = id.clone();
        move || annulering.read().contains(&id)
    };
    let result = tokio::task::spawn_blocking(move || -> Result<String, String> {
        haal_en_pak_sampleset_uit(&doel, &url, &geannuleerd, &emit)?;
        info!("Sampleset gedownload en uitgepakt naar {:?}", doel);
        Ok(doel.to_string_lossy().to_string())
    }).await;
    annulering.write().remove(&id);
    let result = result.map_err(|e| format!("Downloadtaak crashte: {}", e))?;
    if result.is_err() {
        // Halve download niet laten slingeren; de map was van ons.
        let _ = std::fs::remove_dir_all(std::path::Path::new(&doel_map));
    }
    result
}

/// Vraag een lopende sampleset-download (id uit het manifest) af te breken.
/// De download stopt na het eerstvolgende gelezen blok of uitgepakte bestand,
/// ruimt de doelmap op en geeft een `[geannuleerd]`-melding terug.
#[tauri::command]
pub fn cancel_sampleset_download(state: State<AppState>, id: String) {
    state.sampleset_download_annulering.write().insert(id.clone());
    info!("Annulering van sampleset-download gevraagd: {}", id);
}

/// Wissel een net uitgepakte set (`temp`) om met de bestaande set (`doel`): oud opzij, nieuw erin,
/// oud weg. `opzij` is een tijdelijke naam náást `doel`. Niets gaat verloren tot de nieuwe set op
/// zijn plek staat: mislukt het plaatsen van de nieuwe, dan wordt de oude teruggezet. Lukt het opzij
/// zetten van de oude niet (de set is nog geladen, bestanden in gebruik), dan blijft alles zoals het was.
fn wissel_setmap_om(doel: &std::path::Path, temp: &std::path::Path, opzij: &std::path::Path) -> Result<(), String> {
    std::fs::rename(doel, opzij).map_err(|e| format!("De oude set kon niet opzij worden gezet (is hij nog geladen?): {}", e))?;
    if let Err(e) = std::fs::rename(temp, doel) {
        let _ = std::fs::rename(opzij, doel); // terugdraaien: oude set weer op zijn plek
        return Err(format!("De bijgewerkte set op zijn plek zetten mislukt: {}", e));
    }
    let _ = std::fs::remove_dir_all(opzij);
    Ok(())
}

/// Werk een al geïnstalleerde sampleset bij: download de nieuwe zip en vervang de bestaande
/// setmap `doel_map` op dezelfde plek. De nieuwe versie wordt eerst in een tijdelijke map náást
/// de oude uitgepakt; pas als dat lukt wordt omgewisseld (oud opzij, nieuw erin, oud weg), zodat
/// een mislukte of afgebroken download de oude set nooit beschadigt. Lukt het opzij zetten van de
/// oude map niet (de set is nog geladen, bestanden in gebruik), dan blijft alles zoals het was.
/// Zelfde voortgang (`jm-orgue:sampleset-download`) en annulering als `download_sampleset`.
#[tauri::command]
pub async fn update_sampleset(app: tauri::AppHandle, state: State<'_, AppState>, id: String, url: String, doel_map: String) -> Result<String, String> {
    use tauri::Emitter;
    if !url.starts_with("https://github.com/") {
        return Err("Alleen GitHub-URL's uit het sampleset-manifest zijn toegestaan".to_string());
    }
    let doel = std::path::PathBuf::from(&doel_map);
    if !doel.is_dir() {
        return Err(format!("De te vervangen setmap bestaat niet: {}", doel_map));
    }
    let naam = doel.file_name().map(|s| s.to_string_lossy().to_string()).ok_or_else(|| "Ongeldige setmap".to_string())?;
    let temp = doel.with_file_name(format!("{}.jm-update", naam));
    let opzij = doel.with_file_name(format!("{}.jm-oud", naam));
    let emit = {
        let app = app.clone();
        let id = id.clone();
        move |fase: &str, pct: u32| {
            let _ = app.emit("jm-orgue:sampleset-download", serde_json::json!({
                "id": id, "fase": fase, "pct": pct.min(100),
            }));
        }
    };
    let annulering = state.sampleset_download_annulering.clone();
    annulering.write().remove(&id);
    let geannuleerd = {
        let annulering = annulering.clone();
        let id = id.clone();
        move || annulering.read().contains(&id)
    };
    let temp2 = temp.clone();
    let opzij2 = opzij.clone();
    let doel2 = doel.clone();
    let result = tokio::task::spawn_blocking(move || -> Result<String, String> {
        // Restanten van een eerdere mislukte poging opruimen.
        if temp2.exists() { let _ = std::fs::remove_dir_all(&temp2); }
        if opzij2.exists() { let _ = std::fs::remove_dir_all(&opzij2); }
        // Nieuwe versie naast de oude uitpakken (de oude blijft intact tot dit lukt).
        haal_en_pak_sampleset_uit(&temp2, &url, &geannuleerd, &emit)?;
        // Omwisselen: oud opzij, nieuw op zijn plek, oud weg.
        wissel_setmap_om(&doel2, &temp2, &opzij2)?;
        info!("Sampleset bijgewerkt op {:?}", doel2);
        Ok(doel2.to_string_lossy().to_string())
    }).await;
    annulering.write().remove(&id);
    let result = result.map_err(|e| format!("Bijwerktaak crashte: {}", e))?;
    if result.is_err() {
        // De oude set staat er nog (of is teruggezet); alleen de tijdelijke mappen opruimen.
        let _ = std::fs::remove_dir_all(&temp);
        let _ = std::fs::remove_dir_all(&opzij);
    }
    result
}

/// Lees of JM-Orgue ingesteld staat om automatisch te starten bij Windows-aanmelding.
#[tauri::command]
pub fn get_autostart_enabled() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        let output = std::process::Command::new("reg")
            .args(["query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", "/v", AUTOSTART_VALUE_NAME])
            .output()
            .map_err(|e| e.to_string())?;
        Ok(output.status.success())
    }
    #[cfg(not(target_os = "windows"))]
    { Ok(false) }
}

/// Zet/wis de autostart-registratie. Op niet-Windows platforms is dit een no-op.
#[tauri::command]
pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if enabled {
            let exe = current_exe_path()?;
            let status = std::process::Command::new("reg")
                .args(["add", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                       "/v", AUTOSTART_VALUE_NAME, "/t", "REG_SZ", "/d", &exe, "/f"])
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() { return Err("reg add failed".to_string()); }
            info!("Autostart enabled: {}", exe);
        } else {
            // Negeer fout als de waarde toch al weg was.
            let _ = std::process::Command::new("reg")
                .args(["delete", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                       "/v", AUTOSTART_VALUE_NAME, "/f"])
                .status();
            info!("Autostart disabled");
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = enabled; Err("Autostart is alleen op Windows ondersteund".to_string()) }
}

/// Sluit de software en de computer netjes af. Op Windows: `shutdown /s /t 0`.
/// Houdt rekening met opslaan van de laatste stand: de frontend roept eerst
/// flushAutoSave + persistOrganSettings aan voordat deze command wordt aangeroepen.
#[tauri::command]
pub fn shutdown_computer() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        // /s = shutdown, /t 0 = direct, /f = force (sluit apps zonder prompts).
        let status = std::process::Command::new("shutdown")
            .args(["/s", "/t", "0", "/f"])
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() { return Err("shutdown command faalde".to_string()); }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    { Err("Computer afsluiten is alleen op Windows ondersteund".to_string()) }
}

#[cfg(test)]
#[path = "commands_tests/perspective_plan_tests.rs"]
mod perspective_plan_tests;

#[cfg(test)]
#[path = "commands_tests/smf_tests.rs"]
mod smf_tests;

#[cfg(test)]
#[path = "commands_tests/crescendo_save_tests.rs"]
mod crescendo_save_tests;

#[cfg(test)]
#[path = "commands_tests/jmrec_naam_tests.rs"]
mod jmrec_naam_tests;

#[cfg(test)]
#[path = "commands_tests/tremulant_kind_tests.rs"]
mod tremulant_kind_tests;

#[cfg(test)]
#[path = "commands_tests/pedaalbinding_herstel_tests.rs"]
mod pedaalbinding_herstel_tests;

#[cfg(test)]
#[path = "commands_tests/bibliotheek_opfris_tests.rs"]
mod bibliotheek_opfris_tests;

#[cfg(test)]
#[path = "commands_tests/afbeeldingsbron_tests.rs"]
mod afbeeldingsbron_tests;

#[cfg(test)]
#[path = "commands_tests/luisterpositie_tests.rs"]
mod luisterpositie_tests;

#[cfg(test)]
#[path = "commands_tests/motor_start_tests.rs"]
mod motor_start_tests;

#[cfg(test)]
#[path = "commands_tests/instellingenbestand_tests.rs"]
mod instellingenbestand_tests;

#[cfg(test)]
#[path = "commands_tests/setmap_vervangen_tests.rs"]
mod setmap_vervangen_tests;

#[cfg(test)]
#[path = "commands_tests/project_midi_bindings_tests.rs"]
mod project_midi_bindings_tests;

#[cfg(test)]
mod project_galm_tests {
    use super::te_nemen_galm;
    use crate::organ_project::ProjectRoom;

    /// Het project geeft de beginstand; eigen bijstelling bij Klank blijft staan tot het project verandert.
    #[test]
    fn galm_uit_het_project_wordt_een_keer_toegepast() {
        let a = ProjectRoom { ir_path: "C:/kerk.wav".into(), mix: 30.0 };
        let b = ProjectRoom { mix: 50.0, ..a.clone() };
        assert_eq!(te_nemen_galm(Some(&a), None), Some(a.clone()));
        assert_eq!(te_nemen_galm(Some(&a), Some(&a)), None);
        assert_eq!(te_nemen_galm(Some(&b), Some(&a)), Some(b));
        assert_eq!(te_nemen_galm(None, Some(&a)).unwrap().ir_path, "");
        assert_eq!(te_nemen_galm(None, None), None);
    }
}
