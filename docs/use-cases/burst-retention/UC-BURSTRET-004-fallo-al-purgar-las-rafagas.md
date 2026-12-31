# UC-BURSTRET-004 Fallo al purgar las ráfagas

Especificación: `docs/specifications/burst-retention/functional.md`.

## Actor

Server.

## Precondiciones

- Hay ráfagas con más de 30 días y la base de datos no permite borrarlas.

## Flujo principal

1. El server inicia una purga (al arrancar o periódica) y la purga de las ráfagas falla.
2. El server escribe en su salida de errores que la purga falló y por qué.
3. El server sigue atendiendo peticiones en los dos listeners (p. ej. `GET /healthz`), también tras un fallo en el
   arranque.
4. En la siguiente purga el server lo vuelve a intentar.

## Flujos alternativos

- **A1. El fallo llega a mitad del borrado**: cada ráfaga se borra con todos sus archivos o se conserva con todos ellos;
  nunca queda una ráfaga con parte de sus archivos borrados.

## Flujos de error

- Ninguno propio.

## Postcondiciones

- Ninguna ráfaga queda con archivos parciales.
- Ningún listener tiene una ruta nueva.

## Requisitos cubiertos

FR-BURSTRET-006, FR-BURSTRET-007.
