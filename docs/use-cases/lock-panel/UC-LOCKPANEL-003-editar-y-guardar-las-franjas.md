# UC-LOCKPANEL-003: Editar y guardar las franjas

Especificación: `docs/specifications/lock-panel/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La página de bloqueo de un device que existe está abierta y las franjas se cargaron (UC-LOCKPANEL-001).

## Flujo principal

1. La persona edita la lista: marca o desmarca días, cambia inicio y fin, marca la franja habilitada o deshabilitada,
   pulsa «Añadir franja» (al final, habilitada, sin días) o «Quitar» en una franja. Nada se guarda todavía.
2. Pulsa «Guardar franjas».
3. Mientras se guarda, «Guardar franjas» no se puede pulsar y la página indica que está guardando.
4. La página envía al server la lista completa, en ese orden y con los días de cada franja en orden de la semana
   (`PUT /policies/{device}/lock-schedules`, UC-LOCK-001).
5. El server acepta el conjunto: la página muestra las franjas que devuelve, indica «Franjas guardadas» y vuelve a
   cargar el estado de bloqueo.
6. «Guardar franjas» se puede pulsar de nuevo.

## Flujos alternativos

- **A1. Lista vacía** (paso 4): el device queda sin franjas y la página muestra «Sin franjas de bloqueo».
- **A2. Guardado nuevo** (paso 6): el indicador del guardado anterior se sustituye.

## Flujos de error

- **E1. Entrada inválida** (paso 5; p. ej. franja sin días o con inicio igual al fin): la página muestra «No se
  guardaron las franjas:» seguido del texto del rechazo, conserva la lista editada y no da por guardado nada
  (UC-LOCK-002).
- **E2. Otra causa** (paso 5; device inexistente, error del server o de red): la página indica que no se pudieron
  guardar las franjas y conserva la lista editada.
- En ambos errores «Guardar franjas» se puede pulsar de nuevo.

## Postcondiciones

- Tras el éxito, el server tiene exactamente la lista mostrada. Tras un error, el server no cambia.
- Los cambios sin guardar se pierden al salir o recargar.

## Requisitos cubiertos

FR-LOCKPANEL-004, FR-LOCKPANEL-005, FR-LOCKPANEL-006, FR-LOCKPANEL-007, FR-LOCKPANEL-008, FR-LOCKPANEL-009,
FR-LOCKPANEL-010.
