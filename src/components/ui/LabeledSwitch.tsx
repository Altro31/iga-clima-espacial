import { Text } from "nsh";
import { Switch } from "nsh/base";

/** Interruptor con el texto «Activado» / «Desactivado» al lado. */
export function LabeledSwitch(props: { accessibilityLabel: string; checked: boolean; onChange: (checked: boolean) => void }) {
  return (
    <Switch
      accessibilityLabel={props.accessibilityLabel}
      checked={props.checked}
      onChange={({ checked }) => props.onChange(checked)}
      class="min-h-9 flex-row items-center gap-3"
      trackClass="h-6 w-11 rounded-full border border-input bg-muted p-1 transition-colors checked:border-primary checked:bg-primary"
      thumbClass="size-3.5 rounded-full bg-foreground transition-transform checked:translate-x-5 checked:bg-primary-foreground"
    >
      <Text class="text-sm text-muted-foreground">{props.checked ? "Activado" : "Desactivado"}</Text>
    </Switch>
  );
}
