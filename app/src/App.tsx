import { useCallback, useEffect, useMemo, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Api, inTauri, realApi, Rejected, Preview, QueueItem, Resolution, Settings, Status } from "./api";
import { mockApi, registerFiles } from "./mock";
import HelpTip from "./HelpTip";
import { STEPS } from "./help";

const api: Api = inTauri ? realApi : mockApi;

type Db = "checking" | "online" | "offline";
type Log = { t: string; kind: "ok" | "warn" | "err" | "info"; msg: string };

const GROUPS = [
  { label: "Registro", n: 2 }, { label: "Viento · dirección", n: 3 }, { label: "Viento · velocidad", n: 3 },
  { label: "Atmósfera", n: 3 }, { label: "Lluvia", n: 3 }, { label: "Granizo", n: 3 },
];
const SHORT = ["fecha y hora", "estación", "mín", "media", "máx", "mín", "media", "máx", "temp.", "humedad", "presión", "acum.", "duración", "intens.", "acum.", "duración", "intens."];
const STATUS: Record<Status, string> = {
  pending: "Pendiente", partial: "Parcial", uploaded: "Subido", duplicate: "Ya estaba en la BD", error: "Error",
};
const now = () => new Date().toLocaleTimeString("es", { hour12: false });

export default function App() {
  const [items, setItems] = useState<QueueItem[]>([]);
  const [settings, setSettings] = useState<Settings>({ auto_upload: true, resolution: "hour", watch_dir: null });
  const [db, setDb] = useState<Db>("checking");
  const [rejected, setRejected] = useState<Rejected[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [busy, setBusy] = useState(false);
  const [drag, setDrag] = useState(false);
  const [logs, setLogs] = useState<Log[]>([]);
  const [logOpen, setLogOpen] = useState(false);
  const [intro, setIntro] = useState(false);

  const log = useCallback((kind: Log["kind"], msg: string) => setLogs((l) => [{ t: now(), kind, msg }, ...l].slice(0, 200)), []);
  const refresh = useCallback(() => api.list().then(setItems), []);
  const checkDb = useCallback(() => {
    setDb("checking");
    api.checkDb().then((o) => setDb(o ? "online" : "offline")).catch(() => setDb("offline"));
  }, []);

  useEffect(() => {
    refresh(); checkDb(); api.getSettings().then(setSettings);
    const un = [api.onQueue(refresh), api.onDb((o) => setDb(o ? "online" : "offline"))];
    return () => { un.forEach((u) => u.then((f) => f())); };
  }, [refresh, checkDb]);

  const addPaths = useCallback(async (paths: string[]) => {
    if (!paths.length) return;
    try {
      const rep = await api.enqueue(paths);
      for (const a of rep.accepted) {
        const extra = a.error_count ? ` (${a.error_count} filas descartadas)` : "";
        log(a.error_count ? "warn" : "info",
          a.outcome === "unchanged" ? `${a.file_name}: ya estaba en la cola, sin cambios` : `${a.file_name}: ${a.outcome === "merged" ? a.new_rows + " filas nuevas añadidas" : a.rows + " filas en la cola"}${extra}`);
      }
      setRejected((r) => [...rep.rejected, ...r]);
      rep.rejected.forEach((x) => log("err", `${x.name}: ${x.reason}`));
      refresh();
    } catch (e) { log("err", String(e)); }
  }, [log, refresh]);

  useEffect(() => {
    if (!inTauri) return;
    const un = getCurrentWebview().onDragDropEvent((ev) => {
      const t = ev.payload.type;
      if (t === "over" || t === "enter") setDrag(true);
      else if (t === "leave") setDrag(false);
      else if (t === "drop") { setDrag(false); addPaths(ev.payload.paths); }
    });
    return () => { un.then((f) => f()); };
  }, [addPaths]);

  useEffect(() => {
    if (!selected) { setPreview(null); return; }
    api.preview(selected).then(setPreview).catch((e) => log("err", String(e)));
  }, [selected, items, settings.resolution, log]);

  const update = async (patch: Partial<Settings>) => {
    try { setSettings(await api.setSettings({ ...settings, ...patch })); } catch (e) { log("err", String(e)); }
  };
  const flush = async () => {
    setBusy(true);
    try {
      const r = await api.flush();
      log("ok", r.uploaded.length ? `Enviado: ${r.rows_inserted} filas nuevas en ${r.uploaded.length} archivo(s)` : "No había nada nuevo que enviar");
      r.failed.forEach(([f, m]) => log("err", `${f}: ${m}`));
    } catch (e) { log("err", String(e)); setDb("offline"); }
    setBusy(false); refresh();
  };
  const exportCsv = async (f: string) => {
    const dest = await api.pickCsvDest(f);
    if (!dest) return;
    try { log("ok", `CSV guardado: ${await api.exportCsv(f, dest)} filas → ${dest}`); } catch (e) { log("err", String(e)); }
  };

  const pending = items.filter((i) => i.status === "pending").length;
  const empty = items.length === 0;
  const stats = useMemo(() => preview, [preview]);

  return (
    <div className="app">
      <header>
        <div className="brand">
          <svg viewBox="0 0 32 32" width="30" height="30" aria-hidden><circle cx="16" cy="16" r="6" fill="#4FD1C5" /><ellipse cx="16" cy="16" rx="14" ry="5.5" fill="none" stroke="#4FD1C5" strokeWidth="1.4" transform="rotate(-24 16 16)" opacity=".7" /></svg>
          <div><h1>IGA Meteo Importer <HelpTip k="main" big /></h1><p>Instituto de Geofísica y Astronomía · estación meteorológica</p></div>
        </div>
        <div className="head-right">
          <button className="ghost small" onClick={() => setIntro(!intro)}>{intro ? "Ocultar guía" : "¿Cómo funciona?"}</button>
          <span className="with-help">
            <button className={`dbpill ${db}`} onClick={checkDb} title="Comprobar conexión">
              <i /> {db === "online" ? "Base de datos conectada" : db === "checking" ? "Comprobando…" : "Sin conexión a la base de datos"}
            </button>
            <HelpTip k="db" />
          </span>
        </div>
      </header>

      {(empty || intro) && (
        <section className="intro" aria-label="Qué hace esta app">
          <h2>Qué hace esta app</h2>
          <p>Toma los datos que genera la estación meteorológica y los lleva a la base de datos del instituto. Si en ese momento no hay conexión, <strong>los guarda aquí y los envía solos cuando vuelva</strong>.</p>
          <ol>{STEPS.map((s) => <li key={s.n}><b>{s.n}</b><div><strong>{s.t}</strong><span>{s.d}</span></div></li>)}</ol>
        </section>
      )}

      <section className="toolbar" aria-label="Opciones">
        <div className="opt">
          <span className="lbl">Resolución <HelpTip k="resolution" /></span>
          <div className="seg" role="group" aria-label="Resolución">
            {(["hour", "original"] as Resolution[]).map((r) => (
              <button key={r} className={settings.resolution === r ? "on" : ""} aria-pressed={settings.resolution === r} onClick={() => update({ resolution: r })}>
                {r === "hour" ? "Cada hora" : "Original"}
              </button>
            ))}
          </div>
        </div>
        <div className="opt">
          <span className="lbl">Envío automático <HelpTip k="auto" /></span>
          <label className="switch">
            <input type="checkbox" checked={settings.auto_upload} onChange={(e) => update({ auto_upload: e.target.checked })} />
            <span>{settings.auto_upload ? "Activado" : "Desactivado"}</span>
          </label>
        </div>
        <div className="opt grow">
          <span className="lbl">Carpeta vigilada <HelpTip k="watch" /></span>
          <div className="folder">
            <span className="mono path" title={settings.watch_dir ?? ""}>{settings.watch_dir ?? "Ninguna"}</span>
            <button className="ghost small" onClick={async () => { const d = await api.pickFolder(); if (d) update({ watch_dir: d }); }}>Elegir…</button>
            {settings.watch_dir && <button className="ghost small" onClick={() => update({ watch_dir: null })}>Quitar</button>}
          </div>
        </div>
        <div className="opt">
          <span className="lbl">&nbsp;<HelpTip k="flush" /></span>
          <button className="cta" disabled={busy || pending === 0} onClick={flush}>
            {busy ? "Enviando…" : `Enviar pendientes${pending ? ` (${pending})` : ""}`}
          </button>
        </div>
      </section>

      <main>
        <section
          className={`drop ${drag ? "over" : ""} ${empty ? "big" : ""}`}
          onClick={async () => addPaths(await api.pickFiles())}
          onDragOver={inTauri ? undefined : (e) => { e.preventDefault(); setDrag(true); }}
          onDragLeave={inTauri ? undefined : () => setDrag(false)}
          onDrop={inTauri ? undefined : (e) => { e.preventDefault(); setDrag(false); addPaths(registerFiles(Array.from(e.dataTransfer.files))); }}
          role="button" tabIndex={0}
          onKeyDown={async (e) => { if (e.key === "Enter") addPaths(await api.pickFiles()); }}
        >
          <div className="drop-text">
            <h2>Suelta aquí los archivos de la estación <HelpTip k="drop" /></h2>
            <p>Archivos <code>AAAA-MM-DD.txt</code> o un <code>.csv</code> · o <u>examinar en el equipo</u></p>
          </div>
        </section>

        {rejected.length > 0 && (
          <section className="rejected" aria-label="Archivos rechazados">
            <div className="sec-title"><h3>Archivos rechazados <HelpTip k="rejected" /></h3><button className="ghost small" onClick={() => setRejected([])}>Descartar avisos</button></div>
            {rejected.map((r, i) => (
              <details key={i} className="msg err" open={i === 0}>
                <summary><strong>{r.name}</strong> — {r.reason}</summary>
                {r.issues.length > 1 && <ul>{r.issues.slice(0, 8).map((x, k) => <li key={k}>{x.line ? `Línea ${x.line}: ` : ""}{x.message}</li>)}</ul>}
              </details>
            ))}
          </section>
        )}

        {!empty && (
          <section className="queue" aria-label="Cola de envío">
            <div className="sec-title"><h3>Cola de envío <HelpTip k="queue" /></h3><span className="mut">{items.length} día(s) · {pending} pendiente(s)</span></div>
            <ul>
              {items.map((i) => (
                <li key={i.file_name} className={selected === i.file_name ? "sel" : ""}>
                  <button className="rowmain" onClick={() => setSelected(selected === i.file_name ? null : i.file_name)} aria-expanded={selected === i.file_name}>
                    <span className="mono date">{i.date}</span>
                    <span className="chip src">{i.source.toUpperCase()}</span>
                    <span className="mut">{i.rows.toLocaleString("es")} filas</span>
                    <span className={`chip st ${i.status}`}>{STATUS[i.status]}</span>
                    {i.error_count > 0 && <span className="chip warnchip">{i.error_count} descartadas</span>}
                    <span className="msgtxt mut">{i.message}</span>
                  </button>
                  <span className="acts">
                    <button className="ghost small" onClick={() => exportCsv(i.file_name)}>Guardar CSV</button>
                    {(i.status === "error" || i.status === "duplicate") && <button className="ghost small" onClick={() => api.retry(i.file_name)}>Reintentar</button>}
                    <button className="ghost small" onClick={() => { api.remove(i.file_name); if (selected === i.file_name) setSelected(null); }} aria-label={`Quitar ${i.file_name}`}>Quitar</button>
                  </span>
                </li>
              ))}
            </ul>
          </section>
        )}

        {stats && (
          <section className="detail" aria-label="Vista previa">
            <div className="sec-title">
              <h3>Vista previa · <span className="mono">{stats.file_name}</span> <HelpTip k="preview" /></h3>
              <span className="mut">
                {stats.rows_total.toLocaleString("es")} registros → {stats.rows_out.toLocaleString("es")} a enviar
                {stats.temp_min != null && ` · ${stats.temp_min}–${stats.temp_max} °C`}
              </span>
            </div>
            {stats.notes.map((n, i) => <p key={i} className="msg warn">{n}</p>)}
            {stats.issues.length > 0 && (
              <details className="msg warn">
                <summary><strong>Avisos y filas descartadas ({stats.issues.length})</strong> <HelpTip k="issues" /></summary>
                <ul>{stats.issues.slice(0, 10).map((x, k) => <li key={k}>{x.line ? `Línea ${x.line}: ` : ""}{x.message}</li>)}</ul>
              </details>
            )}
            <div className="table-wrap" tabIndex={0} aria-label="Tabla de vista previa">
              <table>
                <thead>
                  <tr>{GROUPS.map((g) => <th key={g.label} colSpan={g.n} className="grp">{g.label}</th>)}</tr>
                  <tr>{SHORT.map((s, i) => <th key={i}>{s}</th>)}</tr>
                </thead>
                <tbody>{stats.preview.map((r, i) => <tr key={i}>{r.slice(0, 17).map((c, j) => <td key={j} className="mono">{c}</td>)}</tr>)}</tbody>
              </table>
              {stats.rows_out === 0 && <p className="more">Todavía no hay horas completas para mostrar.</p>}
            </div>
          </section>
        )}
      </main>

      <footer>
        <button className="logbtn" onClick={() => setLogOpen(!logOpen)} aria-expanded={logOpen}>
          Registro de actividad {logs[0] && <span className={`mono ${logs[0].kind}`}>· {logs[0].t} {logs[0].msg}</span>}
        </button>
        <HelpTip k="log" />
        {logOpen && <ul className="log mono">{logs.length ? logs.map((l, i) => <li key={i} className={l.kind}>{l.t}  {l.msg}</li>) : <li>Sin actividad</li>}</ul>}
      </footer>
    </div>
  );
}
