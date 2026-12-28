# Locator: botón del modo antirrobo

Origen: issue #150 (padre #122). Depende de `anti-theft-mode` (`FR-ANTITHEFT`, rutas del device API, FR-ANTITHEFT-017
y FR-ANTITHEFT-033 a 043) y amplía `locator-status-screen` (`FR-LOCSTATUS`). Identidad del device: ADR 0003. Cambio
sensible (adyacente al SOS): requiere revisión humana.

## Propósito

La persona que lleva el device ve en la pantalla de estado del locator si el modo antirrobo está activo y, si no lo
está, lo activa con un botón. La activación llega al server, que la registra como hecha por el device (`by` `device`).
Desde el móvil solo se activa: desactivar llega con #140, con la credencial de Android.

## Actores

- **Persona del device**: abre el locator desde el lanzador y pulsa el botón.
- **Server**: guarda la activación y responde con el estado del modo antirrobo del device.

## Alcance

- Apartado «Modo antirrobo» en la pantalla de estado, con su estado y, cuando corresponde, un botón.
- Consulta del estado (`GET /anti-theft-status/{device}`) y activación (`POST /anti-theft-status/{device}/activate`)
  por el device API, con la identidad del device.
- Tests de JVM y lista de comprobación manual en `apps/locator/README.md`.

## Exclusiones

- Desactivar desde el móvil (#140): ningún botón, texto ni petición del locator desactiva el modo, ni con el modo
  activo ni en ningún otro estado. Hasta #140 se desactiva solo desde el panel.
- Renovar desde el móvil.
- Confirmación, clave o PIN para activar: la activación sale con un toque.
- Activar sin conexión con el server: la acción no se guarda para enviarla después ni entra en la cola offline.
- Actualizar el apartado en vivo mientras la pantalla está en primer plano (también al llegar el fin): como el resto de
  la pantalla, se lee al abrirla y al volver a primer plano (FR-LOCSTATUS-008).
- Rastreo de alta frecuencia y ráfagas (#146, #147).
- Avisos a los números de aviso, renovación e historial del modo: otras partes de #122.
- Cualquier botón o acción en la pantalla distinto de este.

## Amplía la pantalla de estado

- **FR-LOCANTITHEFT-001**: La pantalla de estado muestra un apartado «Modo antirrobo» con una línea de estado y como
  mucho un botón. Es la única acción de la pantalla: FR-LOCSTATUS-007 (pantalla de solo lectura) sigue valiendo para
  todo lo demás, y abrir la pantalla sigue sin pedir permisos ni cambiar ajustes.
- **FR-LOCANTITHEFT-002**: Todos los textos del apartado están en español, sea cual sea el idioma del device.

## Consulta del estado

- **FR-LOCANTITHEFT-003**: Al abrir la pantalla y cada vez que vuelve a primer plano, el locator pide su estado del
  modo antirrobo al server. Mientras espera la respuesta, la línea dice «Modo antirrobo: consultando…» y no hay botón
  que se pueda pulsar.
- **FR-LOCANTITHEFT-004**: Con respuesta `active` `true`, la línea dice «Modo antirrobo: activo hasta HH:MM», con el
  `ends_at` de la respuesta en la hora local del device y formato de 24 horas, y el apartado no muestra ningún botón:
  no ofrece desactivar ni ninguna otra acción.
- **FR-LOCANTITHEFT-005**: Con respuesta `active` `false`, la línea dice «Modo antirrobo: inactivo» y el botón dice
  «Activar modo antirrobo».
- **FR-LOCANTITHEFT-006**: Si la consulta falla (sin red, sin respuesta en 15 s, `401`, `5xx` o una respuesta que no
  se entiende), la línea dice «Modo antirrobo: no se pudo consultar» y el botón dice «Reintentar»; pulsarlo repite la
  consulta como FR-LOCANTITHEFT-003. El locator no supone ningún estado ni activa nada.

## Activar

- **FR-LOCANTITHEFT-007**: Con el modo inactivo, un toque en «Activar modo antirrobo» envía al momento una única
  petición de activación al server, sin diálogo de confirmación ni credencial. Mientras espera, la línea dice «Modo
  antirrobo: activando…» y no hay botón que se pueda pulsar. Con respuesta `201` o `200`, el apartado muestra el estado
  de esa respuesta como FR-LOCANTITHEFT-004.
- **FR-LOCANTITHEFT-008**: Retirado por #150 (desactivar desde el locator; llega con #140).
- **FR-LOCANTITHEFT-009**: Mientras una consulta o una activación está en curso, pulsar de nuevo no envía nada: nunca
  hay dos peticiones del apartado a la vez.
- **FR-LOCANTITHEFT-010**: Si la activación falla (sin red, sin respuesta en 15 s, `401`, `5xx` o una respuesta que no
  se entiende), el apartado muestra «No se pudo activar el modo antirrobo» junto a «Modo antirrobo: inactivo» y el
  botón «Activar modo antirrobo». No queda nada pendiente: el locator no repite la petición solo, no la guarda ni la
  envía después (tampoco al volver la red); la persona puede volver a pulsar.
- **FR-LOCANTITHEFT-011**: El estado que muestra el apartado sale siempre de la última respuesta del server; el
  locator nunca muestra el modo como activo o inactivo sin una respuesta del server que lo diga.
- **FR-LOCANTITHEFT-012**: Las peticiones del apartado van al device API con la identidad del device (ADR 0003), como
  el resto de peticiones del locator. El locator no escribe en sus logs el `ends_at`, coordenadas, la huella ni el
  contenido de las respuestas.
- **FR-LOCANTITHEFT-015**: El locator solo envía al server, para el modo antirrobo, la consulta de estado y la
  activación: nunca una petición de desactivar ni de renovar.

## Tests de JVM

- **FR-LOCANTITHEFT-013**: La consulta, la activación y sus estados (consultando, activo con su hora y sin botón,
  inactivo, no se pudo consultar, activando, fallo de la activación sin nada pendiente y una sola petición a la vez)
  se prueban en la JVM con un server HTTP local simulado y un reloj y una zona horaria inyectados, sin device ni
  emulador ni esperar tiempo real. Los tests comprueban qué peticiones recibe el server simulado (ruta y método) y qué
  textos y botón presenta el apartado.

## Documentación

- **FR-LOCANTITHEFT-014**: La lista de comprobación manual de `apps/locator/README.md` añade: abrir la pantalla y ver
  el estado del modo antirrobo; activarlo con un toque y ver «activo hasta HH:MM» sin botón, y la activación con
  `ACTIVATED` de `device` en el historial del panel; con el modo activado desde el panel, volver a la pantalla y verlo
  activo sin botón; tras desactivarlo desde el panel, volver a la pantalla y verlo inactivo; sin red, ver «no se pudo
  consultar» y, si la red cae al pulsar, «No se pudo activar el modo antirrobo» sin que se active después al volver la
  red.

## Flujos

- **Activar**: la persona abre el locator; ve «Modo antirrobo: inactivo» y pulsa «Activar modo antirrobo»; ve
  «activando…» y después «Modo antirrobo: activo hasta 14:05», sin botón. El panel ve la activación con su
  `ACTIVATED` de `device`.
- **Activado desde el panel**: la persona del panel activa el modo; la persona del device vuelve a la pantalla y lo ve
  activo, sin botón.
- **Desactivado desde el panel**: la persona del panel desactiva; la persona del device vuelve a la pantalla y ve
  «inactivo» con «Activar modo antirrobo».
- **Sin red**: la pantalla muestra «no se pudo consultar» con «Reintentar»; o, si la red cae al pulsar, «No se pudo
  activar el modo antirrobo» con «inactivo» y «Activar modo antirrobo», y nada se envía después.

## Estados

- Cargando: «Modo antirrobo: consultando…» o «activando…», sin botón que se pueda pulsar.
- Vacío: no aplica; el server siempre responde activo o inactivo.
- Error: «no se pudo consultar» con «Reintentar», o «No se pudo activar el modo antirrobo» con el estado inactivo.

## Criterios de aceptación

1. Al abrir la pantalla, el apartado consulta el server y muestra «activo hasta HH:MM» sin botón o «inactivo» con
   «Activar modo antirrobo», según la respuesta.
2. Con el modo inactivo, un toque en «Activar modo antirrobo» envía al momento, sin confirmación ni credencial, una
   activación al device API y muestra el modo activo con el fin de la respuesta; el server registra el `ACTIVATED` con
   `by` `device`.
3. Con el modo activo, el apartado no ofrece desactivarlo, y el locator nunca envía una petición de desactivar.
4. Sin conexión o con un error del server, el apartado dice que no se ha podido activar o consultar, no inventa un
   estado, no reintenta solo y no deja nada pendiente; nunca hay dos peticiones a la vez.
5. Los tests de JVM cubren FR-LOCANTITHEFT-013 y el proyecto pasa `assembleDebug lintDebug testDebugUnitTest`.
6. Los tests usan ids, horas y huellas de ejemplo evidentes; ningún log contiene el fin, coordenadas ni la huella.
