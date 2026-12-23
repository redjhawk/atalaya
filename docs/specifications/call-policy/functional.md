# Política de llamadas

Origen: issue #131 (padre #118). Alcance fijado por la enmienda de `SCOPE.md` con la decisión del propietario del
2026-12-06 (PR #177): las políticas de uso entran en el alcance y no se guarda ningún registro de llamadas ni de
intentos (FR-CONTACTS-014). Se apoya en la cola de comandos (`command-queue`, `FR-COMMAND`) y en la conexión de
comandos (`command-websocket`, `FR-WS`). Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`.

## Propósito

La persona del panel fija la **política de llamadas** de un device: qué números puede llamar o le pueden llamar, al
estilo de la restricción de contactos de un control parental. El server la guarda y avisa al device con un comando
`UPDATE_CALL_POLICY`, que le llega por la conexión de comandos si está conectado o queda pendiente en la cola si no.
El device consulta entonces la política vigente.

Modos (lo que el device aplicará; su aplicación no es parte de este cambio):

- `OFF`: sin restricción.
- `ALL_CONTACTS`: solo los números de la foto de la agenda del device (`contact-sync`).
- `EXPLICIT_LIST`: solo los números permitidos de la política.

## Actores

- **Persona del panel**: fija la política de llamadas de un device, tras el login interactivo del edge.
- **Device** (a través del locator): recibe el comando `UPDATE_CALL_POLICY`, consulta la política y la confirma con
  un ack.

## Alcance

- `GET /policies/{device}/call` en el device API: devuelve la política de llamadas del device.
- `PUT /policies/{device}/call` en el panel: reemplaza la política y avisa al device.
- Comando `UPDATE_CALL_POLICY` en la cola de comandos y en la conexión de comandos.
- Borrado de la política en la supresión del device.
- Documentación en `server/README.md`.

## Exclusiones

- La aplicación de la política en el device (bloquear llamadas, llamadas de emergencia, normalizar números con la
  región por defecto): es del cambio del locator y del agente.
- Página o formulario del panel para ver o editar la política; consulta de la política desde el panel. Los añade
  #135: `docs/specifications/call-policy-panel/functional.md` (`FR-CALLPANEL`).
- Políticas de otro tipo (apps, horarios…).
- Registro de llamadas o de intentos de llamada: no existe (FR-CONTACTS-014).
- Historial de políticas anteriores: solo existe la vigente.
- Último contacto: consultar la política no lo cambia.

## Política

Objeto JSON con exactamente tres campos, igual en la petición del panel y en las respuestas:

```json
{ "mode": "EXPLICIT_LIST", "allowed_numbers": ["+15555550101", "+15555550102"], "default_region": "ES" }
```

- `mode`: `OFF`, `ALL_CONTACTS` o `EXPLICIT_LIST`.
- `allowed_numbers`: **números permitidos**, lista de 0 a 1000 números E.164 (misma regla que `number` en
  `contact-sync`). Se guarda tal como llega en cualquier modo; solo cuenta en `EXPLICIT_LIST`.
- `default_region`: **región por defecto**, dos letras mayúsculas ASCII (código de país ISO 3166-1 alfa-2, p. ej.
  `ES`); no se comprueba contra la lista de países.
- En la petición, los demás campos se ignoran.

**Política por defecto**: la de un device sin ninguna política guardada: `{"mode": "OFF", "allowed_numbers": [],
"default_region": "ES"}`.

## Consulta (device)

- **FR-CALLPOLICY-001**: `GET /policies/{device}/call` con la identidad correcta responde `200 OK` con la política
  guardada del device.
- **FR-CALLPOLICY-002**: Si el device no tiene política guardada, la respuesta es `200 OK` con la política por
  defecto.
- **FR-CALLPOLICY-003**: Se rechaza con `401 Unauthorized` la consulta sin cabecera de huella, con una huella que no
  es la de ningún device, con la huella de otro device, a un `{device}` que no existe o a un device revocado. La
  respuesta es idéntica en los cinco casos e idéntica a la de `POST /telemetry/{device}` en los mismos casos.

## Cambio (panel)

- **FR-CALLPOLICY-004**: `PUT /policies/{device}/call` en el panel con una política válida, para un device dado de
  alta (con huella o revocado), la guarda como política del device, reemplazando la anterior, y responde `200 OK`
  con la política guardada.
- **FR-CALLPOLICY-005**: Una consulta del device posterior a un cambio aceptado devuelve exactamente la política
  guardada, con los números permitidos en el mismo orden.
- **FR-CALLPOLICY-006**: Un `{device}` que no existe recibe `404 Not Found` y no guarda nada ni crea ningún comando.
- **FR-CALLPOLICY-007**: Se rechaza con `400 Bad Request`, sin cambiar la política ni crear ningún comando, el cuerpo
  que no es JSON, no trae alguno de los tres campos, trae un `mode` distinto de los tres modos, un
  `allowed_numbers` que no es una lista, con más de 1000 elementos o con algún elemento que no es un texto E.164, o
  un `default_region` que no son dos letras mayúsculas ASCII (p. ej. `es`, `ESP`, `E1`).
- **FR-CALLPOLICY-008**: La cabecera de huella no se tiene en cuenta en el panel: con o sin ella, la respuesta es la
  misma.
- **FR-CALLPOLICY-009**: El cambio de la política de un device no cambia la de ningún otro.

## Aviso al device

- **FR-CALLPOLICY-010**: Un cambio aceptado cuya política difiere de la vigente (la guardada o, si no hay, la por
  defecto) crea para el device un comando `UPDATE_CALL_POLICY` en estado `pending`, salvo que ya tenga uno
  `UPDATE_CALL_POLICY` en `pending`; en ese caso no se crea otro.
- **FR-CALLPOLICY-011**: Un cambio aceptado igual a la política vigente responde `200 OK` y no crea ningún comando.
- **FR-CALLPOLICY-012**: El comando `UPDATE_CALL_POLICY` sigue las reglas de cualquier comando: con la conexión de
  comandos abierta se envía por ella en menos de 1 segundo y pasa a `sent` (FR-WS-008); sin ella queda en `pending`
  y se entrega al abrir la conexión (FR-WS-007) o en `GET /commands/{device}` (FR-COMMAND-010); se confirma con un
  ack por la conexión o por HTTP. El comando tiene los mismos cuatro campos que cualquier otro y no lleva la
  política: el device la obtiene con `GET /policies/{device}/call`.
- **FR-CALLPOLICY-013**: Cambios simultáneos para el mismo device dejan como mucho un comando `UPDATE_CALL_POLICY`
  en `pending`, y la política guardada es exactamente la de uno de ellos.
- **FR-CALLPOLICY-014**: Un comando `UPDATE_CALL_POLICY` no cuenta como pendiente para forzar actualización
  (FR-COMMAND-004 y FR-COMMAND-005 solo miran `REQUEST_LOCATION`), y uno `REQUEST_LOCATION` no cuenta para
  FR-CALLPOLICY-010.

## Supresión

- **FR-CALLPOLICY-015**: La supresión de un device borra también su política de llamadas, en la misma transacción
  que el resto de sus datos (amplía `FR-DELETE`); sus comandos `UPDATE_CALL_POLICY` se borran como los demás
  comandos.

## Listeners

- **FR-CALLPOLICY-016**: La política solo se cambia en el panel: `PUT /policies/{device}/call` en el device API
  recibe `404 Not Found` o `405 Method Not Allowed`, no devuelve ninguna política y no cambia nada. Desde #135,
  `GET /policies/{device}/call` existe también en el panel (FR-CALLPANEL-001).

## Errores del server

- **FR-CALLPOLICY-017**: Si la base de datos falla, las dos rutas responden `503 Service Unavailable`; un cambio que
  falla no deja la política cambiada sin su comando ni un comando sin la política cambiada.

## Documentación

- **FR-CALLPOLICY-018**: `server/README.md` documenta las dos rutas con su listener, el objeto política con sus
  campos, reglas y la política por defecto, el comando `UPDATE_CALL_POLICY` y cuándo se crea, y cada código de
  respuesta con su causa, con valores de ejemplo evidentes.

## Criterios de aceptación

1. Un device sin política guardada consulta la suya y recibe la política por defecto (`OFF`, sin números
   permitidos, región `ES`).
2. La persona del panel cambia la política a `EXPLICIT_LIST` con dos números: responde `200` con esa política, el
   device la recibe igual en su consulta y tiene un comando `UPDATE_CALL_POLICY`.
3. Con el device conectado, el comando le llega por la conexión de comandos en menos de 1 segundo; desconectado,
   queda en `pending` y le llega al conectarse o al consultar sus comandos.
4. Dos cambios seguidos sin que el device reciba el comando dejan un solo `UPDATE_CALL_POLICY` en `pending`; un
   cambio igual a la política vigente no crea ningún comando.
5. Un cuerpo con un modo desconocido, un número no E.164, más de 1000 números o una región inválida responde `400`
   y no cambia nada; un device inexistente responde `404`.
6. La consulta sin cabecera, con huella desconocida, con la de otro device, a un device inexistente o revocado
   responde `401` idéntico al de telemetría.
7. `PUT` recibe `404` o `405` en el device API, sin revelar ni cambiar la política.
8. La supresión de un device borra su política.
9. Forzar actualización sigue igual con un `UPDATE_CALL_POLICY` pendiente.
10. Los tests usan huellas, ids y números de ejemplo evidentes; el repo no contiene datos reales.
