//! Fisica dei nuovi elementi: curva (arco), trasferimento pop-up, spintore, macchina con
//! sosta, tavola rotante, nastro reversibile, robot cartesiano (asse X + cilindro Z +
//! pinza vincolati) che preleva da un nastro e deposita su un altro, strumento di livello,
//! segnaposto {device} nei tag della fisica.
use std::time::Duration;
use wcs_scada::{app, config::Config, value::Value};

async fn wait(what: &str, cond: impl Fn() -> bool) {
    for _ in 0..300 {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    panic!("timeout: {what}");
}

const LINE: &str = r##"{ "title": "L", "width": 900, "height": 400, "physics": { "scale_mm": 10 }, "components": [
  { "id": "A", "type": "conveyor", "x": 0, "y": 0, "w": 100, "h": 40,
    "physics": { "kind": "conveyor", "run": "R", "next": "CU", "speed": 1, "accel": 20, "decel": 20, "dwell_s": 0.5 } },
  { "id": "CU", "type": "symbol", "x": 100, "y": 0, "w": 60, "h": 60,
    "physics": { "kind": "conveyor", "run": "R", "next": "B", "speed": 1, "accel": 20, "decel": 20, "arc": { "cx": 0, "cy": 1, "r": 0.75, "a0": -90, "sweep": 90 } } },
  { "id": "B", "type": "conveyor", "x": 200, "y": 0, "w": 300, "h": 40,
    "physics": { "kind": "conveyor", "run": "R", "sink": true, "speed": 1, "accel": 20, "decel": 20 } },
  { "id": "TR", "type": "rect", "x": 290, "y": 0, "w": 20, "h": 40,
    "physics": { "kind": "transfer", "on": "B", "at_m": 1.0, "cmd": "TR.Up", "time_s": 0.1, "transfer_s": 0.2, "next": "S1", "fb_ext": "TR.IsUp" } },
  { "id": "S1", "type": "conveyor", "x": 280, "y": 60, "w": 100, "h": 40, "rotation": 90,
    "physics": { "kind": "conveyor", "run": "R", "next": "K1", "speed": 1, "accel": 20, "decel": 20 } },
  { "id": "K1", "type": "rect", "x": 280, "y": 200, "w": 20, "h": 20, "physics": { "kind": "sink", "count_tag": "K1" } },
  { "id": "PEP", "type": "rect", "x": 0, "y": 0, "w": 10, "h": 10, "physics": { "kind": "photocell", "on": "B", "at_m": 1.9, "tag": "PEP" } },
  { "id": "P", "type": "rect", "x": 390, "y": -30, "w": 20, "h": 30,
    "physics": { "kind": "pusher", "on": "B", "at_m": 2.0, "cmd": "P.Cmd", "time_s": 0.1, "count_tag": "PCnt", "fb_ext": "P.Ext" } },
  { "id": "SRC", "type": "label", "x": 0, "y": -30, "w": 40, "h": 20,
    "physics": { "kind": "source", "on": "A", "interval_min": 1.2, "max_items": 3, "barcodes": "U{n}" } }
]}"##;

const ROUTE: &str = r##"{ "title": "R", "width": 900, "height": 400, "physics": { "scale_mm": 10 }, "components": [
  { "id": "E", "type": "symbol", "x": 0, "y": 0, "w": 100, "h": 40, "custom": { "device": "E1" },
    "physics": { "kind": "conveyor", "run": "{device}.Run", "next": "TT", "speed": 1, "accel": 20, "decel": 20 } },
  { "id": "TT", "type": "symbol", "x": 100, "y": 0, "w": 60, "h": 40,
    "physics": { "kind": "turntable", "run": "R2", "position": "TT.Pos", "switch_s": 0.3, "fb_tag": "TT.Fb", "speed": 1, "accel": 20, "decel": 20,
      "outputs": [ { "value": "1", "next": "F", "angle": 0 }, { "value": "2", "next": "G", "angle": 90 } ] } },
  { "id": "F", "type": "conveyor", "x": 160, "y": 0, "w": 100, "h": 40, "physics": { "kind": "conveyor", "run": "R2", "next": "K2", "speed": 1, "accel": 20, "decel": 20 } },
  { "id": "G", "type": "conveyor", "x": 110, "y": 50, "w": 100, "h": 40, "rotation": 90, "physics": { "kind": "conveyor", "run": "R2", "next": "K3", "speed": 1, "accel": 20, "decel": 20 } },
  { "id": "K2", "type": "rect", "x": 260, "y": 0, "w": 20, "h": 20, "physics": { "kind": "sink", "count_tag": "K2" } },
  { "id": "K3", "type": "rect", "x": 110, "y": 200, "w": 20, "h": 20, "physics": { "kind": "sink", "count_tag": "K3" } },
  { "id": "SRC2", "type": "label", "x": 0, "y": -30, "w": 40, "h": 20, "physics": { "kind": "source", "on": "E", "interval_min": 100, "max_items": 1 } },
  { "id": "I", "type": "conveyor", "x": 0, "y": 200, "w": 100, "h": 40, "physics": { "kind": "conveyor", "run": "OFF" } },
  { "id": "H", "type": "conveyor", "x": 100, "y": 200, "w": 100, "h": 40,
    "physics": { "kind": "conveyor", "run": "R3", "reverse_tag": "H.Rev", "back": "I", "speed": 1, "accel": 20, "decel": 20 } },
  { "id": "M", "type": "conveyor", "x": 300, "y": 300, "w": 300, "h": 40, "physics": { "kind": "conveyor", "run": "R5", "sink": true, "speed": 1, "accel": 20, "decel": 20 } },
  { "id": "N", "type": "conveyor", "x": 500, "y": 240, "w": 100, "h": 40, "rotation": 90, "physics": { "kind": "conveyor", "run": "R5", "next": "M", "join_at_m": 2.0, "speed": 1, "accel": 20, "decel": 20 } },
  { "id": "SRC5", "type": "label", "x": 600, "y": 200, "w": 40, "h": 20, "physics": { "kind": "source", "on": "N", "interval_min": 100, "max_items": 1 } },
  { "id": "PM1", "type": "rect", "x": 0, "y": 0, "w": 5, "h": 5, "physics": { "kind": "photocell", "on": "M", "at_m": 0.5, "tag": "PM1" } },
  { "id": "PM2", "type": "rect", "x": 0, "y": 0, "w": 5, "h": 5, "physics": { "kind": "photocell", "on": "M", "at_m": 2.6, "tag": "PM2" } },
  { "id": "SRC3", "type": "label", "x": 100, "y": 170, "w": 40, "h": 20, "physics": { "kind": "source", "on": "H", "interval_min": 100, "max_items": 1 } }
]}"##;

const ROBOT: &str = r##"{ "title": "P", "width": 900, "height": 400, "physics": { "scale_mm": 10 }, "components": [
  { "id": "PA", "type": "conveyor", "x": 0, "y": 0, "w": 100, "h": 40, "physics": { "kind": "conveyor", "run": "R4", "speed": 1, "accel": 20, "decel": 20 } },
  { "id": "PB", "type": "conveyor", "x": 300, "y": 0, "w": 100, "h": 40, "physics": { "kind": "conveyor", "run": "OFF" } },
  { "id": "PEA", "type": "rect", "x": 0, "y": 0, "w": 5, "h": 5, "physics": { "kind": "photocell", "on": "PA", "at_m": 0.9, "tag": "PEA" } },
  { "id": "SRC4", "type": "label", "x": 0, "y": -30, "w": 40, "h": 20, "physics": { "kind": "source", "on": "PA", "interval_min": 100, "max_items": 1 } },
  { "id": "X", "type": "symbol", "x": 0, "y": -200, "w": 500, "h": 40,
    "physics": { "kind": "axis", "axis": "linear", "target": "X.T", "pos": "X.P", "inpos": "X.In", "vmax": 2, "acc": 4 } },
  { "id": "Z", "type": "symbol", "x": 60, "y": -150, "w": 40, "h": 40,
    "physics": { "kind": "cylinder", "parent": "X", "cmd": "Z.Cmd", "dir_deg": 90, "stroke_mm": 1300, "time_s": 0.2, "fb_ext": "Z.Ext", "fb_ret": "Z.Ret" } },
  { "id": "GR", "type": "symbol", "x": 70, "y": -120, "w": 20, "h": 20,
    "physics": { "kind": "gripper", "parent": "Z", "cmd": "G.Close", "time_s": 0.1, "tag": "G.Part" } },
  { "id": "T", "type": "tank", "x": 600, "y": 0, "w": 60, "h": 100, "physics": { "kind": "tank", "volume_m3": 2, "init_level": 40 } },
  { "id": "LT", "type": "symbol", "x": 680, "y": 0, "w": 30, "h": 30, "physics": { "kind": "instrument", "on": "T", "measure": "level", "tag": "LT" } }
]}"##;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn curves_transfers_tables_reverse_and_robot() {
    let dir = std::env::temp_dir().join(format!("wcs_mech_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("views")).unwrap();
    std::fs::write(dir.join("plant.yaml"), "plant: { name: T }\nserver: { database: t.db, web_root: . }\ndrivers: [ { name: SIM, protocol: sim, poll_ms: 20 } ]\n").unwrap();
    let tags: String = [
        "R:bool", "OFF:bool", "TR.Up:bool", "TR.IsUp:bool", "K1:u16", "PEP:bool", "P.Cmd:bool", "P.Ext:bool", "PCnt:u16",
        "E1.Run:bool", "R2:bool", "TT.Pos:u16", "TT.Fb:u16", "K2:u16", "K3:u16", "R3:bool", "H.Rev:bool",
        "R5:bool", "PM1:bool", "PM2:bool", "R4:bool", "PEA:bool", "X.T:f32", "X.P:f32", "X.In:bool", "Z.Cmd:bool", "Z.Ext:bool", "Z.Ret:bool", "G.Close:bool", "G.Part:bool", "LT:f32",
    ]
    .iter()
    .map(|m| {
        let (n, t) = m.split_once(':').unwrap();
        format!("- {{ name: {n}, driver: SIM, address: {}, type: {t}, writable: true }}\n", n.to_lowercase().replace('.', "_"))
    })
    .collect();
    std::fs::write(dir.join("project.yaml"), format!("tags:\n{tags}physics:\n  step_ms: 10\n")).unwrap();
    std::fs::write(dir.join("views/l.json"), LINE).unwrap();
    std::fs::write(dir.join("views/r.json"), ROUTE).unwrap();
    std::fs::write(dir.join("views/p.json"), ROBOT).unwrap();
    let path = dir.join("plant.yaml");
    let a = app::start(Config::load_base(&path).unwrap(), Config::load(&path).unwrap()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let st = a.physics.status(&a);
    assert!(st["errors"].as_array().unwrap().is_empty(), "{}", st["errors"]);
    let comp = |k: &str| a.physics.status(&a)["components"].as_array().unwrap().iter().find(|c| c["key"] == k).cloned().unwrap_or_default();
    // curva: lunghezza dall'arco (raggio 45 px × π/2 = 0,707 m a 10 mm/px)
    assert!((comp("l/CU")["len"].as_f64().unwrap() - 0.7069).abs() < 0.01, "{}", comp("l/CU"));

    let v = |n: &str| a.db.value(n);
    let n = |n: &str| a.db.value(n).as_i64().unwrap_or(-1);
    let w = |t: &'static str, x: Value| {
        let db = a.db.clone();
        async move { db.write(t, x).await.unwrap() }
    };
    a.physics.command(&a, "start", &serde_json::Value::Null).unwrap();
    a.physics.command(&a, "speed", &serde_json::json!({"factor": 4})).unwrap();

    // --- linea: 1ª unità deviata dal pop-up sul laterale, 2ª spinta fuori, 3ª a fine nastro
    w("TR.Up", Value::Bool(true)).await;
    w("R", Value::Bool(true)).await;
    wait("pop-up alzato", || v("TR.IsUp") == Value::Bool(true)).await;
    wait("1ª unità sul laterale fino al pozzo K1", || n("K1") == 1).await;
    w("TR.Up", Value::Bool(false)).await;
    wait("2ª unità alla fotocellula prima dello spintore", || v("PEP") == Value::Bool(true)).await;
    w("P.Cmd", Value::Bool(true)).await;
    wait("spinta fuori", || n("PCnt") == 1).await;
    w("P.Cmd", Value::Bool(false)).await;
    wait("3ª unità consegnata a fine nastro", || a.physics.status(&a)["stats"]["delivered"].as_u64() == Some(2)).await;
    assert_eq!(a.physics.status(&a)["stats"]["removed"], 1, "l'unità spinta senza destinazione è uno scarto");

    // --- tavola rotante: ruota a 90° (uscita 2) e consegna sul nastro G
    w("TT.Pos", Value::Int(2)).await;
    wait("tavola ruotata", || v("TT.Fb") == Value::Int(2)).await;
    let tt = a.physics.status(&a)["components"].as_array().unwrap().iter().find(|c| c["key"] == "r/TT" && c["kind"] == "turntable").cloned().unwrap();
    assert_eq!(tt["angle"], 90.0);
    w("E1.Run", Value::Bool(true)).await; // tag da {device}.Run
    w("R2", Value::Bool(true)).await;
    wait("unità uscita sulla G (90°)", || n("K3") == 1).await;
    assert_eq!(n("K2"), 0);

    // --- nastro reversibile: in marcia indietro l'unità passa sul nastro a monte I
    w("H.Rev", Value::Bool(true)).await;
    w("R3", Value::Bool(true)).await;
    wait("unità sul nastro a monte", || a.physics.status(&a)["items"].as_array().unwrap().iter().any(|i| i["on"] == "r/I")).await;

    // --- infeed su un merge: il pacco entra a 2 m dall'inizio del nastro principale
    assert_eq!(comp("r/N")["join"], 2.0);
    w("R5", Value::Bool(true)).await;
    wait("pacco sul principale dopo il punto d'immissione", || v("PM2") == Value::Bool(true)).await;
    assert_eq!(v("PM1"), Value::Bool(false), "non è passato dall'inizio del principale");

    // --- robot: X (asse lineare) → Z (cilindro vincolato a X) → pinza (vincolata a Z)
    w("R4", Value::Bool(true)).await;
    wait("pezzo in fondo a PA", || v("PEA") == Value::Bool(true)).await;
    w("Z.Cmd", Value::Bool(true)).await;
    wait("Z giù", || v("Z.Ext") == Value::Bool(true)).await;
    w("G.Close", Value::Bool(true)).await;
    wait("pezzo in presa", || v("G.Part") == Value::Bool(true)).await;
    assert_eq!(v("PEA"), Value::Bool(false), "il pezzo ha lasciato il nastro");
    w("Z.Cmd", Value::Bool(false)).await;
    wait("Z su", || v("Z.Ret") == Value::Bool(true)).await;
    w("X.T", Value::Float(3000.0)).await;
    wait("X in posizione", || v("X.In") == Value::Bool(true) && (v("X.P").as_f64().unwrap_or(0.0) - 3000.0).abs() < 1.0).await;
    w("Z.Cmd", Value::Bool(true)).await;
    wait("Z giù su PB", || v("Z.Ext") == Value::Bool(true)).await;
    w("G.Close", Value::Bool(false)).await;
    wait("pezzo rilasciato", || v("G.Part") == Value::Bool(false)).await;
    let items = a.physics.status(&a)["items"].clone();
    assert!(items.as_array().unwrap().iter().any(|i| i["on"] == "p/PB"), "pezzo depositato su PB: {items}");
    // strumento: livello del serbatoio
    assert!((v("LT").as_f64().unwrap_or(0.0) - 40.0).abs() < 0.5, "LT = {:?}", v("LT"));
    let x = comp("p/GR");
    assert_eq!(x["parent"], "p/Z");
}
