# UC-COMMAND-002: El device consulta sus comandos

Especificación: `docs/specifications/command-queue/functional.md`.

## Actor

Device, a través del locator, identificado por la huella que reenvía el edge.

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- El device está dado de alta con una huella y no está revocado.

## Flujo principal

1. El device pide sus comandos: `GET /commands/{device}` en el device API, con su huella en la cabecera.
2. El server comprueba que la huella de la cabecera es exactamente la registrada para el `{device}` de
   la ruta.
3. El server toma todos los comandos del device en estado `pending` y, en la misma operación, los pasa
   a `sent`.
4. El server responde `200 OK` con `{"commands": [...]}`: esos comandos, cada uno con `status` `sent`,
   ordenados por `created_at` y, a igualdad, por `id`, ascendentes.

## Flujos alternativos

- **A1. Sin comandos pendientes** (paso 3): responde `200 OK` con `{"commands": []}`.
- **A2. Consulta repetida** (paso 3): los comandos ya entregados están en `sent` y no se vuelven a
  devolver. Si no hay pendientes nuevos, la respuesta es `{"commands": []}`.
- **A3. Consultas simultáneas** (paso 3): cada comando aparece como mucho en una de las respuestas.
- **A4. Comandos de otros devices** (paso 3): la respuesta contiene solo comandos del device de la
  ruta; los de otros devices no aparecen ni cambian.

## Flujos de error

- **E1. Identidad no válida** (paso 2): falta la cabecera de huella, la huella no es la de ningún
  device, es la de otro device, el `{device}` no existe o está revocado. Responde `401 Unauthorized`,
  idéntico en los cinco casos e idéntico al de `POST /telemetry/{device}`, y ningún comando cambia.
- **E2. Listener equivocado** (paso 1): la petición llega al panel. Responde `404 Not Found`, con o sin
  cabecera de huella, y ningún comando cambia.
- **E3. Fallo de la base de datos** (pasos 2 a 4): responde `503 Service Unavailable` y ningún comando
  queda marcado como `sent` sin haberse entregado en la respuesta.

## Postcondiciones

- Éxito: los comandos devueltos están en `sent`; el device no tiene comandos en `pending` que
  existieran al empezar la consulta. El último contacto del device no cambia.
- Error: ningún comando ha cambiado de estado.

## Requisitos cubiertos

FR-COMMAND-001, FR-COMMAND-002, FR-COMMAND-003, FR-COMMAND-010, FR-COMMAND-011, FR-COMMAND-012,
FR-COMMAND-013, FR-COMMAND-014, FR-COMMAND-021, FR-COMMAND-022, FR-COMMAND-023.
