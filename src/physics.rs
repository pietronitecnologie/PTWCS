//! Layer fisico: simulazione di componenti e materiali per il collaudo virtuale.
//!
//! Il layout disegnato per lo SCADA (le viste) diventa il modello: ogni componente
//! può avere una sezione `physics` (nastro, fotocellula, scanner, deviatore, sorgente,
//! pozzo, fermo). Il PLC (PLCSIM Advanced o reale) comanda gli attuatori scrivendo i
//! tag (marcia nastro, posizione deviatore…); il motore fisico fa muovere i materiali e
//! restituisce i sensori (fotocellule, letture barcode, finecorsa, velocità) scrivendo
//! i tag "sensore", che nel PLC finiscono negli ingressi simulati.
//!
//! Modello cinematico 1D: ogni nastro è un percorso lungo il suo asse; le unità di
//! carico hanno posizione e lunghezza, si accumulano senza sovrapporsi e passano al
//! componente successivo (nastro, deviatore, pozzo) quando questo può accettarle.

mod crane;
mod fluids;
mod mech;

use crate::app::{AppState, Event};
use crate::config::{Config, Material, PhysicsCfg, Protocol};
use crate::tagdb::TagDb;
use crate::value::Value;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde::{Deserialize, Serialize};
use serde_json::{Value as J, json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const EPS: f64 = 1e-6;

// ------------------------------------------------------------------ definizione (JSON nella vista)

/// Proprietà fisiche di un componente (campo `physics` del componente nella vista).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct PhysDef {
    /// conveyor | photocell | scanner | diverter | source | sink | stopper
    pub kind: String,
    // --- nastro
    pub length_m: Option<f64>,
    /// Velocità massima (m/s).
    pub speed: Option<f64>,
    /// Accelerazione e decelerazione (m/s²).
    pub accel: Option<f64>,
    pub decel: Option<f64>,
    /// Attuatore: marcia (bool).
    pub run: String,
    /// Attuatore opzionale: setpoint di velocità; `sp_max` = valore che vale la velocità massima.
    pub speed_sp: String,
    pub sp_max: Option<f64>,
    /// Sensore opzionale: velocità reale × `fb_scale`.
    pub speed_fb: String,
    pub fb_scale: Option<f64>,
    /// Componente successivo (id nella stessa vista): nastro, deviatore o pozzo.
    pub next: String,
    /// Le unità escono dall'impianto alla fine del nastro.
    pub sink: bool,
    /// Distanza minima tra le unità in accumulo (m).
    pub gap_m: Option<f64>,
    // --- sensori e componenti montati su un nastro
    /// Nastro su cui è montato (vuoto = il più vicino nel disegno).
    pub on: String,
    /// Posizione lungo il nastro (m dall'inizio; vuoto = dal disegno).
    pub at_m: Option<f64>,
    /// Fotocellula: tag del segnale; `invert` = contatto NC (true a fotocellula libera).
    pub tag: String,
    pub invert: bool,
    // --- scanner
    pub code_tag: String,
    pub count_tag: String,
    pub weight_tag: String,
    pub weight_scale: Option<f64>,
    pub noread_pct: f64,
    pub noread_text: Option<String>,
    // --- deviatore
    pub position: String,
    pub outputs: Vec<PhysOut>,
    pub switch_s: Option<f64>,
    pub fb_tag: String,
    // --- sorgente
    pub interval_min: Option<f64>,
    pub interval_max: Option<f64>,
    /// Materiali generati (nomi separati da virgola; vuoto = tutti).
    pub materials: String,
    /// Barcode: elenco separato da virgole, oppure modello con `{n}` / `{n:6}` (contatore).
    pub barcodes: String,
    pub enable: String,
    pub max_items: Option<u64>,
    // --- fermo / attuatore lineare
    pub cmd: String,
    pub time_s: Option<f64>,
    pub fb_ext: String,
    pub fb_ret: String,
    // --- fluidi (vedi physics/fluids.rs)
    /// Serbatoio: volume (m³), altezza utile (m), quota del fondo (m).
    pub volume_m3: Option<f64>,
    pub height_m: Option<f64>,
    pub elevation_m: Option<f64>,
    /// Sensori del serbatoio: livello (valore a serbatoio pieno = `level_max`, default 100 = %),
    /// temperatura (°C), pressione sul fondo (bar).
    pub level_tag: String,
    pub level_max: Option<f64>,
    pub temp_tag: String,
    pub pressure_tag: String,
    /// Stato iniziale: livello (% del volume) e temperatura (°C).
    pub init_level: Option<f64>,
    pub init_temp: Option<f64>,
    /// Dispersione termica verso l'ambiente (W/K).
    pub loss_w_k: Option<f64>,
    /// Alimentazione: pressione (bar) e temperatura (°C).
    pub pressure_bar: Option<f64>,
    pub temp_c: Option<f64>,
    /// Valvola: Kv (m³/h a 1 bar); con `analog` il tag `position` è l'apertura 0–100 %.
    pub kv: Option<f64>,
    pub analog: bool,
    pub fb_open: String,
    pub fb_closed: String,
    pub fb_pos: String,
    /// Pompa: prevalenza a portata nulla (m) e portata massima (m³/h); retroazione marcia.
    pub head_m: Option<f64>,
    pub q_max: Option<f64>,
    pub fb_run: String,
    /// Tubazione: da / a (serbatoio, alimentazione, scarico, giunzione), valvole e pompe in serie.
    pub from: String,
    pub to: String,
    pub elements: String,
    pub flow_tag: String,
    pub flow_scale: Option<f64>,
    /// Riscaldatore: potenza (kW), termostato locale (setpoint) con isteresi.
    pub power_kw: Option<f64>,
    pub setpoint_tag: String,
    pub hysteresis: Option<f64>,
    /// Motore / agitatore: velocità massima (es. giri/min).
    pub rpm: Option<f64>,
    // --- trasloelevatore (vedi physics/crane.rs); quote in mm, velocità in m/s, accelerazioni in m/s²
    pub cols: Option<u64>,
    pub levels: Option<u64>,
    pub pitch_x_mm: Option<f64>,
    pub pitch_y_mm: Option<f64>,
    pub x0_mm: Option<f64>,
    pub y0_mm: Option<f64>,
    pub x_max_mm: Option<f64>,
    pub y_max_mm: Option<f64>,
    pub z_reach_mm: Option<f64>,
    pub lift_mm: Option<f64>,
    pub x_target: String,
    pub y_target: String,
    pub z_target: String,
    pub x_pos: String,
    pub y_pos: String,
    pub z_pos: String,
    pub x_inpos: String,
    pub y_inpos: String,
    pub z_inpos: String,
    pub x_vmax: Option<f64>,
    pub y_vmax: Option<f64>,
    pub z_vmax: Option<f64>,
    pub x_acc: Option<f64>,
    pub y_acc: Option<f64>,
    pub z_acc: Option<f64>,
    pub load_tag: String,
    pub fault_tag: String,
    pub moving_tag: String,
    pub reset_tag: String,
    /// Occupazione delle celle tracciata dalla fisica (doppio deposito, cella vuota).
    pub track: bool,
    pub init_fill_pct: Option<f64>,
    /// Carichi trasportabili insieme (2 = traslo a doppia UdC).
    pub capacity: Option<u64>,
    /// Nastri dei P&D (colonna 0): lato 1 = ingresso, lato 2 = uscita.
    pub pd_in: String,
    pub pd_out: String,
    // --- curve: arco nel riquadro del componente (vedi ArcDef)
    pub arc: Option<ArcDef>,
    /// Rulliera a gravità: sempre in movimento, senza tag di marcia.
    pub gravity: bool,
    /// Senso di marcia invertito rispetto all'asse del simbolo.
    pub reverse: bool,
    /// Attuatore: marcia indietro (nastro reversibile) mentre il tag è vero.
    pub reverse_tag: String,
    /// Componente all'inizio del nastro che riceve le unità in marcia indietro.
    pub back: String,
    /// Immissione sul successivo a questa distanza dal suo inizio (m): infeed su un merge.
    /// Vuoto = all'inizio, oppure dal disegno se la fine del nastro tocca il fianco del successivo.
    pub join_at_m: Option<f64>,
    /// Macchina sul percorso: ogni unità sosta a metà nastro per questo tempo (s).
    pub dwell_s: Option<f64>,
    // --- trasferimento pop-up / tavola rotante / spintore
    /// Trasferimento: "divert" (sposta sul successivo laterale) o "rotate" (ruota l'unità sul posto).
    pub mode: String,
    pub transfer_s: Option<f64>,
    /// L'unità ruota insieme al trasferimento (mantiene l'orientamento rispetto al moto).
    pub turn_item: bool,
    // --- assi, cilindri, corpi, pinze (vedi physics/mech.rs)
    /// linear | rotary | xy
    pub axis: String,
    pub stroke_mm: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub dir_deg: Option<f64>,
    pub target: String,
    pub pos: String,
    pub inpos: String,
    pub pct_tag: String,
    pub vmax: Option<f64>,
    pub acc: Option<f64>,
    pub init_pos: Option<f64>,
    /// Vincolo: il componente segue il carro di questo asse (id nella stessa vista).
    pub parent: String,
    // --- strumento (misura da un componente dei fluidi)
    /// level | temp | pressure | flow | volume
    pub measure: String,
    pub scale: Option<f64>,
}

/// Arco di una curva, normalizzato sul riquadro non ruotato del componente: centro
/// (`cx`, `cy` in frazioni di larghezza e altezza), raggio della mezzeria (`r`, frazione
/// della larghezza), angolo iniziale e ampiezza in gradi (positiva = senso orario).
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ArcDef {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub a0: f64,
    pub sweep: f64,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct PhysOut {
    /// Valore del tag posizione che seleziona questa uscita.
    pub value: String,
    pub next: String,
    /// Tavola rotante: angolo del piano per questa uscita (gradi).
    pub angle: Option<f64>,
}

/// Geometria di un componente sulla vista (px).
#[derive(Debug, Clone, Default)]
struct Geo {
    x0: f64,
    y0: f64,
    ux: f64,
    uy: f64,
    w: f64,
    h: f64,
    cx: f64,
    cy: f64,
    /// Pixel per metro lungo l'asse.
    ppm: f64,
    angle: f64,
    /// Curva: centro, raggio (px), angolo iniziale e ampiezza (radianti, segno = verso).
    arc: Option<(f64, f64, f64, f64, f64)>,
}

impl Geo {
    fn from(c: &J) -> Geo {
        let n = |k: &str, d: f64| c.get(k).and_then(J::as_f64).unwrap_or(d);
        let (x, y, w, h, rot) = (n("x", 0.0), n("y", 0.0), n("w", 100.0).max(1.0), n("h", 40.0).max(1.0), n("rotation", 0.0));
        let flip = c.get("flip").and_then(J::as_bool).unwrap_or(false);
        let has_arc = c.pointer("/physics/arc").is_some_and(|a| a.is_object());
        // senso: direzione del nastro grafico, inversione fisica, specchiatura (per i tratti dritti)
        let left = (c.pointer("/props/direction").and_then(J::as_str) == Some("left"))
            ^ c.pointer("/physics/reverse").and_then(J::as_bool).unwrap_or(false)
            ^ (flip && !has_arc);
        let a = (rot + if left { 180.0 } else { 0.0 }).to_radians();
        let (ux, uy) = (a.cos(), a.sin());
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let mut g = Geo { x0: cx - ux * w / 2.0, y0: cy - uy * w / 2.0, ux, uy, w, h, cx, cy, ppm: 1.0, angle: a.to_degrees(), arc: None };
        if let Some(mut ad) = c.pointer("/physics/arc").and_then(|v| serde_json::from_value::<ArcDef>(v.clone()).ok()).filter(|a| a.r > 0.0 && a.sweep != 0.0) {
            if flip {
                // curva specchiata: destra ↔ sinistra
                ad.cx = 1.0 - ad.cx;
                ad.a0 = 180.0 - ad.a0;
                ad.sweep = -ad.sweep;
            }
            // centro nel riquadro non ruotato, poi rotazione attorno al centro del componente
            let (lx, ly) = (x + ad.cx * w, y + ad.cy * h);
            let (s, co) = rot.to_radians().sin_cos();
            let (ax, ay) = (cx + (lx - cx) * co - (ly - cy) * s, cy + (lx - cx) * s + (ly - cy) * co);
            let r = ad.r * w;
            let (mut a0, mut sw) = ((ad.a0 + rot).to_radians(), ad.sweep.to_radians());
            if left {
                a0 += sw;
                sw = -sw;
            }
            g.arc = Some((ax, ay, r, a0, sw));
            g.w = r * sw.abs();
            g.x0 = ax + r * a0.cos();
            g.y0 = ay + r * a0.sin();
        }
        g
    }
    /// Proiezione di un punto sul percorso: (posizione lungo il percorso in px, distanza in px).
    fn project(&self, px: f64, py: f64) -> (f64, f64) {
        if let Some((ax, ay, r, a0, sw)) = self.arc {
            let ang = (py - ay).atan2(px - ax);
            // angolo relativo nel verso della curva, in [-π, π] attorno al centro dell'arco
            let mid = a0 + sw / 2.0;
            let mut d = ang - mid;
            while d > std::f64::consts::PI {
                d -= 2.0 * std::f64::consts::PI;
            }
            while d < -std::f64::consts::PI {
                d += 2.0 * std::f64::consts::PI;
            }
            let rel = (d * sw.signum() + sw.abs() / 2.0).clamp(-0.2, sw.abs() + 0.2);
            return (rel * r, ((px - ax).hypot(py - ay) - r).abs());
        }
        let (dx, dy) = (px - self.x0, py - self.y0);
        (dx * self.ux + dy * self.uy, (dx * -self.uy + dy * self.ux).abs())
    }
    fn at(&self, s_m: f64) -> (f64, f64) {
        if let Some((ax, ay, r, a0, sw)) = self.arc {
            let a = a0 + sw.signum() * (s_m * self.ppm / r);
            return (ax + r * a.cos(), ay + r * a.sin());
        }
        (self.x0 + self.ux * s_m * self.ppm, self.y0 + self.uy * s_m * self.ppm)
    }
    /// Direzione del moto (gradi) a una distanza dall'inizio.
    fn angle_at(&self, s_m: f64) -> f64 {
        if let Some((_, _, r, a0, sw)) = self.arc {
            let a = a0 + sw.signum() * (s_m * self.ppm / r);
            return (a + sw.signum() * std::f64::consts::FRAC_PI_2).to_degrees();
        }
        self.angle
    }
}

// ------------------------------------------------------------------ modello compilato

#[derive(Debug, Clone, Copy, PartialEq)]
enum Next {
    None,
    Conv(usize),
    Div(usize),
    Sink(usize),
    /// Uscita dall'impianto senza contatore.
    Out,
}

#[derive(Debug, Clone)]
struct Conv {
    key: String,
    view: String,
    len: f64,
    vmax: f64,
    acc: f64,
    dec: f64,
    run: String,
    sp: String,
    sp_max: f64,
    fb: String,
    fb_scale: f64,
    next: Next,
    gap: f64,
    geo: Geo,
    v: f64,
    failed: bool,
    last_fb: f64,
    /// Rulliera a gravità (sempre in moto).
    gravity: bool,
    /// Sosta di lavorazione a metà nastro (s, 0 = nessuna).
    dwell: f64,
    /// Tavola rotante: deviatore che ne governa la rotazione.
    table: Option<usize>,
    /// Marcia indietro da tag e componente a monte che riceve le unità.
    rev_tag: String,
    back: Next,
    /// Immissione a metà del nastro successivo (m dal suo inizio).
    join: Option<f64>,
}

#[derive(Debug, Clone)]
struct Photo {
    key: String,
    conv: usize,
    at: f64,
    tag: String,
    invert: bool,
    stuck: Option<bool>,
    state: bool,
}

#[derive(Debug, Clone)]
struct Scanner {
    key: String,
    conv: usize,
    at: f64,
    code_tag: String,
    count_tag: String,
    weight_tag: String,
    weight_scale: f64,
    noread_pct: f64,
    noread_text: String,
    force_noread: bool,
    count: i64,
    reads: u64,
    last_code: String,
}

#[derive(Debug, Clone)]
struct Div {
    key: String,
    pos_tag: String,
    outputs: Vec<(String, Next)>,
    switch_s: f64,
    fb_tag: String,
    cmd: Option<String>,
    timer: f64,
    current: Option<usize>,
    stuck: bool,
    /// Tavola rotante: angolo di ogni uscita, angolo attuale del piano, velocità (°/s).
    angles: Vec<f64>,
    angle_now: f64,
    rate: f64,
}

/// Trasferimento pop-up (ruote, cinghie, catene) o modulo di rotazione montato su un nastro.
#[derive(Debug, Clone)]
struct Transfer {
    key: String,
    conv: usize,
    at: f64,
    cmd: String,
    invert: bool,
    time_s: f64,
    transfer_s: f64,
    next: Next,
    rotate: bool,
    turn_item: bool,
    fb_up: String,
    fb_down: String,
    presence: String,
    pos: f64,
    /// Unità centrata sul modulo e istante di arrivo.
    busy: Option<(u64, f64)>,
    /// Ultima unità ruotata (non la ruota di nuovo finché il modulo resta alzato).
    rotated: Option<u64>,
    stuck: bool,
    done: u64,
}

/// Spintore (pneumatico o elettrico) montato su un nastro: a metà corsa spinge l'unità fuori.
#[derive(Debug, Clone)]
struct Pusher {
    key: String,
    conv: usize,
    at: f64,
    cmd: String,
    invert: bool,
    time_s: f64,
    next: Next,
    fb_ext: String,
    fb_ret: String,
    fb_pos: String,
    count_tag: String,
    count: i64,
    pos: f64,
    stuck: bool,
    pushed: u64,
}

/// Strumento: misura una grandezza di un componente dei fluidi e la scrive su un tag.
#[derive(Debug, Clone)]
struct Instrument {
    key: String,
    target: String,
    what: String,
    tag: String,
    scale: f64,
    last: f64,
}

#[derive(Debug, Clone)]
struct Source {
    key: String,
    conv: usize,
    imin: f64,
    imax: f64,
    mats: Vec<usize>,
    barcodes: Vec<String>,
    pattern: Option<String>,
    enable: String,
    max_items: Option<u64>,
    next_at: f64,
    n: u64,
    spawned: u64,
    enabled: Option<bool>,
}

#[derive(Debug, Clone)]
struct Sink {
    key: String,
    count_tag: String,
    count: i64,
    received: u64,
}

#[derive(Debug, Clone)]
struct Stopper {
    key: String,
    conv: usize,
    at: f64,
    cmd: String,
    invert: bool,
    time_s: f64,
    fb_ext: String,
    fb_ret: String,
    pos: f64,
    stuck: bool,
}

/// Unità di carico in movimento.
#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub id: u64,
    #[serde(skip)]
    conv: usize,
    /// Posizione del fronte sul nastro corrente (m).
    pub front: f64,
    pub len: f64,
    pub width: f64,
    pub code: String,
    pub weight: f64,
    pub material: String,
    pub color: String,
    #[serde(skip)]
    prev: Option<usize>,
    pub jammed: bool,
    pub born: f64,
    /// Sosta in corso: (nastro, istante di fine).
    #[serde(skip)]
    dwell: Option<(usize, f64)>,
    /// Nastro su cui la sosta è già avvenuta.
    #[serde(skip)]
    done: Option<usize>,
}

#[derive(Debug, Default)]
struct Model {
    convs: Vec<Conv>,
    photos: Vec<Photo>,
    scanners: Vec<Scanner>,
    divs: Vec<Div>,
    sources: Vec<Source>,
    sinks: Vec<Sink>,
    stoppers: Vec<Stopper>,
    mats: Vec<Material>,
    errors: Vec<String>,
    /// Rete dei fluidi (serbatoi, valvole, pompe, tubazioni…).
    fl: fluids::Fluids,
    /// Trasloelevatori con assi.
    cranes: Vec<crane::Crane>,
    transfers: Vec<Transfer>,
    pushers: Vec<Pusher>,
    instruments: Vec<Instrument>,
    /// Assi, cilindri, corpi vincolati e pinze.
    mech: mech::Mech,
}

fn default_material() -> Material {
    Material {
        name: "Collo".into(),
        length_m: 0.4,
        width_m: 0.3,
        height_m: None,
        mass_min: 1.0,
        mass_max: 20.0,
        color: "#c8915a".into(),
        share: None,
        description: String::new(),
    }
}

/// Componente letto da una vista.
struct RawComp {
    view: String,
    id: String,
    geo: Geo,
    def: PhysDef,
}

/// Legge le sezioni `physics` dei componenti di tutte le viste del progetto.
fn read_views(dir: &Path) -> (Vec<RawComp>, HashMap<String, f64>, Vec<String>) {
    let mut out = vec![];
    let mut scales = HashMap::new();
    let mut errors = vec![];
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    for p in files {
        let id = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let Ok(v) = std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<J>(&t).map_err(|e| e.to_string())) else {
            continue;
        };
        if let Some(s) = v.pointer("/physics/scale_mm").and_then(J::as_f64) {
            scales.insert(id.clone(), s);
        }
        for c in v.get("components").and_then(J::as_array).into_iter().flatten() {
            let Some(ph) = c.get("physics").filter(|p| p.is_object()) else { continue };
            let cid = c.get("id").and_then(J::as_str).unwrap_or_default().to_string();
            // segnaposto {device} (e altre proprietà personalizzate) nei tag della fisica
            let mut ph = ph.clone();
            if let Some(custom) = c.get("custom").and_then(J::as_object).filter(|m| !m.is_empty()) {
                subst_json(&mut ph, custom);
            }
            match serde_json::from_value::<PhysDef>(ph.clone()) {
                Ok(def) if !def.kind.is_empty() => out.push(RawComp { view: id.clone(), id: cid, geo: Geo::from(c), def }),
                Ok(_) => {}
                Err(e) => errors.push(format!("{id}/{cid}: proprietà fisiche non valide: {e}")),
            }
        }
    }
    (out, scales, errors)
}

/// Sostituisce `{chiave}` con le proprietà personalizzate del componente in tutte le stringhe.
fn subst_json(v: &mut J, custom: &serde_json::Map<String, J>) {
    match v {
        J::String(s) if s.contains('{') => {
            for (k, val) in custom {
                let rep = match val {
                    J::String(x) => x.clone(),
                    x => x.to_string(),
                };
                *s = s.replace(&format!("{{{k}}}"), &rep);
            }
        }
        J::Array(a) => a.iter_mut().for_each(|x| subst_json(x, custom)),
        J::Object(o) => o.iter_mut().for_each(|(_, x)| subst_json(x, custom)),
        _ => {}
    }
}

/// Riferimento a un componente: `id` nella stessa vista, `vista/id` in un'altra vista
/// (per impianti divisi su più pagine: un nastro può proseguire in un'altra vista).
fn full_key(view: &str, id: &str) -> String {
    if id.contains('/') { id.to_string() } else { format!("{view}/{id}") }
}

/// Elenco di tag separati da virgola (es. heartbeat di più PLC).
fn tag_list(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

fn opt(s: &str) -> String {
    s.trim().to_string()
}

impl Model {
    /// Compila il modello dalle viste. I componenti con errori vengono esclusi
    /// (e l'errore è riportato), il resto funziona.
    fn build(cfg: &Config, db: &TagDb, views_dir: &Path) -> Model {
        let ph = &cfg.project.physics;
        let (raw, scales, mut errors) = read_views(views_dir);
        let mut m = Model { mats: if ph.materials.is_empty() { vec![default_material()] } else { ph.materials.clone() }, ..Default::default() };
        let allowed = |driver: &str| -> bool {
            ph.drivers.iter().any(|d| d == driver) || cfg.drivers.iter().any(|d| d.name == driver && d.protocol == Protocol::Sim)
        };
        // controllo dei tag: attuatori (letti) e sensori (scritti dalla simulazione)
        let mut errs: Vec<String> = vec![];
        let actuator = |key: &str, what: &str, t: &str, errs: &mut Vec<String>| -> String {
            let t = opt(t);
            if !t.is_empty() && db.def(&t).is_none() {
                errs.push(format!("{key}: {what}: tag sconosciuto '{t}'"));
            }
            t
        };
        let sensor = |key: &str, what: &str, t: &str, errs: &mut Vec<String>| -> String {
            let t = opt(t);
            if t.is_empty() {
                return t;
            }
            match db.def(&t) {
                None => errs.push(format!("{key}: {what}: tag sconosciuto '{t}'")),
                Some(d) if !allowed(&d.driver) => errs.push(format!(
                    "{key}: {what}: il tag '{t}' è sul driver {} che non è abilitato alla simulazione (Designer → Fisica → driver simulabili)",
                    d.driver
                )),
                Some(d) if !d.writable && !cfg.drivers.iter().any(|x| x.name == d.driver && x.protocol == Protocol::Sim) => {
                    errs.push(format!("{key}: {what}: il tag '{t}' non è scrivibile"))
                }
                _ => {}
            }
            t
        };
        let key_of = |r: &RawComp| format!("{}/{}", r.view, r.id);

        // 1. nastri
        let mut conv_idx: HashMap<String, usize> = HashMap::new();
        for r in raw.iter().filter(|r| r.def.kind == "conveyor" || r.def.kind == "turntable") {
            let k = key_of(r);
            let d = &r.def;
            let mut geo = r.geo.clone();
            let scale = scales.get(&r.view).copied().unwrap_or(ph.scale_mm);
            let len = d.length_m.filter(|l| *l > 0.0).unwrap_or(geo.w * scale / 1000.0);
            geo.ppm = geo.w / len;
            let n0 = errs.len();
            let c = Conv {
                key: k.clone(),
                view: r.view.clone(),
                len,
                vmax: d.speed.filter(|v| *v > 0.0).unwrap_or(0.5),
                acc: d.accel.filter(|v| *v > 0.0).unwrap_or(1.0),
                dec: d.decel.filter(|v| *v > 0.0).unwrap_or(1.5),
                run: actuator(&k, "marcia", &d.run, &mut errs),
                sp: actuator(&k, "setpoint velocità", &d.speed_sp, &mut errs),
                sp_max: d.sp_max.filter(|v| *v > 0.0).unwrap_or(100.0),
                fb: sensor(&k, "velocità reale", &d.speed_fb, &mut errs),
                fb_scale: d.fb_scale.filter(|v| *v > 0.0).unwrap_or(1.0),
                next: if d.sink { Next::Out } else { Next::None },
                gap: d.gap_m.unwrap_or(0.02).max(0.0),
                geo,
                v: 0.0,
                failed: false,
                last_fb: f64::NAN,
                gravity: d.gravity,
                dwell: d.dwell_s.unwrap_or(0.0).max(0.0),
                table: None,
                rev_tag: actuator(&k, "marcia indietro", &d.reverse_tag, &mut errs),
                back: Next::None,
                join: None,
            };
            if c.run.is_empty() && !d.gravity {
                errs.push(format!("{k}: nastro senza tag di marcia (o indicare «a gravità»)"));
            }
            if errs.len() == n0 {
                conv_idx.insert(k, m.convs.len());
                m.convs.push(c);
            }
        }
        // 2. deviatori e pozzi (servono per risolvere i "next")
        let mut div_idx: HashMap<String, usize> = HashMap::new();
        let mut sink_idx: HashMap<String, usize> = HashMap::new();
        for r in raw.iter().filter(|r| r.def.kind == "sink") {
            let k = key_of(r);
            let n0 = errs.len();
            let count_tag = sensor(&k, "contatore", &r.def.count_tag, &mut errs);
            if errs.len() == n0 {
                sink_idx.insert(k.clone(), m.sinks.len());
                let count = if count_tag.is_empty() { 0 } else { db.value(&count_tag).as_i64().unwrap_or(0) };
                m.sinks.push(Sink { key: k, count_tag, count, received: 0 });
            }
        }
        for r in raw.iter().filter(|r| r.def.kind == "diverter") {
            let k = key_of(r);
            div_idx.insert(k, usize::MAX); // riservato: i riferimenti si risolvono dopo
        }
        let resolve = |view: &str, id: &str, from: &str, allow_div: bool, errs: &mut Vec<String>, div_idx: &HashMap<String, usize>| -> Next {
            let id = id.trim();
            if id.is_empty() {
                return Next::None;
            }
            let k = full_key(view, id);
            if let Some(i) = conv_idx.get(&k) {
                Next::Conv(*i)
            } else if let Some(i) = sink_idx.get(&k) {
                Next::Sink(*i)
            } else if allow_div && div_idx.contains_key(&k) {
                Next::Div(usize::MAX)
            } else {
                errs.push(format!("{from}: componente successivo '{id}' non trovato (deve essere un nastro{}, un pozzo, nella stessa vista o come vista/id)", if allow_div { ", un deviatore" } else { "" }));
                Next::None
            }
        };
        for r in raw.iter().filter(|r| r.def.kind == "diverter") {
            let k = key_of(r);
            let n0 = errs.len();
            let pos_tag = actuator(&k, "posizione", &r.def.position, &mut errs);
            if pos_tag.is_empty() {
                errs.push(format!("{k}: deviatore senza tag di posizione"));
            }
            let mut outputs = vec![];
            for o in &r.def.outputs {
                let n = resolve(&r.view, &o.next, &k, false, &mut errs, &div_idx);
                if n != Next::None {
                    outputs.push((o.value.trim().to_string(), n));
                }
            }
            if outputs.is_empty() {
                errs.push(format!("{k}: deviatore senza uscite"));
            }
            let fb_tag = sensor(&k, "posizione raggiunta", &r.def.fb_tag, &mut errs);
            if errs.len() == n0 {
                div_idx.insert(k.clone(), m.divs.len());
                m.divs.push(Div { key: k, pos_tag, outputs, switch_s: r.def.switch_s.unwrap_or(0.4).max(0.0), fb_tag, cmd: None, timer: 0.0, current: None, stuck: false, angles: vec![], angle_now: 0.0, rate: 0.0 });
            } else {
                div_idx.remove(&k);
            }
        }
        // tavole rotanti: il piano è un nastro, la rotazione un deviatore con gli angoli delle uscite
        for r in raw.iter().filter(|r| r.def.kind == "turntable") {
            let k = key_of(r);
            let Some(&ci) = conv_idx.get(&k) else { continue };
            let n0 = errs.len();
            let pos_tag = actuator(&k, "posizione (angolo)", &r.def.position, &mut errs);
            if pos_tag.is_empty() {
                errs.push(format!("{k}: tavola rotante senza tag di posizione"));
            }
            let mut outputs = vec![];
            let mut angles = vec![];
            for o in &r.def.outputs {
                let n = resolve(&r.view, &o.next, &k, false, &mut errs, &div_idx);
                if n == Next::Conv(ci) {
                    errs.push(format!("{k}: la tavola non può uscire su sé stessa"));
                    continue;
                }
                if n != Next::None {
                    outputs.push((o.value.trim().to_string(), n));
                    angles.push(o.angle.unwrap_or(0.0));
                }
            }
            if outputs.is_empty() {
                errs.push(format!("{k}: tavola rotante senza uscite"));
            }
            let fb_tag = sensor(&k, "posizione raggiunta", &r.def.fb_tag, &mut errs);
            if errs.len() == n0 {
                let di = m.divs.len();
                let t90 = r.def.switch_s.unwrap_or(1.5).max(0.05);
                m.divs.push(Div { key: format!("{k}#rotazione"), pos_tag, outputs, switch_s: 0.0, fb_tag, cmd: None, timer: 0.0, current: None, stuck: false, angles, angle_now: 0.0, rate: 90.0 / t90 });
                m.convs[ci].next = Next::Div(di);
                m.convs[ci].table = Some(di);
            }
        }
        // collegamenti dei nastri
        for r in raw.iter().filter(|r| r.def.kind == "conveyor" && !r.def.back.trim().is_empty()) {
            let k = key_of(r);
            let Some(&ci) = conv_idx.get(&k) else { continue };
            match resolve(&r.view, &r.def.back, &k, false, &mut errs, &div_idx) {
                Next::Conv(i) if i == ci => errs.push(format!("{k}: il nastro a monte non può essere sé stesso")),
                n => m.convs[ci].back = n,
            }
        }
        for r in raw.iter().filter(|r| r.def.kind == "conveyor") {
            let k = key_of(r);
            let Some(&ci) = conv_idx.get(&k) else { continue };
            if r.def.next.trim().is_empty() {
                continue;
            }
            let n = match resolve(&r.view, &r.def.next, &k, true, &mut errs, &div_idx) {
                Next::Div(_) => div_idx.get(&full_key(&r.view, r.def.next.trim())).map(|i| Next::Div(*i)).unwrap_or(Next::None),
                Next::Conv(i) if i == ci => {
                    errs.push(format!("{k}: un nastro non può essere il successivo di sé stesso"));
                    Next::None
                }
                n => n,
            };
            if n != Next::None {
                m.convs[ci].next = n;
            }
            // immissione su un merge: punto esplicito o dal disegno (fine del nastro sul fianco del successivo)
            if let Next::Conv(ni) = n {
                let nl = m.convs[ni].len;
                let join = match r.def.join_at_m {
                    Some(x) => Some(x),
                    None => {
                        let me = &m.convs[ci];
                        let (ex, ey) = me.geo.at(me.len);
                        let ng = &m.convs[ni].geo;
                        let (sp, d) = ng.project(ex, ey);
                        let at = sp / ng.ppm;
                        (me.view == m.convs[ni].view && d <= ng.h / 2.0 + 12.0 && at > 0.3 && at < nl + 0.05).then_some(at)
                    }
                };
                if let Some(x) = join {
                    if !(0.0..=nl).contains(&x) {
                        errs.push(format!("{k}: punto d'immissione {x} m fuori dal nastro successivo (lungo {nl:.2} m)"));
                    } else if x > 1e-3 {
                        m.convs[ci].join = Some(x);
                    }
                }
            }
        }
        // 3. componenti montati su un nastro: nastro esplicito o il più vicino nel disegno
        let mount = |r: &RawComp, errs: &mut Vec<String>| -> Option<(usize, f64)> {
            let k = key_of(r);
            let ci = if r.def.on.trim().is_empty() {
                let mut best: Option<(f64, usize)> = None;
                for (i, c) in m.convs.iter().enumerate().filter(|(_, c)| c.view == r.view) {
                    let (s, d) = c.geo.project(r.geo.cx, r.geo.cy);
                    if s < -10.0 || s > c.geo.w + 10.0 {
                        continue;
                    }
                    let lim = c.geo.h / 2.0 + r.geo.h.min(r.geo.w) / 2.0 + 30.0;
                    if d <= lim && best.is_none_or(|b| d < b.0) {
                        best = Some((d, i));
                    }
                }
                match best {
                    Some((_, i)) => i,
                    None => {
                        errs.push(format!("{k}: nessun nastro sotto il componente (indicare il nastro in 'Montato su')"));
                        return None;
                    }
                }
            } else {
                match conv_idx.get(&full_key(&r.view, r.def.on.trim())) {
                    Some(i) => *i,
                    None => {
                        errs.push(format!("{k}: nastro '{}' non trovato", r.def.on.trim()));
                        return None;
                    }
                }
            };
            let c = &m.convs[ci];
            let at = r.def.at_m.unwrap_or_else(|| (c.geo.project(r.geo.cx, r.geo.cy).0 / c.geo.ppm).clamp(0.0, c.len));
            Some((ci, at.clamp(0.0, c.len)))
        };
        let mut photos = vec![];
        let mut scanners = vec![];
        let mut sources = vec![];
        let mut stoppers = vec![];
        let mut transfers = vec![];
        let mut pushers = vec![];
        let mut instruments = vec![];
        for r in &raw {
            let k = key_of(r);
            let d = &r.def;
            let n0 = errs.len();
            match d.kind.as_str() {
                "conveyor" | "diverter" | "sink" | "turntable" => {}
                k if fluids::KINDS.contains(&k) || mech::KINDS.contains(&k) || k == "crane" => {}
                "transfer" => {
                    let cmd = actuator(&k, "comando alzata", &d.cmd, &mut errs);
                    if cmd.is_empty() {
                        errs.push(format!("{k}: trasferimento senza tag di comando"));
                    }
                    let rotate = d.mode == "rotate";
                    let next = if rotate { Next::None } else { resolve(&r.view, &d.next, &k, false, &mut errs, &div_idx) };
                    if !rotate && next == Next::None && errs.len() == n0 {
                        errs.push(format!("{k}: trasferimento senza componente successivo (laterale)"));
                    }
                    let fb_up = sensor(&k, "alzato", &d.fb_ext, &mut errs);
                    let fb_down = sensor(&k, "abbassato", &d.fb_ret, &mut errs);
                    let presence = sensor(&k, "presenza", &d.tag, &mut errs);
                    if let (Some((conv, at)), true) = (mount(r, &mut errs), errs.len() == n0) {
                        transfers.push(Transfer {
                            key: k, conv, at, cmd, invert: d.invert, time_s: d.time_s.unwrap_or(0.3).max(0.0), transfer_s: d.transfer_s.unwrap_or(0.6).max(0.0),
                            next, rotate, turn_item: d.turn_item, fb_up, fb_down, presence, pos: 0.0, busy: None, rotated: None, stuck: false, done: 0,
                        });
                    }
                }
                "pusher" => {
                    let cmd = actuator(&k, "comando", &d.cmd, &mut errs);
                    if cmd.is_empty() {
                        errs.push(format!("{k}: spintore senza tag di comando"));
                    }
                    let next = resolve(&r.view, &d.next, &k, false, &mut errs, &div_idx);
                    let fb_ext = sensor(&k, "finecorsa fuori", &d.fb_ext, &mut errs);
                    let fb_ret = sensor(&k, "finecorsa dentro", &d.fb_ret, &mut errs);
                    let fb_pos = sensor(&k, "posizione %", &d.fb_pos, &mut errs);
                    let count_tag = sensor(&k, "contatore", &d.count_tag, &mut errs);
                    if let (Some((conv, at)), true) = (mount(r, &mut errs), errs.len() == n0) {
                        let count = if count_tag.is_empty() { 0 } else { db.value(&count_tag).as_i64().unwrap_or(0) };
                        pushers.push(Pusher { key: k, conv, at, cmd, invert: d.invert, time_s: d.time_s.unwrap_or(0.4).max(0.0), next, fb_ext, fb_ret, fb_pos, count_tag, count, pos: 0.0, stuck: false, pushed: 0 });
                    }
                }
                "instrument" => {
                    let tag = sensor(&k, "misura", &d.tag, &mut errs);
                    if tag.is_empty() {
                        errs.push(format!("{k}: strumento senza tag della misura"));
                    }
                    if d.on.trim().is_empty() {
                        errs.push(format!("{k}: strumento senza componente misurato (serbatoio, tubazione…)"));
                    }
                    if errs.len() == n0 {
                        instruments.push(Instrument { key: k, target: full_key(&r.view, d.on.trim()), what: d.measure.trim().to_string(), tag, scale: d.scale.unwrap_or(1.0), last: f64::NAN });
                    }
                }
                "photocell" => {
                    let tag = sensor(&k, "segnale", &d.tag, &mut errs);
                    if tag.is_empty() {
                        errs.push(format!("{k}: fotocellula senza tag"));
                    }
                    if let (Some((conv, at)), true) = (mount(r, &mut errs), errs.len() == n0) {
                        photos.push(Photo { key: k, conv, at, tag, invert: d.invert, stuck: None, state: false });
                    }
                }
                "scanner" => {
                    let code_tag = sensor(&k, "barcode", &d.code_tag, &mut errs);
                    let count_tag = sensor(&k, "contatore letture", &d.count_tag, &mut errs);
                    let weight_tag = sensor(&k, "peso", &d.weight_tag, &mut errs);
                    if code_tag.is_empty() {
                        errs.push(format!("{k}: scanner senza tag barcode"));
                    }
                    if let (Some((conv, at)), true) = (mount(r, &mut errs), errs.len() == n0) {
                        let count = if count_tag.is_empty() { 0 } else { db.value(&count_tag).as_i64().unwrap_or(0) };
                        scanners.push(Scanner {
                            key: k,
                            conv,
                            at,
                            code_tag,
                            count_tag,
                            weight_tag,
                            weight_scale: d.weight_scale.unwrap_or(1.0),
                            noread_pct: d.noread_pct.clamp(0.0, 100.0),
                            noread_text: d.noread_text.clone().unwrap_or_else(|| "NOREAD".into()),
                            force_noread: false,
                            count,
                            reads: 0,
                            last_code: String::new(),
                        });
                    }
                }
                "source" => {
                    let enable = actuator(&k, "abilitazione", &d.enable, &mut errs);
                    let names: Vec<&str> = d.materials.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
                    let mut mats = vec![];
                    for n in &names {
                        match m.mats.iter().position(|x| x.name == *n) {
                            Some(i) => mats.push(i),
                            None => errs.push(format!("{k}: materiale '{n}' non definito")),
                        }
                    }
                    if mats.is_empty() {
                        mats = (0..m.mats.len()).collect();
                    }
                    let bc = d.barcodes.trim();
                    let (pattern, barcodes) = if bc.contains("{n") {
                        (Some(bc.to_string()), vec![])
                    } else {
                        (None, bc.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
                    };
                    let imin = d.interval_min.unwrap_or(2.0).max(0.05);
                    let imax = d.interval_max.unwrap_or(imin).max(imin);
                    if let (Some((conv, _)), true) = (mount(r, &mut errs), errs.len() == n0) {
                        sources.push(Source { key: k, conv, imin, imax, mats, barcodes, pattern, enable, max_items: d.max_items, next_at: 0.5, n: 0, spawned: 0, enabled: None });
                    }
                }
                "stopper" => {
                    let cmd = actuator(&k, "comando", &d.cmd, &mut errs);
                    if cmd.is_empty() {
                        errs.push(format!("{k}: fermo senza tag di comando"));
                    }
                    let fb_ext = sensor(&k, "finecorsa fuori", &d.fb_ext, &mut errs);
                    let fb_ret = sensor(&k, "finecorsa dentro", &d.fb_ret, &mut errs);
                    if let (Some((conv, at)), true) = (mount(r, &mut errs), errs.len() == n0) {
                        stoppers.push(Stopper { key: k, conv, at, cmd, invert: d.invert, time_s: d.time_s.unwrap_or(0.3).max(0.0), fb_ext, fb_ret, pos: 0.0, stuck: false });
                    }
                }
                other => errs.push(format!("{k}: tipo fisico sconosciuto '{other}'")),
            }
        }
        m.fl = fluids::Fluids::build(&raw, ph.density, ph.cp, ph.ambient_c, &actuator, &sensor, &mut errs);
        m.cranes = crane::Crane::build(&raw, &actuator, &sensor, &|v, id| conv_idx.get(&full_key(v, id)).copied(), &mut errs);
        m.mech = mech::Mech::build(&raw, &|v| scales.get(v).copied().unwrap_or(ph.scale_mm), &actuator, &sensor, &mut errs);
        for i in &instruments {
            if m.fl.measure(&i.target, &i.what).is_none() {
                errs.push(format!("{}: '{}' non è un componente dei fluidi con la misura '{}' (serbatoio: level/temp/pressure/volume, tubazione: flow/pressure/temp)", i.key, i.target, if i.what.is_empty() { "predefinita" } else { &i.what }));
            }
        }
        instruments.retain(|i| m.fl.measure(&i.target, &i.what).is_some());
        m.transfers = transfers;
        m.pushers = pushers;
        m.instruments = instruments;
        m.photos = photos;
        m.scanners = scanners;
        m.sources = sources;
        m.stoppers = stoppers;
        errors.extend(errs);
        m.errors = errors;
        m
    }
}

// ------------------------------------------------------------------ stato e passo di simulazione

#[derive(Debug, Default, Clone, Serialize)]
pub struct Stats {
    pub spawned: u64,
    pub delivered: u64,
    pub reads: u64,
    pub noreads: u64,
    pub removed: u64,
}

struct Sim {
    model: Model,
    items: Vec<Item>,
    t: f64,
    next_id: u64,
    rng: StdRng,
    stats: Stats,
    /// Ultimo valore scritto per tag (le scritture avvengono solo sui cambi).
    written: HashMap<String, Value>,
    running: bool,
    paused: bool,
    speed: f64,
    cycle_us: u64,
    started: Option<i64>,
    write_errors: u64,
    last_error: Option<String>,
    log: Vec<(f64, String)>,
    /// Scritture da fare al prossimo ciclo (es. fattore tempo del PLC virtuale).
    pending: Vec<(String, Value)>,
    /// Unità trattenute dalle pinze (indice della pinza).
    held: HashMap<usize, Item>,
    /// Unità appoggiate fuori dai nastri: (unità, vista, x, y, angolo).
    loose: Vec<(Item, String, f64, f64, f64)>,
}

impl Sim {
    fn new(model: Model) -> Sim {
        Sim {
            model,
            items: vec![],
            t: 0.0,
            next_id: 1,
            rng: StdRng::seed_from_u64(0x5eed),
            stats: Stats::default(),
            written: HashMap::new(),
            running: false,
            paused: false,
            speed: 1.0,
            cycle_us: 0,
            started: None,
            write_errors: 0,
            last_error: None,
            log: vec![],
            pending: vec![],
            held: HashMap::new(),
            loose: vec![],
        }
    }

    fn note(&mut self, s: String) {
        self.log.push((self.t, s));
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    fn put(&mut self, out: &mut Vec<(String, Value)>, tag: &str, v: Value) {
        if tag.is_empty() || self.written.get(tag) == Some(&v) {
            return;
        }
        self.written.insert(tag.to_string(), v.clone());
        out.push((tag.to_string(), v));
    }

    /// Sostituisce il modello mantenendo le unità sui nastri che esistono ancora.
    fn replace_model(&mut self, model: Model) {
        let keys: Vec<String> = self.model.convs.iter().map(|c| c.key.clone()).collect();
        let map = |i: usize| keys.get(i).and_then(|k| model.convs.iter().position(|c| &c.key == k));
        let speeds: HashMap<String, (f64, bool)> = self.model.convs.iter().map(|c| (c.key.clone(), (c.v, c.failed))).collect();
        let mut items = std::mem::take(&mut self.items);
        items.retain_mut(|it| match map(it.conv) {
            Some(n) => {
                it.conv = n;
                it.prev = it.prev.and_then(map);
                it.front = it.front.min(model.convs[n].len);
                true
            }
            None => false,
        });
        self.items = items;
        let mut model = model;
        model.fl.carry_from(&self.model.fl);
        for c in &mut model.cranes {
            if let Some(o) = self.model.cranes.iter().find(|o| o.key == c.key) {
                c.carry_from(o);
            }
        }
        model.mech.carry_from(&self.model.mech);
        // unità nelle pinze: restano solo se la pinza esiste ancora
        let gkeys: Vec<String> = self.model.mech.grippers.iter().map(|g| g.key.clone()).collect();
        let held = std::mem::take(&mut self.held);
        for (gi, it) in held {
            if let Some(n) = gkeys.get(gi).and_then(|k| model.mech.grippers.iter().position(|g| &g.key == k)) {
                self.held.insert(n, it);
            }
        }
        for (i, g) in model.mech.grippers.iter_mut().enumerate() {
            g.holding = self.held.contains_key(&i);
        }
        self.model = model;
        for c in &mut self.model.convs {
            if let Some((v, f)) = speeds.get(&c.key) {
                c.v = *v;
                c.failed = *f;
            }
        }
    }

    fn reset_items(&mut self) {
        self.items.clear();
        self.held.clear();
        self.loose.clear();
        self.model.mech.reset();
        self.model.fl.reset();
        for c in &mut self.model.cranes {
            c.reset();
        }
        self.t = 0.0;
        self.stats = Stats::default();
        for c in &mut self.model.convs {
            c.v = 0.0;
        }
        for s in &mut self.model.sources {
            s.next_at = 0.5;
            s.spawned = 0;
        }
    }

    /// Un passo di simulazione di `dt` secondi. Legge gli attuatori da `read`,
    /// restituisce le scritture dei sensori (solo i cambi, in ordine).
    fn step(&mut self, dt: f64, read: &dyn Fn(&str) -> Value) -> Vec<(String, Value)> {
        let mut out = vec![];
        self.t += dt;
        let t = self.t;
        let b = |v: Value| v.as_bool().unwrap_or(false);

        // --- attuatori
        let rotating: Vec<bool> = self.model.divs.iter().map(|d| !d.angles.is_empty() && d.current.is_none()).collect();
        for c in &mut self.model.convs {
            let run = (c.gravity || b(read(&c.run))) && !c.failed && !c.table.is_some_and(|d| rotating[d]);
            let k = if c.sp.is_empty() { 1.0 } else { (read(&c.sp).as_f64().unwrap_or(0.0) / c.sp_max).clamp(0.0, 1.0) };
            let dir = if !c.rev_tag.is_empty() && b(read(&c.rev_tag)) { -1.0 } else { 1.0 };
            let target = if run { c.vmax * k * dir } else { 0.0 };
            if c.v < target {
                c.v = (c.v + c.acc * dt).min(target);
            } else {
                c.v = (c.v - c.dec * dt).max(target);
            }
        }
        let mut div_fb = vec![];
        for d in &mut self.model.divs {
            if d.stuck {
                continue;
            }
            let v = read(&d.pos_tag);
            let cmd = match &v {
                Value::Float(f) if f.fract() == 0.0 => format!("{}", *f as i64),
                v => v.to_string(),
            };
            if d.cmd.as_deref() != Some(cmd.as_str()) {
                d.cmd = Some(cmd);
                d.timer = d.switch_s;
                d.current = None;
            }
            if !d.angles.is_empty() {
                // tavola rotante: il piano ruota verso l'angolo dell'uscita comandata
                if d.current.is_none()
                    && let Some(o) = d.outputs.iter().position(|o| Some(&o.0) == d.cmd.as_ref())
                {
                    let tgt = d.angles[o];
                    let diff = tgt - d.angle_now;
                    let stepa = d.rate * dt;
                    if diff.abs() <= stepa {
                        d.angle_now = tgt;
                        d.current = Some(o);
                        if !d.fb_tag.is_empty() {
                            div_fb.push((d.fb_tag.clone(), read(&d.pos_tag)));
                        }
                    } else {
                        d.angle_now += stepa * diff.signum();
                    }
                }
                continue;
            }
            if d.current.is_none() {
                d.timer -= dt;
                if d.timer <= 0.0 {
                    d.current = d.outputs.iter().position(|o| Some(&o.0) == d.cmd.as_ref());
                    if !d.fb_tag.is_empty() {
                        div_fb.push((d.fb_tag.clone(), if d.current.is_some() { read(&d.pos_tag) } else { Value::Int(0) }));
                    }
                }
            }
        }
        for (tg, v) in div_fb {
            self.put(&mut out, &tg, v);
        }
        let mut stop_fb = vec![];
        for s in &mut self.model.stoppers {
            if !s.stuck {
                let on = b(read(&s.cmd)) != s.invert;
                let rate = if s.time_s <= 0.0 { 1e9 } else { dt / s.time_s };
                s.pos = if on { (s.pos + rate).min(1.0) } else { (s.pos - rate).max(0.0) };
            }
            stop_fb.push((s.fb_ext.clone(), s.pos >= 1.0 - EPS));
            stop_fb.push((s.fb_ret.clone(), s.pos <= EPS));
        }
        for (tg, v) in stop_fb {
            self.put(&mut out, &tg, Value::Bool(v));
        }
        let mut act_fb: Vec<(String, Value)> = vec![];
        for tr in &mut self.model.transfers {
            if !tr.stuck {
                let on = b(read(&tr.cmd)) != tr.invert;
                let rate = if tr.time_s <= 0.0 { 1e9 } else { dt / tr.time_s };
                tr.pos = if on { (tr.pos + rate).min(1.0) } else { (tr.pos - rate).max(0.0) };
            }
            if tr.pos < 1.0 - EPS {
                tr.busy = None;
            }
            if tr.pos <= EPS {
                tr.rotated = None;
            }
            act_fb.push((tr.fb_up.clone(), Value::Bool(tr.pos >= 1.0 - EPS)));
            act_fb.push((tr.fb_down.clone(), Value::Bool(tr.pos <= EPS)));
        }
        let mut pushes = vec![];
        for (pi, p) in self.model.pushers.iter_mut().enumerate() {
            let before = p.pos;
            if !p.stuck {
                let on = b(read(&p.cmd)) != p.invert;
                let rate = if p.time_s <= 0.0 { 1e9 } else { dt / p.time_s };
                p.pos = if on { (p.pos + rate).min(1.0) } else { (p.pos - rate).max(0.0) };
            }
            if before < 0.5 && p.pos >= 0.5 {
                pushes.push(pi);
            }
            act_fb.push((p.fb_ext.clone(), Value::Bool(p.pos >= 1.0 - EPS)));
            act_fb.push((p.fb_ret.clone(), Value::Bool(p.pos <= EPS)));
            if !p.fb_pos.is_empty() {
                act_fb.push((p.fb_pos.clone(), Value::Float((p.pos * 1000.0).round() / 10.0)));
            }
        }
        for (tg, v) in act_fb {
            if !tg.is_empty() {
                self.put(&mut out, &tg, v);
            }
        }

        // --- sorgenti
        for si in 0..self.model.sources.len() {
            let s = &self.model.sources[si];
            let enabled = s.enabled.unwrap_or_else(|| s.enable.is_empty() || b(read(&s.enable)));
            if !enabled || t < s.next_at || s.max_items.is_some_and(|m| s.spawned >= m) {
                continue;
            }
            // mix dei materiali pesato con `share`
            let tot: f64 = s.mats.iter().map(|i| self.model.mats[*i].share.unwrap_or(1.0).max(0.0)).sum();
            let mut pick = if tot > 0.0 { self.rng.random_range(0.0..tot) } else { 0.0 };
            let mut mi = s.mats[0];
            for i in &s.mats {
                let w = self.model.mats[*i].share.unwrap_or(1.0).max(0.0);
                if pick < w {
                    mi = *i;
                    break;
                }
                pick -= w;
            }
            let mat = self.model.mats[mi].clone();
            let conv = s.conv;
            let gap = self.model.convs[conv].gap;
            let free = self.items.iter().filter(|i| i.conv == conv).map(|i| i.front - i.len).fold(f64::INFINITY, f64::min);
            if free < mat.length_m + gap {
                continue; // inizio nastro occupato: riprova al prossimo passo
            }
            let s = &mut self.model.sources[si];
            s.n += 1;
            s.spawned += 1;
            let code = if let Some(p) = &s.pattern {
                fill_counter(p, s.n)
            } else if s.barcodes.is_empty() {
                format!("UDC{:06}", self.next_id)
            } else {
                s.barcodes[self.rng.random_range(0..s.barcodes.len())].clone()
            };
            let gapt = if s.imax > s.imin { self.rng.random_range(s.imin..s.imax) } else { s.imin };
            s.next_at = t + gapt;
            let weight = if mat.mass_max > mat.mass_min { self.rng.random_range(mat.mass_min..mat.mass_max) } else { mat.mass_min };
            let id = self.next_id;
            self.next_id += 1;
            self.stats.spawned += 1;
            self.items.push(Item {
                id,
                conv,
                front: mat.length_m,
                len: mat.length_m,
                width: mat.width_m,
                code,
                weight: (weight * 100.0).round() / 100.0,
                material: mat.name.clone(),
                color: if mat.color.is_empty() { "#c8915a".into() } else { mat.color.clone() },
                prev: None,
                jammed: false,
                born: t,
                dwell: None,
                done: None,
            });
        }

        // --- movimento delle unità (dal fronte più avanzato, nastro per nastro)
        let n_conv = self.model.convs.len();
        let old: Vec<(u64, usize, f64)> = self.items.iter().map(|i| (i.id, i.conv, i.front)).collect();
        let mut moved = vec![false; self.items.len()];
        let mut removed: Vec<(usize, Next)> = vec![];
        let mut back_moves: Vec<(usize, usize)> = vec![];
        let mut joins: Vec<(usize, usize)> = vec![];
        for c in 0..n_conv {
            if self.model.convs[c].v < 0.0 {
                // marcia indietro: dalla coda più arretrata verso l'inizio del nastro
                let mut idx: Vec<usize> = (0..self.items.len()).filter(|&i| self.items[i].conv == c && !moved[i]).collect();
                idx.sort_by(|a, b| (self.items[*a].front - self.items[*a].len).total_cmp(&(self.items[*b].front - self.items[*b].len)));
                let conv = &self.model.convs[c];
                let (v, gap, back) = (conv.v, conv.gap, conv.back);
                let back_room = match back {
                    Next::Conv(n) => {
                        let g = self.model.convs[n].gap;
                        let bl = self.model.convs[n].len;
                        // spazio libero alla fine del nastro a monte
                        Some(bl - self.items.iter().filter(|i| i.conv == n).map(|i| i.front + g).fold(0.0, f64::max))
                    }
                    Next::Sink(_) | Next::Out => Some(f64::INFINITY),
                    _ => None,
                };
                let mut floor = match back_room {
                    Some(r) => -r,
                    None => 0.0,
                };
                for &i in &idx {
                    let it = &mut self.items[i];
                    it.prev = None;
                    if !it.jammed {
                        let rear = it.front - it.len;
                        let want = rear + v * dt;
                        let nr = want.max(floor).min(rear);
                        it.front = nr + it.len;
                    }
                    floor = it.front + gap;
                    moved[i] = true;
                    if it.front - it.len < -EPS && back_room.is_some() {
                        back_moves.push((i, c));
                    }
                }
                continue;
            }
            let mut idx: Vec<usize> = (0..self.items.len()).filter(|&i| self.items[i].conv == c && !moved[i]).collect();
            idx.sort_by(|a, b| self.items[*b].front.total_cmp(&self.items[*a].front));
            let conv = &self.model.convs[c];
            let (len, gap) = (conv.len, conv.gap);
            // code delle unità a cavallo che arrivano da questo nastro
            let straddle = self.items.iter().filter(|i| i.prev == Some(c)).map(|i| len + i.front - i.len).fold(f64::INFINITY, f64::min);
            // uscita effettiva in fondo al nastro
            let exit = match conv.next {
                Next::Div(d) => self.model.divs[d].current.map(|o| self.model.divs[d].outputs[o].1).unwrap_or(Next::None),
                n => n,
            };
            let joining = self.model.convs[c].join;
            let space_next = match exit {
                Next::Conv(_) if joining.is_some() => Some(0.0),
                Next::Conv(n) if self.model.convs[n].table.is_some_and(|d| rotating[d]) => None,
                Next::Conv(n) => {
                    let g = self.model.convs[n].gap;
                    Some(self.items.iter().filter(|i| i.conv == n).map(|i| i.front - i.len - g).fold(self.model.convs[n].len, f64::min))
                }
                Next::Sink(_) | Next::Out => Some(f64::INFINITY),
                _ => None,
            };
            let mut ahead = straddle - gap;
            for &i in &idx {
                let it = &self.items[i];
                let ride = match it.prev {
                    Some(p) if it.front < it.len / 2.0 => self.model.convs[p].v,
                    _ => self.model.convs[c].v,
                };
                let mut limit = ahead;
                limit = limit.min(match space_next {
                    Some(sp) => len + sp,
                    None => len,
                });
                for s in self.model.stoppers.iter().filter(|s| s.conv == c && s.pos > 0.5) {
                    if it.front <= s.at + EPS {
                        limit = limit.min(s.at);
                    }
                }
                // trasferimento alzato: l'unità si ferma centrata sul modulo
                for tr in self.model.transfers.iter().filter(|x| x.conv == c && x.pos >= 1.0 - EPS) {
                    let stop = tr.at + it.len / 2.0;
                    if it.front <= stop + EPS {
                        limit = limit.min(stop);
                    }
                }
                // spintore fuori: sbarra il nastro
                for p in self.model.pushers.iter().filter(|p| p.conv == c && p.pos > 0.05) {
                    if it.front <= p.at + EPS {
                        limit = limit.min(p.at);
                    }
                }
                // macchina: sosta di lavorazione a metà nastro
                let dwell = self.model.convs[c].dwell;
                let mut start_dwell = false;
                if dwell > 0.0 && it.done != Some(c) {
                    let stop = len / 2.0 + it.len / 2.0;
                    match it.dwell {
                        Some((dc, until)) if dc == c && t >= until => {}
                        _ if it.front <= stop + EPS => {
                            limit = limit.min(stop);
                            start_dwell = it.dwell.is_none_or(|(dc, _)| dc != c) && it.front >= stop - 1e-3;
                        }
                        _ => {}
                    }
                }
                let it = &mut self.items[i];
                if start_dwell {
                    it.dwell = Some((c, t + dwell));
                }
                if let Some((dc, until)) = it.dwell
                    && dc == c
                    && t >= until
                {
                    it.done = Some(c);
                    it.dwell = None;
                }
                if !it.jammed {
                    let want = it.front + ride * dt;
                    it.front = want.min(limit).max(it.front);
                }
                if it.prev.is_some() && it.front >= it.len {
                    it.prev = None;
                }
                ahead = it.front - it.len - gap;
                moved[i] = true;
                // passaggio al componente successivo
                match exit {
                    Next::Conv(n) if joining.is_some() && it.front >= len - 1e-3 => joins.push((i, n)),
                    Next::Conv(n) if it.front > len + EPS => {
                        it.front -= len;
                        it.conv = n;
                        it.prev = Some(c);
                    }
                    Next::Sink(_) | Next::Out if it.front - it.len / 2.0 >= len => removed.push((i, exit)),
                    _ => {}
                }
            }
        }
        // immissione su un merge: l'unità in fondo all'infeed entra a metà del successivo appena c'è un varco
        for (i, n) in joins {
            let x = match self.model.convs[self.items[i].conv].join {
                Some(x) => x,
                None => continue,
            };
            let (l, g) = (self.items[i].len, self.model.convs[n].gap);
            let (lo, hi) = ((x - l / 2.0).max(0.0), (x + l / 2.0).min(self.model.convs[n].len));
            let free = self.items.iter().enumerate().all(|(k, o)| {
                k == i || !((o.conv == n && o.front + g > lo && o.front - o.len - g < hi) || (o.prev == Some(n) && o.front < o.len && hi + g > self.model.convs[n].len - (o.len - o.front)))
            });
            if free {
                let it = &mut self.items[i];
                it.conv = n;
                it.prev = None;
                it.front = hi;
                it.dwell = None;
                it.done = None;
            }
        }
        // marcia indietro: passaggio al componente a monte
        let mut gone = vec![];
        for (i, c) in back_moves {
            match self.model.convs[c].back {
                Next::Conv(n) => {
                    let it = &mut self.items[i];
                    it.front = self.model.convs[n].len;
                    it.conv = n;
                    it.dwell = None;
                    it.done = None;
                }
                Next::Sink(si) => {
                    self.model.sinks[si].received += 1;
                    gone.push(i);
                }
                Next::Out => gone.push(i),
                _ => {}
            }
        }
        gone.sort_unstable_by(|a, b| b.cmp(a));
        for i in gone {
            self.items.remove(i);
            self.stats.delivered += 1;
        }
        // trasferimenti: unità centrata sul modulo alzato → laterale o rotazione
        for ti in 0..self.model.transfers.len() {
            let tr = &self.model.transfers[ti];
            if tr.pos < 1.0 - EPS {
                continue;
            }
            let (c, at) = (tr.conv, tr.at);
            let centered = self.items.iter().position(|i| i.conv == c && i.prev.is_none() && ((i.front - i.len / 2.0) - at).abs() < 0.01);
            let Some(k) = centered else {
                self.model.transfers[ti].busy = None;
                continue;
            };
            let id = self.items[k].id;
            let tr = &mut self.model.transfers[ti];
            if tr.busy.is_none_or(|(b, _)| b != id) {
                tr.busy = Some((id, t));
            }
            let since = tr.busy.map(|(_, t0)| t0).unwrap_or(t);
            if t - since < tr.transfer_s {
                continue;
            }
            if tr.rotate {
                if tr.rotated != Some(id) {
                    tr.rotated = Some(id);
                    tr.done += 1;
                    let it = &mut self.items[k];
                    std::mem::swap(&mut it.len, &mut it.width);
                    it.front = at + it.len / 2.0;
                }
                continue;
            }
            let (next, turn) = (tr.next, tr.turn_item);
            let it = &self.items[k];
            let (l, w) = if turn { (it.len, it.width) } else { (it.width, it.len) };
            match next {
                Next::Conv(n) => {
                    let g = self.model.convs[n].gap;
                    let free = self.items.iter().filter(|i| i.conv == n).map(|i| i.front - i.len - g).fold(self.model.convs[n].len, f64::min);
                    if free >= l {
                        let it = &mut self.items[k];
                        it.conv = n;
                        it.prev = None;
                        it.len = l;
                        it.width = w;
                        it.front = l;
                        it.dwell = None;
                        it.done = None;
                        self.model.transfers[ti].busy = None;
                        self.model.transfers[ti].done += 1;
                    }
                }
                Next::Sink(_) | Next::Out => {
                    self.items.remove(k);
                    self.stats.delivered += 1;
                    if let Next::Sink(si) = next {
                        self.model.sinks[si].received += 1;
                    }
                    self.model.transfers[ti].busy = None;
                    self.model.transfers[ti].done += 1;
                }
                _ => {}
            }
        }
        // spintori: a metà corsa spingono l'unità davanti fuori dal nastro
        for pi in pushes {
            let (c, at) = (self.model.pushers[pi].conv, self.model.pushers[pi].at);
            let Some(k) = self.items.iter().position(|i| i.conv == c && i.front - i.len <= at + EPS && at <= i.front + EPS) else { continue };
            let next = self.model.pushers[pi].next;
            let it = self.items[k].clone();
            let ok = match next {
                Next::Conv(n) => {
                    let g = self.model.convs[n].gap;
                    let free = self.items.iter().filter(|i| i.conv == n).map(|i| i.front - i.len - g).fold(self.model.convs[n].len, f64::min);
                    if free >= it.width {
                        let x = &mut self.items[k];
                        x.conv = n;
                        x.prev = None;
                        std::mem::swap(&mut x.len, &mut x.width);
                        x.front = x.len;
                        x.dwell = None;
                        x.done = None;
                        true
                    } else {
                        self.items[k].jammed = true;
                        self.note(format!("{}: spinta su {} occupato, unità {} incastrata", self.model.pushers[pi].key, self.model.convs[n].key, it.id));
                        false
                    }
                }
                Next::Sink(si) => {
                    self.items.remove(k);
                    self.model.sinks[si].received += 1;
                    self.stats.delivered += 1;
                    true
                }
                _ => {
                    self.items.remove(k);
                    self.stats.removed += 1;
                    true
                }
            };
            if ok {
                let p = &mut self.model.pushers[pi];
                p.pushed += 1;
                if !p.count_tag.is_empty() {
                    p.count = (p.count + 1) % 32768;
                    let (tg, v) = (p.count_tag.clone(), p.count);
                    self.put(&mut out, &tg, Value::Int(v));
                }
            }
        }
        // sensori a passaggio: scanner (fronte che supera la posizione)
        let mut reads = vec![];
        for (k, it) in self.items.iter().enumerate() {
            let (_, oc, of) = old.iter().find(|o| o.0 == it.id).copied().unwrap_or((it.id, it.conv, it.front));
            let of = if oc != it.conv { of - self.model.convs[oc].len } else { of };
            for (si, s) in self.model.scanners.iter().enumerate() {
                if s.conv == it.conv && of < s.at && it.front >= s.at {
                    reads.push((si, k));
                }
            }
        }
        for (si, k) in reads {
            let it = self.items[k].clone();
            let s = &self.model.scanners[si];
            let noread = s.force_noread || it.code.is_empty() || (s.noread_pct > 0.0 && self.rng.random_range(0.0..100.0) < s.noread_pct);
            let code = if noread { s.noread_text.clone() } else { it.code.clone() };
            let (ct, wt, nt, ws) = (s.code_tag.clone(), s.weight_tag.clone(), s.count_tag.clone(), s.weight_scale);
            let s = &mut self.model.scanners[si];
            s.reads += 1;
            s.count = (s.count + 1) % 32768;
            s.last_code = code.clone();
            let count = s.count;
            self.stats.reads += 1;
            if noread {
                self.stats.noreads += 1;
            }
            // dati prima, contatore per ultimo (il PLC vede la lettura completa)
            self.written.remove(&ct);
            self.put(&mut out, &ct, Value::Str(code));
            if !wt.is_empty() {
                self.written.remove(&wt);
                self.put(&mut out, &wt, Value::Float((it.weight * ws * 100.0).round() / 100.0));
            }
            if !nt.is_empty() {
                self.put(&mut out, &nt, Value::Int(count));
            }
        }
        // uscite dall'impianto
        removed.sort_by_key(|r| std::cmp::Reverse(r.0));
        for (i, n) in removed {
            let it = self.items.remove(i);
            self.stats.delivered += 1;
            if let Next::Sink(k) = n {
                let s = &mut self.model.sinks[k];
                s.received += 1;
                if !s.count_tag.is_empty() {
                    s.count = (s.count + 1) % 32768;
                    let (tg, v) = (s.count_tag.clone(), s.count);
                    self.put(&mut out, &tg, Value::Int(v));
                }
                let _ = it;
            }
        }

        // --- sensori di presenza
        for p in 0..self.model.photos.len() {
            let ph = &self.model.photos[p];
            let covered = ph.stuck.unwrap_or_else(|| self.covers(ph.conv, ph.at));
            let ph = &mut self.model.photos[p];
            ph.state = covered;
            let (tg, v) = (ph.tag.clone(), covered != ph.invert);
            self.put(&mut out, &tg, Value::Bool(v));
        }
        // --- retroazione velocità
        let mut fbs = vec![];
        for c in &mut self.model.convs {
            if c.fb.is_empty() {
                continue;
            }
            let v = c.v * c.fb_scale;
            let step = (c.vmax * c.fb_scale * 0.02).max(1e-3);
            if c.last_fb.is_nan() || (v - c.last_fb).abs() >= step || (v == 0.0 && c.last_fb != 0.0) {
                c.last_fb = v;
                fbs.push((c.fb.clone(), Value::Float((v * 100.0).round() / 100.0)));
            }
        }
        for (tg, v) in fbs {
            self.put(&mut out, &tg, v);
        }
        // --- presenza sui trasferimenti
        let pres: Vec<(String, bool)> = self.model.transfers.iter().filter(|x| !x.presence.is_empty()).map(|x| (x.presence.clone(), self.covers(x.conv, x.at))).collect();
        for (tg, v) in pres {
            self.put(&mut out, &tg, Value::Bool(v));
        }
        // --- fluidi
        for (tg, v) in self.model.fl.step(dt, read) {
            self.put(&mut out, &tg, v);
        }
        // --- strumenti
        let mut iw = vec![];
        for ins in &mut self.model.instruments {
            if let Some(v) = self.model.fl.measure(&ins.target, &ins.what) {
                let v = v * ins.scale;
                if ins.last.is_nan() || (v - ins.last).abs() >= (ins.scale.abs() * 0.001).max(1e-4) {
                    ins.last = v;
                    iw.push((ins.tag.clone(), Value::Float((v * 1000.0).round() / 1000.0)));
                }
            }
        }
        for (tg, v) in iw {
            self.put(&mut out, &tg, v);
        }
        // --- meccanismi: assi, cilindri, pinze
        let mut mw = vec![];
        let grips = self.model.mech.step(dt, read, &mut mw);
        for (tg, v) in mw {
            self.put(&mut out, &tg, v);
        }
        for g in grips {
            self.grip(g);
        }
        // --- trasloelevatori
        for ci in 0..self.model.cranes.len() {
            let mut w = vec![];
            if let Some(tr) = self.model.cranes[ci].step(ci, dt, read, &mut w) {
                self.crane_transfer(tr);
            }
            for (tg, v) in w {
                self.put(&mut out, &tg, v);
            }
        }
        out
    }

    /// Prelievo o deposito di un traslo al P&D: prende l'unità in fondo al nastro, o la
    /// mette all'inizio del nastro (lato 1 = nastro di ingresso, lato 2 = di uscita).
    fn crane_transfer(&mut self, tr: crane::Transfer) {
        let c = &self.model.cranes[tr.crane];
        let Some(conv) = (if tr.side == 0 { c.pd_in } else { c.pd_out }) else { return };
        let len = self.model.convs[conv].len;
        if tr.pick {
            let at_end = self.items.iter().position(|i| i.conv == conv && i.front >= len - 0.05 && !i.jammed);
            match at_end {
                Some(k) => {
                    let it = self.items.remove(k);
                    let cr = &mut self.model.cranes[tr.crane];
                    cr.load_dims = (it.len, it.width, it.color.clone(), it.material.clone(), it.weight);
                    cr.complete(true, true, it.code, "");
                }
                None => self.model.cranes[tr.crane].complete(true, false, String::new(), ""),
            }
        } else {
            let (l, w, color, material, weight) = self.model.cranes[tr.crane].load_dims.clone();
            let free = self.items.iter().filter(|i| i.conv == conv).map(|i| i.front - i.len).fold(f64::INFINITY, f64::min);
            if free < l {
                self.model.cranes[tr.crane].complete(false, false, String::new(), "deposito sul P&D di uscita occupato");
                return;
            }
            let code = self.model.cranes[tr.crane].load_code.clone();
            let id = self.next_id;
            self.next_id += 1;
            self.items.push(Item { id, conv, front: l, len: l, width: w, code, weight, material, color, prev: None, jammed: false, born: self.t, dwell: None, done: None });
            self.model.cranes[tr.crane].complete(false, true, String::new(), "");
        }
        let _ = tr.col;
    }

    /// Presa o rilascio di una pinza nel punto (x, y) della vista.
    fn grip(&mut self, g: mech::Grip) {
        // nastro sotto il punto: (indice, posizione in m)
        let under = |s: &Sim| -> Option<(usize, f64)> {
            s.model.convs.iter().enumerate().filter(|(_, c)| c.view == g.view).find_map(|(i, c)| {
                let (sp, d) = c.geo.project(g.x, g.y);
                (d <= c.geo.h / 2.0 + 2.0 && sp >= -2.0 && sp <= c.geo.w + 2.0).then(|| (i, (sp / c.geo.ppm).clamp(0.0, c.len)))
            })
        };
        let key = self.model.mech.grippers[g.gripper].key.clone();
        if g.pick {
            // prima le unità appoggiate, poi quelle sui nastri
            if let Some(k) = self.loose.iter().position(|(it, v, x, y, _)| v == &g.view && (x - g.x).hypot(y - g.y) <= 20.0_f64.max(it.len * 30.0)) {
                let (it, ..) = self.loose.remove(k);
                self.held.insert(g.gripper, it);
            } else if let Some((c, s)) = under(self)
                && let Some(k) = self.items.iter().position(|i| i.conv == c && i.front - i.len <= s + EPS && s <= i.front + EPS)
            {
                let it = self.items.remove(k);
                self.held.insert(g.gripper, it);
            } else {
                return;
            }
            self.model.mech.grippers[g.gripper].holding = true;
            let code = self.held[&g.gripper].code.clone();
            self.note(format!("{key}: presa {code}"));
            return;
        }
        let Some(mut it) = self.held.remove(&g.gripper) else { return };
        self.model.mech.grippers[g.gripper].holding = false;
        if let Some((c, s)) = under(self) {
            let conv = &self.model.convs[c];
            let (lo, hi) = (s - it.len / 2.0, s + it.len / 2.0);
            let free = self.items.iter().filter(|i| i.conv == c).all(|i| i.front + conv.gap <= lo || i.front - i.len - conv.gap >= hi);
            if free && lo >= -EPS && hi <= conv.len + EPS {
                it.conv = c;
                it.prev = None;
                it.front = hi;
                it.dwell = None;
                it.done = None;
                self.note(format!("{key}: deposito {} su {}", it.code, conv.key));
                self.items.push(it);
                return;
            }
        }
        let (_, x, y, a) = self.model.mech.gripper_pose(g.gripper);
        self.note(format!("{key}: deposito {} fuori dai nastri", it.code));
        self.loose.push((it, g.view, x, y, a));
    }

    /// Un punto del nastro `c` è occupato da un'unità (anche a cavallo con il successivo)?
    fn covers(&self, c: usize, x: f64) -> bool {
        let len = self.model.convs[c].len;
        self.items.iter().any(|i| {
            (i.conv == c && i.front - i.len <= x + EPS && x <= i.front + EPS) || (i.prev == Some(c) && i.front < i.len && x >= len - (i.len - i.front) - EPS)
        })
    }

    /// Posizione di un'unità sulla vista: (vista, x, y, angolo, lunghezza px, larghezza px).
    fn pose(&self, it: &Item) -> (String, f64, f64, f64, f64, f64) {
        let mut c = &self.model.convs[it.conv];
        let mut s = it.front - it.len / 2.0;
        if s < 0.0
            && let Some(p) = it.prev
        {
            c = &self.model.convs[p];
            s += c.len;
        }
        let (mut x, mut y) = c.geo.at(s);
        let mut a = c.geo.angle_at(s);
        // tavola rotante: il piano (con le unità) ruota attorno al centro
        if let Some(d) = c.table {
            let ang = self.model.divs[d].angle_now;
            let (sn, cs) = ang.to_radians().sin_cos();
            let (dx, dy) = (x - c.geo.cx, y - c.geo.cy);
            x = c.geo.cx + dx * cs - dy * sn;
            y = c.geo.cy + dx * sn + dy * cs;
            a += ang;
        }
        (c.view.clone(), x, y, a, it.len * c.geo.ppm, it.width * c.geo.ppm)
    }

    fn frame(&self) -> J {
        let mut views: BTreeMap<String, Vec<J>> = BTreeMap::new();
        let r = |f: f64| (f * 10.0).round() / 10.0;
        for it in &self.items {
            let (v, x, y, a, l, w) = self.pose(it);
            views.entry(v).or_default().push(json!([it.id, r(x), r(y), r(a), r(l), r(w), it.color, it.jammed, it.code]));
        }
        // unità in pinza e appoggiate: dimensioni con la scala della prima vista nota (px/m dei nastri della vista)
        let ppm_of = |view: &str| self.model.convs.iter().find(|c| c.view == view).map(|c| c.geo.ppm).unwrap_or(100.0);
        for (gi, it) in &self.held {
            let (v, x, y, a) = self.model.mech.gripper_pose(*gi);
            let k = ppm_of(&v);
            views.entry(v).or_default().push(json!([it.id, r(x), r(y), r(a), r(it.len * k), r(it.width * k), it.color, false, it.code]));
        }
        for (it, v, x, y, a) in &self.loose {
            let k = ppm_of(v);
            views.entry(v.clone()).or_default().push(json!([it.id, r(*x), r(*y), r(*a), r(it.len * k), r(it.width * k), it.color, false, it.code]));
        }
        let mut mech: BTreeMap<String, Vec<J>> = BTreeMap::new();
        self.model.mech.frame(&mut mech);
        let mut tables: BTreeMap<String, Vec<J>> = BTreeMap::new();
        for c in &self.model.convs {
            if let Some(d) = c.table {
                let (view, id) = c.key.split_once('/').unwrap_or(("", ""));
                tables.entry(view.to_string()).or_default().push(json!([id, r(self.model.divs[d].angle_now)]));
            }
        }
        let mut acts: BTreeMap<String, Vec<J>> = BTreeMap::new();
        for (key, p) in self.model.transfers.iter().map(|x| (&x.key, x.pos)).chain(self.model.pushers.iter().map(|x| (&x.key, x.pos))).chain(self.model.stoppers.iter().map(|x| (&x.key, x.pos))) {
            if p > 0.0 {
                let (view, id) = key.split_once('/').unwrap_or(("", ""));
                acts.entry(view.to_string()).or_default().push(json!([id, (p * 100.0).round() / 100.0]));
            }
        }
        let mut flows: BTreeMap<String, Vec<J>> = BTreeMap::new();
        self.model.fl.flows(&mut flows);
        let mut cranes: BTreeMap<String, Vec<J>> = BTreeMap::new();
        for c in &self.model.cranes {
            c.frame(&mut cranes);
        }
        let mut rev: BTreeMap<String, Vec<J>> = BTreeMap::new();
        for c in self.model.convs.iter().filter(|c| c.v < 0.0) {
            let (view, id) = c.key.split_once('/').unwrap_or(("", ""));
            rev.entry(view.to_string()).or_default().push(json!(id));
        }
        json!({"running": self.running, "paused": self.paused, "t": (self.t * 10.0).round() / 10.0, "views": views, "flows": flows, "cranes": cranes, "mech": mech, "tables": tables, "acts": acts, "rev": rev})
    }

    fn status(&self) -> J {
        let m = &self.model;
        let conv_key = |i: usize| m.convs.get(i).map(|c| c.key.clone()).unwrap_or_default();
        let next_s = |n: Next| match n {
            Next::Conv(i) => conv_key(i),
            Next::Div(i) => m.divs[i].key.clone(),
            Next::Sink(i) => m.sinks[i].key.clone(),
            Next::Out => "(uscita)".into(),
            Next::None => String::new(),
        };
        let mut comps = vec![];
        for c in &m.convs {
            let n = self.items.iter().filter(|i| m.convs.get(i.conv).is_some_and(|x| x.key == c.key)).count();
            comps.push(json!({"key": c.key, "kind": "conveyor", "len": c.len, "vmax": c.vmax, "v": (c.v * 1000.0).round() / 1000.0, "failed": c.failed, "items": n, "next": next_s(c.next), "run": c.run, "join": c.join}));
        }
        for p in &m.photos {
            comps.push(json!({"key": p.key, "kind": "photocell", "on": conv_key(p.conv), "at": p.at, "state": p.state, "stuck": p.stuck, "tag": p.tag}));
        }
        for s in &m.scanners {
            comps.push(json!({"key": s.key, "kind": "scanner", "on": conv_key(s.conv), "at": s.at, "reads": s.reads, "last": s.last_code, "noread": s.force_noread, "noread_pct": s.noread_pct}));
        }
        for d in &m.divs {
            comps.push(json!({"key": d.key, "kind": "diverter", "cmd": d.cmd, "current": d.current.map(|o| d.outputs[o].0.clone()), "stuck": d.stuck,
                "outputs": d.outputs.iter().map(|(v, n)| json!({"value": v, "next": next_s(*n)})).collect::<Vec<_>>()}));
        }
        for s in &m.sources {
            comps.push(json!({"key": s.key, "kind": "source", "on": conv_key(s.conv), "spawned": s.spawned, "interval": [s.imin, s.imax], "enabled": s.enabled,
                "materials": s.mats.iter().map(|i| m.mats[*i].name.clone()).collect::<Vec<_>>()}));
        }
        for s in &m.sinks {
            comps.push(json!({"key": s.key, "kind": "sink", "received": s.received}));
        }
        for s in &m.stoppers {
            comps.push(json!({"key": s.key, "kind": "stopper", "on": conv_key(s.conv), "at": s.at, "pos": s.pos, "stuck": s.stuck}));
        }
        for x in &m.transfers {
            comps.push(json!({"key": x.key, "kind": "transfer", "on": conv_key(x.conv), "at": x.at, "pos": x.pos, "mode": if x.rotate { "rotate" } else { "divert" }, "next": next_s(x.next), "done": x.done, "stuck": x.stuck}));
        }
        for x in &m.pushers {
            comps.push(json!({"key": x.key, "kind": "pusher", "on": conv_key(x.conv), "at": x.at, "pos": x.pos, "next": next_s(x.next), "pushed": x.pushed, "stuck": x.stuck}));
        }
        for c in m.convs.iter().filter(|c| c.table.is_some()) {
            let d = &m.divs[c.table.unwrap_or(0)];
            comps.push(json!({"key": c.key, "kind": "turntable", "angle": d.angle_now, "cmd": d.cmd, "current": d.current.map(|o| d.outputs[o].0.clone())}));
        }
        for x in &m.instruments {
            comps.push(json!({"key": x.key, "kind": "instrument", "on": x.target, "measure": x.what, "value": x.last}));
        }
        m.fl.status(&mut comps);
        m.mech.status(&mut comps);
        for c in &m.cranes {
            c.status(&mut comps);
        }
        let items: Vec<J> = self
            .items
            .iter()
            .map(|i| json!({"id": i.id, "code": i.code, "material": i.material, "weight": i.weight, "on": conv_key(i.conv), "front": (i.front * 1000.0).round() / 1000.0, "jammed": i.jammed, "age": ((self.t - i.born) * 10.0).round() / 10.0}))
            .collect();
        json!({
            "running": self.running, "paused": self.paused, "t": self.t, "speed": self.speed, "cycle_us": self.cycle_us, "started": self.started,
            "errors": m.errors, "components": comps, "items": items, "stats": self.stats, "materials": m.mats,
            "write_errors": self.write_errors, "last_error": self.last_error,
            "log": self.log.iter().rev().take(50).map(|(t, s)| json!({"t": (t * 10.0).round() / 10.0, "text": s})).collect::<Vec<_>>(),
        })
    }
}

fn fill_counter(p: &str, n: u64) -> String {
    if let Some(i) = p.find("{n")
        && let Some(j) = p[i..].find('}')
    {
        let spec = &p[i + 2..i + j];
        let width: usize = spec.trim_start_matches(':').parse().unwrap_or(0);
        return format!("{}{:0width$}{}", &p[..i], n, &p[i + j + 1..], width = width);
    }
    p.to_string()
}

// ------------------------------------------------------------------ servizio

/// Motore fisico condiviso (stato dietro un mutex sincrono: il passo è breve).
pub struct Physics {
    sim: Mutex<Option<Sim>>,
    dirty: AtomicBool,
}

impl Default for Physics {
    fn default() -> Self {
        Self { sim: Mutex::new(None), dirty: AtomicBool::new(true) }
    }
}

impl Physics {
    /// Viste o progetto cambiati: il modello verrà ricompilato al prossimo passo.
    pub fn invalidate(&self) {
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn ensure(&self, app: &AppState) {
        if !self.dirty.swap(false, Ordering::Relaxed) && self.sim.lock().unwrap().is_some() {
            return;
        }
        let model = Model::build(&app.cfg(), &app.db, &app.views_dir);
        let mut g = self.sim.lock().unwrap();
        match g.as_mut() {
            Some(s) => s.replace_model(model),
            None => *g = Some(Sim::new(model)),
        }
    }

    pub fn status(&self, app: &AppState) -> J {
        self.ensure(app);
        self.sim.lock().unwrap().as_ref().map(Sim::status).unwrap_or(J::Null)
    }

    pub fn running(&self) -> bool {
        self.sim.lock().unwrap().as_ref().is_some_and(|s| s.running)
    }

    /// Comandi: start, stop, pause, resume, reset, speed.
    pub fn command(&self, app: &AppState, cmd: &str, arg: &J) -> anyhow::Result<String> {
        self.ensure(app);
        let ts_tag = app.cfg().project.physics.time_scale_tag.clone();
        let mut g = self.sim.lock().unwrap();
        let s = g.as_mut().unwrap();
        let msg = match cmd {
            "start" => {
                if !s.model.errors.is_empty() && s.model.convs.is_empty() && s.model.fl.is_empty() && s.model.cranes.is_empty() {
                    anyhow::bail!("modello fisico vuoto o non valido: {}", s.model.errors.join("; "));
                }
                if s.running {
                    anyhow::bail!("la simulazione è già in corso");
                }
                if !ts_tag.is_empty() {
                    s.pending.push((ts_tag.clone(), Value::Int((s.speed * 100.0).round() as i64)));
                }
                s.running = true;
                s.paused = false;
                s.written.clear(); // al primo passo scrive tutti i sensori
                s.started = Some(crate::tagdb::now_ms());
                "simulazione avviata".to_string()
            }
            "stop" => {
                s.running = false;
                s.paused = false;
                s.started = None;
                "simulazione arrestata".to_string()
            }
            "pause" => {
                s.paused = true;
                "simulazione in pausa".to_string()
            }
            "resume" => {
                s.paused = false;
                "simulazione ripresa".to_string()
            }
            "reset" => {
                s.reset_items();
                "unità rimosse, tempo azzerato".to_string()
            }
            "speed" => {
                let f = arg.get("factor").and_then(J::as_f64).unwrap_or(1.0);
                if !(0.1..=20.0).contains(&f) {
                    anyhow::bail!("fattore tempo fuori dai limiti (0,1–20)");
                }
                s.speed = f;
                if !ts_tag.is_empty() {
                    s.pending.push((ts_tag.clone(), Value::Int((f * 100.0).round() as i64)));
                }
                format!("fattore tempo ×{f}")
            }
            _ => anyhow::bail!("comando sconosciuto: {cmd}"),
        };
        s.note(msg.clone());
        Ok(msg)
    }

    /// Guasti e interventi: jam/unjam/remove (unità), photocell, conveyor, diverter,
    /// scanner, stopper, source, spawn, clear.
    pub fn inject(&self, app: &AppState, req: &J) -> anyhow::Result<String> {
        self.ensure(app);
        let mut g = self.sim.lock().unwrap();
        let s = g.as_mut().unwrap();
        let action = req.get("action").and_then(J::as_str).unwrap_or_default();
        let key = req.get("key").and_then(J::as_str).unwrap_or_default();
        let flag = |k: &str| req.get(k).and_then(J::as_bool).unwrap_or(false);
        let item = req.get("item").and_then(J::as_u64);
        let find = |v: &[String]| v.iter().position(|k| k == key).ok_or_else(|| anyhow::anyhow!("componente '{key}' non trovato"));
        let m = &mut s.model;
        let msg = match action {
            "jam" | "unjam" | "remove" => {
                let id = item.ok_or_else(|| anyhow::anyhow!("unità non indicata"))?;
                let i = s.items.iter().position(|x| x.id == id).ok_or_else(|| anyhow::anyhow!("unità {id} non trovata"))?;
                match action {
                    "jam" => s.items[i].jammed = true,
                    "unjam" => s.items[i].jammed = false,
                    _ => {
                        s.items.remove(i);
                        s.stats.removed += 1;
                    }
                }
                format!("unità {id}: {}", match action { "jam" => "incastrata", "unjam" => "liberata", _ => "rimossa" })
            }
            "photocell" => {
                let i = find(&m.photos.iter().map(|x| x.key.clone()).collect::<Vec<_>>())?;
                m.photos[i].stuck = req.get("stuck").and_then(J::as_bool);
                format!("{key}: {}", match m.photos[i].stuck { Some(true) => "bloccata occupata", Some(false) => "bloccata libera", None => "normale" })
            }
            "conveyor" => {
                let i = find(&m.convs.iter().map(|x| x.key.clone()).collect::<Vec<_>>())?;
                m.convs[i].failed = flag("failed");
                format!("{key}: {}", if m.convs[i].failed { "motore in avaria" } else { "motore ripristinato" })
            }
            "diverter" => {
                let i = find(&m.divs.iter().map(|x| x.key.clone()).collect::<Vec<_>>())?;
                m.divs[i].stuck = flag("stuck");
                format!("{key}: {}", if m.divs[i].stuck { "bloccato" } else { "sbloccato" })
            }
            "scanner" => {
                let i = find(&m.scanners.iter().map(|x| x.key.clone()).collect::<Vec<_>>())?;
                m.scanners[i].force_noread = flag("noread");
                if let Some(p) = req.get("noread_pct").and_then(J::as_f64) {
                    m.scanners[i].noread_pct = p.clamp(0.0, 100.0);
                }
                format!("{key}: {}", if m.scanners[i].force_noread { "nessuna lettura (guasto)" } else { "lettura normale" })
            }
            "stopper" => {
                let i = find(&m.stoppers.iter().map(|x| x.key.clone()).collect::<Vec<_>>())?;
                m.stoppers[i].stuck = flag("stuck");
                format!("{key}: {}", if m.stoppers[i].stuck { "bloccato" } else { "sbloccato" })
            }
            "source" => {
                let i = find(&m.sources.iter().map(|x| x.key.clone()).collect::<Vec<_>>())?;
                let src = &mut m.sources[i];
                src.enabled = req.get("enabled").and_then(J::as_bool);
                if let Some(a) = req.get("interval_min").and_then(J::as_f64) {
                    src.imin = a.max(0.05);
                    src.imax = src.imax.max(src.imin);
                }
                if let Some(b) = req.get("interval_max").and_then(J::as_f64) {
                    src.imax = b.max(src.imin);
                }
                format!("{key}: {} · ogni {}–{} s", match src.enabled { Some(true) => "forzata attiva", Some(false) => "ferma", None => "automatica" }, src.imin, src.imax)
            }
            "spawn" => {
                let i = find(&m.sources.iter().map(|x| x.key.clone()).collect::<Vec<_>>())?;
                let src = &mut m.sources[i];
                src.next_at = s.t;
                let code = req.get("code").and_then(J::as_str).unwrap_or_default().to_string();
                if !code.is_empty() {
                    src.barcodes = vec![code];
                    src.pattern = None;
                }
                format!("{key}: nuova unità richiesta")
            }
            "clear" => {
                s.reset_items();
                "tutte le unità rimosse".into()
            }
            "crane" => {
                let c = m.cranes.iter_mut().find(|c| c.key_matches(key)).ok_or_else(|| anyhow::anyhow!("traslo '{key}' non trovato"))?;
                c.inject(req)?
            }
            "set_pos" => match m.mech.inject(action, key, req) {
                Some(r) => r?,
                None => anyhow::bail!("asse '{key}' non trovato"),
            },
            other => match m.fl.inject(other, key, req) {
                Some(r) => r?,
                None => anyhow::bail!("intervento sconosciuto: {action}"),
            },
        };
        s.note(msg.clone());
        Ok(msg)
    }
}

/// Task della simulazione: passo fisso, scritture dei sensori in un task separato
/// (in ordine), heartbeat e attivo per il PLC, fotogrammi per l'HMI.
pub async fn run(app: Arc<AppState>) {
    let (tx, mut rx) = mpsc::unbounded_channel::<(String, Value)>();
    {
        let app = app.clone();
        tokio::spawn(async move {
            while let Some((tag, v)) = rx.recv().await {
                if let Err(e) = app.db.write_ext(&tag, v, true).await {
                    let mut g = app.physics.sim.lock().unwrap();
                    if let Some(s) = g.as_mut() {
                        s.write_errors += 1;
                        s.last_error = Some(format!("{tag}: {e:#}"));
                    }
                }
            }
        });
    }
    app.physics.ensure(&app);
    if app.cfg().project.physics.autostart {
        let _ = app.physics.command(&app, "start", &J::Null);
    }
    let mut last = Instant::now();
    let mut last_frame = Instant::now();
    let mut last_hb = Instant::now();
    let mut hb: i64 = 0;
    let mut was_running = false;
    loop {
        let ph: PhysicsCfg = app.cfg().project.physics.clone();
        tokio::time::sleep(Duration::from_millis(ph.step_ms.max(5))).await;
        app.physics.ensure(&app);
        let now = Instant::now();
        let real_dt = (now - last).as_secs_f64().min(0.25);
        last = now;
        let mut writes = vec![];
        let mut frame = None;
        {
            let mut g = app.physics.sim.lock().unwrap();
            let Some(s) = g.as_mut() else { continue };
            let running = s.running;
            if running && !s.paused {
                let t0 = Instant::now();
                let db = app.db.clone();
                let read = move |t: &str| if t.is_empty() { Value::Bool(false) } else { db.value(t) };
                // passi interni da al massimo 20 ms simulati (stabilità ad alto fattore tempo)
                let mut left = real_dt * s.speed;
                while left > EPS {
                    let dt = left.min(0.02);
                    writes.extend(s.step(dt, &read));
                    left -= dt;
                }
                s.cycle_us = t0.elapsed().as_micros() as u64;
            }
            writes.append(&mut s.pending);
            if running != was_running {
                for t in tag_list(&ph.active_tag) {
                    writes.push((t, Value::Bool(running)));
                }
                was_running = running;
                frame = Some(s.frame());
            }
            if running && now - last_hb >= Duration::from_millis(500) {
                last_hb = now;
                hb = (hb + 1) % 32768;
                for t in tag_list(&ph.heartbeat_tag) {
                    writes.push((t, Value::Int(hb)));
                }
                // riscritto a ogni heartbeat: un PLC riavviato (o aggiunto dopo l'avvio) lo riceve
                for t in tag_list(&ph.active_tag) {
                    writes.push((t, Value::Bool(true)));
                }
            }
            if running && now - last_frame >= Duration::from_millis(100) {
                last_frame = now;
                frame = Some(s.frame());
            }
        }
        for w in writes {
            let _ = tx.send(w);
        }
        if let Some(f) = frame {
            let _ = app.events.send(Event::Physics(f));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv(key: &str, len: f64, next: Next) -> Conv {
        Conv {
            key: key.into(),
            view: "v".into(),
            len,
            vmax: 1.0,
            acc: 100.0,
            dec: 100.0,
            run: format!("{key}.Run"),
            sp: String::new(),
            sp_max: 100.0,
            fb: String::new(),
            fb_scale: 1.0,
            next,
            gap: 0.0,
            geo: Geo { ppm: 100.0, ux: 1.0, ..Default::default() },
            v: 0.0,
            failed: false,
            last_fb: f64::NAN,
            gravity: false,
            dwell: 0.0,
            table: None,
            rev_tag: String::new(),
            back: Next::None,
            join: None,
        }
    }

    fn sim() -> Sim {
        let mut m = Model { mats: vec![default_material()], ..Default::default() };
        // A (2 m) → deviatore → B (uscita "1") / C (uscita "2"); B e C escono a pozzi
        m.convs = vec![conv("A", 2.0, Next::Div(0)), conv("B", 1.0, Next::Sink(0)), conv("C", 1.0, Next::Out)];
        m.divs = vec![Div { key: "D".into(), pos_tag: "D.Pos".into(), outputs: vec![("1".into(), Next::Conv(1)), ("2".into(), Next::Conv(2))], switch_s: 0.2, fb_tag: String::new(), cmd: None, timer: 0.0, current: None, stuck: false, angles: vec![], angle_now: 0.0, rate: 0.0 }];
        m.sinks = vec![Sink { key: "S".into(), count_tag: "S.Count".into(), count: 0, received: 0 }];
        m.photos = vec![Photo { key: "PE_END".into(), conv: 0, at: 1.9, tag: "PE_END".into(), invert: false, stuck: None, state: false }];
        m.scanners = vec![Scanner { key: "SC".into(), conv: 0, at: 1.0, code_tag: "SC.Code".into(), count_tag: "SC.Count".into(), weight_tag: String::new(), weight_scale: 1.0, noread_pct: 0.0, noread_text: "NOREAD".into(), force_noread: false, count: 0, reads: 0, last_code: String::new() }];
        m.sources = vec![Source { key: "SRC".into(), conv: 0, imin: 100.0, imax: 100.0, mats: vec![0], barcodes: vec![], pattern: Some("PKG{n:3}".into()), enable: String::new(), max_items: None, next_at: 0.0, n: 0, spawned: 0, enabled: None }];
        let mut s = Sim::new(m);
        s.running = true;
        s
    }

    fn run_for(s: &mut Sim, secs: f64, tags: &HashMap<&str, Value>, out: &mut Vec<(String, Value)>) {
        let read = |t: &str| tags.get(t).cloned().unwrap_or(Value::Bool(false));
        let mut left = secs;
        while left > 1e-9 {
            out.extend(s.step(0.01, &read));
            left -= 0.01;
        }
    }

    #[test]
    fn transport_scan_divert_and_sink() {
        let mut s = sim();
        let mut tags: HashMap<&str, Value> = HashMap::new();
        let mut out = vec![];
        // nastro fermo: l'unità resta all'inizio
        run_for(&mut s, 1.0, &tags, &mut out);
        assert_eq!(s.items.len(), 1);
        assert!((s.items[0].front - 0.4).abs() < 1e-6);
        // marcia A, deviatore non posizionato: l'unità si ferma in fondo ad A
        tags.insert("A.Run", Value::Bool(true));
        run_for(&mut s, 3.0, &tags, &mut out);
        assert!((s.items[0].front - 2.0).abs() < 1e-6, "fermo in fondo: {}", s.items[0].front);
        assert!(out.contains(&("SC.Code".into(), Value::Str("PKG001".into()))), "barcode letto");
        assert!(out.contains(&("SC.Count".into(), Value::Int(1))));
        assert!(out.contains(&("PE_END".into(), Value::Bool(true))));
        // posizione 1 → B (fermo: l'unità resta a cavallo, la fotocellula resta occupata)
        tags.insert("D.Pos", Value::Int(1));
        run_for(&mut s, 0.5, &tags, &mut out);
        // B ferma: A spinge il collo finché metà è su B, poi si blocca a cavallo
        assert_eq!(s.items[0].conv, 1);
        assert!((s.items[0].front - 0.2).abs() < 0.02, "a cavallo: {}", s.items[0].front);
        assert!(s.covers(0, 1.95), "coda ancora su A");
        tags.insert("B.Run", Value::Bool(true));
        run_for(&mut s, 0.1, &tags, &mut out);
        assert!(s.items[0].front > 0.25, "riparte con B");
        run_for(&mut s, 2.0, &tags, &mut out);
        assert!(s.items.is_empty(), "uscito al pozzo");
        assert_eq!(s.model.sinks[0].received, 1);
        assert!(out.contains(&("S.Count".into(), Value::Int(1))));
        assert_eq!(out.iter().rev().find(|(t, _)| t == "PE_END").unwrap().1, Value::Bool(false));
    }

    #[test]
    fn accumulation_without_overlap_and_jam() {
        let mut s = sim();
        s.model.sources[0].imin = 0.1;
        s.model.sources[0].imax = 0.1;
        let mut tags: HashMap<&str, Value> = HashMap::new();
        tags.insert("A.Run", Value::Bool(true));
        let mut out = vec![];
        run_for(&mut s, 10.0, &tags, &mut out);
        // 2 m di nastro, unità da 0,4 m: al massimo 5 in accumulo, nessuna sovrapposizione
        let mut f: Vec<f64> = s.items.iter().map(|i| i.front).collect();
        f.sort_by(|a, b| b.total_cmp(a));
        assert_eq!(f.len(), 5, "{f:?}");
        for w in f.windows(2) {
            assert!(w[0] - w[1] >= 0.4 - 1e-6, "sovrapposizione {f:?}");
        }
        // unità incastrata: le successive si fermano dietro
        s.reset_items();
        s.model.sources[0].imin = 1.0;
        s.model.sources[0].imax = 1.0;
        run_for(&mut s, 0.6, &tags, &mut out);
        let id = s.items[0].id;
        s.items[0].jammed = true;
        let pos = s.items[0].front;
        run_for(&mut s, 3.0, &tags, &mut out);
        let it = s.items.iter().find(|i| i.id == id).unwrap();
        assert!((it.front - pos).abs() < 1e-9);
        assert!(s.items.iter().all(|i| i.id == id || i.front <= pos - 0.4 + 1e-6));
    }

    #[test]
    fn counter_pattern() {
        assert_eq!(fill_counter("PKG-{n:5}", 42), "PKG-00042");
        assert_eq!(fill_counter("X{n}Y", 7), "X7Y");
    }
}
