# UC-CALLSCREEN-005: Arrancar con la política guardada y pedir la del server

Especificación: `docs/specifications/locator-call-screening/functional.md`.

## Actor

Locator; la persona del device ve el resultado en sus llamadas.

## Precondiciones

- El servicio de ubicación arranca (con el device, tras morir el proceso o desde un shell root).
- Puede haber una política guardada de una respuesta `200` anterior.

## Flujo principal

1. El servicio arranca y el locator decide las llamadas con la política guardada desde el primer momento, sin esperar a
   la red.
2. El locator pide su política con `GET /policies/{device}/call`.
3. El server responde `200` con una política con la forma de `FR-CALLPOLICY`.
4. El locator la guarda en su almacenamiento privado. Las llamadas que empiezan después se deciden con la nueva; una
   llamada en curso no se corta por el cambio.

## Flujos alternativos

- **A1. Sin política guardada** (paso 1): cuenta la política por defecto (`OFF`, sin números, región `ES`).
- **A2. Reinicio del locator o del device** (paso 1): la política guardada se conserva y se aplica sin red.

## Flujos de error

- **E1. Sin red, device sin alta o respuesta distinta de `200`** (paso 2): sigue con la política guardada, sin mensaje
  para la persona.
- **E2. Respuesta `200` con cuerpo que no tiene la forma de `FR-CALLPOLICY`** (paso 3): no cambia la política guardada
  y cuenta como fallo de la petición.
- **E3. Fichero de política ilegible** (paso 1): cuenta como `OFF`.

## Postcondiciones

- La política guardada solo cambia con una respuesta `200` válida del server.

## Requisitos cubiertos

FR-CALLSCREEN-013, FR-CALLSCREEN-016, FR-CALLSCREEN-017.
