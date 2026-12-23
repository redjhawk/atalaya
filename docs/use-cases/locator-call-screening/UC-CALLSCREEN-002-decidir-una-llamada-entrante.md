# UC-CALLSCREEN-002: Decidir una llamada entrante

Especificación: `docs/specifications/locator-call-screening/functional.md`.

## Actor

Persona del device, que recibe la llamada; el locator decide.

## Precondiciones

- El locator tiene el rol de Android que filtra llamadas.
- La política guardada tiene la restricción activa, p. ej. `EXPLICIT_LIST` con `+34600000001`, región `ES`.
- El device puede estar sin red.

## Flujo principal

1. Llega una llamada de `+34600000001`.
2. El locator normaliza el número y comprueba que es permitido (no hay llamada de emergencia reciente que lo exima,
   UC-CALLSCREEN-004).
3. La llamada suena como sin política.
4. Llega una llamada de `+34600000002`: no es permitido; el locator la rechaza sin que el device suene, vibre ni muestre
   la pantalla de llamada.

## Flujos alternativos

- **A1. Política `OFF` o ausente** (paso 2): toda llamada entrante suena.
- **A2. Número oculto** (paso 1): llamada sin número de llamante (oculto, privado, desconocido o restringido); con la
  restricción activa se rechaza como en el paso 4.
- **A3. Kiosko visible** (paso 3): una llamada permitida muestra su pantalla de llamada también con el kiosko visible.

## Flujos de error

- **E1. Número sin número normalizado** (paso 2): con la restricción activa se rechaza como no permitido.
- **E2. Sin red** (paso 2): no cambia nada; la decisión no usa red.

## Postcondiciones

- La llamada permitida suena; la no permitida y la oculta no han sonado.
- No queda ningún dato de la llamada en el locator.

## Requisitos cubiertos

FR-CALLSCREEN-001, FR-CALLSCREEN-003, FR-CALLSCREEN-004, FR-CALLSCREEN-008, FR-CALLSCREEN-009, FR-CALLSCREEN-023.
