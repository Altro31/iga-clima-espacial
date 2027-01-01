// Textos que salen de datos. Sin interfaz ni estado.
import type { Accepted, Issue } from "../api";

export const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** Cuántas líneas abarca una incidencia (1 si es de todo el archivo). */
export const issueCount = (issue: Issue) => issue.lines.reduce((n, [from, to]) => n + to - from + 1, 0) || 1;

const MAX_RANGES = 8;

export function issueText(issue: Issue) {
  if (!issue.lines.length) return `• ${issue.message}`;
  const ranges = issue.lines.map(([from, to]) => (from === to ? `${from}` : `${from}–${to}`));
  const more = ranges.length > MAX_RANGES ? ` y ${ranges.length - MAX_RANGES} tramos más` : "";
  const many = issueCount(issue) > 1;
  const dropped = issue.severity === "error" ? (many ? ", descartadas" : ", descartada") : "";
  return `• ${many ? "Líneas" : "Línea"} ${ranges.slice(0, MAX_RANGES).join(", ")}${more}${dropped}: ${issue.message}`;
}

export function acceptedText(accepted: Accepted) {
  if (accepted.outcome === "unchanged") return `${accepted.file_name}: ya estaba en la cola, sin cambios`;
  const extra = accepted.error_count ? ` (${accepted.error_count} filas descartadas)` : "";
  const what = accepted.outcome === "merged" ? `${accepted.new_rows} filas nuevas añadidas` : `${accepted.rows} filas en la cola`;
  return `${accepted.file_name}: ${what}${extra}`;
}
