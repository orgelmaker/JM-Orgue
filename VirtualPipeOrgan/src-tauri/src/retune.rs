//! Hertemperen op gemeten pijptoonhoogte — pure rekenkern (geen I/O, geen
//! state), zodat de formule los van de laadpijplijn te testen is.
//!
//! GrandOrgue-/Hauptwerk-semantiek (GOSoundingPipe::GetAutoTuningPitchOffset,
//! Hauptwerk BaseTuningScheme):
//!   target(key, h)   = 100·key + 1200·log2(h/8)              (cents, 6900 = a' 440 Hz)
//!   gespeeld         = target + keep%/100 · (origineel − target)
//!   retune(pijp)     = gespeeld − gemeten + PitchCorrection-som
//! waarbij "gemeten" de absolute samplepitch is uit (prioriteit): ODF
//! MIDIKeyNumber/MIDIPitchFraction of Hauptwerk Pitch_ExactSamplePitch →
//! smpl-chunk van de WAV (unity note + fractie). "Origineel" is de toon die de
//! pijp op het echte orgel had (Hauptwerk Pitch_OriginalOrgan_PitchHz).
//! Zonder originele toon: origineel = gemeten (identiek aan de GO-formule
//! (target − gemeten)·(1 − keep%)). Zonder meting: `None` (de engine valt dan
//! terug op de ODF-PitchTuning, zoals in "Origineel"-stand).
//!
//! Zonder dit onderscheid klonk bij keep% > 0 een vervangen pijp (Hauptwerks
//! truc: `045-a.wav` toekennen aan toets 43 omdat `043-g.wav` kapot is) op de
//! toon van het buurbestand in plaats van op de echte orgeltoon.
//!
//! PitchCorrection is een BEWUSTE, OPGETELDE afwijking (zwever van een
//! celeste) — plusteken. In "Origineel" telt hij niet mee.

/// Invoer per pijp voor `retune_cents`.
#[derive(Debug, Clone, Copy)]
pub struct PipePitchInput {
    /// MIDI-toets waarop de pijp klinkt (van de EIGENAAR-stop bij REF).
    pub key_midi: u32,
    /// HarmonicNumber (8 = 8', 16 = 4', …); 0 wordt als 1 behandeld.
    pub harmonic: u32,
    /// Absolute gemeten samplepitch in cents (6900 = a'), of None.
    pub measured_cents: Option<f32>,
    /// Originele toon van de pijp op het echte orgel in cents (Hauptwerk
    /// Pitch_OriginalOrgan_PitchHz). Bij keep% > 0 schuift de pijp (deels) naar
    /// deze toon toe; bij een vervangen opname (bestand van een buurtoon) staat
    /// hij een hele of halve toon van `measured_cents` af. Zonder waarde valt
    /// hij samen met `measured_cents` en gedraagt de formule zich zoals de
    /// oude GO-formule `(target − gemeten)·(1 − keep)`.
    pub original_cents: Option<f32>,
    /// Gesommeerde PitchCorrection (Organ + Windchest + Stop/Rank + Pipe).
    pub pitch_correction_cents: f32,
    /// Hauptwerk BaseTuningDeviation: % van de originele afwijking dat
    /// behouden blijft (0 = volledig hertemperen, 100 = niet hertemperen).
    pub keep_pct: f32,
    /// De ODF-PitchTuning-som van deze pijp (Origineel-waarde) — alleen voor
    /// de plausibiliteitsgrens.
    pub original_pitch_tuning_cents: f32,
}

/// GrandOrgue's waarschuwingsgrens: |auto − manual| > 600 ct wijst op junk
/// (verkeerde unity note, verkeerde HarmonicNumber); dan liever geen retune.
pub const MAX_PLAUSIBLE_DELTA_CENTS: f32 = 600.0;

/// Ruimere grens voor de Hauptwerk-correctie `origineel − bestandstoon`
/// (0.8.3): daar zijn béide waarden expliciet door de maker opgegeven, geen
/// smpl-chunk die een verkeerde unity note kan dragen. Een vervangen pijp
/// kan best een halve octaaf verderop liggen: Nowa Ruda's Tuba 8' leent
/// voor zijn hoogste toets het dis-bestand zes halve tonen lager (+604 ct),
/// net buiten de GO-grens van 600. Meer dan een octaaf is ook hier
/// onwaarschijnlijk en wordt als fout genegeerd.
pub const HW_MAX_ORIGINEEL_DELTA_CENTS: f32 = 1300.0;

/// Gemeten samplepitch uit de smpl-chunk: `100·unity + fractie`.
/// None bij ontbrekende/ongeldige unity (buiten 1..=127) én bij de
/// veelvoorkomende editor-default (60, 0.0) — dat is geen echte meting.
/// Een écht zuivere pijp op toets 60/8' valt hierdoor op PitchTuning terug;
/// zie `measured_from_smpl_for_target` voor die uitzondering.
pub fn measured_from_smpl(unity: Option<u8>, frac_cents: Option<f32>) -> Option<f32> {
    let u = unity?;
    if !(1..=127).contains(&u) {
        return None;
    }
    let f = frac_cents.unwrap_or(0.0);
    if u == 60 && f.abs() < 1e-6 {
        return None;
    }
    Some(100.0 * u as f32 + f)
}

/// Als `measured_from_smpl`, maar accepteert de editor-default (60, 0.0)
/// wanneer die exact overeenkomt met de doeltoon van de pijp (toets 60 op
/// 8'): dan is target − measured = 0, dus onschadelijk, én blijft de
/// PitchCorrection van die pijp (bv. −20 ct zwever) in hertemper-modus
/// consistent met haar buren i.p.v. stilletjes weg te vallen.
pub fn measured_from_smpl_for_target(unity: Option<u8>, frac_cents: Option<f32>, target_cents: f32) -> Option<f32> {
    measured_from_smpl(unity, frac_cents).or_else(|| {
        let f = frac_cents.unwrap_or(0.0);
        if unity == Some(60) && f.abs() < 1e-6 && (target_cents - 6000.0).abs() < 0.5 {
            Some(6000.0)
        } else {
            None
        }
    })
}

/// Zwevende stem (0.8.91)? Voix céleste, Unda maris, Schwebung, "zwevend"/"zw",
/// Vox angelica, Voce umana, Piffaro/Fiffaro: bewust een paar cent hoger of
/// lager gestemd dan de hoofdstem, zodat ze samen zweven. Bij het automatisch
/// bijstemmen moet zo'n pijp zijn eigen afwijking houden (keep 100 %), anders
/// wordt hij op de doeltoon getrokken en is de zweving weg. Hauptwerk zegt dit
/// met BaseTuningSchemeCode 4, maar compacte definities en GrandOrgue-sets
/// zonder PitchCorrection niet — dan is de naam het enige houvast.
pub fn is_zwevend_naam(naam: &str) -> bool {
    let l = naam.to_lowercase();
    let woorden: Vec<&str> = l
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if woorden.iter().any(|w| matches!(*w, "zw" | "zwevend" | "zwevende" | "zweving" | "celeste" | "céleste"
        | "coelestis" | "celestis" | "coeleste" | "schwebung" | "schwebend" | "angelica" | "piffaro" | "fiffaro"
        | "ondulante" | "ondamaris")) {
        return true;
    }
    l.contains("unda maris") || l.contains("voce umana") || l.contains("vox humana celest")
        || l.contains("celest") || l.contains("coelest")
}

/// Samplepitch die de definitie zelf opgeeft (Hauptwerk Pitch_ExactSamplePitch
/// of Pitch_NormalMIDINoteNumber, GrandOrgue MIDIKeyNumber/MIDIPitchFraction).
/// None = de gekozen methode laat de WAV-smpl-chunk beslissen.
pub fn odf_measured_cents(extra: &vpo_sampler::PipeExtra) -> Option<f32> {
    extra.sample_pitch_cents.or(extra
        .midi_key_number
        .map(|k| 100.0 * k as f32 + extra.midi_pitch_fraction.unwrap_or(0.0)))
}

/// Hertemper-invoer voor één pijp. `hierarchie_pc` = PitchCorrection van
/// orgel + windkast + eigenaar-stop; die van pijp/rank (en de Hauptwerk
/// code-3-afwijking) zit in `extra`. Wat de definitie over het keep-
/// percentage zegt gaat vóór de naamherkenning, ook een expliciete 0.
pub fn pipe_pitch_input(
    extra: &vpo_sampler::PipeExtra,
    key_midi: u32,
    owner_harmonic: u32,
    hierarchie_pc: f32,
    zwevende_naam: bool,
    measured_cents: Option<f32>,
    original_pitch_tuning_cents: f32,
) -> PipePitchInput {
    let harmonic = extra.harmonic_number.unwrap_or(owner_harmonic).max(1);
    // Zwevend op naam: alleen een afwijking van een zweving houden. Wijkt de
    // opname meer dan ZWEVING_MAX_CENTS af van de doeltoon, dan is het een
    // geleende of andere noot (een halve toon ernaast) en geen zweving; die
    // pijp gaat gewoon naar de doeltoon (0.9.40). Een keep-opgave uit de
    // definitie zelf (Hauptwerk-schemacode, ook koortoon) blijft ongemoeid.
    let zwevend = zwevende_naam && {
        let opname = extra.original_pitch_cents.or(measured_cents);
        opname.is_none_or(|o| (o - target_cents(key_midi, harmonic)).abs() <= ZWEVING_MAX_CENTS)
    };
    PipePitchInput {
        key_midi,
        harmonic,
        measured_cents,
        original_cents: extra.original_pitch_cents,
        pitch_correction_cents: hierarchie_pc + extra.pitch_correction_cents.unwrap_or(0.0),
        keep_pct: extra.retune_keep_pct.unwrap_or(if zwevend { 100.0 } else { 0.0 }),
        original_pitch_tuning_cents,
    }
}

/// Grootste afwijking die nog als zweving telt (zwevende stem herkend op de
/// naam). Celestes zweven een paar tot hooguit enkele tientallen cent.
pub const ZWEVING_MAX_CENTS: f32 = 50.0;

/// Schat de toonhoogte van een opname met autocorrelatie, in absolute cents
/// (6900 = a' 440 Hz). Zoekt alleen rond de verwachte toon (± 350 cent), zodat
/// een octaaf- of kwintfout uitgesloten is. Eerst de periode zelf, daarna een
/// veelvoud ervan voor de nauwkeurigheid. None = te kort of geen duidelijke toon.
/// Alleen voor de laadthread (samengesteld orgel zonder toonhoogtegegevens).
pub fn geschatte_cents(mono: &[f32], sample_rate: u32, verwacht_cents: f32) -> Option<f32> {
    if sample_rate == 0 || !verwacht_cents.is_finite() { return None; }
    let f0 = 440.0 * 2.0_f64.powf((verwacht_cents as f64 - 6900.0) / 1200.0);
    if !(50.0..=3000.0).contains(&f0) { return None; }
    let p0 = sample_rate as f64 / f0;
    let rek = 2.0_f64.powf(350.0 / 1200.0);
    let lo = ((p0 / rek).floor() as usize).max(4);
    let hi = (p0 * rek).ceil() as usize + 1;
    let n = mono.len();
    if n < hi * 4 { return None; }
    let gemiddeld = mono.iter().map(|&x| x as f64).sum::<f64>() / n as f64;
    let x: Vec<f64> = mono.iter().map(|&v| v as f64 - gemiddeld).collect();
    // Genormaliseerde autocorrelatie over een vast venster `w`.
    let r = |lag: usize, w: usize| -> f64 {
        let (mut num, mut a, mut b) = (0.0, 0.0, 0.0);
        for i in 0..w {
            num += x[i] * x[i + lag];
            a += x[i] * x[i];
            b += x[i + lag] * x[i + lag];
        }
        let den = (a * b).sqrt();
        if den > 1e-12 { num / den } else { 0.0 }
    };
    // Beste lag in [van, tot] met parabolische verfijning; geeft (lag, r).
    let zoek = |van: usize, tot: usize, w: usize| -> Option<(f64, f64)> {
        let waarden: Vec<f64> = (van - 1..=tot + 1).map(|lag| r(lag, w)).collect();
        let (mut beste, mut top) = (0usize, f64::MIN);
        for (i, &v) in waarden.iter().enumerate().skip(1).take(waarden.len() - 2) {
            if v > top { top = v; beste = i; }
        }
        // Een top op de rand van het zoekgebied is geen top: de toon ligt erbuiten.
        if beste <= 1 || beste + 2 >= waarden.len() { return None; }
        let (l, m, h) = (waarden[beste - 1], waarden[beste], waarden[beste + 1]);
        let d = l - 2.0 * m + h;
        let verschuiving = if d.abs() > 1e-12 { (0.5 * (l - h) / d).clamp(-0.5, 0.5) } else { 0.0 };
        Some(((van - 1 + beste) as f64 + verschuiving, top))
    };
    let (p1, r1) = zoek(lo, hi, n - hi - 2)?;
    if r1 < 0.7 { return None; }
    let m = ((n as f64 / 2.0 / p1).floor() as usize).min(8);
    let periode = if m >= 2 {
        let midden = (m as f64 * p1).round() as usize;
        let marge = ((midden as f64 * 0.01).ceil() as usize).max(2);
        match zoek(midden - marge, midden + marge, n - midden - marge - 2) {
            Some((p, rm)) if rm >= 0.5 => p / m as f64,
            _ => p1,
        }
    } else { p1 };
    let cents = 6900.0 + 1200.0 * (sample_rate as f64 / periode / 440.0).log2();
    cents.is_finite().then_some(cents as f32)
}

/// Correctie voor de Origineel-route (zonder hertemperen): een vervangen of
/// geleende opname naar de originele pijptoon (Hauptwerk "Original organ
/// tuning"). None = onplausibel (meer dan een octaaf), dan geen correctie.
pub fn origineel_delta(original_cents: f32, sample_cents: f32) -> Option<f32> {
    let d = original_cents - sample_cents;
    (d.is_finite() && d.abs() <= HW_MAX_ORIGINEEL_DELTA_CENTS).then_some(d)
}

/// Doeltoon van een pijp in de gelijkzwevende referentie (cents).
pub fn target_cents(key: u32, harmonic: u32) -> f32 {
    100.0 * key as f32 + 1200.0 * (harmonic.max(1) as f32 / 8.0).log2()
}

/// Hertemper-correctie in cents voor één pijp, of None als er geen
/// (plausibele) meting is. Vervangt in hertemper-modus de ODF-PitchTuning.
pub fn retune_cents(inp: &PipePitchInput) -> Option<f32> {
    let measured = inp.measured_cents?;
    let target = target_cents(inp.key_midi, inp.harmonic);
    let keep = inp.keep_pct.clamp(0.0, 100.0) / 100.0;
    // "gespeeld" is de toon waarop de pijp hoort te klinken na hertemperen:
    // op de doel-toon, maar bij keep% > 0 trekt hij (deels) naar de originele
    // orgeltoon. Zonder originele toon valt die samen met `measured`, waardoor
    // `(gespeeld − measured) = (target − measured)·(1 − keep)` — identiek aan de
    // oude GO-formule, dus bestaande tests blijven kloppen.
    let origineel = inp.original_cents.unwrap_or(measured);
    let gespeeld = target + keep * (origineel - target);
    let r = gespeeld - measured + inp.pitch_correction_cents;
    if !r.is_finite() || (r - inp.original_pitch_tuning_cents).abs() > MAX_PLAUSIBLE_DELTA_CENTS {
        return None;
    }
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toon(hz: f64, sample_rate: u32, seconden: f64) -> Vec<f32> {
        (0..(sample_rate as f64 * seconden) as usize).map(|i| {
            let t = i as f64 / sample_rate as f64;
            let fase = 2.0 * std::f64::consts::PI * hz * t;
            (0.5 * fase.sin() + 0.3 * (2.0 * fase).sin() + 0.2 * (3.0 * fase + 0.7).sin() + 0.1 * (5.0 * fase).sin()) as f32
        }).collect()
    }

    /// Een opname zonder toonhoogtegegevens: de meting vindt de echte toon binnen een cent,
    /// ook als die een kwarttoon of een halve toon naast de verwachte toon ligt.
    #[test]
    fn geschatte_toonhoogte_volgt_de_opname() {
        for (hz, verwacht) in [(427.0_f64, 6900.0_f32), (415.3, 6900.0), (466.2, 6900.0), (440.0, 6900.0), (128.4, 4800.0), (1046.5 * 0.985, 8400.0)] {
            let echt = 6900.0 + 1200.0 * (hz / 440.0).log2();
            for sample_rate in [44_100, 48_000, 96_000] {
                let gemeten = geschatte_cents(&toon(hz, sample_rate, 0.3), sample_rate, verwacht).expect("toon gevonden");
                assert!((gemeten as f64 - echt).abs() < 1.0, "{hz} Hz bij {sample_rate}: {gemeten} i.p.v. {echt}");
            }
        }
    }

    #[test]
    fn geschatte_toonhoogte_weigert_ruis_stilte_en_te_korte_opnamen() {
        assert_eq!(geschatte_cents(&[0.0; 16_384], 48_000, 6900.0), None);
        assert_eq!(geschatte_cents(&toon(440.0, 48_000, 0.005), 48_000, 6900.0), None);
        let mut s = 12345u32;
        let ruis: Vec<f32> = (0..16_384).map(|_| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 8) as f32 / 8_388_608.0 - 1.0 }).collect();
        assert_eq!(geschatte_cents(&ruis, 48_000, 6900.0), None);
        // Een toon buiten het zoekgebied (een kwart ernaast) telt niet als meting.
        assert_eq!(geschatte_cents(&toon(587.3, 48_000, 0.3), 48_000, 6900.0), None);
    }

    #[test]
    fn zwevende_namen_worden_herkend() {
        for n in ["Voix céleste 8'", "Viola di Gamba zw", "Unda maris 8", "Schwebung 8'", "Vox angelica",
                  "Voce umana 8'", "Gamba Celeste", "Fiffaro", "Vox coelestis 8'", "Salicional zwevend"] {
            assert!(is_zwevend_naam(n), "{}", n);
        }
        for n in ["Viola di Gamba 8'", "Zwitserse fluit", "Prestant 8'", "Trompet 8'", "Salicionaal 8'"] {
            assert!(!is_zwevend_naam(n), "{}", n);
        }
    }

    fn inp(key: u32, h: u32, measured: Option<f32>, pc: f32, keep: f32, orig: f32) -> PipePitchInput {
        PipePitchInput {
            key_midi: key,
            harmonic: h,
            measured_cents: measured,
            original_cents: None,
            pitch_correction_cents: pc,
            keep_pct: keep,
            original_pitch_tuning_cents: orig,
        }
    }

    /// Zelfde als `inp()`, maar met een opgegeven originele orgeltoon
    /// (Pitch_OriginalOrgan_PitchHz als cents).
    fn inp_orig(key: u32, h: u32, measured: Option<f32>, original: f32, pc: f32, keep: f32) -> PipePitchInput {
        PipePitchInput {
            key_midi: key,
            harmonic: h,
            measured_cents: measured,
            original_cents: Some(original),
            pitch_correction_cents: pc,
            keep_pct: keep,
            original_pitch_tuning_cents: 0.0,
        }
    }

    /// Friesach SW Vox celeste, Pipe013 = toets 48: smpl +24.974 ct,
    /// PitchCorrection 15.9313 → (4800 − 4824.974) + 15.9313 = −9.043.
    #[test]
    fn friesach_celeste() {
        let r = retune_cents(&inp(48, 8, Some(4824.974), 15.9313, 0.0, 0.0)).unwrap();
        assert!((r - -9.043).abs() < 0.01, "{r}");
    }

    /// Vox coelestis waarvan een pijp de opname van de buurtoon leent: die
    /// "afwijking" van 100 ct is geen zweving en gaat naar de doeltoon; een
    /// echte zweving (+12 ct) blijft. Een keep-opgave uit de definitie gaat voor.
    #[test]
    fn zweving_op_naam_alleen_binnen_grens() {
        let extra = vpo_sampler::PipeExtra::default();
        // Toets 61 (cis) speelt de c-opname (6000 ct): doel 6100.
        let geleend = pipe_pitch_input(&extra, 61, 8, 0.0, true, Some(6000.0), 0.0);
        assert_eq!(geleend.keep_pct, 0.0);
        assert!((retune_cents(&geleend).unwrap() - 100.0).abs() < 0.01);
        // Echte zweving: 12 ct boven de doeltoon blijft staan.
        let zweving = pipe_pitch_input(&extra, 61, 8, 0.0, true, Some(6112.0), 0.0);
        assert_eq!(zweving.keep_pct, 100.0);
        assert!(retune_cents(&zweving).unwrap().abs() < 0.01);
        // Definitie zegt zelf 100 % (bv. koortoon +102): ongemoeid.
        let mut koortoon = vpo_sampler::PipeExtra::default();
        koortoon.retune_keep_pct = Some(100.0);
        assert_eq!(pipe_pitch_input(&koortoon, 61, 8, 0.0, true, Some(6202.0), 0.0).keep_pct, 100.0);
    }

    /// Friesach HW Principal 8' toets 60: smpl +6.4035 → −6.4035.
    #[test]
    fn friesach_principal() {
        let r = retune_cents(&inp(60, 8, Some(6006.4035), 0.0, 0.0, 0.0)).unwrap();
        assert!((r - -6.4035).abs() < 0.001, "{r}");
    }

    /// REF-octaaf: toets 36 op 4' (h=16) → target 3600+1200 = 4800;
    /// gemeten 4806.09 → −6.09.
    #[test]
    fn ref_octave_harmonic_16() {
        let r = retune_cents(&inp(36, 16, Some(4806.09), 0.0, 0.0, 0.0)).unwrap();
        assert!((r - -6.09).abs() < 0.001, "{r}");
    }

    /// keep 100 % → alleen de PitchCorrection blijft over.
    #[test]
    fn keep_100_gives_pitch_correction_only() {
        let r = retune_cents(&inp(60, 8, Some(6030.0), 0.0, 100.0, 0.0)).unwrap();
        assert!(r.abs() < 1e-6, "{r}");
        let r2 = retune_cents(&inp(60, 8, Some(6030.0), 11.0, 100.0, 0.0)).unwrap();
        assert!((r2 - 11.0).abs() < 1e-6, "{r2}");
    }

    #[test]
    fn no_measurement_is_none() {
        assert_eq!(retune_cents(&inp(60, 8, None, 0.0, 0.0, 0.0)), None);
    }

    /// Junk-unity-note: toets 36 op 8' met unity 60 → 2400 ct → None.
    #[test]
    fn junk_2400_cents_rejected() {
        assert_eq!(retune_cents(&inp(36, 8, Some(6005.0), 0.0, 0.0, 0.0)), None);
    }

    /// Junk net binnen een octaaf: toets 48 op 8' met unity 60/frac 5 →
    /// −1205 ct → 600-ct-grens → None.
    #[test]
    fn junk_1205_cents_rejected() {
        let m = measured_from_smpl(Some(60), Some(5.0));
        assert_eq!(m, Some(6005.0));
        assert_eq!(retune_cents(&inp(48, 8, m, 0.0, 0.0, 0.0)), None);
    }

    #[test]
    fn measured_from_smpl_rules() {
        assert_eq!(measured_from_smpl(Some(60), Some(0.0)), None);
        assert_eq!(measured_from_smpl(Some(60), None), None);
        assert!((measured_from_smpl(Some(60), Some(6.4)).unwrap() - 6006.4).abs() < 1e-4);
        assert_eq!(measured_from_smpl(None, Some(6.4)), None);
        assert_eq!(measured_from_smpl(Some(0), Some(6.4)), None);
        assert!((measured_from_smpl(Some(36), Some(0.0)).unwrap() - 3600.0).abs() < 1e-6);
    }

    /// Nitra RP Copula maior 8', pijp 79 (g''): bestandstoon 708,7 Hz
    /// (`Pitch_ExactSamplePitch`), originele pijptoon 796,29 Hz
    /// (`Pitch_OriginalOrgan_PitchHz`). In Hauptwerks "Original organ tuning"
    /// (keep = 100 %) klinkt deze vervangen pijp op de originele orgeltoon:
    /// retune = origineel − gemeten ≈ +200,7 ct.
    #[test]
    fn vervangen_pijp_keep_100() {
        // target(79, 8) = 7900, measured = 7726.2, origineel = 7926.9
        let r = retune_cents(&inp_orig(79, 8, Some(7726.2), 7926.9, 0.0, 100.0)).unwrap();
        assert!((r - 200.7).abs() < 0.05, "{r}");
    }

    /// Zelfde pijp bij keep = 0 (volledig hertemperen, bv. gelijkzwevend):
    /// hij speelt op de doel-toon, dus retune = target − gemeten ≈ +173,8 ct.
    /// De originele orgeltoon doet dan niet mee.
    #[test]
    fn vervangen_pijp_keep_0() {
        let r = retune_cents(&inp_orig(79, 8, Some(7726.2), 7926.9, 0.0, 0.0)).unwrap();
        assert!((r - 173.8).abs() < 0.05, "{r}");
    }

    /// Zonder originele orgeltoon valt de formule samen met de GO-formule:
    /// (target − measured)·(1 − keep). Een vervangen pijp zonder PitchHz-veld
    /// klinkt dan nog altijd fout bij keep = 100, maar dat is dezelfde fout
    /// als vóór de fix (en komt in de praktijk niet voor: Hauptwerk vraagt het
    /// veld voor élke pijp).
    #[test]
    fn zonder_origineel_valt_terug_op_oude_formule() {
        // target(79, 8) = 7900, measured = 7726.2, geen origineel, keep = 50.
        // Oude formule: (7900 - 7726.2) · 0.5 = 86.9
        let r = retune_cents(&inp(79, 8, Some(7726.2), 0.0, 50.0, 0.0)).unwrap();
        assert!((r - 86.9).abs() < 0.05, "{r}");
    }

    /// (60, 0.0) wordt alléén geaccepteerd als de doeltoon exact 6000 is.
    #[test]
    fn measured_from_smpl_for_target_accepts_exact_match() {
        assert_eq!(measured_from_smpl_for_target(Some(60), Some(0.0), target_cents(60, 8)), Some(6000.0));
        assert_eq!(measured_from_smpl_for_target(Some(60), Some(0.0), target_cents(48, 8)), None);
        assert_eq!(measured_from_smpl_for_target(Some(60), Some(0.0), target_cents(48, 16)), Some(6000.0));
        // Echte fractie: gewoon het normale pad.
        assert!((measured_from_smpl_for_target(Some(60), Some(6.4), 6000.0).unwrap() - 6006.4).abs() < 1e-4);
    }

    #[test]
    fn target_cents_table() {
        assert!((target_cents(69, 8) - 6900.0).abs() < 1e-6);
        assert!((target_cents(36, 16) - 4800.0).abs() < 1e-4);
        assert!((target_cents(36, 4) - 2400.0).abs() < 1e-4);
        assert!((target_cents(60, 0) - (6000.0 - 3600.0)).abs() < 1e-3); // h 0 → 1
    }
}
