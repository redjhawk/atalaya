# UC-CALLSCREEN-012: Conservar la ventana de devolución de emergencia tras reiniciar

Especificación: `docs/specifications/locator-call-screening/functional.md`. **Toca emergencias: requiere revisión
humana.**

## Actor

Persona del device; los servicios de emergencia; quien revisa el locator.

## Precondiciones

- La persona ha marcado un número de emergencia y la ventana de devolución de emergencia está abierta
  (UC-CALLSCREEN-004).
- El locator tiene el rol de Android que filtra llamadas y una política con la restricción activa.

## Flujo principal

1. El locator se reinicia, o muere el proceso, o se reinicia el device, antes de que pasen 2 horas desde que se marcó.
2. Al volver a arrancar, el locator recupera la hora a la que termina la ventana.
3. Una entrante de un número no permitido, también con número oculto, no se rechaza hasta esa hora.
4. Pasada esa hora, las entrantes se deciden con la política guardada y la hora guardada se borra.

## Flujos alternativos

- **A1. Ya han pasado 2 horas al volver a arrancar** (paso 2): no hay ventana; las entrantes se deciden con la
  política guardada y el locator borra la hora vencida la primera vez que la encuentra.
- **A2. Otra llamada de emergencia tras reiniciar, dentro de la ventana** (paso 3): la ventana se reinicia desde ese
  momento (FR-CALLSCREEN-031) y la hora guardada se sustituye.

## Flujos de error

- Ninguno específico: sin hora guardada no hay ventana.

## Postcondiciones

- Lo único que el locator guarda de la ventana es la hora a la que termina: ni número, ni sentido, ni hora de la
  llamada, ni ningún otro dato.
- Esa hora no se envía al server ni a ningún otro destino, no aparece en los logs y no queda guardada una vez
  terminada la ventana.

## Requisitos cubiertos

FR-CALLSCREEN-032, FR-CALLSCREEN-018.
