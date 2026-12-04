//! Pizzicatokoppel: de gekoppelde pijp krijgt één korte aanslag en wordt daarna vanzelf losgelaten.
//!
//! De audio-thread houdt per lopende puls bij wanneer hij afloopt. De tabel heeft een vaste grootte en
//! wordt één keer aangemaakt: in de callback komen er geen geheugenaanvragen, locks of logregels bij.
//! Elke puls telt precies één keer mee in de aanslagtelling van zijn pijp en geeft precies dat ene
//! aandeel weer vrij, aan het einde van de puls of eerder als de toets wordt losgelaten. Een direct
//! gespeelde toets op dezelfde pijp blijft daardoor gewoon klinken.

/// Aantal pulsen dat tegelijk kan lopen. Tien vingers op een werk met twintig registers past ruim.
pub(crate) const PULS_VAKKEN: usize = 512;

/// Kortste en langste puls die de bediening toelaat, en de beginwaarde.
pub(crate) const PULS_MS_MIN: u16 = 50;
pub(crate) const PULS_MS_MAX: u16 = 250;
pub(crate) const PULS_MS_STANDAARD: u16 = 100;

/// Sleutel van de fysieke toets die de puls heeft gestart (kanaal en noot), zodat loslaten van die
/// toets precies zijn eigen pulsen beëindigt.
pub(crate) fn toetssleutel(kanaal: u8, noot: u8) -> u16 {
    ((kanaal as u16) << 7) | (noot as u16 & 0x7f)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Puls {
    pub stop_id: u32,
    pub pipe_num: u32,
    pub verschuiving: i8,
    toets: u16,
    rest: u32,
}

const LEEG: Puls = Puls { stop_id: 0, pipe_num: 0, verschuiving: 0, toets: 0, rest: 0 };

pub(crate) struct PulsTabel {
    vak: [Puls; PULS_VAKKEN],
    n: usize,
}

impl PulsTabel {
    pub(crate) fn nieuw() -> Self {
        Self { vak: [LEEG; PULS_VAKKEN], n: 0 }
    }

    /// Is er nog plaats? Vraag dit vóór de aanslag: een puls zonder vak zou nooit meer loslaten.
    pub(crate) fn heeft_plaats(&self) -> bool {
        self.n < PULS_VAKKEN
    }

    /// Legt een zojuist gestarte puls vast. `frames` is de duur in frames (minstens 1).
    pub(crate) fn voeg_toe(&mut self, stop_id: u32, pipe_num: u32, verschuiving: i8, toets: u16, frames: u32) -> bool {
        if self.n >= PULS_VAKKEN {
            return false;
        }
        self.vak[self.n] = Puls { stop_id, pipe_num, verschuiving, toets, rest: frames.max(1) };
        self.n += 1;
        true
    }

    /// Er zijn `frames` frames weergegeven.
    pub(crate) fn tik(&mut self, frames: u32) {
        for p in &mut self.vak[..self.n] {
            p.rest = p.rest.saturating_sub(frames);
        }
    }

    /// De toets is losgelaten: zijn pulsen lopen meteen af.
    pub(crate) fn los(&mut self, toets: u16) {
        for p in &mut self.vak[..self.n] {
            if p.toets == toets {
                p.rest = 0;
            }
        }
    }

    /// Geeft één afgelopen puls terug en haalt hem uit de tabel.
    pub(crate) fn neem_vervallen(&mut self) -> Option<Puls> {
        let i = self.vak[..self.n].iter().position(|p| p.rest == 0)?;
        let p = self.vak[i];
        self.n -= 1;
        self.vak[i] = self.vak[self.n];
        Some(p)
    }

    /// Alles weg zonder los te laten (paniek, orgelwissel: de stemmen zijn al stil).
    pub(crate) fn wis(&mut self) {
        self.n = 0;
    }

    /// De pulsen van één register weg (het register is weggetrokken en al losgelaten).
    pub(crate) fn wis_stop(&mut self, stop_id: u32) {
        let mut i = 0;
        while i < self.n {
            if self.vak[i].stop_id == stop_id {
                self.n -= 1;
                self.vak[i] = self.vak[self.n];
            } else {
                i += 1;
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn aantal(&self) -> usize {
        self.n
    }
}

/// Pulsduur in frames bij deze bemonsteringsfrequentie.
pub(crate) fn puls_frames(puls_ms: u16, sample_rate: u32) -> u32 {
    let ms = puls_ms.clamp(PULS_MS_MIN, PULS_MS_MAX) as u64;
    ((ms * sample_rate as u64) / 1000).max(1) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puls_loopt_af_na_zijn_duur_en_niet_eerder() {
        let mut t = PulsTabel::nieuw();
        assert!(t.voeg_toe(7, 36, 0, toetssleutel(0, 60), puls_frames(100, 48_000)));
        t.tik(4_799);
        assert!(t.neem_vervallen().is_none(), "nog één frame te gaan");
        t.tik(1);
        let p = t.neem_vervallen().expect("afgelopen");
        assert_eq!((p.stop_id, p.pipe_num, p.verschuiving), (7, 36, 0));
        assert!(t.neem_vervallen().is_none(), "elke puls geeft precies één keer vrij");
        assert_eq!(t.aantal(), 0);
    }

    #[test]
    fn loslaten_beëindigt_alleen_de_pulsen_van_die_toets() {
        let mut t = PulsTabel::nieuw();
        t.voeg_toe(1, 10, 0, toetssleutel(0, 60), 4_800);
        t.voeg_toe(2, 10, 0, toetssleutel(0, 60), 4_800);
        t.voeg_toe(1, 14, 0, toetssleutel(0, 64), 4_800);
        t.los(toetssleutel(0, 60));
        let mut vrij = vec![t.neem_vervallen().unwrap().stop_id, t.neem_vervallen().unwrap().stop_id];
        vrij.sort_unstable();
        assert_eq!(vrij, vec![1, 2]);
        assert!(t.neem_vervallen().is_none(), "de andere toets loopt door");
        assert_eq!(t.aantal(), 1);
    }

    #[test]
    fn nieuwe_aanslag_op_dezelfde_pijp_heeft_een_eigen_einde() {
        let mut t = PulsTabel::nieuw();
        t.voeg_toe(1, 10, 0, toetssleutel(1, 36), 1_000);
        t.tik(600);
        t.voeg_toe(1, 10, 0, toetssleutel(1, 36), 1_000);
        t.tik(400);
        assert!(t.neem_vervallen().is_some(), "de eerste puls loopt af");
        assert!(t.neem_vervallen().is_none(), "de tweede heeft nog 600 frames");
        t.tik(600);
        assert!(t.neem_vervallen().is_some());
    }

    #[test]
    fn wissen_laat_niets_achter() {
        let mut t = PulsTabel::nieuw();
        t.voeg_toe(1, 10, 0, 1, 10);
        t.voeg_toe(2, 11, 0, 2, 10);
        t.voeg_toe(1, 12, 0, 3, 10);
        t.wis_stop(1);
        assert_eq!(t.aantal(), 1);
        t.tik(10);
        assert_eq!(t.neem_vervallen().unwrap().stop_id, 2);
        t.voeg_toe(3, 1, 0, 1, 10);
        t.wis();
        t.tik(100);
        assert!(t.neem_vervallen().is_none(), "na paniek of orgelwissel komt er geen late vrijgave");
    }

    #[test]
    fn volle_tabel_weigert_en_pulsduur_blijft_binnen_de_grenzen() {
        let mut t = PulsTabel::nieuw();
        for i in 0..PULS_VAKKEN as u32 {
            assert!(t.heeft_plaats());
            assert!(t.voeg_toe(1, i, 0, 0, 5));
        }
        assert!(!t.heeft_plaats());
        assert!(!t.voeg_toe(1, 9_999, 0, 0, 5));
        assert_eq!(puls_frames(10, 48_000), 2_400, "korter dan 50 ms wordt 50 ms");
        assert_eq!(puls_frames(900, 44_100), 11_025, "langer dan 250 ms wordt 250 ms");
    }
}
