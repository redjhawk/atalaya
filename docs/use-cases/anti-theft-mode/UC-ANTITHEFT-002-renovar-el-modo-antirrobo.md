# UC-ANTITHEFT-002: Renovar el modo antirrobo de un device

Especificación: `docs/specifications/anti-theft-mode/functional.md`. Cambio sensible (adyacente al SOS): requiere revisión humana.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta y tiene una activación vigente (UC-ANTITHEFT-001).

## Flujo principal

1. La persona pide `POST /anti-theft/{device}/renew` en el panel.
2. El server comprueba que el device existe y tiene una activación vigente.
3. El server mueve el `ends_at` a la hora de la petición más 1 hora (no al fin anterior más 1 hora) y añade un evento
   `RENEWED` de `panel` con esa hora.
4. El server responde `200 OK` con la activación.

## Flujos alternativos

- **A1. Renovaciones repetidas** (paso 3): no hay límite; cada una aceptada añade su `RENEWED` y mueve el fin de nuevo.
- **A2. Renovación antes del fin** (paso 3): evita la expiración en el fin anterior; la activación sigue vigente hasta
  el nuevo `ends_at`.
- **A3. Renovación y desactivación simultáneas** (pasos 2 y 3): el resultado es aplicar una y luego la otra; nunca hay
  un evento después del cierre.
- **A4. Cuerpo o cabecera de huella** (paso 1): se ignoran.

## Flujos de error

- **E1. Sin activación vigente** (paso 2): nunca activado, desactivado o con el fin ya pasado; `409 Conflict` con un
  texto que dice que no hay activación vigente; no crea ni cambia nada. Renovar no reabre una activación expirada.
- **E2. Device inexistente** (paso 2): `404 Not Found`; no crea nada.
- **E3. Listener equivocado** (paso 1): llega al device API; `404 Not Found` con o sin huella; no cambia nada.
- **E4. Fallo de la base de datos** (pasos 2 y 3): `503 Service Unavailable`; nunca un `ends_at` movido sin su
  `RENEWED`, ni al revés.

## Postcondiciones

- Éxito: la activación vigente acaba como mucho 1 hora después de esta renovación.
- Error: nada se ha creado ni cambiado.

## Requisitos cubiertos

FR-ANTITHEFT-004, FR-ANTITHEFT-005, FR-ANTITHEFT-006, FR-ANTITHEFT-012, FR-ANTITHEFT-021, FR-ANTITHEFT-023,
FR-ANTITHEFT-024, FR-ANTITHEFT-025, FR-ANTITHEFT-026.
