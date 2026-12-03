# UC-LIVEMAP-001: Ver avanzar el recorrido de hoy

Especificación: `docs/specifications/live-map/functional.md`.

## Actores

- Persona del panel, en un navegador, tras el login interactivo del edge.
- Device, a través del locator: envía fixes por el device API (UC-TELEMETRY-001).

## Precondiciones

- La persona del panel tiene abierto el mapa de un device dado de alta, con hoy seleccionado
  (UC-MAP-001), y la pestaña visible.
- El device ha enviado hoy fixes de ejemplo; la página muestra la traza de hoy y la última posición.

## Flujo principal

1. 30 s después de terminar la carga del día, sin que la persona del panel pulse nada, la página hace
   una consulta periódica de los fixes de hoy con `ts` mayor que el de la última posición mostrada,
   hasta el fin de hoy, sin mostrar el indicador de carga (FR-LIVEMAP-001, FR-LIVEMAP-002,
   FR-LIVEMAP-006).
2. El device envía por el device API un fix de ejemplo nuevo de hoy, con `ts` posterior a la última
   posición mostrada y en otro punto ficticio.
3. En la siguiente consulta periódica, 30 s después de terminar la anterior, el server devuelve solo
   ese fix (FR-LIVEMAP-001, FR-LIVEMAP-002).
4. La página añade el fix a la traza de hoy sin quitar los que ya mostraba. La última posición pasa al
   fix con el `ts` más alto: el marcador, el círculo de radio `acc`, la hora local y el `acc` se
   actualizan, y el mapa queda encuadrado como al cargar el día (FR-LIVEMAP-003).
5. La página sigue haciendo una consulta periódica cada 30 s mientras hoy siga seleccionado y la
   pestaña visible, y nunca tiene dos en curso a la vez (FR-LIVEMAP-001, FR-LIVEMAP-012).

## Flujos alternativos

- **A1. Sin fixes nuevos** (paso 3): la consulta no trae fixes. La página no cambia la traza, la última
  posición ni el encuadre que la persona del panel haya dejado (FR-LIVEMAP-004).
- **A2. Hoy sin fixes** (precondiciones): la página muestra el mensaje de que no hay fixes hoy. Cada
  consulta periódica pide los fixes de todo el día (`from` es el inicio de hoy). Cuando llega el primer
  fix del día, el mensaje desaparece y se ven el marcador, el círculo, la hora, el `acc` y la traza
  (FR-LIVEMAP-002, FR-LIVEMAP-003, FR-LIVEMAP-005).
- **A3. La carga del día había fallado** (precondiciones): la página muestra el mensaje de error de
  carga y cada consulta periódica pide los fixes de todo el día. Si la consulta trae fixes, el error
  desaparece y se ven la traza y la última posición; si responde sin fixes, el error se sustituye por
  el mensaje de que no hay fixes hoy (FR-LIVEMAP-002, FR-LIVEMAP-005).
- **A4. «Actualizar ahora» en curso** (pasos 1 a 5): la persona del panel ha pulsado «Actualizar
  ahora» y la página espera el fix nuevo (UC-REFRESH-002). La espera, sus comprobaciones y su
  indicador funcionan igual que sin consulta periódica; la consulta periódica no cambia el indicador
  (FR-LIVEMAP-013).
- **A5. Fix recibido tarde** (paso 2): el server recibe un fix con `ts` anterior al de la última
  posición mostrada. La consulta periódica no lo pide; aparece al volver a cargar el día.

## Flujos de error

- **E1. Falla la consulta** (paso 3): el server responde con error o falla la red. La página no borra
  ni cambia lo que muestra y no muestra ningún mensaje. La siguiente consulta, 30 s después, vuelve a
  pedir desde la misma última posición mostrada y, si el server ya responde, muestra los fixes nuevos
  (FR-LIVEMAP-007).

## Postcondiciones

- La página muestra la traza de hoy con los fixes recibidos y la última posición en el fix más
  reciente, sin haber recargado la página.
- Tras una consulta fallida, la página muestra lo mismo que antes y la consulta periódica continúa.
- Ningún dato del server cambia.

## Requisitos cubiertos

FR-LIVEMAP-001, FR-LIVEMAP-002, FR-LIVEMAP-003, FR-LIVEMAP-004, FR-LIVEMAP-005, FR-LIVEMAP-006,
FR-LIVEMAP-007, FR-LIVEMAP-012, FR-LIVEMAP-013.
