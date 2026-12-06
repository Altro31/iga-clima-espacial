import { render, screen, waitFor } from "@testing-library/react";
import { createAgent } from "@ui-sdk/react/agent";
import { expect, test } from "vitest";
import App from "./App";

test("the agent can find and change named app settings", async () => {
  const agent = createAgent();
  render(<App />);

  await screen.findByRole("button", { name: "Examinar archivos" });
  const openedLog = await agent.act({
    steps: [{ ref: "Registro de actividad", action: "open" }],
  });
  expect(openedLog.ok, openedLog.error?.message).toBe(true);
  const components = agent
    .snapshot()
    .filter((entry) => !entry.offPage && entry.component !== "more");
  const labels = components.map((entry) => entry.label);

  for (const entry of components) {
    expect(
      entry.label,
      `${entry.component} has no accessible name: ${JSON.stringify(entry)}`,
    ).toBeTruthy();
  }
  for (const label of [
    "Resolución",
    "Envío automático",
    "Examinar archivos",
    "Ocultar guía",
    "Registro de actividad",
  ]) {
    expect(labels, `${label} is missing from the agent snapshot`).toContain(
      label,
    );
  }

  const result = await agent.act({
    steps: [
      { ref: "Resolución", action: "setValue", args: ["Original"] },
      { ref: "Envío automático", action: "setChecked", args: [false] },
    ],
  });

  expect(result.ok, result.error?.message).toBe(true);
  await waitFor(() => {
    expect(
      screen
        .getByRole("switch", { name: "Envío automático" })
        .getAttribute("aria-checked"),
    ).toBe("false");
  });
  expect(screen.getByText("Original")).toBeTruthy();
});
