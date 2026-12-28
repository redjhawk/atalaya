# UC-ATTRACK-003: Renovar la activación sin cortar la petición

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146).

## Actor

Persona del panel (renueva). Locator.

## Precondiciones

- El locator está en rastreo de alta frecuencia con una activación conocida y su `ends_at`.

## Flujo principal

1. La persona del panel renueva el modo antirrobo (UC-ANTITHEFT-002). El server crea `ANTI_THEFT_CHANGED`.
2. El locator recibe el aviso, consulta el estado y obtiene `active` `true` con un `ends_at` posterior (FR-ATTRACK-025).
3. El locator guarda el nuevo `ends_at` y responde con el ack `ok`.
4. El locator sigue en rastreo de alta frecuencia hasta el nuevo `ends_at`: no termina la petición ni abre otra y no
   pierde ningún punto (FR-ATTRACK-004).

## Flujos alternativos

- **A1. Mismo `ends_at`**: obtenerlo otra vez tampoco interrumpe la petición (FR-ATTRACK-004).
- **A2. Renovación ya vencida**: si el estado obtenido tiene un `ends_at` igual o anterior al reloj, sale de alta
  frecuencia (FR-ATTRACK-005, UC-ATTRACK-004).

## Flujos de error

- **E1. La consulta falla**: sigue UC-ATTRACK-005; el modo no cambia y se mantiene el `ends_at` conocido.

## Postcondiciones

- Una única petición de alta frecuencia activa, la misma de antes.
- La salida queda aplazada al nuevo `ends_at`.

## Requisitos cubiertos

FR-ATTRACK-004, FR-ATTRACK-005, FR-ATTRACK-025, FR-ATTRACK-026.
