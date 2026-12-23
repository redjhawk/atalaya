# Locator: sincronización de la agenda

Origen: issue #132 (padre #118), sobre #131 (`docs/specifications/contact-sync/functional.md`, `FR-CONTACTS`, y
`docs/specifications/call-policy/functional.md`, `FR-CALLPOLICY`), ya en `main`. Alcance de `SCOPE.md` («Políticas de
uso»): el locator sincroniza con el server los nombres y números E.164 de la agenda, y nada más de ella. Depende del
servicio de ubicación (`FR-FGSERVICE`) y del id del device (`FR-OFFQUEUE-023`). Decisión de identidad:
`docs/adr/0003-device-mtls-behind-cloudflare.md`.

Nota para las etapas siguientes: la issue pide normalizar con libphonenumber, que no está en
`apps/locator/gradle/libs.versions.toml`. Según la issue, si hace falta una dependencia nueva el cambio queda
bloqueado hasta que un humano la añada al catálogo de versiones.

## Propósito

El locator envía al server la **foto de la agenda** del device (cada contacto con su nombre y sus números en E.164)
cuando la agenda cambia, al arrancar y de forma periódica, para que la política de llamadas en modo `ALL_CONTACTS`
trabaje con los contactos actuales. No lee ni envía nada más de la agenda.

## Actores

- **Persona del device**: añade, cambia o borra contactos en la agenda de Android; no ve nada nuevo en el locator.
- **Locator**: lee la agenda, normaliza los números y envía la foto con `POST /contacts/{device}/sync`.
- **Server**: guarda la foto (`FR-CONTACTS`, sin cambios) y entrega la política de llamadas con
  `GET /policies/{device}/call` (`FR-CALLPOLICY`, sin cambios), de la que el locator toma la región por defecto.
- **Operador**: concede `READ_CONTACTS` al desplegar y comprueba la sincronización con la lista manual.

## Alcance

- Lectura de la agenda de Android: solo el nombre de cada contacto y sus números de teléfono.
- Normalización de cada número a E.164 con la región por defecto de la política de llamadas.
- Envío de la foto al arrancar el servicio de ubicación, tras un cambio de la agenda y cada 24 horas.
- Reintento cuando el envío falla (sin red, sin respuesta o respuesta distinta de `200`).
- Permiso `READ_CONTACTS` en el manifiesto y documentación en `apps/locator/README.md`.

## Exclusiones

- Cambios en el server, en su contrato o en el agente. Que el agente conceda y vuelva a conceder `READ_CONTACTS` es
  otra issue; aquí el operador lo concede a mano.
- Aplicar la política de llamadas (permitir o rechazar llamadas) y atender el comando `UPDATE_CALL_POLICY`: otras
  issues de #118.
- Correos, notas, fotos, direcciones, grupos, empresa, cumpleaños, tipo o etiqueta del número, favoritos, cuentas,
  ni ningún otro dato de la agenda: no se leen ni se envían.
- Registro de llamadas o de intentos de llamada: no se lee ni se envía.
- Mostrar la agenda, la foto o el estado de la sincronización en la pantalla de estado o en la notificación del
  servicio.
- Guardar en el locator una copia de la agenda o de la foto enviada.
- Pedir permisos o confirmaciones a la persona del device.

## Definiciones

- **Agenda**: los contactos de Android del device (todas sus cuentas).
- **Sincronización de la agenda**: un envío de la foto de la agenda por el locator con
  `POST /contacts/{device}/sync`, con el cuerpo `{"contacts": [{"name": …, "number": …}, …]}` de `FR-CONTACTS`.
- **Entrada**: un par nombre y número E.164 de la foto. Un contacto con varios números da una entrada por número.
- **Región por defecto vigente**: la `default_region` de la última política de llamadas que el locator obtuvo con
  `GET /policies/{device}/call` con respuesta `200`; `ES` si nunca la obtuvo.

## Lectura de la agenda

- **FR-LOCCONTACTS-001**: De cada contacto, el locator lee solo su nombre visible y sus números de teléfono. El cuerpo
  enviado tiene solo el campo `contacts` y cada entrada solo los campos `name` y `number`.
- **FR-LOCCONTACTS-002**: Un contacto con varios números válidos da una entrada por cada número, todas con el mismo
  nombre.
- **FR-LOCCONTACTS-003**: Un contacto sin ningún número válido (sin números, o con números que no se pueden
  normalizar) no da ninguna entrada.
- **FR-LOCCONTACTS-004**: El nombre se envía sin espacios al principio ni al final. Un contacto sin nombre visible, o
  con un nombre vacío o solo de espacios, usa como nombre el número E.164 de cada entrada. Un nombre de más de 100
  caracteres se envía con sus 100 primeros caracteres.
- **FR-LOCCONTACTS-005**: Dos entradas con el mismo nombre y el mismo número E.164 (del mismo contacto o de contactos
  distintos) se envían una sola vez.
- **FR-LOCCONTACTS-006**: Las entradas se envían ordenadas por nombre y, con el mismo nombre, por número. Si hay más de
  5000, se envían las 5000 primeras de ese orden y las demás no.

## Normalización a E.164

- **FR-LOCCONTACTS-007**: Cada número se normaliza a E.164 (`+` y de 2 a 15 dígitos, el primero distinto de `0`) con
  la región por defecto vigente para los números sin prefijo internacional. Ej. con región `ES`: `600 000 001` →
  `+34600000001`, `+1 555-555-0101` → `+15555550101`, `0034 600 000 002` → `+34600000002`.
- **FR-LOCCONTACTS-008**: Un número se puede normalizar cuando se interpreta como número de teléfono con una longitud
  posible para su país; no hace falta que el número esté asignado, así que los números de ejemplo como
  `+15555550101` se envían. Un número que no se puede normalizar (p. ej. `abc`, `12`, un código de servicio como
  `*123#`) no se envía y no impide enviar las demás entradas. En este documento, «número válido» es uno que se puede
  normalizar.
- **FR-LOCCONTACTS-009**: Antes de leer la agenda, cada sincronización pide la política con
  `GET /policies/{device}/call`. Con respuesta `200`, su `default_region` pasa a ser la región por defecto vigente y se
  conserva tras reiniciar el locator o el device. Con cualquier otro resultado, la sincronización sigue con la región
  por defecto vigente.

## Cuándo se sincroniza

- **FR-LOCCONTACTS-010**: Al arrancar el servicio de ubicación (también tras arrancar el device o tras morir el
  proceso), el locator hace una sincronización.
- **FR-LOCCONTACTS-011**: Tras un cambio en la agenda (contacto añadido, cambiado o borrado), el locator hace una
  sincronización cuando han pasado 10 s sin otro cambio: varios cambios seguidos dan un solo envío, con la agenda tal
  como queda tras el último.
- **FR-LOCCONTACTS-012**: El locator hace una sincronización cuando pasan 24 horas desde la última sincronización
  aceptada (respuesta `200`), aunque la agenda no haya cambiado.
- **FR-LOCCONTACTS-013**: Cada sincronización lee la agenda en el momento del envío, también en un reintento: nunca
  envía una foto leída antes.
- **FR-LOCCONTACTS-014**: Nunca hay dos sincronizaciones a la vez: un motivo que llega con una en curso da una
  sincronización más cuando esta termina, no varias.

## Fallos y reintento

- **FR-LOCCONTACTS-015**: Una sincronización falla si no hay red, no hay respuesta o la respuesta no es `200`. Tras un
  fallo, el locator reintenta con una espera creciente: 30 s tras el primero, doblando en cada fallo seguido hasta un
  máximo de 30 min. Una sincronización aceptada vuelve la espera a 30 s.
- **FR-LOCCONTACTS-016**: Con un reintento pendiente, al volver la red el locator sincroniza en seguida, sin esperar a
  que acabe la espera.
- **FR-LOCCONTACTS-017**: Un cambio de la agenda con un reintento pendiente da la sincronización de FR-LOCCONTACTS-011,
  que sustituye al reintento.
- **FR-LOCCONTACTS-018**: Sin el permiso `READ_CONTACTS`, el locator no lee la agenda ni hace ningún envío a
  `/contacts/{device}/sync` (nunca envía una lista vacía por falta de permiso) y no reintenta. Si el permiso se concede
  después, sincroniza en el siguiente motivo de FR-LOCCONTACTS-010 o FR-LOCCONTACTS-012.
- **FR-LOCCONTACTS-019**: Con el permiso concedido y la agenda sin ninguna entrada, el locator envía
  `{"contacts": []}`.

## Privacidad

- **FR-LOCCONTACTS-020**: Ningún nombre ni número de la agenda aparece en los logs del locator, ni en mensajes de
  error.
- **FR-LOCCONTACTS-021**: El locator no guarda en su almacenamiento ninguna copia de la agenda ni de la foto enviada;
  solo la región por defecto vigente y lo necesario para saber cuándo toca la siguiente sincronización.

## Lo que la sincronización no toca

- **FR-LOCCONTACTS-022**: El rastreo continuo, los fixes one-shot, la cola offline, la conexión de comandos y el kiosko
  de reloj siguen funcionando igual con la sincronización en curso, fallando o sin permiso. Los envíos de la agenda no
  entran en la cola offline.

## Permisos

- **FR-LOCCONTACTS-023**: El manifiesto final añade a la lista de FR-FGSERVICE-007 (con las ampliaciones ya aceptadas)
  exactamente `READ_CONTACTS`, y ninguno más; FR-FGSERVICE-008 sigue igual (en particular, ni `READ_CALL_LOG` ni
  `WRITE_CONTACTS`). El test de FR-FGSERVICE-009 acepta `READ_CONTACTS` y sigue fallando con cualquier otro permiso
  fuera de la lista. El operador lo concede con root al desplegar (comando en `apps/locator/README.md`).

## Documentación

- **FR-LOCCONTACTS-024**: `apps/locator/README.md` describe la sincronización de la agenda: qué se lee y qué no, la
  normalización con la región por defecto de la política, cuándo se envía (arranque, cambio con 10 s de calma, cada
  24 horas), el reintento, el comportamiento sin permiso, el comando root para conceder `READ_CONTACTS`, y añade a la
  lista de comprobación manual en el device de referencia: añadir un contacto con dos números y comprobar que la foto
  del server tiene las dos entradas; borrar un contacto y comprobar que desaparece; un cambio sin red que se envía al
  volver la red. Con valores de ejemplo evidentes.

## Flujos

- **Contacto nuevo**: la persona del device añade «Ana Ejemplo» con `600 000 001` y `+1 555-555-0101`. 10 s después, el
  locator pide la política (región `ES`) y envía la agenda entera, con las entradas `+34600000001` y `+15555550101` de
  «Ana Ejemplo»; el server responde `200`.
- **Sin red**: con el device en modo avión, la persona del device borra un contacto. El envío falla y se reintenta a
  los 30 s, 60 s…; al volver la red se envía en seguida la agenda sin ese contacto.
- **Periódica**: sin cambios en la agenda, 24 horas después de la última sincronización aceptada el locator vuelve a
  enviar la agenda.

## Estados vacíos y errores

- Agenda vacía con permiso: se envía `{"contacts": []}` (FR-LOCCONTACTS-019).
- Sin permiso: no se envía nada; no hay mensaje para la persona del device (FR-LOCCONTACTS-018).
- Sin alta, sin red o error del server: reintento con espera creciente (FR-LOCCONTACTS-015); sin mensaje para la
  persona del device.
- Política no disponible: se usa la región por defecto vigente, `ES` si nunca se obtuvo (FR-LOCCONTACTS-009).

## Criterios de aceptación

Tests de JVM con una agenda falsa, el reloj sustituible y un servidor HTTP local de prueba:

1. Campos: con contactos que en la agenda falsa tienen también correo, notas, foto y dirección, el cuerpo recibido por
   el servidor de prueba tiene solo `contacts` y cada entrada solo `name` y `number` (FR-LOCCONTACTS-001).
2. Varios números: un contacto con dos números válidos y uno inválido da dos entradas con su nombre; uno sin números
   válidos no da ninguna (FR-LOCCONTACTS-002, 003, 008).
3. Normalización: los ejemplos de FR-LOCCONTACTS-007 con región `ES`; con la política del servidor de prueba en región
   `US`, `555 555 0101` se envía como `+15555550101`; sin política disponible se usa la última obtenida o `ES`
   (FR-LOCCONTACTS-007, 009).
4. Nombres: sin nombre, solo espacios y más de 100 caracteres, como en FR-LOCCONTACTS-004; entradas repetidas una vez;
   orden y límite de 5000 de FR-LOCCONTACTS-005 y 006.
5. Momentos: un envío al arrancar; tres cambios con menos de 10 s entre ellos dan un solo envío con la agenda final;
   un envío a las 24 horas de la última aceptada (FR-LOCCONTACTS-010 a 014).
6. Reintento sin red: con el servidor de prueba caído o respondiendo `503`, reintentos a los 30 s, 60 s, 120 s… hasta
   30 min con el reloj sustituible; el reintento lleva la agenda actual; con la red de vuelta se envía en seguida; tras
   un `200` la espera vuelve a 30 s (FR-LOCCONTACTS-013, 015, 016, 017).
7. Sin permiso: ninguna petición a `/contacts/{device}/sync`; con permiso y agenda vacía, `{"contacts": []}`
   (FR-LOCCONTACTS-018, 019).
8. Ningún nombre ni número de la agenda falsa aparece en los logs capturados (FR-LOCCONTACTS-020).
9. El test del manifiesto acepta además `READ_CONTACTS` y sigue fallando con cualquier otro permiso fuera de la lista
   (FR-LOCCONTACTS-023).
10. Los tests usan ids, huellas, nombres y números de ejemplo evidentes; el repo no contiene datos reales.
