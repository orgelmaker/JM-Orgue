use super::*;

fn coupler(id: &str, src: &str, dest: &str, ctype: &str, offset: i32) -> CouplerDto {
    CouplerDto {
        id: id.to_string(),
        name: id.to_string(),
        source_division: src.to_string(),
        destination_division: dest.to_string(),
        active: false,
        display_in_division: src.to_string(),
        midi_action_code: 0,
        coupler_type: ctype.to_string(),
        pitch_offset: offset,
        speciaal: false,
        cascade_toegestaan: true, puls_ms: 0,
    }
}

#[test]
fn doorkoppelen_pedaal_via_hoofdwerk_naar_nevenwerk() {
    // Pedaal→HW en HW→NW actief ⇒ ook een route Pedaal→NW (transitief).
    let list = vec![
        coupler("c1", "Pedaal", "Hoofdwerk", "unison", 0),
        coupler("c2", "Hoofdwerk", "Nevenwerk", "unison", 0),
    ];
    let active = vec!["c1".to_string(), "c2".to_string()];
    let routes = AppState::expand_coupler_routes(&list, &active);
    assert!(routes.iter().any(|r| r.source_division == "Pedaal" && r.destination_division == "Hoofdwerk"));
    assert!(routes.iter().any(|r| r.source_division == "Hoofdwerk" && r.destination_division == "Nevenwerk"));
    assert!(routes.iter().any(|r| r.source_division == "Pedaal" && r.destination_division == "Nevenwerk" && r.pitch_offset == 0),
            "transitieve route Pedaal→Nevenwerk ontbreekt: {:?}", routes.iter().map(|r| (r.source_division.clone(), r.destination_division.clone())).collect::<Vec<_>>());
}

#[test]
fn octaaf_offsets_sommeren_over_de_keten() {
    // Pedaal→HW 4' (+12) + HW→NW 16' (-12) ⇒ Pedaal→NW unisono (0).
    let list = vec![
        coupler("c1", "Pedaal", "Hoofdwerk", "super", 12),
        coupler("c2", "Hoofdwerk", "Nevenwerk", "sub", -12),
    ];
    let active = vec!["c1".to_string(), "c2".to_string()];
    let routes = AppState::expand_coupler_routes(&list, &active);
    assert!(routes.iter().any(|r| r.source_division == "Pedaal" && r.destination_division == "Nevenwerk" && r.pitch_offset == 0));
}

#[test]
fn cykel_wordt_afgekapt() {
    // HW→NW én NW→HW actief: mag niet oneindig doorlopen; beide directe
    // routes bestaan, en de terug-route levert geen self-route-explosie op.
    let list = vec![
        coupler("c1", "Hoofdwerk", "Nevenwerk", "unison", 0),
        coupler("c2", "Nevenwerk", "Hoofdwerk", "unison", 0),
    ];
    let active = vec!["c1".to_string(), "c2".to_string()];
    let routes = AppState::expand_coupler_routes(&list, &active);
    assert!(routes.len() <= 64);
    assert!(routes.iter().any(|r| r.source_division == "Hoofdwerk" && r.destination_division == "Nevenwerk"));
    assert!(routes.iter().any(|r| r.source_division == "Nevenwerk" && r.destination_division == "Hoofdwerk"));
}

#[test]
fn inactieve_en_ta_koppels_doen_niet_mee() {
    let list = vec![
        coupler("c1", "Pedaal", "Hoofdwerk", "unison", 0),
        coupler("c2", "Hoofdwerk", "Nevenwerk", "unison", 0),
        coupler("ta1", "Hoofdwerk", "Hoofdwerk", "ta", 0),
    ];
    let active = vec!["c1".to_string(), "ta1".to_string()]; // c2 NIET actief
    let routes = AppState::expand_coupler_routes(&list, &active);
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].destination_division, "Hoofdwerk");
}

fn eigen(id: &str, src: &str, dest: &str, offset: i32, puls_ms: u16) -> CouplerDto {
    CouplerDto {
        coupler_type: if puls_ms > 0 { "pizzicato" } else { "eigen" }.to_string(),
        cascade_toegestaan: false,
        puls_ms,
        ..coupler(id, src, dest, "unison", offset)
    }
}

#[test]
fn eigen_koppel_is_een_eindpunt_en_koppelt_niet_door() {
    // Pedaal→HW (eigen, +7) en HW→NW (gewoon) actief: de kwint klinkt alleen op het Hoofdwerk.
    // Andersom ook: Pedaal→HW (gewoon) + HW→NW (eigen) geeft géén Pedaal→NW.
    let list = vec![
        eigen("e1", "Pedaal", "Hoofdwerk", 7, 0),
        coupler("c2", "Hoofdwerk", "Nevenwerk", "unison", 0),
        coupler("c3", "Pedaal", "Positief", "unison", 0),
        eigen("e4", "Positief", "Nevenwerk", -5, 0),
    ];
    let active: Vec<String> = ["e1", "c2", "c3", "e4"].iter().map(|s| s.to_string()).collect();
    let routes = AppState::expand_coupler_routes(&list, &active);
    assert!(routes.iter().any(|r| r.source_division == "Pedaal" && r.destination_division == "Hoofdwerk" && r.pitch_offset == 7));
    assert!(!routes.iter().any(|r| r.source_division == "Pedaal" && r.destination_division == "Nevenwerk"),
        "een eigen koppel mag niet in een keten terechtkomen");
    assert_eq!(routes.len(), 4, "precies de vier directe routes");
}

#[test]
fn pizzicato_route_draagt_de_pulsduur_en_gewone_routes_niet() {
    let list = vec![
        eigen("p", "Hoofdwerk", "Positief", 7, 100),
        coupler("c", "Hoofdwerk", "Positief", "unison", 0),
    ];
    let active = vec!["p".to_string(), "c".to_string()];
    let routes = AppState::expand_coupler_routes(&list, &active);
    let puls: Vec<u16> = routes.iter().map(|r| r.puls_ms).collect();
    assert_eq!(routes.len(), 2);
    assert!(puls.contains(&100) && puls.contains(&0));
}

#[test]
fn eigen_koppel_slaat_een_onbereikbare_toon_over_en_bestaande_koppels_knijpen_af() {
    let list = vec![
        eigen("omhoog", "Hoofdwerk", "Positief", 25, 0),
        eigen("omlaag", "Hoofdwerk", "Positief", -7, 0),
        coupler("super", "Hoofdwerk", "Positief", "super", 12),
    ];
    let active: Vec<String> = ["omhoog", "omlaag", "super"].iter().map(|s| s.to_string()).collect();
    let routes = AppState::expand_coupler_routes(&list, &active);
    let route = |offset: i32| routes.iter().find(|r| r.pitch_offset == offset).unwrap();
    assert_eq!(route(25).doelnoot(60), Some(85), "een bereikbare +25");
    assert_eq!(route(25).doelnoot(103), None, "boven het bereik klinkt geen randpijp");
    assert_eq!(route(25).doelnoot(102), Some(127));
    assert_eq!(route(-7).doelnoot(6), None, "onder het bereik ook niet");
    assert_eq!(route(-7).doelnoot(7), Some(0));
    assert_eq!(route(-7).doelnoot(67), Some(60));
    assert_eq!(route(12).doelnoot(120), Some(127), "een bestaand koppel houdt zijn oude gedrag");
}

#[test]
fn pizzicato_geeft_geen_accent_op_al_ingedrukte_toetsen() {
    // Register of wipper bijschakelen terwijl toetsen zijn ingedrukt loopt via de bronnoten van de route.
    let m = MidiChannelMapping { division: "Hoofdwerk".into(), channel: Some(0), transpose: 0,
        first_midi_note: None, last_midi_note: None, short_octave: false };
    let held = [(0u8, 60u8, 100u8), (0, 64, 100)];
    assert!(bron_noten_voor_route("pizzicato", &held, Some(&m)).is_empty());
    assert_eq!(bron_noten_voor_route("eigen", &held, Some(&m)).len(), 2, "aangehouden klinkt wel meteen mee");
}
