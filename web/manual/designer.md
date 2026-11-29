# Designer – Panoramica e viste grafiche

Il Designer (`http://<server>:8080/designer.html`) configura l'intero progetto. In alto ci sono i **workspace**:

| Workspace | Manuale |
|---|---|
| 🖼 **Viste** | questa pagina |
| 🏷 **Tag e UDT** | [Tag e UDT](designer-tag.md) |
| 🔀 **Smistamento** | [Smistamento](designer-smistamento.md) |
| ⚙ **Progetto** | [Progetto](designer-progetto.md) |
| 🐍 **Script** | [Script Python](designer-script.md) |

Come si salva:
- **Salva** (Ctrl+S) salva la vista aperta;
- **Salva progetto** (● = modifiche) convalida e applica **a caldo** tag, UDT, aree, protocollo, classi, WMS e magazzini, riavviando solo i driver coinvolti;
- **Runtime ↗** apre l'interfaccia operatore.

I pannelli sinistro e destro si **ridimensionano** trascinando il bordo (doppio click = larghezza predefinita).

## Elenco viste

Nella scheda **Viste** del pannello sinistro:
- **+ Nuova vista**: chiede id e titolo.
- Click apre la vista; ⧉ duplica; ✕ elimina.
- **Faceplate / popup**: gruppo con le viste aperte come finestre.
  - 📚 = faceplate della [libreria standard](#libreria-standard) (sola lettura);
  - ✎ = faceplate standard personalizzato nel progetto;
  - ↺ = ripristina lo standard.
- **Tasto destro** su una vista: apri, apri nel runtime, duplica, elimina o ripristina.

## Proprietà della vista

Con nessun componente selezionato, il pannello destro mostra:

| Campo | Significato |
|---|---|
| **Titolo** | nome nel menu e nella barra del faceplate |
| **Larghezza / Altezza** | dimensioni di disegno (la vista si adatta allo schermo mantenendo le proporzioni) |
| **Sfondo** | colore di sfondo |
| **Pagina iniziale** | vista aperta all'avvio del runtime (una sola) |
| **Area** | area di appartenenza: la vista compare nel menu dell'area nella barra delle aree |
| **Faceplate/popup** | vista aperta come finestra flottante, nascosta dai menu |
| **Nel menu** | togli la spunta per le sotto-pagine raggiunte solo via navigazione |
| **Parametri** | parametri ricevuti dalla vista (es. `device`), usabili nei binding come `{device}` |
| **Livelli** | elenco dei componenti; click per selezionarli |

## Componenti

Scheda **Componenti**: trascina sulla vista, o doppio click per aggiungere al centro.

| Componente | Uso |
|---|---|
| Nastro, motore, lampada, valore, testo, pulsante, serbatoio, barra | elementi base |
| Rettangolo, ellisse, linea/tubo | forme, anche animate (flusso) |
| Simbolo SVG | simbolo della libreria o importato |
| Vista incorporata | un'altra vista dentro questa, con parametri |
| Trend | grafico storico + live di uno o più tag |
| Mappa magazzino, KPI magazzino, missioni | componenti del [WCS](wcs.md) |

### Modifica

- **Selezione**: click; Maiusc/Ctrl+click aggiunge alla selezione; trascinando su un'area vuota si seleziona con un rettangolo.
- **Sposta**: trascina, oppure frecce (Maiusc = 10 px).
- **Ridimensiona**: maniglie (Maiusc = proporzionale).
- **Griglia e aggancio**: aggancio a 10 px e tra componenti lineari (casella *Griglia e aggancio*). **Zoom**: −/+, ⤢ adatta, Ctrl+rotella.
- **Anteprima**: i click eseguono le azioni come nel runtime.

### Aggancio tra nastri, rulliere e tubi

Sono *lineari* i nastri, le linee/tubi, i simboli di trasporto a lunghezza variabile (rulliere, catenarie, nastri della libreria) e i componenti con fisica *Nastro* o *Tubazione*. Il loro asse va dall'estremità sinistra a quella destra del componente, anche se ruotato.

- **Spostando** un componente lineare (o un gruppo che ne contiene), quando una sua estremità arriva entro ~12 px da:
  - l'**estremità** di un altro componente lineare, le due si uniscono (nastro dopo nastro, tubo dopo tubo);
  - il **fianco** di un altro, l'estremità si appoggia sul bordo (immissioni, trasferimenti laterali, stacchi a 90°).
- **Allungando** un nastro dalle maniglie di testa o di coda (◂ ▸), si allunga lungo il proprio asse, anche se ruotato; l'altra estremità resta ferma e quella mobile si aggancia allo stesso modo. Durante il trascinamento compare la lunghezza in metri.
- Il punto di aggancio è evidenziato da un cerchio rosa con il nome del componente.
- **Alt** premuto durante il trascinamento disattiva l'aggancio; togliendo la spunta *Griglia e aggancio* si disattivano griglia e aggancio.

### Lunghezza in scala

Per i componenti lineari, sotto la rotazione c'è **Lunghezza (m)**: la lunghezza del disegno alla scala della vista (*Scala mm/px* nelle proprietà della vista, altrimenti quella del progetto). Scrivendo un valore il componente si ridimensiona tenendo ferma l'estremità iniziale.

Se nella sezione **⚛ Fisica** il nastro ha una **Lunghezza (m)** diversa dal disegno, accanto compare **↔ Adatta a … m**: un click ridimensiona il disegno a quella lunghezza (✓ *in scala* quando coincidono). Dal tasto destro:
- su una selezione: **Adatta alla lunghezza impostata (n)**;
- su un'area vuota: **Adatta i nastri alle lunghezze impostate**, per tutta la vista.

### Menu del tasto destro

| Su un componente | Su un'area vuota |
|---|---|
| Taglia, Copia, Incolla, **Incolla qui**, Duplica, Elimina | **Incolla qui** |
| Ordine: primo piano, avanti, indietro, in fondo | **Aggiungi componente** nel punto |
| Allinea e distribuisci (con più componenti selezionati) | Seleziona tutto, Annulla, Ripeti |
| Ruota 90°/180°, azzera rotazione | Griglia, Anteprima, Adatta, Zoom 100% |
| Apri faceplate / vista collegata, Rinomina | Salva vista, Apri nel runtime |

Gli **appunti** valgono tra viste diverse e tra schede del browser, quindi puoi copiare da una vista e incollare in un'altra.

In **tutte le altre parti del Designer** (Tag e UDT, Smistamento, Progetto, pannelli laterali, tabelle) il tasto destro apre il menu del Designer al posto di quello del browser:

| Voce | Funzione |
|---|---|
| Taglia, Copia, Incolla, Elimina, Seleziona tutto, Svuota campo | sui campi di testo |
| Copia testo / Copia riga | su celle e righe di tabella |
| Apri link in una nuova scheda / Copia indirizzo | sui link |
| **Aggiorna sezione** | ricarica i dati del workspace corrente senza ricaricare la pagina |
| **Ricarica pagina** | ricarica il Designer (chiede conferma se ci sono modifiche non salvate) |
| **Vai a** | cambia workspace |
| **Salva vista**, **Salva progetto** | salvataggi |
| **Guida: *riquadro*** | apre la guida del riquadro cliccato |
| **Guida di *workspace*** (F1) | apre la guida del workspace |
| Manuale completo, Apri il runtime, Schermo intero | |

Nell'**editor degli script** il menu offre: annulla/ripeti, taglia/copia/incolla, suggerimenti, inserisci snippet, commenta, indenta, duplica riga, vai alla riga, salva ed esegui test.

Maiusc + tasto destro apre comunque il menu del browser.

### Scorciatoie

| Tasti | Azione |
|---|---|
| Ctrl+C / Ctrl+X / Ctrl+V | copia, taglia, incolla |
| Ctrl+D | duplica |
| Canc | elimina |
| Ctrl+A | seleziona tutto |
| Ctrl+Z / Ctrl+Y | annulla / ripeti |
| Ctrl+S | salva vista |
| Esc | deseleziona |

## Proprietà del componente

| Sezione | Contenuto |
|---|---|
| **Posizione** | X, Y, W, H, rotazione |
| **Proprietà personalizzate** | es. `device = CV1`: usabili nei binding come `{device}.Run` e passabili ai faceplate |
| **Proprietà** | specifiche del tipo (testo, colori, unità…). Il pulsante 🔗 apre il [binding](#binding) |
| **Comuni** | visibile, opacità, tooltip |
| **Elementi del simbolo** | parti animabili di un simbolo SVG: fill, stroke, visible, opacity, text, rotate, tx/ty, flow, blink, spin |
| **Evento: click** | [azioni](#eventi-e-azioni) eseguite al click |

### Binding

Un binding collega una proprietà a un valore live.

| Campo | Significato |
|---|---|
| **Sorgente** | *Tag* (valore di un tag) oppure *Espressione* |
| **Tag** | nome del tag; accetta percorsi indiretti come `{device}.Speed` |
| **Espressione** | JavaScript con `tag('Nome')` e `param('device')`, es. `tag('{device}.Fault') ? '#ef4444' : '#22c55e'` |
| **Trasformazione** | *Mappa*: tabella valore → risultato, con default. *Espressione*: `value * 0.1`. *Formato*: decimali e unità |
| **Anteprima live** | valore calcolato in questo momento |

Puoi anche **trascinare un tag** (scheda *Tag*) sulla vista per creare un indicatore, oppure su un componente per collegarlo.

### Eventi e azioni

Il click di un componente esegue in sequenza un elenco di azioni (con **Conferma** facoltativa):

| Azione | Campi |
|---|---|
| **Scrivi tag** | tag; valore fisso, `toggle` o `prompt` (chiede il valore) |
| **Esegui script** | funzione Python degli [eventi HMI](designer-script.md); payload JSON |
| **Vai a vista** | vista di destinazione e parametri (es. `aisle = 2`) |
| **Apri popup / faceplate** | vista popup e parametri, es. `device = {device}` per passare il tag del simbolo al faceplate |
| **Magazzino** | cerca UdC, prelievo, deposito su un magazzino del WCS |

## Simboli e libreria standard

Scheda **Simboli**: i simboli sono divisi per **tipo di oggetto**, scelto dal menu in alto (o *Tutte le categorie*), con ricerca per nome o categoria:

| Categorie | |
|---|---|
| Trasporto | Nastri · Rulliere e catenarie · Curve e confluenze · Deviatori e pop-up · Tavole rotanti · Spintori · Sorter e scivoli · Elevatori e lift |
| Magazzino e veicoli | Trasloelevatori e magazzini · Veicoli · Porte · Unità di carico |
| Automazione | Robot e assi · Macchine · Sensori · Segnalazione e sicurezza · Postazioni |
| Processo | Valvole · Pompe e compressori · Motori e agitatori · Serbatoi · Tubazioni · Strumenti di misura · Apparecchiature di processo |

Elementi per costruire linee e macchine:
- **curve** a nastro e a rulli a 45°, 90° e 180°;
- **pop-up**: rotante (ruota l'unità di 90°), divert a ruote (30°), trasferimento a cinghie 90°, a catene, a ruote;
- **tavole rotanti** a rulli;
- **spintori** pneumatico ed elettrico;
- **assi** lineare, rotativo e XY, **cilindro**, **pinza**, **braccio**: si vincolano tra loro per comporre robot (vedi [Fisica](designer-fisica.md#assi-cilindri-pinze-e-robot)).

Al trascinamento, un simbolo della libreria riceve:
- la proprietà `device`, da impostare con l'istanza UDT (es. `CV1`);
- i **binding predefiniti** della sua famiglia (colore di stato, flusso, guasto…);
- il click che apre il suo **faceplate** con `device` come parametro;
- la **fisica predefinita** (⚛ sull'anteprima): tipo fisico e tag come `{device}.Run`, che si collegano da soli scegliendo l'istanza in `device`.

### Senso di marcia

I componenti con un verso di avanzamento (nastri, rulliere, curve, tavole, pop-up, tubi) hanno nelle proprietà il riquadro **Senso di marcia**:
- **→ normale** / **← invertito**: le unità avanzano verso la freccia del simbolo o al contrario (cambia anche la freccia nel disegno della fisica);
- **⇋ Specchia**: specchia il disegno; per una curva passa da destra a sinistra, per un tratto dritto inverte l'ingresso;
- **Ruota**: ↺ 90°, ↻ 90°, ⇅ 180°;
- **Inversione da PLC** (nastri): tag che, quando è vero, fa girare il nastro all'indietro (nastri reversibili). Le unità tornano verso il componente *A monte* della sezione Fisica.

Le stesse funzioni sono nel tasto destro → **Senso di marcia** (anche su più componenti selezionati).

**Scala**: 30 unità = larghezza di un nastro.
- I trasporti hanno lunghezza variabile: allungandoli aumentano i rulli, che non si deformano.
- Gli altri simboli hanno una dimensione nativa coerente con questa scala.

**⬆ Importa SVG**:
- gli elementi con un `id` diventano animabili;
- script ed elementi pericolosi vengono rimossi.

### Libreria standard

Simboli, faceplate e UDT standard fanno parte dello SCADA (cartella `stdlib/`) e sono disponibili in **ogni progetto**, in sola lettura.
- Per adattare un faceplate o un simbolo, aprilo e salvalo: nasce una **personalizzazione del progetto** (✎) con lo stesso id, che ha la precedenza.
- **↺ Ripristina** elimina la personalizzazione e torna allo standard.
