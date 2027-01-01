import { Text, View } from "nsh";
import { Alert } from "./ui/Badge";
import { Button } from "./ui/Button";

export default function UpdateReady(props: { onRestart: () => void }) {
  return (
    <Alert tone="info">
      <View class="flex-row flex-wrap items-center gap-3">
        <Text class="flex-1 text-sm text-foreground">Hay una actualización lista.</Text>
        <Button variant="primary" label="Reiniciar" onPress={props.onRestart} />
      </View>
    </Alert>
  );
}
