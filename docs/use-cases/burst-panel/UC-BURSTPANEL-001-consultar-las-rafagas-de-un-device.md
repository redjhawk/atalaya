# UC-BURSTPANEL-001: Consultar las ráfagas de un device

Especificación: `docs/specifications/burst-panel/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device existe. Puede tener ráfagas registradas (UC-BURST-001) con todos, algunos o ninguno de sus archivos.

## Flujo principal

1. La persona del panel (o la página de capturas, UC-BURSTPANEL-004) envía `GET /anti-theft/{device}/bursts` en el
   panel.
2. El server comprueba que el device existe. La cabecera de huella no se tiene en cuenta.
3. El server lista todas las ráfagas registradas de ese device, tenga archivos o no, esté o no activo el modo
   antirrobo.
4. El server las ordena de la más reciente a la más antigua por `ts`, luego por `received_at` descendente y luego por
   `id` descendente.
5. El server responde `200 OK` con `{"bursts": [...]}`, con `Cache-Control: no-store`. Cada ráfaga lleva `id`, `ts`,
   `received_at`, `fix` (`lat`, `lon`, `acc`, `ts`, `prov`) y `files` (los recibidos, en el orden `front_photo`,
   `back_photo`, `audio`).

## Flujos alternativos

- **A1. Sin ráfagas** (paso 3): responde `200` con `{"bursts": []}`.
- **A2. Ráfaga sin archivos** (paso 3): aparece con `files` vacío.
- **A3. Ráfagas de otro device** (paso 3): no aparecen, aunque tengan el mismo `id`.
- **A4. Device revocado** (paso 2): se consulta igual que uno con huella.
- **A5. Novedades**: una ráfaga registrada o un archivo recibido después aparece en la siguiente consulta.

## Flujos de error

- **E1. Device inexistente** (paso 2): `404 Not Found`.
- **E2. Fallo de la base de datos** (pasos 2 a 5): `503 Service Unavailable`.

## Postcondiciones

- Nada cambia en el server.

## Requisitos cubiertos

FR-BURSTPANEL-001, FR-BURSTPANEL-002, FR-BURSTPANEL-003, FR-BURSTPANEL-004, FR-BURSTPANEL-005, FR-BURSTPANEL-007,
FR-BURSTPANEL-009, FR-BURSTPANEL-010.
