# Foto de la agenda

Origen: issue #131 (padre #118). Alcance fijado por la enmienda de `SCOPE.md` con la decisión del propietario del
2026-12-06 (PR #177): la agenda se sincroniza con solo nombres y números E.164, y no se guarda ningún registro de
llamadas ni de intentos. Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`. La usa la política
de llamadas (`docs/specifications/call-policy/functional.md`) en el modo `ALL_CONTACTS`.

## Propósito

El device envía al server la **foto de la agenda**: la lista completa de sus contactos, cada uno con un nombre y un
número E.164. Cada envío reemplaza entera la foto anterior de ese device. El server no guarda nada más de la agenda.

## Actores

- **Device** (a través del locator): envía la foto de la agenda por el device API, identificado por su huella.

## Alcance

- `POST /contacts/{device}/sync` en el device API: reemplaza la foto de la agenda del device.
- Borrado de la foto de la agenda en la supresión del device.
- Documentación de la ruta en `server/README.md`.

## Exclusiones

- Cómo lee el locator la agenda, cuándo la envía y cómo normaliza los números a E.164 (con la región por defecto de
  la política de llamadas): es del cambio del locator.
- Consultar, mostrar o editar la foto de la agenda desde el panel o desde el device. Desde #135 el panel la consulta
  y la muestra, con la hora de la última sincronización, para elegir números permitidos
  (`docs/specifications/call-policy-panel/functional.md`, `FR-CALLPANEL`); editarla sigue excluido.
- Cualquier otro dato de un contacto (correo, foto, dirección, notas, grupos, varios números en un objeto): no se
  recibe ni se guarda.
- Registro de llamadas o de intentos de llamada: no existe (FR-CONTACTS-014).
- Historial de fotos anteriores: solo existe la última.
- Último contacto: un envío de la foto no lo cambia.

## Petición

Cuerpo JSON:

```json
{ "contacts": [ { "name": "Ana Ejemplo", "number": "+15555550101" }, { "name": "Luis Ejemplo", "number": "+15555550102" } ] }
```

- `contacts`: lista JSON, de 0 a 5000 elementos.
- `name`: texto no vacío de como mucho 100 caracteres, que no es solo espacios.
- `number`: número E.164: `+` seguido de 2 a 15 dígitos, el primero distinto de `0`, sin espacios ni otros signos
  (p. ej. `+15555550101`; no valen `15555550101`, `+1 555 555 0101`, `+0123`, `112`).
- Los demás campos del cuerpo y de cada contacto se ignoran y no se guardan.
- Se aceptan contactos repetidos (mismo nombre o mismo número); se guardan tal como llegan.

## Identidad del device

- **FR-CONTACTS-001**: Se rechaza con `401 Unauthorized` la petición a `POST /contacts/{device}/sync` sin cabecera de
  huella, con una huella que no es la de ningún device, con la huella de otro device, a un `{device}` que no existe o
  a un device revocado. La respuesta es idéntica en los cinco casos e idéntica a la de `POST /telemetry/{device}` en
  los mismos casos.
- **FR-CONTACTS-002**: La identidad se comprueba antes que el cuerpo: una petición que no supera la comprobación
  recibe `401` aunque su cuerpo sea inválido.

## Reemplazo de la foto

- **FR-CONTACTS-003**: Una petición con la identidad correcta y un cuerpo válido reemplaza la foto de la agenda del
  device por la lista recibida y responde `200 OK` con `{"contacts": N}`, donde `N` es el número de contactos
  guardados.
- **FR-CONTACTS-004**: Tras un envío aceptado, la foto del device contiene exactamente los contactos de ese envío,
  con su nombre y su número tal como llegaron: ninguno de un envío anterior sigue guardado.
- **FR-CONTACTS-005**: Un envío con `"contacts": []` deja la foto del device vacía y responde `200 OK` con
  `{"contacts": 0}`.
- **FR-CONTACTS-006**: El reemplazo es completo o no ocurre: si la petición se rechaza o falla, la foto anterior
  sigue entera.
- **FR-CONTACTS-007**: Un envío solo cambia la foto del device de la ruta; la de cualquier otro device no cambia.
- **FR-CONTACTS-008**: Envíos simultáneos del mismo device dejan como foto exactamente la lista de uno de ellos,
  nunca una mezcla.

## Cuerpo inválido

- **FR-CONTACTS-009**: Se rechaza con `400 Bad Request`, sin cambiar la foto, la petición con la identidad correcta
  cuyo cuerpo no es JSON, no trae `contacts`, trae `contacts` que no es una lista o con más de 5000 elementos, o
  trae algún contacto que no es un objeto, sin `name` o `number`, con un `name` que no es texto, vacío, solo
  espacios o de más de 100 caracteres, o con un `number` que no es texto o no es E.164.
- **FR-CONTACTS-010**: Un solo contacto inválido rechaza el envío entero: no se guarda ninguno.

## Supresión

- **FR-CONTACTS-011**: La supresión de un device borra también su foto de la agenda, en la misma transacción que el
  resto de sus datos (amplía `FR-DELETE`).

## Listeners

- **FR-CONTACTS-012**: `POST /contacts/{device}/sync` solo existe en el device API: en el panel recibe
  `404 Not Found`, con o sin cabecera de huella, y no cambia ninguna foto.

## Errores del server

- **FR-CONTACTS-013**: Si la base de datos falla, la ruta responde `503 Service Unavailable` y la foto anterior
  sigue entera.

## Sin registro de llamadas

- **FR-CONTACTS-014**: El server no guarda ningún registro de llamadas ni de intentos de llamada: ninguna ruta de
  ningún listener los recibe y la base de datos no tiene ninguna tabla para ellos.

## Documentación

- **FR-CONTACTS-015**: `server/README.md` documenta `POST /contacts/{device}/sync` (listener, identidad, cuerpo y
  sus reglas, que reemplaza la foto entera, respuesta y cada código de error con su causa) y que el server no
  guarda registros de llamadas, con valores de ejemplo evidentes.

## Criterios de aceptación

1. Con la huella registrada, un envío con dos contactos responde `200` con `{"contacts": 2}` y la foto tiene esos
   dos contactos; un envío siguiente con un contacto distinto responde `{"contacts": 1}` y la foto tiene solo ese.
2. Un envío con `"contacts": []` deja la foto vacía.
3. Un envío con un número que no es E.164, un nombre vacío o más de 5000 contactos responde `400` y la foto
   anterior no cambia.
4. Sin cabecera, con huella desconocida, con la de otro device, a un device inexistente o revocado: `401` idéntico
   al de telemetría, y ninguna foto cambia.
5. Un envío de un device no cambia la foto de otro device.
6. Campos adicionales de un contacto no se guardan.
7. La supresión de un device borra su foto.
8. La ruta recibe `404` en el panel.
9. La base de datos no tiene ninguna tabla de llamadas ni de intentos de llamada.
10. Los tests usan huellas, ids, nombres y números de ejemplo evidentes; el repo no contiene datos reales.
