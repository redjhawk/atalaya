# UC-COMMAND-001: Forzar actualización desde el panel

Especificación: `docs/specifications/command-queue/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona pide forzar la actualización del device: `POST /locations/{device}/refresh` en el panel.
2. El server comprueba que el device existe.
3. El server comprueba que el device no tiene ningún comando `REQUEST_LOCATION` en estado `pending`.
4. El server crea un comando `REQUEST_LOCATION` en estado `pending`, con un `id` nuevo y el
   `created_at` de su reloj.
5. El server responde `201 Created` con el comando (`id`, `type`, `status`, `created_at`).

## Flujos alternativos

- **A1. Ya hay un comando pendiente** (paso 3): el device tiene un comando `REQUEST_LOCATION` en
  `pending`. El server no crea otro y responde `200 OK` con ese comando, sin cambios.
- **A2. El comando anterior ya se entregó** (paso 3): los comandos del device están en `sent`, `ok` o
  `error`; no cuentan como pendientes. El flujo sigue en el paso 4 y el comando nuevo tiene otro `id`.
- **A3. Peticiones simultáneas** (pasos 3 y 4): varias peticiones para el mismo device dejan como mucho
  un comando `pending`; todas las respuestas devuelven ese mismo `id`.
- **A4. Cuerpo o cabecera de huella** (paso 1): el cuerpo de la petición, si lo hay, se ignora, y la
  cabecera de huella no se tiene en cuenta: la respuesta es la misma con o sin ellos.

## Flujos de error

- **E1. Device inexistente** (paso 2): responde `404 Not Found` y no crea nada.
- **E2. Listener equivocado** (paso 1): la petición llega al device API. Responde `404 Not Found` y no
  crea nada.
- **E3. Fallo de la base de datos** (pasos 2 a 4): responde `503 Service Unavailable` y no crea nada.

## Postcondiciones

- Éxito: el device tiene exactamente un comando `REQUEST_LOCATION` en estado `pending`, el devuelto
  en la respuesta.
- Error: ningún comando se ha creado ni ha cambiado.

## Requisitos cubiertos

FR-COMMAND-004, FR-COMMAND-005, FR-COMMAND-006, FR-COMMAND-007, FR-COMMAND-008, FR-COMMAND-009,
FR-COMMAND-020, FR-COMMAND-022.
