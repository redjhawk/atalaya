# UC-CALLSCREEN-008: No dejar registro de llamadas

Especificación: `docs/specifications/locator-call-screening/functional.md`.

## Actor

Persona del device (que no es vigilada por registro de llamadas); quien revisa el locator.

## Precondiciones

- El locator ha decidido llamadas salientes y entrantes, permitidas, cortadas y rechazadas.

## Flujo principal

1. Tras decidir las llamadas, se inspecciona el almacenamiento privado del locator: como dato de llamadas solo contiene
   la política guardada y, mientras dura la ventana de devolución de emergencia, la hora a la que termina
   (UC-CALLSCREEN-012), única excepción.
2. No hay número, hora, dirección ni decisión de ninguna llamada o intento, ni ningún número de la agenda.
3. El servidor de pruebas no recibe ningún dato de una llamada ni ningún número de la agenda; el locator no los envía a
   ningún otro destino.
4. Los logs del locator no contienen ningún número de teléfono ni nombre de contacto.

## Flujos alternativos

- **A1. Llamada cortada, rechazada o de emergencia** (paso 2): tampoco deja rastro.

## Flujos de error

- **E1. Falla la decisión de una llamada** (paso 4): el log no incluye números ni nombres.

## Postcondiciones

- Del uso de la política no queda ningún registro de llamadas ni de intentos.

## Requisitos cubiertos

FR-CALLSCREEN-018, FR-CALLSCREEN-019, FR-CALLSCREEN-020.
