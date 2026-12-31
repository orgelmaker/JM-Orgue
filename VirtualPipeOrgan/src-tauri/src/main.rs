//! JM-Orgue Virtual Pipe Organ - Tauri Application
//!
//! Main entry point for the desktop application.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// De `json!`-macro van de test-API-status (`/status`) is zo groot geworden dat
// de standaardlimiet van 128 niveaus niet meer volstaat.
#![recursion_limit = "256"]

mod acoustics;
mod ruimte;
mod audio;
mod audio_prefs_opslag;
mod commando_log;
mod commands;
mod eigen_koppel;
mod pizzicato;
mod console_layout;
mod organ_project;
mod project_wind_controls;
mod crescendo_voorstel;
mod background_sounds;
mod feedback;
mod geheugen;
mod import_pakketroot;
mod interface_mode;
mod library;
mod orgelbundel;
mod import_herkomst;
mod orgelvlaggen;
mod library_online;
mod logging;
mod silence;
mod loop_tool;
mod mengpool;
mod midi_archive;
mod notation;
mod notation_file;
mod musicxml_in;
mod klavar;
mod recorder;
mod remote;
mod retune;
mod rt_melding;
mod rt_prioriteit;
mod rt_toezicht;
mod zwelkast_set;
mod windwerk_set;
mod tremulant_golf_set;

/// Geheugenbeheerder voor de hele app (C2): zie de toelichting bij `mimalloc` in Cargo.toml. De audiothread vraagt geen
/// geheugen aan (regel uit CLAUDE.md), dus dit raakt de mengkern niet.
#[cfg(not(feature = "rt-toezicht"))]
#[global_allocator]
static GEHEUGEN: mimalloc::MiMalloc = mimalloc::MiMalloc;
/// Testbouw met `--features rt-toezicht` (D1): mimalloc met een teller voor aanvragen in de audio-callback.
#[cfg(feature = "rt-toezicht")]
#[global_allocator]
static GEHEUGEN: rt_toezicht::Toezicht = rt_toezicht::Toezicht;
mod set_crescendo;
mod pakket_uitpakken;
mod register_filter;
mod sampleset_download;
mod state;
mod test_api;

use tauri::Manager;
use tracing::info;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use crate::state::AppState;

fn parse_test_api_port() -> Option<u16> {
    // --test-api  (default 8765)
    // --test-api=PORT
    // --test-api PORT
    let args: Vec<String> = std::env::args().collect();
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        if arg == "--test-api" {
            // Volgende arg is poort, of default
            if let Some(next) = iter.next() {
                if let Ok(p) = next.parse() {
                    return Some(p);
                }
            }
            return Some(8765);
        }
        if let Some(rest) = arg.strip_prefix("--test-api=") {
            return rest.parse().ok().or(Some(8765));
        }
    }
    None
}

/// Een expliciet testprofiel voorkomt dat rooktests de gewone bibliotheek,
/// het logboek of de webview-opslag wijzigen. Alleen bruikbaar met --test-api.
fn parse_test_data_dir(args: &[String], test_api: bool) -> Result<Option<std::path::PathBuf>, String> {
    let mut gekozen = None;
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        let waarde = if arg == "--test-data-dir" {
            Some(iter.next().ok_or("--test-data-dir vraagt een absoluut mappad")?.as_str())
        } else {
            arg.strip_prefix("--test-data-dir=")
        };
        if let Some(waarde) = waarde {
            if !test_api {
                return Err("--test-data-dir is alleen toegestaan met --test-api".into());
            }
            if gekozen.is_some() {
                return Err("Geef --test-data-dir maar één keer op".into());
            }
            let pad = std::path::PathBuf::from(waarde);
            if !pad.is_absolute() || pad.file_name().is_none() {
                return Err("--test-data-dir vraagt een absoluut mappad, geen schijfwortel".into());
            }
            gekozen = Some(pad);
        }
    }
    Ok(gekozen)
}

/// Alleen voor achtergrondproeven met een eigen profiel. Deze modus maakt
/// geen appvensters of webviews; alleen de expliciete lokale test-API draait.
fn parse_test_headless(
    args: &[String],
    test_api: bool,
    test_data_dir: Option<&std::path::Path>,
) -> Result<bool, String> {
    let mut gekozen = false;
    for arg in args.iter().skip(1) {
        if arg == "--test-headless" {
            if gekozen {
                return Err("Geef --test-headless maar één keer op".into());
            }
            gekozen = true;
        } else if arg.starts_with("--test-headless=") {
            return Err("--test-headless is een vlag zonder waarde".into());
        }
    }
    if gekozen {
        if !test_api {
            return Err("--test-headless is alleen toegestaan met --test-api".into());
        }
        let dir = test_data_dir.ok_or("--test-headless vereist een expliciet --test-data-dir")?;
        if !dir.is_absolute() || dir.file_name().is_none() {
            return Err("--test-headless vereist een absoluut testprofiel, geen schijfwortel".into());
        }
    }
    Ok(gekozen)
}

#[cfg(test)]
mod testprofiel_tests {
    use super::{parse_test_data_dir, parse_test_headless};

    fn args(waarden: &[&str]) -> Vec<String> {
        std::iter::once("vpo-app").chain(waarden.iter().copied()).map(str::to_owned).collect()
    }

    #[test]
    fn testprofiel_is_expliciet_en_verandert_de_normale_start_niet() {
        assert_eq!(parse_test_data_dir(&args(&[]), false).unwrap(), None);
        let pad = std::env::temp_dir().join("jm-orgue-geisoleerd").to_string_lossy().to_string();
        assert_eq!(parse_test_data_dir(&args(&["--test-data-dir", &pad]), true).unwrap(), Some(pad.into()));
        assert!(parse_test_data_dir(&args(&["--test-data-dir", "relatief"]), true).is_err());
        assert!(parse_test_data_dir(&args(&["--test-data-dir"]), true).is_err());
        assert!(parse_test_data_dir(&args(&["--test-data-dir", "relatief"]), false).is_err());
    }

    #[test]
    fn achtergrondtest_verandert_de_normale_start_niet() {
        assert!(!parse_test_headless(&args(&[]), false, None).unwrap());
        assert!(!parse_test_headless(&args(&["--test-api"]), true, None).unwrap());
        let dir = std::env::temp_dir().join("jm-orgue-headless-profiel");
        assert!(!parse_test_headless(&args(&["--test-api"]), true, Some(&dir)).unwrap());
        assert!(parse_test_headless(&args(&["--test-headless"]), true, Some(&dir)).unwrap());
    }

    #[test]
    fn achtergrondtest_vereist_api_en_een_afzonderlijk_absoluut_profiel() {
        let requested = args(&["--test-headless"]);
        let dir = std::env::temp_dir().join("jm-orgue-headless-profiel");
        assert!(parse_test_headless(&requested, false, Some(&dir)).is_err());
        assert!(parse_test_headless(&requested, true, None).is_err());
        assert!(parse_test_headless(&requested, true, Some(std::path::Path::new("relatief"))).is_err());
        let root = dir.ancestors().last().unwrap();
        assert!(parse_test_headless(&requested, true, Some(root)).is_err());
        assert!(parse_test_headless(&args(&["--test-headless", "--test-headless"]), true, Some(&dir)).is_err());
        assert!(parse_test_headless(&args(&["--test-headless=true"]), true, Some(&dir)).is_err());
        assert!(parse_test_headless(&args(&["--test-headless=false"]), true, Some(&dir)).is_err());
    }
}

/// mimalloc-opties: vrijgegeven geheugen meteen (niet na 10 ms in kleine stappen) en echt (decommit) aan het systeem
/// teruggeven. Zonder dit bleef na een orgelwissel het geheugen van het vorige orgel in het proces staan. Daarnaast
/// pagina's pas vastleggen als ze gebruikt worden: met veel laadthreads en startbuffers van wisselende lengte stonden er
/// anders honderden MB half gevulde pagina's vast (gemeten: 300 MB bij een set met 5500 startbuffers). Nummers uit
/// `mimalloc.h` van v3 (`mi_option_purge_decommits` = 5, `mi_option_purge_delay` = 15,
/// `mi_option_page_commit_on_demand` = 40); de crate exporteert ze niet.
fn geheugen_teruggeven_instellen() {
    const PURGE_DECOMMITS: libmimalloc_sys::mi_option_t = 5;
    const PURGE_DELAY: libmimalloc_sys::mi_option_t = 15;
    const PAGE_COMMIT_ON_DEMAND: libmimalloc_sys::mi_option_t = 40;
    unsafe {
        libmimalloc_sys::mi_option_set(PURGE_DECOMMITS, 1);
        libmimalloc_sys::mi_option_set(PURGE_DELAY, 0);
        libmimalloc_sys::mi_option_set(PAGE_COMMIT_ON_DEMAND, 1);
    }
}

fn main() {
    geheugen_teruggeven_instellen();
    let test_api_port = parse_test_api_port();
    let args: Vec<String> = std::env::args().collect();
    let test_data_dir = parse_test_data_dir(&args, test_api_port.is_some()).unwrap_or_else(|e| {
        eprintln!("{}", e);
        std::process::exit(2);
    });
    let test_headless = parse_test_headless(&args, test_api_port.is_some(), test_data_dir.as_deref())
        .unwrap_or_else(|e| {
            eprintln!("{}", e);
            std::process::exit(2);
        });
    // Set up logging to a file in %APPDATA%\nl.jm-orgue.app\jm-orgue.log
    // This works even without a visible console (windows_subsystem = "windows")
    let log_dir = test_data_dir.clone().unwrap_or_else(|| dirs::data_dir()
        .map(|d| d.join("nl.jm-orgue.app"))
        .unwrap_or_else(|| std::path::PathBuf::from(".")));
    std::fs::create_dir_all(&log_dir).ok();
    let log_path = log_dir.join("jm-orgue.log");

    // Eén sessie per bestand, maar NIET blind truncaten: een tweede instantie
    // (per ongeluk dubbel gestart, of een testinstantie) wiste anders het log
    // van de draaiende instantie (auditbevinding 50). Truncaten alleen als het
    // bestand niet "warm" is (ouder dan 30 s); anders appenden met marker.
    let recently_written = std::fs::metadata(&log_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map(|age| age.as_secs() < 30)
        .unwrap_or(false);
    // Vorige sessie bewaren als jm-orgue.log.1 (één generatie): een probleem
    // gevolgd door een herstart zou anders zijn bewijs kwijt zijn — de
    // feedbackknop kan de vorige log dan nog meesturen. Niet roteren bij een
    // "warme" log (tweede instantie): die appendt juist aan het huidige log.
    if !recently_written && log_path.exists() {
        let prev_path = log_dir.join("jm-orgue.log.1");
        let _ = std::fs::remove_file(&prev_path);
        let _ = std::fs::rename(&log_path, &prev_path);
    }
    let file = match std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(!recently_written)
        .append(recently_written)
        .open(&log_path)
    {
        Ok(f) => {
            if recently_written {
                use std::io::Write;
                let mut f2 = &f;
                let _ = writeln!(f2, "==== tweede instantie gestart (log niet getruncateerd) ====");
            }
            Some(f)
        }
        Err(e) => {
            eprintln!("Could not open log file {:?}: {}", log_path, e);
            None
        }
    };

    // Build subscriber: log to file (if available) AND — alleen op een echte
    // terminal — naar stderr. Vóór 0.7.38 schreef de stderr-layer altijd: als
    // een starter (MCP-server, testscript, Windows-snelkoppeling met pipe) de
    // stderr-pipe nooit leegt, blokkeert WriteFile zodra ~80 KB gelogd is en
    // hangt ELKE thread bij zijn eerstvolgende logregel (Stderr zit achter een
    // ReentrantMutex): UI-polls, test-API, MIDI-thread — de hele app "bevriest"
    // terwijl de audio doorspeelt (twee keer gezien op 2026-09-12; eerder al
    // de stderr-pipe-les van 2026-07-13). De file-layer staat nu binnenin,
    // zodat het logbestand bij een toekomstige blokkade wél de laatste regel
    // krijgt. Sinds B2 schrijft die bestandslaag niet-blokkerend (module
    // `logging`): een logregel op de audiothread kost nog alleen het
    // formatteren, geen WriteFile onder een mutex meer. De laag blijft BINNENIN
    // (vóór stderr); met een niet-blokkerende schrijver geldt dat nog steeds,
    // zie de tests in logging.rs.
    use std::io::IsTerminal;
    let on_tty = std::io::stderr().is_terminal();

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,vpo_midi=debug,vpo_app=debug"));

    let registry = tracing_subscriber::registry().with(env_filter);

    if let Some(f) = file {
        let file_layer = fmt::layer()
            .with_writer(logging::bestandsschrijver(f))
            .with_ansi(false)
            .with_target(true);
        // Option<Layer> is zelf een Layer (None = niets loggen naar stderr).
        let stderr_layer = on_tty.then(|| fmt::layer().with_writer(std::io::stderr).with_target(false));
        registry.with(file_layer).with(stderr_layer).init();
    } else {
        let stderr_layer = on_tty.then(|| fmt::layer().with_writer(std::io::stderr).with_target(false));
        registry.with(stderr_layer).init();
    }

    info!("=== JM-Orgue starting ===");
    info!("Log file: {:?}", log_path);

    let log_path_for_api = log_path.clone();
    let mut context = tauri::generate_context!();
    let mut test_windows = Vec::new();
    if let Some(dir) = &test_data_dir {
        // Ook een eventueel extra venster mag nooit het productieprofiel gebruiken.
        context.config_mut().identifier = "nl.jm-orgue.test".into();
        for window in &mut context.config_mut().app.windows {
            window.title = format!("{} [testprofiel]", window.title);
            // Tauri 2.11 accepteert hier geen absoluut configuratiepad. Maak
            // deze vensters met de expliciete buildermethode vóór een webview
            // met de standaardopslag kan worden geopend.
            if window.create {
                if !test_headless {
                    let mut config = window.clone();
                    config.data_directory = None;
                    test_windows.push((config, dir.join("webview").join(&window.label)));
                }
                window.create = false;
            }
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Automatische update (0.7.40). GEEN periodieke controle: de plugin
        // doet uit zichzelf niets — check() wordt alleen aangeroepen bij het
        // starten van de app en via de knop "Controleer op updates".
        // De audio/MIDI-teardown vlak vóór de installer loopt NIET via een
        // plugin-hook (die bestaat alleen op de interne UpdaterBuilder), maar
        // via het commando `prepare_for_update`: de UI roept dat aan tussen
        // download en install. Op Windows beëindigt de plugin het proces met
        // exit(0) — geen Drop-handlers — dus zonder die stap houdt het
        // stervende proces het ASIO/WASAPI-endpoint vast (zombie-scenario
        // 2026-07-18).
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let app_data_dir = test_data_dir.clone().unwrap_or_else(|| app.path().app_data_dir()
                .expect("Failed to get app data directory"));
            std::fs::create_dir_all(&app_data_dir).ok();
            info!("App data directory: {:?}", app_data_dir);

            if let Err(error) = interface_mode::initialize(&app_data_dir) {
                tracing::warn!("Bedieningsstand initialiseren mislukt: {}", error);
            }
            let state = AppState::new(app_data_dir);
            // Uitgangscorrectie (0.7.77) van de laatst actieve profielsoort
            // meteen op de verse audiothread, nog vóór de frontend er is.
            commands::eq_uitgang_toepassen(&state);
            // Score-id's beginnen boven de reservekopieën van een vorige sessie
            // (0.7.84): anders zou een vers stuk dezelfde kopie-naam krijgen.
            {
                let hoogste = notation_file::hoogste_autosave_id(&state.app_data_dir);
                let mut next = state.notation_next_id.write();
                if *next <= hoogste { *next = hoogste.saturating_add(1); }
            }
            // AppHandle voor frontend-events (laad-voortgang tijdens organ-load).
            *state.app_handle.write() = Some(app.handle().clone());

            // Start test-API thread als --test-api flag aanwezig is.
            if let Some(port) = test_api_port {
                test_api::start_test_api(state.clone(), port, log_path_for_api.clone());
            }

            // Afstandsbediening in het netwerk (0.7.38): bindt synchroon als hij in
            // de prefs aan staat — de Windows-firewallprompt verschijnt dan hier.
            remote::start_from_prefs(&state);

            // Na een ASIO-herstel-herstart (zie switch_audio_output): de live
            // registratie van vlak vóór de mislukte wissel is als one-shot-
            // bestand over de processtart heen getild. Hier inlezen zodat de
            // orgel-load hem via het bestaande pending-mechanisme toepast.
            {
                let marker = state.app_data_dir.join("herstart-registratie.json");
                if let Ok(json) = std::fs::read_to_string(&marker) {
                    if let Ok(snap) = serde_json::from_str::<(Option<String>, Vec<String>, Vec<String>)>(&json) {
                        info!("Registratie-snapshot van vóór de ASIO-herstart ingelezen ({} registers)", snap.1.len());
                        *state.pending_registration_restore.write() = Some(snap);
                    }
                    let _ = std::fs::remove_file(&marker);
                }
            }

            // Uitgestelde ASIO-wissel. Een kóúde start op ASIO levert (op ASIO4ALL)
            // een stille stream op, terwijl exact dezelfde wissel op een volledig
            // draaiende app betrouwbaar werkt (geverifieerd 2026-07-03; zie ook
            // BUILDING.md). AppState::new start daarom op de default host; hier
            // passen we de opgeslagen ASIO-voorkeur ~10s na de start alsnog toe en
            // herladen we het orgel, zoals de UI-wissel dat ook doet.
            {
                let prefs = state::load_audio_prefs(&state.app_data_dir);
                let asio_pref = prefs.host.as_deref()
                    .map(|h| h.eq_ignore_ascii_case("asio"))
                    .unwrap_or(false);
                if !asio_pref {
                    // Geen ASIO-voorkeur: de uitgang is meteen definitief.
                    state.audio_ready.store(true, std::sync::atomic::Ordering::Relaxed);
                } else {
                    let st = state.clone();
                    std::thread::spawn(move || {
                        // Startsein (0.7.43): zodra de frontend is opgestart
                        // (commando frontend_ready — de app draait dan volledig,
                        // wat de ASIO4ALL-koudestart-work-around vereist), met
                        // de oude 10 s als bovengrens. Korte adempauze erna
                        // zodat de eerste WASAPI-callbacks gelopen hebben. De
                        // frontend wacht op audio_ready met het autoladen van
                        // het laatste orgel: één load op de definitieve
                        // audio-thread in plaats van een herlaad tijdens spel.
                        {
                            let (lock, cv) = &*st.frontend_ready;
                            let mut klaar = lock.lock();
                            if !*klaar {
                                cv.wait_for(&mut klaar, std::time::Duration::from_secs(10));
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_millis(750));
                        // apply_deferred_asio_pref herleest de prefs en checkt de
                        // actieve host BINNEN de load/switch-gate: een handmatige
                        // keuze van de gebruiker wordt nooit teruggedraaid en de
                        // wissel interleaved niet met een lopende orgel-load.
                        info!("Uitgestelde ASIO-wissel: opgeslagen voorkeur wordt gecontroleerd/toegepast");
                        match st.apply_deferred_asio_pref() {
                            Ok(Some(o)) => {
                                // Guard-bestand van vóór 0.7.43 (automatische
                                // herstart-lus) opruimen als het nog bestaat.
                                let _ = std::fs::remove_file(st.app_data_dir.join("asio-herstart-guard"));
                                if o.switched {
                                    crate::audio::asio_clear_door_closed();
                                } else {
                                    tracing::warn!("Uitgestelde ASIO-wissel niet gelukt: {}",
                                        o.message.as_deref().unwrap_or("onbekende oorzaak"));
                                }
                                // Ook bij een herstelde/fallback-uitgang is er een
                                // nieuwe audio-thread → orgel herladen.
                                if o.player_rebuilt {
                                    if let Some(id) = o.organ_id {
                                        // Race-guard: tussen de wissel en dit punt kan de
                                        // gebruiker zélf een ander orgel geladen hebben; dan
                                        // zou dit herladen het níeuwe orgel overschrijven
                                        // met het oude id. Alleen herladen wanneer het id
                                        // nog actueel is.
                                        // Guard + herlaad atomair onder de gate (audit 25):
                                        // anders kan een gebruikers-load er tussendoor komen.
                                        // LET OP: daarom hier de _locked-varianten — de
                                        // gewone do_load_* nemen de gate opnieuw en dat
                                        // deadlockt permanent (niet re-entrant).
                                        let _gate = st.load_switch_gate.lock();
                                        let fresh = st.current_organ_id.read().clone();
                                        if fresh.as_deref() == Some(id.as_str()) {
                                            st.backend_reloads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                            info!("Backend-herlaad gestart (uitgestelde ASIO-wissel): {}", id);
                                            let res = if commands::is_organ_file_id(&id) {
                                                commands::do_load_organ_locked(&st, &id)
                                            } else {
                                                commands::do_load_samples_from_directory_locked(&st, &id)
                                            };
                                            match res {
                                                Ok(_) => commands::apply_dsp_after_backend_reload(&st),
                                                Err(e) => tracing::warn!("Orgel herladen na ASIO-wissel mislukte: {}", e),
                                            }
                                        } else {
                                            info!("Herlaad na ASIO-wissel overgeslagen: orgel intussen gewisseld naar {:?}", fresh);
                                        }
                                    }
                                }
                            }
                            Ok(None) => {}
                            Err(e) => tracing::warn!(
                                "Uitgestelde ASIO-wissel mislukte ({}); audio blijft op de default host", e),
                        }
                        st.audio_ready.store(true, std::sync::atomic::Ordering::Relaxed);
                        info!("Audio-uitgang definitief: autoladen van het laatste orgel mag starten");
                    });
                }
            }

            // Audio-noodherstel-thread: wanneer de watchdog in de audio-thread
            // de stream niet meer herbouwd krijgt (vlag restart_needed), bouwen
            // we hier de hele player opnieuw en herladen we het orgel — zelfde
            // patroon als de uitgestelde ASIO-wissel hierboven. Throttle van
            // 15 s na een herstel voorkomt flapperen.
            {
                let st = state.clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    if let Some(organ) = st.recover_audio_if_flagged() {
                        if let Some(id) = organ {
                            // Zelfde race-guard als bij de uitgestelde ASIO-wissel:
                            // nooit een intussen door de gebruiker geladen orgel
                            // overschrijven met een verouderd id.
                            // Guard + herlaad atomair onder de gate (audit 25).
                            // _locked-varianten: de gate is hier al genomen en
                            // opnieuw nemen deadlockt permanent (niet re-entrant).
                            let _gate = st.load_switch_gate.lock();
                            let fresh = st.current_organ_id.read().clone();
                            if fresh.as_deref() == Some(id.as_str()) {
                                st.backend_reloads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                info!("Backend-herlaad gestart (audio-noodherstel): {}", id);
                                let res = if commands::is_organ_file_id(&id) {
                                    commands::do_load_organ_locked(&st, &id)
                                } else {
                                    commands::do_load_samples_from_directory_locked(&st, &id)
                                };
                                match res {
                                    Ok(_) => {
                                        commands::apply_dsp_after_backend_reload(&st);
                                        info!("Audio-noodherstel geslaagd; orgel herladen (DSP hersteld)");
                                    }
                                    Err(e) => tracing::warn!("Orgel herladen na audio-noodherstel mislukte: {}", e),
                                }
                            } else {
                                info!("Herlaad na noodherstel overgeslagen: orgel intussen gewisseld naar {:?}", fresh);
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_secs(15));
                    }
                });
            }

            // MIDI-acties zonder setzerbalk: staat het Orgel-tabblad niet open (instelwizard, ander tabblad), dan
            // leest niemand de wachtrij. Registers, koppels en pistons voert de backend dan zelf uit; presets en SET
            // horen bij de setzerbalk en vervallen zoals voorheen. Ruime grens: een geminimaliseerd venster pollt maar
            // eens per seconde, en mag zijn acties dan niet kwijtraken.
            {
                let st = state.clone();
                let app_handle = app.handle().clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    let zichtbaar = st.preset_poll_seen.read().is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(1500));
                    if zichtbaar {
                        continue;
                    }
                    while let Some(code) = st.poll_preset_trigger() {
                        // De inleerlijst licht de regel van de ingedrukte knop op.
                        let _ = tauri::Emitter::emit(&app_handle, "jm-orgue:midi-actie", code);
                        if let Err(e) = commands::midi_actie_zonder_setzer(&st, code) {
                            tracing::warn!("MIDI-actie {} zonder setzerbalk: {}", code, e);
                        }
                    }
                });
            }

            app.manage(state);
            for (config, data_directory) in &test_windows {
                tauri::WebviewWindowBuilder::from_config(app, config)?
                    .data_directory(data_directory.clone())
                    .build()?;
            }
            if test_headless {
                info!("Achtergrondtest gestart zonder appvensters of webviews");
            }
            info!("Application initialized");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            interface_mode::get_interface_mode,
            interface_mode::set_interface_mode,
            interface_mode::dismiss_interface_mode_hint,
            // Automatische update (0.7.40): audio/MIDI netjes afsluiten vlak
            // vóór de installer start.
            commands::prepare_for_update,
            // 0.7.43: startsein voor de uitgestelde ASIO-wissel en de herstart
            // op verzoek (balk "JM-Orgue herstarten") — de app herstart nooit
            // meer uit zichzelf.
            commands::frontend_ready,
            commands::restart_for_asio,
            // Afstandsbediening in het netwerk (0.7.38)
            commands::report_setzer_state,
            commands::get_setzer_state,
            remote::get_remote_status,
            remote::set_remote_enabled,
            remote::new_remote_token,
            commands::get_log_tail,
            commands::set_polyphony,
            commands::set_output_test_signal,
            commands::set_mix_cores,
            commands::get_mix_cores,
            commands::set_realtime_prioriteit,
            commands::get_geheugen,
            commands::set_geheugen_volgt_vrij,
            commands::get_wind_status,
            commands::set_short_octave,
            commands::set_load_all_perspectives,
            commands::get_load_all_perspectives,
            commands::get_extra_coupler_options,
            commands::set_extra_couplers,
            commands::get_eigen_koppels,
            commands::save_eigen_koppel,
            commands::delete_eigen_koppel,
            commands::set_continuous_keyboard,
            commands::get_continuous_keyboard,
            commands::set_stereo_samples,
            commands::get_zwelkast_voorstel,
            commands::get_basmanagement,
            commands::set_basmanagement,
            commands::get_staart_drempel,
            commands::set_staart_drempel,
            commands::get_orgel_vlaggen,
            commands::set_orgel_vlag,
            commands::get_preload_ms,
            commands::get_preload_geheugen,
            commands::get_sample_opslag,
            commands::set_sample_opslag,
            commands::get_schijfcache,
            commands::get_startbuffer_advies,
            commands::set_schijfcache,
            commands::schijfcache_legen,
            commands::get_register_geheugen,
            commands::set_niet_geladen_registers,
            commands::set_preload_ms,
            commands::get_laad_tweestap,
            commands::set_laad_tweestap,
            // Gestapelde ranks en microfoonperspectieven (0.7.38)
            commands::get_perspectives,
            commands::set_perspective_enabled,
            commands::set_perspective_gain,
            // Luisterpositie-schuif (0.7.95): equal-power crossfade over de
            // actieve posities. Zie commands.rs.
            commands::set_listening_position,
            commands::get_listening_position,
            commands::get_listening_axis,
            // Bijgeluiden-afspeel (0.7.97): motor-knop en volumeschuif.
            commands::set_background_gain,
            commands::get_background_gain,
            commands::get_memory_warning,
            commands::set_mechanics_gains,
            commands::get_mechanics_gains,
            commands::set_blower_active,
            commands::get_blower_active,
            commands::set_background_channels,
            commands::get_background_channels,
            commands::set_pitch_offset_cents,
            commands::get_pitch_offset_cents,
            commands::set_uitklank_ms,
            commands::neem_project_galm,
            commands::get_uitklank_ms,
            commands::set_auto_retune,
            commands::take_setup_wizard_pending,
            commands::set_setup_wizard_done,
            commands::ui_log,
            commands::get_auto_retune,
            // Speelgoedregisters (0.7.98): Cymbelstern e.d. als klikbare knoppen.
            commands::set_toy_active,
            commands::get_toys_active,
            // Toetsmechaniek (0.7.102): aanslag-klik per klavier.
            commands::set_toetsmechaniek_aan,
            commands::get_toetsmechaniek_aan,
            // MIDI-leren voor luisterpositie en bijgeluiden (0.7.104).
            commands::misc_cc_learn,
            commands::misc_cc_learn_cancel,
            commands::misc_cc_learn_actief,
            commands::misc_cc_clear,
            commands::misc_cc_get_bindings,
            commands::get_and_clear_misc_cc_pending,
            commands::download_sampleset,
            commands::pak_pakket_uit,
            commands::cancel_sampleset_download,
            commands::update_sampleset,
            commands::get_audio_devices,
            commands::list_audio_hosts,
            commands::get_audio_output_prefs,
            commands::list_output_devices,
            commands::set_audio_output,
            commands::scan_sampleset_silence,
            commands::trim_sampleset_silence,
            commands::scan_sampleset_loops,
            commands::apply_sampleset_loops,
            commands::query_supported_sample_rates,
            commands::midi_play_file,
            commands::midi_player_scan_channels,
            commands::set_midi_player_routing,
            commands::midi_stop_playback,
            commands::midi_pause_playback,
            commands::midi_resume_playback,
            commands::midi_seek,
            commands::midi_set_speed,
            commands::midi_player_status,
            commands::get_midi_devices,
            commands::start_audio,
            commands::stop_audio,
            commands::connect_midi,
            commands::connect_all_midi,
            commands::disconnect_midi,
            commands::set_midi_mapping,
            commands::get_midi_mappings,
            commands::set_midi_device_channels,
            commands::get_midi_device_channels,
            commands::learn_midi_channel,
            commands::learn_keyboard_range,
            commands::learn_keyboard_note,
            commands::cancel_keyboard_note_learn,
            commands::apply_learned_keyboard_range,
            commands::learn_pedal_position,
            commands::apply_learned_swell,
            commands::apply_learned_crescendo,
            commands::get_preset_bindings,
            commands::learn_preset_binding,
            commands::clear_preset_binding,
            commands::poll_preset_trigger,
            commands::get_preset_bindings_full,
            commands::add_preset_binding_manual,
            commands::remove_preset_binding,
            commands::update_preset_binding,
            commands::set_swell_binding_manual,
            commands::set_crescendo_binding_manual,
            commands::set_midi_mapping_range,
            commands::load_organ,
            commands::inspect_organ_project_source,
            commands::read_organ_project,
            commands::save_organ_project,
            commands::get_project_wind_controls,
            commands::set_project_wind_control,
            commands::cancel_load,
            commands::import_preflight,
            commands::get_import_report,
            commands::set_import_pakketroot,
            commands::piston_druk,
            commands::get_organ_info,
            commands::set_stop,
            commands::set_drawn_stops,
            commands::toggle_stop,
            commands::play_note,
            commands::stop_note,
            commands::play_note_all_stops,
            commands::stop_note_all_stops,
            commands::set_master_volume,
            commands::set_reverb_mix,
            commands::set_tremulant,
            commands::get_status,
            commands::scan_samples,
            commands::create_custom_organ,
            commands::save_custom_organ,
            commands::load_custom_organ,
            commands::load_samples_from_directory,
            commands::toggle_coupler,
            commands::set_active_couplers,
            commands::set_division_volume,
            commands::get_organ_settings,
            commands::get_console_layout,
            commands::set_console_layout,
            commands::log_scherm,
            commands::inspect_legacy_settings,
            commands::defer_legacy_settings,
            commands::import_legacy_settings,
            commands::export_settings,
            commands::check_settings_import,
            commands::import_settings,
            commands::set_crescendo_config,
            commands::set_crescendo_enabled,
            commands::set_crescendo_stage,
            commands::get_crescendo_config,
            commands::get_crescendo_claims,
            commands::cancel_pedal_learn,
            commands::get_crescendo_state,
            commands::crescendo_voorstel,
            commands::get_set_crescendo,
            commands::set_crescendo_voorstel,
            commands::learn_crescendo_pedal,
            commands::clear_crescendo_binding,
            commands::set_crescendo_invert,
            commands::set_crescendo_range,
            commands::get_crescendo_binding,
            commands::set_swell_invert,
            commands::set_swell_range,
            commands::get_autostart_enabled,
            commands::set_autostart_enabled,
            commands::shutdown_computer,
            commands::start_recording,
            commands::stop_recording,
            commands::get_recording_status,
            commands::get_recordings_dir,
            commands::set_restore_registration,
            commands::get_restore_registration,
            commands::refresh_midi_devices,
            commands::scan_ble_midi,
            commands::connect_ble_midi,
            commands::disconnect_ble_midi,
            commands::get_connected_ble_midi,
            commands::get_ble_midi_count,
            commands::start_midi_recording,
            commands::midi_recording_status,
            commands::stop_midi_recording,
            commands::suggest_midi_recording_path,
            commands::save_midi_recording,
            commands::clear_midi_recording,
            commands::get_midi_archive_config,
            commands::set_midi_archive_config,
            commands::midi_archive_status,
            commands::midi_archive_list,
            commands::midi_archive_delete,
            commands::midi_archive_open_dir,
            commands::onthul_bestand,
            commands::midi_archive_flush,
            commands::convert_midi_to_musicxml,
            commands::convert_midi_to_klavar_model,
            commands::save_musicxml,
            commands::save_text_file,
            commands::notation_new_score,
            commands::notation_get_score,
            commands::notation_get_musicxml,
            commands::notation_get_klavar_model,
            commands::notation_add_layer,
            commands::notation_add_take,
            commands::notation_arm_layer,
            commands::notation_set_take_visible,
            commands::notation_start_recording,
            commands::notation_stop_recording,
            commands::notation_delete_events,
            commands::notation_transpose,
            commands::notation_set_tolerance,
            commands::notation_set_bpm,
            commands::notation_set_key,
            commands::notation_set_layer_hand,
            commands::notation_set_hands,
            commands::notation_set_metronome,
            commands::notation_configure_layers,
            commands::notation_set_layer_divisions,
            commands::notation_set_layer_midi_channel,
            commands::notation_learn_midi_channel,
            commands::notation_set_step_input,
            commands::notation_insert_notes,
            commands::notation_shift_events,
            commands::notation_set_meter,
            commands::notation_set_mode,
            commands::notation_set_title,
            commands::notation_set_header,
            commands::notation_set_min_measures,
            commands::notation_set_quantize,
            commands::notation_rename_layer,
            commands::notation_remove_layer,
            commands::notation_move_layer,
            commands::notation_close_score,
            commands::notation_get_notation,
            commands::notation_set_voice,
            commands::notation_set_active_voice,
            commands::notation_split_chord_to_voices,
            commands::notation_set_lyric,
            commands::notation_add_text,
            commands::notation_toggle_articulation,
            commands::notation_toggle_spelling,
            commands::notation_toggle_span,
            commands::notation_remove_spans,
            commands::notation_toggle_bar,
            commands::notation_edit_text,
            commands::notation_remove_text,
            commands::get_drawn_stop_names,
            commands::notation_export_midi,
            commands::notation_set_durations,
            commands::notation_paste,
            commands::open_external_url,
            commands::installatie_info,
            commands::feedback_list_outputs,
            commands::feedback_configure,
            commands::feedback_apply,
            commands::feedback_all_off,
            commands::notation_undo,
            commands::notation_redo,
            commands::notation_import_midi,
            commands::notation_save_project,
            commands::notation_load_project,
            commands::notation_import_musicxml,
            commands::notation_autosave,
            commands::notation_list_autosaves,
            commands::notation_delete_autosave,
            commands::paths_exist,
            commands::set_pipe_voicing,
            commands::get_pipe_voicings,
            commands::reset_pipe_voicing,
            commands::reset_stop_voicing,
            commands::apply_saved_voicings,
            commands::apply_saved_output_channels,
            commands::apply_saved_wind_groups,
            commands::set_division_pan,
            commands::set_division_output_channels,
            commands::get_division_output_channels,
            commands::set_profile_channel_override,
            commands::set_ccis_spread,
            commands::get_ccis_spread,
            commands::set_division_ccis,
            commands::get_division_ccis,
            commands::query_audio_channel_count,
            commands::set_parametric_eq,
            commands::set_eq_bands,
            commands::eq_response_db,
            commands::get_output_eq,
            commands::set_output_eq,
            commands::set_active_output_profile,
            commands::read_eq_file,
            commands::toggle_output_eq,
            commands::list_own_eq_presets,
            commands::save_own_eq_preset,
            commands::delete_own_eq_preset,
            commands::rename_own_eq_preset,
            commands::fetch_speaker_eq,
            commands::persist_reverb_config,
            commands::set_algorithmic_reverb,
            commands::set_reverb_type,
            commands::set_tremulant_lfo,
            commands::persist_tremulant_config,
            commands::set_remote_layout,
            commands::set_wind_model,
            commands::persist_wind_group_config,
            commands::set_division_wind_group,
            commands::get_division_wind_groups,
            commands::get_num_wind_groups,
            commands::set_num_wind_groups,
            commands::set_swell_config,
            commands::get_division_volumes,
            commands::learn_swell_pedal,
            commands::clear_swell_binding,
            commands::get_swell_bindings,
            commands::set_temperament,
            commands::export_organ_file,
            commands::load_impulse_response,
            commands::get_organ_library,
            commands::remove_from_library,
            commands::save_current_organ_settings,
            commands::play_stop_click_now,
            commands::get_organ_image,
            commands::set_organ_image,
            commands::get_online_image_search_enabled,
            commands::set_online_image_search_enabled,
            commands::search_online_image,
            commands::online_zoekvelden,
            commands::apply_online_image,
            commands::restore_preset_bindings,
            commands::restore_swell_bindings,
            commands::get_saved_presets,
            commands::get_saved_preset_niveaus,
        ])
        .build(context)
        .expect("Error running application")
        .run(move |app, event| {
            // Een achtergrondproef heeft bewust geen venster dat de event-loop
            // in leven houdt. Alleen een automatische exit zonder code remmen;
            // een expliciet app.exit(code) en procesbeëindiging blijven werken.
            if test_headless {
                if let tauri::RunEvent::ExitRequested { code: None, api, .. } = &event {
                    api.prevent_exit();
                    // This is a keep-alive event, not a shutdown request. Do
                    // not start the normal five-second shutdown watchdog.
                    return;
                }
            }
            // Afsluit-waakhond: de audio-teardown (m.n. een ASIO-driver die in
            // een kernel-call blijft hangen) kon het proces bij het sluiten
            // laten "zombiën" — venster weg, proces onkillbaar, poort 8765
            // bezet, en de volgende start vindt een dode API. Zodra de
            // event-loop eindigt krijgen de Drops 5 s; daarna forceren we de
            // exit zodat er nooit een half-dood proces achterblijft.
            if let tauri::RunEvent::Exit = event {
                // Vangnet voor het automatische MIDI-archief: paden die de
                // close-handler in App.svelte omzeilen (paneel-quit, webview-
                // crash). Alleen wachten als er écht een take loopt.
                if let Some(state) = app.try_state::<AppState>() {
                    if state.midi_archive.archiving.load(std::sync::atomic::Ordering::Relaxed) {
                        if let Some(p) = state.midi_archive_flush(std::time::Duration::from_millis(800)) {
                            tracing::info!("MIDI-archief bij afsluiten geschreven: {:?}", p);
                        }
                    }
                }
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    tracing::warn!("Afsluiten duurde >5 s (audio-teardown hangt?); proces wordt geforceerd beëindigd");
                    // process::exit draait geen Drops: de wachtrij van het
                    // logbestand moet eerst leeg, anders mist juist deze regel.
                    logging::sluit_af();
                    std::process::exit(0);
                });
                // Tauri beëindigt het proces hierna zelf (main() komt niet aan
                // zijn einde): wat nu in de wachtrij van het logbestand staat
                // moet er eerst uit. De schrijfthread blijft doorlopen, dus de
                // waakhond hierboven kan nog loggen.
                logging::laat_leeglopen(std::time::Duration::from_millis(300));
            }
        });
    // Komt de event-loop hier terug, dan sluit het logbestand netjes af. Op
    // plekken waar Tauri het proces zelf beëindigt gebeurt dit niet; het
    // bestand is dan op de laatste milliseconden na bij (de schrijfthread
    // schrijft elke regel meteen weg).
    info!("=== JM-Orgue afgesloten ===");
    logging::sluit_af();
}
