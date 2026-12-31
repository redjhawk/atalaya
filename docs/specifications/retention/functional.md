# Retención de 7 días de fixes y muestras

Origen: issue #18 (padre #2, sobre #13); retención por defecto de 7 días (168 horas): issue #80 (padre #79, decisión
Q7). Lo que se purga lo guarda `telemetry-batch`; lo que se ve en el panel lo
describen `location-map` y `device-status`; los comandos, `command-queue` y `command-websocket`.

## Propósito

El server guarda el mínimo dato de la persona que lleva el device. Los fixes y las muestras se borran solos cuando
superan la **retención**, 7 días (168 horas) por defecto, de modo que el mapa deja ver el recorrido de
la última semana. Lo que hace falta para gestionar el device (su alta, su último
contacto y sus comandos) se conserva.

## Actores

- **server**: hace la **purga** al arrancar y después de forma periódica, sin intervención de nadie.
- **operador**: fija la retención al desplegar el server.
- **persona del panel**: ve el resultado en el mapa y en el estado del device.

## Alcance

- Purga de los fixes y las muestras de todos los devices (también los revocados) que superan la retención.
- Purga al arrancar, antes de atender peticiones, y después cada hora como máximo.
- Retención configurable por variable de entorno, 168 horas (7 días) por defecto.

## Exclusiones

- No se borra ningún otro dato: ni el alta de los devices, ni su último contacto, ni los comandos (en ningún estado).
  Desde #157 la misma purga borra también las ráfagas con más de 30 días y sus archivos, con su propia retención fija
  que `ATALAYA_RETENTION_HOURS` no cambia (`burst-retention`, `FR-BURSTRET`).
- No se rechaza al recibirlos un fix o una muestra que ya superan la retención: se guardan y se confirman como
  cualquier otro (`telemetry-batch`), y los borra la siguiente purga.
- Sin retención distinta por device, por tipo de dato ni para el SOS.
- Sin purga a petición del operador ni ruta HTTP nueva en ningún listener.
- Los comandos de alta por línea de comandos (`device add`, `set-fingerprint`, `revoke`) no hacen purga ni leen
  `ATALAYA_RETENTION_HOURS`.
- Sin borrado de copias de seguridad u otros ficheros fuera de la base de datos del server.

## Reglas

- **Edad** de un fix o una muestra: tiempo transcurrido entre su `ts` (el momento de la lectura en el device) y la
  hora actual del reloj del server. No cuenta el momento en que llegó al server: un fix tomado hace 30 horas y
  reenviado ahora desde la cola offline ya supera una retención de 24 horas (`ATALAYA_RETENTION_HOURS=24`).
- Un fix o una muestra **supera la retención** cuando su edad es estrictamente mayor que la retención. Con edad
  exactamente igual a la retención se conserva.
- Un fix o una muestra con `ts` posterior a la hora del server tiene edad negativa y se conserva hasta que su edad
  supere la retención.
- Un fix o una muestra borrados dejan de existir para el panel: no aparecen en el mapa, ni en la consulta de fixes
  por rango, ni como último fix recibido, ni en el estado del device.
- La purga no cambia el reconocimiento de reenvíos más allá de lo borrado: un fix o una muestra que ya no está puede
  volver a guardarse si el device lo reenvía, y la siguiente purga lo vuelve a borrar si sigue superando la
  retención.

## Configuración

| Variable | Por defecto | Regla |
| --- | --- | --- |
| `ATALAYA_RETENTION_HOURS` | `168` (7 días) | Entero en base 10, solo dígitos `0-9`, entre 1 y 87600 (10 años), ambos incluidos. |

## Requisitos

- **FR-RETENTION-001**: Una purga borra todos los fixes y todas las muestras, de todos los devices, que superan la
  retención en el momento de la purga, y conserva todos los que no la superan.
- **FR-RETENTION-002**: Una purga no cambia el alta de ningún device, ni su último contacto, ni ningún comando, sea
  cual sea su estado. Tras borrar todos los fixes y muestras de un device, el estado del device sigue mostrando su
  última vez visto.
- **FR-RETENTION-003**: Al arrancar, el server hace una purga antes de atender la primera petición en cualquiera de
  sus dos listeners. Así un fix o una muestra que superó la retención mientras el server estaba parado no llega a
  verse en el panel.
- **FR-RETENTION-004**: Mientras el server está en marcha, pasa como máximo una hora entre una purga y la siguiente.
  Por tanto, un fix o una muestra no se conserva más de la retención más una hora.
- **FR-RETENTION-005**: Sin `ATALAYA_RETENTION_HOURS`, la retención es de 168 horas (7 días): un fix o una muestra
  con `ts` de hace 6 días sigue en el panel tras la purga, y uno con `ts` de hace 8 días se borra.
- **FR-RETENTION-006**: Con `ATALAYA_RETENTION_HOURS` a un entero `N` entre 1 y 87600, la retención es de `N` horas.
- **FR-RETENTION-007**: Con `ATALAYA_RETENTION_HOURS` vacía, no numérica, decimal, con signo, con espacios, 0,
  negativa o mayor que 87600, el server no arranca: termina con error y un mensaje que nombra la variable y el valor
  recibido, sin abrir ningún listener.
- **FR-RETENTION-008**: Si una purga falla, el server escribe en su salida de errores un mensaje que dice que la
  purga falló y por qué, sigue atendiendo peticiones y lo vuelve a intentar en la siguiente purga periódica. Esto
  vale también para la purga del arranque: el server abre sus listeners igualmente.
- **FR-RETENTION-009**: La purga no añade ninguna ruta HTTP en ningún listener.
- **FR-RETENTION-010**: `server/README.md` documenta `ATALAYA_RETENTION_HOURS` (valor por defecto y valores válidos),
  que la edad se cuenta desde el `ts` de cada fix y cada muestra, qué se borra y qué no, y cuándo corre la purga. Deja
  de decir que los `id` recibidos se reconocen siempre: solo mientras su fix o su muestra no se ha purgado.
- **FR-RETENTION-011**: Las pruebas de la purga controlan el reloj del server: comprueban el borrado sin esperar
  tiempo real.

## Flujos

- **Purga periódica**: el server está en marcha; cada hora como máximo borra los fixes y las muestras que superan la
  retención. El mapa y la traza dejan de mostrar esos fixes; el estado del device deja de mostrar esas muestras; la
  última vez visto no cambia.
- **Arranque tras una parada**: el server estuvo parado más de la retención. Al arrancar borra todo lo que la superó
  antes de atender peticiones; el panel muestra solo los fixes y muestras recientes, y la última vez visto.
- **Reenvío de datos antiguos**: el device reenvía desde su cola offline un fix que ya supera la retención. El server
  lo acepta y lo confirma como cualquier otro; la siguiente purga lo borra.
- **Configuración inválida**: el operador fija `ATALAYA_RETENTION_HOURS=0`; el server no arranca y dice por qué.
- **Purga fallida**: la base de datos no permite borrar; el server lo escribe en su salida de errores y sigue
  atendiendo; la siguiente purga lo vuelve a intentar.

## Estados vacíos

- Sin fixes ni muestras que superen la retención, la purga no borra nada y no cambia nada visible.
- Un device al que la purga deja sin fixes se ve en el mapa como un día sin fixes; sin muestras, el estado del device
  dice que no hay muestras, y sigue mostrando la última vez visto.

## Criterios de aceptación

Con el reloj del server controlado por la prueba:

1. Sin `ATALAYA_RETENTION_HOURS`, un fix y una muestra con `ts` de hace 169 h se borran en la purga, y un fix y una
   muestra con `ts` de hace 167 h se conservan. Con `ts` de hace 6 días se conservan; de hace 8 días, se borran.
2. Un fix y una muestra con edad exactamente igual a la retención se conservan; con `ts` posterior a la hora del
   server, también.
3. Tras una purga que borra todos los fixes y muestras de un device, su alta, su último contacto y sus comandos
   (`pending`, `sent`, `ok` y `error`) siguen igual, y el estado del device devuelve el mismo último contacto y
   ninguna muestra.
4. Un fix guardado con edad de 23 h 30 min ya no está 1 h 30 min después, sin ninguna petición entre medias.
5. Con fixes y muestras que superan la retención en la base de datos, al arrancar el server la primera petición al
   panel (fixes por rango, último fix recibido y estado del device) ya no los devuelve.
6. Con `ATALAYA_RETENTION_HOURS=2`, un fix con edad de 2 h 1 min se borra y uno con edad de 1 h 59 min se conserva.
   Con `ATALAYA_RETENTION_HOURS=24`, un fix y una muestra con edad de 24 h 1 min se borran y con 23 h 59 min se
   conservan, igual que con la retención por defecto anterior.
7. Con `ATALAYA_RETENTION_HOURS` a `0`, `-1`, `+5`, `1.5`, `abc`, ` 5`, `87601` o vacía, el server termina con error
   nombrando la variable y sin abrir ningún listener; con `87600` arranca.
8. La purga se aplica a todos los devices, también a uno revocado: un fix antiguo de cada uno de dos devices se borra.
9. Si la purga falla, el server sigue respondiendo a `GET /healthz` y escribe en su salida de errores que la purga
   falló.
10. Ninguno de los dos listeners tiene una ruta nueva.
11. `server/README.md` describe `ATALAYA_RETENTION_HOURS` con valor por defecto `168` (7 días), qué se borra y cuándo
    corre la purga, y no dice en ningún sitio que la retención por defecto sea de 24 horas.
