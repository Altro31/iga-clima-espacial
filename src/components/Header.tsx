// Título, estado de la base de datos y la guía que se despliega debajo.
import { Image, signal, Text, View } from "nsh";
import { Collapsible } from "nsh/base";
import logo from "../logo.svg";
import type { Connection } from "../state/connection";
import DbStatus from "./DbStatus";
import Guide from "./Guide";
import { Button } from "./ui/Button";
import { HelpTip } from "./ui/HelpTip";

export default function Header(props: { empty: boolean; connection: Connection }) {
  // Sin elección del usuario, la guía se muestra mientras la cola está vacía.
  const preference = signal<boolean | null>(null);
  const guideOpen = () => preference() ?? props.empty;

  return (
    <Collapsible class="gap-4" open={guideOpen()} content={<Guide />}>
      <View class="flex-row flex-wrap items-center justify-between gap-3">
        <View class="flex-row items-center gap-3">
          <Image src={logo} class="size-8" accessible={false} />
          <View>
            <View class="flex-row items-center gap-2">
              <Text role="header" class="text-lg font-semibold text-foreground">IGA Meteo Importer</Text>
              <HelpTip k="main" />
            </View>
            <Text class="text-xs text-muted-foreground">
              Instituto de Geofísica y Astronomía · estación meteorológica
            </Text>
          </View>
        </View>
        <View class="flex-row flex-wrap items-center gap-2">
          <Button
            label={guideOpen() ? "Ocultar guía" : "¿Cómo funciona?"}
            expanded={guideOpen()}
            onPress={() => preference.set(!guideOpen())}
          />
          <DbStatus status={props.connection.status()} onPress={props.connection.check} />
          <HelpTip k="db" />
        </View>
        <If when={props.connection.reason()}>
          {(reason) => <Text class="w-full text-right text-xs text-destructive">{reason()}</Text>}
        </If>
      </View>
    </Collapsible>
  );
}
