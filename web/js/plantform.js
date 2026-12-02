// Maschera delle impostazioni del file di impianto (plant.yaml): nome, edizione, server,
// percorsi, Python. Segnala i dati mancanti o non validi; i cambi valgono dal prossimo avvio.
import { api, esc, toast } from './core.js';
import { modal } from './forms.js';

const EDITIONS = [['', 'quella del pacchetto (completa in sviluppo)'], ['full', 'Completa'], ['scada', 'Tag + SCADA'], ['wcs', 'Tag + WCS'],
  ['scada-sim', 'Tag + SCADA + Simulazione'], ['scada-wcs', 'Tag + SCADA + WCS'], ['tag', 'Solo Tag']];

const FIELDS = [
  ['name', 'Nome dell\'impianto', 'text', 'es. Hub Milano Nord'],
  ['description', 'Descrizione', 'text', 'facoltativa'],
  ['edition', 'Edizione (moduli attivi)', 'edition'],
  ['bind', 'Indirizzo e porta del server', 'text', '0.0.0.0:8080'],
  ['retention_days', 'Conservazione storico (giorni)', 'number', '30'],
  ['designer', 'Designer abilitato', 'bool'],
  ['database', 'Database', 'text', 'wcs.db'],
  ['web_root', 'Cartella interfaccia web', 'text', '../web'],
  ['library_dir', 'Libreria standard', 'text', '../stdlib'],
  ['python', 'Interprete Python', 'text', 'python3'],
  ['module', 'Cartella degli script', 'text', 'scripts'],
];

/** Disegna la maschera in `host`; `onSaved()` dopo un salvataggio riuscito. */
export async function plantForm(host, onSaved) {
  const d = await api.get('/api/plant');
  const val = { ...d.plant, edition: d.edition, ...d.server, python: d.scripting.python, module: d.scripting.module || '' };
  const miss = Object.fromEntries((d.missing || []).map((m) => [m.field, m]));
  const row = ([k, label, type, ph]) => {
    const m = miss[k];
    const v = val[k] ?? '';
    const inp = type === 'bool' ? `<input type="checkbox" data-pl="${k}" ${v ? 'checked' : ''}>`
      : type === 'edition' ? `<select data-pl="${k}" ${d.edition_locked ? 'title="Il pacchetto limita i moduli a ' + esc(d.edition_locked) + '"' : ''}>${EDITIONS.map(([e, l]) => `<option value="${e}" ${e === v ? 'selected' : ''}>${esc(l)}</option>`).join('')}</select>`
        : `<input data-pl="${k}" type="${type}" value="${esc(v)}" placeholder="${esc(ph || '')}" style="max-width:${type === 'number' ? 120 : 460}px">`;
    return `<label class="${m?.required ? 'pl-miss' : ''}">${esc(label)}${m?.required ? ' *' : ''}</label><div>${inp}${m ? `<div class="hint ${m.required ? 'pl-miss' : ''}" style="margin:2px 0 0">${m.required ? '⚠ ' : 'ℹ '}${esc(m.message)}</div>` : ''}</div>`;
  };
  const req = (d.missing || []).filter((m) => m.required);
  host.innerHTML = `${d.created ? '<p class="chip warn" style="display:inline-block">File di impianto creato automaticamente a questo avvio: completa i dati.</p>' : ''}
    ${req.length ? `<p class="pl-miss">⚠ ${req.length} ${req.length === 1 ? 'dato mancante o non valido' : 'dati mancanti o non validi'}.</p>` : '<p class="hint">✓ Nessun dato obbligatorio mancante.</p>'}
    <div class="formgrid">${FIELDS.map(row).join('')}</div>
    <p class="hint">File: <code>${esc(d.path)}</code> · i percorsi relativi partono dalla cartella del file. Edizione attiva: <b>${esc(d.edition_active)}</b>${d.edition_locked ? ` (pacchetto: ${esc(d.edition_locked)})` : ''}.
    Le modifiche valgono dal <b>prossimo avvio</b> del server; la versione precedente resta in <code>plant.yaml.bak</code>.</p>
    <div class="row"><button class="primary" data-plsave>💾 Salva impostazioni</button></div>`;
  host.querySelector('[data-plsave]').onclick = async () => {
    const body = {};
    host.querySelectorAll('[data-pl]').forEach((el) => {
      const k = el.dataset.pl;
      body[k] = el.type === 'checkbox' ? el.checked : el.type === 'number' ? +el.value || 0 : el.value.trim();
    });
    try {
      await api.put('/api/plant', body);
      toast('Impostazioni salvate: riavvia il server per applicarle', 'ok');
      onSaved?.();
    } catch (e) { toast(e.message, 'error'); }
  };
  return d;
}

/** All'apertura del Designer: se il file è nuovo o mancano dati obbligatori, apre la maschera. */
export async function plantCheck() {
  let d;
  try { d = await api.get('/api/plant'); } catch { return; }
  const req = (d.missing || []).filter((m) => m.required);
  if (!d.created && !req.length) return;
  try { if (sessionStorage.getItem('ptwcs.plantAsked')) return; sessionStorage.setItem('ptwcs.plantAsked', '1'); } catch { /* */ }
  const m = modal(d.created ? 'Nuovo impianto: completa la configurazione' : 'Configurazione dell\'impianto incompleta', '<div id="plForm"></div>', [['Più tardi', '', null]], { wide: true });
  await plantForm(m.querySelector('#plForm'), () => m.close());
}
