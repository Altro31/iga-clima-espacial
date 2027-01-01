import { Text, View } from "nsh";
import type { SettingsStore } from "../state/settings";
import { Button } from "./ui/Button";
import { Field } from "./ui/Field";

export default function WatchFolder(props: { settings: SettingsStore; unreadable: string | null }) {
  return (
    <Field label="Carpeta vigilada" help="watch" class="min-w-56 flex-1">
      <View class="flex-row items-center gap-2">
        <Text class="min-w-0 flex-1 truncate text-xs text-muted-foreground">
          {props.settings.value().watch_dir ?? "Ninguna"}
        </Text>
        <Button label="Elegir…" onPress={() => void props.settings.chooseFolder()} />
        <If when={props.settings.value().watch_dir}>
          <Button label="Quitar carpeta" onPress={() => void props.settings.update({ watch_dir: null })} />
        </If>
      </View>
      <If when={props.unreadable !== null && props.unreadable === props.settings.value().watch_dir}>
        <Text class="text-xs text-destructive">No se puede leer esta carpeta. Se volverá a intentar sola.</Text>
      </If>
    </Field>
  );
}
