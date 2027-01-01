import { platform, Text, View } from "nsh";
import type { Resolution } from "../api";
import type { Queue } from "../state/queue";
import type { SettingsStore } from "../state/settings";
import type { Sync } from "../state/sync";
import { Button } from "./ui/Button";
import { Card } from "./ui/Card";
import { Field } from "./ui/Field";
import { HelpTip } from "./ui/HelpTip";
import { LabeledSwitch } from "./ui/LabeledSwitch";
import { SegmentedControl } from "./ui/SegmentedControl";
import WatchFolder from "./WatchFolder";

const RESOLUTIONS: { value: Resolution; label: string }[] = [
  { value: "hour", label: "Cada hora" },
  { value: "original", label: "Original" },
];

export default function Options(props: { settings: SettingsStore; queue: Queue; sync: Sync }) {
  return (
    <Card label="Opciones de importación">
      <View class="gap-1">
        <Text class="font-semibold text-foreground">Opciones</Text>
        <Text class="text-sm text-muted-foreground">Configura cómo se procesan y envían los datos meteorológicos.</Text>
      </View>
      <View class="flex-row flex-wrap items-end gap-6">
        <Field label="Resolución" help="resolution">
          <SegmentedControl
            accessibilityLabel="Resolución"
            options={RESOLUTIONS}
            value={props.settings.value().resolution}
            onChange={(resolution) => void props.settings.update({ resolution })}
          />
        </Field>

        <Field label="Envío automático" help="auto">
          <LabeledSwitch
            accessibilityLabel="Envío automático"
            checked={props.settings.value().auto_upload}
            onChange={(auto_upload) => void props.settings.update({ auto_upload })}
          />
        </Field>

        <If when={platform.desktop}>
          <WatchFolder settings={props.settings} unreadable={props.sync.unreadableFolder()} />
        </If>

        <View class="gap-2">
          <HelpTip k="flush" />
          <Button
            variant="primary"
            disabled={props.sync.busy() || props.queue.pending() === 0}
            onPress={() => void props.sync.flush()}
            label={
              props.sync.busy()
                ? "Enviando…"
                : `Enviar pendientes${props.queue.pending() ? ` (${props.queue.pending()})` : ""}`
            }
          />
        </View>
      </View>
    </Card>
  );
}
