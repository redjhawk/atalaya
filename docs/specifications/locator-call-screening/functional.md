# Locator: aplicación de la política de llamadas

Origen: issue #133 (padre #118), sobre #131 (`docs/specifications/call-policy/functional.md`, `FR-CALLPOLICY`, y
`docs/specifications/contact-sync/functional.md`, `FR-CONTACTS`). Alcance: «lista blanca de llamadas celulares
(salientes y entrantes)… No se registra qué llamadas se hacen o se intentan. Emergencias y SOS siempre disponibles»
(`SCOPE.md`). Depende de la conexión de comandos del locator (#32), del servicio de ubicación (`FR-FGSERVICE`) y del id
del device (`FR-OFFQUEUE-023`). **Toca emergencias: requiere revisión humana.**

## Propósito

El locator aplica en el device la política de llamadas que fija la persona del panel: corta las llamadas celulares
salientes y rechaza sin sonar las entrantes cuyo número no está permitido. Decide con la **política guardada** y la
**agenda del device**, sin red. Las llamadas de emergencia nunca se cortan. El locator no guarda ni envía ningún
registro de llamadas ni de intentos.

## Actores

- **Persona del device**: hace y recibe llamadas; ve que una saliente no permitida no llega a establecerse y no oye
  las entrantes rechazadas.
- **Locator**: guarda la política, decide cada llamada y confirma `UPDATE_CALL_POLICY`.
- **Server**: entrega la política (`GET /policies/{device}/call`) y el comando `UPDATE_CALL_POLICY` (contrato de #131,
  sin cambios).
- **Operador**: al desplegar, concede al locator con root el rol de Android que filtra llamadas y el permiso de leer
  la agenda, y lo comprueba con la lista manual.

## Alcance

- Decisión de cada llamada celular saliente y entrante según la política guardada.
- Política guardada en el device, obtenida del server al arrancar y al recibir `UPDATE_CALL_POLICY`, con su ack.
- Normalización a E.164 con la región por defecto de la política.
- Llamadas de emergencia fuera de toda restricción.
- Permiso de leer la agenda en el manifiesto y documentación en `apps/locator/README.md`.

## Exclusiones

- Cambios en el server, en su contrato o en el agente. #197 tampoco limita las regiones que acepta el server
  (FR-CALLPOLICY-007 sigue igual) ni compara números por sus dígitos nacionales cuando no se pueden normalizar. Que el agente conceda y vuelva a conceder el rol y el permiso
  nuevos es otra issue; aquí el operador los concede a mano (FR-CALLSCREEN-024).
- Enviar la foto de la agenda al server (`POST /contacts/{device}/sync`): otra issue. Este cambio no la envía ni la usa.
- Elegir el modo al activar la restricción (`ALL_CONTACTS` por defecto): es de quien fija la política en el panel; el
  locator aplica el modo que recibe.
- Llamadas que no son celulares (apps de mensajería, VoIP) y SMS.
- Mensajes, avisos o pantallas propias del locator al cortar o rechazar una llamada: la persona del device solo ve lo
  que Android muestra.
- Lo que Android anote en su propio historial de llamadas.
- Llamadas del SOS: el SOS aún no existe; cuando exista, su especificación dirá cómo convive con la política.
- Mostrar la política en la pantalla de estado o en la notificación del servicio.

## Definiciones

- **Política guardada** (*saved call policy*): la última política de llamadas que el locator obtuvo con una respuesta
  `200` de `GET /policies/{device}/call`, en su almacenamiento privado, con la forma de `FR-CALLPOLICY` (`mode`,
  `allowed_numbers`, `default_region`). Sin política guardada, o con un fichero ilegible, cuenta la política por
  defecto (`OFF`, sin números permitidos, región `ES`).
- **Restricción activa**: la política guardada tiene modo `ALL_CONTACTS` o `EXPLICIT_LIST`.
- **Agenda del device**: los contactos de la app de contactos de Android en el device en el momento de la llamada, con
  todos los números de cada contacto. No es la foto de la agenda del server.
- **Número normalizado**: un número convertido a E.164 con la región por defecto de la política guardada: los que ya
  traen prefijo internacional se convierten sin ella (p. ej. `+34 600 00 00 00` → `+34600000000`), los nacionales
  con ella, según el plan de numeración de esa región (p. ej. `600 00 00 00` con `ES` → `+34600000000`;
  `(555) 555-0101` con `US` → `+15555550101`; `03-1234-5678` con `JP` → `+81312345678`). Un número que no se puede
  convertir a un número E.164 con una longitud posible en esa región no tiene número normalizado.
- **Número permitido** (en el locator): en `EXPLICIT_LIST`, un número normalizado igual a uno de `allowed_numbers`; en
  `ALL_CONTACTS`, un número normalizado igual al número normalizado de algún número de algún contacto de la agenda del
  device.
- **Número oculto** (*hidden number*): llamada entrante sin número de llamante: oculto, privado, desconocido o
  restringido.
- **Número de emergencia**: el que Android reconoce como de emergencia para la SIM y el país del device en ese momento
  (p. ej. `112`).
- **Ventana de devolución de emergencia** (#196): las 2 horas siguientes al momento en que se marca una llamada saliente
  a un número de emergencia, durante las que ninguna entrante se rechaza.

## Decisión de cada llamada

- **FR-CALLSCREEN-001**: Con la política guardada en `OFF`, ninguna llamada saliente ni entrante se corta ni se
  rechaza.
- **FR-CALLSCREEN-002**: Con la restricción activa, una llamada saliente a un número permitido se establece como sin
  política; una a un número que no es permitido (incluido uno sin número normalizado) se corta antes de que suene en el
  destino.
- **FR-CALLSCREEN-003**: Con la restricción activa, una llamada entrante de un número permitido suena como sin
  política; una de un número que no es permitido (incluido uno sin número normalizado) se rechaza sin que el device
  suene, vibre ni muestre la pantalla de llamada.
- **FR-CALLSCREEN-004**: Con la restricción activa, una llamada entrante con número oculto se rechaza como en
  FR-CALLSCREEN-003.
- **FR-CALLSCREEN-005**: En `ALL_CONTACTS`, todos los números de un contacto con varios números son permitidos. Un
  número de la agenda sin número normalizado se ignora: no permite ninguna llamada.
- **FR-CALLSCREEN-006**: En `ALL_CONTACTS` cuenta la agenda del device en el momento de la llamada: un contacto añadido
  permite sus llamadas desde la siguiente llamada, y uno borrado deja de permitirlas, sin red ni ninguna acción más.
- **FR-CALLSCREEN-007**: En `EXPLICIT_LIST` solo cuentan los números permitidos de la política: un número de la agenda
  del device que no está en `allowed_numbers` no es permitido.
- **FR-CALLSCREEN-008**: El número de la llamada y los de la agenda se normalizan con la región por defecto de la
  política guardada: con `ES`, una llamada al `600 00 00 00` y un permitido `+34600000000` coinciden; con `FR`, el mismo
  número marcado no coincide con ese permitido.
- **FR-CALLSCREEN-009**: Las decisiones se toman sin red, sin conexión de comandos y sin ninguna petición al server,
  también con los datos móviles y el WiFi desactivados.
- **FR-CALLSCREEN-026** (#197): Un número con prefijo internacional (`+` o `00`) se normaliza igual con cualquier
  región por defecto, también con una que el locator no sabe leer en formato nacional (p. ej. `JP`): con `EXPLICIT_LIST`
  y región `JP`, una llamada saliente a `+34 600 00 00 01` y una entrante de `0034600000001` con el permitido
  `+34600000001` se establecen y suenan.
- **FR-CALLSCREEN-027** (#197): Un número nacional se normaliza con cualquier región por defecto que sea un código de
  país ISO 3166-1 alfa-2 con plan de numeración propio, no solo con `ES`, `FR`, `PT`, `GB`, `US` y `CA`: con
  `EXPLICIT_LIST`, región `JP` y el permitido `+81312345678`, una llamada saliente a `03-1234-5678` se establece y
  una a `03-1234-5679` se corta.
- **FR-CALLSCREEN-028** (#197): En las regiones cuyos números nacionales tienen varias longitudes, cada longitud
  posible en esa región se normaliza, con o sin el prefijo nacional (*trunk*, p. ej. el `0` de `GB` y `FR`): con
  `GB`, `01632 960 001` → `+441632960001` y `016977 0123` → `+44169770123`. En `ALL_CONTACTS` con región `GB`, un
  contacto con el número `016977 0123` permite una llamada entrante de `+44169770123`.
- **FR-CALLSCREEN-029** (#197): Un número nacional cuya longitud no es posible en la región por defecto (p. ej.
  `600 00 00` con `ES`), o leído con una región por defecto que no tiene plan de numeración (p. ej. `ZZ`, que el
  server acepta por tener dos letras), no tiene número normalizado: con la restricción activa la llamada se corta o se
  rechaza (FR-CALLSCREEN-002, FR-CALLSCREEN-003), también si coincide en dígitos con la parte nacional de un número
  permitido o de un contacto; con esa región los números con prefijo internacional siguen FR-CALLSCREEN-026.
- **FR-CALLSCREEN-030** (#197): La normalización comprueba solo que la longitud sea posible en la región, no que el
  número esté asignado: `(555) 555-0101` con `US` sigue normalizándose a `+15555550101`, y los ejemplos de
  FR-CALLSCREEN-008 dan el mismo resultado que antes.

## Emergencias

- **FR-CALLSCREEN-010**: Una llamada saliente a un número de emergencia se establece siempre, en cualquier modo, esté o
  no en los números permitidos o en la agenda, y aunque la política guardada sea ilegible.
- **FR-CALLSCREEN-011** (modificado en #196): Durante las 2 horas siguientes al momento en que se marca una llamada
  saliente a un número de emergencia (la ventana de devolución de emergencia), ninguna llamada entrante se rechaza, en
  ningún modo y tampoco con número oculto, para que los servicios de emergencia puedan devolver la llamada. La ventana
  cuenta desde que se marca, no desde que se cuelga, y no necesita ningún permiso nuevo (FR-CALLSCREEN-024 sigue
  igual): una llamada de emergencia de más de 2 horas no deja ventana al colgar. Pasadas las 2 horas, las entrantes
  vuelven a decidirse con la política guardada (FR-CALLSCREEN-003, FR-CALLSCREEN-004).
- **FR-CALLSCREEN-031** (#196): Otra llamada saliente a un número de emergencia marcada dentro de la ventana la
  reinicia: la ventana pasa a durar 2 horas desde ese nuevo momento, no se suma a la anterior.
- **FR-CALLSCREEN-032** (#196): La ventana de devolución de emergencia se conserva tras reiniciar el locator (también
  tras morir el proceso) o el device: si al volver a arrancar aún no han pasado 2 horas desde que se marcó, las
  entrantes siguen sin rechazarse hasta ese momento; si ya han pasado, se deciden con la política guardada. Para ello
  el locator guarda solo la hora a la que termina la ventana: ni el número, ni el sentido, ni la hora de la llamada,
  ni ningún otro dato. Esa hora no se envía al server ni a ningún otro destino, no aparece en los logs y se borra
  cuando termina la ventana (como muy tarde, la primera vez que el locator la encuentra vencida).
- **FR-CALLSCREEN-012**: Si la decisión de una llamada falla (p. ej. no se puede leer la agenda), una saliente a un
  número de emergencia se establece igualmente; el resto de llamadas siguen la regla de FR-CALLSCREEN-021.

## Política guardada

- **FR-CALLSCREEN-013**: Al arrancar el servicio de ubicación (también tras arrancar el device o tras morir el
  proceso), el locator decide las llamadas con la política guardada desde el primer momento, sin esperar a la red.
  Después pide su política con `GET /policies/{device}/call`; si responde `200`, la guarda. Si no hay red, no está dado
  de alta o la respuesta no es `200`, sigue con la política guardada.
- **FR-CALLSCREEN-014**: Al recibir `UPDATE_CALL_POLICY`, por la conexión de comandos o en los pendientes que consulta
  al conectarse, el locator pide su política como en FR-CALLSCREEN-013. Si responde `200`, la guarda, la aplica a las
  llamadas siguientes y responde con un ack del `id` del comando: `ok`, o `error` si la política tiene la restricción
  activa y el locator no tiene el rol de Android que filtra llamadas (la política queda guardada igualmente). Si no
  responde `200`, conserva la política guardada y responde con un ack `error`.
- **FR-CALLSCREEN-015**: El ack va por la conexión de comandos o, si no está abierta, por HTTP, como los demás
  comandos. Un `UPDATE_CALL_POLICY` recibido otra vez con el mismo `id` no se aplica de nuevo: se responde con el mismo
  ack.
- **FR-CALLSCREEN-016**: La política guardada se conserva tras reiniciar el locator o el device y solo cambia con una
  respuesta `200` del server; una respuesta `200` que no tiene la forma de `FR-CALLPOLICY` no la cambia y cuenta como
  fallo de la petición.
- **FR-CALLSCREEN-017**: Una llamada que empieza después de guardar una política nueva se decide con la nueva; una
  llamada ya en curso no se corta por el cambio.

## Sin registro de llamadas

- **FR-CALLSCREEN-018**: El locator no guarda en ningún fichero ni base de datos ningún dato de una llamada o un
  intento de llamada (número, hora, dirección, decisión) ni ningún número de la agenda; solo guarda la política
  guardada y, como única excepción (#196), la hora a la que termina la ventana de devolución de emergencia mientras
  dura (FR-CALLSCREEN-032).
- **FR-CALLSCREEN-019**: El locator no envía al server ni a ningún otro destino ningún dato de una llamada o un intento
  de llamada ni ningún número de la agenda.
- **FR-CALLSCREEN-020**: Los logs del locator no contienen ningún número de teléfono ni nombre de contacto.

## Sin rol o sin permiso

- **FR-CALLSCREEN-021**: Sin el rol de Android que filtra llamadas, el locator no corta ni rechaza ninguna llamada y
  sigue funcionando igual en lo demás. Sin el permiso de leer la agenda, en `ALL_CONTACTS` ningún número de la agenda es
  permitido (se cortan y rechazan como no permitidos), y `EXPLICIT_LIST` y `OFF` funcionan igual.
- **FR-CALLSCREEN-022**: Al conceder el rol o el permiso con el servicio de ubicación ya en marcha, la siguiente
  llamada se decide con ellos, sin reiniciar el servicio.

## Lo que la política no toca

- **FR-CALLSCREEN-023**: El rastreo continuo, los fixes one-shot, la cola offline, la conexión de comandos y el kiosko
  de reloj siguen funcionando igual con cualquier política. Una llamada entrante permitida muestra su pantalla de
  llamada también con el kiosko visible (FR-KIOSK-027).

## Permisos

- **FR-CALLSCREEN-024**: El manifiesto final añade a la lista de FR-FGSERVICE-007 (con los de FR-KIOSK-026) exactamente
  `READ_CONTACTS`, y ninguno más; FR-FGSERVICE-008 sigue igual: ningún permiso de llamadas (`CALL_PHONE`,
  `READ_PHONE_STATE`, `READ_CALL_LOG`, `ANSWER_PHONE_CALLS`, `PROCESS_OUTGOING_CALLS`…). El operador concede con root
  al desplegar `READ_CONTACTS` y el rol o roles de Android que filtran llamadas (comandos en
  `apps/locator/README.md`).
  > **Cambio (2026-12-28, #151):** los avisos del modo antirrobo añaden `SEND_SMS`, `CALL_PHONE` y
  > `ANSWER_PHONE_CALLS` (FR-ANTIALERT-053), y la política de llamadas no corta las llamadas de un aviso
  > (FR-ANTIALERT-050). El filtrado de llamadas sigue sin usar esos permisos.

## Documentación

- **FR-CALLSCREEN-025**: `apps/locator/README.md` describe cómo aplica el locator la política de llamadas (modos,
  normalización con la región por defecto según el plan de numeración de cualquier región (#197), números ocultos, emergencias, la ventana de devolución de emergencia de 2 horas desde que se marca y su límite con llamadas más largas (#196), política guardada y cuándo se pide), que no
  guarda ni envía ningún registro de llamadas (salvo la hora de fin de la ventana, FR-CALLSCREEN-032), los comandos root para conceder el rol y `READ_CONTACTS`, y añade a la
  lista de comprobación manual en el device de referencia (Android 14): con `EXPLICIT_LIST` y sin red, una saliente a
  un número permitido se establece y una a otro se corta; una entrante de un número no permitido y una con número
  oculto no suenan; con `ALL_CONTACTS`, un contacto con dos números permite los dos; una llamada al número de
  emergencia de prueba que indique el operador se establece; y la política sigue aplicándose tras reiniciar el device
  sin red.

## Flujos

- **Lista explícita sin red**: la política guardada es `EXPLICIT_LIST` con `+34600000001`, región `ES`, y el device
  está sin datos. La persona del device marca `600 00 00 01`: la llamada se establece. Marca `600 00 00 02`: la
  llamada se corta sin sonar en el destino. Una llamada entrante de `+34600000002` no suena.
- **Toda la agenda**: la política es `ALL_CONTACTS`; un contacto tiene un móvil y un fijo. Llaman desde el fijo: suena.
  Llama un número oculto: no suena.
- **Emergencia**: con cualquier política, la persona del device marca `112`: la llamada se establece. Una entrante de
  un número no permitido o con número oculto en las 2 horas siguientes a marcar suena, también si la llamada duró más
  de 5 minutos y también si el device se reinició entretanto. Pasadas las 2 horas, se rechaza otra vez.
- **Cambio de política**: la persona del panel guarda `OFF`; el locator recibe `UPDATE_CALL_POLICY`, pide la política,
  la guarda y confirma con `ok`; la siguiente llamada a cualquier número se establece.

## Estados vacíos y errores

- Sin política guardada ni respuesta del server: política por defecto, `OFF`; ninguna llamada se corta.
- Sin red o sin alta al arrancar: el locator usa la política guardada; no hay mensaje para la persona del device.
- Un `UPDATE_CALL_POLICY` que no consigue la política: ack `error`, nada cambia.
- Sin el rol: ninguna llamada se corta; ack `error` de un `UPDATE_CALL_POLICY` con la restricción activa.

## Criterios de aceptación

Tests de JVM, sin device ni emulador, con fakes de la agenda, del detector de números de emergencia, del reloj y del
rol, y un servidor HTTP/WebSocket de prueba local:

1. Saliente: con `EXPLICIT_LIST`, permitido se establece y no permitido se corta; con `OFF`, todo se establece
   (FR-CALLSCREEN-001, FR-CALLSCREEN-002, FR-CALLSCREEN-007).
2. Entrante: permitido suena, no permitido y número oculto se rechazan con la restricción activa; con `OFF` suenan
   (FR-CALLSCREEN-003, FR-CALLSCREEN-004).
3. Agenda: en `ALL_CONTACTS`, los dos números de un contacto permiten llamadas; un número de la agenda no
   normalizable se ignora; un contacto añadido o borrado cuenta en la siguiente llamada (FR-CALLSCREEN-005,
   FR-CALLSCREEN-006).
4. Región: los casos de FR-CALLSCREEN-008 con `ES` y `FR`, números con y sin prefijo internacional, y un número sin
   número normalizado cortado con la restricción activa. Con `JP`, los casos de FR-CALLSCREEN-026 y FR-CALLSCREEN-027;
   con `GB`, las dos longitudes de FR-CALLSCREEN-028 con y sin el `0`, también como número de la agenda en
   `ALL_CONTACTS`; con `ES` una longitud imposible y con `ZZ` un número nacional, cortados y rechazados aunque sus
   dígitos coincidan con la parte nacional de un permitido (FR-CALLSCREEN-029); y `(555) 555-0101` con `US`
   (FR-CALLSCREEN-030).
5. Emergencia: una saliente al número de emergencia se establece en los tres modos, con la política ilegible y con la
   agenda fallando (FR-CALLSCREEN-010, FR-CALLSCREEN-012). Con el reloj de prueba, contado desde que se marca la
   llamada de emergencia: una entrante no permitida y una con número oculto suenan a los 10 min (una llamada de más de
   5 minutos) y a 1 h 59 min 59 s, y se rechazan a 2 h 0 min 1 s; una segunda llamada de emergencia marcada a 1 h 30 min
   hace que una entrante no permitida suene a 3 h 29 min 59 s y se rechace a 3 h 30 min 1 s (FR-CALLSCREEN-011,
   FR-CALLSCREEN-031). Ventana tras reiniciar: al recrear el locator a 1 h desde que se marcó, una entrante no permitida suena; al
   recrearlo a 2 h 0 min 1 s, se rechaza; el almacenamiento privado solo contiene, además de la política guardada, la
   hora de fin de la ventana mientras dura, sin el número ni ningún otro dato de la llamada, y no la contiene tras
   terminar la ventana; el servidor de prueba no la recibe y los logs no la contienen (FR-CALLSCREEN-032,
   FR-CALLSCREEN-018).
6. Política: al arrancar se decide con la guardada antes de la respuesta del servidor de prueba y con la del servidor
   después; `UPDATE_CALL_POLICY` con `200` guarda y responde `ok`, sin rol y con restricción activa responde `error`, con
   error o cuerpo inválido responde `error` sin cambiar nada; un `id` repetido no se aplica dos veces; la política se
   conserva al recrear el locator y un fichero ilegible cuenta como `OFF` (FR-CALLSCREEN-013 a FR-CALLSCREEN-017).
7. Sin registro: tras decidir llamadas, el almacenamiento privado del locator solo contiene la política guardada como
   dato de llamadas (y, tras una llamada de emergencia, la hora de fin de la ventana mientras dura, criterio 5), el servidor de prueba no recibe ningún número ni dato de llamada y los logs capturados no
   contienen ningún número (FR-CALLSCREEN-018 a FR-CALLSCREEN-020).
8. Sin rol ninguna llamada se corta; sin permiso de agenda, `ALL_CONTACTS` corta y `EXPLICIT_LIST` sigue igual
   (FR-CALLSCREEN-021).
9. El test del manifiesto de FR-FGSERVICE-009 acepta además `READ_CONTACTS` y sigue fallando con cualquier otro
   permiso, en particular con los de llamadas (FR-CALLSCREEN-024).
10. Los tests usan ids, huellas y números de ejemplo evidentes; el repo no contiene datos reales.
