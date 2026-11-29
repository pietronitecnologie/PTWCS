// Layer fisico: schema delle proprietà per tipo, geometria dei componenti e disegno
// (annotazioni nel Designer, unità di carico in movimento nel runtime).
import { esc } from './core.js';

const NS = 'http://www.w3.org/2000/svg';

/** Tipi fisici: [chiave, tipo campo, etichetta, opzioni/aiuto]. Tipi: tag (attuatore), stag (sensore), num, text, bool, comp:<tipi>, outputs. */
export const KINDS = {
  conveyor: {
    label: 'Nastro / rulliera', icon: '▭', color: '#22d3ee',
    help: 'Percorso lungo l\'asse del componente (sinistra → destra, o al contrario con direzione "left"). Il PLC comanda la marcia; le unità si muovono, accelerano e si accumulano.',
    fields: [
      ['run', 'tag', 'Marcia (attuatore)'], ['next', 'comp:conveyor,diverter,sink', 'Successivo'], ['sink', 'bool', 'Uscita dall\'impianto a fine nastro'],
      ['length_m', 'num', 'Lunghezza (m)', 'vuoto = dal disegno e dalla scala della vista'], ['speed', 'num', 'Velocità max (m/s)', '0,5'],
      ['accel', 'num', 'Accelerazione (m/s²)', '1'], ['decel', 'num', 'Decelerazione (m/s²)', '1,5'], ['gap_m', 'num', 'Distanza in accumulo (m)', '0,02'],
      ['speed_sp', 'tag', 'Setpoint velocità (attuatore)'], ['sp_max', 'num', 'Valore setpoint = velocità max', '100'],
      ['speed_fb', 'stag', 'Velocità reale (sensore)'], ['fb_scale', 'num', 'Scala velocità reale (valore per 1 m/s)', '1'],
      ['gravity', 'bool', 'A gravità (sempre in moto, senza marcia)'], ['dwell_s', 'num', 'Sosta di lavorazione a metà (s)', '0 = nessuna (macchine)'],
      ['join_at_m', 'num', 'Immissione sul successivo a (m dal suo inizio)', 'vuoto = inizio, o dal disegno (fine sul fianco)'],
      ['reverse_tag', 'tag', 'Marcia indietro (attuatore, nastro reversibile)'], ['back', 'comp:conveyor,sink', 'A monte (riceve in marcia indietro)'],
    ],
  },
  turntable: {
    label: 'Tavola rotante', icon: '⟲', color: '#38bdf8',
    help: 'Piano a rulli/catene che ruota: il tag posizione sceglie l\'uscita e il suo angolo; durante la rotazione i rulli sono fermi e non entrano unità. Il nastro precedente ha la tavola come "successivo".',
    fields: [['run', 'tag', 'Marcia rulli (attuatore)'], ['position', 'tag', 'Posizione / uscita (attuatore)'], ['outputs', 'outputs', 'Uscite (valore → nastro, angolo)'],
      ['switch_s', 'num', 'Tempo per 90° (s)', '1,5'], ['fb_tag', 'stag', 'Posizione raggiunta (sensore)'], ['speed', 'num', 'Velocità rulli (m/s)', '0,5']],
  },
  transfer: {
    label: 'Pop-up (trasferimento / rotazione)', icon: '⤴', color: '#f472b6',
    help: 'Modulo montato su un nastro (ruote, cinghie, catene). Alzato, ferma l\'unità centrata sul modulo; dopo il tempo di trasferimento la sposta sul nastro laterale ("divert") oppure la ruota di 90° sul posto ("rotate"). Abbassato, le unità passano dritte.',
    fields: [['cmd', 'tag', 'Comando alzata (attuatore)'], ['invert', 'bool', 'Comando invertito'], ['mode', 'select:divert=trasferimento laterale,rotate=rotazione 90° sul posto', 'Funzione'],
      ['next', 'comp:conveyor,sink,turntable', 'Uscita laterale'], ['turn_item', 'bool', 'L\'unità mantiene l\'orientamento rispetto al moto'],
      ['time_s', 'num', 'Tempo di alzata (s)', '0,3'], ['transfer_s', 'num', 'Tempo di trasferimento (s)', '0,6'],
      ['fb_ext', 'stag', 'Alzato (sensore)'], ['fb_ret', 'stag', 'Abbassato (sensore)'], ['tag', 'stag', 'Unità sul modulo (sensore)'],
      ['on', 'comp:conveyor', 'Montato su'], ['at_m', 'num', 'Posizione (m)', 'vuoto = dal disegno']],
  },
  pusher: {
    label: 'Spintore', icon: '⇥', color: '#fb923c',
    help: 'Spintore pneumatico o elettrico montato sul nastro: a metà corsa spinge l\'unità che occupa la sua posizione sul nastro di uscita (o nel pozzo); senza uscita l\'unità è scartata. Fuori, sbarra il nastro.',
    fields: [['cmd', 'tag', 'Comando fuori (attuatore)'], ['invert', 'bool', 'Comando invertito'], ['time_s', 'num', 'Tempo di corsa (s)', '0,4'],
      ['next', 'comp:conveyor,sink', 'Uscita (vuoto = scarto)'], ['fb_ext', 'stag', 'Finecorsa fuori (sensore)'], ['fb_ret', 'stag', 'Finecorsa dentro (sensore)'],
      ['fb_pos', 'stag', 'Posizione % (sensore, elettrico)'], ['count_tag', 'stag', 'Contatore spinte (sensore)'],
      ['on', 'comp:conveyor', 'Montato su'], ['at_m', 'num', 'Posizione (m)', 'vuoto = dal disegno']],
  },
  axis: {
    label: 'Asse (lineare, rotativo, XY)', icon: '↔', color: '#a3e635',
    help: 'Asse servo con profilo trapezoidale verso la quota obiettivo. Lineare: il carro scorre lungo il componente (corsa dal disegno). Rotativo: ruota attorno al centro. XY: il componente stesso si sposta (veicoli, navette; mm, X a destra, Y in basso). I componenti con "Vincolato a" = questo asse ne seguono il carro: così si compongono robot e manipolatori.',
    fields: [['axis', 'select:linear=lineare,rotary=rotativo,xy=XY (si sposta)', 'Tipo di asse'], ['target', 'tag', 'Quota obiettivo mm / ° (attuatore)'],
      ['x_target', 'tag', 'XY: X obiettivo mm (attuatore)'], ['y_target', 'tag', 'XY: Y obiettivo mm (attuatore)'],
      ['pos', 'stag', 'Posizione reale (sensore)'], ['x_pos', 'stag', 'XY: X reale (sensore)'], ['y_pos', 'stag', 'XY: Y reale (sensore)'],
      ['inpos', 'stag', 'In posizione (sensore)'], ['pct_tag', 'stag', 'Posizione % (sensore)'], ['moving_tag', 'stag', 'In movimento (sensore)'],
      ['stroke_mm', 'num', 'Corsa (mm)', 'dal disegno'], ['min', 'num', 'Minimo (mm / °)', '0 / −180'], ['max', 'num', 'Massimo (mm / °)', 'corsa / 180'],
      ['dir_deg', 'num', 'Direzione dell\'asse (° rispetto al disegno)', '0'], ['vmax', 'num', 'Velocità max (m/s o °/s)', '0,5 / 90'], ['acc', 'num', 'Accelerazione (m/s² o °/s²)', '1 / 180'],
      ['init_pos', 'num', 'Posizione iniziale', '0'], ['parent', 'comp:axis,cylinder,body', 'Vincolato a (segue il carro di)']],
  },
  cylinder: {
    label: 'Cilindro / attuatore lineare', icon: '⇒', color: '#60a5fa',
    help: 'Cilindro pneumatico (o porta, morsa…): con il comando esce in un tempo dato, senza il comando rientra. La testa dell\'asta porta i componenti vincolati (es. asse Z con pinza).',
    fields: [['cmd', 'tag', 'Comando fuori (attuatore)'], ['invert', 'bool', 'Comando invertito'], ['time_s', 'num', 'Tempo di corsa (s)', '0,5'],
      ['stroke_mm', 'num', 'Corsa (mm)', 'dal disegno'], ['dir_deg', 'num', 'Direzione (° rispetto al disegno)', '0'],
      ['fb_ext', 'stag', 'Finecorsa fuori (sensore)'], ['fb_ret', 'stag', 'Finecorsa dentro (sensore)'], ['pct_tag', 'stag', 'Posizione % (sensore)'],
      ['parent', 'comp:axis,cylinder,body', 'Vincolato a (segue il carro di)']],
  },
  gripper: {
    label: 'Pinza', icon: '✊', color: '#facc15',
    help: 'Chiudendosi prende l\'unità che si trova sotto il suo centro (su un nastro o appoggiata); aprendosi la deposita sul nastro sotto, se c\'è spazio, altrimenti la appoggia lì. Va vincolata a un asse o a un cilindro.',
    fields: [['cmd', 'tag', 'Comando chiusura (attuatore)'], ['invert', 'bool', 'Comando invertito'], ['time_s', 'num', 'Tempo di chiusura (s)', '0,3'],
      ['fb_ext', 'stag', 'Chiusa (sensore)'], ['fb_ret', 'stag', 'Aperta (sensore)'], ['tag', 'stag', 'Pezzo in presa (sensore)'],
      ['parent', 'comp:axis,cylinder,body', 'Vincolata a (segue il carro di)']],
  },
  body: {
    label: 'Corpo solidale', icon: '▣', color: '#94a3b8',
    help: 'Nessun moto proprio: se vincolato a un asse ne segue il movimento (bracci, telai, parti di robot). Serve anche da riferimento per altri vincoli.',
    fields: [['parent', 'comp:axis,cylinder,body', 'Vincolato a (segue il carro di)']],
  },
  photocell: {
    label: 'Fotocellula', icon: '⦿', color: '#f59e0b',
    help: 'Vera quando un\'unità interrompe il raggio nella posizione indicata (anche un\'unità a cavallo tra due nastri).',
    fields: [['tag', 'stag', 'Segnale (sensore)'], ['invert', 'bool', 'Contatto NC (vero a fotocellula libera)'], ['on', 'comp:conveyor', 'Montata su'], ['at_m', 'num', 'Posizione (m dall\'inizio)', 'vuoto = dal disegno']],
  },
  scanner: {
    label: 'Scanner barcode', icon: '▥', color: '#a78bfa',
    help: 'Quando il fronte di un\'unità passa dalla posizione scrive barcode e peso, poi incrementa il contatore (il PLC rileva la nuova lettura dal contatore).',
    fields: [['code_tag', 'stag', 'Barcode (sensore)'], ['count_tag', 'stag', 'Contatore letture (sensore)'], ['weight_tag', 'stag', 'Peso (sensore)'],
      ['weight_scale', 'num', 'Scala peso (valore per 1 kg)', '1'], ['noread_pct', 'num', 'Mancate letture (%)', '0'], ['noread_text', 'text', 'Testo mancata lettura', 'NOREAD'],
      ['on', 'comp:conveyor', 'Montato su'], ['at_m', 'num', 'Posizione (m dall\'inizio)', 'vuoto = dal disegno']],
  },
  diverter: {
    label: 'Deviatore', icon: '⑂', color: '#f472b6',
    help: 'Nodo di trasferimento: il nastro di ingresso ha questo componente come "successivo". Il valore del tag posizione sceglie l\'uscita; durante la commutazione le unità attendono in fondo al nastro.',
    fields: [['position', 'tag', 'Posizione (attuatore)'], ['outputs', 'outputs', 'Uscite'], ['switch_s', 'num', 'Tempo di commutazione (s)', '0,4'], ['fb_tag', 'stag', 'Posizione raggiunta (sensore)']],
  },
  source: {
    label: 'Sorgente (ingresso unità)', icon: '⊕', color: '#4ade80',
    help: 'Genera unità all\'inizio del nastro, con intervallo casuale tra min e max, se c\'è spazio.',
    fields: [['on', 'comp:conveyor', 'Nastro'], ['interval_min', 'num', 'Intervallo min (s)', '2'], ['interval_max', 'num', 'Intervallo max (s)', '= min'],
      ['materials', 'text', 'Materiali (virgola; vuoto = tutti)'], ['barcodes', 'text', 'Barcode: elenco, o modello con {n} / {n:6}', 'UDC000001…'],
      ['enable', 'tag', 'Abilitazione (tag, opzionale)'], ['max_items', 'num', 'Numero massimo di unità']],
  },
  sink: {
    label: 'Pozzo (uscita unità)', icon: '⊖', color: '#94a3b8',
    help: 'Le unità che arrivano qui lasciano l\'impianto. Collegalo come "successivo" di un nastro.',
    fields: [['count_tag', 'stag', 'Contatore (sensore, opzionale)']],
  },
  stopper: {
    label: 'Fermo / attuatore', icon: '⊥', color: '#fb7185',
    help: 'Attuatore lineare con tempo di corsa e finecorsa. Fuori, blocca le unità in quella posizione del nastro.',
    fields: [['cmd', 'tag', 'Comando fuori (attuatore)'], ['invert', 'bool', 'Comando invertito'], ['time_s', 'num', 'Tempo di corsa (s)', '0,3'],
      ['fb_ext', 'stag', 'Finecorsa fuori (sensore)'], ['fb_ret', 'stag', 'Finecorsa dentro (sensore)'], ['on', 'comp:conveyor', 'Montato su'], ['at_m', 'num', 'Posizione (m)', 'vuoto = dal disegno']],
  },
  crane: {
    label: 'Trasloelevatore (assi)', icon: '🏗', color: '#facc15',
    help: 'Corsia in elevazione: il riquadro è la corsia (X da sinistra a destra, Y dal basso in alto). Gli assi X, Y e forche Z seguono le quote obiettivo del PLC con un profilo trapezoidale. Prelievo: forche fuori, sollevamento della corsa di presa, forche dentro; deposito: forche fuori, abbassamento, forche dentro. Interblocchi: movimento con le forche fuori, doppio deposito.',
    fields: [
      ['x_target', 'tag', 'X quota obiettivo mm (attuatore)'], ['y_target', 'tag', 'Y quota obiettivo mm (attuatore)'], ['z_target', 'tag', 'Z forche quota mm (attuatore, − lato 1, + lato 2)'],
      ['x_pos', 'stag', 'X posizione reale (sensore)'], ['y_pos', 'stag', 'Y posizione reale (sensore)'], ['z_pos', 'stag', 'Z posizione reale (sensore)'],
      ['x_inpos', 'stag', 'X in posizione (sensore)'], ['y_inpos', 'stag', 'Y in posizione (sensore)'], ['z_inpos', 'stag', 'Z in posizione (sensore)'],
      ['load_tag', 'stag', 'Carico sul carro (sensore)'], ['fault_tag', 'stag', 'Guasto (sensore)'], ['moving_tag', 'stag', 'In movimento (sensore)'],
      ['enable', 'tag', 'Abilitazione azionamenti (attuatore)'], ['reset_tag', 'tag', 'Reset guasti (attuatore, fronte)'],
      ['cols', 'num', 'Colonne', '20'], ['levels', 'num', 'Livelli', '5'], ['pitch_x_mm', 'num', 'Passo colonne (mm)', '1200'], ['pitch_y_mm', 'num', 'Passo livelli (mm)', '1500'],
      ['x0_mm', 'num', 'X della colonna 0 / P&D (mm)', '0'], ['y0_mm', 'num', 'Y del livello 1 (mm)', '100'], ['x_max_mm', 'num', 'Corsa X (mm)', 'dalle colonne'], ['y_max_mm', 'num', 'Corsa Y (mm)', 'dai livelli'],
      ['z_reach_mm', 'num', 'Corsa forche (mm)', '1300'], ['lift_mm', 'num', 'Corsa di presa (mm)', '100'],
      ['x_vmax', 'num', 'X velocità (m/s)', '3'], ['x_acc', 'num', 'X accelerazione (m/s²)', '0,5'], ['y_vmax', 'num', 'Y velocità (m/s)', '1'], ['y_acc', 'num', 'Y accelerazione (m/s²)', '0,8'],
      ['z_vmax', 'num', 'Z velocità (m/s)', '0,6'], ['z_acc', 'num', 'Z accelerazione (m/s²)', '1'], ['capacity', 'num', 'Carichi sul carro', '1'],
      ['track', 'bool', 'Occupazione celle tracciata dalla fisica'], ['init_fill_pct', 'num', 'Riempimento iniziale %', '0'],
      ['pd_in', 'comp:conveyor', 'P&D lato 1: nastro'], ['pd_out', 'comp:conveyor', 'P&D lato 2: nastro'],
    ],
  },
  // ---------------------------------------------------------------- fluidi
  tank: {
    label: 'Serbatoio', icon: '▯', color: '#38bdf8', fluid: true,
    help: 'Nodo con volume: livello dal bilancio di massa (ingressi − uscite − perdite, troppo pieno), temperatura dalla miscelazione, dai riscaldatori e dalla dispersione. La pressione sul fondo (quota + livello) muove i travasi per gravità.',
    fields: [['volume_m3', 'num', 'Volume (m³)', '1'], ['height_m', 'num', 'Altezza utile (m)', '1,5'], ['elevation_m', 'num', 'Quota del fondo (m)', '0'],
      ['level_tag', 'stag', 'Livello (sensore)'], ['level_max', 'num', 'Valore a serbatoio pieno', '100 (= %)'], ['temp_tag', 'stag', 'Temperatura °C (sensore)'],
      ['pressure_tag', 'stag', 'Pressione sul fondo bar (sensore)'], ['init_level', 'num', 'Livello iniziale %', '0'], ['init_temp', 'num', 'Temperatura iniziale °C', 'ambiente'],
      ['loss_w_k', 'num', 'Dispersione termica (W/K)', '30']],
  },
  supply: {
    label: 'Alimentazione', icon: '⇥', color: '#4ade80', fluid: true,
    help: 'Sorgente a pressione costante (acquedotto, rete vapore, collettore di servizio), con la sua temperatura.',
    fields: [['pressure_bar', 'num', 'Pressione (bar)', '3'], ['temp_c', 'num', 'Temperatura (°C)', '15']],
  },
  drain: {
    label: 'Scarico', icon: '⇤', color: '#94a3b8', fluid: true,
    help: 'Uscita a pressione atmosferica (fogna, carico autobotte, impianto a valle).',
    fields: [],
  },
  junction: {
    label: 'Giunzione / collettore', icon: '⊕', color: '#e879f9', fluid: true,
    help: 'Nodo senza volume dove si incontrano più tubazioni (es. una pompa che alimenta più utenze): la sua pressione è quella per cui le portate entranti e uscenti si bilanciano.',
    fields: [],
  },
  valve: {
    label: 'Valvola', icon: '⋈', color: '#fbbf24', fluid: true,
    help: 'In serie su una tubazione (campo Elementi della tubazione). On/off con un comando bool, o modulante con l\'apertura 0–100 %. Kv = portata in m³/h a 1 bar di caduta, a valvola tutta aperta.',
    fields: [['cmd', 'tag', 'Comando apertura (attuatore bool)'], ['invert', 'bool', 'Normalmente aperta (comando = chiudi)'], ['analog', 'bool', 'Modulante'],
      ['position', 'tag', 'Apertura % (attuatore, se modulante)'], ['kv', 'num', 'Kv (m³/h)', '10'], ['time_s', 'num', 'Tempo di corsa (s)', '2'],
      ['fb_open', 'stag', 'Finecorsa aperta (sensore)'], ['fb_closed', 'stag', 'Finecorsa chiusa (sensore)'], ['fb_pos', 'stag', 'Posizione % (sensore)']],
  },
  pump: {
    label: 'Pompa', icon: '◔', color: '#34d399', fluid: true,
    help: 'In serie su una tubazione. Curva centrifuga: prevalenza H0 a portata nulla, zero alla portata massima; velocità variabile con il setpoint. Ferma blocca il ramo; segnala la marcia a secco se aspira da un serbatoio vuoto.',
    fields: [['run', 'tag', 'Marcia (attuatore)'], ['speed_sp', 'tag', 'Setpoint velocità (attuatore)'], ['sp_max', 'num', 'Valore setpoint = 100 %', '100'],
      ['head_m', 'num', 'Prevalenza a portata nulla (m)', '20'], ['q_max', 'num', 'Portata massima (m³/h)', '10'], ['fb_run', 'stag', 'In marcia (sensore)']],
  },
  instrument: {
    label: 'Strumento di misura', icon: '◎', color: '#22d3ee', fluid: true,
    help: 'Trasmettitore: scrive sul tag la grandezza del componente misurato (serbatoio: livello %, temperatura, pressione, volume; tubazione: portata m³/h, pressione, temperatura).',
    fields: [['on', 'comp:tank,pipe,junction,supply', 'Componente misurato'], ['measure', 'select:level=livello %,temp=temperatura °C,pressure=pressione bar,flow=portata m³/h,volume=volume m³', 'Grandezza'],
      ['tag', 'stag', 'Misura (sensore)'], ['scale', 'num', 'Scala (moltiplica la misura)', '1']],
  },
  pipe: {
    label: 'Tubazione', icon: '═', color: '#60a5fa', fluid: true,
    help: 'Ramo da un nodo a un altro (serbatoio, alimentazione, scarico, giunzione), con valvole e al più una pompa in serie. Disegnala con un componente Linea: nel runtime il tubo si anima quando c\'è portata.',
    fields: [['from', 'comp:tank,supply,drain,junction', 'Da'], ['to', 'comp:tank,supply,drain,junction', 'A'],
      ['elements', 'text', 'Elementi in serie (id valvole/pompa, virgola)'], ['kv', 'num', 'Kv della tubazione (m³/h)', '100'],
      ['flow_tag', 'stag', 'Portata m³/h (sensore)'], ['flow_scale', 'num', 'Scala portata', '1']],
  },
  heater: {
    label: 'Riscaldatore', icon: '♨', color: '#f97316', fluid: true,
    help: 'Potenza ceduta al contenuto del serbatoio (non scalda sotto il 2 % di livello). Con il setpoint fa da termostato locale con isteresi.',
    fields: [['on', 'comp:tank', 'Nel serbatoio'], ['cmd', 'tag', 'Comando (attuatore)'], ['power_kw', 'num', 'Potenza (kW)', '10'],
      ['setpoint_tag', 'tag', 'Setpoint termostato °C (opzionale)'], ['hysteresis', 'num', 'Isteresi (°C)', '1']],
  },
  motor: {
    label: 'Motore / agitatore', icon: '⟳', color: '#a3e635', fluid: true,
    help: 'Motore generico (agitatore, ventilatore) con rampa: velocità reale verso il setpoint.',
    fields: [['run', 'tag', 'Marcia (attuatore)'], ['speed_sp', 'tag', 'Setpoint velocità (attuatore)'], ['sp_max', 'num', 'Valore setpoint = velocità max', '100'],
      ['rpm', 'num', 'Velocità max (es. giri/min)', '100'], ['time_s', 'num', 'Rampa 0 → max (s)', '2'], ['speed_fb', 'stag', 'Velocità reale (sensore)']],
  },
};

/** Asse del componente: inizio, direzione, lunghezza in px. */
export function axis(c) {
  // senso: direzione del nastro grafico, inversione fisica, specchiatura (tratti dritti)
  const left = (c.props?.direction === 'left') !== !!c.physics?.reverse !== (!!c.flip && !c.physics?.arc);
  const a = ((+c.rotation || 0) + (left ? 180 : 0)) * Math.PI / 180;
  const ux = Math.cos(a), uy = Math.sin(a), w = +c.w || 100, h = +c.h || 40;
  const cx = (+c.x || 0) + w / 2, cy = (+c.y || 0) + h / 2;
  return { x0: cx - ux * w / 2, y0: cy - uy * w / 2, x1: cx + ux * w / 2, y1: cy + uy * w / 2, ux, uy, w, h, cx, cy, deg: a * 180 / Math.PI };
}

/** Curva: arco nella vista (centro, raggio px, angolo iniziale e ampiezza in radianti), come nel motore fisico. */
export function arcGeo(c) {
  const ad = c.physics?.arc;
  if (!ad || !(+ad.r > 0) || !+ad.sweep) return null;
  let { cx: ncx = 0, cy: ncy = 0, r, a0 = 0, sweep } = ad;
  if (c.flip) { ncx = 1 - ncx; a0 = 180 - a0; sweep = -sweep; }
  const x = +c.x || 0, y = +c.y || 0, w = +c.w || 100, h = +c.h || 40, rot = +c.rotation || 0;
  const bx = x + w / 2, by = y + h / 2, lx = x + ncx * w, ly = y + ncy * h;
  const sn = Math.sin(rot * Math.PI / 180), cs = Math.cos(rot * Math.PI / 180);
  const ax = bx + (lx - bx) * cs - (ly - by) * sn, ay = by + (lx - bx) * sn + (ly - by) * cs;
  let A0 = (a0 + rot) * Math.PI / 180, SW = sweep * Math.PI / 180;
  if ((c.props?.direction === 'left') !== !!c.physics?.reverse) { A0 += SW; SW = -SW; }
  const R = r * w;
  const pt = (f) => [ax + R * Math.cos(A0 + SW * f), ay + R * Math.sin(A0 + SW * f)];
  return { cx: ax, cy: ay, r: R, a0: A0, sw: SW, len: R * Math.abs(SW), pt };
}

/** Scala della vista (mm per px) e px per metro di un nastro. */
export const viewScale = (view, def = 10) => +(view?.physics?.scale_mm) || def;
export function convPpm(c, view, def) {
  const len = +c.physics?.length_m;
  const ag = arcGeo(c);
  return len > 0 ? (ag ? ag.len : (+c.w || 100)) / len : 1000 / viewScale(view, def);
}

/** Nastro su cui è montato un componente (esplicito o il più vicino), e posizione in m. */
export function mountOf(c, view, def) {
  const convs = view.components.filter((x) => x.physics?.kind === 'conveyor');
  let conv = c.physics?.on ? convs.find((x) => x.id === c.physics.on) : null;
  const ax0 = axis(c);
  if (!conv) {
    let best = null;
    for (const x of convs) {
      const a = axis(x);
      const dx = ax0.cx - a.x0, dy = ax0.cy - a.y0;
      const s = dx * a.ux + dy * a.uy, d = Math.abs(-dx * a.uy + dy * a.ux);
      if (s < -10 || s > a.w + 10) continue;
      const lim = a.h / 2 + Math.min(ax0.w, ax0.h) / 2 + 30;
      if (d <= lim && (!best || d < best.d)) best = { d, x };
    }
    conv = best?.x;
  }
  if (!conv) return null;
  const a = axis(conv), ppm = convPpm(conv, view, def);
  let at = +c.physics?.at_m;
  if (!(c.physics?.at_m >= 0 && c.physics?.at_m !== '' && c.physics?.at_m !== null)) {
    at = Math.max(0, Math.min(a.w, (ax0.cx - a.x0) * a.ux + (ax0.cy - a.y0) * a.uy)) / ppm;
  }
  return { conv, at, x: a.x0 + a.ux * at * ppm, y: a.y0 + a.uy * at * ppm, a };
}

/** Annotazioni del layer fisico nel Designer (SVG). */
export function physOverlay(view, def = 10) {
  if (!view) return '';
  const comps = view.components.filter((c) => c.physics?.kind);
  const byId = Object.fromEntries(view.components.map((c) => [c.id, c]));
  let h = `<defs><marker id="phArr" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z" fill="#22d3ee"/></marker>
    <marker id="phLink" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto"><path d="M0 0L10 5L0 10z" fill="#e879f9"/></marker></defs>`;
  const entry = (c) => {
    if (!c) return null;
    if (c.physics?.kind === 'conveyor') { const a = axis(c); return [a.x0, a.y0]; }
    const a = axis(c); return [a.cx, a.cy];
  };
  const link = (x0, y0, t, label = '', ref = '') => {
    const p = entry(t);
    if (!p) {
      // collegamento verso un'altra vista (vista/id)
      return ref.includes('/') ? `<text x="${x0 + 6}" y="${y0 - 6}" fill="#e879f9" font-size="12" font-weight="600">↗ ${esc(ref)}${label ? ` (${esc(label)})` : ''}</text>` : '';
    }
    return `<line x1="${x0}" y1="${y0}" x2="${p[0]}" y2="${p[1]}" stroke="#e879f9" stroke-width="2" stroke-dasharray="5 4" marker-end="url(#phLink)"/>` +
      (label ? `<text x="${(x0 + p[0]) / 2 + 4}" y="${(y0 + p[1]) / 2 - 4}" fill="#e879f9" font-size="11" font-weight="600">${esc(label)}</text>` : '');
  };
  for (const c of comps) {
    const p = c.physics, k = KINDS[p.kind];
    if (!k) continue;
    const ag = (p.kind === 'conveyor' || p.kind === 'turntable') ? arcGeo(c) : null;
    if (ag) {
      const ppm = convPpm(c, view, def), [x0, y0] = ag.pt(0), [x1, y1] = ag.pt(1), [xm, ym] = ag.pt(0.5);
      const large = Math.abs(ag.sw) > Math.PI ? 1 : 0, sweepf = ag.sw > 0 ? 1 : 0;
      h += `<path d="M${x0} ${y0} A${ag.r} ${ag.r} 0 ${large} ${sweepf} ${x1} ${y1}" fill="none" stroke="${k.color}" stroke-width="3" marker-end="url(#phArr)" opacity=".9"/>
        <text x="${xm}" y="${ym - 8}" fill="${k.color}" font-size="11" text-anchor="middle">${(ag.len / ppm).toFixed(2)} m${p.run || p.gravity ? '' : ' · ⚠ marcia?'}</text>`;
      if (p.next) h += link(x1, y1, byId[p.next], '', p.next);
      else if (p.sink) h += `<text x="${x1 + 4}" y="${y1 + 4}" fill="#94a3b8" font-size="14">⊖</text>`;
      continue;
    }
    if (p.kind === 'turntable') {
      const a = axis(c);
      h += `<circle cx="${a.cx}" cy="${a.cy}" r="${Math.min(a.w, a.h) / 2}" fill="none" stroke="${k.color}" stroke-width="2" stroke-dasharray="5 3"/>
        <line x1="${a.x0}" y1="${a.y0}" x2="${a.x1}" y2="${a.y1}" stroke="${k.color}" stroke-width="2.5" marker-end="url(#phArr)"/>`;
      for (const o of p.outputs || []) h += link(a.cx, a.cy, byId[o.next], `${o.value} · ${o.angle ?? 0}°`, o.next);
      continue;
    }
    if (['axis', 'cylinder', 'body', 'gripper'].includes(p.kind)) {
      const a = axis(c);
      if (p.kind === 'axis' && p.axis !== 'rotary' && p.axis !== 'xy' || p.kind === 'cylinder') {
        const d = ((+c.rotation || 0) + (+p.dir_deg || 0)) * Math.PI / 180, L = a.w / 2;
        h += `<line x1="${a.cx - Math.cos(d) * L}" y1="${a.cy - Math.sin(d) * L}" x2="${a.cx + Math.cos(d) * L}" y2="${a.cy + Math.sin(d) * L}" stroke="${k.color}" stroke-width="2.5" marker-end="url(#phArr)" opacity=".9"/>`;
      } else if (p.axis === 'rotary') {
        const r = Math.min(a.w, a.h) / 2 + 4;
        h += `<path d="M${a.cx + r} ${a.cy} A${r} ${r} 0 1 1 ${a.cx} ${a.cy - r}" fill="none" stroke="${k.color}" stroke-width="2" marker-end="url(#phArr)"/>`;
      } else if (p.axis === 'xy') {
        h += `<path d="M${a.cx - 14} ${a.cy} H${a.cx + 14} M${a.cx} ${a.cy - 14} V${a.cy + 14}" stroke="${k.color}" stroke-width="2"/>`;
      } else if (p.kind === 'gripper') {
        h += `<circle cx="${a.cx}" cy="${a.cy}" r="5" fill="none" stroke="${k.color}" stroke-width="2"/><circle cx="${a.cx}" cy="${a.cy}" r="1.5" fill="${k.color}"/>`;
      }
      h += `<text x="${a.cx}" y="${a.cy - a.h / 2 - 6}" fill="${k.color}" font-size="10" text-anchor="middle">${k.icon} ${esc(c.name || c.id)}</text>`;
      const par = byId[p.parent];
      if (par) {
        const b = axis(par);
        h += `<line x1="${a.cx}" y1="${a.cy}" x2="${b.cx}" y2="${b.cy}" stroke="#a3e635" stroke-width="1.5" stroke-dasharray="2 3"/><circle cx="${b.cx}" cy="${b.cy}" r="3" fill="#a3e635"/>`;
      } else if (p.parent) h += `<text x="${a.cx}" y="${a.cy + a.h / 2 + 12}" fill="#ef4444" font-size="10" text-anchor="middle">⚠ vincolo ${esc(p.parent)}?</text>`;
      continue;
    }
    if (p.kind === 'instrument') {
      const a = axis(c), t = byId[p.on];
      if (t) { const b = axis(t); h += `<line x1="${a.cx}" y1="${a.cy}" x2="${b.cx}" y2="${b.cy}" stroke="${k.color}" stroke-width="1.2" stroke-dasharray="3 3"/>`; }
      h += `<text x="${a.cx}" y="${a.cy - a.h / 2 - 6}" fill="${k.color}" font-size="10" text-anchor="middle">◎ ${esc(p.measure || 'level')}${t ? '' : ' · ⚠ componente?'}</text>`;
      continue;
    }
    if (p.kind === 'conveyor') {
      const a = axis(c), ppm = convPpm(c, view, def), len = (a.w / ppm);
      h += `<line x1="${a.x0}" y1="${a.y0}" x2="${a.x1}" y2="${a.y1}" stroke="${k.color}" stroke-width="3" marker-end="url(#phArr)" opacity=".9"/>
        <text x="${a.cx}" y="${a.cy + a.h / 2 + 13}" fill="${k.color}" font-size="11" text-anchor="middle" transform="rotate(${((a.deg % 360) + 360) % 360 > 90 && ((a.deg % 360) + 360) % 360 < 270 ? a.deg + 180 : a.deg} ${a.cx} ${a.cy})">${len.toFixed(2)} m · ${(+p.speed || 0.5)} m/s${p.run ? ' · ' + esc(p.run) : ' · ⚠ marcia?'}</text>`;
      const nx = byId[p.next];
      if (nx && nx.physics?.kind === 'conveyor' && !arcGeo(nx)) {
        // immissione a metà del successivo: punto esplicito o dal disegno (fine sul fianco)
        const b = axis(nx), bppm = convPpm(nx, view, def);
        let jm = +p.join_at_m;
        if (!(jm > 0)) { const s = (a.x1 - b.x0) * b.ux + (a.y1 - b.y0) * b.uy, d = Math.abs(-(a.x1 - b.x0) * b.uy + (a.y1 - b.y0) * b.ux); if (d <= b.h / 2 + 12 && s / bppm > 0.3) jm = s / bppm; }
        if (jm > 0) {
          const jx = b.x0 + b.ux * jm * bppm, jy = b.y0 + b.uy * jm * bppm;
          h += `<line x1="${a.x1}" y1="${a.y1}" x2="${jx}" y2="${jy}" stroke="#e879f9" stroke-width="2" stroke-dasharray="5 4" marker-end="url(#phLink)"/>
            <circle cx="${jx}" cy="${jy}" r="5" fill="none" stroke="#e879f9" stroke-width="2"/><text x="${jx + 7}" y="${jy - 7}" fill="#e879f9" font-size="11" font-weight="600">⤵ ${jm.toFixed(2)} m</text>`;
        } else h += link(a.x1, a.y1, nx, '', p.next);
      } else if (p.next) h += link(a.x1, a.y1, byId[p.next], '', p.next);
      else if (p.sink) h += `<text x="${a.x1 + 4}" y="${a.y1 + 4}" fill="#94a3b8" font-size="14">⊖</text>`;
    } else if (p.kind === 'diverter') {
      const a = axis(c);
      h += `<circle cx="${a.cx}" cy="${a.cy}" r="9" fill="none" stroke="${k.color}" stroke-width="2.5"/>`;
      for (const o of p.outputs || []) h += link(a.cx, a.cy, byId[o.next], o.value, o.next);
    } else if (p.kind === 'sink') {
      const a = axis(c);
      h += `<text x="${a.cx}" y="${a.cy + 6}" fill="${k.color}" font-size="18" text-anchor="middle">⊖</text>`;
    } else if (p.kind === 'crane') {
      h += craneMark(c, p, k);
    } else if (k.fluid) {
      h += fluidMark(c, p, k, byId);
    } else {
      const m = mountOf(c, view, def), a = axis(c);
      if (!m) { h += `<text x="${a.cx}" y="${a.cy}" fill="#ef4444" font-size="12" text-anchor="middle">⚠ nessun nastro</text>`; continue; }
      const nx = -m.a.uy * (m.a.h / 2 + 6), ny = m.a.ux * (m.a.h / 2 + 6);
      if (p.kind === 'source') {
        h += `<circle cx="${m.a.x0}" cy="${m.a.y0}" r="8" fill="${k.color}" opacity=".85"/><text x="${m.a.x0}" y="${m.a.y0 + 4}" font-size="12" text-anchor="middle" fill="#0f172a">+</text>`;
      } else {
        h += `<line x1="${m.x - nx}" y1="${m.y - ny}" x2="${m.x + nx}" y2="${m.y + ny}" stroke="${k.color}" stroke-width="3"/>
          <line x1="${a.cx}" y1="${a.cy}" x2="${m.x}" y2="${m.y}" stroke="${k.color}" stroke-width="1" stroke-dasharray="2 3" opacity=".7"/>
          <text x="${m.x + nx + 3}" y="${m.y + ny + 11}" fill="${k.color}" font-size="10">${k.icon} ${m.at.toFixed(2)} m${p.kind === 'transfer' && p.mode === 'rotate' ? ' ⟲' : ''}</text>`;
        if ((p.kind === 'transfer' || p.kind === 'pusher') && p.next) h += link(m.x, m.y, byId[p.next], '', p.next);
      }
    }
  }
  return h;
}

/** Geometria dello scaffale di un traslo (px), dalle proprietà e dal riquadro del componente. */
export function craneGeo(c, p) {
  const cols = +p.cols || 20, levels = +p.levels || 5, px = +p.pitch_x_mm || 1200, py = +p.pitch_y_mm || 1500;
  const x0 = +p.x0_mm || 0, y0 = p.y0_mm === undefined || p.y0_mm === '' ? 100 : +p.y0_mm;
  const xmax = +p.x_max_mm || x0 + px * cols + 500, ymax = +p.y_max_mm || y0 + py * (levels - 1) + 500;
  const rx = +c.x || 0, ry = +c.y || 0, rw = +c.w || 600, rh = +c.h || 200;
  return { cols, levels, cw: px / xmax * rw, ch: py / ymax * rh, X: (x) => rx + x / xmax * rw, Y: (y) => ry + rh - y / ymax * rh, x0, y0, px, py, rect: [rx, ry, rw, rh] };
}

/** Scaffale in elevazione: celle (metà sinistra = lato 1, destra = lato 2), P&D alla colonna 0. */
export function rackSvg(g, occ = null) {
  let h = '';
  const occSet = occ ? new Set(occ) : null;
  for (let col = 0; col <= g.cols; col++) {
    const cx = g.X(g.x0 + col * g.px);
    for (let l = 1; l <= g.levels; l++) {
      const cy = g.Y(g.y0 + (l - 1) * g.py);
      const x = cx - g.cw / 2 + 1, y = cy - g.ch + 2, w = g.cw - 2, hh = g.ch - 3;
      if (col === 0) { if (l === 1) h += `<rect x="${x}" y="${y}" width="${w}" height="${hh}" fill="#22d3ee22" stroke="#22d3ee" stroke-width=".8"/>`; continue; }
      h += `<rect x="${x}" y="${y}" width="${w}" height="${hh}" fill="none" stroke="#334155" stroke-width=".6"/>`;
      if (occSet) {
        for (const side of [0, 1]) {
          const i = (side * (g.cols + 1) + col) * g.levels + (l - 1);
          if (occSet.has(i)) h += `<rect x="${x + 1 + side * w / 2}" y="${y + hh * 0.25}" width="${w / 2 - 2}" height="${hh * 0.7}" fill="${side ? '#a16207' : '#c8915a'}" opacity=".85"/>`;
        }
      }
    }
  }
  return h;
}

function craneMark(c, p, k) {
  const g = craneGeo(c, p);
  const [rx, ry, rw, rh] = g.rect;
  return `<rect x="${rx}" y="${ry}" width="${rw}" height="${rh}" fill="none" stroke="${k.color}" stroke-dasharray="5 4"/>` + rackSvg(g) +
    `<text x="${rx + 4}" y="${ry - 6}" fill="${k.color}" font-size="11">🏗 ${g.cols} col × ${g.levels} liv · passo ${g.px}×${g.py} mm · X ${p.x_target ? esc(p.x_target) : '⚠ quota X?'}</text>`;
}

/** Annotazione di un componente dei fluidi. */
function fluidMark(c, p, k, byId) {
  const x = +c.x || 0, y = +c.y || 0, w = +c.w || 40, hh = +c.h || 40;
  const tag = (t, yy) => `<text x="${x + w / 2}" y="${yy}" fill="${k.color}" font-size="10" text-anchor="middle">${esc(t)}</text>`;
  const box = `<rect x="${x - 3}" y="${y - 3}" width="${w + 6}" height="${hh + 6}" fill="none" stroke="${k.color}" stroke-width="1.5" stroke-dasharray="4 3" rx="4"/>`;
  const center = (id) => { const t = byId[id]; return t ? [(+t.x || 0) + (+t.w || 0) / 2, (+t.y || 0) + (+t.h || 0) / 2] : null; };
  switch (p.kind) {
    case 'tank': return box + tag(`${k.icon} ${p.volume_m3 || 1} m³${p.elevation_m ? ` · quota ${p.elevation_m} m` : ''}`, y - 8);
    case 'pipe': {
      const a = center(p.from), b = center(p.to);
      const ax = axis(c);
      let h = `<line x1="${ax.x0}" y1="${ax.y0}" x2="${ax.x1}" y2="${ax.y1}" stroke="${k.color}" stroke-width="2" stroke-dasharray="2 3"/>`;
      if (a && b) h += `<line x1="${a[0]}" y1="${a[1]}" x2="${b[0]}" y2="${b[1]}" stroke="${k.color}" stroke-width="1.5" stroke-dasharray="6 4" marker-end="url(#phLink)" opacity=".7"/>`;
      return h + `<text x="${ax.cx + 6}" y="${ax.cy - 6}" fill="${k.color}" font-size="10">${esc(p.from || '?')} → ${esc(p.to || '?')}${p.elements ? ` · ${esc(p.elements)}` : ''}</text>`;
    }
    case 'heater': {
      const t = center(p.on);
      return box + tag(`${k.icon} ${p.power_kw || 10} kW`, y - 8) + (t ? `<line x1="${x + w / 2}" y1="${y + hh / 2}" x2="${t[0]}" y2="${t[1]}" stroke="${k.color}" stroke-dasharray="3 3"/>` : '');
    }
    case 'pump': return box + tag(`${k.icon} ${p.head_m || 20} m · ${p.q_max || 10} m³/h`, y - 8);
    case 'valve': return box + tag(`${k.icon} Kv ${p.kv || 10}${p.analog ? ' mod.' : ''}`, y - 8);
    default: return box + tag(`${k.icon} ${k.label}`, y - 8);
  }
}

/** Livello delle unità di carico in movimento sopra una vista (runtime). */
export class PhysLayer {
  constructor(svg, renderer = null) {
    this.renderer = renderer;
    this.g = document.createElementNS(NS, 'g');
    this.g.setAttribute('class', 'phys-items');
    this.g.style.pointerEvents = 'none';
    svg.appendChild(this.g);
    this.els = new Map();
  }
  /** items: [id, x, y, angolo, lunghezza px, larghezza px, colore, incastrata, barcode] */
  set(items) {
    const seen = new Set();
    for (const [id, x, y, a, l, w, col, jam, code] of items || []) {
      seen.add(id);
      let el = this.els.get(id);
      if (!el) {
        el = document.createElementNS(NS, 'g');
        el.innerHTML = `<rect rx="2" stroke="#1f2937" stroke-width="1"/><line stroke="#0f172a" stroke-width="1" opacity=".35"/><title></title>`;
        this.g.appendChild(el);
        this.els.set(id, el);
      }
      const r = el.firstChild, ln = el.children[1];
      r.setAttribute('x', -l / 2); r.setAttribute('y', -w / 2); r.setAttribute('width', l); r.setAttribute('height', w);
      r.setAttribute('fill', col); r.setAttribute('stroke', jam ? '#ef4444' : '#1f2937'); r.setAttribute('stroke-width', jam ? 3 : 1);
      ln.setAttribute('x1', -l / 2 + 2); ln.setAttribute('x2', l / 2 - 2); ln.setAttribute('y1', 0); ln.setAttribute('y2', 0);
      el.lastChild.textContent = `${code || '(senza etichetta)'} · unità ${id}${jam ? ' · INCASTRATA' : ''}`;
      el.setAttribute('transform', `translate(${x} ${y}) rotate(${a})`);
    }
    for (const [id, el] of this.els) if (!seen.has(id)) { el.remove(); this.els.delete(id); }
  }
  clear() { this.set([]); this.flows([]); this.cranes([]); this.mech({}); }

  /**
   * Meccanismi e stati dei componenti: d.mech[vista] = [id, a,b,c,d,e,f, tipo, valore] (posa e carro/rotore/ganasce),
   * d.tables[vista] = [id, angolo], d.acts[vista] = [id, corsa 0..1], d.rev[vista] = [id] (nastri in marcia indietro).
   */
  mech(d, view) {
    const host = this.g.ownerSVGElement || this.g.parentNode;
    const r = this.renderer;
    const el = (id) => host.querySelector(`g[data-id="${CSS.escape(String(id))}"]`);
    const local = (g, part) => {
      // fattore px → unità del simbolo (svg annidato con viewBox)
      const svg = part.ownerSVGElement;
      const vb = svg?.viewBox?.baseVal, wpx = +svg?.getAttribute('width');
      return vb && wpx ? vb.width / wpx : 1;
    };
    const seen = new Set();
    for (const [id, a, b, c, dd, e, f, kind, val] of d.mech?.[view] || []) {
      seen.add(id);
      const ident = a === 1 && b === 0 && c === 0 && dd === 1 && e === 0 && f === 0;
      r?.setPose(id, ident ? '' : `matrix(${a} ${b} ${c} ${dd} ${e} ${f}) `);
      const g = el(id);
      if (!g) continue;
      if (kind === 'lin') g.querySelectorAll('[data-el="carriage"], [data-axis]').forEach((p) => p.setAttribute('transform', p.dataset.axis === 'y' ? `translate(0 ${val * local(g, p)})` : `translate(${val * local(g, p)} 0)`));
      else if (kind === 'rot') g.querySelectorAll('[data-el="rotor"]').forEach((p) => { const pv = (p.getAttribute('data-pivot') || '0 0'); p.setAttribute('transform', `rotate(${val} ${pv})`); });
      else if (kind === 'grip') g.querySelectorAll('[data-grip]').forEach((p) => p.setAttribute('transform', `translate(${val * 6 * +p.dataset.grip} 0)`));
    }
    for (const id of this.posed || []) if (!seen.has(id)) r?.setPose(id, '');
    this.posed = seen;
    for (const [id, ang] of d.tables?.[view] || []) {
      el(id)?.querySelectorAll('[data-el="table"], [data-el="deck"]').forEach((p) => p.setAttribute('transform', `rotate(${ang} ${p.getAttribute('data-pivot') || '0 0'})`));
    }
    const acts = new Map((d.acts?.[view] || []).map(([id, v]) => [id, v]));
    for (const g of host.querySelectorAll('g.phys-act')) if (!acts.has(g.dataset.id)) g.classList.remove('phys-act');
    for (const [id, v] of acts) {
      const g = el(id);
      if (!g) continue;
      g.classList.toggle('phys-act', v > 0.5);
      g.querySelectorAll('[data-stroke]').forEach((p) => p.setAttribute('transform', p.dataset.axis === 'x' ? `translate(${v * +p.dataset.stroke} 0)` : `translate(0 ${v * +p.dataset.stroke})`));
    }
    const rev = new Set(d.rev?.[view] || []);
    for (const g of host.querySelectorAll('g.phys-rev')) if (!rev.has(g.dataset.id)) g.classList.remove('phys-rev');
    for (const id of rev) el(id)?.classList.add('phys-rev');
  }

  /** Trasloelevatori: scaffale (statico, con occupazione se tracciata), colonna, carro, carico, forche. */
  cranes(list) {
    this.cg ||= new Map();
    const seen = new Set();
    for (const c of list || []) {
      seen.add(c.id);
      let e = this.cg.get(c.id);
      if (!e) {
        e = { g: document.createElementNS(NS, 'g'), rack: document.createElementNS(NS, 'g'), dyn: document.createElementNS(NS, 'g'), occKey: null };
        e.g.append(e.rack, e.dyn);
        this.g.insertBefore(e.g, this.g.firstChild);
        this.cg.set(c.id, e);
      }
      const [rx, ry, rw, rh] = c.rect;
      const geo = { cols: c.cols, levels: c.levels, cw: c.cw, ch: c.ch, x0: 0, y0: 0, px: 1, py: 1,
        X: (col) => c.x0 + col * c.cw, Y: (l) => c.y0 - l * c.ch };
      const key = JSON.stringify(c.occ) + c.cols + c.levels;
      if (e.occKey !== key) { e.rack.innerHTML = rackSvg(geo, c.track ? c.occ : null); e.occKey = key; }
      const cw = c.cw * 0.9, chh = c.ch * 0.42, col = c.fault ? '#ef4444' : '#facc15';
      const fork = Math.abs(c.z) > 0.03 ? `<rect x="${c.x - cw * 0.35 + c.z * cw * 0.45}" y="${c.y + 1}" width="${cw * 0.7}" height="3" fill="#fb923c"/>` : '';
      const load = c.loaded ? `<rect x="${c.x - cw * 0.38}" y="${c.y - chh * 1.25}" width="${cw * 0.76}" height="${chh * 1.15}" fill="#a16207" stroke="#451a03" stroke-width="1" rx="1"/>${c.count > 1 ? `<text x="${c.x}" y="${c.y - chh * 0.5}" fill="#fff" font-size="9" text-anchor="middle">×${c.count}</text>` : ''}` : '';
      e.dyn.innerHTML = `<line x1="${c.x}" y1="${ry}" x2="${c.x}" y2="${ry + rh}" stroke="${col}" stroke-width="4" opacity=".9"/>
        <rect x="${c.x - cw / 2}" y="${ry + rh - 6}" width="${cw}" height="6" fill="${col}"/>
        <rect x="${c.x - cw / 2}" y="${c.y - 2}" width="${cw}" height="5" fill="${col}" stroke="#0f172a" stroke-width=".8"/>${fork}${load}
        <title>traslo ${c.id}${c.fault ? ' · GUASTO' : ''}${c.loaded ? ' · carico' : ''}</title>`;
      void rx; void rw;
    }
    for (const [id, e] of this.cg) if (!seen.has(id)) { e.g.remove(); this.cg.delete(id); }
  }

  /** Tubazioni con portata: classe "phys-flow" sul componente (tubo animato). */
  flows(list) {
    const host = this.g.ownerSVGElement || this.g.parentNode;
    // il tubo e i suoi tratti di disegno (id_seg1, id_seg2…)
    const els = new Set();
    for (const f of list || []) {
      const id = CSS.escape(String(f[0]));
      host.querySelectorAll(`g[data-id="${id}"], g[data-id^="${id}_seg"]`).forEach((el) => els.add(el));
    }
    for (const el of host.querySelectorAll('g.phys-flow')) if (!els.has(el)) el.classList.remove('phys-flow');
    for (const el of els) el.classList.add('phys-flow');
  }
}
