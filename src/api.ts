// Puente tipado con `ext/iga-native` y los diálogos del sistema. Es el único módulo que importa `iga-native`.
import { Picker, platform } from "nsh";
import { FileDialog } from "nsh/desktop";
import { fileURLToPath } from "url";
import { Importer } from "iga-native";

export type Severity = "warning" | "error";
export interface Issue { line: number; severity: Severity; code: string; message: string; lines: [number, number][] }
export type Status = "pending" | "partial" | "uploaded" | "duplicate" | "error";
export interface QueueItem {
  file_name: string; date: string; rows: number; status: Status; message: string; source: string;
  added_at: string; uploaded_at: string; attempts: number; inserted: number; skipped: number;
  error_count: number; warning_count: number; issues: Issue[]; hourly: boolean;
}
export interface Accepted { file_name: string; rows: number; outcome: "added" | "merged" | "unchanged"; new_rows: number; error_count: number; warning_count: number }
export interface Rejected { name: string; reason: string; issues: Issue[] }
export interface EnqueueReport { accepted: Accepted[]; rejected: Rejected[] }
export interface FlushReport { uploaded: string[]; failed: [string, string][]; rows_inserted: number }
export interface Preview {
  file_name: string; rows_total: number; rows_out: number; preview: string[][]; notes: string[]; issues: Issue[];
  temp_min: number | null; temp_max: number | null; rain_total: number | null;
}
export type Resolution = "hour" | "original";
export interface Settings { auto_upload: boolean; resolution: Resolution; watch_dir: string | null }

const STATION_FILES = [{ name: "Datos de la estación", extensions: ["txt", "csv"] }];

export const list = () => Importer.list() as Promise<QueueItem[]>;
export const preview = (file: string) => Importer.preview(file) as Promise<Preview>;
export const flush = () => Importer.flush() as Promise<FlushReport>;
export const settings = () => Importer.settings() as Promise<Settings>;
export const setSettings = (next: Settings) => Importer.setSettings(next) as Promise<Settings>;
export interface Tick {
  online: boolean; error: string | null; changed: boolean;
  files: EnqueueReport; watch_unavailable: string | null;
}
export const tick = () => Importer.tick() as Promise<Tick>;
export const readFolder = () => Importer.readFolder() as Promise<EnqueueReport>;
/** Avisa en cuanto la carpeta vigilada tiene algo que leer; devuelve cómo dejar de escuchar. */
export const onFolder = (listener: () => void) => Importer.onFolder(listener);
export const checkDb = () => Importer.checkDb();
export const retry = (file: string) => Importer.retry(file);
export const remove = (file: string) => Importer.remove(file);

/** Archivos soltados sobre la ventana (`file:` URLs). */
export const enqueueUris = (uris: string[]) =>
  Importer.enqueue(uris.map((uri) => fileURLToPath(uri))) as Promise<EnqueueReport>;

/** Abre el selector del sistema y encola lo elegido; `null` si se cancela. */
export async function pickAndEnqueue(): Promise<EnqueueReport | null> {
  // En escritorio, rutas (sin límite de archivos); en móvil, el contenido.
  if (platform.desktop) {
    const paths = await FileDialog.openFiles({ filters: STATION_FILES });
    return paths.length ? ((await Importer.enqueue(paths)) as EnqueueReport) : null;
  }
  const picked = await Picker.pickFiles({ multiple: true, limit: 100, filters: STATION_FILES });
  if (!picked.length) return null;
  const report: EnqueueReport = { accepted: [], rejected: [] };
  for (const { file, name } of picked) {
    if (!file) {
      report.rejected.push({ name, reason: "El archivo es demasiado grande.", issues: [] });
      continue;
    }
    const one = (await Importer.enqueueData(name, new Uint8Array(await file.arrayBuffer()))) as EnqueueReport;
    report.accepted.push(...one.accepted);
    report.rejected.push(...one.rejected);
  }
  return report;
}

export const pickFolder = () => FileDialog.openFolder();

/** Guarda (escritorio) o comparte (móvil) el CSV de un día; `null` si se cancela. */
export async function saveCsv(file: string): Promise<string | null> {
  if (!platform.desktop) return `CSV compartido: ${await Importer.shareCsv(file)} filas`;
  const dest = await FileDialog.saveFile({
    fileName: file.replace(/\.txt$/, ".csv"),
    filters: [{ name: "CSV", extensions: ["csv"] }],
  });
  if (!dest) return null;
  return `CSV guardado: ${await Importer.exportCsv(file, dest)} filas → ${dest}`;
}
