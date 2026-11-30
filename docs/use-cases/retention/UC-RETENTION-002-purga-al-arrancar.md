# UC-RETENTION-002 Purga al arrancar

Especificación: `docs/specifications/retention/functional.md`.

## Actor

- Principal: operador, que arranca el server.
- Secundario: server, que hace la purga.
- Beneficiario: persona del panel.

## Precondiciones

- El server está parado; puede haberlo estado más que la retención.
- La base de datos guarda fixes y muestras, algunos de los cuales superan ya la retención.
- `ATALAYA_RETENTION_HOURS` no está definida o tiene un valor válido.

## Flujo principal

1. El operador arranca el server.
2. El server lee la retención (UC-RETENTION-003).
3. Antes de atender la primera petición en cualquiera de sus dos listeners, el server hace una purga: borra los fixes
   y las muestras, de todos los devices, cuya edad (hora del server menos `ts`) es estrictamente mayor que la
   retención, y conserva el resto.
4. El server conserva el alta, el último contacto y los comandos de todos los devices.
5. El server abre el device API y el panel.
6. La persona del panel hace su primera petición (fixes por rango, último fix recibido o estado del device): no
   recibe ningún fix ni muestra que superó la retención mientras el server estaba parado; sí recibe los recientes y la
   última vez visto.
7. A partir de aquí, el server sigue con la purga periódica (UC-RETENTION-001).

## Flujos alternativos

- **A1. Nada que borrar**: en el paso 3 ningún fix ni muestra supera la retención; el server arranca sin cambiar nada
  visible.

## Flujos de error

- **E1. La purga del arranque falla**: en el paso 3 el server escribe en su salida de errores que la purga falló y por
  qué, abre sus listeners igualmente (paso 5), atiende peticiones y lo vuelve a intentar en la siguiente purga
  periódica.
- **E2. Retención inválida**: en el paso 2 el valor de `ATALAYA_RETENTION_HOURS` no es válido; el server no arranca
  (UC-RETENTION-003, E1).

## Postcondiciones

- Con la purga del arranque correcta, el panel nunca muestra un fix o una muestra que superaba la retención al
  arrancar.
- El alta, el último contacto y los comandos de todos los devices siguen igual.

## Requisitos cubiertos

FR-RETENTION-001, FR-RETENTION-002, FR-RETENTION-003, FR-RETENTION-008.
