# UC-CALLPANEL-004: Abrir la página y ver la política, la agenda y el estado

Especificación: `docs/specifications/call-policy-panel/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha; la persona está en el panel.
- El device está dado de alta.

## Flujo principal

1. La persona abre el mapa del device y pulsa el enlace «Política de llamadas».
2. El panel sirve `GET /call-policy/{device}`.
3. Mientras la página carga la política, la foto de la agenda y el estado, indica que está cargando y no muestra el
   formulario.
4. La página muestra el modo guardado seleccionado entre «Sin restricción (`OFF`)», «Solo contactos de la agenda
   (`ALL_CONTACTS`)» y «Solo números permitidos (`EXPLICIT_LIST`)», y el campo «Región por defecto» con la región
   guardada.
5. La página lista cada contacto de la foto, en su orden, con nombre, número y una casilla marcada si su número está
   entre los números permitidos guardados.
6. La página muestra el estado de aplicación: «Aplicada», «Pendiente», «Error al aplicar» o «Sin cambios enviados».
7. La página muestra la última sincronización de la agenda como `DD/MM/AAAA HH:MM` local junto al número de contactos
   (o «Nunca»), y el último ack como «Correcto» o «Error» con su fecha y hora locales (o «Ninguno»).
8. La página tiene un enlace que vuelve al mapa del device.

## Flujos alternativos

- **A1. Agenda sin contactos** (paso 5): si `synced_at` es `null`, la página dice que el device no ha sincronizado su
  agenda; si tiene valor, dice que la agenda sincronizada está vacía. El resto del formulario sigue disponible.
- **A2. Ack posterior**: la página no se actualiza sola; para ver un ack posterior, la persona vuelve a cargarla.

## Flujos de error

- **E1. Device inexistente** (paso 3): la página dice que el device no existe y no muestra formulario ni estado.
- **E2. Fallo de la carga** (paso 3): error del server o de red; la página muestra un mensaje de error que lo dice y
  no muestra el formulario, de modo que no se puede guardar sobre una política que no se ha leído.
- **E3. Device API**: `GET /call-policy/{device}` no existe allí; responde `404 Not Found`.

## Postcondiciones

- No cambia ningún dato.

## Requisitos cubiertos

FR-CALLPANEL-018, FR-CALLPANEL-019, FR-CALLPANEL-020, FR-CALLPANEL-021, FR-CALLPANEL-022, FR-CALLPANEL-023,
FR-CALLPANEL-024, FR-CALLPANEL-030, FR-CALLPANEL-037, FR-CALLPANEL-038, FR-CALLPANEL-039, FR-CALLPANEL-040.
