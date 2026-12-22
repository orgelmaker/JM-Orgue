//! Drukken van een bronwindnetwerk per rekentik gezamenlijk oplossen (impliciet). Een kamer van enkele liters kan zo
//! kilo's lucht per seconde doorlaten zonder dat de rekenstap instabiel wordt; de gewone, per knoop begrensde stap
//! knijpt zulke stromen af. Alleen voor gecomprimeerde bronnen. De volgorde en alle plaatsen in de driehoeksmatrix
//! liggen vast bij het laden; in de audio-callback is er alleen geïndexeerd rekenwerk.
use super::*;

const GEEN: usize = usize::MAX;
/// Keer per tik dat stroomweerstand en balgaanslag bijgesteld worden.
const RONDEN: usize = 3;
/// Onder dit drukverschil (Pa) is de stroom lineair; een wortel heeft bij nul een oneindige helling.
const MIN_VERSCHIL: f64 = 2.0;

#[derive(Debug, Clone, Default)]
pub struct ImplicietNet {
    /// Rij → knoop, in eliminatievolgorde.
    knopen: Vec<usize>,
    /// (verbinding, rij van, rij naar, plaats van de gedeelde cel); GEEN aan de kant van een vaste druk.
    links: Vec<(usize, usize, usize, usize)>,
    /// Per kolom de cellen onder de diagonaal, als bereik in `rijen`; cel e staat op plaats n + e.
    kolommen: Vec<(usize, usize)>,
    rijen: Vec<usize>,
    /// Per kolom de bijwerkingen (doel, a, b), als bereik in `bijwerk`.
    stappen: Vec<(usize, usize)>,
    bijwerk: Vec<(usize, usize, usize)>,
    /// (rij, knoop) van elke balg.
    balgen: Vec<(usize, usize)>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct ImplicietWerk {
    cellen: Vec<f64>,
    rechts: Vec<f64>,
    druk: Vec<f64>,
    aanslag: Vec<Option<f64>>,
}

impl ImplicietNet {
    pub(super) fn bouw(plan: &ProjectWindPlan) -> Option<Self> {
        let mee: Vec<usize> = (0..plan.nodes.len()).filter(|&i| plan.nodes[i].implicit && !plan.nodes[i].infinite).collect();
        if mee.is_empty() {
            return None;
        }
        let mut buren: HashMap<usize, HashSet<usize>> = mee.iter().map(|&i| (i, HashSet::new())).collect();
        for link in &plan.links {
            if buren.contains_key(&link.from) && buren.contains_key(&link.to) {
                buren.get_mut(&link.from)?.insert(link.to);
                buren.get_mut(&link.to)?.insert(link.from);
            }
        }
        // Steeds de knoop met de minste buren eerst: weinig extra cellen, want windwerk is bijna een boom.
        let (mut knopen, mut onder) = (Vec::new(), Vec::new());
        while let Some(&knoop) = buren.iter().min_by_key(|(knoop, b)| (b.len(), **knoop)).map(|(knoop, _)| knoop) {
            let zijn = buren.remove(&knoop)?;
            for &a in &zijn {
                let b = buren.get_mut(&a)?;
                b.remove(&knoop);
                b.extend(zijn.iter().copied().filter(|&c| c != a));
            }
            knopen.push(knoop);
            onder.push(zijn);
        }
        let n = knopen.len();
        let rij: HashMap<usize, usize> = knopen.iter().enumerate().map(|(r, &k)| (k, r)).collect();
        let mut net = Self { knopen, ..Default::default() };
        let mut cel = HashMap::new();
        for (kolom, zijn) in onder.iter().enumerate() {
            let begin = net.rijen.len();
            let mut r: Vec<usize> = zijn.iter().map(|k| rij[k]).collect();
            r.sort_unstable();
            for rij in r {
                cel.insert((rij, kolom), n + net.rijen.len());
                net.rijen.push(rij);
            }
            net.kolommen.push((begin, net.rijen.len()));
        }
        for &(begin, eind) in &net.kolommen {
            let start = net.bijwerk.len();
            for a in begin..eind {
                for b in begin..=a {
                    let (ra, rb) = (net.rijen[a], net.rijen[b]);
                    net.bijwerk.push((if ra == rb { ra } else { cel[&(ra, rb)] }, n + a, n + b));
                }
            }
            net.stappen.push((start, net.bijwerk.len()));
        }
        for (i, link) in plan.links.iter().enumerate() {
            let (a, b) = (rij.get(&link.from).copied().unwrap_or(GEEN), rij.get(&link.to).copied().unwrap_or(GEEN));
            if a != GEEN || b != GEEN {
                let plaats = if a != GEEN && b != GEEN { cel[&(a.max(b), a.min(b))] } else { GEEN };
                net.links.push((i, a, b, plaats));
            }
        }
        net.balgen = net.knopen.iter().enumerate().filter(|(_, &k)| plan.nodes[k].mechanical.is_some()).map(|(r, &k)| (r, k)).collect();
        Some(net)
    }

    pub(super) fn werk(&self, knopen: usize) -> ImplicietWerk {
        ImplicietWerk {
            cellen: vec![0.0; self.knopen.len() + self.rijen.len()],
            rechts: vec![0.0; self.knopen.len()],
            druk: vec![0.0; knopen],
            aanslag: vec![None; self.balgen.len()],
        }
    }
}

impl ProjectWindRuntime {
    /// Eén rekentik voor de impliciete knopen. Lost C·dp/dt = som van de stromen − verbruik op, met de balgplank erin.
    pub(super) fn integreer_impliciet(&mut self) {
        let plan = self.plan.clone();
        let Some(net) = &plan.implicit else { return };
        let (dt, n) = (self.dt, net.knopen.len());
        let snelheid = |b: &ProjectBellows, oud: f64, druk: f64, rust: f64| {
            (b.effective_mass_kg * oud + dt * b.volume_area_m2 * (druk - rust)) / (b.effective_mass_kg + dt * b.damping_n_s_per_m)
        };
        let mut werk = std::mem::take(&mut self.impliciet);
        werk.druk.copy_from_slice(&self.pressure);
        // Een plank die al tegen zijn aanslag gedrukt wordt begint vast; anders gaat er een ronde verloren aan dat ontdekken.
        for (&(_, k), aanslag) in net.balgen.iter().zip(&mut werk.aanslag) {
            *aanslag = plan.nodes[k].mechanical.as_ref().and_then(|b| {
                let (stand, over) = (self.bellows_positions[k], self.pressure[k] - b.load_pa);
                (stand >= b.maximum_extension_m && over >= 0.0 || stand <= 0.0 && over <= 0.0).then_some(0.0)
            });
        }
        for _ in 0..RONDEN {
            werk.cellen.fill(0.0);
            for (r, &k) in net.knopen.iter().enumerate() {
                let knoop = &plan.nodes[k];
                let volume = knoop.volume_m3 + knoop.mechanical.as_ref().map_or(0.0, |b| b.volume_area_m2 * self.bellows_positions[k]);
                let c = AIR_DENSITY * volume / AIR_BULK_PA / dt;
                werk.cellen[r] = c + self.demand[k] / (knoop.nominal_pa.max(MIN_VERSCHIL) * werk.druk[k].max(MIN_VERSCHIL)).sqrt();
                werk.rechts[r] = c * self.pressure[k];
            }
            for (&(r, k), aanslag) in net.balgen.iter().zip(&werk.aanslag) {
                let Some(b) = &plan.nodes[k].mechanical else { continue };
                let lucht = AIR_DENSITY * b.volume_area_m2;
                match aanslag {
                    Some(v) => werk.rechts[r] -= lucht * v,
                    None => {
                        werk.cellen[r] += lucht * dt * b.volume_area_m2 / (b.effective_mass_kg + dt * b.damping_n_s_per_m);
                        werk.rechts[r] -= lucht * snelheid(b, self.bellows_velocities[k], 0.0, b.load_pa);
                    }
                }
            }
            for &(i, a, b, plaats) in &net.links {
                let link = &plan.links[i];
                let (pa, pb) = (werk.druk[link.from], werk.druk[link.to]);
                let g = f64::from(self.valve_opening(i)) * link.kg_s_per_sqrt_pa / (pa - pb).abs().max(MIN_VERSCHIL).sqrt();
                if a != GEEN { werk.cellen[a] += g; } else { werk.rechts[b] += g * pa; }
                if b != GEEN { werk.cellen[b] += g; } else { werk.rechts[a] += g * pb; }
                if plaats != GEEN { werk.cellen[plaats] -= g; }
            }
            for kolom in 0..n {
                let (begin, eind) = net.kolommen[kolom];
                let deel = 1.0 / werk.cellen[kolom];
                let (van, tot) = net.stappen[kolom];
                for &(doel, a, b) in &net.bijwerk[van..tot] {
                    werk.cellen[doel] -= werk.cellen[a] * werk.cellen[b] * deel;
                }
                for e in begin..eind {
                    werk.rechts[net.rijen[e]] -= werk.cellen[n + e] * deel * werk.rechts[kolom];
                }
            }
            for kolom in (0..n).rev() {
                let (begin, eind) = net.kolommen[kolom];
                let som: f64 = (begin..eind).map(|e| werk.cellen[n + e] * werk.rechts[net.rijen[e]]).sum();
                werk.rechts[kolom] = (werk.rechts[kolom] - som) / werk.cellen[kolom];
            }
            for (r, &k) in net.knopen.iter().enumerate() {
                werk.druk[k] = werk.rechts[r].max(0.0);
            }
            for (&(_, k), aanslag) in net.balgen.iter().zip(&mut werk.aanslag) {
                let Some(b) = &plan.nodes[k].mechanical else { continue };
                if aanslag.is_none() {
                    let stand = self.bellows_positions[k];
                    let nieuw = stand + dt * snelheid(b, self.bellows_velocities[k], werk.druk[k], b.load_pa);
                    if !(0.0..=b.maximum_extension_m).contains(&nieuw) {
                        *aanslag = Some((nieuw.clamp(0.0, b.maximum_extension_m) - stand) / dt);
                    }
                }
            }
        }
        for (&(_, k), aanslag) in net.balgen.iter().zip(&werk.aanslag) {
            let Some(b) = &plan.nodes[k].mechanical else { continue };
            let v = aanslag.unwrap_or_else(|| snelheid(b, self.bellows_velocities[k], werk.druk[k], b.load_pa));
            self.bellows_positions[k] = (self.bellows_positions[k] + dt * v).clamp(0.0, b.maximum_extension_m);
            self.bellows_velocities[k] = if aanslag.is_some() { 0.0 } else { v };
            self.bellows_extensions[k] = self.bellows_positions[k] / b.maximum_extension_m;
        }
        for &(i, ..) in &net.links {
            let link = &plan.links[i];
            let verschil = werk.druk[link.from] - werk.druk[link.to];
            self.link_flows[i] = f64::from(self.valve_opening(i)) * link.kg_s_per_sqrt_pa * verschil / verschil.abs().max(MIN_VERSCHIL).sqrt();
        }
        for &k in &net.knopen {
            self.pressure[k] = werk.druk[k];
        }
        self.impliciet = werk;
    }
}
