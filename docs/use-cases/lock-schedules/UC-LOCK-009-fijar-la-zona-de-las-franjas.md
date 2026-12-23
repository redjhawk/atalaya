# UC-LOCK-009: Fijar la zona de las franjas al arrancar el server

Especificación: `docs/specifications/lock-schedules/functional.md`.

## Actor

Operador.

## Precondiciones

- El operador despliega el server y puede fijar variables de entorno.

## Flujo principal

1. El operador arranca el server con `ATALAYA_TIMEZONE` a un nombre de zona IANA válido (p. ej. `UTC`).
2. El server lee `start` y `end` de las franjas de todos los devices como hora local de esa zona, con sus cambios de
   horario de verano.
3. El server abre sus listeners.

## Flujos alternativos

- **A1. Sin variable** (paso 1): la zona es `Europe/Madrid`; una franja de `22:00` a `07:00` empieza a las 21:00 UTC
  en invierno y a las 20:00 UTC en verano.
- **A2. Hora inexistente o repetida** (paso 2): una hora que no existe por el cambio a horario de verano (`02:30` el
  último domingo de marzo en `Europe/Madrid`) vale por el instante en que el reloj salta (`03:00`); una que ocurre dos
  veces por el cambio a horario de invierno vale por su primera vez.
- **A3. Comandos de alta por línea de comandos**: no leen la variable.

## Flujos de error

- **E1. Zona inválida** (paso 1): `ATALAYA_TIMEZONE` vacía o con un nombre que no es IANA (`Madrid`, `Europe/Nowhere`,
  `+01:00`): el server termina con error y un mensaje que nombra la variable y el valor recibido, sin abrir ningún
  listener.

## Postcondiciones

- Éxito: todas las franjas se interpretan en la misma zona.
- Error: el server no está en marcha.

## Requisitos cubiertos

FR-LOCK-026, FR-LOCK-027, FR-LOCK-028, FR-LOCK-029.
