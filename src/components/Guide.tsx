import { Text, View } from "nsh";
import { STEPS } from "../help";
import { Card } from "./ui/Card";

export default function Guide() {
  return (
    <Card class="border-primary/30 bg-accent">
      <Text class="font-semibold text-foreground">Qué hace esta app</Text>
      <Text class="text-sm text-muted-foreground">
        Toma los datos que genera la estación meteorológica y los lleva a la base de datos del
        instituto. Si en ese momento no hay conexión, los guarda aquí y los envía solos cuando
        vuelva.
      </Text>
      <View class="gap-3 md:flex-row">
        <Each of={STEPS}>
          {(step) => (
            <View class="flex-row gap-3 rounded-xl border border-border bg-background/70 p-3 md:flex-1">
              <View class="size-7 items-center justify-center rounded-full bg-primary">
                <Text class="font-semibold text-primary-foreground">{step().n}</Text>
              </View>
              <View class="flex-1">
                <Text class="text-sm font-semibold text-foreground">{step().t}</Text>
                <Text class="text-sm text-muted-foreground">{step().d}</Text>
              </View>
            </View>
          )}
        </Each>
      </View>
    </Card>
  );
}
