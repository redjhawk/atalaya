# Estado del device en el panel: batería, red y última vez visto

Origen: issue #15 (padre #2). Depende de trabajo aún sin fusionar en `main`:

- #12: alta de devices y último contacto fijado por `POST /telemetry/{device}`
  (`docs/specifications/telemetry-intake/functional.md`, rama de #12).
- #13: muestras de batería y red recibidas en lote (`docs/specifications/telemetry-batch/functional.md`,
  rama de #13). Este documento usa su formato de muestra y sus reglas de entrada.
- #14: página del mapa `GET /map/{device}` (`docs/specifications/location-map/functional.md`, rama de #14).

Issue #86 amplía FR-STATUS-003 (`sample.tracking`) y FR-STATUS-011 (línea «Rastreo: …»):
`docs/specifications/tracking-status/functional.md` (`FR-TRKSTATUS`).

## Propósito

Junto al mapa, la persona del panel ve el **estado del device**: su batería, su red y hace cuánto se supo de él por
última vez. Con eso distingue un device apagado (sin contacto desde hace rato, batería baja) de uno sin cobertura
(red `none` en su última muestra).

## Actores

- **Persona del panel**: quien usa el panel en un navegador, tras el login interactivo del edge. El server no hace
  login propio en el panel.

## Alcance

- `GET /status/{device}` en el panel: último contacto y última muestra de un device.
- Bloque de estado en la página del mapa `GET /map/{device}`.
- El último contacto se guarda aparte de los fixes.
- Documentación de la ruta en `server/README.md`.

## Exclusiones

- Retención y purga de fixes o muestras: este cambio no las implementa; solo exige que el último contacto no dependa
  de los fixes guardados.
- Avisos o alertas por silencio del device, umbrales de "sin contacto" o de batería baja.
- Histórico o gráficas de batería y red: solo se muestra la última muestra.
- Recarga automática de los datos: se cargan al abrir la página.
- Otros campos de telemetría (pantalla, uso e inventario de apps, integridad, escaneos), nombre de la red (SSID).
- Login, sesiones o control de acceso en el server.

## Definiciones

- **Último contacto**: momento, según el reloj del server, en que el server aceptó la última petición
  `POST /telemetry/{device}` de ese device. Lo muestra la página como "última vez visto".
- **Última muestra**: la muestra del device con el `ts` más alto; a igualdad de `ts`, la última que el server
  guardó. Una muestra reenviada con un `id` ya recibido no cuenta como nueva (FR-TELEMETRY-BATCH-003 y 005).

## Estado por ruta (`GET /status/{device}`)

Sin parámetros. Respuesta (valores ficticios):

```json
{
  "last_contact": 1700000300000,
  "sample": {
    "ts": 1700000000000,
    "battery": { "level": 72, "charging": false },
    "network": { "type": "mobile", "signal": -90 }
  }
}
```

`last_contact` y `sample.ts` van en milisegundos desde la época Unix (UTC), la misma unidad que el `ts` del fix.

- **FR-STATUS-001**: Para un device dado de alta (con huella o revocado), la ruta responde `200 OK` con un objeto
  con exactamente los campos `last_contact` y `sample`.
- **FR-STATUS-002**: `last_contact` es el último contacto del device. Si el server nunca aceptó una petición de
  telemetría de ese device, `last_contact` es `null`.
- **FR-STATUS-003**: `sample` es la última muestra del device, con exactamente los campos `ts`, `battery`
  (`level`, `charging`) y `network` (`type` y, solo si la muestra la trajo, `signal`), con los valores que envió el
  device. Si el device no tiene ninguna muestra guardada, `sample` es `null`.
- **FR-STATUS-004**: La respuesta solo contiene datos del device de la ruta, nunca los de otro device.
- **FR-STATUS-005**: Un `{device}` que no existe recibe `404 Not Found`.
- **FR-STATUS-006**: Si la base de datos falla, la ruta responde `503 Service Unavailable`.
- **FR-STATUS-007**: La cabecera de huella no se tiene en cuenta en el panel: con o sin ella, la respuesta es la
  misma.
- **FR-STATUS-008**: La ruta no cambia ningún dato: ni fixes, ni muestras, ni devices, ni último contacto.

## Último contacto

- **FR-STATUS-009**: Cada petición `POST /telemetry/{device}` aceptada fija el último contacto de ese device en el
  momento en que el server la recibió, también cuando es un lote reenviado cuyos `id` ya había recibido. Una
  petición rechazada, por cualquier motivo, no cambia el último contacto de ningún device.
- **FR-STATUS-010**: El último contacto no depende de los fixes guardados: si se borran todos los fixes del device,
  `GET /status/{device}` sigue devolviendo el mismo `last_contact`.

## Bloque de estado en la página del mapa

- **FR-STATUS-011**: La página del mapa de un device muestra, junto al mapa y sin necesidad de pulsar nada, el
  estado del device: batería, red y última vez visto.
- **FR-STATUS-012**: La batería se muestra como el `level` de la última muestra con el signo de porcentaje (p. ej.
  "72 %") y si está cargando o no ("cargando" / "sin cargar").
- **FR-STATUS-013**: La red se muestra con su tipo: "WiFi" para `wifi`, "Datos móviles" para `mobile` y "Sin red"
  para `none`. Si la muestra trae `signal`, se muestra en dBm (p. ej. "-90 dBm"); si no la trae y el tipo no es
  `none`, se muestra "señal desconocida"; con "Sin red" no se muestra señal.
- **FR-STATUS-014**: La última vez visto se muestra como tiempo transcurrido desde el último contacto hasta el
  momento en que se muestra, redondeado hacia abajo:
  - menos de 1 minuto (o último contacto posterior al reloj del navegador): "hace menos de 1 min";
  - de 1 minuto a menos de 1 hora: "hace N min";
  - de 1 hora a menos de 24 horas: "hace N h";
  - 24 horas o más: "hace N d".
- **FR-STATUS-015**: Con la página abierta, el tiempo transcurrido se actualiza al menos una vez por minuto sin
  volver a pedir datos al server.
- **FR-STATUS-016**: Si el device nunca ha reportado (`last_contact` es `null`), la página muestra un mensaje que
  dice que el device no ha reportado nunca, y no muestra batería, red ni última vez visto.
- **FR-STATUS-017**: Si el device tiene último contacto pero ninguna muestra, la página muestra la última vez visto
  y dice que no hay datos de batería ni de red.
- **FR-STATUS-018**: El estado se carga al abrir la página y no depende del día seleccionado en el mapa: cambiar de
  día no lo cambia.
- **FR-STATUS-019**: Mientras carga el estado, la página indica que lo está cargando.
- **FR-STATUS-020**: Si la carga del estado falla (error del server o de red), la página muestra un mensaje de error
  que lo dice y no muestra batería, red ni última vez visto. El mapa y la traza siguen funcionando.
- **FR-STATUS-021**: Si el device no existe, la página muestra el mensaje de device inexistente (FR-MAP-020) y no
  muestra estado.

## Listeners

- **FR-STATUS-022**: `GET /status/{device}` solo existe en el panel: en el device API recibe `404 Not Found`, con o
  sin cabecera de huella.

## Documentación

- **FR-STATUS-023**: `server/README.md` documenta `GET /status/{device}` (listener, formato de respuesta, cuándo
  `last_contact` y `sample` son `null`, y cada código con su causa), con valores de ejemplo evidentes.

## Flujos

- **Éxito**: la persona del panel abre el mapa de un device; junto al mapa ve "72 %, sin cargar", "Datos móviles,
  -90 dBm" y "hace 5 min".
- **Device sin cobertura**: la última muestra tiene red `none` y el último contacto es antiguo; la página muestra
  "Sin red" y, por ejemplo, "hace 3 h".
- **Device que nunca ha reportado**: la página dice que el device no ha reportado nunca.
- **Error**: el server no responde; el bloque de estado muestra el error y el mapa sigue funcionando.

## Criterios de aceptación

1. Tras aceptar un lote con muestras de un device, `GET /status/{device}` devuelve `last_contact` igual al momento
   de recepción de esa petición y `sample` igual a la muestra con el `ts` más alto, con sus valores.
2. Una muestra con `ts` menor que la ya guardada, recibida después, no cambia `sample`, pero sí `last_contact`.
3. Un device dado de alta que nunca ha reportado devuelve `{"last_contact": null, "sample": null}`; uno que solo ha
   enviado fixes devuelve su `last_contact` y `"sample": null`.
4. Una petición de telemetría rechazada (`400` o `401`) no cambia `last_contact`; reenviar un lote ya recibido sí.
5. Borrados todos los fixes de un device, `GET /status/{device}` devuelve el mismo `last_contact` que antes.
6. Device inexistente: `404`. La respuesta no contiene datos de otro device. La ruta recibe `404` en el device API.
7. La página del mapa muestra junto al mapa el nivel de batería con "%", si carga, el tipo de red, la señal en dBm y
   la última vez visto como "hace N min/h/d" según FR-STATUS-014.
8. La página dice que el device no ha reportado nunca cuando no hay último contacto, y que no hay datos de batería
   ni red cuando hay último contacto sin muestras.
9. La página muestra que carga el estado mientras lo carga y un mensaje si la carga falla, sin romper el mapa.
10. Los tests y ejemplos usan ids, huellas, coordenadas y valores de telemetría de ejemplo evidentes.
