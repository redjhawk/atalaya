# UC-CALLPOLICY-004: Suprimir un device con agenda y política guardadas

Especificaciones: `docs/specifications/contact-sync/functional.md`, `docs/specifications/call-policy/functional.md`
y `docs/specifications/device-deletion/functional.md`. Amplía UC-DELETE-001.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El device cumple las condiciones de supresión de UC-DELETE-001.
- El device tiene una foto de la agenda, una política de llamadas y comandos `UPDATE_CALL_POLICY`.

## Flujo principal

1. La persona suprime el device como en UC-DELETE-001.
2. En la misma transacción que el resto de sus datos, el server borra la foto de la agenda, la política de llamadas y
   los comandos del device, incluidos los `UPDATE_CALL_POLICY`.
3. El server responde como en UC-DELETE-001.

## Flujos alternativos

- **A1. Device sin agenda ni política** (paso 2): no hay nada que borrar de ellas y la supresión sigue igual.
- **A2. Device dado de alta de nuevo** (UC-DELETE-005): empieza sin foto, con la política por defecto y sin comandos.

## Flujos de error

- Los de UC-DELETE-002: si la supresión se rechaza o falla, ni la foto ni la política ni los comandos cambian.

## Postcondiciones

- Éxito: no queda ninguna foto de la agenda ni política de llamadas del device.
- Error: nada ha cambiado.

## Requisitos cubiertos

FR-CONTACTS-011, FR-CALLPOLICY-015.
