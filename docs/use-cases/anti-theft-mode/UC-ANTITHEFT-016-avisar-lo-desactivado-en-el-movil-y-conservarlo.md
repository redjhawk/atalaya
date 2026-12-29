# UC-ANTITHEFT-016: Avisar lo desactivado en el móvil y conservar lo informado

Especificación: `docs/specifications/anti-theft-mode/functional.md` (FR-ANTITHEFT-064, FR-ANTITHEFT-070, #228).
Cambio sensible (avisos, SMS y llamadas): requiere revisión humana.

## Actor

Server, al aplicar un informe del device; persona del panel, que consulta el historial; operador, que suprime un
device.

## Precondiciones

- El server está en marcha. El device tiene una activación y, si procede, números de aviso (FR-ANTIALERT).

## Flujo principal

1. El device informa de una desactivación aplicada (UC-ANTITHEFT-012) de una activación que era vigente al recibir el
   informe.
2. El server trata el `DEACTIVATED` de `device` como el del panel para los avisos: fija sus destinatarios y crea un
   `RELOAD_ANTI_THEFT`; el evento aparece en `GET /anti-theft/{device}/alerts` y en `pending` del device
   (FR-ANTITHEFT-064).
3. Crea además un `ANTI_THEFT_CHANGED` con la regla de FR-ANTITHEFT-044: ninguno nuevo si ya hay uno `pending`.
4. El device recibe los comandos por la conexión o en la cola.

## Flujos alternativos

- **A1. La activación ya estaba cerrada** (p. ej. expirada) al llegar el informe: se aplica y crea el
  `RELOAD_ANTI_THEFT` con sus avisos, pero no un `ANTI_THEFT_CHANGED` (FR-ANTITHEFT-064).
- **A2. Intento o desactivación no aplicada**: un intento (registrado o no) y una desactivación que no se aplica no
  crean ningún comando, destinatario ni aviso; un `DEACTIVATION_FAILED` no aparece en `alerts` ni en `pending`.
- **A3. Supresión del device**: los eventos informados por el device se borran con el device, como los demás datos del
  device (FR-ANTITHEFT-070, FR-ANTITHEFT-028).
- **A4. Purga de la retención**: no borra los eventos informados por el device, por antiguos que sean
  (FR-ANTITHEFT-070, FR-ANTITHEFT-029).

## Flujos de error

Si la base de datos falla, `503` y ni evento sin comandos ni comandos sin evento (UC-ANTITHEFT-015, A4).

## Postcondiciones

- Cada desactivación aplicada tiene su aviso y sus comandos; ningún intento los tiene.
- Tras suprimir un device no queda ninguno de sus eventos informados.

## Requisitos cubiertos

FR-ANTITHEFT-064, FR-ANTITHEFT-070.
