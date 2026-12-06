// Solo para desarrollo en el navegador (fuera de Tauri): datos sintéticos con estado.
import type { Api, EnqueueReport, Preview, QueueItem, Settings } from "./api";

const row = (day: string, h: number) => [`${day} ${String(h).padStart(2, "0")}:00:00`, "meteo_IGA", "000", "081", "358", "0.0", "0.5", "2.5", (24 + Math.sin(h / 4) * 3).toFixed(1), "76.1", "1.0096", "0.00", "0", "0.0", "0.0", "0", "0.0", `${day}.txt`];

let online = true;
let settings: Settings = { auto_upload: true, resolution: "hour", watch_dir: null };
const items: QueueItem[] = [];
const subs = new Set<() => void>();
const dbSubs = new Set<(o: boolean) => void>();
const notify = () => subs.forEach((f) => f());
(window as any).__mock = { setOnline: (o: boolean) => { online = o; dbSubs.forEach((f) => f(o)); }, items };

const mk = (date: string, status: QueueItem["status"], extra: Partial<QueueItem> = {}): QueueItem => ({
  file_name: `${date}.txt`, date, rows: 17280, status, message: "", source: "txt", added_at: "", uploaded_at: "", attempts: 0,
  inserted: 0, skipped: 0, error_count: 0, warning_count: 0, issues: [], ...extra,
});

export const mockApi: Api = {
  pickFiles: async () => ["/demo/2021-10-18.txt", "/demo/2021-10-19.txt", "/demo/datos.csv", "/demo/notas.pdf"],
  pickFolder: async () => "/datos/estacion",
  pickCsvDest: async () => "/demo/out.csv",
  enqueue: async (paths): Promise<EnqueueReport> => {
    const rep: EnqueueReport = { accepted: [], rejected: [] };
    for (const p of paths) {
      const name = p.split("/").pop()!;
      if (name.endsWith(".pdf")) rep.rejected.push({ name, reason: "Solo se aceptan archivos .txt de la estación o .csv.", issues: [] });
      else if (name === "datos.csv") rep.rejected.push({ name, reason: "Faltan columnas obligatorias: temperature, humidity, pressure.", issues: [{ line: 0, severity: "error", code: "MISSING_COLUMN", message: "Faltan columnas obligatorias: temperature, humidity, pressure." }] });
      else {
        const date = name.replace(".txt", "");
        if (!items.find((i) => i.date === date)) items.push(mk(date, "pending", date.endsWith("19") ? { warning_count: 1, error_count: 2, issues: [
          { line: 0, severity: "warning", code: "NUL_BYTES", message: "El archivo tenía 294 caracteres vacíos (corrupción, por ejemplo por un corte eléctrico); se ignoraron." },
          { line: 2857, severity: "error", code: "WRONG_FIELD_COUNT", message: "Línea descartada: la línea está incompleta o dañada (tiene 3 campos y se esperaban 18)." },
        ] } : {}));
        rep.accepted.push({ file_name: name, rows: 17280, outcome: "added", new_rows: 17280, error_count: 0, warning_count: 0 });
      }
    }
    notify();
    return rep;
  },
  list: async () => [...items].sort((a, b) => b.date.localeCompare(a.date)),
  preview: async (f): Promise<Preview> => ({
    file_name: f, rows_total: 17280, rows_out: 24, preview: Array.from({ length: 24 }, (_, h) => row(f.slice(0, 10), h)),
    notes: ["La hora 2021-10-19 14:00 aún no termina; se añadirá cuando esté completa."], issues: items.find((i) => i.file_name === f)?.issues ?? [],
    temp_min: 21, temp_max: 27, rain_total: 0,
  }),
  exportCsv: async () => 24,
  retry: async (f) => { const i = items.find((x) => x.file_name === f); if (i) { i.status = "pending"; i.message = ""; } notify(); },
  remove: async (f) => { const k = items.findIndex((x) => x.file_name === f); if (k >= 0) items.splice(k, 1); notify(); },
  flush: async () => {
    if (!online) throw "No se pudo conectar a la base de datos";
    await new Promise((r) => setTimeout(r, 900));
    const up: string[] = [];
    for (const i of items) if (i.status === "pending") { i.status = "uploaded"; i.inserted = 24; up.push(i.file_name); }
    notify();
    return { uploaded: up, failed: [], rows_inserted: up.length * 24 };
  },
  checkDb: async () => online,
  getSettings: async () => settings,
  setSettings: async (s) => (settings = s),
  onQueue: async (cb) => { subs.add(cb); return () => subs.delete(cb); },
  onDb: async (cb) => { dbSubs.add(cb); return () => dbSubs.delete(cb); },
};
