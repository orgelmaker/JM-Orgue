use super::*;
use crate::acoustics::{ImpulseResponse, IrWav, PipeBinding, Rank, SoundAsset, SoundSwitch, SwitchTarget};
use serde_json::json;

const RATE: u32 = 48_000;

/// Vier kanalen met elk een eigen vertraging en niveau: LL, LR, RL, RR.
const TAPS: [(usize, f32); 4] = [(0, 0.5), (100, 0.25), (9_000, 0.125), (20_000, 0.0625)];

fn set(map: &std::path::Path, volgorde: &str) -> AcousticsConfig {
    std::fs::create_dir_all(map).unwrap();
    let rollen: Vec<usize> = volgorde.split(',').map(|r| ["LL", "LR", "RL", "RR"].iter().position(|x| *x == r).unwrap()).collect();
    let spec = hound::WavSpec { channels: 4, sample_rate: RATE, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(map.join("ir.wav"), spec).unwrap();
    for i in 0..24_000 {
        for &r in &rollen { w.write_sample(if i == TAPS[r].0 { TAPS[r].1 } else { 0.0 }).unwrap(); }
    }
    w.finalize().unwrap();
    let ingang = |groep: &str, gain, l, r| MixInput {
        audio_group_id: Some(groep.into()), gain: Some(gain), delay_left_ms: Some(l), delay_right_ms: Some(r), ..Default::default()
    };
    let route = |naam: &str, gain, inputs| MixGroup {
        id: naam.into(), route: Some(naam.into()), route_gain: Some(gain), impulse_response_id: Some("ir".into()), inputs, ..Default::default()
    };
    let rank = |id: &str, groep: &str| Rank { id: id.into(), audio_group_id: Some(groep.into()), ..Default::default() };
    let pijp = |stop: &str, rank: &str| PipeBinding { stop_section: stop.into(), logical_pipe: 1, source_rank_id: rank.into(), ..Default::default() };
    AcousticsConfig {
        organ_dir: map.to_path_buf(),
        ranks: vec![rank("r1", "a"), rank("r2", "b")],
        impulse_responses: vec![ImpulseResponse {
            id: "ir".into(), path: "ir.wav".into(), wav: IrWav { channel_roles: volgorde.into(), ..Default::default() }, ..Default::default()
        }],
        mix_groups: vec![
            route("front", 1.0, vec![ingang("a", 1.0, 0.0, 0.0), ingang("b", 0.5, 0.0, 0.0)]),
            route("rear", 0.5, vec![ingang("a", 0.5, 1.0, 2.0)]),
        ],
        pipe_bindings: vec![pijp("Stop001", "r1"), pijp("Stop002", "r2")],
        ..Default::default()
    }
}

fn map(naam: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("jm-ruimte-{}-{naam}", std::process::id()))
}

fn divisies() -> HashMap<u32, u8> { HashMap::from([(1, 0), (2, 1)]) }

/// Impuls op één bus en kant; geeft de galm terug.
fn impuls(r: &mut Ruimte, bus: usize, kant: usize) -> Vec<(f32, f32)> {
    (0..34_000).map(|i| {
        let mut x = [[0.0; 2]; 32];
        if i == 0 { x[bus][kant] = 1.0; }
        r.galm(&x)
    }).collect()
}

fn gelijk(uit: &[(f32, f32)], links: &[(usize, f32)], rechts: &[(usize, f32)], wat: &str) {
    let doel = |t: &[(usize, f32)], i: usize| t.iter().filter(|(p, _)| p + 2 * KORT == i).map(|(_, g)| g).sum::<f32>();
    for (i, (l, r)) in uit.iter().enumerate() {
        assert!((l - doel(links, i)).abs() < 1e-5 && (r - doel(rechts, i)).abs() < 1e-5, "{wat}, sample {i}: {l} {r}");
    }
}

/// Elke bron komt met de opgegeven niveaus en looptijden via de juiste kanalen naar buiten, over de hele staart,
/// ongeacht de volgorde van de kanalen in het bestand. Na een reset precies zo.
#[test]
fn impuls_volgt_routes_looptijden_en_kanaalvolgorde() {
    for (n, volgorde) in ["LL,LR,RL,RR", "RR,LL,RL,LR"].into_iter().enumerate() {
        let m = map(&format!("impuls{n}"));
        let mut r = Ruimte::maak(&set(&m, volgorde), &divisies(), &EnclosureEngineMap::default(), RATE).unwrap();
        let (a, b) = (r.bus(1, 1).unwrap(), r.bus(2, 1).unwrap());
        assert_eq!((a, b, r.eind(), r.ouder(a), r.ouder(b), r.ouder(0)), (2, 3, 4, 0, 1, 0));
        for _ in 0..2 {
            // Groep a, links: voor op niveau 1, achter op 0,5 · 0,5 na 1 ms (48 samples).
            let met = |(t, g): (usize, f32), looptijd: usize| [(t, g), (t + looptijd, g * 0.25)];
            let uit = impuls(&mut r, a, 0);
            gelijk(&uit, &met(TAPS[0], 48), &met(TAPS[1], 48), "a links");
            r.reset();
            let uit = impuls(&mut r, a, 1);
            gelijk(&uit, &met(TAPS[2], 96), &met(TAPS[3], 96), "a rechts");
            r.reset();
            // Groep b komt alleen op de voorste route.
            let uit = impuls(&mut r, b, 0);
            gelijk(&uit, &[(TAPS[0].0, TAPS[0].1 * 0.5)], &[(TAPS[1].0, TAPS[1].1 * 0.5)], "b links");
            r.reset();
        }
        let _ = std::fs::remove_dir_all(m);
    }
}

/// Zonder volledige, uitdrukkelijke gegevens geen ruimtelijke galm, wel een reden.
#[test]
fn onvolledige_gegevens_geven_een_reden() {
    let m = map("fout");
    let goed = set(&m, "LL,LR,RL,RR");
    let fout = |f: &dyn Fn(&mut AcousticsConfig)| {
        let mut c = goed.clone();
        f(&mut c);
        Ruimte::maak(&c, &divisies(), &EnclosureEngineMap::default(), RATE).err().expect("hoort te weigeren")
    };
    assert!(beschikbaar(&goed));
    assert!(fout(&|c| c.impulse_responses[0].wav.channel_roles = "unverified".into()).contains("kanaalvolgorde"));
    assert!(fout(&|c| c.impulse_responses[0].path = "weg.wav".into()).contains("onleesbaar"));
    assert!(fout(&|c| c.impulse_responses[0].path = "../ir.wav".into()).contains("buiten"));
    assert!(fout(&|c| c.mix_groups[0].inputs[0].gain = None).contains("gain"));
    assert!(fout(&|c| c.mix_groups[1].inputs[0].delay_left_ms = Some(9e9)).contains("looptijd"));
    assert!(fout(&|c| c.mix_groups[1].impulse_response_id = None).contains("dezelfde"));
    assert!(fout(&|c| c.pipe_bindings.clear()).contains("pijp"));
    // Een bestaande set zonder rollen biedt niets aan.
    let mut oud = goed.clone();
    for g in &mut oud.mix_groups { g.route = None; }
    assert!(!beschikbaar(&oud));
    let _ = std::fs::remove_dir_all(m);
}

#[test]
fn te_veel_bussen_wordt_geweigerd() {
    let m = map("bussen");
    let c = set(&m, "LL,LR,RL,RR");
    let vol = HashMap::from([(1, 30u8), (2, 0u8)]);
    assert!(Ruimte::maak(&c, &vol, &EnclosureEngineMap::default(), RATE).err().unwrap().contains("te veel"));
    let _ = std::fs::remove_dir_all(m);
}

/// Bij een andere samplerate blijven niveau (som van de impuls) en duur gelijk.
#[test]
fn omrekenen_houdt_niveau_en_duur() {
    let x: Vec<f32> = (0..48_000).map(|i| (-(i as f32) / 9_000.0).exp()).collect();
    for naar in [44_100u32, 96_000] {
        let y = naar_rate(&x, 48_000, naar);
        assert!((y.len() as f32 / naar as f32 - 1.0).abs() < 1e-3);
        let (a, b) = (x.iter().sum::<f32>(), y.iter().sum::<f32>());
        assert!((a / b - 1.0).abs() < 1e-2, "{naar}: {a} en {b}");
    }
}

#[test]
fn schakelaars_komen_alleen_met_doel_bij_koppel_en_tremulant() {
    let m = map("klik");
    std::fs::create_dir_all(&m).unwrap();
    for f in ["aan.wav", "uit.wav", "lus.wav"] { std::fs::write(m.join(f), b"RIFF").unwrap(); }
    let geluid = |id: &str, lus: bool| SoundAsset {
        id: id.into(), path: format!("{id}.wav"), loop_regions_inclusive: if lus { json!([[0, 9]]) } else { json!([]) }, ..Default::default()
    };
    let schakel = |doel: Option<(&str, &str)>| SoundSwitch {
        target: doel.map(|(k, s)| SwitchTarget { kind: k.into(), section: s.into() }),
        on_sound_ids: vec!["lus".into(), "aan".into()], off_sound_ids: vec!["uit".into()], ..Default::default()
    };
    let c = AcousticsConfig {
        organ_dir: m.clone(),
        sound_assets: vec![geluid("aan", false), geluid("uit", false), geluid("lus", true)],
        sound_switches: vec![schakel(None), schakel(Some(("coupler", "Coupler003"))), schakel(Some(("coupler", "Coupler009"))),
            schakel(Some(("tremulant", "Manual002"))), schakel(Some(("tremulant", "Manual007"))), schakel(Some(("bel", "Manual002")))],
        ..Default::default()
    };
    assert_eq!(gekoppelde_schakelaars(&c), 5);
    let klavieren = HashMap::from([(1, (0, "Hoofdwerk".to_string())), (2, (1, "Zwelwerk".to_string()))]);
    let (mut klikken, mut bg) = (HashMap::new(), Vec::new());
    schakelgeluiden(&c, &["real_coupler_3"], &klavieren, &mut klikken, &mut bg);
    let mut plaatsen: Vec<u32> = klikken.keys().copied().collect();
    plaatsen.sort_unstable();
    assert_eq!(plaatsen, [klik_koppel("real_coupler_3").unwrap(), klik_tremulant(1)]);
    for k in klikken.values() {
        assert!(k.attack.as_ref().unwrap().ends_with("aan.wav") && k.release.as_ref().unwrap().ends_with("uit.wav"));
    }
    assert_eq!(bg.len(), 1, "de lus hoort één keer bij de tremulant, niet bij het koppel");
    assert_eq!((bg[0].kind, bg[0].division.as_deref()), (BackgroundSoundKind::TremulantNoise, Some("Zwelwerk")));
    assert_eq!(klik_koppel("ta_hoofdwerk"), None);
    let _ = std::fs::remove_dir_all(m);
}

/// Rekentijd per blok en van het wissen: cargo test --release -p vpo-app meting_ruimte -- --ignored --nocapture
#[test]
#[ignore]
fn meting_ruimte() {
    for sec in [7usize, 20] {
        let ir: Vec<f32> = (0..RATE as usize * sec).map(|i| ((i * 7919) % 1000) as f32 / 1000.0 - 0.5).collect();
        let mut k: [Kanaal; 4] = std::array::from_fn(|i| Kanaal::nieuw(&ir, i));
        for buf in [64usize, 256] {
            let mut t: Vec<f64> = Vec::new();
            // Eerst de ringbuffer vol, dan pas meten.
            for b in 0..(RATE as usize * (sec + 4) / buf) {
                let t0 = std::time::Instant::now();
                for i in 0..buf {
                    let x = ((b * buf + i) as f32 * 0.05).sin() * 0.1;
                    for c in &mut k { std::hint::black_box(c.verwerk(x)); }
                }
                if b * buf > RATE as usize * sec { t.push(t0.elapsed().as_secs_f64() * 1e3); }
            }
            let duur = buf as f64 / 48.0;
            let gem = t.iter().sum::<f64>() / t.len() as f64;
            t.sort_by(f64::total_cmp);
            println!("IR {sec} s, buffer {buf} ({duur:.2} ms): gem {:.1}%  p99,9 {:.1}%  max {:.1}%", gem / duur * 100.0,
                t[t.len() * 999 / 1000] / duur * 100.0, t[t.len() - 1] / duur * 100.0);
        }
        let mut r: Vec<f64> = (0..15).map(|_| {
            let t0 = std::time::Instant::now();
            for c in &mut k { c.reset(); }
            t0.elapsed().as_secs_f64() * 1e3
        }).collect();
        r.sort_by(f64::total_cmp);
        println!("IR {sec} s, wissen: mediaan {:.3} ms, max {:.3} ms", r[7], r[14]);
    }
}
