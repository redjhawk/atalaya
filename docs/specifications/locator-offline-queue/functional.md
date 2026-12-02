# Locator: cola offline con envío por lotes e idempotencia

Origen: issue #27 (padre #1, sobre #26). Descripción hecha suya por el owner en los comentarios de la issue. Contrato
del lote, de la confirmación y de los reenvíos: `docs/specifications/telemetry-batch/functional.md` (#13) y la sección
«Telemetry intake» de `server/README.md`. Reporte: `docs/specifications/locator-one-shot/functional.md`. Las respuestas
del owner (comentario del 2026-12-01) fijan el id del device, el tamaño máximo, los reintentos y la pantalla de estado.
La issue #81 (parte de #79, decisión Q11) sube la caducidad de la cola de 24 horas a 7 días; el resto de la cola no
cambia.

## Propósito

Ningún reporte se pierde por falta de red: el locator guarda cada reporte en una **cola offline** persistente, lo envía
al server en **lotes** cuando hay red y solo lo borra cuando el server confirma el lote. Un reenvío tras perder la
confirmación no duplica nada en el histórico del server. La cola no crece sin límite: descarta lo que el server ya no
conservaría (más de 7 días) y lo que exceda su tamaño máximo, empezando por lo más antiguo.

## Actores

- **Locator**: guarda los reportes en la cola, arma los lotes, los envía y borra lo confirmado.
- **Server**: recibe el lote en `POST /telemetry/{device}` y lo confirma (contrato de #13, sin cambios).
- **Persona del device** u **operador**: ve en la pantalla de estado el último envío confirmado y lo que queda en la
  cola.

## Alcance

- Id del device generado una sola vez en el locator.
- Cola offline persistente de fixes y muestras en el device, con un ID de cliente generado en el device.
- Entrada en la cola de cada reporte del fix one-shot (#26).
- Envío en lotes al producir un reporte, al volver la red y en reintentos con espera creciente, con los límites del
  contrato del server.
- Borrado solo tras la confirmación del lote; reenvío con los mismos ID de cliente.
- Descarte de lo que supera 7 días o 5000 elementos, lo más antiguo primero.
- Pantalla de estado: hora del último lote confirmado y elementos en la cola.
- Tests de JVM con un servidor HTTP de prueba local y el reloj inyectado.

## Exclusiones

- Clave, CSR y certificado de cliente (mTLS), y el fichero con el certificado público para el alta: son de #28. En el
  device, sin certificado ni dirección del device API (#28, #29), el locator no envía nada y los reportes esperan en la
  cola hasta caducar; el envío se prueba contra el servidor de prueba local.
- Cómo se aprovisiona en el device la dirección del device API (despliegue, #1).
- Cambios en el server o en su contrato: el lote, las reglas de entrada y los estados de respuesta son los de #13.
- Rastreo continuo, escaneo WiFi/celdas y cualquier otra telemetría: solo entran los reportes del fix one-shot.
- Recibir comandos (`REQUEST_LOCATION`) por la conexión de comandos o por la cola de comandos.
- La caché del último fix (`last.json`) no cambia: se escribe como dice #26, haya red o no.
- Lógica WiFi/datos (enviar lo pesado solo con WiFi).
- Avisar a la persona del device de envíos fallidos o descartes: no hay notificación ni diálogo nuevos.

## Id del device

- **FR-OFFQUEUE-023**: La primera vez que lo necesita, el locator genera el **id del device** `<uuid>-<nombre>`: un
  UUID aleatorio en minúsculas (36 caracteres con guiones), un guion y el nombre del aparato que da Android,
  normalizado (FR-OFFQUEUE-024). Lo guarda en su almacenamiento privado y, desde entonces, usa siempre ese mismo id:
  no cambia al reiniciar el locator o el device, ni si después cambia el nombre del aparato.
- **FR-OFFQUEUE-024**: Normalización del nombre: pasa a minúsculas; cada carácter que no es `a-z` ni `0-9` pasa a `-`;
  los guiones seguidos quedan en uno; se quitan los guiones del principio y del final; y se recorta para que el id
  entero no pase de 64 caracteres (como mucho 27 caracteres de nombre), sin dejar un guion al final tras el recorte. Si
  el nombre normalizado queda vacío, el id es solo el UUID. Ejemplo: «Móvil de Prueba» da `<uuid>-m-vil-de-prueba`.
- **FR-OFFQUEUE-025**: El id del device siempre cumple la regla del alta del server: de 1 a 64 caracteres `a-z`, `0-9` o
  `-`, sin empezar por `-`. Es el `{device}` de `POST /telemetry/{device}`.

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
- **FR-OFFQUEUE-026**: El locator intenta enviar la cola, sin que nadie lo pida: al entrar un reporte nuevo en la cola
  si hay red; al volver la red (FR-OFFQUEUE-007); y en los reintentos de FR-OFFQUEUE-027. Un intento envía lotes
  sucesivos hasta vaciar la cola o hasta el primer lote que falla (FR-OFFQUEUE-013).
  > **Cambio (2026-12-02, #83):** también entran en la cola, como fixes sin muestra, los puntos del rastreo continuo,
  > y entrar uno con red dispara un intento como un reporte nuevo (FR-TRACKING-013, FR-TRACKING-014).
- **FR-OFFQUEUE-027**: Tras un intento que falla (FR-OFFQUEUE-013), el locator reintenta solo, con espera creciente
  medida con el reloj: 30 s tras el primer fallo seguido, 1 min tras el segundo, 2 min, 4 min, 8 min y, desde ahí, 15
  min tras cada fallo. Un `200` vuelve la espera a 30 s para el siguiente fallo. Si llega el momento de un reintento sin
  red, no se envía nada y se espera a la vuelta de la red. Un intento por un reporte nuevo o por la vuelta de la red no
  espera a que pase la espera en curso.
- **FR-OFFQUEUE-028**: El locator envía al device API cuya dirección tiene configurada, con el id del device en la
  ruta. Sin dirección configurada no intenta ningún envío: los reportes quedan en la cola, con sus descartes.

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

- **FR-OFFQUEUE-016**: Un fix o una muestra cuya antigüedad supera 7 días (168 horas) se descarta de la cola sin
  enviarse. La antigüedad es la hora del reloj menos su `ts`. Uno con exactamente 168 horas de antigüedad se conserva;
  uno con `ts` en el futuro también. El límite de 7 días es fijo. Ejemplos: uno de 167 horas se envía al volver la red;
  uno de 169 horas se descarta y nunca se envía.
- **FR-OFFQUEUE-017**: La cola tiene un tamaño máximo de 5000 elementos, contando fixes y muestras juntos (un reporte
  con fix son 2 elementos; sin fix, 1). Cuando un reporte nuevo haría que lo superase, se descarta lo más antiguo, fix o
  muestra, hasta que el reporte nuevo cabe; el reporte nuevo siempre entra. La cola nunca tiene más de 5000 elementos.
- **FR-OFFQUEUE-018**: «Lo más antiguo» es lo de menor `ts`; con el mismo `ts`, lo que entró antes en la cola.
- **FR-OFFQUEUE-019**: El descarte por antigüedad se aplica, como mínimo, al entrar un reporte en la cola y antes de
  armar cada lote, de modo que un lote nunca lleva algo con más de 7 días de antigüedad según el reloj en ese
  momento.

## Pantalla de estado

- **FR-OFFQUEUE-029**: «Último envío al server» muestra la fecha y la hora, en la zona horaria del device y con el
  formato `dd/MM/yyyy HH:mm` (p. ej. `01/12/2026 20:15`), del último lote que el server confirmó con `200`, según el
  reloj al recibir la respuesta. Si nunca hubo uno, muestra «sin datos». Un `400`, `401`, `503` o un envío sin respuesta
  no lo cambian. Se conserva tras reiniciar el locator o el device. Sustituye, para este dato, el «sin datos» fijo de
  FR-LOCSTATUS-006.
- **FR-OFFQUEUE-030**: La pantalla muestra además «Elementos en cola» con el número de fixes y muestras que hay en la
  cola offline (p. ej. `0`, `7`).
- **FR-OFFQUEUE-031**: Ambos datos se leen como el resto de la pantalla (FR-LOCSTATUS-008): al abrirla y al volver a
  primer plano, sin actualización en vivo. La pantalla sigue siendo solo lectura.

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
  5. **cola de más de 7 días**: con el reloj inyectado, lo de 169 horas no se envía y se descarta; lo de 167 horas y
     lo de exactamente 168 horas se envían; lo de entre 24 horas y 7 días ya no se descarta;
  6. **lotes**: una cola de más de 500 fixes sale en varios lotes de como mucho 500, lo más antiguo primero;
  7. **`400`**: el lote rechazado se borra y no se reenvía;
  8. **persistencia**: una cola reabierta (nueva instancia sobre el mismo almacenamiento) conserva su contenido y sus
     ID de cliente;
  9. **reintentos**: tras fallos seguidos, los reintentos llegan a los 30 s, 1 min, 2 min, 4 min, 8 min y 15 min del
     reloj inyectado, no antes, y un `200` vuelve la espera a 30 s; un reporte nuevo con red se envía sin esperar;
  10. **id del device**: el id tiene la forma de FR-OFFQUEUE-023, cumple FR-OFFQUEUE-025 con nombres de aparato con
      mayúsculas, acentos, espacios, símbolos, muy largos o vacíos, va en la ruta del envío y es el mismo tras reabrir
      el almacenamiento;
  11. **pantalla de estado**: dada la hora del último lote confirmado, o ninguna, y un número de elementos en la cola,
      la pantalla presenta la fecha y la hora con el formato de FR-OFFQUEUE-029, o «sin datos», y ese número.
- **FR-OFFQUEUE-021**: Las coordenadas, niveles de batería, señales, ID de device y huellas de los tests son ficticios.

## Documentación

- **FR-OFFQUEUE-022**: `apps/locator/README.md` describe la cola offline: qué entra, que es persistente y privada,
  cuándo se envía y la espera de los reintentos, el borrado solo tras confirmación, el reenvío con los mismos ID de
  cliente, el borrado de un lote rechazado con `400`, y el descarte por 7 días y por 5000 elementos, lo más antiguo
  primero. Describe también el id del device (forma, dónde se guarda, que no cambia) y que en el device no se envía
  nada mientras no haya certificado ni dirección del device API (#28, #29).
- **FR-OFFQUEUE-032**: La lista de comprobación manual de `apps/locator/README.md` sustituye el paso de «sin datos» en
  «Último envío al server» por: «Último envío al server» muestra «sin datos» mientras el locator no ha enviado nada, y
  «Elementos en cola» cuenta 2 más tras un fix one-shot con fix (1 sin fix).
- **FR-OFFQUEUE-033**: `apps/locator/README.md` y `docs/OPERATIONS.md` dicen que lo no enviado caduca en la cola a los
  7 días; ninguno de los dos dice ya 24 horas para la cola offline.

## Flujos

- **Con red**: el one-shot produce un reporte; entra en la cola; el locator envía un lote; el server responde `200` con
  los ID de cliente; la cola queda vacía.
- **Sin red**: el one-shot produce reportes que se acumulan en la cola; al volver la red, el locator los envía en uno o
  varios lotes, lo más antiguo primero, y borra lo confirmado.
- **Confirmación perdida**: el lote llega al server pero la respuesta no llega al locator; nada se borra; el reenvío
  lleva los mismos ID de cliente; el server responde igual sin duplicar; la cola queda vacía.
- **Server caído o identidad rechazada** (`503`, `401`): nada se borra; se reintenta a los 30 s, 1 min, 2 min… hasta
  cada 15 min, y antes si entra un reporte nuevo o vuelve la red.
- **Device sin certificado ni dirección del device API** (hasta #28 y #29): los reportes entran en la cola, la
  pantalla muestra «sin datos» en «Último envío al server» y el número de elementos en cola; lo de más de 7 días se
  descarta.
- **Lote inválido** (`400`): el lote se borra de la cola y no se reenvía.
- **Viaje de varios días sin red**: los reportes de hasta 7 días se envían enteros al volver la red.
- **Cola de más de 7 días**: tras más de 7 días sin red, lo de más de 7 días se descarta sin enviarse.
- **Cola llena**: al entrar un reporte nuevo en una cola en su tamaño máximo, se descarta lo más antiguo.

No hay pantallas, estados de carga, notificaciones ni mensajes de error nuevos: de la cola y el envío, la persona del
device solo ve en la pantalla de estado el último lote confirmado y los elementos en cola.

## Criterios de aceptación

1. Sin red, los reportes quedan en la cola y se envían al volver la red.
2. Un fix o una muestra se borran de la cola solo cuando un `200` del server incluye su ID de cliente.
3. Tras una confirmación perdida, el reenvío usa los mismos ID de cliente y el server no duplica.
4. La cola descarta lo que tiene más de 7 días y lo que excede 5000 elementos, lo más antiguo primero; lo
   descartado nunca se envía.
5. Una cola de más de 500 fixes o muestras sale en varios lotes dentro de los límites del contrato.
6. Un lote rechazado con `400` se borra y no se reenvía; con `401`, `503` o sin respuesta, se conserva.
7. La cola sobrevive al reinicio del locator y del device.
8. Los tests de JVM cubren sin red, confirmación perdida, cola llena y cola de más de 7 días, con el reloj inyectado y un
   servidor HTTP de prueba local, sin esperar tiempo real.
9. `apps/locator/README.md` describe la cola offline y el id del device.
10. Los tests y ejemplos no contienen coordenadas reales, huellas, hostnames ni credenciales.
11. El locator envía al producir un reporte con red, al volver la red y en reintentos de 30 s, 1 min, 2 min… hasta 15
    min; sin dirección del device API no envía.
12. El id del device se genera una vez como `<uuid>-<nombre normalizado>`, cumple la regla del alta y no cambia.
13. La pantalla de estado muestra la hora del último lote confirmado con `200` («sin datos» si no hubo ninguno) y los
    elementos en la cola.
14. Un elemento encolado hace 167 horas se envía al volver la red; uno encolado hace 169 horas se descarta y no se
    envía.
15. `apps/locator/README.md` y `docs/OPERATIONS.md` dicen 7 días para la caducidad de la cola offline.
