# UC-ANTITHEFT-004: Expirar la activación al llegar el fin

Especificación: `docs/specifications/anti-theft-mode/functional.md`. Cambio sensible (adyacente al SOS): requiere revisión humana.

## Actor

Server, con su reloj. Nadie hace ninguna petición.

## Precondiciones

- El server está en marcha.
- Un device tiene una activación vigente cuyo `ends_at` aún no ha llegado.

## Flujo principal

1. Llega el `ends_at` sin que la activación se haya renovado ni desactivado.
2. Como mucho 1 minuto después, el server cierra la activación: `ended_at` igual a su `ends_at`, `end_reason`
   `EXPIRED`, y añade un evento `EXPIRED` de `server` con `at` igual a su `ends_at`.
3. Desde el `ends_at` ninguna respuesta la muestra como vigente: el panel devuelve `{"activation": null}`, el device
   ve `active` `false`, y renovar responde `409`.

## Flujos alternativos

- **A1. Renovada antes del fin**: la expiración no ocurre en el fin anterior; la activación sigue vigente hasta el
  nuevo `ends_at`.
- **A2. Server parado al llegar el fin**: al arrancar, la activación aparece expirada con `ended_at` y el `at` de su
  `EXPIRED` iguales a su `ends_at`, no a la hora del arranque.
- **A3. Desactivada antes del fin**: no se registra `EXPIRED`; una activación tiene como mucho un evento de cierre.
- **A4. Activar después**: crea una activación nueva con otro `id`; la expirada no cambia.
- **A5. Otro device**: la expiración no cambia lo que devuelven las rutas para otro device.
- **A6. Purga de la retención**: no borra activaciones ni eventos, por antiguos que sean.

## Flujos de error

- **E1. Falla el registro de la expiración** (paso 2): el server escribe en su salida de errores que falló y por qué,
  sigue atendiendo peticiones y lo reintenta como mucho 1 minuto después hasta registrarla; mientras tanto la
  activación no se muestra como vigente.

## Postcondiciones

- Éxito: la activación está cerrada con `EXPIRED` de `server` a la hora de su fin; ninguna activación sigue vigente
  más de 1 hora después de su última activación o renovación.

## Requisitos cubiertos

FR-ANTITHEFT-009, FR-ANTITHEFT-010, FR-ANTITHEFT-011, FR-ANTITHEFT-012, FR-ANTITHEFT-013, FR-ANTITHEFT-022,
FR-ANTITHEFT-025, FR-ANTITHEFT-029, FR-ANTITHEFT-031.
