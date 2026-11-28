# Retención de 24 horas de fixes y muestras

Origen: issue #18 (padre #2, bloqueado por #13).

Depende de lo que especifican otras issues y todavía no está en `main`:

- #12: fixes guardados por `POST /telemetry/{device}` y último contacto del device.
- #13: muestras (batería y red) guardadas en el lote de telemetría.
- #16: cola de comandos.

## Propósito

El server guarda el mínimo dato de la persona que lleva el device. Los fixes y las muestras se borran solos cuando
superan la **retención**, 24 horas por defecto. Lo que hace falta para gestionar el device (su alta, su último
contacto y sus comandos) se conserva.

## Actores

- **server**: hace la **purga** al arrancar y después de forma periódica, sin intervención de nadie.
- **operador**: fija la retención al desplegar el server y ve el resultado en el panel (mapa, traza, estado del
  device).

## Alcance

- Purga de los fixes y las muestras de todos los devices que superan la retención.
- Purga al arrancar, antes de atender peticiones, y después cada hora como máximo.
- Retención configurable por variable de entorno, 24 horas por defecto.

## Exclusiones

- No se borra ningún otro dato: ni el alta de los devices, ni su último contacto, ni los comandos (en ningún estado).
- No se rechaza al recibirlos un fix o una muestra que ya superan la retención: se guardan como cualquier otro y los
  borra la siguiente purga.
- Sin retención distinta por device, por tipo de dato ni para el SOS.
- Sin purga a petición del operador ni ruta HTTP nueva en ningún listener.
- Sin borrado de copias de seguridad u otros ficheros fuera de la base de datos del server.

## Reglas

- **Edad** de un fix o una muestra: tiempo transcurrido entre su `ts` (el momento de la lectura en el device) y la
  hora actual del reloj del server. No cuenta el momento en que llegó al server: un fix tomado hace 30 horas y
  reenviado ahora desde la cola offline ya supera una retención de 24 horas.
- Un fix o una muestra **supera la retención** cuando su edad es estrictamente mayor que la retención. Con edad
  exactamente igual a la retención se conserva.
- Un fix o una muestra con `ts` posterior a la hora del server tiene edad negativa y se conserva hasta que su edad
  supere la retención.

## Configuración

| Variable | Por defecto | Regla |
| --- | --- | --- |
| `ATALAYA_RETENTION_HOURS` | `24` | Número entero de horas, mayor o igual que 1. |

## Requisitos

- **FR-RETENTION-001**: Una purga borra todos los fixes y todas las muestras, de todos los devices, que superan la
  retención en el momento de la purga, y conserva todos los que no la superan.
- **FR-RETENTION-002**: Una purga no cambia el alta de ningún device, ni su último contacto, ni ningún comando, sea
  cual sea su estado. Tras borrar todos los fixes y muestras de un device, el panel sigue mostrando su última vez
  visto.
- **FR-RETENTION-003**: Al arrancar, el server hace una purga antes de atender la primera petición en cualquiera de
  sus dos listeners. Así un fix o una muestra que superó la retención mientras el server estaba parado no llega a
  verse en el panel.
- **FR-RETENTION-004**: Mientras el server está en marcha, pasa como máximo una hora entre una purga y la siguiente.
  Por tanto, un fix o una muestra no se conserva más de la retención más una hora.
- **FR-RETENTION-005**: Sin `ATALAYA_RETENTION_HOURS`, la retención es de 24 horas.
- **FR-RETENTION-006**: Con `ATALAYA_RETENTION_HOURS` a un entero `N` mayor o igual que 1, la retención es de `N`
  horas.
- **FR-RETENTION-007**: Con `ATALAYA_RETENTION_HOURS` vacía, no numérica, decimal, 0 o negativa, el server no
  arranca: termina con error y un mensaje que nombra la variable y el valor recibido, sin abrir ningún listener.
- **FR-RETENTION-008**: Si una purga falla, el server escribe en su salida de errores un mensaje que dice que la
  purga falló y por qué, sigue atendiendo peticiones y lo vuelve a intentar en la siguiente purga periódica. Esto
  vale también para la purga del arranque.
- **FR-RETENTION-009**: La purga no añade ninguna ruta HTTP en ningún listener.
- **FR-RETENTION-010**: `server/README.md` documenta `ATALAYA_RETENTION_HOURS`, su valor por defecto, que la edad se
  cuenta desde el `ts` de cada fix y cada muestra, y cuándo corre la purga.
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
- Un device al que la purga deja sin fixes se ve en el mapa como un device sin fixes; sin muestras, el estado del
  device dice que no hay datos de batería ni red, y sigue mostrando la última vez visto.

## Criterios de aceptación

Con el reloj del server controlado por la prueba:

1. Con retención por defecto, un fix y una muestra con `ts` de hace 24 h y 1 min se borran en la purga, y un fix y
   una muestra con `ts` de hace 23 h 59 min se conservan.
2. Un fix con edad exactamente igual a la retención se conserva.
3. Tras una purga que borra todos los fixes y muestras de un device, su alta, su último contacto y sus comandos
   (pendientes y ya confirmados) siguen igual.
4. Un fix guardado con edad de 23 h 30 min ya no está 1 h 30 min después, sin ninguna petición entre medias.
5. Con fixes y muestras que superan la retención en la base de datos, al arrancar el server la primera petición al
   panel ya no los devuelve.
6. Con `ATALAYA_RETENTION_HOURS=2`, un fix con edad de 2 h 1 min se borra y uno con edad de 1 h 59 min se conserva.
7. Con `ATALAYA_RETENTION_HOURS` a `0`, `-1`, `1.5`, `abc` o vacía, el server termina con error nombrando la
   variable.
8. La purga se aplica a todos los devices: un fix antiguo de cada uno de dos devices se borra.
9. `server/README.md` describe `ATALAYA_RETENTION_HOURS` y cuándo corre la purga.
