# UC-CALLSCREEN-007: Funcionar sin el rol o sin el permiso de agenda

Especificación: `docs/specifications/locator-call-screening/functional.md`.

## Actor

Operador, que concede el rol y el permiso; la persona del device ve las llamadas.

## Precondiciones

- La política guardada tiene la restricción activa.
- Al locator le falta el rol de Android que filtra llamadas, el permiso de leer la agenda, o ambos.

## Flujo principal

1. Sin el rol: llega y se hace una llamada. El locator no corta ni rechaza ninguna llamada; el resto de funciones
   siguen igual.
2. Sin el permiso de leer la agenda, en `ALL_CONTACTS`: ningún número de la agenda es permitido; las llamadas se cortan
   y rechazan como no permitidas.
3. El operador concede el rol o el permiso con el servicio de ubicación ya en marcha.
4. La siguiente llamada se decide con ellos, sin reiniciar el servicio.

## Flujos alternativos

- **A1. Sin permiso de agenda en `EXPLICIT_LIST` u `OFF`** (paso 2): funcionan igual que con el permiso.

## Flujos de error

- **E1. `UPDATE_CALL_POLICY` con restricción activa y sin rol**: ack `error` (UC-CALLSCREEN-006).

## Postcondiciones

- Sin rol no se corta ninguna llamada; el rastreo, los fixes, la cola offline, la conexión de comandos y el kiosko
  siguen funcionando.

## Requisitos cubiertos

FR-CALLSCREEN-021, FR-CALLSCREEN-022, FR-CALLSCREEN-023.
