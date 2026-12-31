# Capturas del modo antirrobo en el panel

Origen: issue #156 (padre #141, modo antirrobo). Se apoya en `burst-intake` (`FR-BURST`, #155: registro de ráfagas y
sus archivos por el device API), `anti-theft-alerts` (`FR-ANTIALERT`, página del modo antirrobo) y `device-deletion`
(`FR-DELETE`). Alcance: `SCOPE.md`, «Modo antirrobo» y «Vigilancia de fondo oculta» (toda captura queda registrada en
el panel). Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`. Cambio sensible (capturas del modo
antirrobo): requiere revisión humana.

## Propósito

La persona del panel ve todas las ráfagas registradas de un device, de la más reciente a la más antigua, cada una con
su fecha y hora y su ubicación, y en ella ve las fotos y reproduce el audio que ya llegaron. Ninguna ráfaga registrada
queda fuera del listado, aunque no haya llegado ninguno de sus archivos.

## Actores

- **Persona del panel**: consulta las capturas de un device en el panel, tras el login interactivo del edge. El server
  no hace login propio en el panel ni distingue cuentas (#119).

## Sesión del panel

El issue pide que las fotos y el audio solo se sirvan «con sesión de panel» y que, sin sesión, se redirija al login. En
este proyecto la sesión del panel es la del login interactivo del edge, delante del hostname del panel (`SCOPE.md`,
ADR 0003, `device-list`): el edge no deja llegar al panel una petición sin login y es él quien redirige al login. El
server no tiene sesiones ni pantalla de login. Este cambio cumple el criterio sirviendo el listado, las fotos y el audio
solo en el panel (FR-BURSTPANEL-016) y sin que nada los guarde fuera del navegador de la persona del panel
(FR-BURSTPANEL-007). La redirección al login es del edge y se comprueba en el despliegue (`server/README.md`), no en el
server.

## Alcance

- Consulta de las ráfagas de un device en el panel: `GET /anti-theft/{device}/bursts`.
- Archivo de una ráfaga en el panel: `GET /anti-theft/{device}/bursts/{burst}/{file}`.
- Página de capturas del device (`/anti-theft-captures/{device}`), enlazada desde la página del modo antirrobo.
- Documentación en `server/README.md`.

## Exclusiones

- El historial del modo (activaciones con lo que se capturó en cada una), seleccionar capturas y descargarlas en un
  fichero (#153 y otras partes de #141): aquí las ráfagas se listan todas juntas, sin agrupar por activación.
- Borrar una ráfaga o un archivo desde el panel: solo la supresión del device los borra (FR-BURST-018).
- Retención o purga de ráfagas, paginación o filtro por fechas. Desde #157 la purga borra las ráfagas con más de 30
  días y sus archivos, que dejan de listarse y de servirse (`burst-retention`, `FR-BURSTRET`).
- Mostrar la ubicación de una ráfaga en el mapa: su fix sigue fuera de la traza (FR-BURST-007).
- Comprobar o convertir el contenido de los archivos: se sirven tal como llegaron.
- Login, sesiones o control de acceso en el server.
- Captura del entorno del SOS.

## Objetos

**Ráfaga** en el panel:

```json
{
  "id": "burst-0001",
  "ts": 1700000000000,
  "received_at": 1700000001000,
  "fix": { "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps" },
  "files": ["front_photo", "audio"]
}
```

Los valores del ejemplo son ficticios. Las horas son enteros en milisegundos desde la época Unix.

- **FR-BURSTPANEL-001**: Una ráfaga tiene exactamente `id` (el ID de la ráfaga), `ts` (fecha y hora de la ráfaga en el
  device), `received_at` (momento en que el server registró la ráfaga), `fix` (con exactamente `lat`, `lon`, `acc`,
  `ts` y `prov`) y `files` (los archivos de la ráfaga ya recibidos, en el orden `front_photo`, `back_photo`, `audio`,
  sin repetir). Todos los valores son los que guardó el registro (FR-BURST-003, FR-BURST-005, FR-BURST-008).

## Consulta de las ráfagas

`GET /anti-theft/{device}/bursts`. La cabecera de huella no se tiene en cuenta. No cambia nada.

- **FR-BURSTPANEL-002**: Responde `200 OK` con `{"bursts": [...]}`: todas las ráfagas registradas del device, de la
  más reciente a la más antigua por `ts` y, a igualdad de `ts`, por `received_at` descendente y, a igualdad, por `id`
  descendente. Sin ráfagas, `{"bursts": []}`.
- **FR-BURSTPANEL-003**: Lista cada ráfaga registrada del device, tenga los tres archivos, algunos o ninguno, y con
  independencia de que el modo antirrobo esté activo o no.
- **FR-BURSTPANEL-004**: Solo lista las ráfagas de ese device: las de otro device, aunque tengan el mismo `id`, no
  aparecen.
- **FR-BURSTPANEL-005**: Una ráfaga registrada o un archivo recibido después aparece en la siguiente consulta.

## Archivo de una ráfaga

`GET /anti-theft/{device}/bursts/{burst}/{file}`, con `{file}` `front_photo`, `back_photo` o `audio`. La cabecera de
huella no se tiene en cuenta. No cambia nada.

- **FR-BURSTPANEL-006**: Con un archivo recibido de una ráfaga registrada del device, responde `200 OK` con
  exactamente los bytes guardados (los de la primera subida, FR-BURST-010) y `Content-Type` `image/jpeg` para
  `front_photo` y `back_photo` y `audio/mp4` para `audio`.
- **FR-BURSTPANEL-007**: Las respuestas de las dos rutas llevan `Cache-Control: no-store`, y la del archivo además
  `X-Content-Type-Options: nosniff`.
- **FR-BURSTPANEL-008**: Responde `404 Not Found`, con la misma respuesta en todos los casos, a un `{burst}` que no está
  registrado para ese device (también si lo está para otro device), a un `{file}` que no es `front_photo`,
  `back_photo` ni `audio`, y a un archivo que la ráfaga aún no ha recibido.

## Devices, errores y listeners

- **FR-BURSTPANEL-009**: Un `{device}` que no existe recibe `404 Not Found` en las dos rutas. Un device revocado se
  consulta igual que uno con huella.
- **FR-BURSTPANEL-010**: Si la base de datos falla, las dos rutas responden `503 Service Unavailable`.
- **FR-BURSTPANEL-011**: Tras la supresión del device no queda ninguna ráfaga ni archivo suyo: un `device add`
  posterior con el mismo id responde `{"bursts": []}` y `404` a cualquier archivo.

## Página de capturas

- **FR-BURSTPANEL-012**: `GET /anti-theft-captures/{device}` en el panel sirve la página de capturas del device, con el
  título «Capturas» y el id del device, y los mismos límites de origen que la página del mapa. La página tiene un
  enlace «← Modo antirrobo» a `/anti-theft-mode/{device}`, y la página del modo antirrobo tiene un enlace «Capturas» a
  `/anti-theft-captures/{device}`.
- **FR-BURSTPANEL-013**: La página muestra una entrada por ráfaga, en el orden de FR-BURSTPANEL-002. Cada entrada
  muestra:
  - la fecha y la hora de `ts` en la zona del navegador: «dd/mm/aaaa hh:mm:ss»;
  - la ubicación del fix: «Ubicación: <lat>, <lon> (± <acc> m)», con `lat` y `lon` con 5 decimales y `acc` redondeado
    a metros enteros;
  - «Foto frontal», «Foto trasera» y «Audio», cada uno con su archivo si la ráfaga lo ha recibido o, si no, con el
    texto «no recibida» (las fotos) o «no recibido» (el audio).
- **FR-BURSTPANEL-014**: Cada foto recibida se muestra en la entrada como imagen; al pulsarla se abre la foto a tamaño
  completo en una pestaña nueva. Cada audio recibido se muestra con un reproductor del navegador con el que la persona
  del panel lo reproduce, lo pausa y lo escucha entero. Las fotos y el audio se piden a la ruta de FR-BURSTPANEL-006.
- **FR-BURSTPANEL-015**: Estados de la página:
  - mientras carga: «Cargando capturas…»;
  - sin ráfagas: «Sin capturas registradas»;
  - si falla la consulta: «No se pudieron cargar las capturas»;
  - para un device que no existe: «El device no existe», sin entradas.
  La página carga las ráfagas al abrirse; para ver las nuevas, la persona del panel la vuelve a cargar.

## Listeners

- **FR-BURSTPANEL-016**: `GET /anti-theft/{device}/bursts`, `GET /anti-theft/{device}/bursts/{burst}/{file}` y
  `GET /anti-theft-captures/{device}` (con sus ficheros) solo existen en el panel: en el device API reciben
  `404 Not Found`, con o sin cabecera de huella, y no devuelven ninguna ráfaga ni ningún archivo.

## Documentación y datos de ejemplo

- **FR-BURSTPANEL-017**: `server/README.md` documenta las dos rutas y la página con su listener, el objeto ráfaga, el
  orden, los tipos de los archivos, `no-store`, cada código de respuesta con su causa, y que la protección del panel
  (login y redirección al login sin sesión) es del edge, con la comprobación en el despliegue de que una petición sin
  login a la página de capturas o a un archivo no llega al server.
- **FR-BURSTPANEL-018**: Los tests y la documentación usan ids, huellas, coordenadas y archivos de ejemplo evidentes
  (bytes de relleno, no fotos ni audios reales); el repo no contiene datos reales.

## Flujos

- **Ver capturas**: la persona del panel abre «Modo antirrobo» → «Capturas»; ve las ráfagas de la más reciente a la
  más antigua con fecha, hora y ubicación; mira las fotos y reproduce el audio.
- **Ráfaga incompleta**: el device registró la ráfaga y solo subió la foto trasera → la entrada muestra la foto trasera
  y «Foto frontal: no recibida», «Audio: no recibido»; al llegar el resto y recargar, se ven.
- **Sin capturas**: «Sin capturas registradas».
- **Archivo no recibido o ajeno**: `404`.
- **Desde el device API**: las rutas no existen (`404`).

## Criterios de aceptación

1. `GET /anti-theft/{device}/bursts` lista todas las ráfagas registradas del device con `id`, `ts`, `received_at`,
   `fix` y `files`, de la más reciente a la más antigua por `ts`, incluidas las que no tienen ningún archivo; sin
   ráfagas, `{"bursts": []}`; las de otro device no aparecen.
2. `GET /anti-theft/{device}/bursts/{burst}/{file}` devuelve exactamente los bytes subidos con `image/jpeg` o
   `audio/mp4`, `no-store` y `nosniff`; un archivo no recibido, un nombre desconocido o una ráfaga de otro device o
   inexistente reciben `404`.
3. Un device inexistente recibe `404`; un fallo de la base de datos, `503`; tras suprimir el device no queda nada suyo.
4. Las rutas y la página no existen en el device API (`404`).
5. En el navegador, la página de capturas muestra las ráfagas en orden cronológico inverso con fecha, hora y ubicación,
   las fotos recibidas como imágenes, un reproductor para el audio recibido y «no recibida»/«no recibido» para lo que
   falta, y los estados de carga, vacío, error y device inexistente; la página del modo antirrobo enlaza a ella.
6. `server/README.md` documenta las rutas y que el login y la redirección sin sesión son del edge.
