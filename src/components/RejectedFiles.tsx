import { View } from "nsh";
import type { Notice } from "../state/imports";
import RejectedFile from "./RejectedFile";
import { Button } from "./ui/Button";
import { CardTitle } from "./ui/Card";

export default function RejectedFiles(props: { entries: Notice[]; onDismiss: () => void }) {
  return (
    <View accessibilityLabel="Archivos rechazados" class="gap-2">
      <View class="flex-row flex-wrap items-center justify-between gap-3">
        <CardTitle title="Archivos rechazados" help="rejected" />
        <Button label="Descartar avisos" onPress={props.onDismiss} />
      </View>
      <Each of={props.entries} key={(entry) => entry.id}>
        {(entry, index) => <RejectedFile entry={entry()} initiallyOpen={index() === 0} />}
      </Each>
    </View>
  );
}
