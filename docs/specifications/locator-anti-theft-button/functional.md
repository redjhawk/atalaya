# Locator: botón del modo antirrobo

Origen: issue #150 (padre #122). Depende de `anti-theft-mode` (`FR-ANTITHEFT`, rutas del device API, FR-ANTITHEFT-017
y FR-ANTITHEFT-032 a 041) y amplía `locator-status-screen` (`FR-LOCSTATUS`). Identidad del device: ADR 0003. Cambio
sensible (adyacente al SOS): requiere revisión humana.

## Propósito

La persona que lleva el device ve en la pantalla de estado del locator si el modo antirrobo está activo y lo activa o
lo desactiva con un botón. El cambio llega al server, que lo registra como hecho por el device (`by` `device`).

## Actores

- **Persona del device**: abre el locator desde el lanzador y pulsa el botón.
- **Server**: guarda la activación y responde con el estado del modo antirrobo del device.

## Alcance

- Apartado «Modo antirrobo» en la pantalla de estado, con su estado y un botón.
- Consulta del estado (`GET /anti-theft-status/{device}`) y acciones de activar y desactivar
  (`POST /anti-theft-status/{device}/activate|deactivate`) por el device API, con la identidad del device.
- Tests de JVM y lista de comprobación manual en `apps/locator/README.md`.

## Exclusiones

- Renovar desde el móvil.
- Clave o PIN de Android para activar o desactivar (#140).
- Activar o desactivar sin conexión con el server: la acción no se guarda para enviarla después ni entra en la cola
  offline.
- Actualizar el apartado en vivo mientras la pantalla está en primer plano (también al llegar el fin): como el resto de
  la pantalla, se lee al abrirla y al volver a primer plano (FR-LOCSTATUS-008).
- Avisos a los números de aviso, renovación y historial del modo: otras partes de #122.
- Cualquier botón o acción en la pantalla distinto de este.

## Amplía la pantalla de estado

- **FR-LOCANTITHEFT-001**: La pantalla de estado muestra un apartado «Modo antirrobo» con una línea de estado y un
  único botón. Es la única acción de la pantalla: FR-LOCSTATUS-007 (pantalla de solo lectura) sigue valiendo para todo
  lo demás, y abrir la pantalla sigue sin pedir permisos ni cambiar ajustes.
- **FR-LOCANTITHEFT-002**: Todos los textos del apartado están en español, sea cual sea el idioma del device.

## Consulta del estado

- **FR-LOCANTITHEFT-003**: Al abrir la pantalla y cada vez que vuelve a primer plano, el locator pide su estado del
  modo antirrobo al server. Mientras espera la respuesta, la línea dice «Modo antirrobo: consultando…» y el botón está
  deshabilitado.
- **FR-LOCANTITHEFT-004**: Con respuesta `active` `true`, la línea dice «Modo antirrobo: activo hasta HH:MM», con el
  `ends_at` de la respuesta en la hora local del device y formato de 24 horas, y el botón dice «Desactivar modo
  antirrobo».
- **FR-LOCANTITHEFT-005**: Con respuesta `active` `false`, la línea dice «Modo antirrobo: inactivo» y el botón dice
  «Activar modo antirrobo».
- **FR-LOCANTITHEFT-006**: Si la consulta falla (sin red, sin respuesta en 15 s, `401`, `5xx` o una respuesta que no
  se entiende), la línea dice «Modo antirrobo: no se pudo consultar» y el botón dice «Reintentar»; pulsarlo repite la
  consulta como FR-LOCANTITHEFT-003. El locator no supone ningún estado ni activa ni desactiva nada.

## Activar y desactivar

- **FR-LOCANTITHEFT-007**: Con el modo inactivo, pulsar «Activar modo antirrobo» envía una única petición de
  activación al server. Mientras espera, la línea dice «Modo antirrobo: activando…» y el botón está deshabilitado. Con
  respuesta `201` o `200`, el apartado muestra el estado de esa respuesta como FR-LOCANTITHEFT-004.
- **FR-LOCANTITHEFT-008**: Con el modo activo, pulsar «Desactivar modo antirrobo» envía una única petición de
  desactivación al server. Mientras espera, la línea dice «Modo antirrobo: desactivando…» y el botón está
  deshabilitado. Con respuesta `200`, el apartado muestra el estado de esa respuesta como FR-LOCANTITHEFT-005, también
  si la activación ya no estaba vigente en el server.
- **FR-LOCANTITHEFT-009**: Mientras una consulta o una acción está en curso, pulsar de nuevo no envía nada: nunca hay
  dos peticiones del apartado a la vez.
- **FR-LOCANTITHEFT-010**: Si la acción falla (sin red, sin respuesta en 15 s, `401`, `5xx` o una respuesta que no se
  entiende), el apartado muestra «No se pudo activar el modo antirrobo» o «No se pudo desactivar el modo antirrobo»
  junto al estado que tenía antes de pulsar, con su mismo botón. El locator no repite la petición solo: la persona puede
  volver a pulsar.
- **FR-LOCANTITHEFT-011**: El estado que muestra el apartado sale siempre de la última respuesta del server; el
  locator nunca muestra el modo como activo o inactivo sin una respuesta del server que lo diga.
- **FR-LOCANTITHEFT-012**: Las peticiones del apartado van al device API con la identidad del device (ADR 0003), como
  el resto de peticiones del locator. El locator no escribe en sus logs el `ends_at`, coordenadas, la huella ni el
  contenido de las respuestas.

## Tests de JVM

- **FR-LOCANTITHEFT-013**: La consulta, las dos acciones y sus estados (consultando, activo con su hora, inactivo, no se
  pudo consultar, activando, desactivando, fallo de la acción y una sola petición a la vez) se prueban en la JVM con un
  server HTTP local simulado y un reloj y una zona horaria inyectados, sin device ni emulador ni esperar tiempo real.
  Los tests comprueban qué peticiones recibe el server simulado (ruta y método) y qué textos presenta el apartado.

## Documentación

- **FR-LOCANTITHEFT-014**: La lista de comprobación manual de `apps/locator/README.md` añade: abrir la pantalla y ver
  el estado del modo antirrobo; activarlo con el botón y ver «activo hasta HH:MM» y la activación con `ACTIVATED` de
  `device` en el historial del panel; desactivarlo y ver «inactivo» y el `DEACTIVATED` de `device`; con el modo activado
  desde el panel, volver a la pantalla y verlo activo; sin red, ver «no se pudo consultar» y el fallo al pulsar.

## Flujos

- **Activar**: la persona abre el locator; ve «Modo antirrobo: inactivo» y pulsa «Activar modo antirrobo»; ve
  «activando…» y después «Modo antirrobo: activo hasta 14:05» con el botón «Desactivar modo antirrobo». El panel ve
  la activación con su `ACTIVATED` de `device`.
- **Desactivar**: con el modo activo, pulsa «Desactivar modo antirrobo»; ve «desactivando…» y después «Modo antirrobo:
  inactivo». El panel ve el `DEACTIVATED` de `device`.
- **Activado desde el panel**: la persona del panel activa el modo; la persona del device vuelve a la pantalla y lo ve
  activo, y puede desactivarlo.
- **Sin red**: la pantalla muestra «no se pudo consultar» con «Reintentar»; o, si la red cae al pulsar, «No se pudo
  activar el modo antirrobo» con el estado anterior.

## Estados

- Cargando: «Modo antirrobo: consultando…», «activando…» o «desactivando…», con el botón deshabilitado.
- Vacío: no aplica; el server siempre responde activo o inactivo.
- Error: «no se pudo consultar» con «Reintentar», o el mensaje de fallo de la acción con el estado anterior.

## Criterios de aceptación

1. Al abrir la pantalla, el apartado consulta el server y muestra «activo hasta HH:MM» con «Desactivar modo
   antirrobo» o «inactivo» con «Activar modo antirrobo», según la respuesta.
2. Pulsar «Activar modo antirrobo» envía una activación al device API y muestra el modo activo con el fin de la
   respuesta; el server registra el `ACTIVATED` con `by` `device`.
3. Pulsar «Desactivar modo antirrobo» envía una desactivación y muestra el modo inactivo; el server registra el
   `DEACTIVATED` con `by` `device`.
4. Sin conexión o con un error del server, el apartado lo dice, no inventa un estado y no reintenta solo; nunca hay dos
   peticiones a la vez.
5. Los tests de JVM cubren FR-LOCANTITHEFT-013 y el proyecto pasa `assembleDebug lintDebug testDebugUnitTest`.
6. Los tests usan ids, horas y huellas de ejemplo evidentes; ningún log contiene el fin, coordenadas ni la huella.
