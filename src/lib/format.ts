// Textos que salen de datos. Sin interfaz ni estado.
import type { Accepted, Issue } from "../api";

export const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

export const issueText = (issue: Issue) => `• ${issue.line ? `Línea ${issue.line}: ` : ""}${issue.message}`;

export function acceptedText(accepted: Accepted) {
  if (accepted.outcome === "unchanged") return `${accepted.file_name}: ya estaba en la cola, sin cambios`;
  const extra = accepted.error_count ? ` (${accepted.error_count} filas descartadas)` : "";
  const what = accepted.outcome === "merged" ? `${accepted.new_rows} filas nuevas añadidas` : `${accepted.rows} filas en la cola`;
  return `${accepted.file_name}: ${what}${extra}`;
}
