//! Hoort een instellingenbestand bij het geladen orgel?
//!
//! Een export noemt sinds 1.1.14 het orgel waar hij van komt. Oudere bestanden noemen het niet; daarvan zijn
//! alleen de klavieren te vergelijken. Het antwoord is een waarschuwing, geen verbod: dezelfde set kan onder een
//! andere naam staan, en iemand kan bewust instellingen overnemen.

use crate::library::OrganSettings;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Alleen naam en bestandsnaam: het volledige pad zegt niets op een andere pc en hoort niet in een deelbaar bestand.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Herkomst {
    #[serde(default)]
    pub naam: String,
    #[serde(default)]
    pub bestand: String,
}

impl Herkomst {
    pub fn van(naam: &str, organ_id: &str) -> Self {
        let bestand = organ_id.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("");
        Self { naam: naam.trim().to_string(), bestand: bestand.to_string() }
    }
}

/// Het exportbestand: de gewone instellingen met de herkomst erbij. Oudere versies slaan het extra veld over.
#[derive(Serialize)]
pub struct Export<'a> {
    pub orgel: Herkomst,
    #[serde(flatten)]
    pub instellingen: &'a OrganSettings,
}

#[derive(Deserialize)]
struct MetHerkomst {
    #[serde(default)]
    orgel: Option<Herkomst>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Oordeel {
    pub past: bool,
    /// Naam van het orgel in het bestand; None bij een bestand dat die niet noemt.
    pub bron: Option<String>,
}

fn sleutels<'a>(namen: impl Iterator<Item = &'a str>) -> HashSet<String> {
    namen.map(|n| n.trim().to_lowercase()).collect()
}

/// `divisies`: de klaviernamen van het geladen orgel.
pub fn beoordeel(json: &str, huidig: &Herkomst, divisies: &[String]) -> Result<Oordeel, String> {
    let fout = |e: serde_json::Error| format!("Ongeldig formaat: {}", e);
    let instellingen: OrganSettings = serde_json::from_str(json).map_err(fout)?;
    let bron = serde_json::from_str::<MetHerkomst>(json).map_err(fout)?.orgel.filter(|h| !h.naam.trim().is_empty());

    let hier = sleutels(divisies.iter().map(String::as_str));
    let alle = sleutels(instellingen.division_output_pairs.iter().map(|d| d.division.as_str()));
    let gekoppeld = sleutels(instellingen.midi_mappings.iter().map(|m| m.division.as_str()));
    // De uitgangenlijst noemt elk klavier, de MIDI-lijst alleen de ingestelde.
    let klavieren_kloppen = if alle.is_empty() { gekoppeld.is_subset(&hier) } else { alle == hier };

    let gelijk = |a: &str, b: &str| !a.trim().is_empty() && a.trim().to_lowercase() == b.trim().to_lowercase();
    let past = match &bron {
        // Een andere weergavenaam met hetzelfde bestand en dezelfde klavieren is hetzelfde orgel.
        Some(b) => gelijk(&b.naam, &huidig.naam) || (gelijk(&b.bestand, &huidig.bestand) && klavieren_kloppen),
        None => klavieren_kloppen,
    };
    Ok(Oordeel { past, bron: bron.map(|b| b.naam) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::DivisionOutputPairSaved;

    fn instellingen(divisies: &[&str]) -> OrganSettings {
        OrganSettings {
            master_volume_db: Some(-13.3),
            division_output_pairs: divisies.iter()
                .map(|d| DivisionOutputPairSaved { division: d.to_string(), pair: 0, channels: None }).collect(),
            ..Default::default()
        }
    }
    fn export(naam: &str, id: &str, divisies: &[&str]) -> String {
        serde_json::to_string(&Export { orgel: Herkomst::van(naam, id), instellingen: &instellingen(divisies) }).unwrap()
    }
    fn namen(d: &[&str]) -> Vec<String> { d.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn export_noemt_het_orgel_zonder_pad_en_blijft_leesbaar() {
        let json = export("Dorpskerk", r"C:\Geheim\Jan\dorp.organ", &["Pedaal"]);
        assert!(json.contains("Dorpskerk") && json.contains("dorp.organ") && !json.contains("Geheim"));
        let terug: OrganSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(terug.master_volume_db, Some(-13.3));
        assert!(!serde_json::to_string(&terug).unwrap().contains("Dorpskerk"), "de herkomst komt niet in de bibliotheek");
        assert_eq!(Herkomst::van("Map", "/home/x/set/").bestand, "set");
    }

    #[test]
    fn ander_orgel_wordt_herkend_ook_met_dezelfde_klavieren() {
        let hier = Herkomst::van("Stadskerk", "D:/sets/stad.organ");
        let d = namen(&["Hoofdwerk", "Pedaal"]);
        let o = beoordeel(&export("Dorpskerk", "C:/dorp.organ", &["Hoofdwerk", "Pedaal"]), &hier, &d).unwrap();
        assert_eq!(o, Oordeel { past: false, bron: Some("Dorpskerk".into()) });
        // Zelfde orgel op een andere pc, en hetzelfde bestand onder een andere naam.
        assert!(beoordeel(&export("stadskerk ", "C:/x/y.organ", &["Hoofdwerk"]), &hier, &d).unwrap().past);
        assert!(beoordeel(&export("Stad (nieuw)", "C:/stad.organ", &["Pedaal", "Hoofdwerk"]), &hier, &d).unwrap().past);
        // Dezelfde bestandsnaam alleen is niet genoeg.
        assert!(!beoordeel(&export("Dorpskerk", "C:/stad.organ", &["Manuaal"]), &hier, &d).unwrap().past);
    }

    #[test]
    fn ouder_bestand_wordt_op_klavieren_beoordeeld() {
        let hier = Herkomst::van("Stadskerk", "D:/stad.organ");
        let d = namen(&["Hoofdwerk", "Pedaal"]);
        let oud = |v: &[&str]| serde_json::to_string(&instellingen(v)).unwrap();
        assert_eq!(beoordeel(&oud(&["Pedaal", "hoofdwerk"]), &hier, &d).unwrap(), Oordeel { past: true, bron: None });
        assert_eq!(beoordeel(&oud(&["Pedaal", "Zwelwerk"]), &hier, &d).unwrap(), Oordeel { past: false, bron: None });
        assert!(!beoordeel(&oud(&["Pedaal"]), &hier, &d).unwrap().past, "een klavier te weinig");
        assert!(beoordeel(&oud(&[]), &hier, &d).unwrap().past, "niets te vergelijken: niet lastigvallen");
        assert!(beoordeel("geen json", &hier, &d).is_err());
    }
}
