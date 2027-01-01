// Los textos que salen de datos.
import { expect, test } from "nsh/test";
import type { Issue } from "../src/api";
import { acceptedText, errorText, issueCount, issueText } from "../src/lib/format";

const issue = (lines: [number, number][], severity: Issue["severity"] = "error"): Issue => ({
  line: lines[0]?.[0] ?? 0, severity, code: "X", message: "rota.", lines,
});

test("una incidencia dice sus líneas", () => {
  expect(issueText(issue([]))).toBe("• rota.");
  expect(issueText(issue([[4, 4]]))).toBe("• Línea 4, descartada: rota.");
  expect(issueText(issue([[2, 4], [9, 9]]))).toBe("• Líneas 2–4, 9, descartadas: rota.");
  expect(issueText(issue([[1, 1]], "warning"))).toBe("• Línea 1: rota.");
  expect(issueCount(issue([[2, 4], [9, 9]]))).toBe(4);
  expect(issueCount(issue([]))).toBe(1);
});

test("con muchos tramos se listan ocho y se cuenta el resto", () => {
  const many = issue(Array.from({ length: 11 }, (_, i) => [i * 2 + 1, i * 2 + 1] as [number, number]));
  expect(issueText(many)).toBe("• Líneas 1, 3, 5, 7, 9, 11, 13, 15 y 3 tramos más, descartadas: rota.");
});

test("lo que pasó con cada archivo", () => {
  const base = { file_name: "d.txt", rows: 10, new_rows: 3, error_count: 0, warning_count: 0 };
  expect(acceptedText({ ...base, outcome: "added" })).toBe("d.txt: 10 filas en la cola");
  expect(acceptedText({ ...base, outcome: "merged", error_count: 2 })).toBe("d.txt: 3 filas nuevas añadidas (2 filas descartadas)");
  expect(acceptedText({ ...base, outcome: "unchanged" })).toBe("d.txt: ya estaba en la cola, sin cambios");
});

test("cualquier error se vuelve texto", () => {
  expect(errorText(new Error("mal"))).toBe("mal");
  expect(errorText("peor")).toBe("peor");
  expect(errorText(undefined)).toBe("undefined");
});
