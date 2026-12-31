# Preguntas abiertas — #158 (orden de captura puntual)

La especificación parcial está en `docs/specifications/burst-order/functional.md` (`FR-BURSTORDER`). Lo que sigue
decide cuándo nace la orden y qué es una «orden duplicada»; sin ello no hay recorrido verificable ni criterios
completos. El recorrido de verificación (`feature-path.md`) se escribe cuando estén respondidas.

1. **¿Cuándo crea el modo antirrobo una orden de captura?** Opciones:
   - (a) Solo una, al crearse una activación nueva (`201`, desde el panel o desde el device), como la petición de
     información (FR-DEVINFO-004).
   - (b) Al activar (`201`) y además en cada renovación aceptada.
   - (c) Al activar y luego una cada intervalo (el glosario dice «cada intervalo configurado del device, por defecto
     5 min») mientras la activación es vigente, creada por el server con su reloj.
   - (d) Otra.
2. **Si la respuesta a la 1 es (c): ¿cómo es el intervalo?** Opciones: (a) fijo en 5 min para todos los devices; (b)
   configurable por device en la página del modo antirrobo (con qué mínimo y máximo); (c) configurable para todo el
   server. ¿La primera orden sale en el instante de la activación o tras el primer intervalo?
3. **SOS.** El server aún no tiene ningún flujo de SOS. ¿Este cambio crea la orden solo desde el modo antirrobo y deja
   la del SOS para el issue del SOS (que reutilizará este comando)? ¿O debe esperar a ese issue (¿cuál?)?
4. **¿Qué es una «orden duplicada»?** Opciones (combinables):
   - (a) Mientras el device tiene una orden de captura sin confirmar (`pending` o `sent`), el server no crea otra:
     la siguiente ocasión se salta.
   - (b) Cada orden lleva el ID de la ráfaga que el device debe usar al registrarla en `POST /bursts/{device}`; si la
     misma orden llega dos veces (por la conexión y por HTTP, o tras un reintento), el registro repetido no crea otra
     ráfaga (FR-BURST-005).
   - (c) Ambas.
5. **Orden no entregada al cerrarse la activación.** Si la activación se desactiva o expira con una orden de captura
   aún en `pending` (el device no la recibió), ¿qué pasa? Opciones: (a) se anula y no se entrega nunca, como la
   alarma (FR-ALARM-019); (b) se entrega igualmente cuando el device conecte; (c) caduca a los N minutos de crearse
   (¿cuántos?).
6. **¿Qué significa el ack?** Opciones: (a) `ok` = el device capturó y empezó a subir la ráfaga, `error` = no pudo
   capturar (sin permiso de cámara o micro…); (b) `ok` = solo la recibió. ¿El panel debe mostrar en algún sitio el
   estado de las órdenes (p. ej. «orden de captura: pendiente / hecha / error» en la página del modo antirrobo), o
   basta con las ráfagas en la página de capturas?
