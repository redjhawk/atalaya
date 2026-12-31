# Retención de 30 días de las ráfagas

Origen: issue #157 (padre #141, modo antirrobo). Se apoya en `retention` (`FR-RETENTION`: la purga, cuándo corre y qué
hace si falla), `burst-intake` (`FR-BURST`, #155: registro de ráfagas y sus archivos) y `burst-panel` (`FR-BURSTPANEL`,
#156: las ráfagas en el panel). Alcance: `SCOPE.md`, «Modo antirrobo» y «Principio» (el server guarda el mínimo dato de
la persona que lleva el device). Cambio sensible (capturas del modo antirrobo): requiere revisión humana.

## Propósito

Las ráfagas del modo antirrobo no se guardan para siempre. Cada purga borra, junto con los fixes y las muestras que
superan la retención, las ráfagas con más de 30 días y todos sus archivos. Lo demás que guarda el server sigue igual.

## Actores

- **server**: borra las ráfagas antiguas en cada purga, sin intervención de nadie.
- **persona del panel**: deja de ver en la página de capturas las ráfagas borradas.

## Alcance

- Borrado, en cada purga (al arrancar y después cada hora como máximo, `FR-RETENTION-003` y `FR-RETENTION-004`), de
  las ráfagas de todos los devices (también los revocados) con más de 30 días, con todos sus archivos.
- Documentación en `server/README.md`.

## Exclusiones

- La **retención de las ráfagas** es fija: 30 días. No es configurable, y `ATALAYA_RETENTION_HOURS` no la cambia (solo
  la de fixes y muestras).
- Sin retención distinta por device, por archivo ni por activación del modo antirrobo.
- No se borra un archivo suelto de una ráfaga que se conserva: la ráfaga y sus archivos se borran juntos.
- No se rechaza al recibirla una ráfaga que ya supera los 30 días: se registra y acepta sus archivos como cualquier
  otra (`FR-BURST`), y la borra la siguiente purga.
- Sin purga a petición, sin borrado desde el panel y sin ruta HTTP nueva en ningún listener.
- Los archivos de la ráfaga solo existen en la base de datos del server; borrarlos es borrarlos de ella. No se
  sobrescribe el espacio que liberan ni se reduce el tamaño del fichero de la base de datos, y no se tocan copias de
  seguridad ni otros ficheros fuera de ella (igual que `retention`).
- El fix de una ráfaga sigue sin ser un fix de la traza (`FR-BURST-007`): la retención de fixes y muestras no lo
  borra por separado; se borra con su ráfaga.

## Reglas

- **Edad** de una ráfaga: tiempo transcurrido entre su `ts` (la fecha y hora de la ráfaga en el device) y la hora
  actual del reloj del server. No cuentan el `ts` de su fix ni el momento en que el server la recibió.
- Una ráfaga **supera la retención de las ráfagas** cuando su edad es estrictamente mayor que 30 días (720 horas). Con
  edad exactamente igual a 30 días se conserva. Con `ts` posterior a la hora del server tiene edad negativa y se
  conserva hasta que su edad supere los 30 días.
- Una ráfaga borrada deja de existir: no aparece en la consulta de ráfagas del panel ni en la página de capturas, y
  ninguno de sus archivos se sirve (`404`, como un `{burst}` no registrado, `FR-BURSTPANEL-008`).
- Tras borrarla, el device puede registrar otra vez el mismo ID de la ráfaga: se registra como una ráfaga nueva, sin
  archivos (`FR-BURST-003`), y la siguiente purga la vuelve a borrar si sigue superando la retención de las ráfagas.
  Subir un archivo a una ráfaga borrada y no registrada de nuevo recibe `404` (`FR-BURST-012`).

## Requisitos

- **FR-BURSTRET-001**: Una purga borra todas las ráfagas, de todos los devices (también los revocados), que superan la
  retención de las ráfagas en el momento de la purga, cada una con todos sus archivos, tenga los tres, algunos o
  ninguno. Conserva, con todos sus archivos y sin cambios, todas las que no la superan.
- **FR-BURSTRET-002**: Tras la purga, una ráfaga borrada no aparece en `GET /anti-theft/{device}/bursts` ni en la
  página de capturas, y `GET /anti-theft/{device}/bursts/{burst}/{file}` responde `404` para cada uno de sus archivos.
  Sus archivos ya no están en la base de datos del server.
- **FR-BURSTRET-003**: La purga de las ráfagas no cambia ningún otro dato: ni el alta de ningún device, ni su último
  contacto, ni los comandos, ni las activaciones y eventos del modo antirrobo, ni los números de aviso y sus
  resultados, ni la alarma, ni la información del device, ni la política de llamadas, la agenda o las franjas de
  bloqueo. Los fixes y las muestras siguen solo la retención de `FR-RETENTION`.
- **FR-BURSTRET-004**: Las ráfagas se purgan en las mismas purgas que los fixes y las muestras: al arrancar, antes de
  atender la primera petición (`FR-RETENTION-003`), y después con como mucho una hora entre purgas
  (`FR-RETENTION-004`). Por tanto, una ráfaga no se conserva más de 30 días y una hora desde su `ts`.
- **FR-BURSTRET-005**: La retención de las ráfagas es de 30 días con cualquier valor válido de
  `ATALAYA_RETENTION_HOURS` y sin él.
- **FR-BURSTRET-006**: Si la purga de las ráfagas falla, el server se comporta como en `FR-RETENTION-008`: escribe en
  su salida de errores que la purga falló y por qué, sigue atendiendo peticiones (también tras la purga del arranque)
  y lo vuelve a intentar en la siguiente purga. Una purga fallida no deja una ráfaga sin parte de sus archivos: la
  ráfaga se borra con todos ellos o se conserva con todos ellos.
- **FR-BURSTRET-007**: La purga de las ráfagas no añade ninguna ruta HTTP en ningún listener.
- **FR-BURSTRET-008**: `server/README.md` documenta que la purga borra las ráfagas con más de 30 días con todos sus
  archivos, que la edad se cuenta desde el `ts` de la ráfaga, que no es configurable y no depende de
  `ATALAYA_RETENTION_HOURS`, y cuándo corre. Deja de decir que las ráfagas se conservan hasta la supresión del device.
- **FR-BURSTRET-009**: Las pruebas de la purga de las ráfagas controlan el reloj del server: comprueban el borrado sin
  esperar tiempo real, y usan ids, huellas, coordenadas y archivos de ejemplo evidentes (bytes de relleno).

## Flujos

- **Purga periódica**: el server está en marcha; en la siguiente purga borra las ráfagas con más de 30 días y sus
  archivos. Al recargar la página de capturas, la persona del panel ya no las ve; las recientes siguen con sus fotos y
  su audio.
- **Arranque tras una parada**: las ráfagas que superaron los 30 días mientras el server estaba parado se borran antes
  de la primera petición.
- **Ráfaga antigua recibida tarde**: el device registra una ráfaga con `ts` de hace 31 días; se acepta y se lista hasta
  la siguiente purga, que la borra con sus archivos.
- **Purga fallida**: el server lo escribe en su salida de errores, sigue atendiendo y lo vuelve a intentar.

## Estados vacíos

- Sin ráfagas que superen la retención de las ráfagas, la purga no borra ninguna y no cambia nada visible.
- Un device al que la purga deja sin ráfagas ve en su página de capturas «Sin capturas registradas» y
  `{"bursts": []}` en la consulta.

## Criterios de aceptación

Con el reloj del server controlado por la prueba:

1. Una ráfaga con `ts` de hace 31 días, con sus tres archivos, desaparece en la purga: no está en la consulta de
   ráfagas, sus tres archivos responden `404` y ya no están en la base de datos. Una con `ts` de hace 29 días se
   conserva con sus tres archivos y exactamente los mismos bytes.
2. Una ráfaga con edad de 30 días y 1 minuto se borra; con edad exactamente de 30 días, o de 29 días y 23 h 59 min, se
   conserva; con `ts` posterior a la hora del server, también.
3. La edad se cuenta desde el `ts` de la ráfaga: una ráfaga con `ts` de hace 31 días recibida hace 1 día se borra, y
   una con `ts` de hace 29 días cuyo fix tiene `ts` de hace 31 días se conserva.
4. Una ráfaga antigua sin ningún archivo, o con solo alguno, se borra igual.
5. La purga se aplica a todos los devices, también a uno revocado: una ráfaga antigua de cada uno de dos devices se
   borra, y las recientes de ambos se conservan.
6. Tras la purga, el alta, el último contacto, los comandos, las activaciones y eventos del modo antirrobo, los números
   de aviso y sus resultados, la alarma y la información del device siguen igual; un fix y una muestra de hace 6 días
   se conservan con la retención por defecto.
7. Con `ATALAYA_RETENTION_HOURS=24`, una ráfaga de hace 29 días se conserva y una de hace 31 días se borra.
8. Con ráfagas de hace 31 días en la base de datos, al arrancar el server la primera consulta de ráfagas del panel ya
   no las devuelve.
9. Un ID de ráfaga purgado se puede registrar de nuevo y aparece sin archivos; subir un archivo a una ráfaga purgada
   sin registrarla de nuevo recibe `404`.
10. Si la purga falla, el server sigue respondiendo a `GET /healthz`, escribe en su salida de errores que la purga
    falló, y ninguna ráfaga queda con parte de sus archivos borrados.
11. Ninguno de los dos listeners tiene una ruta nueva, y `server/README.md` documenta la retención de las ráfagas.
