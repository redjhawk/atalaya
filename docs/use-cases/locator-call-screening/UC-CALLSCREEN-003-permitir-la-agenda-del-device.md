# UC-CALLSCREEN-003: Permitir los números de la agenda del device

Especificación: `docs/specifications/locator-call-screening/functional.md`.

## Actor

Persona del device, que hace y recibe llamadas; el locator decide con la agenda del device.

## Precondiciones

- El locator tiene el rol de Android que filtra llamadas y el permiso de leer la agenda.
- La política guardada es `ALL_CONTACTS`, región `ES`.
- Un contacto tiene dos números: un móvil `+34600000001` y un fijo `+34910000001`.

## Flujo principal

1. Llama el fijo del contacto. El locator lee la agenda del device en ese momento y normaliza sus números.
2. El número coincide con un número de un contacto: es permitido y la llamada suena.
3. La persona llama al móvil del mismo contacto: se establece.
4. La persona añade un contacto nuevo; desde la siguiente llamada, sus números permiten llamadas, sin red ni ninguna
   acción más.
5. La persona borra un contacto; desde la siguiente llamada sus números dejan de permitir llamadas.

## Flujos alternativos

- **A1. Modo `EXPLICIT_LIST`** (paso 2): solo cuentan los números de `allowed_numbers`; un número de la agenda que no
  está en la lista no es permitido.
- **A2. Número de la agenda no normalizable** (paso 1): se ignora y no permite ninguna llamada.

## Flujos de error

- **E1. Sin permiso de leer la agenda** (paso 1): en `ALL_CONTACTS` ningún número de la agenda es permitido y se cortan y
  rechazan las llamadas como no permitidas; `EXPLICIT_LIST` y `OFF` funcionan igual (UC-CALLSCREEN-007).
- **E2. Falla la lectura de la agenda** (paso 1): una saliente de emergencia se establece igualmente
  (UC-CALLSCREEN-004); las demás llamadas se tratan como sin permiso de agenda.

## Postcondiciones

- Las decisiones reflejan la agenda del device en el momento de cada llamada.
- El locator no guarda ningún número ni nombre de la agenda.

## Requisitos cubiertos

FR-CALLSCREEN-005, FR-CALLSCREEN-006, FR-CALLSCREEN-007, FR-CALLSCREEN-012.
