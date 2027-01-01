import type { JSX } from "nsh";
import { Text, View } from "nsh";

const TONE = {
  neutral: ["border-border bg-muted", "text-muted-foreground"],
  warning: ["border-warning/40 bg-warning/10", "text-warning"],
  info: ["border-info/40 bg-info/10", "text-info"],
  success: ["border-success/40 bg-success/10", "text-success"],
  destructive: ["border-destructive/40 bg-destructive/10", "text-destructive"],
} as const;
export type Tone = keyof typeof TONE;

export function Badge(props: { label: string; tone?: Tone }) {
  return (
    <View class={`rounded-full border px-2 py-0.5 ${TONE[props.tone ?? "neutral"][0]}`}>
      <Text class={`text-xs font-medium ${TONE[props.tone ?? "neutral"][1]}`}>{props.label}</Text>
    </View>
  );
}

export function Alert(props: { tone: Tone; children: JSX.Element }) {
  return <View class={`gap-2 rounded-xl border p-3 ${TONE[props.tone][0]}`}>{props.children}</View>;
}
