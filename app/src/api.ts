import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";

export type Severity = "warning" | "error";
export interface Issue { line: number; severity: Severity; code: string; message: string }
export type Status = "pending" | "partial" | "uploaded" | "duplicate" | "error";
export interface QueueItem {
  file_name: string; date: string; rows: number; status: Status; message: string; source: string;
  added_at: string; uploaded_at: string; attempts: number; inserted: number; skipped: number;
  error_count: number; warning_count: number; issues: Issue[];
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

export interface Api {
  pickFiles(): Promise<string[]>;
  pickFolder(): Promise<string | null>;
  pickCsvDest(name: string): Promise<string | null>;
  enqueue(paths: string[]): Promise<EnqueueReport>;
  list(): Promise<QueueItem[]>;
  preview(file: string): Promise<Preview>;
  exportCsv(file: string, dest: string): Promise<number>;
  retry(file: string): Promise<void>;
  remove(file: string): Promise<void>;
  flush(): Promise<FlushReport>;
  checkDb(): Promise<boolean>;
  getSettings(): Promise<Settings>;
  setSettings(s: Settings): Promise<Settings>;
  onQueue(cb: () => void): Promise<() => void>;
  onDb(cb: (online: boolean) => void): Promise<() => void>;
}

export const inTauri = "__TAURI_INTERNALS__" in window;

export const realApi: Api = {
  pickFiles: async () => {
    const r = await open({ multiple: true, filters: [{ name: "Datos de la estación", extensions: ["txt", "csv"] }] });
    return Array.isArray(r) ? r : r ? [r] : [];
  },
  pickFolder: async () => { const r = await open({ directory: true }); return typeof r === "string" ? r : null; },
  pickCsvDest: (name) => save({ defaultPath: name.replace(/\.txt$/, ".csv"), filters: [{ name: "CSV", extensions: ["csv"] }] }),
  enqueue: (paths) => invoke("enqueue_files", { paths }),
  list: () => invoke("queue_list"),
  preview: (fileName) => invoke("queue_preview", { fileName }),
  exportCsv: (fileName, dest) => invoke("queue_export_csv", { fileName, dest }),
  retry: (fileName) => invoke("queue_retry", { fileName }),
  remove: (fileName) => invoke("queue_remove", { fileName }),
  flush: () => invoke("flush_queue"),
  checkDb: () => invoke("check_db"),
  getSettings: () => invoke("get_settings"),
  setSettings: (settings) => invoke("set_settings", { settings }),
  onQueue: (cb) => listen("queue-updated", cb),
  onDb: (cb) => listen<boolean>("db-status", (e) => cb(e.payload)),
};
