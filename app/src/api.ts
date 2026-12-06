import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export type Severity = "warning" | "error";
export interface Issue { line: number; severity: Severity; message: string }
export interface ParsedFile { file_name: string; date: string; rows: string[][]; issues: Issue[] }
export interface UploadReport { file_name: string; rows_inserted: number }

export const COLUMNS = ["date_time","id_station","wind_min_dir","wind_ave_dir","wind_max_dir","wind_min_speed","wind_ave_speed","wind_max_speed","temperature","humidity","pressure","rain_accum","rain_duration","rain_intensity","hail_accum","hail_duration","hail_intensity","file_name"];

export const inTauri = "__TAURI_INTERNALS__" in window;

export const api = {
  pickTxt: async (): Promise<string | null> => {
    const r = await open({ multiple: false, filters: [{ name: "Estación IGA", extensions: ["txt"] }] });
    return typeof r === "string" ? r : null;
  },
  pickCsvDest: (name: string) => save({ defaultPath: name.replace(/\.txt$/, ".csv"), filters: [{ name: "CSV", extensions: ["csv"] }] }),
  preview: (path: string) => invoke<ParsedFile>("preview_file", { path }),
  exportCsv: (path: string, dest: string) => invoke<number>("export_csv", { path, dest }),
  upload: (path: string) => invoke<UploadReport>("upload_to_db", { path }),
  checkDb: () => invoke<boolean>("check_db"),
};
