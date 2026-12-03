# UC-LOWBATT-004: Arrancar el servicio con batería baja

Especificación: `docs/specifications/locator-low-battery/functional.md` (issue #85).

## Actor

Locator. Lo arranca la orden del shell root, el arranque del device o la reanudación tras morir el proceso
(UC-FGSERVICE-001, UC-FGSERVICE-002, UC-FGSERVICE-004). Android informa del nivel de batería y de la carga; la persona
del device ve la notificación del servicio.

## Precondiciones

- El locator está instalado con sus permisos (UC-FGSERVICE-006).
- El device está sin cargar, con la batería en 10 %.

## Flujo principal

1. El device se reinicia y el servicio de ubicación arranca (UC-TRACKING-005).
2. El rastreo empieza en rastreo normal y el locator lee en ese momento el nivel de batería y la carga
   (FR-LOWBATT-004).
3. Con menos de 15 % y sin cargar, el rastreo pasa a rastreo reducido (FR-LOWBATT-001, FR-LOWBATT-004).
4. La notificación del servicio dice «Rastreo reducido: batería baja» (FR-LOWBATT-016).
5. El rastreo sigue como en UC-LOWBATT-003 si el device está quieto o como en UC-LOWBATT-001, desde el paso 6, si está
   en movimiento.

## Flujos alternativos

- **A1. Arranque en el hueco**: el device arranca con 17 % sin cargar. El rastreo arranca en rastreo normal con
  «Rastreo activo» y sigue así hasta bajar de 15 % (FR-LOWBATT-003, FR-LOWBATT-004).
- **A2. Arranque cargando**: el device arranca con 10 % y cargando. El rastreo arranca en rastreo normal
  (FR-LOWBATT-001, FR-LOWBATT-004).
- **A3. Reanudación tras morir el proceso**: Android reinicia el servicio en rastreo reducido; el locator vuelve a
  aplicar los pasos 2 a 5 con la batería actual, sin recordar el modo anterior (FR-LOWBATT-004).

## Flujos de error

- **E1. No se puede leer la batería**: el rastreo arranca y sigue en rastreo normal con «Rastreo activo»
  (FR-LOWBATT-006).

## Postcondiciones

- El modo del rastreo tras arrancar depende solo del nivel de batería y de la carga en ese momento.

## Requisitos cubiertos

FR-LOWBATT-001, FR-LOWBATT-003, FR-LOWBATT-004, FR-LOWBATT-006, FR-LOWBATT-016.
