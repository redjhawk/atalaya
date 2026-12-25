# UC-BURST-003: Rechazar una identidad no válida

Especificación: `docs/specifications/burst-intake/functional.md`.

## Actor

Cliente del device API sin una identidad de device válida (un device sin alta, con huella ajena o revocado).

## Precondiciones

- El server está en marcha con sus dos listeners.
- Existe al menos un device dado de alta con una huella de ejemplo.

## Flujo principal

1. El cliente envía `POST /bursts/{device}` o `PUT /bursts/{device}/{burst}/{file}` en el device API.
2. El server comprueba la identidad antes que cualquier otra cosa: la huella de la cabecera corresponde al `{device}`
   de la ruta y no está revocada.
3. El server responde `401 Unauthorized`, sin registrar ninguna ráfaga ni ningún archivo.

## Flujos alternativos

- **A1. Cuerpo, `{burst}`, `{file}` o `Content-Type` inválidos** (paso 2): la identidad se comprueba antes, así que
  la respuesta sigue siendo `401` y no `400`, `404`, `413` ni `415`.

## Casos de rechazo

Sin cabecera de huella, huella que no es la de ningún device, huella de otro device, `{device}` inexistente y device
revocado. La respuesta es idéntica en los cinco casos e idéntica a la de `POST /telemetry/{device}` en los mismos
casos. Una ráfaga rechazada por identidad no queda registrada: una subida posterior de un archivo a ella da `404`.

## Postcondiciones

- No existe ninguna ráfaga ni archivo nuevos, y el último contacto de todos los devices queda igual.

## Requisitos cubiertos

FR-BURST-001, FR-BURST-002.
