# UC-TRACKING-005: Rastreo siempre activo, también tras reiniciar el device

Especificación: `docs/specifications/locator-tracking/functional.md`. Decisión: ADR 0006.

## Actor

Locator y Android, sin intervención de nadie. La persona del device ve la notificación; el operador reinicia el
device o arranca el servicio desde un shell root.

## Precondiciones

- El locator tiene permiso de ubicación y de notificaciones.
- El servicio de ubicación no está funcionando (device apagado, proceso muerto o servicio sin arrancar).

## Flujo principal

1. La persona reinicia el device y no abre el locator.
2. Al terminar el arranque, el servicio de ubicación se inicia solo (FR-FGSERVICE-004).
3. El rastreo empieza en movimiento, sin ninguna otra orden, y pide ubicación como en UC-TRACKING-001, paso 2
   (FR-TRACKING-002, FR-TRACKING-004).
4. La notificación del servicio dice «Rastreo activo» (FR-TRACKING-024).
5. La persona camina y aparecen puntos nuevos en la traza del día del mapa (FR-TRACKING-002).
6. Ni la notificación, ni la pantalla de estado, ni ninguna orden del shell, intent o comando del server, ni ningún
   ajuste ofrece una forma de apagar o pausar el rastreo (FR-TRACKING-001).

## Flujos alternativos

- **A1. Arranque desde un shell root**: en el paso 1 el operador arranca el servicio con la orden del shell; el
  rastreo empieza igual en movimiento y la orden pide además su fix one-shot (FR-TRACKING-002, UC-TRACKING-006).
- **A2. Android mata el proceso**: el servicio se reanuda solo (FR-FGSERVICE-017) y el rastreo vuelve a empezar en
  movimiento; los puntos pendientes siguen en la cola (FR-TRACKING-002, FR-TRACKING-013).
- **A3. La persona descarta la notificación**: vuelve con el texto «Rastreo activo» y el rastreo no se interrumpe
  (FR-TRACKING-024).

## Flujos de error

- **E1. Sin permiso de ubicación o de notificaciones**: el servicio no queda funcionando (FR-FGSERVICE-018,
  FR-FGSERVICE-019); no hay rastreo ni ninguna petición de ubicación del rastreo (FR-TRACKING-003).

## Postcondiciones

- Mientras el servicio funciona con permisos, el rastreo está activo y no hay forma de apagarlo.

## Requisitos cubiertos

FR-TRACKING-001, FR-TRACKING-002, FR-TRACKING-003, FR-TRACKING-004, FR-TRACKING-013, FR-TRACKING-024.
