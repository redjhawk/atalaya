# Mapa del panel: última posición y traza por día

Origen: issue #14 (padre #2). Depende de #12, aún sin fusionar en `main`: el alta de devices (id del
device) y los fixes guardados por `POST /telemetry/{device}`
(`docs/specifications/device-enrolment/functional.md`,
`docs/specifications/telemetry-intake/functional.md`, en la rama de #12).

## Propósito

La persona del panel abre el **mapa** de un device y ve dónde estaba en su último fix del día, con qué
precisión y a qué hora, y la **traza** de ese día. Puede elegir otro día. El panel consulta los fixes
por una ruta propia del panel.

## Actores

- **Persona del panel**: quien usa el panel en un navegador, tras el login interactivo del edge. El
  server no hace login propio en el panel.

## Alcance

- `GET /locations/{device}?from=&to=` en el panel: fixes de un device en un rango de tiempo.
- `GET /map/{device}` en el panel: página del mapa del device.
- Los ficheros de Leaflet que usa la página, servidos por el binario del server.
- Documentación de la ruta y de la página en `server/README.md`.

## Exclusiones

- Login, sesiones o control de acceso en el server: el login lo hace el edge.
- Lista o selección de devices: la persona del panel abre la página con el id del device.
- Forzar actualización y estado de comandos (#16).
- Actualización automática de la página: los fixes se cargan al abrirla y al cambiar de día. #87 añade
  la consulta periódica de hoy (`docs/specifications/live-map/functional.md`).
- Último contacto, telemetría distinta de los fixes, SOS.
- Rangos que no son un día (horas sueltas, varios días) en la página; la ruta sí acepta cualquier
  rango.
- Teselas guardadas o servidas por el server: las pide el navegador a OpenStreetMap.

## Fixes por rango (`GET /locations/{device}`)

Parámetros de consulta, los dos obligatorios:

- `from`: inicio del rango, incluido.
- `to`: fin del rango, excluido.

Los dos son enteros decimales mayores o iguales que 0, en milisegundos desde la época Unix, la misma
unidad que el `ts` del fix. Los demás parámetros se ignoran.

Respuesta:

```json
{ "fixes": [ { "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "fused" } ] }
```

- **FR-MAP-001**: Para un device dado de alta (con huella o revocado), la ruta responde `200 OK` con un
  objeto `{"fixes": [...]}` que contiene todos los fixes del device con `from <= ts < to`, y ninguno
  más.
- **FR-MAP-002**: Los fixes van ordenados por `ts` ascendente; a igualdad de `ts`, en el orden en que el
  server los recibió.
- **FR-MAP-003**: Cada fix es un objeto con exactamente los campos `lat`, `lon`, `acc`, `ts` y `prov`,
  con los valores que envió el device.
- **FR-MAP-004**: La respuesta solo contiene fixes del device de la ruta, nunca los de otro device.
- **FR-MAP-005**: Sin fixes en el rango, la respuesta es `200 OK` con `{"fixes": []}`.
- **FR-MAP-006**: Se rechaza con `400 Bad Request` la petición a la que le falta `from` o `to`, cuyo
  `from` o `to` no es un entero decimal mayor o igual que 0 (p. ej. `-1`, `1.5`, `abc`, vacío), o cuyo
  `to` no es mayor que `from`. Los parámetros se comprueban antes que el device: un device inexistente
  con parámetros inválidos recibe `400`.
- **FR-MAP-007**: Con parámetros válidos, un `{device}` que no existe recibe `404 Not Found`.
- **FR-MAP-008**: Si la base de datos falla, la ruta responde `503 Service Unavailable`.
- **FR-MAP-009**: La cabecera de huella no se tiene en cuenta en el panel: con o sin ella, la respuesta
  es la misma.
- **FR-MAP-010**: La ruta no cambia ningún dato: ni fixes, ni devices, ni último contacto.

## Página del mapa (`GET /map/{device}`)

El **día** es el día del calendario en la zona horaria del navegador: de las 00:00 a las 00:00 del día
siguiente en hora local (23 o 25 horas en los cambios de hora). La **última posición** es el fix con el
`ts` más alto del día seleccionado.

- **FR-MAP-011**: Al abrir la página, el día seleccionado es el día actual, y la página muestra qué día
  está seleccionado.
- **FR-MAP-012**: La página carga los fixes del día seleccionado del device de la ruta y los muestra
  sobre un mapa de OpenStreetMap.
- **FR-MAP-013**: La última posición se muestra con un marcador en su `lat`/`lon` y un círculo centrado
  en él con radio `acc` metros.
- **FR-MAP-014**: La página muestra, sin necesidad de pulsar nada, la hora local del fix de la última
  posición (horas, minutos y segundos) y su `acc` en metros.
- **FR-MAP-015**: La traza del día se dibuja como una línea que une los fixes del día en orden de `ts`.
  Con un solo fix no hay línea: solo el marcador y el círculo.
- **FR-MAP-016**: Tras cargar los fixes, el mapa queda encuadrado para que se vean la traza entera y el
  círculo de la última posición.
- **FR-MAP-017**: La persona del panel puede cambiar el día seleccionado eligiendo una fecha, y pasar
  al día anterior y al siguiente con un control para cada uno. Al cambiar de día, el marcador, el
  círculo, la hora y la traza del día anterior desaparecen y se muestran los del nuevo día.
- **FR-MAP-018**: Sin fixes en el día seleccionado, la página muestra un mensaje que dice que no hay
  fixes ese día, y no muestra marcador, círculo, hora ni traza.
- **FR-MAP-019**: Mientras carga los fixes, la página indica que está cargando.
- **FR-MAP-020**: Si el device no existe, la página muestra un mensaje que dice que el device no
  existe, y no muestra fixes.
- **FR-MAP-021**: Si la carga de los fixes falla (error del server o de red), la página muestra un
  mensaje de error que lo dice, y no muestra fixes de otro día.
- **FR-MAP-022**: Las teselas se piden a OpenStreetMap sin clave de API, y el mapa muestra la
  atribución "© OpenStreetMap contributors".
- **FR-MAP-023**: Los scripts y hojas de estilo que usa la página, Leaflet incluido, los sirve el
  propio panel: la página no pide ningún fichero a otro host salvo las teselas de OpenStreetMap.
- **FR-MAP-024**: El binario del server sirve la página y los ficheros de Leaflet sin ningún fichero
  junto a él: funciona copiando solo el binario.

## Listeners

- **FR-MAP-025**: `GET /locations/{device}`, `GET /map/{device}` y los ficheros que usa la página solo
  existen en el panel: en el device API reciben `404 Not Found`, con o sin cabecera de huella.

## Documentación

- **FR-MAP-026**: `server/README.md` documenta `GET /locations/{device}` (listener, parámetros, formato
  de respuesta y cada código con su causa) y la página `GET /map/{device}`, con valores de ejemplo
  evidentes.

## Criterios de aceptación

1. Con fixes de ejemplo de un device en dos días, `GET /locations/{device}` con el rango de uno de ellos
   devuelve solo los fixes de ese día, ordenados por `ts`, con sus cinco campos; con un rango sin
   fixes devuelve `{"fixes": []}`.
2. Un fix con `ts` igual a `from` se incluye; uno con `ts` igual a `to` no.
3. Falta `from` o `to`, un valor no entero o negativo, o `to <= from`: `400`. Device inexistente con
   parámetros válidos: `404`. La respuesta no contiene fixes de otro device.
4. La página del mapa de un device con fixes hoy muestra el marcador y el círculo de radio `acc` en el
   último fix, su hora local y su `acc`, y la traza del día como una línea.
5. Al elegir otro día, o pasar al anterior o al siguiente, la página muestra la traza y la última
   posición de ese día; en un día sin fixes muestra el mensaje de que no hay fixes, sin marcador ni
   traza.
6. La página muestra un mensaje si el device no existe o si la carga falla.
7. La página carga Leaflet desde el panel; el único host externo al que pide algo es el de las teselas
   de OpenStreetMap, sin clave de API, y el mapa muestra su atribución.
8. Las rutas de este cambio reciben `404` en el device API.
9. El PR incluye una captura de la página del mapa con fixes de ejemplo, no reales.
10. Los tests y ejemplos usan ids, huellas y coordenadas de ejemplo evidentes; el repo no contiene
    ubicaciones reales.
