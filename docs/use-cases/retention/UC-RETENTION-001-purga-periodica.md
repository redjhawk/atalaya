# UC-RETENTION-001 Purga periódica

Especificación: `docs/specifications/retention/functional.md`.

## Actor

- Principal: server (sin intervención de nadie).
- Beneficiario: persona del panel, que ve el resultado en el mapa y en el estado del device.

## Precondiciones

- El server está en marcha con una retención válida (168 horas, 7 días, por defecto o el valor de
  `ATALAYA_RETENTION_HOURS`).
- La base de datos guarda fixes y muestras de uno o varios devices, revocados o no, con `ts` diversos.

## Flujo principal

1. Pasa el tiempo desde la purga anterior; como máximo una hora después, el server inicia una purga.
2. El server calcula la edad de cada fix y cada muestra como la hora actual de su reloj menos su `ts`.
3. El server borra todos los fixes y todas las muestras, de todos los devices, cuya edad es estrictamente mayor que la
   retención.
4. El server conserva los fixes y las muestras cuya edad es igual o menor que la retención, incluidos los de edad
   negativa (`ts` posterior a la hora del server).
5. El server conserva el alta de cada device, su último contacto y todos sus comandos (`pending`, `sent`, `ok` y
   `error`).
6. La persona del panel abre el mapa o consulta el estado del device: los fixes y muestras borrados no aparecen en el
   mapa, ni en la consulta de fixes por rango, ni como último fix recibido, ni en el estado del device; la última vez
   visto no cambia.
7. El server sigue en marcha y programa la siguiente purga como máximo una hora después.

## Flujos alternativos

- **A1. Nada que borrar**: en el paso 3 ningún fix ni muestra supera la retención. La purga no borra nada y no cambia
  nada visible.
- **A2. Device sin fixes ni muestras tras la purga**: en el paso 6 el mapa muestra el día como un día sin fixes, y el
  estado del device dice que no hay muestras y sigue mostrando la última vez visto.
- **A3. Device revocado**: sus fixes y muestras que superan la retención se borran igual que los de un device con
  huella.

## Flujos de error

- **E1. La purga falla** (p. ej. la base de datos no permite borrar): en el paso 3 el server escribe en su salida de
  errores que la purga falló y por qué, sigue atendiendo peticiones en los dos listeners (p. ej. `GET /healthz`) y lo
  vuelve a intentar en la siguiente purga periódica.

## Postcondiciones

- Ningún fix ni muestra se conserva más de la retención más una hora.
- El alta, el último contacto y los comandos de todos los devices siguen igual.
- Ninguno de los dos listeners tiene una ruta nueva: la purga no se puede pedir por HTTP.

## Requisitos cubiertos

FR-RETENTION-001, FR-RETENTION-002, FR-RETENTION-004, FR-RETENTION-008, FR-RETENTION-009, FR-RETENTION-011.
