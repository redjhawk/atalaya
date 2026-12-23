# Política de llamadas en el panel

Origen: issue #135 (padre #118). Se apoya en la política de llamadas (`call-policy`, `FR-CALLPOLICY`, #131), en la
foto de la agenda (`contact-sync`, `FR-CONTACTS`, #131) y en la cola de comandos (`command-queue`, `FR-COMMAND`).
Alcance fijado por `SCOPE.md`: la agenda se sincroniza (solo nombres y números E.164) **para gestionar** la política
de llamadas; no se guarda ni se muestra ningún registro de llamadas ni de intentos (FR-CONTACTS-014).

## Propósito

La persona del panel abre la **página de la política de llamadas** de un device y en ella elige el modo, marca los
contactos de la foto de la agenda o escribe números concretos que el device podrá llamar o le podrán llamar, fija la
región por defecto y guarda. En la misma página ve si la última política guardada está **aplicada** en el device o
**pendiente**, cuándo se sincronizó la agenda por última vez y el último ack del device a un aviso de la política.

El panel no cambia la agenda del device: solo la lee para elegir números.

## Actores

- **Persona del panel**: consulta y cambia la política de llamadas de un device, tras el login interactivo del edge.
  El server no hace login propio en el panel.
- **Device** (a través del locator): envía la foto de la agenda y confirma con un ack los comandos
  `UPDATE_CALL_POLICY` (ya especificado en `contact-sync` y `call-policy`); este cambio solo registra cuándo.

## Alcance

- Página de la política de llamadas `GET /call-policy/{device}` en el panel, enlazada desde el mapa del device.
- `GET /policies/{device}/call` también en el panel: la política guardada (amplía FR-CALLPOLICY-016).
- `GET /policies/{device}/call-state` en el panel: estado de aplicación de la política y último ack.
- `GET /contacts/{device}` en el panel: la foto de la agenda y su última sincronización (amplía `contact-sync`).
- Registro, por el server, de la hora de cada sincronización de la agenda aceptada y de cada ack de un
  `UPDATE_CALL_POLICY`.
- Documentación en `server/README.md`.

## Exclusiones

- Añadir, quitar o editar contactos de la agenda del device, o cambiar la foto de la agenda desde el panel: no existe
  ninguna forma de hacerlo.
- Registro de llamadas o de intentos de llamada: no existe ni se muestra (FR-CONTACTS-014).
- Reenviar el aviso al device tras un ack `error` o pedirle que vuelva a sincronizar la agenda.
- Actualización automática de la página: el estado se lee al abrir la página y tras guardar; para ver un ack
  posterior, la persona del panel vuelve a cargar la página.
- Aviso al salir de la página con cambios sin guardar.
- Búsqueda o filtrado de contactos en la lista.
- La aplicación de la política en el device (locator y agente).
- Hora de las sincronizaciones y de los acks anteriores a este cambio: no se conoce y no se inventa.

## Definiciones

- **Última sincronización de la agenda** (`synced_at`): hora del server, en milisegundos desde la época Unix, en que
  el server aceptó el último `POST /contacts/{device}/sync` del device (`200`), también si traía `"contacts": []`.
  Un envío rechazado no la cambia. `null` si el server no ha aceptado ninguno desde este cambio.
- **Ack de la política**: un ack `ok` o `error` (por HTTP o por la conexión de comandos) que deja en ese estado un
  comando `UPDATE_CALL_POLICY` del device. Un ack repetido (FR-COMMAND-016) o rechazado no cuenta como ack nuevo.
- **Último ack de la política** (`last_ack`): de los acks de la política del device con hora conocida, el de hora más
  reciente: su resultado (`ok` o `error`) y la hora del server en que se aplicó. `null` si no hay ninguno.
- **Estado de aplicación** (`state`) de la política, según el comando `UPDATE_CALL_POLICY` más reciente del device
  (por `created_at` y, a igualdad, por `id`):
  - `APPLIED` (**aplicada**): ese comando está en `ok`.
  - `PENDING` (**pendiente**): ese comando está en `pending` o `sent`.
  - `ERROR` (**error al aplicar**): ese comando está en `error`.
  - `NONE` (**sin cambios enviados**): el device no tiene ningún `UPDATE_CALL_POLICY` (su política nunca ha cambiado).

## Rutas del panel

La cabecera de huella no se tiene en cuenta en ninguna: con o sin ella, la respuesta es la misma. Ninguna cambia
ningún dato.

### Política (`GET /policies/{device}/call`)

- **FR-CALLPANEL-001**: Para un device dado de alta (con huella o revocado), responde `200 OK` con la política
  guardada del device, en el mismo formato que la consulta del device (FR-CALLPOLICY-001), o con la política por
  defecto si no tiene ninguna (FR-CALLPOLICY-002).
- **FR-CALLPANEL-002**: Tras un `PUT /policies/{device}/call` aceptado, devuelve exactamente la política guardada, con
  los números permitidos en el mismo orden.

### Estado de aplicación (`GET /policies/{device}/call-state`)

```json
{ "state": "PENDING", "last_ack": { "status": "ok", "at": 1700000000000 } }
```

- **FR-CALLPANEL-003**: Para un device dado de alta (con huella o revocado), responde `200 OK` con un objeto con
  exactamente los campos `state` (estado de aplicación) y `last_ack` (último ack de la política: objeto con
  exactamente `status` y `at`, o `null`).
- **FR-CALLPANEL-004**: Un device sin ningún `UPDATE_CALL_POLICY` responde `{"state": "NONE", "last_ack": null}`.
- **FR-CALLPANEL-005**: Tras un cambio de política que crea un `UPDATE_CALL_POLICY` (FR-CALLPOLICY-010), `state` es
  `PENDING` hasta el ack de ese comando; también cuando el device lo recibe y queda en `sent`.
- **FR-CALLPANEL-006**: El ack `ok` del `UPDATE_CALL_POLICY` más reciente deja `state` en `APPLIED` y `last_ack` en
  `{"status": "ok", "at": <hora del server al aplicar el ack>}`; el ack `error` deja `state` en `ERROR` y `last_ack`
  con `status` `error` y su hora.
- **FR-CALLPANEL-007**: Un cambio de política posterior que crea un `UPDATE_CALL_POLICY` nuevo vuelve a poner `state`
  en `PENDING` y conserva `last_ack` (el del comando anterior). Un cambio que no crea comando (FR-CALLPOLICY-010 y
  011) no cambia ni `state` ni `last_ack`.
- **FR-CALLPANEL-008**: El ack de un `UPDATE_CALL_POLICY` que no es el más reciente cambia `last_ack` pero no `state`.
- **FR-CALLPANEL-009**: Un ack repetido no cambia la hora de `last_ack`; un ack rechazado (`400`, `401`, `404`, `409`
  o los casos de FR-WS-015) y los acks de comandos de otro tipo (`REQUEST_LOCATION`, `LOCK`, `UNLOCK`,
  `RELOAD_LOCK_SCHEDULES`) no cambian ni `state` ni `last_ack`.
- **FR-CALLPANEL-010**: Un comando `UPDATE_CALL_POLICY` que quedó en `ok` o `error` antes de este cambio cuenta para
  `state`, pero no da `last_ack` (su hora no se conoce).

### Foto de la agenda (`GET /contacts/{device}`)

```json
{ "synced_at": 1700000000000, "contacts": [ { "name": "Ana Ejemplo", "number": "+15555550101" } ] }
```

- **FR-CALLPANEL-011**: Para un device dado de alta (con huella o revocado), responde `200 OK` con un objeto con
  exactamente los campos `synced_at` (última sincronización de la agenda) y `contacts` (la foto de la agenda: cada
  contacto con exactamente `name` y `number`, tal como llegaron y en el orden en que llegaron, repetidos incluidos).
- **FR-CALLPANEL-012**: Un device que nunca ha enviado la foto de la agenda responde
  `{"synced_at": null, "contacts": []}`.
- **FR-CALLPANEL-013**: Cada envío de la foto aceptado fija `synced_at` en la hora del server en que se aceptó y
  `contacts` en la lista de ese envío; un envío con `"contacts": []` fija `synced_at` y deja `contacts` vacía. Un
  envío rechazado no cambia ni `synced_at` ni `contacts`.

### Comunes

- **FR-CALLPANEL-014**: La respuesta de cada ruta solo contiene datos del device de la ruta, nunca los de otro.
- **FR-CALLPANEL-015**: Un `{device}` que no existe recibe `404 Not Found` en las tres rutas.
- **FR-CALLPANEL-016**: Si la base de datos falla, las tres rutas responden `503 Service Unavailable`.
- **FR-CALLPANEL-017**: Registrar la hora de un ack o de una sincronización no cambia el último contacto del device.

## Página de la política de llamadas

`GET /call-policy/{device}` en el panel devuelve la página. La página usa las rutas anteriores y
`PUT /policies/{device}/call` para guardar.

### Navegación y carga

- **FR-CALLPANEL-018**: El mapa de un device tiene un enlace «Política de llamadas» que abre la página de la política
  de llamadas de ese device; la página tiene un enlace que vuelve al mapa del device.
- **FR-CALLPANEL-019**: Mientras carga la política, la foto de la agenda y el estado, la página indica que está
  cargando y no muestra el formulario.
- **FR-CALLPANEL-020**: Si el device no existe, la página dice que el device no existe y no muestra formulario ni
  estado.
- **FR-CALLPANEL-021**: Si la carga falla (error del server o de red), la página muestra un mensaje de error que lo
  dice y no muestra el formulario, de modo que no se puede guardar sobre una política que no se ha leído.

### Formulario

- **FR-CALLPANEL-022**: La página muestra el modo guardado seleccionado entre tres opciones excluyentes, cada una con
  su código: «Sin restricción (`OFF`)», «Solo contactos de la agenda (`ALL_CONTACTS`)» y «Solo números permitidos
  (`EXPLICIT_LIST`)».
- **FR-CALLPANEL-023**: La página muestra un campo «Región por defecto» con la región guardada.
- **FR-CALLPANEL-024**: La página lista cada contacto de la foto de la agenda, en su orden, con su nombre, su número y
  una casilla. La casilla está marcada si el número del contacto está entre los números permitidos guardados.
- **FR-CALLPANEL-025**: Marcar la casilla de un contacto añade su número a los números permitidos; desmarcarla lo
  quita. Lo que se permite es el número: todas las casillas de contactos con ese mismo número se marcan o desmarcan a
  la vez.
- **FR-CALLPANEL-026**: Los números permitidos que no están en la foto de la agenda se listan aparte, como «Otros
  números permitidos», cada uno con un botón para quitarlo.
- **FR-CALLPANEL-027**: Un campo y un botón «Añadir» permiten escribir un número concreto. Un número E.164 (regla de
  `contact-sync`) que no está ya entre los números permitidos se añade: si está en la foto de la agenda, se marcan sus
  casillas; si no, aparece en «Otros números permitidos». Un número que ya está permitido no se añade dos veces. Un
  número que no es E.164 (p. ej. `600 000 000`, `+0123`) no se añade y la página muestra un mensaje que lo dice.
- **FR-CALLPANEL-028**: Con 1000 números permitidos, la página no añade ninguno más y muestra un mensaje que dice que
  se alcanzó el máximo.
- **FR-CALLPANEL-029**: Las casillas, «Otros números permitidos» y «Añadir» están disponibles en los tres modos. Con
  un modo distinto de `EXPLICIT_LIST`, la página dice junto a ellos que los números permitidos solo cuentan en el
  modo «Solo números permitidos».
- **FR-CALLPANEL-030**: Sin contactos en la foto de la agenda, la página dice que el device no ha sincronizado su
  agenda (`synced_at` `null`) o que la agenda sincronizada está vacía (`synced_at` con valor), y el resto del
  formulario sigue disponible.
- **FR-CALLPANEL-031**: La página no tiene ningún control para añadir, quitar o editar contactos de la agenda ni sus
  nombres o números: marcar, desmarcar, añadir o quitar números permitidos y guardar no cambian la foto de la agenda.

### Guardar

- **FR-CALLPANEL-032**: El botón «Guardar» envía la política de la página: el modo seleccionado, los números
  permitidos sin repetidos y la región por defecto. Hasta pulsarlo, ningún cambio del formulario se envía.
- **FR-CALLPANEL-033**: Si la región por defecto no son dos letras mayúsculas ASCII (p. ej. `es`, `ESP`, `E1`, vacía),
  la página no envía nada y muestra un mensaje que lo dice.
- **FR-CALLPANEL-034**: Si el server acepta la política, la página dice que se guardó, muestra la política guardada y
  vuelve a leer el estado de aplicación y el último ack.
- **FR-CALLPANEL-035**: Si el server rechaza la política o falla (error del server o de red), la página muestra un
  mensaje de error que dice que no se guardó, y el formulario conserva lo que la persona del panel había elegido.
- **FR-CALLPANEL-036**: Mientras se guarda, el botón «Guardar» no se puede volver a pulsar.

### Estado

- **FR-CALLPANEL-037**: La página muestra el estado de aplicación con el texto «Aplicada» (`APPLIED`), «Pendiente»
  (`PENDING`), «Error al aplicar» (`ERROR`) o «Sin cambios enviados» (`NONE`).
- **FR-CALLPANEL-038**: La página muestra la última sincronización de la agenda como fecha y hora locales del
  navegador (`DD/MM/AAAA HH:MM`) junto al número de contactos de la foto, o «Nunca» si `synced_at` es `null`.
- **FR-CALLPANEL-039**: La página muestra el último ack de la política como «Correcto» (`ok`) o «Error» (`error`) con
  su fecha y hora locales del navegador (`DD/MM/AAAA HH:MM`), o «Ninguno» si `last_ack` es `null`.

## Listeners

- **FR-CALLPANEL-040**: La página `GET /call-policy/{device}`, `GET /policies/{device}/call-state` y
  `GET /contacts/{device}` solo existen en el panel: en el device API reciben `404 Not Found`, con o sin cabecera de
  huella. `GET /policies/{device}/call` existe en los dos listeners; `PUT /policies/{device}/call` sigue solo en el
  panel (FR-CALLPOLICY-016, ampliado).
- **FR-CALLPANEL-041**: Ninguna ruta de ningún listener permite al panel cambiar la foto de la agenda:
  `POST /contacts/{device}/sync` sigue recibiendo `404` en el panel (FR-CONTACTS-012) y `GET /contacts/{device}` no
  admite otros métodos.

## Supresión

- **FR-CALLPANEL-042**: La supresión de un device borra también la hora de su última sincronización de la agenda y
  las horas de sus acks de la política: un `device add` posterior con el mismo id responde
  `{"synced_at": null, "contacts": []}` y `{"state": "NONE", "last_ack": null}`.

## Documentación

- **FR-CALLPANEL-043**: `server/README.md` documenta la página y las tres rutas del panel con su listener, los campos
  de cada respuesta y cuándo son `null`, los cuatro valores del estado de aplicación y cuándo se da cada uno, y cada
  código de respuesta con su causa, con valores de ejemplo evidentes.

## Flujos

- **Éxito**: la persona del panel abre el mapa del device y pulsa «Política de llamadas». Ve «Sin restricción
  (`OFF`)», región `ES`, los dos contactos de la agenda sin marcar, «Sin cambios enviados», la última sincronización
  con «2 contactos» y último ack «Ninguno». Elige «Solo números permitidos», marca «Ana Ejemplo», añade `+15555550199`
  y guarda: la página dice que se guardó y el estado pasa a «Pendiente». El device confirma el aviso con un ack `ok`;
  al volver a cargar la página, el estado es «Aplicada» y el último ack «Correcto» con su hora.
- **Número inválido**: escribe `600 000 000` y pulsa «Añadir»: la página dice que no es un número E.164 y no lo
  añade.
- **Región inválida**: escribe `es` y guarda: la página dice que la región no es válida y no envía nada.
- **Error al guardar**: el server no responde; la página dice que no se guardó y conserva la selección.
- **Agenda sin sincronizar**: la página dice que el device no ha sincronizado su agenda y la última sincronización es
  «Nunca»; los números concretos se pueden añadir igualmente.

## Criterios de aceptación

1. `GET /policies/{device}/call` en el panel devuelve la política por defecto para un device sin política y la
   guardada tras un `PUT`, con los números en orden; `PUT` en el device API sigue recibiendo `404` o `405`.
2. `GET /policies/{device}/call-state` devuelve `NONE` y `null` sin comandos; `PENDING` tras un cambio, también con
   el comando en `sent`; `APPLIED` y `last_ack` `ok` con la hora del ack tras el ack `ok`; `ERROR` tras un ack
   `error`; `PENDING` con el `last_ack` anterior tras un cambio nuevo; un ack repetido no cambia la hora.
3. `GET /contacts/{device}` devuelve `{"synced_at": null, "contacts": []}` sin envíos, y la foto en orden con la hora
   del último envío aceptado; un envío rechazado no cambia nada.
4. Un device inexistente recibe `404` en las tres rutas y la página dice que no existe; las tres rutas y la página
   reciben `404` en el device API.
5. Prueba de navegador: el mapa enlaza a la página; la página muestra el modo, la región y los contactos marcados
   según la política guardada, el estado, la última sincronización y el último ack con los textos de FR-CALLPANEL-037
   a 039.
6. Prueba de navegador: marcar un contacto, añadir un número concreto, elegir `EXPLICIT_LIST` y guardar deja guardada
   esa política (comprobada con `GET /policies/{device}/call`) y el estado en «Pendiente»; un número no E.164 o una
   región inválida muestran un mensaje y no se guardan.
7. La página no tiene ningún control que cambie la agenda; tras guardar, `GET /contacts/{device}` devuelve la misma
   foto que antes.
8. La supresión de un device borra la hora de sincronización y las de los acks.
9. Los tests usan ids, huellas, nombres y números de ejemplo evidentes; el repo no contiene datos reales.
