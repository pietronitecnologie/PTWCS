# Blocchi PLC per la simulazione di IN-SSW

- `tia/SSW_SimMap.scl` – **consigliato**. S7-1500 / S7-1200 / PLCSIM Advanced: DB di mapping `SSW_In`
  (stessa disposizione degli ingressi: `%I x.y` ↔ `DBX x.y`), DB di controllo `SSW_Sim` (attivo,
  heartbeat), maschera `SSW_Mask` e FB `SSW_SimInputs` da chiamare per primo in OB1: in simulazione
  ricopia `SSW_In` negli ingressi, così il programma continua a leggere `%I` senza modifiche.
- `tia/SimIO.scl` – variante per programmi che leggono un'immagine strutturata (`"In".V.*`) invece di `%I`.
- `plcsim-bridge/` – ponte Windows verso l'API di PLCSIM Advanced (scrittura diretta di `%I`).

Istruzioni complete nel manuale: **Simulazione lato PLC** (`web/manual/plc-simulazione.md`).
