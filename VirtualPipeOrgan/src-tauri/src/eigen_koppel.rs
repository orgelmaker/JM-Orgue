//! Eigen koppels: de organist kiest zelf op welk klavier hij speelt, welk werk meeklinkt, op welke
//! toonafstand en met welke speelwijze (aangehouden of pizzicato).
//!
//! Een eigen koppel heeft een blijvend nummer. Zijn id en zijn actiecode volgen daaruit en veranderen
//! dus niet bij hernoemen, bij een andere volgorde of als een ander eigen koppel verdwijnt: de wipper op
//! een eigen console, een ingeleerde MIDI-knop en een setzercombinatie blijven naar hetzelfde koppel
//! wijzen. Een eigen koppel werkt alleen op de toetsen die je zelf op het bronklavier speelt; het
//! koppelt niet door via andere koppels.

use crate::commands::CouplerDto;
use crate::pizzicato::{PULS_MS_MAX, PULS_MS_MIN, PULS_MS_STANDAARD};
use serde::{Deserialize, Serialize};

/// Eigen actiecodes, tussen de uitgebreide koppelcodes (vanaf 262 144) en de pistons (vanaf 1 048 576).
pub(crate) const EIGEN_KOPPEL_ACTION_BASE: u32 = 524_288;
/// Nummers blijven onder deze grens, zodat de actiecode onder de pistons blijft.
const NUMMER_GRENS: u32 = 262_144;
pub(crate) const MAX_EIGEN_KOPPELS: usize = 64;
pub(crate) const TYPE_AANGEHOUDEN: &str = "eigen";
pub(crate) const TYPE_PIZZICATO: &str = "pizzicato";

fn puls_standaard() -> u16 {
    PULS_MS_STANDAARD
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EigenKoppel {
    /// Blijvende identiteit; 0 bij het aanmaken (de app kiest dan een nummer).
    #[serde(default)]
    pub nummer: u32,
    pub name: String,
    pub source_division: String,
    pub destination_division: String,
    /// Toonafstand in halve tonen, omhoog of omlaag.
    #[serde(default)]
    pub keyshift: i32,
    #[serde(default)]
    pub pizzicato: bool,
    #[serde(default = "puls_standaard")]
    pub pulse_ms: u16,
}

pub(crate) fn koppel_id(nummer: u32) -> String {
    format!("eigen-{nummer}")
}

/// Hoort dit koppeltype bij een eigen koppel? Zulke routes slaan een doeltoon buiten het MIDI-bereik over
/// (bestaande koppels houden hun gedrag) en koppelen niet door.
pub(crate) fn is_eigen_type(coupler_type: &str) -> bool {
    coupler_type == TYPE_AANGEHOUDEN || coupler_type == TYPE_PIZZICATO
}

impl EigenKoppel {
    pub(crate) fn id(&self) -> String {
        koppel_id(self.nummer)
    }

    /// Controleert de waarden tegen de werken van het geladen orgel.
    pub(crate) fn controleer(&self, divisies: &[String]) -> Result<(), String> {
        let naam = self.name.trim();
        if naam.is_empty() || naam.chars().count() > 60 {
            return Err("Geef het koppel een naam van hooguit 60 tekens".into());
        }
        for werk in [&self.source_division, &self.destination_division] {
            if !divisies.iter().any(|d| d == werk) {
                return Err(format!("Dit orgel heeft geen werk '{werk}'"));
            }
        }
        if !(-127..=127).contains(&self.keyshift) {
            return Err("De toonafstand ligt tussen -127 en +127 halve tonen".into());
        }
        if self.pizzicato && !(PULS_MS_MIN..=PULS_MS_MAX).contains(&self.pulse_ms) {
            return Err(format!("De pulsduur ligt tussen {PULS_MS_MIN} en {PULS_MS_MAX} ms"));
        }
        if !self.pizzicato && self.keyshift == 0 && self.source_division == self.destination_division {
            return Err("Dit koppel doet niets: kies een ander werk, een toonafstand of pizzicato".into());
        }
        Ok(())
    }

    pub(crate) fn als_dto(&self) -> CouplerDto {
        CouplerDto {
            id: self.id(),
            name: self.name.trim().to_string(),
            source_division: self.source_division.clone(),
            destination_division: self.destination_division.clone(),
            active: false,
            display_in_division: self.source_division.clone(),
            midi_action_code: EIGEN_KOPPEL_ACTION_BASE + self.nummer,
            coupler_type: if self.pizzicato { TYPE_PIZZICATO } else { TYPE_AANGEHOUDEN }.into(),
            pitch_offset: self.keyshift,
            // Het crescendovoorstel zet een eigen koppel nooit zelf aan.
            speciaal: true,
            cascade_toegestaan: false,
            puls_ms: if self.pizzicato { self.pulse_ms.clamp(PULS_MS_MIN, PULS_MS_MAX) } else { 0 },
        }
    }
}

/// Een nieuw, nog niet gebruikt nummer. Willekeurig in plaats van oplopend: een nummer dat na verwijderen
/// vrijkomt, zou anders bij het volgende koppel terugkomen en oude toewijzingen daarop laten wijzen.
pub(crate) fn nieuw_nummer(bestaand: &[EigenKoppel]) -> u32 {
    loop {
        let n = 1 + rand::random::<u32>() % (NUMMER_GRENS - 1);
        if !bestaand.iter().any(|k| k.nummer == n) {
            return n;
        }
    }
}

/// Voegt toe (nummer 0 of onbekend) of werkt bij (bekend nummer). Geeft het opgeslagen koppel terug.
pub(crate) fn bewaar(lijst: &mut Vec<EigenKoppel>, mut koppel: EigenKoppel, divisies: &[String]) -> Result<EigenKoppel, String> {
    koppel.name = koppel.name.trim().to_string();
    if !koppel.pizzicato {
        koppel.pulse_ms = PULS_MS_STANDAARD;
    }
    koppel.controleer(divisies)?;
    if koppel.nummer >= NUMMER_GRENS {
        return Err("Onbekend eigen koppel".into());
    }
    if let Some(plek) = lijst.iter_mut().find(|k| koppel.nummer != 0 && k.nummer == koppel.nummer) {
        *plek = koppel.clone();
        return Ok(koppel);
    }
    if lijst.len() >= MAX_EIGEN_KOPPELS {
        return Err(format!("Een orgel kan hooguit {MAX_EIGEN_KOPPELS} eigen koppels hebben"));
    }
    koppel.nummer = nieuw_nummer(lijst);
    lijst.push(koppel.clone());
    Ok(koppel)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn werken() -> Vec<String> {
        vec!["Hoofdwerk".into(), "Positief".into(), "Pedaal".into()]
    }

    fn koppel(naam: &str, bron: &str, doel: &str, afstand: i32, pizzicato: bool) -> EigenKoppel {
        EigenKoppel {
            nummer: 0,
            name: naam.into(),
            source_division: bron.into(),
            destination_division: doel.into(),
            keyshift: afstand,
            pizzicato,
            pulse_ms: 100,
        }
    }

    #[test]
    fn nummer_id_en_actiecode_blijven_bij_hernoemen_en_verwijderen_van_een_ander() {
        let mut lijst = Vec::new();
        let a = bewaar(&mut lijst, koppel("Fluit kort", "Hoofdwerk", "Positief", 7, true), &werken()).unwrap();
        let b = bewaar(&mut lijst, koppel("Kwint", "Pedaal", "Positief", 7, false), &werken()).unwrap();
        assert_ne!(a.nummer, 0);
        assert_ne!(a.nummer, b.nummer);
        let code = b.als_dto().midi_action_code;
        let mut hernoemd = b.clone();
        hernoemd.name = "Kwint zacht".into();
        let na = bewaar(&mut lijst, hernoemd, &werken()).unwrap();
        lijst.retain(|k| k.nummer != a.nummer);
        assert_eq!(lijst.len(), 1);
        assert_eq!(na.id(), b.id());
        assert_eq!(lijst[0].als_dto().midi_action_code, code);
        assert_eq!(lijst[0].name, "Kwint zacht");
        assert!((EIGEN_KOPPEL_ACTION_BASE..1_048_576).contains(&code));
    }

    #[test]
    fn soort_en_puls_volgen_uit_de_speelwijze() {
        let p = EigenKoppel { nummer: 5, ..koppel("Fluit kort", "Hoofdwerk", "Positief", 0, true) }.als_dto();
        assert_eq!((p.coupler_type.as_str(), p.puls_ms, p.pitch_offset), ("pizzicato", 100, 0));
        assert!(!p.cascade_toegestaan && p.speciaal);
        let a = EigenKoppel { nummer: 6, ..koppel("Kwint", "Hoofdwerk", "Positief", -7, false) }.als_dto();
        assert_eq!((a.coupler_type.as_str(), a.puls_ms, a.pitch_offset), ("eigen", 0, -7));
        assert_eq!(a.id, "eigen-6");
    }

    #[test]
    fn ongeldige_waarden_worden_geweigerd() {
        let w = werken();
        assert!(koppel("", "Hoofdwerk", "Positief", 7, false).controleer(&w).is_err());
        assert!(koppel("x", "Hoofdwerk", "Zwelwerk", 7, false).controleer(&w).is_err());
        assert!(koppel("x", "Hoofdwerk", "Positief", 128, false).controleer(&w).is_err());
        assert!(koppel("x", "Hoofdwerk", "Positief", -127, false).controleer(&w).is_ok());
        assert!(koppel("x", "Hoofdwerk", "Hoofdwerk", 0, false).controleer(&w).is_err(), "doet niets");
        assert!(koppel("x", "Hoofdwerk", "Hoofdwerk", 0, true).controleer(&w).is_ok(), "pizzicato op het eigen werk");
        assert!(koppel("x", "Hoofdwerk", "Hoofdwerk", 7, false).controleer(&w).is_ok(), "kwint op het eigen werk");
        let mut kort = koppel("x", "Hoofdwerk", "Positief", 0, true);
        kort.pulse_ms = 40;
        assert!(kort.controleer(&w).is_err());
        kort.pulse_ms = 250;
        assert!(kort.controleer(&w).is_ok());
    }

    #[test]
    fn opgeslagen_vorm_leest_oudere_gegevens_zonder_nieuwe_velden() {
        let k: EigenKoppel = serde_json::from_str(
            r#"{"nummer":9,"name":"Kwint","source_division":"Hoofdwerk","destination_division":"Positief"}"#,
        ).unwrap();
        assert_eq!((k.keyshift, k.pizzicato, k.pulse_ms), (0, false, 100));
    }
}
