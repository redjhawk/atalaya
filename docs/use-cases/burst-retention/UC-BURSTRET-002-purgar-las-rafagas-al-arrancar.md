# UC-BURSTRET-002 Purgar las ráfagas al arrancar

Especificación: `docs/specifications/burst-retention/functional.md`.

## Actor

- Principal: server.
- Beneficiario: persona del panel.

## Precondiciones

- El server estuvo parado y, mientras tanto, ráfagas de la base de datos superaron los 30 días.

## Flujo principal

1. Se arranca el server.
2. Antes de atender la primera petición en cualquiera de los dos listeners, el server hace la purga, que incluye las
   ráfagas (UC-BURSTRET-001).
3. La persona del panel envía `GET /anti-theft/{device}/bursts`.
4. El server responde sin las ráfagas con más de 30 días; las recientes siguen con sus archivos.

## Flujos alternativos

- **A1. Sin ráfagas antiguas**: la purga no borra nada y la consulta devuelve las mismas ráfagas.

## Flujos de error

- Ver UC-BURSTRET-004 (la purga del arranque falla).

## Postcondiciones

- Tras el arranque no queda ninguna ráfaga con más de 30 días.

## Requisitos cubiertos

FR-BURSTRET-004.
