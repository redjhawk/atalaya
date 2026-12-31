# Orden de captura puntual

Origen: issue #158 (padre #141, modo antirrobo; el SOS vendrá después). Se apoya en `anti-theft-mode`
(`FR-ANTITHEFT`), `burst-intake` (`FR-BURST`), `command-queue` (`FR-COMMAND`), `command-websocket` (`FR-WS`) y
`device-deletion` (`FR-DELETE`). Alcance: `SCOPE.md`, «Fuera de alcance — Vigilancia de fondo oculta»: toda captura es
puntual, disparada por el SOS o por el modo antirrobo, limitada y registrada. Cambio sensible (SOS y captura):
requiere revisión humana.

> **Especificación parcial.** Cuándo nace la orden, qué es una orden duplicada, qué pasa con una orden no entregada
> al cerrarse la activación y qué significa el ack están abiertos (`questions.md` del cambio). Aquí solo están los
> requisitos que no dependen de esas respuestas.

## Propósito

El server ordena al device una **captura puntual**: una sola ráfaga (foto frontal, foto trasera y 30 s de audio) por
orden, que el device sube después por `POST /bursts/{device}` (`FR-BURST`). La orden es un comando de la cola de
comandos. Solo la crean el flujo del modo antirrobo y, cuando exista, el del SOS: nadie la pide a mano.

## Actores

- **Server**: crea la orden de captura dentro del flujo del modo antirrobo y la entrega por la cola de comandos.
- **Device** (a través del locator): recibe la orden, captura una ráfaga y confirma el comando con un ack.
- **Persona del panel**: no crea órdenes de captura; activa el modo antirrobo, que es lo que las origina.

## Alcance

- Comando `CAPTURE_BURST` en la cola de comandos y en la conexión de comandos.
- Su creación por el flujo del modo antirrobo (momento pendiente de la pregunta 1).
- Documentación en `server/README.md`.

## Exclusiones

- Cualquier ruta, botón o acción del panel o del device API que cree una orden de captura.
- Captura continua o repetida por una sola orden.
- La captura en el locator y la subida de la ráfaga (`FR-BURST`, cambio del locator).
- El flujo del SOS (pendiente de la pregunta 3).

## Conceptos

- **Orden de captura** (*capture order*): comando `CAPTURE_BURST` del server a un device, que pide una sola ráfaga.

## Requisitos

- **FR-BURSTORDER-001**: El comando de la orden de captura es de tipo `CAPTURE_BURST`, aparece en
  `GET /commands/{device}` y por la conexión de comandos, y sigue las reglas de cualquier comando: con la conexión de
  comandos abierta se envía por ella en menos de 1 segundo y pasa a `sent` (FR-WS-008); sin ella queda en `pending` y
  se entrega al abrir la conexión (FR-WS-007) o en `GET /commands/{device}` (FR-COMMAND-010); se confirma con un ack
  `ok` o `error` por la conexión o por HTTP (FR-COMMAND-015 a FR-COMMAND-019).
- **FR-BURSTORDER-002**: Una orden de captura pide exactamente una ráfaga: el comando no lleva ningún número de
  ráfagas, intervalo ni duración, y un solo `CAPTURE_BURST` nunca se entrega como dos comandos distintos.
- **FR-BURSTORDER-003**: Ninguna ruta del panel crea un `CAPTURE_BURST`. En particular, `POST /anti-theft/{device}/capture`,
  `POST /anti-theft/{device}/bursts` y `POST /commands/{device}` responden `404 Not Found` o `405 Method Not Allowed` en
  el panel, con o sin cabecera de huella, y no crean ningún comando.
- **FR-BURSTORDER-004**: Ninguna ruta del device API crea un `CAPTURE_BURST`: ni la consulta de comandos, ni el ack,
  ni el registro o la subida de ráfagas, ni la telemetría. Un `CAPTURE_BURST` solo nace del flujo del modo antirrobo
  (y, cuando exista, del SOS).
- **FR-BURSTORDER-005**: Sin una activación del modo antirrobo vigente (definición de FR-ANTITHEFT-032), el modo
  antirrobo no crea ningún `CAPTURE_BURST`: un device que nunca se activó no tiene ninguno, y la expiración y las
  peticiones rechazadas (`404`, `409`, `503`) no crean ninguno.
- **FR-BURSTORDER-006**: Un `CAPTURE_BURST` solo se crea para el device de la activación que lo origina; nunca aparece
  en los comandos de otro device.
- **FR-BURSTORDER-007**: Un `CAPTURE_BURST` no cuenta como pendiente para ningún otro comando (forzar actualización,
  `UPDATE_CALL_POLICY`, `LOCK`/`UNLOCK`, `ANTI_THEFT_CHANGED`, `RELOAD_ANTI_THEFT`, `SOUND_ALARM`, `STOP_ALARM`,
  `REQUEST_DEVICE_INFO`), ni esos para la orden de captura. Crear un `CAPTURE_BURST` no cambia los demás comandos que
  la activación crea (FR-ANTITHEFT-044, FR-ANTIALERT-022, FR-DEVINFO-004).
- **FR-BURSTORDER-008**: La acción del modo antirrobo y su `CAPTURE_BURST` se guardan juntos: si la base de datos
  falla, la respuesta es `503` (FR-ANTITHEFT-024) y no queda ni la acción sin su orden ni una orden sin su acción.
- **FR-BURSTORDER-009**: La supresión de un device borra también sus `CAPTURE_BURST`, como los demás comandos
  (FR-DELETE).
- **FR-BURSTORDER-010**: El objeto activación de `FR-ANTITHEFT` sigue con sus seis campos, y el registro de ráfagas
  (`FR-BURST`) no cambia: el server sigue aceptando una ráfaga del device tenga o no una orden de captura.
- **FR-BURSTORDER-011**: `server/README.md` documenta el comando `CAPTURE_BURST`: qué lo crea, que una orden pide una
  sola ráfaga, que no hay ruta para crearlo a mano, y cómo se entrega y se confirma, con valores de ejemplo evidentes.

## Criterios de aceptación (parciales)

1. Un `CAPTURE_BURST` creado por el modo antirrobo se entrega por la conexión de comandos en menos de 1 segundo o por
   `GET /commands/{device}`, pasa a `sent` y se confirma con un ack `ok` o `error`.
2. Ninguna ruta del panel ni del device API crea un `CAPTURE_BURST`; las rutas de FR-BURSTORDER-003 no existen en el
   panel.
3. Un device sin activación vigente no recibe ningún `CAPTURE_BURST`; la expiración no crea ninguno.
4. Suprimir el device borra sus `CAPTURE_BURST`.
5. Los tests usan ids, huellas y horas de ejemplo evidentes.
