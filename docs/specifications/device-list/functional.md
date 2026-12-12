# Listado de devices en el panel

Origen: issue #65. Depende de `device-enrolment` (alta y revocación por CLI), `telemetry-intake` (último contacto) y
`location-map` (página del mapa `GET /map/{device}`).

## Propósito

La persona del panel elige un device de una lista y abre su mapa, sin escribir su id en la URL. Desde el mapa vuelve
a la lista.

## Actores

- **Persona del panel**: quien usa el panel en un navegador, tras el login interactivo del edge. El server no hace
  login propio en el panel (ADR 0003).

## Alcance

- `GET /devices` en el panel: los devices dados de alta.
- Página de listado en la raíz del panel, `GET /`.
- Enlace visible del mapa al listado.
- Documentación de la ruta y la página en `server/README.md`.

## Exclusiones

- Login, sesiones o control de acceso en el server: el listado está tras el mismo login del edge que el resto del
  panel. Sin login válido, el edge no deja llegar la petición.
- Alta, revocación o edición de devices desde el panel: siguen siendo solo por CLI. La supresión desde el listado la
  especifica `device-deletion` (`FR-DELETE`, issue #117).
- Búsqueda, filtros, paginación o recarga automática de la lista.
- Estado del device (batería, red) en la lista: está en el mapa (`device-status`).

## Requisitos

- **FR-DEVLIST-001**: `GET /devices` en el panel responde `200` con `{"devices": [...]}`: un elemento por device dado
  de alta, con exactamente `id`, `name`, `revoked` (booleano), `last_contact` (su último contacto según
  FR-STATUS-009: hora del server, en Unix ms, del último lote aceptado; `null` si nunca envió uno) y `deletable`
  (booleano: si es suprimible, `device-deletion`; añadido por #117).
- **FR-DEVLIST-002**: La lista va ordenada por nombre sin distinguir mayúsculas y, a igual nombre, por id. Solo se igualan
  las mayúsculas ASCII: «É» y «é» cuentan como letras distintas.
- **FR-DEVLIST-003**: Un device revocado aparece en la lista con `revoked: true`; sus datos se conservan.
- **FR-DEVLIST-004**: Ni la respuesta ni la página muestran nunca una huella.
- **FR-DEVLIST-005**: Sin devices, `GET /devices` responde `{"devices": []}` y la página dice «No hay devices dados de
  alta.».
- **FR-DEVLIST-006**: La respuesta de `GET /devices` lleva `Cache-Control: no-store`. Si la base de datos no responde,
  la ruta da `503`.
- **FR-DEVLIST-007**: `GET /` en el panel sirve la página de listado, con los mismos límites de origen que la página
  del mapa (Content-Security-Policy, scripts y estilos del propio panel). Por cada device muestra su nombre, su id, si
  está revocado («Revocado») y su último contacto (`dd/mm/aaaa hh:mm` en la zona del navegador, o «Sin contacto
  todavía»). Los nombres se muestran como texto, nunca como HTML.
- **FR-DEVLIST-008**: Cada entrada enlaza al mapa del device, `/map/{id}`.
- **FR-DEVLIST-009**: La página del mapa tiene un enlace visible «← Devices» que vuelve a `/`.
- **FR-DEVLIST-010**: Ni `GET /devices` ni la página ni sus ficheros existen en el device API (`404`).
- **FR-DEVLIST-011**: Si la lista no se puede cargar (error de red, respuesta no `2xx` o un cuerpo sin la lista), la
  página dice «No se han podido cargar los devices.» y no muestra ninguna entrada.
