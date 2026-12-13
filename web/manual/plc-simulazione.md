# Simulazione lato PLC

Come collegare il programma PLC (S7-1500, S7-1200 o PLCSIM Advanced) alla simulazione fisica di IN-SSW per il **collaudo virtuale**, senza riscrivere la logica: il programma continua a leggere gli ingressi `%I` e a scrivere le uscite `%Q` come in produzione.

## Come funziona

```
            IN-SSW (layer fisico)                         PLC / PLCSIM Advanced
 ┌──────────────────────────────────┐   S7 (PUT/GET)  ┌──────────────────────────────┐
 │ legge le uscite %Q (marcia nastri,│ ◀────────────── │ %Q  uscite del programma     │
 │ valvole, deviatori)               │                 │                              │
 │ simula nastri, colli, fluidi…     │                 │ OB1:                         │
 │ scrive i sensori nel DB SSW_In    │ ──────────────▶ │  1. SSW_SimInputs: SSW_In→%I │
 │ (stessa disposizione degli %I)    │                 │  2. programma invariato (%I) │
 │ Active + Heartbeat in SSW_Sim     │ ──────────────▶ │                              │
 └──────────────────────────────────┘                 └──────────────────────────────┘
```

- IN-SSW non può scrivere direttamente gli ingressi `%I`: la CPU li ricarica dalla periferia a ogni ciclo. Scrive quindi nel **DB di mapping `SSW_In`**, che ha la stessa disposizione dell'immagine degli ingressi (`%I2.3` ↔ `DBX2.3`, `%IW64` ↔ `DBW64`).
- All'inizio di OB1 il blocco **`SSW_SimInputs`** ricopia `SSW_In` nell'immagine degli ingressi. Il resto del programma legge `%I` e vede i sensori simulati.
- Senza simulazione, o se IN-SSW si ferma, il blocco non tocca gli ingressi: valgono quelli reali e `SSW_In` ne è lo specchio.

Il file con i blocchi è **`plc/tia/SSW_SimMap.scl`** nella cartella del progetto IN-SSW.

| Blocco | Tipo | Contenuto |
|---|---|---|
| `SSW_Sim` | DB (non ottimizzato) | `Active` e `Heartbeat` scritti da IN-SSW; `SimOn`, `WdExpired` scritti dal PLC |
| `SSW_In` | DB (non ottimizzato) | `IB[0..127]`: immagine degli ingressi simulati, byte per byte |
| `SSW_Mask` | DB (non ottimizzato) | `Mask[0..127]`: bit a 1 = ingresso simulato (facoltativo) |
| `SSW_SimInputs` | FB | la copia `SSW_In` → `%I` con watchdog |
| `SSW_SimInputs_DB` | DB di istanza | da usare nella chiamata in OB1 |

## Requisiti

- TIA Portal con una CPU S7-1500 o S7-1200 (firmware 4 o successivo), oppure PLCSIM Advanced.
- La CPU raggiungibile in rete dal PC con IN-SSW (porta 102). Per PLCSIM Advanced: istanza con **interfaccia di rete virtuale** (*PLCSIM Virtual Eth. Adapter*), non la sola comunicazione locale (*Softbus*).
- IN-SSW con il modulo di simulazione (edizione completa o con *sim*).

## Lato PLC (TIA Portal)

### 1. Importare i blocchi
1. Nella CPU: **Origini esterne → Aggiungi nuovo file esterno** → `SSW_SimMap.scl`.
2. Tasto destro sul file → **Genera blocchi dall'origine**.
3. Assegna i numeri dei DB (Proprietà del blocco → Generale → Numero: **manuale**). Numeri consigliati, usati negli esempi di questa pagina:

| DB | Numero |
|---|---|
| `SSW_In` | **900** |
| `SSW_Sim` | **901** |
| `SSW_Mask` | **902** |

L'**accesso ottimizzato** dei tre DB è già disattivato dal file: non riattivarlo, perché IN-SSW li legge e scrive con indirizzi assoluti.

### 2. Abilitare l'accesso da IN-SSW
CPU → Proprietà → **Protezione e sicurezza → Meccanismi di connessione** → spunta **Consenti accesso con comunicazione PUT/GET dal partner remoto**.

### 3. Chiamare il blocco in OB1
Come **prima istruzione** di OB1 (prima di qualunque logica che legga gli ingressi):

```scl
"SSW_SimInputs_DB"(SimEnable := TRUE);
```

In LAD/FUP: un box `SSW_SimInputs` con istanza `SSW_SimInputs_DB`, nel primo segmento.

Parametri:

| Parametro | Predefinito | Significato |
|---|---|---|
| `SimEnable` | — | abilitazione della simulazione. **FALSE in produzione** (o un bit di configurazione, es. `"Config".SimEnable`) |
| `FirstByte`, `Bytes` | 0, 128 | byte d'ingresso gestiti: da `%IB FirstByte` per `Bytes` byte |
| `UseMask` | FALSE | TRUE = simula solo i bit a 1 di `SSW_Mask`, gli altri restano reali |
| `WatchdogMs` | 2 s | se l'heartbeat di IN-SSW non cambia per questo tempo, si torna agli ingressi reali |
| uscite `SimActive`, `WatchdogExpired` | | stato, utile per una lampada o un allarme sul pannello |

Se gli ingressi usati vanno oltre `%IB127`, aumenta la dimensione di `IB` e `Mask` nel file (es. `Array[0..255]`) e rigenera i blocchi.

### 4. PLCSIM Advanced
1. Crea un'istanza **PLCSIM Virtual Eth. Adapter** con un indirizzo IP nella rete del PC (es. `192.168.0.10`), tipo di CPU uguale al progetto.
2. Accendi l'istanza e **carica** il progetto (hardware e software).
3. Porta la CPU in **RUN**.

Il programma è quello di produzione con in più la chiamata a `SSW_SimInputs`: nessun'altra modifica.

## Lato IN-SSW

### 1. PLC
Designer → **Progetto → 🔌 Driver PLC → + Nuovo PLC**:
- protocollo **Siemens S7**, indirizzo IP della CPU (o dell'istanza PLCSIM), rack 0, slot 1 (S7-1500 e S7-1200);
- **🔌 Prova connessione** deve rispondere «connesso»;
- poi **Salva progetto**.

### 2. Tag di controllo
Designer → **Tag e UDT → Tag di progetto**, sul driver del PLC (esempio con il nome `PLC1`):

| Nome | Indirizzo | Tipo | R/W |
|---|---|---|---|
| `Sim.Active` | `DB901.DBX0.0` | bool | ✓ |
| `Sim.Heartbeat` | `DB901.DBW2` | i16 | ✓ |
| `Sim.SimOn` | `DB901.DBX0.1` | bool | |
| `Sim.WdExpired` | `DB901.DBX0.2` | bool | |

### 3. Tag dei sensori (ingressi simulati)
Ogni sensore che la fisica deve comandare punta al **DB `SSW_In`** con lo stesso indirizzo dell'ingresso, e ha **R/W** attivo:

| Nel PLC | Tag in IN-SSW | Esempio |
|---|---|---|
| ingresso `%I x.y` | `DB900.DBX x.y` | fotocellula su `%I2.3` → `DB900.DBX2.3` |
| ingresso analogico `%IW n` | `DB900.DBW n` | livello su `%IW64` → `DB900.DBW64` (i16 o u16) |
| ingresso a 32 bit `%ID n` | `DB900.DBD n` | contatore veloce su `%ID100` → `DB900.DBD100` |

Lo SCADA può continuare a leggere gli ingressi reali con tag su `%I` (es. `I2.3`): sono tag diversi, uno per la fisica e uno per la visualizzazione se servono entrambi.

### 4. Tag degli attuatori (uscite)
Le uscite del programma si leggono **direttamente**: `Q4.0`, `QW80`, oppure i DB in cui il programma le scrive. Non servono mapping né scrittura.

### 5. Fisica
Designer → **⚛ Fisica**, impostazioni:
- **Driver simulabili**: spunta `PLC1` (il driver su cui la fisica scrive i sensori);
- **Tag simulazione attiva**: `Sim.Active`;
- **Tag heartbeat**: `Sim.Heartbeat`;
- **Fattore tempo**: lascia **×1** (la CPU gira a tempo reale).

Poi nelle viste, nella sezione **⚛ Fisica** di ogni componente:
- attuatori (marcia, comando, posizione…) → tag delle uscite (`Q…`);
- sensori (fotocellula, finecorsa, livello, scanner…) → tag su `DB900`.

Con i simboli della libreria e la proprietà `device` molti tag si compilano da soli; controlla che i sensori puntino a `DB900`.

### 6. Avvio
Runtime → **Simulazione → ▶ Avvia**. IN-SSW porta `Sim.Active` a vero e incrementa l'heartbeat ogni 0,5 s; nel PLC `SSW_Sim.SimOn` diventa vero e il programma vede i sensori simulati. **■ Arresta** riporta `Active` a falso e il PLC torna agli ingressi reali.

## Verifica (messa in servizio)

In TIA, una tabella di controllo con:

| Variabile | Atteso con la simulazione avviata |
|---|---|
| `"SSW_Sim".Active` | TRUE |
| `"SSW_Sim".Heartbeat` | cambia ogni 0,5 s |
| `"SSW_Sim".SimOn` | TRUE |
| `"SSW_Sim".WdExpired` | FALSE |
| un sensore, es. `%I2.3` | segue la fotocellula simulata (un collo che passa) |

Prova del watchdog: arresta IN-SSW (non la simulazione). Dopo 2 s `WdExpired` diventa TRUE, `SimOn` FALSE e gli ingressi tornano reali.

## Simulare solo alcuni ingressi

Per lasciare reali alcuni ingressi (es. emergenze, selettori sul quadro) mentre gli altri sono simulati:
1. `UseMask := TRUE` nella chiamata;
2. in `SSW_Mask.Mask` metti a **0** i bit degli ingressi da lasciare reali (es. `%I0.0` emergenza → `Mask[0]` bit 0 = 0). Il valore iniziale è tutto a 1;
3. carica il DB (con i valori iniziali o da una tabella di controllo).

Oppure limita l'area con `FirstByte` e `Bytes` (es. solo `%IB10..%IB29`: `FirstByte := 10`, `Bytes := 20`).

## Sicurezza in produzione

- **`SimEnable := FALSE`** su un impianto in produzione (meglio un bit di configurazione protetto, non modificabile dall'HMI). Con FALSE il blocco non tocca mai gli ingressi, anche se qualcuno scrivesse i DB via rete.
- Il **watchdog** riporta il PLC sugli ingressi reali se IN-SSW si ferma o perde la connessione.
- La simulazione riguarda la logica: **le sicurezze cablate** (catene di emergenza, relè di sicurezza, PLC F) non devono mai dipendere da ingressi simulati. Su una CPU F non simulare gli ingressi di sicurezza.
- Il PUT/GET apre l'accesso in lettura e scrittura via rete: in produzione limitalo con le misure di sicurezza della rete d'impianto (segmentazione, firewall) o disattivalo se IN-SSW non è usato.

## Problemi frequenti

| Sintomo | Causa e rimedio |
|---|---|
| Prova di connessione: *Connection refused* | IP o rete sbagliati; per PLCSIM serve l'adattatore virtuale, non il Softbus |
| Errore di accesso in scrittura / lettura dei DB | PUT/GET non abilitato, oppure DB con accesso ottimizzato |
| `SimOn` resta FALSE | `SimEnable` falso, `Active` non scritto (tag simulazione attiva non impostato in Fisica) o heartbeat fermo (watchdog) |
| Il sensore si vede per un istante poi torna falso | il tag punta a `%I` invece che a `DB900`, oppure `SSW_SimInputs` non è la prima chiamata di OB1 |
| Un ingresso non segue la simulazione | fuori dall'area `FirstByte`/`Bytes`, bit a 0 nella maschera, oppure il programma lo legge dalla periferia (`%I2.3:P`) o da un'immagine parziale di un altro OB |
| Nella pagina Fisica: *driver non abilitato alla simulazione* | spuntare il driver tra i **driver simulabili** |
| Nella pagina Fisica: *tag non scrivibile* | attivare **R/W** sul tag del sensore |
| Timer e tempi del PLC non tornano | fattore tempo diverso da ×1: con questo metodo la CPU gira a tempo reale |

## Altre soluzioni

| Soluzione | Quando usarla |
|---|---|
| **Questo DB di mapping** (`SSW_SimMap.scl`) | programma che legge `%I`; vale per PLCSIM Advanced e per CPU reali in collaudo |
| Sensori già in un DB del programma | se il programma legge le fotocellule da un DB che nessuno sovrascrive, IN-SSW può scrivere direttamente lì |
| `SimIO.scl` | programma scritto per leggere un'immagine strutturata (`"In".V.*`) invece di `%I` |
| Ponte PLCSIM Advanced (`plc/plcsim-bridge`) | nessuna modifica al programma, scrittura diretta di `%I` tramite l'API di PLCSIM Advanced (programma Windows separato) |
