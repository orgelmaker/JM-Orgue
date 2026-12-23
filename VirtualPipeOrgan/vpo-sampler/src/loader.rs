//! Sample loading from various formats (WAV, MP3)

use hound::WavReader;
use std::path::Path;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use thiserror::Error;
use tracing::{warn, debug};
use vpo_core::SampleRate;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[derive(Error, Debug)]
pub enum SampleError {
    #[error("Failed to open file: {0}")]
    FileError(String),
    
    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),
    
    #[error("Decode error: {0}")]
    DecodeError(String),
    
    #[error("Resample error: {0}")]
    ResampleError(String),
}

/// HarmonicShaping (0.9.41): een high-shelf die de 3e en hogere boventonen van
/// een pijp met een vast aantal dB bijstelt, één keer op de sampledata gelegd
/// bij het laden (zoals Hauptwerk het doet — niet realtime). Les gebruikt dit
/// in CODM-orgels om bijvoorbeeld van Oboe-opnamen een Vox Humana te maken
/// (+14 dB op de hoge boventonen). `corner_hz` ligt tussen de 2e en 3e
/// harmonische van de opgenomen grondtoon; onder de hoek blijft de klank gelijk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmShelf {
    pub corner_hz: f32,
    pub gain_db: f32,
}

impl HarmShelf {
    /// Pas de high-shelf in-place toe op mono (`data`) en optioneel het
    /// rechterkanaal, als causale biquad (RBJ, shelf-helling S = 1). Dezelfde
    /// `corner_hz` geeft op elke samplerate dezelfde vorm in Hz, zodat de
    /// startbuffer (bronrate) en de volledige opname (uitvoerrate) in de
    /// ingezwongen toestand gelijk klinken — geen tik op het upgrademoment.
    pub fn apply(&self, data: &mut [f32], right: Option<&mut [f32]>, sample_rate: u32) {
        if self.gain_db.abs() < 0.01 || sample_rate == 0 {
            return;
        }
        let a = 10f32.powf(self.gain_db / 40.0);
        let w0 = (2.0 * std::f32::consts::PI * self.corner_hz / sample_rate as f32).min(0.49 * std::f32::consts::PI);
        let (sw, cw) = w0.sin_cos();
        let alpha = sw / 2.0 * std::f32::consts::SQRT_2; // S = 1
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cw + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cw);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cw - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cw + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cw);
        let a2 = (a + 1.0) - (a - 1.0) * cw - two_sqrt_a_alpha;
        let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
        let filt = |buf: &mut [f32]| {
            let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for s in buf.iter_mut() {
                let x0 = *s;
                let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
                x2 = x1;
                x1 = x0;
                y2 = y1;
                y1 = y0;
                *s = y0;
            }
        };
        filt(data);
        if let Some(r) = right {
            filt(r);
        }
    }
}

/// Loaded sample data
#[derive(Debug, Clone)]
pub struct SampleData {
    /// Sample data (genormaliseerd -1.0..1.0): mono, óf het LINKERkanaal wanneer
    /// `right` gevuld is. Planair i.p.v. interleaved zodat alle lengte-/positie-
    /// berekeningen in frames blijven en het mono-pad bit-exact ongewijzigd is.
    pub data: crate::Monsters,
    /// Rechterkanaal (zelfde lengte als `data`) bij stereo-samples; None = mono.
    /// Vóór 0.7.36 werd stereo altijd naar mono gemengd — de ruimte-informatie
    /// van stereo-opnamen ging verloren (feedback sampleset-maker).
    pub right: Option<crate::Monsters>,
    /// Original sample rate
    pub sample_rate: SampleRate,
    /// Number of channels in original file
    pub channels: u16,
    /// Loop start (in samples)
    pub loop_start: Option<u64>,
    /// Loop end (in samples)
    pub loop_end: Option<u64>,
}

impl SampleData {
    /// Stereo (twee vlakken) of mono.
    pub fn is_stereo(&self) -> bool { self.right.is_some() }
    /// Aantal frames (= lengte van één vlak).
    pub fn frames(&self) -> usize { self.data.len() }
    /// Geheugengebruik van de sampledata in bytes (beide vlakken).
    pub fn bytes(&self) -> usize {
        self.data.bytes() + self.right.as_ref().map_or(0, |r| r.bytes())
    }
    /// Get the duration in seconds
    pub fn duration(&self) -> f32 {
        self.data.len() as f32 / self.sample_rate as f32
    }
    
    /// Get the number of samples
    pub fn len(&self) -> usize {
        self.data.len()
    }
    
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

/// Refine `loop_end` so the audio just after it best matches the audio at
/// `loop_start` — i.e. snap the loop to a phase-aligned point. WAV `smpl` loop
/// points are often not phase-accurate, which makes the loop wrap a click. By
/// searching a small window around the authored `loop_end` for the position whose
/// forward window best matches the loop start (lowest sum-of-squared-difference),
/// the seam becomes (near) continuous even before any playback crossfade.
///
/// `loop_start` is kept fixed; only `loop_end` moves, within a fraction of the
/// loop so the loop length (and pitch) barely changes.
pub fn optimize_loop_points(sample: &mut SampleData) {
    if let (Some(a), Some(b)) = (sample.loop_start, sample.loop_end) {
        if b > a {
            let l = sample.data.naar_f32();
            let r = sample.right.as_ref().map(|r| r.naar_f32());
            if let Some(e) = optimize_loop_end_lr(&l, r.as_deref(), a as usize, b as usize) {
                sample.loop_end = Some(e as u64);
            }
        }
    }
}

/// Stereo-bestanden als twee kanalen laden (true, standaard) of — zoals vóór
/// 0.7.36 — naar mono mengen (false; halveert het RAM-gebruik van stereo-sets).
/// Proces-breed, gezet vanuit de instelling "Stereo-samples afspelen".
static STEREO_LOADING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn set_stereo_loading(on: bool) { STEREO_LOADING.store(on, std::sync::atomic::Ordering::Relaxed); }
pub fn stereo_loading() -> bool { STEREO_LOADING.load(std::sync::atomic::Ordering::Relaxed) }

/// Interleaved samples → planair (links/mono, optioneel rechts). Eén gedeelde
/// splitser voor alle laadpaden (hound, preload-segment, handmatige WAV-lezer,
/// symphonia/MP3). Mono geeft de Vec ongewijzigd door (geen kopie, bit-exact);
/// stereo levert (L, Some(R)) of — met stereo-laden uit — de oude (L+R)/2-mix;
/// >2 kanalen: kanaal 0 (+ kanaal 1 als rechts).
pub fn split_channels(samples: Vec<f32>, channels: u16) -> (Vec<f32>, Option<Vec<f32>>) {
    match channels {
        0 | 1 => (samples, None),
        2 if stereo_loading() => {
            let n = samples.len() / 2;
            let mut l = Vec::with_capacity(n);
            let mut r = Vec::with_capacity(n);
            for c in samples.chunks_exact(2) {
                l.push(c[0]);
                r.push(c[1]);
            }
            (l, Some(r))
        }
        2 => (
            samples.chunks(2)
                .map(|chunk| (chunk[0] + chunk.get(1).unwrap_or(&0.0)) * 0.5)
                .collect(),
            None,
        ),
        n => {
            let n = n as usize;
            let mut l: Vec<f32> = samples.iter().step_by(n).copied().collect();
            if stereo_loading() {
                let mut r: Vec<f32> = samples.iter().skip(1).step_by(n).copied().collect();
                let m = l.len().min(r.len());
                l.truncate(m);
                r.truncate(m);
                (l, Some(r))
            } else {
                (l, None)
            }
        }
    }
}

/// Kern van de looppunt-optimalisatie op een kale samplebuffer: zoek rond het
/// aangeleverde exclusieve loop-einde `le` de positie waarvan het vervolg het
/// best fase-matcht met `ls`, en geef die terug (of None wanneer er niets te
/// verbeteren valt). Gedeeld door het full-sample-pad (optimize_loop_points)
/// en het preload-pad — de eerste ~2 seconden van elke noot loopen op de
/// preload-buffer, dus ook dáár moet de naad fase-uitgelijnd zijn.
pub fn optimize_loop_end(data: &[f32], ls: usize, le: usize) -> Option<usize> {
    optimize_loop_end_lr(data, None, ls, le)
}

/// Als [`optimize_loop_end`], maar met een optioneel rechtervlak: de kosten
/// zijn de som van de SSD over beide kanalen zodat de naad voor L én R klopt.
/// Zonder rechtervlak exact dezelfde berekening als voorheen.
pub fn optimize_loop_end_lr(data: &[f32], right: Option<&[f32]>, ls: usize, le: usize) -> Option<usize> {
    let n = data.len();
    let win = 128usize; // comparison window (~3 ms @ 48k)
    if le <= ls || ls + win >= n || le + win >= n {
        return None;
    }
    let loop_len = le - ls;
    // Search ±(quarter loop) around the authored loop end, clamped to a few periods
    // and to the valid index range.
    let search = (loop_len / 4).clamp(64, 2400);
    let lo = le.saturating_sub(search).max(ls + 1);
    let hi = (le + search).min(n - win - 1);
    if hi <= lo {
        return None;
    }
    let mut best_e = le;
    let mut best_cost = f32::INFINITY;
    for e in lo..=hi {
        let mut ssd = 0.0f32;
        for k in 0..win {
            let d = data[ls + k] - data[e + k];
            ssd += d * d;
        }
        if let Some(r) = right {
            if e + win <= r.len() {
                for k in 0..win {
                    let d = r[ls + k] - r[e + k];
                    ssd += d * d;
                }
            }
        }
        // Tiny bias toward the original loop end to avoid needless drift between
        // near-equal matches.
        let cost = ssd + (e as f32 - le as f32).abs() * 1e-6;
        if cost < best_cost {
            best_cost = cost;
            best_e = e;
        }
    }
    if best_e != le { Some(best_e) } else { None }
}

/// Alle sample-markers uit een WAV: loops (smpl), release-marker (cue) en het
/// aantal frames. Loop-eindes worden hier al naar EXCLUSIEF omgerekend
/// (GrandOrgue-semantiek: smpl dwEnd is de laatste frame, ínclusief).
#[derive(Debug, Clone, Default)]
pub struct WavMarkers {
    /// Gevalideerde loops als (start, einde-exclusief), in frame-offsets.
    pub loops: Vec<(u64, u64)>,
    /// Release-marker: hoogste cue-punt uit de `cue `-chunk (frame-offset).
    /// GrandOrgue-semantiek; Hauptwerk/CODM gebruikt de EERSTE, zie `cue_frames`.
    pub cue_frame: Option<u64>,
    /// Alle cue-punten uit de `cue `-chunk, oplopend (frame-offsets). In een
    /// Hauptwerk-bestand is de eerste de start van de release; een tweede
    /// marker in een natte release geeft het punt waar het uitsterven begint.
    pub cue_frames: Vec<u64>,
    /// Totaal aantal frames in de data-chunk (0 als fmt/data ontbreekt).
    pub frames: u64,
    /// smpl dwMIDIUnityNote (1..=127): MIDI-toets van de opgenomen toonhoogte.
    /// None = geen smpl-chunk of 0/ongeldig.
    pub unity_note: Option<u8>,
    /// smpl dwMIDIPitchFraction omgerekend naar cents (0..100) bóven de
    /// unity note; alleen gezet als `unity_note` gezet is.
    pub pitch_fraction_cents: Option<f32>,
}

/// Bovengrens voor een `smpl`- of `cue `-chunk die `read_wav_markers` in het
/// geheugen leest. Echte chunks zijn hooguit enkele kilobytes; een grotere
/// grootte in de kop is corrupt en de chunk wordt dan overgeslagen (A5).
const MAX_MARKER_CHUNK: u64 = 1 << 20;

/// Lees smpl-loops, cue-marker en framecount uit een WAV (chunk-walk zonder de
/// audiodata te decoderen). Loops worden per GrandOrgue-regels gevalideerd:
/// start<einde, binnen het bestand, einde>0 — ongeldige records vervallen stil.
pub fn read_wav_markers(path: &Path) -> Option<WavMarkers> {
    let mut file = crate::wavpack::open(path).ok()?;
    let mut header = [0u8; 12];
    file.read_exact(&mut header).ok()?;

    // Check RIFF/WAVE header
    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return None;
    }

    let mut markers = WavMarkers::default();
    let mut raw_loops: Vec<(u64, u64)> = Vec::new(); // (start, end_inclusief)
    let mut bytes_per_frame = 0u64;
    let mut data_bytes = 0u64;

    loop {
        let mut chunk_header = [0u8; 8];
        if file.read_exact(&mut chunk_header).is_err() {
            break;
        }

        let chunk_id = &chunk_header[0..4];
        let chunk_size = u32::from_le_bytes([
            chunk_header[4], chunk_header[5], chunk_header[6], chunk_header[7]
        ]) as u64;
        let skip = if chunk_size % 2 == 1 { chunk_size + 1 } else { chunk_size };

        match chunk_id {
            b"fmt " if chunk_size >= 16 => {
                let mut fmt = [0u8; 16];
                if file.read_exact(&mut fmt).is_err() { break; }
                let channels = u16::from_le_bytes([fmt[2], fmt[3]]) as u64;
                let bits = u16::from_le_bytes([fmt[14], fmt[15]]) as u64;
                bytes_per_frame = channels * (bits / 8).max(1);
                let rest = skip - 16;
                if rest > 0 && file.seek(SeekFrom::Current(rest as i64)).is_err() { break; }
            }
            b"data" => {
                data_bytes = chunk_size;
                if file.seek(SeekFrom::Current(skip as i64)).is_err() { break; }
            }
            b"smpl" if (36..=MAX_MARKER_CHUNK).contains(&chunk_size) => {
                let mut smpl_data = vec![0u8; chunk_size as usize];
                if file.read_exact(&mut smpl_data).is_err() { break; }
                // Oneven chunk: de padding-byte hoort er niet bij maar staat wel in het bestand.
                if skip > chunk_size && file.seek(SeekFrom::Current((skip - chunk_size) as i64)).is_err() { break; }
                // Gemeten toonhoogte van de sample (GrandOrgue-semantiek voor
                // hertemperen): dwMIDIUnityNote op +12, dwMIDIPitchFraction
                // op +16 als 32-bit fractie van een halve toon (0x80000000 =
                // 50 ct). Unity 0 = "onbekend".
                let unity = u32::from_le_bytes([
                    smpl_data[12], smpl_data[13], smpl_data[14], smpl_data[15]
                ]);
                let frac = u32::from_le_bytes([
                    smpl_data[16], smpl_data[17], smpl_data[18], smpl_data[19]
                ]);
                if (1..=127).contains(&unity) {
                    markers.unity_note = Some(unity as u8);
                    markers.pitch_fraction_cents = Some((frac as f64 / 4294967296.0 * 100.0) as f32);
                }
                let num_loops = u32::from_le_bytes([
                    smpl_data[28], smpl_data[29], smpl_data[30], smpl_data[31]
                ]) as usize;
                for li in 0..num_loops {
                    // Loop-record: 24 bytes vanaf offset 36; start op +8, end op +12.
                    let base = 36 + li * 24;
                    if base + 24 > smpl_data.len() { break; }
                    let s = u32::from_le_bytes([
                        smpl_data[base + 8], smpl_data[base + 9], smpl_data[base + 10], smpl_data[base + 11]
                    ]) as u64;
                    let e = u32::from_le_bytes([
                        smpl_data[base + 12], smpl_data[base + 13], smpl_data[base + 14], smpl_data[base + 15]
                    ]) as u64;
                    raw_loops.push((s, e));
                }
            }
            b"cue " if (4..=MAX_MARKER_CHUNK).contains(&chunk_size) => {
                let mut cue_data = vec![0u8; chunk_size as usize];
                if file.read_exact(&mut cue_data).is_err() { break; }
                if skip > chunk_size && file.seek(SeekFrom::Current((skip - chunk_size) as i64)).is_err() { break; }
                let n = u32::from_le_bytes([cue_data[0], cue_data[1], cue_data[2], cue_data[3]]) as usize;
                // Cue-record: 24 bytes vanaf offset 4; dwSampleOffset op +20.
                // GrandOrgue neemt het MAXIMUM over alle cue-punten.
                let mut max_off: Option<u64> = None;
                let mut alle: Vec<u64> = Vec::new();
                for ci in 0..n {
                    let base = 4 + ci * 24;
                    if base + 24 > cue_data.len() { break; }
                    let off = u32::from_le_bytes([
                        cue_data[base + 20], cue_data[base + 21], cue_data[base + 22], cue_data[base + 23]
                    ]) as u64;
                    max_off = Some(max_off.map_or(off, |m: u64| m.max(off)));
                    alle.push(off);
                }
                alle.sort_unstable();
                markers.cue_frames = alle;
                markers.cue_frame = max_off;
            }
            _ => {
                if file.seek(SeekFrom::Current(skip as i64)).is_err() { break; }
            }
        }
    }

    if bytes_per_frame > 0 {
        markers.frames = data_bytes / bytes_per_frame;
    }

    // Valideer loops (GrandOrgue-regels) en reken einde om naar exclusief.
    let frames = markers.frames;
    for (s, e) in raw_loops {
        let valid = s < e && e > 0 && (frames == 0 || (s < frames && e < frames));
        if valid {
            markers.loops.push((s, e + 1)); // inclusief → exclusief
        }
    }

    Some(markers)
}

/// Read loop points from WAV smpl chunk.
/// Geeft de LANGSTE geldige loop terug als (start, einde-exclusief) — GrandOrgue
/// laadt standaard alle loops; onze engine speelt er één, dus de langste geeft
/// de meeste variatie en de minste herhaling.
pub fn read_wav_loop_points(path: &Path) -> Option<(u64, u64)> {
    let markers = read_wav_markers(path)?;
    let best = markers.loops.iter()
        .max_by_key(|(s, e)| e - s)
        .copied();
    if let Some((s, e)) = best {
        // debug!: dit draait per bestand (duizenden keren per orgel-load en
        // opnieuw per achtergrond-load) — op info-niveau verstopte het de log
        // en vulde het de stderr-pipe van beheerd gestarte processen.
        debug!("Found WAV loop points: start={}, end={} (excl., {} loops)", s, e, markers.loops.len());
    }
    best
}

/// Lees alleen de fmt-chunk-grootte van een WAV (chunk-walk over headers, geen
/// audiodata). Hound accepteert uitsluitend fmt-groottes 16/18/40; veel
/// sampleset-encoders (o.a. Piotr Grabowski-sets) schrijven afwijkende
/// groottes waardoor élk bestand eerst door hound én symphonia faalde voordat
/// de manual parser het las — twee mislukte parse-pogingen plus twee
/// warn-logregels per bestand, duizenden keren per orgel. Met deze probe
/// kiezen we direct de juiste parser.
fn wav_fmt_chunk_size(path: &Path) -> Option<u32> {
    let mut reader = crate::wavpack::open(path).ok()?;
    let mut header = [0u8; 12];
    reader.read_exact(&mut header).ok()?;
    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return None;
    }
    loop {
        let mut chunk_header = [0u8; 8];
        reader.read_exact(&mut chunk_header).ok()?;
        let chunk_size = u32::from_le_bytes([
            chunk_header[4], chunk_header[5], chunk_header[6], chunk_header[7],
        ]);
        if &chunk_header[0..4] == b"fmt " {
            return Some(chunk_size);
        }
        let skip = if chunk_size % 2 == 1 { chunk_size + 1 } else { chunk_size };
        reader.seek(SeekFrom::Current(skip as i64)).ok()?;
    }
}


/// Herken niet-WAV audio-formaten aan hun eigen magic-bytes zodat de lader
/// in plaats van "Not a valid WAV file" een concrete formaatnaam teruggeeft.
/// Zo kan de aanroeper in commands.rs één duidelijke melding per orgel-laad
/// geven in plaats van N × "Failed to preload … Not a valid WAV file".
pub fn detect_container(header: &[u8]) -> Option<&'static str> {
    if header.len() >= 4 && &header[0..4] == b"wvpk" { return Some("WavPack"); }
    if header.len() >= 4 && &header[0..4] == b"fLaC" { return Some("FLAC"); }
    if header.len() >= 4 && &header[0..4] == b"OggS" { return Some("Ogg"); }
    if header.len() >= 3 && &header[0..3] == b"ID3" { return Some("MP3"); }
    if header.len() >= 2 && header[0] == 0xFF && (header[1] & 0xE0) == 0xE0 { return Some("MP3"); }
    if header.len() >= 4 && &header[0..4] == b"caff" { return Some("CAF"); }
    if header.len() >= 4 && &header[0..4] == b"FORM" { return Some("AIFF"); }
    None
}

#[cfg(test)]
mod detect_container_tests {
    use super::detect_container;

    #[test]
    fn wavpack_herkend() {
        let h: &[u8] = &[b'w', b'v', b'p', b'k', 0x84, 0xe1, 0, 0, 0x10, 4, 0, 0];
        assert_eq!(detect_container(h), Some("WavPack"));
    }

    #[test]
    fn echte_wav_niet_herkend_als_container() {
        let h = b"RIFF....WAVEfmt ";
        assert_eq!(detect_container(h), None);
    }

    /// De snelle WAV-lezer (0.9.31) moet exact dezelfde samples opleveren als
    /// de oude hound-route, voor elk ondersteund formaat, mono en stereo.
    #[test]
    fn snelle_wavlezer_is_bitidentiek_aan_hound() {
        use hound::{SampleFormat, WavSpec, WavWriter};
        let dir = std::env::temp_dir().join("jm_snelle_wav_test");
        std::fs::create_dir_all(&dir).unwrap();
        let gevallen: &[(u16, u16, SampleFormat)] = &[
            (1, 8, SampleFormat::Int), (2, 16, SampleFormat::Int), (1, 16, SampleFormat::Int),
            (2, 24, SampleFormat::Int), (1, 24, SampleFormat::Int), (2, 32, SampleFormat::Int),
            (2, 32, SampleFormat::Float), (1, 32, SampleFormat::Float),
        ];
        for &(ch, bits, fmt) in gevallen {
            let p = dir.join(format!("t_{}_{}_{:?}.wav", ch, bits, fmt));
            let spec = WavSpec { channels: ch, sample_rate: 48_000, bits_per_sample: bits, sample_format: fmt };
            let mut w = WavWriter::create(&p, spec).unwrap();
            let n = 1000usize;
            for i in 0..n * ch as usize {
                let x = ((i as f32) * 0.137).sin() * 0.9;
                match (fmt, bits) {
                    (SampleFormat::Float, _) => w.write_sample(x).unwrap(),
                    (_, 8) => w.write_sample((x * 127.0) as i8).unwrap(),
                    (_, 16) => w.write_sample((x * 32000.0) as i16).unwrap(),
                    (_, 24) => w.write_sample((x * 8_000_000.0) as i32).unwrap(),
                    _ => w.write_sample((x * 2_000_000_000.0) as i32).unwrap(),
                }
            }
            w.finalize().unwrap();

            // Oude route: hound per sample, dan splitsen.
            let r = hound::WavReader::open(&p).unwrap();
            let s = r.spec();
            let max_val = (1i64 << (s.bits_per_sample - 1)) as f32;
            let oud: Vec<f32> = match (s.sample_format, s.bits_per_sample) {
                (SampleFormat::Float, _) => r.into_samples::<f32>().map(|x| x.unwrap()).collect(),
                (_, 8) => r.into_samples::<i8>().map(|x| x.unwrap() as f32 / max_val).collect(),
                (_, 16) => r.into_samples::<i16>().map(|x| x.unwrap() as f32 / max_val).collect(),
                _ => r.into_samples::<i32>().map(|x| x.unwrap() as f32 / max_val).collect(),
            };
            let (ol, or) = super::split_channels(oud, s.channels);

            let nieuw = super::load_wav_snel(&p).expect("snelle route moet dit formaat lezen");
            assert_eq!(nieuw.data.len(), ol.len(), "{:?}", p);
            assert!(nieuw.data.naar_f32().iter().zip(&ol).all(|(a, b)| a.to_bits() == b.to_bits()), "links verschilt: {:?}", p);
            match (&nieuw.right, &or) {
                (Some(a), Some(b)) => assert!(a.naar_f32().iter().zip(b.iter()).all(|(x, y)| x.to_bits() == y.to_bits()), "rechts verschilt: {:?}", p),
                (None, None) => {}
                _ => panic!("kanalen verschillen: {:?}", p),
            }
            assert_eq!(nieuw.sample_rate, 48_000);
        }
    }

    /// Benchmark (handmatig): tijd per onderdeel van een volledige laadactie op
    /// echte bestanden. `JM_BENCH_DIR=<map> cargo test --release -p vpo-sampler
    /// bench_laadactie -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn bench_laadactie() {
        let dir = std::env::var("JM_BENCH_DIR").expect("JM_BENCH_DIR");
        let mut files = Vec::new();
        fn zoek(d: &std::path::Path, uit: &mut Vec<std::path::PathBuf>) {
            if let Ok(rd) = std::fs::read_dir(d) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() { zoek(&p, uit); } else if p.extension().map_or(false, |x| x.eq_ignore_ascii_case("wav")) { uit.push(p); }
                }
            }
        }
        zoek(std::path::Path::new(&dir), &mut files);
        files.truncate(300);
        let (mut t_lp, mut t_read, mut t_snel, mut t_opt, mut t_tot, mut bytes) = (0f64, 0f64, 0f64, 0f64, 0f64, 0usize);
        for p in &files {
            let t = std::time::Instant::now();
            let _ = super::read_wav_loop_points(p);
            t_lp += t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            let b = std::fs::read(p).unwrap();
            t_read += t.elapsed().as_secs_f64();
            bytes += b.len();
            let t = std::time::Instant::now();
            let mut sd = super::load_wav_snel(p).unwrap();
            t_snel += t.elapsed().as_secs_f64();
            if let Some((s, e)) = super::read_wav_loop_points(p) { sd.loop_start = Some(s); sd.loop_end = Some(e); }
            let t = std::time::Instant::now();
            super::optimize_loop_points(&mut sd);
            t_opt += t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            let _ = super::load_wav(p).unwrap();
            t_tot += t.elapsed().as_secs_f64();
        }
        let n = files.len() as f64 * 1e-3;
        println!("{} bestanden, {:.2} MB/bestand", files.len(), bytes as f64 / files.len() as f64 / 1e6);
        println!("loop-punten lezen {:.2} ms | fs::read {:.2} ms | snel (read+omzetten) {:.2} ms | loop-optimalisatie {:.2} ms | load_wav totaal {:.2} ms",
            t_lp / n, t_read / n, t_snel / n, t_opt / n, t_tot / n);
    }

    #[test]
    fn flac_en_ogg_herkend() {
        assert_eq!(detect_container(b"fLaC....").unwrap(), "FLAC");
        assert_eq!(detect_container(b"OggS....").unwrap(), "Ogg");
    }
}

/// Snelle volledige WAV-lezer (0.9.31): het bestand in één keer inlezen, de
/// chunks uit de buffer halen en in één lus omzetten naar f32 én splitsen in
/// links/rechts. De route via hound's per-sample-iterator (een `Result` per
/// sample, daarna nog een kopie voor het splitsen) kostte ~26 ms per opname van
/// 2,4 MB — de laders liepen daardoor tijdens zwaar spel een halve seconde
/// achter (preload-tekorten) en bezetten intussen de CPU naast het mengen.
///
/// Zelfde schaal als hound (deling door 2^(bits-1); 8-bit unsigned rond 128),
/// dus bit-identiek aan de oude route. `None` = formaat niet in dit snelle pad
/// (de aanroeper valt dan terug op de bestaande cascade).
fn load_wav_snel(path: &Path) -> Option<SampleData> {
    // WavPack komt hier al als teruggezette WAV binnen (0.9.35).
    let gedeeld = crate::wavpack::lees_bytes(path).ok()?;
    let bytes: &[u8] = &gedeeld;
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let le16 = |p: usize| u16::from_le_bytes([bytes[p], bytes[p + 1]]);
    let le32 = |p: usize| u32::from_le_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]]);
    let (mut channels, mut rate, mut bits, mut float) = (0u16, 0u32, 0u16, false);
    let mut fmt_gezien = false;
    let mut data: Option<(usize, usize)> = None;
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = le32(pos + 4) as usize;
        let body = pos + 8;
        if id == b"fmt " {
            if size < 16 || body + size > bytes.len() { return None; }
            let audio_format = le16(body);
            channels = le16(body + 2);
            rate = le32(body + 4);
            bits = le16(body + 14);
            float = match audio_format {
                1 => false,
                3 => true,
                0xFFFE if size >= 26 => le16(body + 24) == 3,
                _ => return None,
            };
            fmt_gezien = true;
        } else if id == b"data" {
            // Een afgeknot bestand: neem wat er is (de rest wordt stilte, zoals
            // de oude route met zijn leesfouten-teller deed).
            data = Some((body, size));
            break;
        }
        pos = body + size + (size & 1);
    }
    let (doff, dsize) = data?;
    if !fmt_gezien || channels == 0 || rate == 0 {
        return None;
    }
    let bps = bits as usize / 8;
    if !matches!((float, bits), (true, 32) | (false, 8) | (false, 16) | (false, 24) | (false, 32)) {
        return None;
    }
    let frame = bps * channels as usize;
    let frames = dsize / frame;
    let beschikbaar = (bytes.len().saturating_sub(doff)) / frame;
    let n = frames.min(beschikbaar);
    if n < frames {
        warn!("{}: afgeknot bestand — {} van {} frames aanwezig, rest stilte", path.display(), n, frames);
    }

    // Eén sample (kanaal c van frame i) → f32, met hound's schaal.
    let schaal = 1.0f32 / (1i64 << (bits - 1)) as f32;
    let lees = |off: usize| -> f32 {
        let b = &bytes[off..off + bps];
        match (float, bits) {
            (true, _) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            (false, 8) => (b[0] as f32 - 128.0) / 128.0,
            (false, 16) => i16::from_le_bytes([b[0], b[1]]) as f32 * schaal,
            (false, 24) => ((((b[0] as i32) | ((b[1] as i32) << 8) | ((b[2] as i32) << 16)) << 8) >> 8) as f32 * schaal,
            _ => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 * schaal,
        }
    };

    let tweede = channels >= 2;
    let stereo = tweede && stereo_loading();
    let mut links = vec![0.0f32; frames];
    let mut rechts = if stereo { vec![0.0f32; frames] } else { Vec::new() };
    let base = doff;
    if stereo {
        for i in 0..n {
            let f = base + i * frame;
            links[i] = lees(f);
            rechts[i] = lees(f + bps);
        }
    } else if channels == 2 {
        // Stereo-laden uit: (L+R)/2, zoals split_channels (bij >2 kanalen
        // neemt die alleen kanaal 0 — zie de tak hieronder).
        for i in 0..n {
            let f = base + i * frame;
            links[i] = (lees(f) + lees(f + bps)) * 0.5;
        }
    } else {
        for i in 0..n {
            links[i] = lees(base + i * frame);
        }
    }
    Some(SampleData {
        data: links.into(),
        right: if stereo { Some(rechts.into()) } else { None },
        sample_rate: rate,
        channels,
        loop_start: None,
        loop_end: None,
    })
}

/// Load a WAV file
pub fn load_wav(path: &Path) -> Result<SampleData, SampleError> {
    // First, try to read loop points from smpl chunk
    let loop_points = read_wav_loop_points(path);

    // Snelle route voor gangbare PCM/float-WAV's (0.9.31); anders de cascade.
    if let Some(mut sd) = load_wav_snel(path) {
        if let Some((s, e)) = loop_points {
            sd.loop_start = Some(s);
            sd.loop_end = Some(e);
        }
        optimize_loop_points(&mut sd);
        return Ok(sd);
    }

    // fmt-grootte die hound niet accepteert → direct de manual parser (die is
    // compleet voor 8/16/24/32-bit int + 32-bit float + extensible). Zo vervalt
    // de dubbele fail-cascade per bestand. Belangrijk: óók hier de looppunt-
    // optimalisatie toepassen — die draaide eerst alleen in het hound-pad,
    // waardoor juist deze samplesets loop-naad-tikken hielden.
    let fmt_size = wav_fmt_chunk_size(path);
    if !matches!(fmt_size, None | Some(16) | Some(18) | Some(40)) {
        if let Ok(mut sd) = load_wav_manual(path) {
            if let Some((s, e)) = loop_points {
                sd.loop_start = Some(s);
                sd.loop_end = Some(e);
            }
            optimize_loop_points(&mut sd);
            return Ok(sd);
        }
        // Manual faalde onverwacht → alsnog de normale cascade proberen.
    }

    let reader = match WavReader::open(path) {
        Ok(r) => r,
        Err(hound_err) => {
            // Hound is strict over fmt chunk size — sommige WAV encoders schrijven extra
            // bytes of niet-standaard chunks. Probeer eerst symphonia (ondersteunt diverse
            // WAV-varianten), bij verdere failure val terug op onze eigen manual parser
            // die simpelweg de fmt chunk leest zonder strict-checks.
            // debug! i.p.v. warn!: dit pad is verwacht gedrag voor hele samplesets
            // en spamde het log met twee regels per bestand (duizenden per orgel).
            debug!("Hound kon {} niet lezen ({}), probeer symphonia", path.display(), hound_err);
            match load_via_symphonia(path, "wav") {
                Ok(mut sd) => {
                    if let Some((s, e)) = loop_points {
                        sd.loop_start = Some(s);
                        sd.loop_end = Some(e);
                    }
                    optimize_loop_points(&mut sd);
                    return Ok(sd);
                }
                Err(symph_err) => {
                    debug!("Symphonia kon {} ook niet lezen ({}), probeer manual WAV parser", path.display(), symph_err);
                    return load_wav_manual(path).map(|mut sd| {
                        if let Some((s, e)) = loop_points {
                            sd.loop_start = Some(s);
                            sd.loop_end = Some(e);
                        }
                        optimize_loop_points(&mut sd);
                        sd
                    });
                }
            }
        }
    };

    let spec = reader.spec();
    debug!("Loading WAV: {:?}, {} Hz, {} ch, {} bits",
           path.file_name(), spec.sample_rate, spec.channels, spec.bits_per_sample);

    // Leesfouten (afgeknot bestand) niet meer stil naar 0.0 mappen zonder spoor:
    // tellen en één warn per bestand — anders leek een load "geslaagd" terwijl
    // de staart stilte was (auditbevinding 36).
    let mut read_errors: usize = 0;
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => {
            reader.into_samples::<f32>()
                .map(|s| s.unwrap_or_else(|_| { read_errors += 1; 0.0 }))
                .collect()
        }
        hound::SampleFormat::Int => {
            let max_val = (1i64 << (spec.bits_per_sample - 1)) as f32;
            match spec.bits_per_sample {
                8 => {
                    reader.into_samples::<i8>()
                        .map(|s| s.unwrap_or_else(|_| { read_errors += 1; 0 }) as f32 / max_val)
                        .collect()
                }
                16 => {
                    reader.into_samples::<i16>()
                        .map(|s| s.unwrap_or_else(|_| { read_errors += 1; 0 }) as f32 / max_val)
                        .collect()
                }
                24 | 32 => {
                    reader.into_samples::<i32>()
                        .map(|s| s.unwrap_or_else(|_| { read_errors += 1; 0 }) as f32 / max_val)
                        .collect()
                }
                _ => return Err(SampleError::UnsupportedFormat(
                    format!("{} bits per sample", spec.bits_per_sample)
                )),
            }
        }
    };
    if read_errors > 0 {
        warn!("{}: {} sample-leesfouten (afgeknot/corrupt bestand?) — ontbrekende data als stilte ingevuld",
            path.display(), read_errors);
    }

    // Interleaved → planair (mono ongewijzigd; stereo als L + R).
    let (left, right) = split_channels(samples, spec.channels);

    // Looppunten uit de smpl-chunk staan al in frames — geldig voor beide vlakken.
    let (loop_start, loop_end) = if let Some((start, end)) = loop_points {
        // Loop points in smpl chunk are per-frame, not per-sample
        // So they should work directly for mono
        (Some(start), Some(end))
    } else {
        (None, None)
    };

    let mut sd = SampleData {
        data: left.into(),
        right: right.map(Into::into),
        sample_rate: spec.sample_rate,
        channels: spec.channels,
        loop_start,
        loop_end,
    };
    optimize_loop_points(&mut sd);
    Ok(sd)
}

/// Resample to target sample rate
pub fn resample(sample: &SampleData, target_rate: SampleRate) -> Result<SampleData, SampleError> {
    if sample.sample_rate == target_rate {
        return Ok(sample.clone());
    }
    
    use rubato::{FftFixedIn, Resampler};

    let ratio = target_rate as f64 / sample.sample_rate as f64;
    let chunk_size = 1024;

    // Eén of twee vlakken (L/R) door dezelfde resampler: identieke delay-
    // compensatie per kanaal, dus L en R blijven sample-exact uitgelijnd.
    let links_f32 = sample.data.naar_f32();
    let rechts_f32 = sample.right.as_ref().map(|r| r.naar_f32());
    let planes: Vec<&[f32]> = match &rechts_f32 {
        Some(r) => vec![&links_f32[..], &r[..]],
        None => vec![&links_f32[..]],
    };
    let mut resampler = FftFixedIn::<f32>::new(
        sample.sample_rate as usize,
        target_rate as usize,
        chunk_size,
        2,
        planes.len()
    ).map_err(|e| SampleError::ResampleError(e.to_string()))?;

    // De FFT-resampler heeft een vaste in-/uitloopvertraging: de output begint
    // met `delay` samples "aanloop" en loopt evenzoveel achter op de input. Die
    // vertraging moet worden weggeknipt, anders verschuift ALLE audio in de tijd
    // t.o.v. de (geschaalde) looppunten én t.o.v. de preload-buffer — dat gaf
    // een hoorbare tik op het moment dat een spelende voice naar de volledige
    // sample upgradet, en een extra aanslag-vertraging (latency) bij 44.1k-sets.
    let delay = resampler.output_delay();
    let expected_len = (sample.data.len() as f64 * ratio).round() as usize;

    let mut outputs: Vec<Vec<f32>> = planes.iter()
        .map(|_| Vec::with_capacity(expected_len + delay + chunk_size))
        .collect();
    let mut input_pos = 0usize;
    // Voer ook na het einde van de input nul-chunks aan totdat de delay-staart
    // eruit gespoeld is en we de verwachte lengte hebben.
    while outputs[0].len() < expected_len + delay {
        let input: Vec<Vec<f32>> = planes.iter().map(|plane| {
            let mut chunk: Vec<f32> = if input_pos < plane.len() {
                let end = (input_pos + chunk_size).min(plane.len());
                plane[input_pos..end].to_vec()
            } else {
                Vec::new()
            };
            chunk.resize(chunk_size, 0.0);
            chunk
        }).collect();
        input_pos += chunk_size;

        let result = resampler.process(&input, None)
            .map_err(|e| SampleError::ResampleError(e.to_string()))?;
        for (out, res) in outputs.iter_mut().zip(result.iter()) {
            out.extend(res);
        }

        // Veiligheidsklep tegen een oneindige lus bij onverwacht resampler-gedrag.
        if input_pos > sample.data.len() + 8 * chunk_size {
            break;
        }
    }

    // Delay-aanloop wegknippen en op de verwachte lengte trimmen → output is
    // tijd-uitgelijnd met de input (frame i ↔ input-frame i/ratio).
    let mut aligned_planes = outputs.into_iter().map(|output| {
        let start = delay.min(output.len());
        let end = (start + expected_len).min(output.len());
        output[start..end].to_vec()
    });
    let aligned: Vec<f32> = aligned_planes.next().unwrap_or_default();
    let aligned_right: Option<Vec<f32>> = aligned_planes.next();

    // Adjust loop points
    let loop_start = sample.loop_start.map(|l| (l as f64 * ratio) as u64);
    let loop_end = sample.loop_end.map(|l| (l as f64 * ratio) as u64);

    let mut sd = SampleData {
        data: aligned.into(),
        right: aligned_right.map(Into::into),
        sample_rate: target_rate,
        channels: sample.channels,
        loop_start,
        loop_end,
    };
    optimize_loop_points(&mut sd);
    Ok(sd)
}

/// Normalize sample to peak level
pub fn normalize(sample: &mut SampleData, target_db: f32) {
    let peak = sample.data.f32_mut().iter()
        .map(|s| s.abs())
        .fold(0.0_f32, |a, b| a.max(b));
    
    let peak = sample.right.as_mut()
        .map(|r| r.f32_mut().iter().map(|s| s.abs()).fold(peak, |a, b| a.max(b)))
        .unwrap_or(peak);
    if peak > 0.0 {
        let target_linear = 10.0_f32.powf(target_db / 20.0);
        let gain = target_linear / peak;

        for s in sample.data.f32_mut().iter_mut() {
            *s *= gain;
        }
        if let Some(r) = sample.right.as_mut() {
            for s in r.f32_mut().iter_mut() {
                *s *= gain;
            }
        }
    }
}

/// Apply fade in/out to sample
pub fn apply_fades(sample: &mut SampleData, fade_in_ms: f32, fade_out_ms: f32) {
    let sr = sample.sample_rate as f32;
    let fade_in_samples = (fade_in_ms / 1000.0 * sr) as usize;
    let fade_out_samples = (fade_out_ms / 1000.0 * sr) as usize;

    let mut planes: Vec<&mut Vec<f32>> = vec![sample.data.f32_mut()];
    if let Some(r) = sample.right.as_mut() {
        planes.push(r.f32_mut());
    }
    for plane in planes {
        // Fade in
        for (i, s) in plane.iter_mut().take(fade_in_samples).enumerate() {
            let t = i as f32 / fade_in_samples as f32;
            *s *= t * t; // Quadratic fade
        }

        // Fade out
        let len = plane.len();
        if len > fade_out_samples {
            for (i, s) in plane.iter_mut().skip(len - fade_out_samples).enumerate() {
                let t = 1.0 - (i as f32 / fade_out_samples as f32);
                *s *= t * t;
            }
        }
    }
}

/// Release-fase-uitlijningstabel (naar het GrandOrgue-algoritme,
/// GOSoundReleaseAlignTable): per (helling-bucket x amplitude-bucket) de eerste
/// samplepositie in de release met die golfvorm-toestand. Bij het loslaten van
/// een noot start de release-sample dan op de positie die qua fase aansluit op
/// het klinkende signaal, in plaats van op frame 0 — dat scheelt de hoorbare
/// fase-discontinuiteit ("tik") bij elke NoteOff op natte samplesets.
pub const ALIGN_AMPS: usize = 16;
pub const ALIGN_DERIVS: usize = 16;
/// Analysevenster: de periode van de laagst verwachte pijp (20 Hz).
const ALIGN_MIN_FREQUENCY: u32 = 20;

#[derive(Debug, Clone)]
pub struct ReleaseAlignTable {
    max_amp: f32,
    max_deriv: f32,
    positions: [[u32; ALIGN_AMPS]; ALIGN_DERIVS],
}

impl ReleaseAlignTable {
    fn bucket(x: f32, max: f32, n: usize) -> usize {
        if max <= 0.0 {
            return n / 2;
        }
        let t = ((x + max) / (2.0 * max)).clamp(0.0, 1.0);
        ((t * n as f32) as usize).min(n - 1)
    }

    /// Bouw de tabel over het begin van een release-segment (mono data op
    /// bestands-samplerate). Geeft None wanneer het segment te kort of te stil
    /// is — uitlijning helpt dan toch niet (GrandOrgue doet hetzelfde).
    pub fn compute(data: &[f32], sample_rate: SampleRate) -> Option<Self> {
        let search = (sample_rate / ALIGN_MIN_FREQUENCY) as usize;
        if data.len() < search + 2 || search < ALIGN_AMPS * ALIGN_DERIVS * 2 {
            return None;
        }
        let mut max_amp = 0.0f32;
        let mut max_deriv = 0.0f32;
        for i in 1..search {
            max_amp = max_amp.max(data[i].abs());
            max_deriv = max_deriv.max((data[i] - data[i - 1]).abs());
        }
        if max_amp <= 1e-5 || max_deriv <= 1e-7 {
            return None;
        }
        let mut positions = [[0u32; ALIGN_AMPS]; ALIGN_DERIVS];
        let mut filled = [[false; ALIGN_AMPS]; ALIGN_DERIVS];
        for i in 1..search {
            let f = data[i];
            let v = f - data[i - 1];
            let ai = Self::bucket(f, max_amp, ALIGN_AMPS);
            let di = Self::bucket(v, max_deriv, ALIGN_DERIVS);
            if !filled[di][ai] {
                positions[di][ai] = (i + 1) as u32;
                filled[di][ai] = true;
            }
        }
        // Lege cellen vullen met de dichtstbijzijnde gevulde (Manhattan-afstand).
        let any = filled.iter().flatten().any(|&b| b);
        if !any {
            return None;
        }
        for di in 0..ALIGN_DERIVS {
            for ai in 0..ALIGN_AMPS {
                if !filled[di][ai] {
                    let mut best = u32::MAX;
                    let mut best_pos = 0u32;
                    for dj in 0..ALIGN_DERIVS {
                        for aj in 0..ALIGN_AMPS {
                            if filled[dj][aj] {
                                let dist = (di as i32 - dj as i32).unsigned_abs()
                                    + (ai as i32 - aj as i32).unsigned_abs();
                                if dist < best {
                                    best = dist;
                                    best_pos = positions[dj][aj];
                                }
                            }
                        }
                    }
                    positions[di][ai] = best_pos;
                }
            }
        }
        Some(Self { max_amp, max_deriv, positions })
    }

    /// Startpositie (frames binnen het release-segment) die past bij de laatste
    /// twee ruwe samplewaarden van de stervende stem.
    pub fn position_for(&self, last: f32, prev: f32) -> u32 {
        let ai = Self::bucket(last, self.max_amp, ALIGN_AMPS);
        let di = Self::bucket(last - prev, self.max_deriv, ALIGN_DERIVS);
        self.positions[di][ai]
    }
}

/// Preload buffer info - contains attack portion for instant playback
#[derive(Debug, Clone)]
pub struct PreloadBuffer {
    /// Attack portion of the sample (first ~100-200ms): mono, óf links bij stereo.
    pub attack_data: crate::Monsters,
    /// Rechterkanaal van de attack (zelfde lengte als `attack_data`); None = mono.
    pub attack_right: Option<crate::Monsters>,
    /// Original sample rate
    pub sample_rate: SampleRate,
    /// Total sample length (for reference)
    pub total_samples: usize,
    /// Loop start point (if any)
    pub loop_start: Option<u64>,
    /// Loop end point (if any)
    pub loop_end: Option<u64>,
    /// Path to full sample file for streaming. Een `Arc` (D1): de audio-thread geeft het pad mee in een laadverzoek
    /// en mag daarvoor niet alloceren; een `Arc` klonen telt alleen op.
    pub source_path: std::sync::Arc<std::path::Path>,
    /// Number of channels in original file
    pub channels: u16,
    /// Bits per sample
    pub bits_per_sample: u16,
    /// Byte offset where audio data starts in the WAV file
    pub data_offset: u64,
    /// Fase-uitlijningstabel (alleen voor release-segmenten): startpositie in
    /// dit segment die aansluit op de golfvorm van de stervende stem.
    pub align_table: Option<ReleaseAlignTable>,
    /// Aantal frames aanloopstilte dat bij het preloaden is weggeknipt (onset-
    /// alignment). De volledige sample die op de achtergrond laadt is NIET
    /// geknipt; de afspeelpositie moet bij de upgrade met dit aantal (in
    /// bron-samplerate-frames) worden verschoven, anders verspringt de audio
    /// hoorbaar (tik) op het upgrademoment.
    pub trim_start: usize,
    /// smpl dwMIDIUnityNote van het bronbestand (gemeten toonhoogte, voor
    /// hertemperen); None bij mp3 of WAV zonder (geldige) smpl-chunk.
    pub smpl_unity_note: Option<u8>,
    /// smpl-pitchfractie in cents boven de unity note (zie WavMarkers).
    pub smpl_pitch_fraction_cents: Option<f32>,
    /// HarmonicShaping-filter dat op `attack_data` is toegepast (0.9.41); de
    /// achtergrondlader legt hetzelfde filter op de volledige opname, zodat de
    /// klank op het upgrademoment gelijk blijft. None = geen shaping.
    pub harm_shelf: Option<HarmShelf>,
}

impl PreloadBuffer {
    /// Stereo (twee vlakken) of mono.
    pub fn is_stereo(&self) -> bool { self.attack_right.is_some() }
    /// Geheugengebruik van de attack-data in bytes (beide vlakken).
    pub fn bytes(&self) -> usize {
        self.attack_data.bytes() + self.attack_right.as_ref().map_or(0, |r| r.bytes())
    }
}

/// Welke uitsnede van het bestand een preload-buffer moet bevatten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreloadSegment {
    /// De attack vanaf frame 0 (normale pijp-sample).
    Full,
    /// Het release-segment: vanaf de cue-marker (of de override uit de ODF)
    /// tot het einde van het bestand — GrandOrgue-semantiek voor releases.
    /// `cue_override` = ODF CuePoint; None = cue-chunk van het bestand, anders
    /// frame 0. `require_cue` = alleen laden als het bestand écht een
    /// release-marker + loop heeft (voor same-file releases uit de attack).
    Release { cue_override: Option<u32>, require_cue: bool },
}

/// Load only the attack portion of a WAV file (first N samples)
/// This enables instant playback while the rest streams from disk
pub fn load_wav_preload(path: &Path, preload_samples: usize) -> Result<PreloadBuffer, SampleError> {
    load_wav_preload_segment(path, preload_samples, PreloadSegment::Full)
}

/// Als `load_wav_preload`, maar met keuze van de uitsnede (attack of release-
/// segment). Zie `PreloadSegment`.
pub fn load_wav_preload_segment(path: &Path, preload_samples: usize, segment: PreloadSegment) -> Result<PreloadBuffer, SampleError> {
    load_wav_preload_segment_len(path, PreloadLen::Frames(preload_samples), segment)
}

/// Lengte van de startbuffer: in bronframes, of in milliseconden — dan per
/// bestand omgerekend met de eigen samplerate (0.8.92), zodat "200 ms"
/// bij 44,1 en 48 kHz dezelfde speelduur oplevert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreloadLen {
    Frames(usize),
    Millis(u32),
}

impl PreloadLen {
    pub fn frames(self, sample_rate: u32) -> usize {
        match self {
            PreloadLen::Frames(n) => n,
            PreloadLen::Millis(ms) => (ms as u64 * sample_rate.max(1) as u64 / 1000) as usize,
        }
    }
}

/// Als `load_wav_preload_segment`, met de lengte in milliseconden (0.8.92).
pub fn load_wav_preload_segment_ms(path: &Path, ms: u32, segment: PreloadSegment) -> Result<PreloadBuffer, SampleError> {
    load_wav_preload_segment_len(path, PreloadLen::Millis(ms), segment)
}

fn load_wav_preload_segment_len(path: &Path, len: PreloadLen, segment: PreloadSegment) -> Result<PreloadBuffer, SampleError> {

    // Markers (loops + cue) uit de chunk-walk; bepaalt looppunten én — voor
    // release-segmenten — het startframe.
    let markers = read_wav_markers(path).unwrap_or_default();
    let loop_points = markers.loops.iter().max_by_key(|(s, e)| e - s).copied();

    // Release-segment: startframe bepalen (ODF-override > cue-chunk > 0).
    let segment_start: u64 = match segment {
        PreloadSegment::Full => 0,
        PreloadSegment::Release { cue_override, require_cue } => {
            if require_cue && (markers.cue_frame.is_none() || markers.loops.is_empty()) {
                // Same-file release vereist loop + cue in het bestand (GO-regel);
                // ontbreekt die, dan is er simpelweg geen release-segment.
                return Err(SampleError::UnsupportedFormat("geen cue-marker/loop voor release-segment".to_string()));
            }
            cue_override.map(|c| c as u64).or(markers.cue_frame).unwrap_or(0)
        }
    };

    let mut reader = crate::wavpack::open(path)
        .map_err(|e| SampleError::FileError(format!("{}: {}", path.display(), e)))?;

    // Read RIFF header
    let mut header = [0u8; 12];
    reader.read_exact(&mut header)
        .map_err(|e| SampleError::FileError(format!("Failed to read header: {}", e)))?;

    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        let soort = detect_container(&header).unwrap_or("onbekend");
        return Err(SampleError::UnsupportedFormat(
            format!("{} (geen WAV)", soort)
        ));
    }

    // Find fmt and data chunks
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut bits_per_sample = 0u16;
    let mut sample_format = hound::SampleFormat::Int;
    let mut data_offset = 0u64;
    let mut data_size = 0u32;
    let mut current_pos = 12u64;

    loop {
        let mut chunk_header = [0u8; 8];
        if reader.read_exact(&mut chunk_header).is_err() {
            break;
        }
        current_pos += 8;

        let chunk_id = &chunk_header[0..4];
        let chunk_size = u32::from_le_bytes([
            chunk_header[4], chunk_header[5], chunk_header[6], chunk_header[7]
        ]);

        if chunk_id == b"fmt " {
            // Guard tegen misvormde fmt-chunks: minimaal 16 bytes nodig voor de
            // velden hieronder; een gigantische chunk_size mag geen giga-alloc
            // worden (auditbevinding 15).
            if !(16..=65536).contains(&chunk_size) {
                return Err(SampleError::UnsupportedFormat(
                    format!("fmt-chunk met onbruikbare grootte {}", chunk_size)
                ));
            }
            let mut fmt_data = vec![0u8; chunk_size as usize];
            reader.read_exact(&mut fmt_data)
                .map_err(|e| SampleError::FileError(format!("Failed to read fmt chunk: {}", e)))?;

            let audio_format = u16::from_le_bytes([fmt_data[0], fmt_data[1]]);
            channels = u16::from_le_bytes([fmt_data[2], fmt_data[3]]);
            sample_rate = u32::from_le_bytes([fmt_data[4], fmt_data[5], fmt_data[6], fmt_data[7]]);
            bits_per_sample = u16::from_le_bytes([fmt_data[14], fmt_data[15]]);

            // Alleen PCM (1), float (3) en extensible (0xFFFE) zijn leesbaar met
            // de vaste bytes-per-sample-aanname hieronder; ADPCM e.d. (formaat 2,
            // 17, ...) gaf een deling-door-nul-panic.
            if !matches!(audio_format, 1 | 3 | 0xFFFE) {
                return Err(SampleError::UnsupportedFormat(
                    format!("WAV audio-formaat {} (gecomprimeerd?) wordt niet ondersteund", audio_format)
                ));
            }

            sample_format = match audio_format {
                3 => hound::SampleFormat::Float,
                // WAVE_FORMAT_EXTENSIBLE: het echte formaat staat in het
                // subformaat (bytes 24-25). Vóór deze check werden extensible
                // FLOAT-bestanden als int gedecodeerd → luide ruis.
                0xFFFE if fmt_data.len() >= 26 => {
                    let subformat = u16::from_le_bytes([fmt_data[24], fmt_data[25]]);
                    if subformat == 3 { hound::SampleFormat::Float } else { hound::SampleFormat::Int }
                }
                _ => hound::SampleFormat::Int,
            };

            current_pos += chunk_size as u64;
        } else if chunk_id == b"data" {
            data_offset = current_pos;
            data_size = chunk_size;
            break;
        } else {
            // Skip chunk
            let skip = if chunk_size % 2 == 1 { chunk_size + 1 } else { chunk_size };
            reader.seek(SeekFrom::Current(skip as i64))
                .map_err(|e| SampleError::FileError(format!("Failed to seek: {}", e)))?;
            current_pos += skip as u64;
        }
    }

    if data_offset == 0 {
        return Err(SampleError::UnsupportedFormat("No data chunk found".to_string()));
    }

    // Calculate total samples. Guard: bits<8 (ADPCM die door de check glipt) of
    // channels==0 (data-chunk vóór fmt-chunk) gaf hier een deling door nul.
    let bytes_per_sample = bits_per_sample as usize / 8;
    if bytes_per_sample == 0 || channels == 0 {
        return Err(SampleError::UnsupportedFormat(
            format!("onbruikbare WAV-parameters: {} bits, {} kanalen", bits_per_sample, channels)
        ));
    }
    let total_frames = data_size as usize / (bytes_per_sample * channels as usize);

    // Release-segment: start bij de cue-marker in plaats van frame 0.
    let seg_start = (segment_start as usize).min(total_frames);
    if seg_start > 0 {
        reader.seek(SeekFrom::Current((seg_start * bytes_per_sample * channels as usize) as i64))
            .map_err(|e| SampleError::FileError(format!("Failed to seek to segment: {}", e)))?;
    }

    // Read preload portion
    let frames_to_read = len.frames(sample_rate).max(1).min(total_frames - seg_start);
    let bytes_to_read = frames_to_read * bytes_per_sample * channels as usize;

    let mut raw_data = vec![0u8; bytes_to_read];
    reader.read_exact(&mut raw_data)
        .map_err(|e| SampleError::FileError(format!("Failed to read audio data: {}", e)))?;

    // Convert to f32
    let samples = monsters_uit_bytes(&raw_data, sample_format, bits_per_sample).ok_or_else(|| {
        SampleError::UnsupportedFormat(format!("{} bits {:?} not supported for preload", bits_per_sample, sample_format))
    })?;

    // Interleaved → planair (mono ongewijzigd; stereo als L + R).
    let (mono, right) = split_channels(samples, channels);

    // Release-segmenten loopen niet (one-shot uitklinken); alleen de attack
    // krijgt looppunten mee.
    let (loop_start, loop_end) = match (segment, loop_points) {
        (PreloadSegment::Full, Some((start, end))) => (Some(start), Some(end)),
        _ => (None, None),
    };

    // Attack alignment: detect onset and trim leading silence.
    // Alleen voor de attack (Full) — bij een release-segment zou de onset-trim
    // juist het begin van de kerkakoestiek weghappen.
    let onset_trim = if segment == PreloadSegment::Full {
        let onset_threshold = 0.002; // ~-54dB
        let pre_onset_keep = 32;     // samples to keep before detected onset
        // Onset = eerste frame waar L óf R boven de drempel komt (mono: alleen L).
        let onset_pos = (0..mono.len())
            .position(|i| mono[i].abs() > onset_threshold
                || right.as_ref().is_some_and(|r| r[i].abs() > onset_threshold))
            .unwrap_or(0);
        onset_pos.saturating_sub(pre_onset_keep)
    } else {
        0
    };
    let aligned_data = if onset_trim > 0 {
        debug!("Attack alignment: trimmed {} silent samples from {:?}", onset_trim, path.file_name());
        mono[onset_trim..].to_vec()
    } else {
        mono
    };
    let aligned_right = right.map(|r| if onset_trim > 0 { r[onset_trim..].to_vec() } else { r });

    // Totale verschuiving t.o.v. het originele bestand: segment-start (release
    // vanaf cue) + onset-trim. De upgrade naar de volledige sample corrigeert
    // de afspeelpositie met precies dit aantal bron-frames.
    let trim_start = seg_start + onset_trim;

    debug!("Preloaded {} samples from {:?} (total: {}, loop: {:?}-{:?}, trim: {})",
           aligned_data.len(), path.file_name(), total_frames, loop_start, loop_end, trim_start);

    // Looppunten naar buffer-coördinaten verschuiven, mét twee correcties die
    // het full-sample-pad al had maar de preload miste:
    // 1. Ligt het loop-begin vóór de trim (onset-trim at het loopgebied aan),
    //    dan is de loop in dit segment onbetrouwbaar → geen looppunten (de
    //    engine valt terug op zijn ¾-buffer-fallback) i.p.v. een stilletjes
    //    naar 0 geklemde, verschoven loop.
    // 2. Past de loop volledig in de buffer, lijn dan het loop-einde fase-uit
    //    (optimize_loop_end) — de eerste ~2 s van elke noot loopt op déze
    //    buffer en tikte anders op de naad ("geen mooie loops").
    let (adj_loop_start, adj_loop_end) = match (loop_start, loop_end) {
        (Some(ls), Some(le)) if ls >= trim_start as u64 && le > ls => {
            let a = ls - trim_start as u64;
            let mut e = le - trim_start as u64;
            if (e as usize) <= aligned_data.len() {
                if let Some(better) = optimize_loop_end_lr(&aligned_data, aligned_right.as_deref(), a as usize, e as usize) {
                    e = better as u64;
                }
            }
            (Some(a), Some(e))
        }
        _ => (None, None),
    };

    // Fase-uitlijningstabel voor release-segmenten (GrandOrgue-stijl): het
    // scanvenster (periode van 20 Hz) valt ruim binnen de preload.
    // Bij stereo op de monosom (L+R)/2 — hetzelfde domein als de golfvorm-
    // historie van de stervende stem in de engine; mono: exact als voorheen.
    let align_table = if matches!(segment, PreloadSegment::Release { .. }) {
        match &aligned_right {
            Some(r) => {
                let sum: Vec<f32> = aligned_data.iter().zip(r.iter()).map(|(a, b)| (a + b) * 0.5).collect();
                ReleaseAlignTable::compute(&sum, sample_rate)
            }
            None => ReleaseAlignTable::compute(&aligned_data, sample_rate),
        }
    } else {
        None
    };

    Ok(PreloadBuffer {
        attack_data: aligned_data.into(),
        attack_right: aligned_right.map(Into::into),
        sample_rate,
        total_samples: total_frames.saturating_sub(trim_start),
        loop_start: adj_loop_start,
        loop_end: adj_loop_end,
        source_path: std::sync::Arc::from(path),
        channels,
        bits_per_sample,
        data_offset,
        trim_start,
        align_table,
        smpl_unity_note: markers.unity_note,
        smpl_pitch_fraction_cents: markers.pitch_fraction_cents,
        harm_shelf: None,
    })
}

/// Ruwe WAV-bytes naar f32, met de schaal van de startbuffer. None = bitdiepte die niet gelezen kan worden.
fn monsters_uit_bytes(raw_data: &[u8], sample_format: hound::SampleFormat, bits_per_sample: u16) -> Option<Vec<f32>> {
    Some(match (sample_format, bits_per_sample) {
        (hound::SampleFormat::Float, 32) => {
            raw_data.chunks(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect()
        }
        (hound::SampleFormat::Int, 16) => {
            let max_val = i16::MAX as f32;
            raw_data.chunks(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / max_val)
                .collect()
        }
        (hound::SampleFormat::Int, 24) => {
            let max_val = (1i32 << 23) as f32;
            raw_data.chunks(3)
                .map(|b| {
                    let val = ((b[0] as i32) | ((b[1] as i32) << 8) | ((b[2] as i32) << 16))
                        << 8 >> 8; // Sign extend
                    val as f32 / max_val
                })
                .collect()
        }
        (hound::SampleFormat::Int, 32) => {
            let max_val = i32::MAX as f32;
            raw_data.chunks(4)
                .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / max_val)
                .collect()
        }
        (hound::SampleFormat::Int, 8) => {
            // WAV 8-bit is UNSIGNED met 0x80 als nulpunt (GrandOrgue-conform).
            raw_data.iter()
                .map(|&b| (b as f32 - 128.0) / 128.0)
                .collect()
        }
        _ => return None,
    })
}

/// Frames die `verleng_preload` dubbel leest om te controleren dat het vervolg naadloos aansluit.
const VERLENG_OVERLAP: usize = 64;

/// Laden in twee stappen: dezelfde startbuffer, `extra_ms` langer. Leest alleen het stuk dat er nog niet is. De nieuwe
/// buffer begint op hetzelfde frame en met dezelfde waarden, dus een klinkende stem kan midden in de toon overstappen
/// zonder dat er iets verandert. De laatste frames van de oude buffer worden opnieuw gelezen en bit voor bit
/// vergeleken; bij het kleinste verschil (bewerkte buffer, ander formaat, gewijzigd bestand) volgt een fout, en laadt
/// de aanroeper de opname gewoon in één keer.
pub fn verleng_preload(preload: &PreloadBuffer, extra_ms: u32) -> Result<PreloadBuffer, SampleError> {
    let fout = |tekst: &str| SampleError::UnsupportedFormat(format!("{}: {}", preload.source_path.display(), tekst));
    let lees_fout = |e: std::io::Error| SampleError::FileError(format!("{}: {}", preload.source_path.display(), e));
    let oud = preload.attack_data.len();
    let over = preload.total_samples.saturating_sub(oud);
    let kanalen = preload.channels as usize;
    let frame = preload.bits_per_sample as usize / 8 * kanalen;
    if preload.harm_shelf.is_some() || frame == 0 || over == 0 || oud < VERLENG_OVERLAP || preload.data_offset == 0 {
        return Err(fout("niet te verlengen"));
    }
    let erbij = PreloadLen::Millis(extra_ms).frames(preload.sample_rate).min(over);
    let mut bestand = File::open(&preload.source_path).map_err(lees_fout)?;
    let mut kop = [0u8; 4];
    bestand.read_exact(&mut kop).map_err(lees_fout)?;
    if &kop != b"RIFF" {
        return Err(fout("geen gewone WAV"));
    }
    let vanaf = preload.trim_start + oud - VERLENG_OVERLAP;
    bestand.seek(SeekFrom::Start(preload.data_offset + (vanaf * frame) as u64)).map_err(lees_fout)?;
    let mut ruw = vec![0u8; (VERLENG_OVERLAP + erbij) * frame];
    bestand.read_exact(&mut ruw).map_err(lees_fout)?;

    let links_oud = preload.attack_data.naar_f32();
    let rechts_oud = preload.attack_right.as_ref().map(|r| r.naar_f32());
    let gelijk = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
    let staart = |v: &[f32]| v[oud - VERLENG_OVERLAP..].to_vec();
    // De startbuffer bewaart niet of 32 bit een geheel getal of een kommagetal was; de overlap wijst dat uit.
    let sluit_aan = |formaat| {
        let (l, r) = split_channels(monsters_uit_bytes(&ruw, formaat, preload.bits_per_sample)?, preload.channels);
        let goed = gelijk(&l, &staart(&links_oud)) && match (&r, &rechts_oud) {
            (Some(n), Some(o)) => gelijk(n, &staart(o)),
            (None, None) => true,
            _ => false,
        };
        goed.then_some((l, r))
    };
    let (geheel, komma) = (sluit_aan(hound::SampleFormat::Int), sluit_aan(hound::SampleFormat::Float));
    let (l, r) = match (geheel, komma) {
        (Some(x), None) | (None, Some(x)) => x,
        // Beide passen (stilte in de overlap): niet te zeggen welke, dus niet gokken.
        _ => return Err(fout("het vervolg sluit niet aan op de startbuffer")),
    };
    let plak = |oud_deel: &[f32], nieuw: &[f32]| {
        let mut v = Vec::with_capacity(oud + erbij);
        v.extend_from_slice(oud_deel);
        v.extend_from_slice(&nieuw[VERLENG_OVERLAP..]);
        v
    };
    let links = plak(&links_oud, &l);
    let rechts = r.map(|r| plak(rechts_oud.as_ref().unwrap(), &r));

    // Past de loop er nu wel helemaal in, dan dezelfde fase-uitlijning als bij een langere startbuffer.
    let mut loop_end = preload.loop_end;
    if let (Some(a), Some(e)) = (preload.loop_start, preload.loop_end) {
        if e as usize > oud && e as usize <= links.len() {
            if let Some(beter) = optimize_loop_end_lr(&links, rechts.as_deref(), a as usize, e as usize) {
                loop_end = Some(beter as u64);
            }
        }
    }
    Ok(PreloadBuffer {
        attack_data: links.into(),
        attack_right: rechts.map(Into::into),
        loop_end,
        sample_rate: preload.sample_rate,
        total_samples: preload.total_samples,
        loop_start: preload.loop_start,
        source_path: preload.source_path.clone(),
        channels: preload.channels,
        bits_per_sample: preload.bits_per_sample,
        data_offset: preload.data_offset,
        align_table: None, // alleen nodig bij het starten van een uitklank, en dat gebeurt met de gewone startbuffer
        trim_start: preload.trim_start,
        smpl_unity_note: preload.smpl_unity_note,
        smpl_pitch_fraction_cents: preload.smpl_pitch_fraction_cents,
        harm_shelf: None,
    })
}

/// Load remaining samples after the preload buffer (for background loading)
pub fn load_wav_remainder(preload: &PreloadBuffer, target_rate: SampleRate) -> Result<SampleData, SampleError> {
    // Load the full sample
    let mut full_sample = load_wav(&preload.source_path)?;

    // Resample if needed
    if full_sample.sample_rate != target_rate {
        full_sample = resample(&full_sample, target_rate)?;
    }

    Ok(full_sample)
}

/// Load an MP3 file using symphonia
pub fn load_mp3(path: &Path) -> Result<SampleData, SampleError> {
    load_via_symphonia(path, "mp3")
}

/// Handmatige WAV-loader — tolerante fallback voor bestanden waar hound én symphonia op klagen.
///
/// Negeert strict-checks op fmt chunk size en leest direct de essentiële velden.
/// Werkt voor PCM 8/16/24/32-bit Int en 32-bit Float WAV-bestanden.
pub fn load_wav_manual(path: &Path) -> Result<SampleData, SampleError> {

    let mut reader = crate::wavpack::open(path)
        .map_err(|e| SampleError::FileError(format!("{}: {}", path.display(), e)))?;

    // RIFF header
    let mut header = [0u8; 12];
    reader.read_exact(&mut header)
        .map_err(|e| SampleError::FileError(format!("Failed to read RIFF header: {}", e)))?;

    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        let soort = detect_container(&header).unwrap_or("onbekend");
        return Err(SampleError::UnsupportedFormat(
            format!("{} (geen WAV)", soort)
        ));
    }

    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut bits_per_sample = 0u16;
    let mut sample_format = hound::SampleFormat::Int;
    let mut data: Option<Vec<u8>> = None;

    loop {
        let mut chunk_header = [0u8; 8];
        if reader.read_exact(&mut chunk_header).is_err() {
            break;
        }
        let chunk_id = &chunk_header[0..4];
        let chunk_size = u32::from_le_bytes([
            chunk_header[4], chunk_header[5], chunk_header[6], chunk_header[7],
        ]) as usize;

        if chunk_id == b"fmt " {
            // Lees zoveel bytes als het bestand zegt te hebben — geen aanname over precieze grootte.
            // We lezen min(chunk_size, 40) want na byte 16 (PCM) of byte 18 (extensible) hebben we wat
            // we nodig hebben; rest is padding/extra fmt info die we negeren.
            let to_read = chunk_size.min(40);
            let mut fmt_data = vec![0u8; to_read];
            reader.read_exact(&mut fmt_data)
                .map_err(|e| SampleError::FileError(format!("Failed to read fmt chunk: {}", e)))?;

            if fmt_data.len() < 16 {
                return Err(SampleError::UnsupportedFormat("fmt chunk te klein".to_string()));
            }

            let audio_format = u16::from_le_bytes([fmt_data[0], fmt_data[1]]);
            channels = u16::from_le_bytes([fmt_data[2], fmt_data[3]]);
            sample_rate = u32::from_le_bytes([fmt_data[4], fmt_data[5], fmt_data[6], fmt_data[7]]);
            bits_per_sample = u16::from_le_bytes([fmt_data[14], fmt_data[15]]);

            sample_format = match audio_format {
                1 => hound::SampleFormat::Int,           // WAVE_FORMAT_PCM
                3 => hound::SampleFormat::Float,         // WAVE_FORMAT_IEEE_FLOAT
                0xFFFE => {
                    // WAVE_FORMAT_EXTENSIBLE: subformaat staat in bytes 24-39 (eerste 2 bytes)
                    if fmt_data.len() >= 26 {
                        let subformat = u16::from_le_bytes([fmt_data[24], fmt_data[25]]);
                        if subformat == 3 { hound::SampleFormat::Float } else { hound::SampleFormat::Int }
                    } else {
                        hound::SampleFormat::Int
                    }
                }
                _ => hound::SampleFormat::Int, // optimistische default
            };

            // Skip eventuele extra fmt-bytes
            if chunk_size > to_read {
                let extra = chunk_size - to_read;
                let skip = if extra % 2 == 1 { extra + 1 } else { extra };
                reader.seek(SeekFrom::Current(skip as i64))
                    .map_err(|e| SampleError::FileError(format!("Failed to skip extra fmt: {}", e)))?;
            } else if chunk_size % 2 == 1 {
                reader.seek(SeekFrom::Current(1)).ok();
            }
        } else if chunk_id == b"data" {
            let mut raw = vec![0u8; chunk_size];
            reader.read_exact(&mut raw)
                .map_err(|e| SampleError::FileError(format!("Failed to read data chunk: {}", e)))?;
            data = Some(raw);
            break;
        } else {
            // Onbekende chunk → overslaan (incl. word-padding)
            let skip = if chunk_size % 2 == 1 { chunk_size + 1 } else { chunk_size };
            reader.seek(SeekFrom::Current(skip as i64))
                .map_err(|e| SampleError::FileError(format!("Failed to skip chunk: {}", e)))?;
        }
    }

    let raw_data = data.ok_or_else(|| SampleError::UnsupportedFormat("Geen data chunk gevonden".into()))?;

    if sample_rate == 0 || channels == 0 || bits_per_sample == 0 {
        return Err(SampleError::UnsupportedFormat("Ongeldige fmt-velden".into()));
    }

    let samples: Vec<f32> = match (sample_format, bits_per_sample) {
        (hound::SampleFormat::Float, 32) => raw_data
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect(),
        (hound::SampleFormat::Int, 16) => {
            let max = i16::MAX as f32;
            raw_data.chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / max)
                .collect()
        }
        (hound::SampleFormat::Int, 24) => {
            let max = (1i32 << 23) as f32;
            raw_data.chunks_exact(3)
                .map(|b| {
                    let val = ((b[0] as i32) | ((b[1] as i32) << 8) | ((b[2] as i32) << 16))
                        << 8 >> 8; // sign extend
                    val as f32 / max
                })
                .collect()
        }
        (hound::SampleFormat::Int, 32) => {
            let max = i32::MAX as f32;
            raw_data.chunks_exact(4)
                .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / max)
                .collect()
        }
        // Zelfde normalisatie (/128) als het hound-pad, anders klinkt een
        // 8-bit bestand ~0,07 dB harder afhankelijk van welke parser hem las.
        (hound::SampleFormat::Int, 8) => raw_data.iter()
            .map(|&b| ((b as i16) - 128) as f32 / 128.0)
            .collect(),
        _ => {
            return Err(SampleError::UnsupportedFormat(
                format!("{:?} {} bits niet ondersteund in manual loader", sample_format, bits_per_sample),
            ));
        }
    };

    // Interleaved → planair (mono ongewijzigd; stereo als L + R).
    let (left, right) = split_channels(samples, channels);

    Ok(SampleData {
        data: left.into(),
        right: right.map(Into::into),
        sample_rate,
        channels,
        loop_start: None,
        loop_end: None,
    })
}

/// Generic loader via symphonia — voor MP3 en als WAV-fallback wanneer hound faalt.
pub fn load_via_symphonia(path: &Path, extension_hint: &str) -> Result<SampleData, SampleError> {
    let file = File::open(path)
        .map_err(|e| SampleError::FileError(format!("{}: {}", path.display(), e)))?;

    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    // Create a hint to help the prober identify the format
    let mut hint = Hint::new();
    hint.with_extension(extension_hint);

    // Probe the media source
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| SampleError::DecodeError(format!("Failed to probe: {}", e)))?;

    let mut format = probed.format;

    // Find the first audio track
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| SampleError::DecodeError("No audio track found".to_string()))?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(2) as u16;

    debug!("Loading MP3: {:?}, {} Hz, {} ch", path.file_name(), sample_rate, channels);

    // Create a decoder
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| SampleError::DecodeError(format!("Failed to create decoder: {}", e)))?;

    let mut all_samples: Vec<f32> = Vec::new();

    // Decode all packets
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(symphonia::core::errors::Error::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(SampleError::DecodeError(format!("Failed to read packet: {}", e))),
        };

        // Skip packets from other tracks
        if packet.track_id() != track_id {
            continue;
        }

        // Decode the packet
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(e) => {
                warn!("Failed to decode packet: {}", e);
                continue;
            }
        };

        // Get the audio buffer spec
        let spec = *decoded.spec();
        let num_frames = decoded.frames();

        // Create a sample buffer
        let mut sample_buf = SampleBuffer::<f32>::new(num_frames as u64, spec);
        sample_buf.copy_interleaved_ref(decoded);

        // Extend our samples
        all_samples.extend(sample_buf.samples());
    }

    // Interleaved → planair (mono ongewijzigd; stereo als L + R).
    let (left, right) = split_channels(all_samples, channels);

    Ok(SampleData {
        data: left.into(),
        right: right.map(Into::into),
        sample_rate,
        channels,
        loop_start: None, // MP3 doesn't support loop points
        loop_end: None,
    })
}

/// Load an audio file (auto-detect format based on extension)
pub fn load_audio(path: &Path) -> Result<SampleData, SampleError> {
    let ext = path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        // WavPack (.wv) gaat via de WAV-route: de lader zet hem terug (0.9.35).
        "wav" | "wv" => load_wav(path),
        "mp3" => load_mp3(path),
        _ => Err(SampleError::UnsupportedFormat(format!("Unknown extension: {}", ext))),
    }
}

/// Load preload buffer for any audio format
pub fn load_audio_preload(path: &Path, preload_samples: usize) -> Result<PreloadBuffer, SampleError> {
    load_audio_preload_len(path, PreloadLen::Frames(preload_samples))
}

/// Als `load_audio_preload`, met de lengte in milliseconden (0.8.92).
pub fn load_audio_preload_ms(path: &Path, ms: u32) -> Result<PreloadBuffer, SampleError> {
    load_audio_preload_len(path, PreloadLen::Millis(ms))
}

fn load_audio_preload_len(path: &Path, len: PreloadLen) -> Result<PreloadBuffer, SampleError> {
    let ext = path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "wav" | "wv" => load_wav_preload_segment_len(path, len, PreloadSegment::Full),
        "mp3" => {
            // For MP3, we need to load the entire file and take the first N samples
            // (MP3 doesn't support random access like WAV)
            let full_sample = load_mp3(path)?;
            let attack_len = len.frames(full_sample.sample_rate as u32).min(full_sample.data.len());
            let raw_attack = full_sample.data.naar_f32()[..attack_len].to_vec();
            let raw_right = full_sample.right.as_ref().map(|r| r.naar_f32()[..attack_len].to_vec());

            // Attack alignment: trim leading silence
            let onset_threshold = 0.002;
            let pre_onset_keep = 32;
            let onset_pos = raw_attack.iter().position(|&s| s.abs() > onset_threshold).unwrap_or(0);
            let trim_start = onset_pos.saturating_sub(pre_onset_keep);
            let attack_data = if trim_start > 0 {
                raw_attack[trim_start..].to_vec()
            } else {
                raw_attack
            };
            let attack_right = raw_right.map(|r| if trim_start > 0 { r[trim_start..].to_vec() } else { r });

            Ok(PreloadBuffer {
                attack_data: attack_data.into(),
                attack_right: attack_right.map(Into::into),
                sample_rate: full_sample.sample_rate,
                total_samples: full_sample.data.len().saturating_sub(trim_start),
                loop_start: None,
                loop_end: None,
                source_path: std::sync::Arc::from(path),
                channels: full_sample.channels,
                bits_per_sample: 16, // MP3 is typically decoded to 16-bit equivalent
                data_offset: 0,
                trim_start,
                align_table: None,
                smpl_unity_note: None,
                smpl_pitch_fraction_cents: None,
                harm_shelf: None,
            })
        }
        _ => Err(SampleError::UnsupportedFormat(format!("Unknown extension: {}", ext))),
    }
}

#[cfg(test)]
mod smpl_pitch_tests {
    use super::*;

    /// Schrijf een minimale WAV (16-bit mono 48 kHz, 4 frames) met optioneel
    /// een smpl-chunk (unity note + pitch fraction + één loop 0..3).
    fn write_test_wav(name: &str, smpl: Option<(u32, u32)>) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("vpo_smpl_test_{}_{}.wav", name, std::process::id()));
        let mut body: Vec<u8> = Vec::new();
        // fmt
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&16u32.to_le_bytes());
        body.extend_from_slice(&1u16.to_le_bytes()); // PCM
        body.extend_from_slice(&1u16.to_le_bytes()); // mono
        body.extend_from_slice(&48000u32.to_le_bytes());
        body.extend_from_slice(&96000u32.to_le_bytes());
        body.extend_from_slice(&2u16.to_le_bytes());
        body.extend_from_slice(&16u16.to_le_bytes());
        // data: 4 frames
        body.extend_from_slice(b"data");
        body.extend_from_slice(&8u32.to_le_bytes());
        for v in [1000i16, -1000, 1000, -1000] { body.extend_from_slice(&v.to_le_bytes()); }
        if let Some((unity, frac)) = smpl {
            body.extend_from_slice(b"smpl");
            body.extend_from_slice(&(36u32 + 24).to_le_bytes());
            body.extend_from_slice(&0u32.to_le_bytes()); // manufacturer
            body.extend_from_slice(&0u32.to_le_bytes()); // product
            body.extend_from_slice(&20833u32.to_le_bytes()); // sample period
            body.extend_from_slice(&unity.to_le_bytes());
            body.extend_from_slice(&frac.to_le_bytes());
            body.extend_from_slice(&0u32.to_le_bytes()); // smpte format
            body.extend_from_slice(&0u32.to_le_bytes()); // smpte offset
            body.extend_from_slice(&1u32.to_le_bytes()); // cSampleLoops
            body.extend_from_slice(&0u32.to_le_bytes()); // sampler data
            // loop-record
            body.extend_from_slice(&0u32.to_le_bytes()); // id
            body.extend_from_slice(&0u32.to_le_bytes()); // type
            body.extend_from_slice(&0u32.to_le_bytes()); // start
            body.extend_from_slice(&2u32.to_le_bytes()); // end (incl.)
            body.extend_from_slice(&0u32.to_le_bytes()); // fraction
            body.extend_from_slice(&0u32.to_le_bytes()); // play count
        }
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(&body);
        std::fs::write(&path, out).expect("test-WAV schrijven");
        path
    }

    /// smpl: unity 60 + fractie 0x80000000 → 60 / 50,0 ct; loop komt mee.
    #[test]
    fn read_wav_markers_reads_unity_and_fraction() {
        let path = write_test_wav("with_smpl", Some((60, 0x8000_0000)));
        let m = read_wav_markers(&path).expect("markers");
        let _ = std::fs::remove_file(&path);
        assert_eq!(m.unity_note, Some(60));
        assert!((m.pitch_fraction_cents.unwrap() - 50.0).abs() < 0.01);
        assert_eq!(m.loops.len(), 1);
        assert_eq!(m.frames, 4);
    }

    /// Zonder smpl-chunk: beide None; unity 0 telt als onbekend.
    #[test]
    fn read_wav_markers_without_smpl() {
        let path = write_test_wav("no_smpl", None);
        let m = read_wav_markers(&path).expect("markers");
        let _ = std::fs::remove_file(&path);
        assert_eq!(m.unity_note, None);
        assert_eq!(m.pitch_fraction_cents, None);

        let path0 = write_test_wav("unity0", Some((0, 12345)));
        let m0 = read_wav_markers(&path0).expect("markers");
        let _ = std::fs::remove_file(&path0);
        assert_eq!(m0.unity_note, None);
        assert_eq!(m0.pitch_fraction_cents, None);
    }

    /// RIFF-chunk: id, grootte, inhoud en bij oneven grootte één padding-byte
    /// (de grootte in de kop telt de padding niet mee).
    fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(id);
        v.extend_from_slice(&(body.len() as u32).to_le_bytes());
        v.extend_from_slice(body);
        if body.len() % 2 == 1 { v.push(0); }
        v
    }

    /// smpl-inhoud: unity note + één geldige loop 0..=2.
    fn smpl_body(unity: u32) -> Vec<u8> {
        let mut b = vec![0u8; 36];
        b[12..16].copy_from_slice(&unity.to_le_bytes());
        b[28..32].copy_from_slice(&1u32.to_le_bytes());
        let mut rec = [0u8; 24];
        rec[12..16].copy_from_slice(&2u32.to_le_bytes());
        b.extend_from_slice(&rec);
        b
    }

    /// cue-inhoud: één cue-punt met het gegeven sample-offset.
    fn cue_body(offset: u32) -> Vec<u8> {
        let mut b = 1u32.to_le_bytes().to_vec();
        let mut rec = [0u8; 24];
        rec[20..24].copy_from_slice(&offset.to_le_bytes());
        b.extend_from_slice(&rec);
        b
    }

    /// Schrijf fmt + data (4 frames) gevolgd door de gegeven extra chunks.
    fn schrijf_wav_met_chunks(name: &str, extra: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("vpo_chunk_test_{}_{}.wav", name, std::process::id()));
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&48000u32.to_le_bytes());
        fmt.extend_from_slice(&96000u32.to_le_bytes());
        fmt.extend_from_slice(&2u16.to_le_bytes());
        fmt.extend_from_slice(&16u16.to_le_bytes());
        let mut data = Vec::new();
        for v in [1000i16, -1000, 1000, -1000] { data.extend_from_slice(&v.to_le_bytes()); }
        let mut body = Vec::new();
        body.extend_from_slice(&chunk(b"fmt ", &fmt));
        body.extend_from_slice(&chunk(b"data", &data));
        body.extend_from_slice(extra);
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(&body);
        std::fs::write(&path, out).expect("test-WAV schrijven");
        path
    }

    /// A5: een smpl-chunk groter dan de bovengrens (1 MiB) wordt niet in het
    /// geheugen gelezen maar overgeslagen; de chunk erna blijft leesbaar.
    #[test]
    fn read_wav_markers_slaat_te_grote_chunk_over() {
        let mut groot = smpl_body(60);
        groot.resize(2 << 20, 0);
        let mut extra = chunk(b"smpl", &groot);
        extra.extend_from_slice(&chunk(b"cue ", &cue_body(3)));
        let path = schrijf_wav_met_chunks("te_groot", &extra);
        let m = read_wav_markers(&path).expect("markers");
        let _ = std::fs::remove_file(&path);
        assert_eq!(m.unity_note, None, "te grote smpl-chunk moet overgeslagen worden");
        assert!(m.loops.is_empty());
        assert_eq!(m.cue_frame, Some(3), "chunk na de overgeslagen chunk moet gelezen worden");
        assert_eq!(m.frames, 4);
    }

    /// A5: een grootte in de kop die ver voorbij het bestand reikt (corrupt)
    /// geeft geen reusachtige allocatie en geen paniek; wat ervoor staat blijft.
    #[test]
    fn read_wav_markers_corrupte_grootte_geeft_geen_paniek() {
        let mut extra = Vec::new();
        extra.extend_from_slice(b"smpl");
        extra.extend_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
        let path = schrijf_wav_met_chunks("corrupt", &extra);
        let m = read_wav_markers(&path).expect("markers");
        let _ = std::fs::remove_file(&path);
        assert_eq!(m.unity_note, None);
        assert_eq!(m.frames, 4);
    }

    /// A5: smpl- en cue-chunks met oneven grootte hebben een padding-byte;
    /// die moet overgeslagen worden, anders wijst de volgende kop scheef.
    #[test]
    fn read_wav_markers_oneven_chunks_blijven_uitgelijnd() {
        let mut cue_oneven = cue_body(1);
        cue_oneven.push(0xBB); // 29 bytes
        let mut smpl_oneven = smpl_body(60);
        smpl_oneven.push(0xAA); // 61 bytes
        let mut extra = chunk(b"cue ", &cue_oneven);
        extra.extend_from_slice(&chunk(b"smpl", &smpl_oneven));
        extra.extend_from_slice(&chunk(b"cue ", &cue_body(3)));
        let path = schrijf_wav_met_chunks("oneven", &extra);
        let m = read_wav_markers(&path).expect("markers");
        let _ = std::fs::remove_file(&path);
        assert_eq!(m.unity_note, Some(60), "smpl na een oneven cue-chunk");
        assert_eq!(m.loops.len(), 1);
        assert_eq!(m.cue_frame, Some(3), "cue na een oneven smpl-chunk");
    }

    /// De preload-buffer draagt dezelfde smpl-metadata.
    #[test]
    fn preload_buffer_carries_smpl_pitch() {
        let path = write_test_wav("preload", Some((48, 0x4000_0000)));
        let buf = load_wav_preload_segment(&path, 64, PreloadSegment::Full).expect("preload");
        let _ = std::fs::remove_file(&path);
        assert_eq!(buf.smpl_unity_note, Some(48));
        assert!((buf.smpl_pitch_fraction_cents.unwrap() - 25.0).abs() < 0.01);
    }
}

#[cfg(test)]
mod stereo_tests {
    use super::*;

    /// Mono blijft bit-exact dezelfde Vec (geen kopie/rekenwerk).
    #[test]
    fn split_mono_is_identity() {
        let v = vec![0.1f32, -0.2, 0.3];
        let (l, r) = split_channels(v.clone(), 1);
        assert_eq!(l, v);
        assert!(r.is_none());
    }

    /// Stereo wordt planair L/R met gelijke lengte; de smpl-looppunten blijven
    /// in frames (worden niet aangeraakt).
    #[test]
    fn split_stereo_planar() {
        set_stereo_loading(true);
        let inter = vec![1.0f32, -1.0, 2.0, -2.0, 3.0, -3.0];
        let (l, r) = split_channels(inter, 2);
        assert_eq!(l, vec![1.0, 2.0, 3.0]);
        assert_eq!(r, Some(vec![-1.0, -2.0, -3.0]));
    }

    /// Met stereo-laden uit: de oude (L+R)/2-mix. (Eigen helper i.p.v. de
    /// globale schakelaar, zodat parallelle tests elkaar niet storen.)
    #[test]
    fn downmix_matches_old_formula() {
        let inter = vec![1.0f32, 0.0, 0.5, 0.5];
        let mixed: Vec<f32> = inter.chunks(2).map(|c| (c[0] + c.get(1).unwrap_or(&0.0)) * 0.5).collect();
        assert_eq!(mixed, vec![0.5, 0.5]);
    }

    /// Stereo-resample: beide vlakken krijgen dezelfde delay-compensatie —
    /// een impuls in L op p en in R op q landen op p·ratio en q·ratio.
    #[test]
    fn resample_stereo_keeps_planes_aligned() {
        let (sr_in, sr_out) = (44100u32, 48000u32);
        let n = 44100usize;
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        let (p, q) = (10_000usize, 20_000usize);
        l[p] = 1.0;
        r[q] = 1.0;
        let sd = SampleData { data: l.into(), right: Some(r.into()), sample_rate: sr_in, channels: 2, loop_start: None, loop_end: None };
        let out = resample(&sd, sr_out).expect("resample");
        let ratio = sr_out as f64 / sr_in as f64;
        let argmax = |v: &[f32]| v.iter().enumerate().fold((0usize, 0.0f32), |a, (i, &x)| if x.abs() > a.1 { (i, x.abs()) } else { a }).0;
        let rd = out.right.as_ref().expect("rechtervlak").naar_f32();
        assert_eq!(out.data.len(), rd.len());
        assert!((argmax(&out.data.naar_f32()) as f64 - p as f64 * ratio).abs() <= 2.0);
        assert!((argmax(&rd) as f64 - q as f64 * ratio).abs() <= 2.0);
    }

    /// bytes() telt beide vlakken.
    #[test]
    fn bytes_counts_both_planes() {
        let sd = SampleData { data: vec![0.0; 10].into(), right: Some(vec![0.0; 10].into()), sample_rate: 48000, channels: 2, loop_start: None, loop_end: None };
        assert_eq!(sd.bytes(), 20 * 4);
        assert_eq!(sd.frames(), 10);
    }
}

#[cfg(test)]
mod loop_opt_tests {
    use super::*;

    fn seam_mismatch(sd: &SampleData) -> f32 {
        let ls = sd.loop_start.unwrap() as usize;
        let le = sd.loop_end.unwrap() as usize;
        let win = 128;
        let mut ssd = 0.0f32;
        for k in 0..win {
            let d = sd.data.at(ls + k) - sd.data.at(le + k);
            ssd += d * d;
        }
        ssd
    }

    #[test]
    fn resample_compenseert_fft_delay() {
        // Impuls op een bekende positie: na resamplen 44100→48000 moet de piek
        // (vrijwel) exact op positie×ratio liggen. Zonder delay-compensatie lag
        // hij honderden samples later — dat gaf een positiesprong (tik) bij de
        // preload→full-upgrade en extra aanslagvertraging bij 44.1k-sets.
        let sr_in = 44100u32;
        let sr_out = 48000u32;
        let n = 44100usize;
        let mut data = vec![0.0f32; n];
        let impulse_pos = 10_000usize;
        data[impulse_pos] = 1.0;
        let sd = SampleData { data: data.into(), right: None, sample_rate: sr_in, channels: 1, loop_start: None, loop_end: None };
        let out = resample(&sd, sr_out).expect("resample");

        let ratio = sr_out as f64 / sr_in as f64;
        let expected = (impulse_pos as f64 * ratio) as i64;
        let peak_pos = out.data.naar_f32().iter().enumerate()
            .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
            .map(|(i, _)| i as i64)
            .unwrap();
        let err = (peak_pos - expected).abs();
        assert!(err <= 4, "resample-piek verschoven met {} samples (verwacht ≤4)", err);

        let expected_len = (n as f64 * ratio).round() as i64;
        assert!((out.data.len() as i64 - expected_len).abs() <= 2,
                "resample-lengte {} wijkt af van verwacht {}", out.data.len(), expected_len);
    }

    #[test]
    fn optimize_snaps_loop_end_to_phase_match() {
        // A pure sine with period 200 samples. Phase-matched loop ends sit at
        // ls + k*200. We author a loop end ~0.45 period off → a bad (clicky) seam.
        let period = 200.0f32;
        let n = 8000usize;
        let data: Vec<f32> = (0..n)
            .map(|i| (i as f32 / period * std::f32::consts::TAU).sin())
            .collect();
        let ls = 1000usize;
        let le_authored = 5000 + 90; // 90 samples ≈ 0.45 period off a true match at 5000
        let mut sd = SampleData {
            data: data.into(),
            right: None,
            sample_rate: 48000,
            channels: 1,
            loop_start: Some(ls as u64),
            loop_end: Some(le_authored as u64),
        };

        let before = seam_mismatch(&sd);
        optimize_loop_points(&mut sd);
        let after = seam_mismatch(&sd);

        assert!(
            after < before * 0.25,
            "loop optimization should sharply reduce seam mismatch: before={} after={}",
            before,
            after
        );
    }
}

#[cfg(test)]
mod harm_shelf_tests {
    use super::HarmShelf;
    use std::f32::consts::PI;

    fn sinus(freq: f32, sr: u32, n: usize) -> Vec<f32> {
        (0..n).map(|i| (2.0 * PI * freq * i as f32 / sr as f32).sin()).collect()
    }
    fn rms(x: &[f32]) -> f32 {
        // Tweede helft, zodat de inschakel-transient van het filter niet meetelt.
        let h = &x[x.len() / 2..];
        (h.iter().map(|v| v * v).sum::<f32>() / h.len() as f32).sqrt()
    }
    fn db(a: f32, b: f32) -> f32 { 20.0 * (a / b).log10() }

    #[test]
    fn high_shelf_tilt_boventonen_niet_de_grondtoon() {
        let sr = 48_000;
        // Hoek op 1000 Hz, +12 dB. Laag (300 Hz) blijft, hoog (4000 Hz) +~12 dB.
        let shelf = HarmShelf { corner_hz: 1000.0, gain_db: 12.0 };
        for (freq, verwacht, tol) in [(300.0, 0.0, 1.0), (4000.0, 12.0, 1.5)] {
            let droog = sinus(freq, sr, 24_000);
            let mut nat = droog.clone();
            shelf.apply(&mut nat, None, sr);
            let gemeten = db(rms(&nat), rms(&droog));
            assert!((gemeten - verwacht).abs() < tol, "{freq} Hz: {gemeten:.1} dB, verwacht {verwacht}");
        }
    }

    #[test]
    fn nul_db_is_identiek() {
        let mut x = sinus(2000.0, 48_000, 2000);
        let ref_ = x.clone();
        HarmShelf { corner_hz: 1000.0, gain_db: 0.0 }.apply(&mut x, None, 48_000);
        assert_eq!(x, ref_);
    }

    #[test]
    fn negatieve_shelf_dempt_hoog() {
        let sr = 48_000;
        let shelf = HarmShelf { corner_hz: 1000.0, gain_db: -10.0 };
        let droog = sinus(5000.0, sr, 24_000);
        let mut nat = droog.clone();
        shelf.apply(&mut nat, None, sr);
        assert!(db(rms(&nat), rms(&droog)) < -7.0);
    }

    #[test]
    fn stereo_filtert_beide_kanalen() {
        let sr = 48_000;
        let shelf = HarmShelf { corner_hz: 1000.0, gain_db: 12.0 };
        let l0 = sinus(4000.0, sr, 24_000);
        let mut l = l0.clone();
        let mut r = l0.clone();
        shelf.apply(&mut l, Some(&mut r), sr);
        assert_eq!(l, r, "beide kanalen hetzelfde gefilterd");
        assert!(db(rms(&l), rms(&l0)) > 9.0);
    }
}

#[cfg(test)]
mod verleng_tests {
    use super::*;
    use hound::SampleFormat::{Float, Int};

    /// Vier seconden signaal met een stille aanloop, zodat ook de onset-trim meedoet.
    fn schrijf(naam: &str, kanalen: u16, bits: u16, formaat: hound::SampleFormat) -> std::path::PathBuf {
        let pad = std::env::temp_dir().join(format!("jm_verleng_{}_{}.wav", std::process::id(), naam));
        let spec = hound::WavSpec { channels: kanalen, sample_rate: 44100, bits_per_sample: bits, sample_format: formaat };
        let mut w = hound::WavWriter::create(&pad, spec).unwrap();
        for i in 0..44100 * 4u32 {
            for k in 0..kanalen {
                let v = if i < 500 { 0.0 } else { ((i as f64) * (0.031 + 0.007 * k as f64)).sin() * 0.4 };
                match formaat {
                    Float => w.write_sample(v as f32).unwrap(),
                    Int => w.write_sample((v * ((1i64 << (bits - 1)) - 1) as f64) as i32).unwrap(),
                }
            }
        }
        w.finalize().unwrap();
        pad
    }

    fn bits(m: &crate::Monsters) -> Vec<u32> { m.naar_f32().iter().map(|x| x.to_bits()).collect() }

    /// De verlengde startbuffer is bit voor bit de buffer die je krijgt door meteen langer te laden.
    #[test]
    fn verlengd_is_gelijk_aan_langer_geladen() {
        set_stereo_loading(true);
        for (naam, k, b, f) in [("m16", 1, 16, Int), ("s16", 2, 16, Int), ("s24", 2, 24, Int), ("s32", 2, 32, Int), ("s32f", 2, 32, Float)] {
            let pad = schrijf(naam, k, b, f);
            let uitklank = PreloadSegment::Release { cue_override: Some(30_000), require_cue: false };
            for segment in [PreloadSegment::Full, uitklank] {
                for compact in [false, true] {
                    let mut kort = load_wav_preload_segment_ms(&pad, 500, segment).unwrap();
                    let lang = load_wav_preload_segment_ms(&pad, 1500, segment).unwrap();
                    if compact {
                        let r = kort.attack_right.as_mut();
                        crate::Monsters::compacteer_paar_tot(&mut kort.attack_data, r, crate::monsters::Soort::I24);
                    }
                    let nieuw = verleng_preload(&kort, 1000).unwrap_or_else(|e| panic!("{naam}: {e}"));
                    assert!(nieuw.attack_data.len() > kort.attack_data.len(), "{naam}");
                    assert_eq!(bits(&nieuw.attack_data), bits(&lang.attack_data), "{naam}");
                    assert_eq!(nieuw.attack_right.as_ref().map(bits), lang.attack_right.as_ref().map(bits), "{naam}");
                    assert_eq!((nieuw.trim_start, nieuw.total_samples), (lang.trim_start, lang.total_samples));
                }
            }
            std::fs::remove_file(pad).ok();
        }
    }

    /// Niet verder dan het einde van de opname; daarna valt er niets meer te verlengen.
    #[test]
    fn stopt_bij_het_einde() {
        let pad = schrijf("einde", 1, 16, Int);
        let kort = load_wav_preload_segment_ms(&pad, 3500, PreloadSegment::Full).unwrap();
        let heel = verleng_preload(&kort, 1000).unwrap();
        assert_eq!(heel.attack_data.len(), heel.total_samples);
        assert!(verleng_preload(&heel, 1000).is_err());
        std::fs::remove_file(pad).ok();
    }

    /// Een bewerkte buffer past niet op het bestand: weigeren, nooit een naad maken.
    #[test]
    fn weigert_wat_niet_aansluit() {
        let pad = schrijf("anders", 1, 16, Int);
        let mut kort = load_wav_preload_segment_ms(&pad, 500, PreloadSegment::Full).unwrap();
        for v in kort.attack_data.f32_mut().iter_mut() { *v *= 0.9; }
        assert!(verleng_preload(&kort, 1000).is_err());
        std::fs::remove_file(pad).ok();
    }
}
