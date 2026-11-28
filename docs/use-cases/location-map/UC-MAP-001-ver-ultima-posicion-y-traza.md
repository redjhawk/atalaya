# UC-MAP-001: Ver la última posición y la traza del día

Especificación: `docs/specifications/location-map/functional.md`.

## Actor

Persona del panel, en un navegador, tras el login interactivo del edge.

## Precondiciones

- El server está desplegado copiando solo su binario, sin ningún fichero junto a él (FR-MAP-024).
- La persona del panel conoce el id del device (p. ej. `device-ejemplo`) y llega al panel por su
  hostname, no por el del device API.
- El device está dado de alta y ha enviado fixes de ejemplo hoy.

## Flujo principal

1. La persona del panel abre `GET /map/{device}` en el navegador.
2. La página muestra que el día seleccionado es hoy (FR-MAP-011).
3. La página pide al panel los fixes de hoy del device, de las 00:00 a las 00:00 del día siguiente en
   hora local, y mientras tanto indica que está cargando (FR-MAP-012, FR-MAP-019).
4. La página carga sus scripts y hojas de estilo, Leaflet incluido, desde el propio panel; el único
   host externo al que pide algo es el de las teselas de OpenStreetMap, sin clave de API
   (FR-MAP-022, FR-MAP-023).
5. La página muestra un mapa de OpenStreetMap con la atribución "© OpenStreetMap contributors"
   (FR-MAP-012, FR-MAP-022).
6. La página pone un marcador en la `lat`/`lon` de la última posición y un círculo centrado en él con
   radio `acc` metros (FR-MAP-013).
7. La página muestra, sin pulsar nada, la hora local del fix de la última posición (horas, minutos y
   segundos) y su `acc` en metros (FR-MAP-014).
8. La página dibuja la traza de hoy como una línea que une los fixes en orden de `ts` (FR-MAP-015).
9. El mapa queda encuadrado para que se vean la traza entera y el círculo de la última posición
   (FR-MAP-016).

## Flujos alternativos

- **A1. Un solo fix hoy**: en el paso 8 no se dibuja línea; solo se ven el marcador y el círculo
  (FR-MAP-015).
- **A2. Sin fixes hoy**: tras el paso 3, la página muestra un mensaje que dice que no hay fixes ese día
  y no muestra marcador, círculo, hora ni traza (FR-MAP-018).

## Flujos de error

- **E1. Device inexistente**: tras el paso 3, la página muestra un mensaje que dice que el device no
  existe y no muestra fixes (FR-MAP-020).
- **E2. Falla la carga**: si el server responde con error o falla la red, la página muestra un mensaje
  de error que lo dice y no muestra fixes (FR-MAP-021).
- **E3. Página pedida al device API**: `GET /map/{device}` y los ficheros que usa la página reciben
  `404 Not Found` en el device API, con o sin cabecera de huella (FR-MAP-025).

## Postcondiciones

- La persona del panel ve dónde estaba el device en su último fix de hoy, con qué precisión y a qué
  hora, y su recorrido de hoy; o un mensaje que explica por qué no los ve.
- Ningún dato del server cambia: ni fixes, ni devices, ni último contacto (FR-MAP-010).

## Requisitos cubiertos

FR-MAP-010, FR-MAP-011, FR-MAP-012, FR-MAP-013, FR-MAP-014, FR-MAP-015, FR-MAP-016, FR-MAP-018,
FR-MAP-019, FR-MAP-020, FR-MAP-021, FR-MAP-022, FR-MAP-023, FR-MAP-024, FR-MAP-025.
