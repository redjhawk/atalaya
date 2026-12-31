# UC-BURSTPANEL-004: Ver las capturas en la página

Especificación: `docs/specifications/burst-panel/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device existe y tiene ráfagas registradas, algunas quizá incompletas.

## Flujo principal

1. La persona del panel abre la página «Modo antirrobo» del device y pulsa el enlace «Capturas».
2. El panel sirve `GET /anti-theft-captures/{device}`: página con el título «Capturas» y el id del device, con los
   mismos límites de origen que la página del mapa, y un enlace «← Modo antirrobo» a `/anti-theft-mode/{device}`.
3. Mientras carga, la página muestra «Cargando capturas…».
4. La página pide las ráfagas (UC-BURSTPANEL-001) y muestra una entrada por ráfaga, de la más reciente a la más
   antigua, con:
   - la fecha y la hora de `ts` en la zona del navegador, «dd/mm/aaaa hh:mm:ss»;
   - «Ubicación: <lat>, <lon> (± <acc> m)», con 5 decimales en `lat` y `lon` y `acc` en metros enteros;
   - «Foto frontal», «Foto trasera» y «Audio».
5. Cada foto recibida se muestra como imagen pedida a la ruta del archivo (UC-BURSTPANEL-002); al pulsarla se abre a
   tamaño completo en una pestaña nueva. Cada audio recibido se muestra con un reproductor del navegador, con el que la
   persona lo reproduce, lo pausa y lo escucha entero.

## Flujos alternativos

- **A1. Ráfaga incompleta** (paso 4): lo no recibido muestra «no recibida» (fotos) o «no recibido» (audio). Al llegar el
  resto y recargar la página, se ve.
- **A2. Sin ráfagas** (paso 4): «Sin capturas registradas».
- **A3. Nuevas ráfagas**: la página carga al abrirse y no se actualiza sola; la persona la vuelve a cargar.

## Flujos de error

- **E1. Falla la consulta** (paso 4): «No se pudieron cargar las capturas».
- **E2. Device inexistente** (paso 4): «El device no existe», sin entradas.

## Postcondiciones

- Nada cambia en el server. Cada ráfaga registrada es visible; ninguna queda sin registro.

## Requisitos cubiertos

FR-BURSTPANEL-012, FR-BURSTPANEL-013, FR-BURSTPANEL-014, FR-BURSTPANEL-015.
