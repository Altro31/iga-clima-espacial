// Textos de ayuda (breves y sin jerga). Un solo sitio para revisarlos.
export const HELP = {
  main: {
    title: "¿Qué hace esta app?",
    text: "Lleva los datos de la estación meteorológica a la base de datos, sin pasos manuales y sin errores de copia.",
  },
  db: {
    title: "Conexión con la base de datos",
    text: "Verde: se puede enviar. Rojo: sin conexión; debajo se dice por qué, y los datos esperan aquí y se envían solos al volver. Toca para volver a comprobar.",
  },
  drop: {
    title: "Cargar archivos",
    text: "Suelta aquí los archivos del día de la estación (.txt) o un CSV. Puedes soltar varios a la vez. La app los revisa y los guarda en la cola.",
  },
  resolution: {
    title: "Resolución",
    text: "La estación mide cada 5 segundos (más de 17 000 datos al día). «Cada hora» los resume en un dato por hora; «Original» conserva todos.",
  },
  auto: {
    title: "Envío automático",
    text: "Si está activado, la app envía sola lo pendiente en cuanto hay conexión. Si no, lo envías tú con el botón «Enviar pendientes».",
  },
  watch: {
    title: "Carpeta vigilada",
    text: "Elige la carpeta donde la estación deja sus archivos. La app los detecta sola y los añade a la cola, sin que tengas que cargarlos. Si alguno no sirve, o la carpeta no está disponible, avisa.",
  },
  flush: {
    title: "Enviar pendientes",
    text: "Envía a la base de datos todo lo que está pendiente, empezando por el día más antiguo. Si algo ya estaba en la base, no se repite.",
  },
  queue: {
    title: "Cola de envío",
    text: "Aquí se acumulan los datos hasta enviarlos. Pendiente: espera. Parcial: falta una hora por completarse. Subido: listo. Ya estaba: no había nada nuevo. Error: mira el motivo; se vuelve a intentar solo.",
  },
  preview: {
    title: "Vista previa",
    text: "Así quedarán los datos al enviarlos (según la resolución elegida). Revisa que tengan sentido antes de enviar.",
  },
  csv: {
    title: "Guardar CSV",
    text: "Guarda estos datos en un archivo CSV en tu equipo, por si quieres usarlos en otro programa o importarlos a mano.",
  },
  issues: {
    title: "Avisos y filas descartadas",
    text: "Las filas dañadas o con valores imposibles se dejan fuera para no ensuciar la base de datos. Aquí ves cuáles y por qué.",
  },
  rejected: {
    title: "Archivos rechazados",
    text: "Estos archivos no se pudieron usar. Cada uno explica el motivo para que lo puedas corregir.",
  },
  log: {
    title: "Registro de actividad",
    text: "Lista de lo que ha hecho la app (cargas, envíos, errores), con la hora. Útil si hay que revisar algo.",
  },
} as const;

export type HelpKey = keyof typeof HELP;

export const STEPS = [
  { n: 1, t: "Carga", d: "Arrastra los archivos de la estación (.txt) o un CSV." },
  { n: 2, t: "Revisa", d: "La app comprueba los datos y te dice lo que no sirve y por qué." },
  { n: 3, t: "Envía", d: "Se suben a la base de datos, o guardas un CSV." },
];
