//! File di progetto .inssw: esporta, nuovo progetto (con backup automatico), riapri dal file,
//! ripristino da backup; la sicurezza resta quella attuale se richiesto.
use std::time::Duration;
use in_ssw::{app, bundle, config::Config};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn export_new_open_and_restore() {
    let dir = std::env::temp_dir().join(format!("wcs_bundle_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for d in ["views", "rules", "scripts", "symbols"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(
        dir.join("plant.yaml"),
        "plant: { name: Prova }\nserver: { database: t.db, web_root: . }\nscripting: { python: python3, module: scripts }\ndrivers: [ { name: SIM, protocol: sim, poll_ms: 50 } ]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("project.yaml"),
        "areas: [ { name: Linea } ]\ntags:\n- { name: A, driver: SIM, address: a, type: bool, writable: true, area: Linea }\n- { name: B, driver: SIM, address: b, type: u16, writable: true }\n",
    )
    .unwrap();
    std::fs::write(dir.join("views/main.json"), r#"{"title":"Main","width":800,"height":600,"components":[]}"#).unwrap();
    std::fs::write(dir.join("views/second.json"), r#"{"title":"Second","width":800,"height":600,"components":[]}"#).unwrap();
    std::fs::write(dir.join("scripts/hello.py"), "def hello(payload, ctx):\n    return {'ok': True}\n").unwrap();
    std::fs::write(dir.join("symbols/s1.svg"), r#"<svg viewBox="0 0 10 10"><rect id="body" width="10" height="10"/></svg>"#).unwrap();
    let path = dir.join("plant.yaml");
    let a = app::start(Config::load_base(&path).unwrap(), Config::load(&path).unwrap()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;

    // esporta: progetto + viste + script + simboli
    let b = bundle::export(&a, "Linea di prova", "test").unwrap();
    assert_eq!(b.format, bundle::FORMAT);
    assert_eq!(b.name, "Linea di prova");
    assert_eq!(b.project.tags.len(), 2);
    for f in ["views/main.json", "views/second.json", "scripts/hello.py", "symbols/s1.svg"] {
        assert!(b.files.contains_key(f), "manca {f}: {:?}", b.files.keys());
    }
    let saved = serde_json::to_string(&b).unwrap();

    // nuovo progetto: vuoto (una vista iniziale), backup automatico del precedente
    let out = bundle::import(&a, bundle::empty(&a, "Nuovo impianto"), true, "test", "prima-di-nuovo").await.unwrap();
    assert!(out.backup.ends_with("prima-di-nuovo.inssw"), "{}", out.backup);
    assert_eq!(a.cfg().project.tags.len(), 0);
    assert!(dir.join("views/home.json").exists() && !dir.join("views/main.json").exists());
    assert!(!dir.join("scripts/hello.py").exists(), "script del vecchio progetto rimossi");
    assert_eq!(bundle::list_backups(&a).len(), 1);

    // riapri il progetto dal file salvato
    let back: bundle::Bundle = serde_json::from_str(&saved).unwrap();
    let out = bundle::import(&a, back, true, "test", "prima-di-apri").await.unwrap();
    assert_eq!(out.views, 2);
    assert_eq!(a.cfg().project.tags.len(), 2);
    assert!(dir.join("views/main.json").exists() && !dir.join("views/home.json").exists());
    assert!(dir.join("scripts/hello.py").exists());
    assert!(a.db.def("A").is_some(), "tag di nuovo attivi");

    // ripristino del backup "prima-di-nuovo" (= progetto originale)
    let list = bundle::list_backups(&a);
    assert_eq!(list.len(), 2);
    let first = list.iter().find(|b| b.file.ends_with("prima-di-nuovo.inssw")).unwrap();
    let restored = bundle::read_backup(&a, &first.file).unwrap();
    assert_eq!(restored.project.tags.len(), 2);

    // vecchi file di progetto (.ptwcs, formato ptwcs-project): elencati e ripristinabili
    let mut legacy = serde_json::to_value(bundle::read_backup(&a, &first.file).unwrap()).unwrap();
    legacy["format"] = "ptwcs-project".into();
    std::fs::write(dir.join("backups/20000101-000000-vecchio.ptwcs"), legacy.to_string()).unwrap();
    assert!(bundle::list_backups(&a).iter().any(|b| b.file.ends_with("vecchio.ptwcs")));
    let old = bundle::read_backup(&a, "20000101-000000-vecchio.ptwcs").unwrap();
    assert_eq!(old.format, bundle::FORMAT_OLD);
    bundle::import(&a, old, true, "test", "prima-di-vecchio").await.unwrap();
    assert_eq!(a.cfg().project.tags.len(), 2, "progetto del vecchio formato aperto");

    // file non validi: formato sbagliato, percorsi pericolosi, progetto non valido → nessuna modifica
    let mut bad = bundle::export(&a, "", "test").unwrap();
    bad.files.insert("views/../../etc.json".into(), "{}".into());
    assert!(bundle::import(&a, bad, true, "test", "x").await.is_err());
    let mut bad = bundle::export(&a, "", "test").unwrap();
    bad.project.tags[0].driver = "INESISTENTE".into();
    assert!(bundle::import(&a, bad, true, "test", "x").await.is_err());
    assert_eq!(a.cfg().project.tags.len(), 2, "il progetto non è cambiato");
    assert!(bundle::read_backup(&a, "../plant.yaml").is_err());
}

#[test]
fn tag_library_text_and_std_library() {
    use in_ssw::taglib;
    let dir = std::env::temp_dir().join(format!("wcs_taglib_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("udts.json"), r#"[{"name":"A","params":[{"name":"Base","default":0}],"members":[{"name":"X","type":"bool","address":"q{Base}"}]}]"#).unwrap();
    let mut types = taglib::read_std(&dir).unwrap();
    assert_eq!(types.len(), 1);
    let lib = taglib::parse(&taglib::to_text(&taglib::TagLibrary { udt_types: types.clone(), ..Default::default() }).unwrap()).unwrap();
    types.push(taglib::TagLibrary { ..lib }.udt_types[0].clone());
    types[1].name = "B".into();
    taglib::write_std(&dir, &types).unwrap();
    assert_eq!(taglib::read_std(&dir).unwrap().len(), 2);
    assert!(dir.join("udts.json.bak").exists());
    types[1].name = "A".into();
    assert!(taglib::write_std(&dir, &types).is_err(), "nomi ripetuti rifiutati");
    assert_eq!(taglib::read_std(&dir).unwrap().len(), 2, "libreria invariata");
    let _ = std::fs::remove_dir_all(dir);
}

/// PLC definiti nel progetto (Designer): aggiunta, sostituzione di quelli di plant.yaml,
/// validazione, applicazione a caldo e salvataggio in project.yaml.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn drivers_defined_in_project() {
    use in_ssw::config::{DriverConfig, Protocol};
    let dir = std::env::temp_dir().join(format!("wcs_drv_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("views")).unwrap();
    // nessun driver in plant.yaml tranne uno "storico"
    std::fs::write(dir.join("plant.yaml"), "plant: { name: P }\nserver: { database: t.db, web_root: . }\ndrivers: [ { name: OLD, protocol: sim, poll_ms: 50 } ]\n").unwrap();
    std::fs::write(dir.join("project.yaml"), "drivers:\n- { name: INT, protocol: sim, poll_ms: 50 }\ntags:\n- { name: A, driver: INT, address: a, type: u16, writable: true }\n").unwrap();
    let path = dir.join("plant.yaml");
    let a = in_ssw::app::start(Config::load_base(&path).unwrap(), Config::load(&path).unwrap()).await.unwrap();
    assert_eq!(a.cfg().drivers.len(), 2);
    assert_eq!(a.plant_drivers().len(), 1);

    // nuovo PLC Modbus + override del driver di plant.yaml
    let mut p = a.cfg().project.clone();
    let mb: DriverConfig = serde_json::from_value(serde_json::json!({"name": "PLC1", "protocol": "modbus", "host": "127.0.0.1", "port": 1502, "poll_ms": 200})).unwrap();
    p.drivers.push(mb);
    p.drivers.push(serde_json::from_value(serde_json::json!({"name": "OLD", "protocol": "sim", "poll_ms": 500, "description": "sostituito"})).unwrap());
    p.tags.push(serde_json::from_value(serde_json::json!({"name": "B", "driver": "PLC1", "address": "hr:3", "type": "u16"})).unwrap());
    a.apply_project(p.clone()).unwrap();
    let cfg = a.cfg();
    assert_eq!(cfg.drivers.len(), 3, "OLD sostituito, non duplicato");
    assert_eq!(cfg.drivers.iter().find(|d| d.name == "OLD").unwrap().poll_ms, 500);
    assert!(matches!(cfg.drivers.iter().find(|d| d.name == "PLC1").unwrap().protocol, Protocol::Modbus));
    let saved = std::fs::read_to_string(dir.join("project.yaml")).unwrap();
    assert!(saved.contains("name: PLC1") && saved.contains("port: 1502"), "{saved}");
    assert!(!saved.contains("rack:") && !saved.contains("endpoint:"), "solo i campi utili: {saved}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(a.board.read().unwrap().contains_key("PLC1"), "driver avviato a caldo");

    // validazione: IP mancante, nome con spazi, duplicato, tag su PLC inesistente
    let mut bad = p.clone();
    bad.drivers.push(serde_json::from_value(serde_json::json!({"name": "S7X", "protocol": "s7"})).unwrap());
    assert!(format!("{:#}", a.apply_project(bad).unwrap_err()).contains("indirizzo IP"));
    let mut bad = p.clone();
    bad.drivers[1].name = "PLC 2".into();
    assert!(a.apply_project(bad).is_err());
    let mut bad = p.clone();
    bad.drivers.push(bad.drivers[1].clone());
    assert!(format!("{:#}", a.apply_project(bad).unwrap_err()).contains("più volte"));
    let mut bad = p.clone();
    bad.drivers.retain(|d| d.name != "PLC1");
    assert!(a.apply_project(bad).is_err(), "il tag B usa PLC1");
    assert_eq!(a.cfg().drivers.len(), 3, "configurazione invariata");
    let _ = std::fs::remove_dir_all(dir);
}
