# Feature path: registrar las desactivaciones hechas desde el móvil (issue #228)

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server, sin activación
vigente del modo antirrobo. Valores ficticios. El device simulado actúa por el device API con su huella; la persona del
panel actúa y consulta por el panel. Las horas que informa el device se toman de la activación devuelta por el panel
(su `started_at` más unos segundos), sin esperar.

Los choques que dependen del reloj o de otra secuencia (renovación posterior a la desactivación, expiración corregida,
desactivación del panel anterior o posterior, informe de una activación anterior, hora anterior a `started_at` o
futura, peticiones simultáneas, fallo de la base de datos) los cubren los tests de integración con el reloj del server
controlado (criterios de aceptación 16 a 20 de `anti-theft-mode`, FR-ANTITHEFT-057 a FR-ANTITHEFT-068).

## 1. Intento no superado y desactivación desde el móvil

1. La persona del panel activa el modo antirrobo. Observa una activación nueva con su `id`, su `started_at`, `ends_at`
   1 hora después y `ended_by` `null`.
2. El device informa de un intento de desactivación no superado de esa activación, con una hora unos segundos
   posterior a `started_at`. Observa una respuesta de éxito con `active` `true` y el mismo `ends_at`.
3. La persona del panel pide el historial. Observa la activación sin cerrar, con `ACTIVATED` de `panel` y
   `DEACTIVATION_FAILED` de `device` con la hora informada.
4. El device repite el mismo informe de intento. Observa la misma respuesta; el historial sigue con un solo
   `DEACTIVATION_FAILED`.
5. El device informa de una desactivación de esa activación, con una hora posterior a la del intento. Observa una
   respuesta de éxito con `active` `false` y `ends_at` `null`.
6. La persona del panel pide el historial. Observa la activación cerrada con `ended_at` la hora informada,
   `end_reason` `DEACTIVATED`, `ended_by` `device` y un `DEACTIVATED` de `device` con esa hora, tras el intento.
7. La persona del panel pide la activación vigente. Observa `null`. Pide renovar: observa el rechazo por no haber
   activación vigente.
8. El device repite el informe de desactivación. Observa `active` `false`; el historial sigue con un solo
   `DEACTIVATED`.

## 2. Identidad y listener

1. La persona del panel activa otra vez. Observa una activación nueva.
2. Sin cabecera de huella, se informa de una desactivación de esa activación. Se observa un rechazo por falta de
   identidad; la persona del panel sigue viendo la activación vigente.
3. El device informa de una desactivación con un `activation_id` que no existe. Observa que no se encuentra; la
   activación sigue vigente.
4. Por el panel se piden las dos rutas de informe del device. Se observa que no existen.
