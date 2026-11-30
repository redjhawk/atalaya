# UC-RETENTION-003 Configurar la retención

Especificación: `docs/specifications/retention/functional.md`.

## Actor

- Principal: operador, al desplegar el server.

## Precondiciones

- El server está parado.
- El operador consulta `server/README.md`, que documenta `ATALAYA_RETENTION_HOURS` (por defecto `24`, entero de 1 a
  87600), que la edad se cuenta desde el `ts` de cada fix y cada muestra, qué se borra y qué no, y cuándo corre la
  purga.

## Flujo principal

1. El operador fija `ATALAYA_RETENTION_HOURS` a un entero `N` en base 10, solo dígitos, entre 1 y 87600 (p. ej. `2`).
2. El operador arranca el server.
3. El server toma una retención de `N` horas y arranca con la purga del arranque (UC-RETENTION-002).
4. Las purgas borran los fixes y las muestras con edad estrictamente mayor que `N` horas (p. ej. con `N = 2`, uno de
   2 h 1 min se borra y uno de 1 h 59 min se conserva).

## Flujos alternativos

- **A1. Sin variable**: en el paso 1 el operador no define `ATALAYA_RETENTION_HOURS`. En el paso 3 la retención es de
  24 horas.
- **A2. Límite superior**: con `ATALAYA_RETENTION_HOURS=87600` el server arranca con una retención de 87600 horas.
- **A3. Comandos de alta**: el operador ejecuta `device add`, `set-fingerprint` o `revoke`. Estos comandos no leen
  `ATALAYA_RETENTION_HOURS` ni hacen purga, sea cual sea su valor.

## Flujos de error

- **E1. Valor inválido**: en el paso 1 el valor está vacío, no es numérico, es decimal, lleva signo o espacios, es 0,
  negativo o mayor que 87600 (p. ej. `0`, `-1`, `+5`, `1.5`, `abc`, ` 5`, `87601`). En el paso 3 el server termina con
  error y un mensaje que nombra la variable y el valor recibido, sin abrir ningún listener y sin hacer purga.

## Postcondiciones

- Con un valor válido o sin variable, el server está en marcha con la retención indicada.
- Con un valor inválido, el server no está en marcha y la base de datos no ha cambiado.

## Requisitos cubiertos

FR-RETENTION-005, FR-RETENTION-006, FR-RETENTION-007, FR-RETENTION-010.
