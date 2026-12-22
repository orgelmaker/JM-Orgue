//! Lezen en schrijven van `audio_config.json` (audio-uitgang, uitgangscorrectie,
//! MIDI-kanalen per apparaat, token van de afstandsbediening).
//!
//! - Wijzigen gaat alleen via [`wijzig_audio_prefs`]: lezen, aanpassen en schrijven
//!   onder één slot, zodat gelijktijdige wijzigingen elkaar niet wissen.
//! - Een onleesbaar bestand wordt bewaard als `.kapot` en hersteld uit `.bak`.
//! - Is het bestand tijdelijk niet te lezen (slot van een scanner, rechten), of
//!   kon er geen kopie van een kapot bestand gemaakt worden, dan wordt er niet
//!   geschreven: standaardwaarden mogen de instellingen nooit vervangen.

use std::path::Path;

use tracing::warn;

use crate::library::{schrijf_atomair, schrijf_atomair_bytes};
use crate::state::AudioPrefs;

const BESTAND: &str = "audio_config.json";
/// Kopie van de laatste goede voorkeuren: ververst bij elke start en na elke wijziging.
const RESERVE: &str = "audio_config.json.bak";
/// Kopie van een onleesbaar bestand.
const KAPOT: &str = "audio_config.json.kapot";

/// Niet herintredend: binnen de sluiting van `wijzig_audio_prefs` dus geen
/// `load_audio_prefs` of `wijzig_audio_prefs` aanroepen.
static SLOT: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

enum Lezing {
    Goed(Box<AudioPrefs>),
    Afwezig,
    Onleesbaar(String),
    /// Lezen lukte niet; over de inhoud is niets bekend.
    Onbereikbaar(String),
}

fn lees(pad: &Path) -> Lezing {
    let bytes = match std::fs::read(pad) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Lezing::Afwezig,
        Err(e) => return Lezing::Onbereikbaar(e.to_string()),
    };
    match serde_json::from_slice::<AudioPrefs>(&bytes) {
        Ok(p) => Lezing::Goed(Box::new(p)),
        Err(e) => Lezing::Onleesbaar(e.to_string()),
    }
}

/// Leest de voorkeuren en herstelt zo nodig; het slot moet vast zijn. De
/// tweede waarde zegt of het bestand daarna overschreven mag worden.
fn lees_en_herstel(map: &Path) -> (AudioPrefs, bool) {
    let pad = map.join(BESTAND);
    let reserve = || match lees(&map.join(RESERVE)) {
        Lezing::Goed(p) => Some(*p),
        _ => None,
    };
    match lees(&pad) {
        Lezing::Goed(p) => (*p, true),
        Lezing::Afwezig => (AudioPrefs::default(), true),
        Lezing::Onbereikbaar(e) => {
            warn!("Audiovoorkeuren nu niet te lezen ({}): {:?}", e, pad);
            (reserve().unwrap_or_default(), false)
        }
        Lezing::Onleesbaar(e) => {
            warn!("Audiovoorkeuren onleesbaar ({}): {:?}", e, pad);
            let kapot = map.join(KAPOT);
            if let Err(e) = std::fs::read(&pad).and_then(|b| schrijf_atomair_bytes(&kapot, &b)) {
                warn!("Onleesbare audiovoorkeuren bewaren mislukt: {}", e);
                return (reserve().unwrap_or_default(), false);
            }
            warn!("Onleesbare audiovoorkeuren bewaard als {:?}", kapot);
            let prefs = match reserve() {
                Some(p) => {
                    warn!("Audiovoorkeuren hersteld uit de reservekopie");
                    p
                }
                None => {
                    warn!("Geen bruikbare reservekopie van de audiovoorkeuren; standaardwaarden gelden");
                    AudioPrefs::default()
                }
            };
            schrijf(map, &prefs);
            (prefs, true)
        }
    }
}

fn schrijf(map: &Path, prefs: &AudioPrefs) {
    let probeer = || -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(prefs)?;
        schrijf_atomair(&map.join(BESTAND), &json)?;
        // Pas na het hoofdbestand: gaat dat later stuk, dan is de laatste wijziging niet weg.
        schrijf_atomair(&map.join(RESERVE), &json)
    };
    if let Err(e) = probeer() {
        warn!("Audiovoorkeuren opslaan mislukt: {}", e);
    }
}

/// De opgeslagen voorkeuren, of de standaardwaarden als er nog niets bewaard is.
pub fn load_audio_prefs(map: &Path) -> AudioPrefs {
    match lees(&map.join(BESTAND)) {
        Lezing::Goed(p) => *p,
        Lezing::Afwezig => AudioPrefs::default(),
        // Pas voor het herstel het slot nemen en dan opnieuw lezen: een
        // andere aanroep kan het bestand intussen hersteld of gewijzigd hebben.
        _ => {
            let _slot = SLOT.lock();
            lees_en_herstel(map).0
        }
    }
}

/// Wijzigt de opgeslagen voorkeuren. Geeft de nieuwe stand en de uitkomst van
/// `wijzig` terug.
pub fn wijzig_audio_prefs<R>(map: &Path, wijzig: impl FnOnce(&mut AudioPrefs) -> R) -> (AudioPrefs, R) {
    let _slot = SLOT.lock();
    let (mut prefs, mag_schrijven) = lees_en_herstel(map);
    let uit = wijzig(&mut prefs);
    if mag_schrijven {
        schrijf(map, &prefs);
    } else {
        warn!("Wijziging van de audiovoorkeuren niet bewaard: het bestaande bestand is niet te lezen");
    }
    (prefs, uit)
}

/// Bij de start: een goed leesbaar bestand naar de reservekopie kopiëren.
pub fn ververs_reserve(map: &Path) {
    let _slot = SLOT.lock();
    let pad = map.join(BESTAND);
    if let Lezing::Goed(_) = lees(&pad) {
        if let Err(e) = std::fs::read(&pad).and_then(|b| schrijf_atomair_bytes(&map.join(RESERVE), &b)) {
            warn!("Reservekopie van de audiovoorkeuren maken mislukt: {}", e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eigen tijdelijke map per test; wordt na afloop opgeruimd.
    struct Proefmap(std::path::PathBuf);

    impl Proefmap {
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Proefmap {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn map() -> Proefmap {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NUMMER: AtomicU32 = AtomicU32::new(0);
        let naam = format!("jm-orgue-audioprefs-{}-{}", std::process::id(), NUMMER.fetch_add(1, Ordering::Relaxed));
        let pad = std::env::temp_dir().join(naam);
        std::fs::create_dir_all(&pad).unwrap();
        Proefmap(pad)
    }

    #[test]
    fn zonder_bestand_gelden_de_standaardwaarden_en_wordt_er_niets_geschreven() {
        let d = map();
        assert_eq!(load_audio_prefs(d.path()).polyphony, None);
        ververs_reserve(d.path());
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
    }

    #[test]
    fn een_wijziging_laat_de_andere_voorkeuren_staan() {
        let d = map();
        wijzig_audio_prefs(d.path(), |p| p.remote_token = Some("abc".into()));
        let (na, oud) = wijzig_audio_prefs(d.path(), |p| p.polyphony.replace(900));
        assert_eq!((na.polyphony, oud), (Some(900), None));
        let p = load_audio_prefs(d.path());
        assert_eq!((p.remote_token.as_deref(), p.polyphony), (Some("abc"), Some(900)));
    }

    #[test]
    fn een_kapot_bestand_wordt_bewaard_en_hersteld() {
        let d = map();
        wijzig_audio_prefs(d.path(), |p| p.remote_token = Some("abc".into()));
        ververs_reserve(d.path());
        std::fs::write(d.path().join(BESTAND), "{\"remote_tok").unwrap();
        // Ook een wijziging als eerste aanroep mag de instellingen niet wissen.
        wijzig_audio_prefs(d.path(), |p| p.polyphony = Some(700));
        let p = load_audio_prefs(d.path());
        assert_eq!((p.remote_token.as_deref(), p.polyphony), (Some("abc"), Some(700)));
        assert_eq!(std::fs::read_to_string(d.path().join(KAPOT)).unwrap(), "{\"remote_tok");
    }

    #[test]
    fn herstel_bevat_ook_de_laatste_wijziging() {
        let d = map();
        ververs_reserve(d.path()); // start zonder bestand
        wijzig_audio_prefs(d.path(), |p| p.remote_token = Some("abc".into()));
        wijzig_audio_prefs(d.path(), |p| p.polyphony = Some(700));
        std::fs::write(d.path().join(BESTAND), "{").unwrap();
        let p = load_audio_prefs(d.path());
        assert_eq!((p.remote_token.as_deref(), p.polyphony), (Some("abc"), Some(700)));
    }

    #[test]
    fn een_kapot_bestand_overschrijft_de_reservekopie_niet() {
        let d = map();
        wijzig_audio_prefs(d.path(), |p| p.polyphony = Some(700));
        ververs_reserve(d.path());
        std::fs::write(d.path().join(BESTAND), "").unwrap();
        ververs_reserve(d.path());
        assert_eq!(load_audio_prefs(d.path()).polyphony, Some(700));
    }

    #[test]
    fn een_kapot_bestand_zonder_reserve_geeft_standaardwaarden_en_blijft_bewaard() {
        let d = map();
        std::fs::write(d.path().join(BESTAND), "geen json").unwrap();
        assert_eq!(load_audio_prefs(d.path()).polyphony, None);
        assert!(d.path().join(KAPOT).exists());
        wijzig_audio_prefs(d.path(), |p| p.polyphony = Some(512));
        assert_eq!(load_audio_prefs(d.path()).polyphony, Some(512));
    }

    #[test]
    fn een_onbereikbaar_bestand_wordt_niet_vervangen() {
        let d = map();
        // Een map met de naam van het bestand: lezen faalt, de inhoud is onbekend.
        std::fs::create_dir(d.path().join(BESTAND)).unwrap();
        let (p, _) = wijzig_audio_prefs(d.path(), |p| p.polyphony = Some(512));
        assert_eq!(p.polyphony, Some(512));
        assert!(d.path().join(BESTAND).is_dir());
        assert!(!d.path().join(KAPOT).exists());
    }

    #[test]
    fn gelijktijdige_wijzigingen_wissen_elkaar_niet() {
        let d = map();
        std::thread::scope(|s| {
            for t in 0..8u8 {
                let pad = d.path();
                s.spawn(move || for n in 0..10u8 {
                    wijzig_audio_prefs(pad, |p| p.midi_device_channels.insert(format!("{t}-{n}"), t));
                });
            }
        });
        assert_eq!(load_audio_prefs(d.path()).midi_device_channels.len(), 80);
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 2, "alleen het bestand en de reservekopie, geen tijdelijke bestanden over");
    }
}
