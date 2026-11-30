# Issue #18 [#2] Server: retención de 24 horas

## Parent

#2

## What to build

Las posiciones y la telemetría se borran solas a las 24 horas, para guardar el mínimo dato de la persona que lleva el device.

## Acceptance criteria

- [ ] Una tarea periódica borra los fixes y las muestras de telemetría con más de 24 horas.
- [ ] El último contacto del device y los comandos pendientes no se borran.
- [ ] El periodo de retención es configurable y por defecto vale 24 horas.
- [ ] El test controla el reloj; no espera tiempo real.
- [ ] La purga corre también al arrancar, para cubrir el tiempo que el server estuvo parado.

## Blocked by

- #13


## Comments by trusted authors

### redjhawk at 2026-11-29T23:28:19Z

continua

### redjhawk at 2026-11-30T18:16:33Z

está todo en main. adelante

