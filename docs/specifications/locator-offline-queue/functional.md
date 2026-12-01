# Locator: cola offline con envío por lotes e idempotencia

Origen: issue #27 (padre #1, sobre #26). Descripción hecha suya por el owner en los comentarios de la issue. Contrato
del lote, de la confirmación y de los reenvíos: `docs/specifications/telemetry-batch/functional.md` (#13) y la sección
«Telemetry intake» de `server/README.md`. Reporte: `docs/specifications/locator-one-shot/functional.md`.

Esta especificación está incompleta: dependen de preguntas abiertas al owner (ver `questions.md` del cambio) la
dirección del server, el id del device y el certificado con los que se envía; el tamaño máximo de la cola; cuándo se
reintenta además de al volver la red; y si la pantalla de estado muestra el último envío.

## Propósito

Ningún reporte se pierde por falta de red: el locator guarda cada reporte en una **cola offline** persistente, lo envía
al server en **lotes** cuando hay red y solo lo borra cuando el server confirma el lote. Un reenvío tras perder la
confirmación no duplica nada en el histórico del server. La cola no crece sin límite: descarta lo que el server ya no
conservaría (más de 24 horas) y lo que exceda su tamaño máximo, empezando por lo más antiguo.

## Actores

- **Locator**: guarda los reportes en la cola, arma los lotes, los envía y borra lo confirmado.
- **Server**: recibe el lote en `POST /telemetry/{device}` y lo confirma (contrato de #13, sin cambios).

## Alcance

- Cola offline persistente de fixes y muestras en el device, con un ID de cliente generado en el device.
- Entrada en la cola de cada reporte del fix one-shot (#26).
- Envío en lotes al volver la red, con los límites del contrato del server.
- Borrado solo tras la confirmación del lote; reenvío con los mismos ID de cliente.
- Descarte de lo que supera 24 horas o el tamaño máximo, lo más antiguo primero.
- Tests de JVM con un servidor HTTP de prueba local y el reloj inyectado.

## Exclusiones

- Cambios en el server o en su contrato: el lote, las reglas de entrada y los estados de respuesta son los de #13.
- Rastreo continuo, escaneo WiFi/celdas y cualquier otra telemetría: solo entran los reportes del fix one-shot.
- Recibir comandos (`REQUEST_LOCATION`) por la conexión de comandos o por la cola de comandos.
- La caché del último fix (`last.json`) no cambia: se escribe como dice #26, haya red o no.
- Lógica WiFi/datos (enviar lo pesado solo con WiFi).
- Avisar a la persona del device de envíos fallidos o descartes: no hay notificación ni diálogo nuevos.

## Datos de la cola

- **FR-OFFQUEUE-001**: Cada reporte producido por un fix one-shot entra en la cola offline: su fix, si lo tiene, y su
  muestra, con los mismos valores del reporte (`lat`, `lon`, `acc`, `ts`, `prov` del fix; `ts`, batería y red de la
  muestra). Un reporte sin fix aporta solo su muestra. El reporte entra en la cola haya red o no.
- **FR-OFFQUEUE-002**: Cada fix y cada muestra que entra en la cola recibe un **ID de cliente** generado en el device:
  de 1 a 64 caracteres `A-Z`, `a-z`, `0-9`, `-` o `_` (la regla del lote). Dos fixes nunca tienen el mismo ID de
  cliente, tampoco tras reiniciar el locator o el device; lo mismo para dos muestras.
- **FR-OFFQUEUE-003**: El ID de cliente de un fix o de una muestra no cambia mientras está en la cola: cada envío y cada
  reenvío lo llevan con el mismo ID de cliente y los mismos valores.
- **FR-OFFQUEUE-004**: La cola es persistente: lo que contiene sigue ahí, con sus ID de cliente, tras cerrarse el
  locator, tras matarlo el sistema y tras reiniciar el device.
- **FR-OFFQUEUE-005**: La cola queda en el almacenamiento privado de la app: otras apps sin root no pueden leerla.
- **FR-OFFQUEUE-006**: La cola nunca contiene el nombre de la red WiFi (SSID) ni otro identificador de red, como el
  reporte (FR-ONESHOT-007).

## Envío

- **FR-OFFQUEUE-007**: Cuando el device recupera la red y la cola no está vacía, el locator envía su contenido al
  server, sin que nadie lo pida.
- **FR-OFFQUEUE-008**: Sin red, el locator no pierde nada: los reportes se acumulan en la cola (con los límites de
  FR-OFFQUEUE-016 y FR-OFFQUEUE-017) y se envían al volver la red (FR-OFFQUEUE-007).
- **FR-OFFQUEUE-009**: El envío usa el lote del contrato de #13 en `POST /telemetry/{device}`: cada fix con `id`,
  `lat`, `lon`, `acc`, `ts` y `prov`; cada muestra con `id`, `ts`, `battery` y `network`. Cada lote lleva como mucho
  500 fixes y 500 muestras, y al menos un fix o una muestra.
- **FR-OFFQUEUE-010**: Una cola con más de 500 fixes o más de 500 muestras se envía en varios lotes sucesivos. Los
  lotes salen en orden de antigüedad: lo más antiguo de la cola va en el primero.
- **FR-OFFQUEUE-011**: Un fix o una muestra descartados (FR-OFFQUEUE-016, FR-OFFQUEUE-017) nunca se envían, aunque
  estuvieran en la cola cuando se armó un lote anterior.

## Confirmación y reenvío

- **FR-OFFQUEUE-012**: Un fix o una muestra se borran de la cola solo cuando el server confirma un lote que los lleva:
  una respuesta `200` cuyo cuerpo incluye su ID de cliente en la lista que le corresponde (`fixes` o `samples`). Lo que
  la respuesta `200` no incluye sigue en la cola.
- **FR-OFFQUEUE-013**: Cuando el envío de un lote no recibe respuesta (sin red, conexión cortada, sin respuesta a
  tiempo) o recibe `401`, `503` u otra respuesta que no es `200` ni `400`, nada del lote se borra y se reenvía más
  tarde, con los mismos ID de cliente y los mismos valores (FR-OFFQUEUE-003).
- **FR-OFFQUEUE-014**: Tras una confirmación perdida (el server guardó el lote pero el locator no recibió el `200`), el
  reenvío lleva los mismos ID de cliente, y el server, por su idempotencia (FR-TELEMETRY-BATCH-003), no duplica nada en
  el histórico. Cuando el reenvío recibe el `200`, el locator borra lo confirmado.
- **FR-OFFQUEUE-015**: Un lote rechazado con `400` se borra entero de la cola y no se reenvía, porque el server nunca
  aceptará ese mismo cuerpo (contrato de #13, FR-TELEMETRY-BATCH-016). El resto de la cola, fuera de ese lote, no se
  ve afectado.

## Descarte

- **FR-OFFQUEUE-016**: Un fix o una muestra cuya antigüedad supera 24 horas se descarta de la cola sin enviarse. La
  antigüedad es la hora del reloj menos su `ts`. Uno con exactamente 24 horas de antigüedad se conserva; uno con `ts`
  en el futuro también. El límite de 24 horas es fijo.
- **FR-OFFQUEUE-017**: La cola tiene un tamaño máximo (valor pendiente de la pregunta 2). Cuando un reporte nuevo
  haría que lo superase, se descarta lo más antiguo hasta que el reporte nuevo cabe; el reporte nuevo siempre entra.
- **FR-OFFQUEUE-018**: «Lo más antiguo» es lo de menor `ts`; con el mismo `ts`, lo que entró antes en la cola.
- **FR-OFFQUEUE-019**: El descarte por antigüedad se aplica, como mínimo, al entrar un reporte en la cola y antes de
  armar cada lote, de modo que un lote nunca lleva algo con más de 24 horas de antigüedad según el reloj en ese
  momento.

## Tests de JVM

- **FR-OFFQUEUE-020**: Los tests de JVM prueban la cola y el envío contra un servidor HTTP de prueba local, sin device
  ni emulador, con el reloj inyectado y sin esperar tiempo real. Cubren al menos:
  1. **sin red**: con el servidor de prueba inalcanzable, los reportes quedan en la cola; al volver a estar alcanzable
     y recuperar la red, se envían y la cola queda vacía;
  2. **confirmación perdida**: el servidor de prueba recibe el lote pero la respuesta no llega; el reenvío lleva los
     mismos ID de cliente y valores, y tras el `200` la cola queda vacía;
  3. **borrado solo tras confirmación**: con `503`, `401` o sin respuesta, nada se borra; con `200`, solo lo incluido en
     la respuesta;
  4. **cola llena**: al superar el tamaño máximo se descarta lo más antiguo y el reporte nuevo entra;
  5. **cola de más de 24 horas**: tras avanzar el reloj inyectado más de 24 horas, lo de más de 24 horas no se envía y
     se descarta; con exactamente 24 horas se envía;
  6. **lotes**: una cola de más de 500 fixes sale en varios lotes de como mucho 500, lo más antiguo primero;
  7. **`400`**: el lote rechazado se borra y no se reenvía;
  8. **persistencia**: una cola reabierta (nueva instancia sobre el mismo almacenamiento) conserva su contenido y sus
     ID de cliente.
- **FR-OFFQUEUE-021**: Las coordenadas, niveles de batería, señales, ID de device y huellas de los tests son ficticios.

## Documentación

- **FR-OFFQUEUE-022**: `apps/locator/README.md` describe la cola offline: qué entra, que es persistente y privada,
  cuándo se envía, el borrado solo tras confirmación, el reenvío con los mismos ID de cliente, el borrado de un lote
  rechazado con `400`, y el descarte por 24 horas y por tamaño máximo, lo más antiguo primero.

## Flujos

- **Con red**: el one-shot produce un reporte; entra en la cola; el locator envía un lote; el server responde `200` con
  los ID de cliente; la cola queda vacía.
- **Sin red**: el one-shot produce reportes que se acumulan en la cola; al volver la red, el locator los envía en uno o
  varios lotes, lo más antiguo primero, y borra lo confirmado.
- **Confirmación perdida**: el lote llega al server pero la respuesta no llega al locator; nada se borra; el reenvío
  lleva los mismos ID de cliente; el server responde igual sin duplicar; la cola queda vacía.
- **Server caído o identidad rechazada** (`503`, `401`): nada se borra; se reenvía más tarde.
- **Lote inválido** (`400`): el lote se borra de la cola y no se reenvía.
- **Cola de más de 24 horas**: tras más de 24 horas sin red, lo de más de 24 horas se descarta sin enviarse.
- **Cola llena**: al entrar un reporte nuevo en una cola en su tamaño máximo, se descarta lo más antiguo.

No hay pantalla, estados de carga ni mensajes de error nuevos: la cola y el envío no son visibles para la persona del
device (salvo lo que decida la pregunta 4 sobre la pantalla de estado).

## Criterios de aceptación

1. Sin red, los reportes quedan en la cola y se envían al volver la red.
2. Un fix o una muestra se borran de la cola solo cuando un `200` del server incluye su ID de cliente.
3. Tras una confirmación perdida, el reenvío usa los mismos ID de cliente y el server no duplica.
4. La cola descarta lo que tiene más de 24 horas y lo que excede el tamaño máximo, lo más antiguo primero; lo
   descartado nunca se envía.
5. Una cola de más de 500 fixes o muestras sale en varios lotes dentro de los límites del contrato.
6. Un lote rechazado con `400` se borra y no se reenvía; con `401`, `503` o sin respuesta, se conserva.
7. La cola sobrevive al reinicio del locator y del device.
8. Los tests de JVM cubren sin red, confirmación perdida, cola llena y cola de más de 24 horas, con el reloj inyectado y un
   servidor HTTP de prueba local, sin esperar tiempo real.
9. `apps/locator/README.md` describe la cola offline.
10. Los tests y ejemplos no contienen coordenadas reales, huellas, hostnames ni credenciales.
