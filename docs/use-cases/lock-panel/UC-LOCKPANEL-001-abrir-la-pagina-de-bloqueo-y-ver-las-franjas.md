# UC-LOCKPANEL-001: Abrir la página de bloqueo y ver las franjas

Especificación: `docs/specifications/lock-panel/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La persona ha pasado el login interactivo del edge y llega al panel.
- El device está dado de alta.

## Flujo principal

1. La persona abre `/lock/{device}` en el panel (por el enlace del UC-LOCKPANEL-002 o directamente).
2. El server sirve la página «Bloqueo» con el id del device, con la Content-Security-Policy del panel y sus scripts y
   estilos propios.
3. Mientras cargan las franjas y el estado de bloqueo por primera vez, la página indica que los está cargando.
4. La página muestra las franjas en el orden guardado: días en orden de la semana («lun» … «dom»), inicio y fin en
   `HH:MM`, y si está habilitada o deshabilitada.
5. Una franja con inicio posterior al fin indica «(día siguiente)».
6. La página muestra los botones «Bloquear ahora» y «Desbloquear ahora», el estado de bloqueo y el editor de franjas.

## Flujos alternativos

- **A1. Device sin franjas** (paso 4): la página muestra «Sin franjas de bloqueo».

## Flujos de error

- **E1. Falla la carga de las franjas** (paso 4): la página dice que no se pudieron cargar y no muestra el editor ni
  «Guardar franjas»; el resto de la página sigue.
- **E2. Falla la primera carga del estado** (paso 6): la página dice que no se pudo cargar el estado y no muestra estado,
  estado deseado, política ni último comando; el resto de la página sigue.
- **E3. Device inexistente** (paso 4): la página dice que el device no existe y no muestra franjas, botones de bloqueo
  manual, estado ni último comando.
- **E4. Device API** (paso 1): `/lock/{device}` y sus ficheros responden `404`.

## Postcondiciones

- Nada cambia en el server.

## Requisitos cubiertos

FR-LOCKPANEL-001, FR-LOCKPANEL-002, FR-LOCKPANEL-003, FR-LOCKPANEL-011, FR-LOCKPANEL-020, FR-LOCKPANEL-021,
FR-LOCKPANEL-022, FR-LOCKPANEL-023.
