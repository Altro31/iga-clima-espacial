// Solo para desarrollo en navegador (fuera de Tauri): datos sintéticos.
import type { ParsedFile } from "./api";
const row = (m: number) => ["2024-03-05 00:" + String(m).padStart(2, "0") + ":00", "meteo_IGA", "090", "120", "150", "1.2", "2.4", "3.6", (24 - m / 20).toFixed(1), "65.0", "1012.3", "0.00", "0", "0.0", "0.0", "0", "0.0", "2024-03-05.txt"];
export const mockApi = {
  pickTxt: async () => "/demo/2024-03-05.txt",
  pickCsvDest: async () => "/demo/2024-03-05.csv",
  preview: async (): Promise<ParsedFile> => ({ file_name: "2024-03-05.txt", date: "2024-03-05", rows: Array.from({ length: 24 }, (_, i) => row(i * 2)), issues: [] }),
  exportCsv: async () => 24,
  upload: async () => { await new Promise((r) => setTimeout(r, 900)); return { file_name: "2024-03-05.txt", rows_inserted: 24 }; },
  checkDb: async () => true,
};
