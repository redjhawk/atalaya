# UC-ANTITHEFT-008: Avisar al device al activar, renovar o desactivar

Especificación: `docs/specifications/anti-theft-mode/functional.md` (sección «Aviso al device», #146). Equivalente a
UC-CALLPOLICY-002 para la política de llamadas.

## Actor

Persona del panel, con su sesión.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta y la persona del panel tiene sesión.

## Flujo principal

1. La persona del panel activa el modo antirrobo del device y el server crea la activación nueva con `201`
   (UC-ANTITHEFT-001).
2. En la misma operación, el server crea para el device un comando `ANTI_THEFT_CHANGED` en `pending`, salvo que ya tenga
   uno en `pending` (FR-ANTITHEFT-032).
3. La persona del panel renueva (`200`, UC-ANTITHEFT-002): el server crea otro `ANTI_THEFT_CHANGED` con la misma regla
   (FR-ANTITHEFT-033).
4. La persona del panel desactiva (`200`, UC-ANTITHEFT-003): el server crea otro `ANTI_THEFT_CHANGED` con la misma
   regla (FR-ANTITHEFT-034).
5. El comando no lleva el estado: tiene `id`, `type`, `status` y `created_at`, y el device lo consulta en
   `GET /anti-theft-status/{device}` (UC-ANTITHEFT-006, FR-ANTITHEFT-036).

## Flujos alternativos

- **A1. Ya hay uno `pending`**: no se crea otro; acciones simultáneas del mismo device dejan como mucho uno
  (FR-ANTITHEFT-032, FR-ANTITHEFT-037).
- **A2. Activar con una vigente** (`200`, FR-ANTITHEFT-002): no crea ningún comando (FR-ANTITHEFT-032).
- **A3. Otros comandos**: un `REQUEST_LOCATION` o un `UPDATE_CALL_POLICY` pendiente no impide crear el aviso, y el aviso
  no cuenta como pendiente para forzar actualización ni para el aviso de política de llamadas (FR-ANTITHEFT-038).
- **A4. Solo ese device**: el comando se crea únicamente para el device de la acción; la supresión del device lo borra
  (FR-ANTITHEFT-038, UC-ANTITHEFT-007).

## Flujos de error

- **E1. Petición rechazada** (`404`, `409`, `503`): no se crea ningún comando (FR-ANTITHEFT-035).
- **E2. Fallo de la base de datos**: `503`; no queda el evento sin su comando ni un comando sin su evento
  (FR-ANTITHEFT-037).

## Postcondiciones

- Cada activación nueva, renovación y desactivación aceptadas dejan un `ANTI_THEFT_CHANGED` en `pending` (o ya lo había).

## Requisitos cubiertos

FR-ANTITHEFT-032, FR-ANTITHEFT-033, FR-ANTITHEFT-034, FR-ANTITHEFT-036, FR-ANTITHEFT-037, FR-ANTITHEFT-038.
