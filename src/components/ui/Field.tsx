import type { JSX } from "nsh";
import { Text, View } from "nsh";
import type { HelpKey } from "../../help";
import { HelpTip } from "./HelpTip";

/** Un control con su rótulo y su «?». */
export function Field(props: { label: string; help: HelpKey; class?: string; children: JSX.Element }) {
  return (
    <View class={`gap-2 ${props.class ?? ""}`}>
      <View class="flex-row items-center gap-2">
        <Text class="text-xs font-medium uppercase tracking-wide text-muted-foreground">{props.label}</Text>
        <HelpTip k={props.help} />
      </View>
      {props.children}
    </View>
  );
}
