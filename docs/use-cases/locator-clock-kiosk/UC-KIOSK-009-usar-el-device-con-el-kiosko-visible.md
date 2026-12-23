# UC-KIOSK-009: Usar el device con el kiosko visible

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Persona del device.

## Precondiciones

- El kiosko está visible (estado `LOCKED`).

## Flujo principal

1. La persona hace una llamada de emergencia o usa el SOS de emergencia de Android: funcionan igual.
2. Suena la alarma del reloj: la persona la para desde su propia pantalla. Al terminar con el estado `LOCKED`, el
   kiosko vuelve a verse.
3. Hay audio o vídeo en curso: sigue sonando. Los botones de volumen y de encendido funcionan.
4. Entra una llamada: se ve su pantalla; al terminar con `LOCKED`, el kiosko vuelve.
5. Con la pantalla apagada, entrar en el kiosko no la enciende; al encenderla se ve la pantalla de bloqueo de Android y,
   tras desbloquearla, el kiosko.
6. El rastreo continuo, los fixes one-shot, la cola offline y la conexión de comandos siguen funcionando igual.

## Flujos alternativos

- **A1. Salir con Inicio** : el kiosko vuelve en la siguiente reaplicación (FR-KIOSK-012).

## Flujos de error

- Ninguno.

## Postcondiciones

- El kiosko no cambia la pantalla de bloqueo ni apaga o enciende la pantalla.

## Requisitos cubiertos

FR-KIOSK-027, FR-KIOSK-028, FR-KIOSK-029, FR-KIOSK-012.
