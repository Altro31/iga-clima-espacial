import { platform, Text, View } from "nsh";
import { Button } from "./ui/Button";
import { HelpTip } from "./ui/HelpTip";

export default function DropZone(props: { large: boolean; dragging: boolean; onPick: () => void }) {
  return (
    <View
      onPress={() => props.onPick()}
      accessible={false}
      class={`items-center justify-center gap-3 rounded-2xl border-2 border-dashed p-4 transition-colors hover:border-primary hover:bg-accent ${props.large ? "min-h-48" : "min-h-28"} ${props.dragging ? "border-primary bg-accent" : "border-border bg-card"}`}
    >
      <View class="flex-row flex-wrap items-center justify-center gap-2">
        <Text class="text-lg font-semibold text-foreground">
          {platform.desktop ? "Suelta aquí los archivos de la estación" : "Archivos de la estación"}
        </Text>
        <HelpTip k="drop" />
      </View>
      <Text class="text-sm text-muted-foreground">Archivos AAAA-MM-DD.txt o un .csv · o examinar en el equipo</Text>
      <Button variant="primary" label="Examinar archivos" onPress={props.onPick} />
    </View>
  );
}
