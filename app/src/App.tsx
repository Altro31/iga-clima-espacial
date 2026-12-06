import { useCallback, useEffect, useMemo, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { api as realApi, COLUMNS, inTauri, ParsedFile } from "./api";
import { mockApi } from "./mock";

const api = inTauri ? realApi : mockApi;

type Db = "checking" | "online" | "offline";
type Log = { t: string; kind: "ok" | "warn" | "err" | "info"; msg: string };

const GROUPS: { label: string; cols: number[] }[] = [
  { label: "Registro", cols: [0, 1] },
  { label: "Viento · dirección", cols: [2, 3, 4] },
  { label: "Viento · velocidad", cols: [5, 6, 7] },
  { label: "Atmósfera", cols: [8, 9, 10] },
  { label: "Lluvia", cols: [11, 12, 13] },
  { label: "Granizo", cols: [14, 15, 16] },
];
const SHORT = ["fecha y hora","estación","mín","media","máx","mín","media","máx","temp.","humedad","presión","acum.","duración","intens.","acum.","duración","intens."];

const num = (s: string) => parseFloat(s);
const now = () => new Date().toLocaleTimeString("es", { hour12: false });

export default function App() {
  const [path, setPath] = useState<string | null>(null);
  const [parsed, setParsed] = useState<ParsedFile | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [db, setDb] = useState<Db>("checking");
  const [busy, setBusy] = useState<null | "csv" | "db">(null);
  const [confirm, setConfirm] = useState(false);
  const [logs, setLogs] = useState<Log[]>([]);
  const [logOpen, setLogOpen] = useState(false);
  const [drag, setDrag] = useState(false);

  const log = useCallback((kind: Log["kind"], msg: string) => setLogs((l) => [{ t: now(), kind, msg }, ...l]), []);

  const refreshDb = useCallback(() => {
    setDb("checking");
    api.checkDb().then((ok) => setDb(ok ? "online" : "offline")).catch(() => setDb("offline"));
  }, []);
  useEffect(refreshDb, [refreshDb]);

  const load = useCallback(async (p: string) => {
    setError(null); setParsed(null); setConfirm(false); setPath(p);
    try {
      const r = await api.preview(p);
      setParsed(r);
      log("info", `${r.file_name}: ${r.rows.length} registros leídos`);
    } catch (e) {
      setError(String(e)); log("err", String(e));
    }
  }, [log]);

  useEffect(() => {
    if (!inTauri) return;
    const un = getCurrentWebview().onDragDropEvent((ev) => {
      const t = ev.payload.type;
      if (t === "over" || t === "enter") setDrag(true);
      else if (t === "leave") setDrag(false);
      else if (t === "drop") { setDrag(false); const f = ev.payload.paths[0]; if (f) load(f); }
    });
    return () => { un.then((f) => f()); };
  }, [load]);

  const browse = async () => { const p = await api.pickTxt(); if (p) load(p); };

  const hasErrors = !!parsed?.issues.some((i) => i.severity === "error");
  const badLines = useMemo(() => new Set(parsed?.issues.map((i) => i.line)), [parsed]);
  const stats = useMemo(() => {
    if (!parsed) return null;
    const t = parsed.rows.map((r) => num(r[8])).filter((n) => !isNaN(n));
    const rain = parsed.rows.map((r) => num(r[11])).filter((n) => !isNaN(n));
    return {
      tmin: t.length ? Math.min(...t) : NaN, tmax: t.length ? Math.max(...t) : NaN,
      rain: rain.length ? Math.max(...rain) : NaN,
    };
  }, [parsed]);

  const exportCsv = async () => {
    if (!path || !parsed) return;
    const dest = await api.pickCsvDest(parsed.file_name);
    if (!dest) return;
    setBusy("csv");
    try { const n = await api.exportCsv(path, dest); log("ok", `CSV generado: ${n} filas → ${dest}`); }
    catch (e) { log("err", String(e)); setError(String(e)); }
    setBusy(null);
  };
  const uploadDb = async () => {
    if (!path) return;
    setConfirm(false); setBusy("db");
    try { const r = await api.upload(path); log("ok", `${r.file_name}: ${r.rows_inserted} filas insertadas en metrics`); setError(null); }
    catch (e) { log("err", String(e)); setError(String(e)); }
    setBusy(null);
  };

  const step = !parsed ? 0 : 1;
  const last = logs[0];

  return (
    <div className="app">
      <header>
        <div className="brand">
          <svg viewBox="0 0 32 32" width="30" height="30" aria-hidden><circle cx="16" cy="16" r="6" fill="#4FD1C5"/><ellipse cx="16" cy="16" rx="14" ry="5.5" fill="none" stroke="#4FD1C5" strokeWidth="1.4" transform="rotate(-24 16 16)" opacity=".7"/></svg>
          <div><h1>IGA Meteo Importer</h1><p>Instituto de Geofísica y Astronomía · estación meteorológica</p></div>
        </div>
        <button className={`dbpill ${db}`} onClick={refreshDb} title="Comprobar conexión">
          <i /> {db === "online" ? "stations_metrics · conectada" : db === "checking" ? "comprobando…" : "sin conexión a la BD"}
        </button>
      </header>

      <ol className="journey" aria-label="Pasos">
        {["Lectura", "Revisión", "Destino"].map((s, i) => (
          <li key={s} className={i < step ? "done" : i === step ? "now" : ""}>{s}</li>
        ))}
      </ol>

      <main>
        {!parsed ? (
          <section className={`drop ${drag ? "over" : ""}`} onClick={browse} role="button" tabIndex={0} onKeyDown={(e) => e.key === "Enter" && browse()}>
            <svg viewBox="0 0 64 64" width="64" height="64" aria-hidden><path d="M8 44c8-6 12 6 20 0s12-6 20 0 8 6 8 6" fill="none" stroke="#4FD1C5" strokeWidth="2.5" strokeLinecap="round"/><path d="M8 32c8-6 12 6 20 0s12-6 20 0 8 6 8 6" fill="none" stroke="#4FD1C5" strokeWidth="2.5" strokeLinecap="round" opacity=".5"/><path d="M8 20c8-6 12 6 20 0s12-6 20 0 8 6 8 6" fill="none" stroke="#4FD1C5" strokeWidth="2.5" strokeLinecap="round" opacity=".25"/></svg>
            <h2>Suelta aquí el archivo diario de la estación</h2>
            <p>Formato <code>AAAA-MM-DD.txt</code> · o <u>examinar en el equipo</u></p>
            {error && <p className="msg err" role="alert">{error}</p>}
          </section>
        ) : (
          <>
            <section className="file">
              <div>
                <span className="eyebrow">Archivo</span>
                <h2 className="mono">{parsed.file_name}</h2>
              </div>
              <dl>
                <div><dt>Registros</dt><dd className="mono">{parsed.rows.length}</dd></div>
                <div><dt>Temperatura</dt><dd className="mono">{isNaN(stats!.tmin) ? "—" : `${stats!.tmin} – ${stats!.tmax} °C`}</dd></div>
                <div><dt>Lluvia acum.</dt><dd className="mono">{isNaN(stats!.rain) ? "—" : stats!.rain}</dd></div>
              </dl>
              <button className="ghost" onClick={browse}>Cambiar archivo</button>
            </section>

            {parsed.issues.length > 0 && (
              <section className={`msg ${hasErrors ? "err" : "warn"}`} role="alert">
                <strong>{hasErrors ? "Hay filas con errores: no se podrá subir a la BD." : "Avisos"}</strong>
                <ul>{parsed.issues.slice(0, 5).map((i, k) => <li key={k}>Línea {i.line}: {i.message}</li>)}</ul>
                {parsed.issues.length > 5 && <span>y {parsed.issues.length - 5} más…</span>}
              </section>
            )}

            <section className="table-wrap" tabIndex={0} aria-label="Vista previa del CSV">
              <table>
                <thead>
                  <tr>{GROUPS.map((g) => <th key={g.label} colSpan={g.cols.length} className="grp">{g.label}</th>)}</tr>
                  <tr>{SHORT.map((s, i) => <th key={i} title={COLUMNS[i]}>{s}</th>)}</tr>
                </thead>
                <tbody>
                  {parsed.rows.slice(0, 50).map((r, i) => (
                    <tr key={i} className={badLines.has(i + 1) ? "bad" : ""}>
                      {r.slice(0, 17).map((c, j) => <td key={j} className="mono">{c}</td>)}
                    </tr>
                  ))}
                </tbody>
              </table>
              {parsed.rows.length > 50 && <p className="more">Mostrando 50 de {parsed.rows.length} filas</p>}
            </section>

            <section className="actions">
              <article className="card">
                <h3>Generar CSV</h3>
                <p>Guarda <span className="mono">{parsed.file_name.replace(".txt", ".csv")}</span> en el equipo, listo para importar a mano.</p>
                <button className="secondary" disabled={!!busy} onClick={exportCsv}>{busy === "csv" ? "Generando…" : "Guardar CSV…"}</button>
              </article>
              <article className="card primary">
                <h3>Subir a la base de datos</h3>
                <p>Inserta {parsed.rows.length} filas en <span className="mono">metrics</span> y registra el archivo. Todo o nada.</p>
                {!confirm ? (
                  <button className="cta" disabled={!!busy || hasErrors || db !== "online"} onClick={() => setConfirm(true)}>
                    {db !== "online" ? "BD no disponible" : "Subir…"}
                  </button>
                ) : (
                  <div className="confirm">
                    <button className="cta" disabled={!!busy} onClick={uploadDb}>Confirmar subida</button>
                    <button className="ghost" onClick={() => setConfirm(false)}>Cancelar</button>
                  </div>
                )}
                {busy === "db" && <div className="bar" role="progressbar" aria-label="Subiendo"><i /></div>}
              </article>
            </section>
            {error && <p className="msg err" role="alert">{error}</p>}
          </>
        )}
      </main>

      <footer>
        <button className="logbtn" onClick={() => setLogOpen(!logOpen)} aria-expanded={logOpen}>
          Registro de actividad {last && <span className={`mono ${last.kind}`}>· {last.t} {last.msg}</span>}
        </button>
        {logOpen && <ul className="log mono">{logs.length ? logs.map((l, i) => <li key={i} className={l.kind}>{l.t}  {l.msg}</li>) : <li>Sin actividad</li>}</ul>}
      </footer>
    </div>
  );
}
