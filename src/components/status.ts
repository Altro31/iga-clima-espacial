// Cómo se nombra y se colorea cada estado de un día.
import type { Status } from "../api";
import type { Tone } from "./ui/Badge";

export const STATUS: Record<Status, { label: string; tone: Tone }> = {
  pending: { label: "Pendiente", tone: "warning" },
  partial: { label: "Parcial", tone: "info" },
  uploaded: { label: "Subido", tone: "success" },
  duplicate: { label: "Ya estaba en la BD", tone: "neutral" },
  error: { label: "Error", tone: "destructive" },
};
