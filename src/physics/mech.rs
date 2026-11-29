//! Meccanismi: assi lineari e rotativi, carrelli XY (veicoli), cilindri pneumatici o
//! elettrici, corpi solidali e pinze. Ogni componente può essere **vincolato** a un asse
//! genitore (`parent`): ne segue il movimento, così si compongono robot cartesiani,
//! pick & place, manipolatori a bracci rotanti.
//!
//! Trasformazioni nel piano della vista (px): per ogni giunto si calcola `own` (dove si
//! trova il corpo del giunto) e `carry` (dove si trovano i componenti montati sul suo
//! carro): `carry = own · moto`, `own = carry(genitore)`. Per un carrello XY il moto
//! sposta il componente stesso (`own = carry(genitore) · moto`).

use super::{Geo, RawComp, full_key};
use crate::value::Value;
use serde_json::{Value as J, json};
use std::collections::BTreeMap;

pub(super) type Check<'a> = &'a dyn Fn(&str, &str, &str, &mut Vec<String>) -> String;

/// Matrice affine SVG: x' = a x + c y + e, y' = b x + d y + f.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Mat(pub [f64; 6]);

impl Mat {
    pub(super) const I: Mat = Mat([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    fn mul(self, o: Mat) -> Mat {
        let [a, b, c, d, e, f] = self.0;
        let [a2, b2, c2, d2, e2, f2] = o.0;
        Mat([a * a2 + c * b2, b * a2 + d * b2, a * c2 + c * d2, b * c2 + d * d2, a * e2 + c * f2 + e, b * e2 + d * f2 + f])
    }
    fn translate(x: f64, y: f64) -> Mat {
        Mat([1.0, 0.0, 0.0, 1.0, x, y])
    }
    fn rotate(deg: f64, cx: f64, cy: f64) -> Mat {
        let (s, c) = deg.to_radians().sin_cos();
        Mat::translate(cx, cy).mul(Mat([c, s, -s, c, 0.0, 0.0])).mul(Mat::translate(-cx, -cy))
    }
    pub(super) fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }
    /// Rotazione (gradi) contenuta nella matrice.
    pub(super) fn angle(&self) -> f64 {
        self.0[1].atan2(self.0[0]).to_degrees()
    }
    fn is_identity(&self) -> bool {
        self.0.iter().zip(Mat::I.0).all(|(a, b)| (a - b).abs() < 1e-6)
    }
}

/// Profilo di moto trapezoidale su un grado di libertà.
#[derive(Debug, Clone, Default)]
pub(super) struct Prof {
    pub(super) pos: f64,
    v: f64,
    vmax: f64,
    acc: f64,
    min: f64,
    max: f64,
}

impl Prof {
    fn new(vmax: f64, acc: f64, min: f64, max: f64, pos: f64) -> Prof {
        Prof { pos: pos.clamp(min, max), v: 0.0, vmax: vmax.max(1e-6), acc: acc.max(1e-6), min, max }
    }
    fn step(&mut self, target: Option<f64>, dt: f64) {
        let brake = |v: f64, a: f64| if v > 0.0 { (v - a * dt).max(0.0) } else { (v + a * dt).min(0.0) };
        match target {
            Some(t) => {
                let t = t.clamp(self.min, self.max);
                let d = t - self.pos;
                let tol = (self.vmax * dt).clamp(1e-4, 0.05);
                if d.abs() <= tol && self.v.abs() <= self.acc * dt * 2.0 {
                    self.pos = t;
                    self.v = 0.0;
                    return;
                }
                let dir = d.signum();
                let stop = self.v * self.v / (2.0 * self.acc);
                self.v = if self.v * dir < 0.0 || stop >= d.abs() { brake(self.v, self.acc) } else { (self.v + dir * self.acc * dt).clamp(-self.vmax, self.vmax) };
                let np = self.pos + self.v * dt;
                if (t - np).signum() != dir {
                    self.pos = t;
                    self.v = 0.0;
                } else {
                    self.pos = np;
                }
            }
            None => {
                self.v = brake(self.v, self.acc * 2.0);
                self.pos += self.v * dt;
            }
        }
        if self.pos <= self.min || self.pos >= self.max {
            self.pos = self.pos.clamp(self.min, self.max);
            if (self.pos == self.min && self.v < 0.0) || (self.pos == self.max && self.v > 0.0) {
                self.v = 0.0;
            }
        }
    }
    fn moving(&self) -> bool {
        self.v != 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum JKind {
    /// Nessun moto proprio: segue il genitore (parti di robot, telai, oggetti montati).
    Body,
    /// Asse lineare con quota obiettivo (mm).
    Linear,
    /// Asse rotativo con angolo obiettivo (gradi) attorno al centro del componente.
    Rotary,
    /// Carrello / veicolo XY: sposta sé stesso (mm, X a destra, Y in basso, origine = posizione disegnata).
    Xy,
    /// Cilindro: comando bool fuori/dentro, corsa in un tempo dato.
    Cylinder,
}

#[derive(Debug, Clone)]
pub(super) struct Joint {
    pub(super) key: String,
    pub(super) view: String,
    pub(super) id: String,
    pub(super) kind: JKind,
    parent_ref: String,
    pub(super) parent: Option<usize>,
    /// Centro del componente e direzione dell'asse (px).
    cx: f64,
    cy: f64,
    ux: f64,
    uy: f64,
    /// px per mm (dalla scala della vista).
    ppmm: f64,
    target: String,
    target2: String,
    cmd: String,
    invert: bool,
    pos_tag: String,
    pos2_tag: String,
    inpos_tag: String,
    pct_tag: String,
    moving_tag: String,
    fb_ext: String,
    fb_ret: String,
    pub(super) a: Prof,
    pub(super) b: Prof,
    pub(super) own: Mat,
    pub(super) carry: Mat,
}

#[derive(Debug, Clone)]
pub(super) struct Gripper {
    pub(super) key: String,
    pub(super) view: String,
    pub(super) id: String,
    parent_ref: String,
    pub(super) parent: Option<usize>,
    cx: f64,
    cy: f64,
    cmd: String,
    invert: bool,
    time_s: f64,
    fb_closed: String,
    fb_open: String,
    fb_part: String,
    /// 0 = aperta, 1 = chiusa.
    pub(super) state: f64,
    pub(super) own: Mat,
    /// Unità trattenuta (indice in `Sim::held`).
    pub(super) holding: bool,
    pub(super) last_closed: bool,
}

/// Richiesta di presa o rilascio di una pinza (eseguita dal simulatore, che conosce le unità).
pub(super) struct Grip {
    pub(super) gripper: usize,
    pub(super) pick: bool,
    pub(super) view: String,
    pub(super) x: f64,
    pub(super) y: f64,
}

#[derive(Debug, Default, Clone)]
pub(super) struct Mech {
    pub(super) joints: Vec<Joint>,
    pub(super) grippers: Vec<Gripper>,
}

pub(super) const KINDS: &[&str] = &["axis", "body", "cylinder", "gripper"];

impl Mech {
    pub(super) fn build(raw: &[RawComp], scales: &dyn Fn(&str) -> f64, actuator: Check, sensor: Check, errs: &mut Vec<String>) -> Mech {
        let mut m = Mech::default();
        for r in raw.iter().filter(|r| KINDS.contains(&r.def.kind.as_str())) {
            let k = full_key(&r.view, &r.id);
            let d = &r.def;
            let g: &Geo = &r.geo;
            let n0 = errs.len();
            let scale = scales(&r.view).max(0.01);
            let ppmm = 1.0 / scale;
            // direzione dell'asse: quella del componente, ruotata di `dir_deg`
            let a = (g.angle + d.dir_deg.unwrap_or(0.0)).to_radians();
            if d.kind == "gripper" {
                let cmd = actuator(&k, "comando chiusura", &d.cmd, errs);
                if cmd.is_empty() {
                    errs.push(format!("{k}: pinza senza comando di chiusura"));
                }
                let fb_closed = sensor(&k, "pinza chiusa", &d.fb_ext, errs);
                let fb_open = sensor(&k, "pinza aperta", &d.fb_ret, errs);
                let fb_part = sensor(&k, "pezzo in presa", &d.tag, errs);
                if errs.len() == n0 {
                    m.grippers.push(Gripper {
                        key: k,
                        view: r.view.clone(),
                        id: r.id.clone(),
                        parent_ref: d.parent.trim().to_string(),
                        parent: None,
                        cx: g.cx,
                        cy: g.cy,
                        cmd,
                        invert: d.invert,
                        time_s: d.time_s.unwrap_or(0.3).max(0.0),
                        fb_closed,
                        fb_open,
                        fb_part,
                        state: 0.0,
                        own: Mat::I,
                        holding: false,
                        last_closed: false,
                    });
                }
                continue;
            }
            let kind = match (d.kind.as_str(), d.axis.as_str()) {
                ("body", _) => JKind::Body,
                ("cylinder", _) => JKind::Cylinder,
                ("axis", "rotary") => JKind::Rotary,
                ("axis", "xy") => JKind::Xy,
                ("axis", "linear" | "") => JKind::Linear,
                (_, other) => {
                    errs.push(format!("{k}: tipo di asse '{other}' sconosciuto (linear, rotary, xy)"));
                    continue;
                }
            };
            // corsa: dal campo o dal disegno (lunghezza meno il carro, quadrato di lato h)
            // (cilindro: anche il corpo fisso occupa un quadrato a sinistra)
            let fixed = if kind == JKind::Cylinder { 2.0 * g.h } else { g.h };
            let stroke_draw = ((g.w - fixed).max(g.w * 0.2)) * scale;
            let (min, max) = match kind {
                JKind::Rotary => (d.min.unwrap_or(-180.0), d.max.unwrap_or(180.0)),
                JKind::Xy => (d.min.unwrap_or(-1e7), d.max.unwrap_or(1e7)),
                _ => (d.min.unwrap_or(0.0), d.max.unwrap_or(d.min.unwrap_or(0.0) + d.stroke_mm.filter(|s| *s > 0.0).unwrap_or(stroke_draw))),
            };
            if max <= min {
                errs.push(format!("{k}: corsa non valida (min {min} ≥ max {max})"));
            }
            // velocità: m/s e m/s² per assi lineari (→ mm), °/s e °/s² per i rotativi
            let (vmax, acc) = match kind {
                JKind::Rotary => (d.vmax.unwrap_or(90.0), d.acc.unwrap_or(180.0)),
                JKind::Cylinder => {
                    let t = d.time_s.unwrap_or(0.5).max(0.01);
                    ((max - min) / t * 1.25, (max - min) / t * 20.0)
                }
                _ => (d.vmax.unwrap_or(0.5) * 1000.0, d.acc.unwrap_or(1.0) * 1000.0),
            };
            let (target, target2, cmd) = match kind {
                JKind::Linear | JKind::Rotary => (actuator(&k, "quota obiettivo", &d.target, errs), String::new(), String::new()),
                JKind::Xy => (actuator(&k, "X obiettivo", &d.x_target, errs), actuator(&k, "Y obiettivo", &d.y_target, errs), String::new()),
                JKind::Cylinder => (String::new(), String::new(), actuator(&k, "comando", &d.cmd, errs)),
                JKind::Body => (String::new(), String::new(), String::new()),
            };
            if matches!(kind, JKind::Linear | JKind::Rotary) && target.is_empty() {
                errs.push(format!("{k}: asse senza tag della quota obiettivo"));
            }
            if kind == JKind::Cylinder && cmd.is_empty() {
                errs.push(format!("{k}: cilindro senza tag di comando"));
            }
            let (pos_tag, pos2_tag) = if kind == JKind::Xy {
                (sensor(&k, "X reale", &d.x_pos, errs), sensor(&k, "Y reale", &d.y_pos, errs))
            } else {
                (sensor(&k, "posizione reale", &d.pos, errs), String::new())
            };
            let j = Joint {
                key: k.clone(),
                view: r.view.clone(),
                id: r.id.clone(),
                kind,
                parent_ref: d.parent.trim().to_string(),
                parent: None,
                cx: g.cx,
                cy: g.cy,
                ux: a.cos(),
                uy: a.sin(),
                ppmm,
                target,
                target2,
                cmd,
                invert: d.invert,
                pos_tag,
                pos2_tag,
                inpos_tag: sensor(&k, "in posizione", &d.inpos, errs),
                pct_tag: sensor(&k, "posizione %", &d.pct_tag, errs),
                moving_tag: sensor(&k, "in movimento", &d.moving_tag, errs),
                fb_ext: sensor(&k, "finecorsa fuori", &d.fb_ext, errs),
                fb_ret: sensor(&k, "finecorsa dentro", &d.fb_ret, errs),
                a: Prof::new(vmax, acc, min, max, d.init_pos.unwrap_or(if kind == JKind::Xy { 0.0 } else { min.max(0.0).min(max) })),
                b: Prof::new(d.y_vmax.unwrap_or(d.vmax.unwrap_or(0.5)) * 1000.0, d.y_acc.unwrap_or(d.acc.unwrap_or(1.0)) * 1000.0, min, max, 0.0),
                own: Mat::I,
                carry: Mat::I,
            };
            if errs.len() == n0 {
                m.joints.push(j);
            }
        }
        // vincoli: genitore = asse (o corpo) nella stessa vista
        let find = |view: &str, r: &str, joints: &[Joint]| joints.iter().position(|j| j.key == full_key(view, r));
        for i in 0..m.joints.len() {
            let (view, r) = (m.joints[i].view.clone(), m.joints[i].parent_ref.clone());
            if r.is_empty() {
                continue;
            }
            match find(&view, &r, &m.joints) {
                Some(p) if p != i => m.joints[i].parent = Some(p),
                _ => errs.push(format!("{}: vincolo '{r}' non trovato (deve essere un asse, un cilindro o un corpo)", m.joints[i].key)),
            }
        }
        // cicli nei vincoli
        for i in 0..m.joints.len() {
            let (mut p, mut n) = (m.joints[i].parent, 0);
            while let Some(x) = p {
                n += 1;
                if x == i || n > m.joints.len() {
                    errs.push(format!("{}: vincoli circolari", m.joints[i].key));
                    m.joints[i].parent = None;
                    break;
                }
                p = m.joints[x].parent;
            }
        }
        for gi in 0..m.grippers.len() {
            let (view, r) = (m.grippers[gi].view.clone(), m.grippers[gi].parent_ref.clone());
            if r.is_empty() {
                continue;
            }
            match find(&view, &r, &m.joints) {
                Some(p) => m.grippers[gi].parent = Some(p),
                None => errs.push(format!("{}: vincolo '{r}' non trovato", m.grippers[gi].key)),
            }
        }
        m.update_poses();
        m
    }

    /// Mantiene posizioni e stato delle pinze dopo una modifica del progetto.
    pub(super) fn carry_from(&mut self, old: &Mech) {
        for j in &mut self.joints {
            if let Some(o) = old.joints.iter().find(|o| o.key == j.key) {
                j.a.pos = o.a.pos.clamp(j.a.min, j.a.max);
                j.b.pos = o.b.pos.clamp(j.b.min, j.b.max);
            }
        }
        for g in &mut self.grippers {
            if let Some(o) = old.grippers.iter().find(|o| o.key == g.key) {
                g.state = o.state;
                g.holding = o.holding;
                g.last_closed = o.last_closed;
            }
        }
        self.update_poses();
    }

    pub(super) fn reset(&mut self) {
        for j in &mut self.joints {
            j.a.pos = if j.kind == JKind::Xy { 0.0 } else { j.a.min.max(0.0).min(j.a.max) };
            j.a.v = 0.0;
            j.b.pos = 0.0;
            j.b.v = 0.0;
        }
        for g in &mut self.grippers {
            g.state = 0.0;
            g.holding = false;
            g.last_closed = false;
        }
        self.update_poses();
    }

    /// Moto proprio del giunto (nelle coordinate della vista, prima del genitore).
    fn motion(j: &Joint) -> Mat {
        match j.kind {
            JKind::Body => Mat::I,
            JKind::Linear | JKind::Cylinder => {
                let s = (j.a.pos - j.a.min) * j.ppmm;
                Mat::translate(j.ux * s, j.uy * s)
            }
            JKind::Rotary => Mat::rotate(j.a.pos, j.cx, j.cy),
            JKind::Xy => Mat::translate(j.a.pos * j.ppmm, j.b.pos * j.ppmm),
        }
    }

    fn update_poses(&mut self) {
        // ordine: genitori prima dei figli
        let n = self.joints.len();
        let mut done = vec![false; n];
        for _ in 0..=n {
            for i in 0..n {
                if done[i] {
                    continue;
                }
                let base = match self.joints[i].parent {
                    None => Mat::I,
                    Some(p) if done[p] => self.joints[p].carry,
                    Some(_) => continue,
                };
                let mo = Mech::motion(&self.joints[i]);
                let j = &mut self.joints[i];
                if j.kind == JKind::Xy {
                    j.own = base.mul(mo);
                    j.carry = j.own;
                } else {
                    j.own = base;
                    j.carry = base.mul(mo);
                }
                done[i] = true;
            }
        }
        for g in &mut self.grippers {
            g.own = g.parent.map(|p| self.joints[p].carry).unwrap_or(Mat::I);
        }
    }

    /// Passo: assi verso gli obiettivi, cilindri, pinze. Ritorna le scritture dei sensori
    /// e le richieste di presa/rilascio.
    pub(super) fn step(&mut self, dt: f64, read: &dyn Fn(&str) -> Value, out: &mut Vec<(String, Value)>) -> Vec<Grip> {
        let num = |t: &str| if t.is_empty() { None } else { read(t).as_f64() };
        for j in &mut self.joints {
            match j.kind {
                JKind::Body => {}
                JKind::Linear | JKind::Rotary => j.a.step(num(&j.target), dt),
                JKind::Xy => {
                    j.a.step(num(&j.target), dt);
                    j.b.step(num(&j.target2), dt);
                }
                JKind::Cylinder => {
                    let on = read(&j.cmd).as_bool().unwrap_or(false) != j.invert;
                    let t = if on { j.a.max } else { j.a.min };
                    j.a.step(Some(t), dt);
                }
            }
        }
        self.update_poses();
        let r1 = |v: f64| Value::Float((v * 10.0).round() / 10.0);
        for j in &self.joints {
            if j.kind == JKind::Body {
                continue;
            }
            let push = |out: &mut Vec<(String, Value)>, t: &str, v: Value| {
                if !t.is_empty() {
                    out.push((t.to_string(), v));
                }
            };
            push(out, &j.pos_tag, r1(j.a.pos));
            if j.kind == JKind::Xy {
                push(out, &j.pos2_tag, r1(j.b.pos));
            }
            let span = (j.a.max - j.a.min).max(1e-9);
            push(out, &j.pct_tag, r1((j.a.pos - j.a.min) / span * 100.0));
            let moving = j.a.moving() || j.b.moving();
            push(out, &j.moving_tag, Value::Bool(moving));
            let inpos = match j.kind {
                JKind::Linear | JKind::Rotary => num(&j.target).is_some_and(|t| (t.clamp(j.a.min, j.a.max) - j.a.pos).abs() < 0.5) && !moving,
                JKind::Xy => {
                    num(&j.target).is_some_and(|t| (t.clamp(j.a.min, j.a.max) - j.a.pos).abs() < 0.5)
                        && num(&j.target2).is_some_and(|t| (t.clamp(j.b.min, j.b.max) - j.b.pos).abs() < 0.5)
                        && !moving
                }
                _ => !moving,
            };
            push(out, &j.inpos_tag, Value::Bool(inpos));
            push(out, &j.fb_ext, Value::Bool(j.a.pos >= j.a.max - 1e-6));
            push(out, &j.fb_ret, Value::Bool(j.a.pos <= j.a.min + 1e-6));
        }
        let mut grips = vec![];
        for (gi, g) in self.grippers.iter_mut().enumerate() {
            let on = read(&g.cmd).as_bool().unwrap_or(false) != g.invert;
            let rate = if g.time_s <= 0.0 { 1e9 } else { dt / g.time_s };
            g.state = if on { (g.state + rate).min(1.0) } else { (g.state - rate).max(0.0) };
            let closed = g.state >= 1.0 - 1e-9;
            let (x, y) = g.own.apply(g.cx, g.cy);
            if closed && !g.last_closed && !g.holding {
                grips.push(Grip { gripper: gi, pick: true, view: g.view.clone(), x, y });
            }
            if g.state <= 0.5 && g.holding {
                grips.push(Grip { gripper: gi, pick: false, view: g.view.clone(), x, y });
            }
            g.last_closed = closed;
            for (t, v) in [(&g.fb_closed, closed), (&g.fb_open, g.state <= 1e-9)] {
                if !t.is_empty() {
                    out.push((t.clone(), Value::Bool(v)));
                }
            }
            if !g.fb_part.is_empty() {
                out.push((g.fb_part.clone(), Value::Bool(g.holding)));
            }
        }
        grips
    }

    /// Posizione e angolo di una pinza nella vista.
    pub(super) fn gripper_pose(&self, gi: usize) -> (String, f64, f64, f64) {
        let g = &self.grippers[gi];
        let (x, y) = g.own.apply(g.cx, g.cy);
        (g.view.clone(), x, y, g.own.angle())
    }

    /// Trasformazioni da applicare ai componenti nella vista: [id, a, b, c, d, e, f, tipo, valore]
    /// (tipo "lin" = carro spostato di `valore` px lungo l'asse, "rot" = rotore ruotato di `valore` gradi).
    pub(super) fn frame(&self, views: &mut BTreeMap<String, Vec<J>>) {
        let r = |v: f64| (v * 1000.0).round() / 1000.0;
        for j in &self.joints {
            let (kind, val) = match j.kind {
                JKind::Linear | JKind::Cylinder => ("lin", (j.a.pos - j.a.min) * j.ppmm),
                JKind::Rotary => ("rot", j.a.pos),
                _ => ("", 0.0),
            };
            if j.own.is_identity() && kind.is_empty() {
                continue;
            }
            let m = j.own.0;
            views.entry(j.view.clone()).or_default().push(json!([j.id, r(m[0]), r(m[1]), r(m[2]), r(m[3]), r(m[4]), r(m[5]), kind, r(val)]));
        }
        for g in &self.grippers {
            let m = g.own.0;
            if !g.own.is_identity() || g.state > 0.0 {
                views.entry(g.view.clone()).or_default().push(json!([g.id, r(m[0]), r(m[1]), r(m[2]), r(m[3]), r(m[4]), r(m[5]), "grip", r(g.state)]));
            }
        }
    }

    pub(super) fn status(&self, comps: &mut Vec<J>) {
        let r = |v: f64| (v * 10.0).round() / 10.0;
        for j in &self.joints {
            let kind = match j.kind {
                JKind::Body => "body",
                JKind::Cylinder => "cylinder",
                _ => "axis",
            };
            comps.push(json!({"key": j.key, "kind": kind, "axis": format!("{:?}", j.kind).to_lowercase(), "pos": r(j.a.pos), "pos2": r(j.b.pos),
                "min": j.a.min, "max": j.a.max, "moving": j.a.moving() || j.b.moving(),
                "parent": j.parent.map(|p| self.joints[p].key.clone())}));
        }
        for g in &self.grippers {
            comps.push(json!({"key": g.key, "kind": "gripper", "state": r(g.state), "holding": g.holding, "parent": g.parent.map(|p| self.joints[p].key.clone())}));
        }
    }

    /// Comandi manuali dalla pagina Simulazione: porta un asse a una quota.
    pub(super) fn inject(&mut self, action: &str, key: &str, req: &J) -> Option<anyhow::Result<String>> {
        let j = self.joints.iter_mut().find(|j| j.key == key)?;
        Some(match action {
            "set_pos" => {
                let v = req.get("value").and_then(J::as_f64).unwrap_or(j.a.pos);
                j.a.pos = v.clamp(j.a.min, j.a.max);
                j.a.v = 0.0;
                self.update_poses();
                Ok(format!("{key}: posizione {v}"))
            }
            _ => Err(anyhow::anyhow!("azione '{action}' non valida per un asse")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrices_compose() {
        let m = Mat::translate(10.0, 0.0).mul(Mat::rotate(90.0, 0.0, 0.0));
        let (x, y) = m.apply(1.0, 0.0);
        assert!((x - 10.0).abs() < 1e-9 && (y - 1.0).abs() < 1e-9, "{x} {y}");
        assert!((m.angle() - 90.0).abs() < 1e-9);
    }

    #[test]
    fn profile_reaches_target() {
        let mut p = Prof::new(500.0, 1000.0, 0.0, 1000.0, 0.0);
        for _ in 0..400 {
            p.step(Some(600.0), 0.01);
        }
        assert_eq!(p.pos, 600.0);
        assert!(!p.moving());
        p.step(Some(5000.0), 0.01);
        for _ in 0..400 {
            p.step(Some(5000.0), 0.01);
        }
        assert_eq!(p.pos, 1000.0, "limitato al finecorsa");
    }
}
