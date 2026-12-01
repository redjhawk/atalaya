# Preguntas para la issue #30

Hoy (FR-ONESHOT-018/019) cada `am start-foreground-service -n com.jorge.locator/.LocationService` hace un fix one-shot
y el servicio se detiene al terminar, con lo que la notificación desaparece. La issue pide un servicio que siga
funcionando con una notificación permanente. Hay que decidir cómo encaja eso con el one-shot.

1. **Arrancar y pedir un fix: ¿una orden o dos?**
   a) Como hoy: cada `am start-foreground-service …/.LocationService` pide un fix one-shot (y arranca el servicio si no
      funcionaba). El arranque del device también hace un one-shot.
   b) Igual que a), pero el arranque del device solo inicia el servicio, sin one-shot.
   c) Dos órdenes: `am start-foreground-service …/.LocationService` solo arranca el servicio (sin fix), y otra orden
      con una acción propia pide el fix, por ejemplo
      `am start-foreground-service -n com.jorge.locator/.LocationService -a com.jorge.locator.action.REQUEST_LOCATION`.

2. **Texto de la notificación.** Hoy dice «Atalaya Locator» / «Obteniendo la ubicación» mientras dura el one-shot.
   a) Un texto fijo mientras el servicio funciona (proponed el texto; por ejemplo «Atalaya Locator activo»), igual
      durante el one-shot.
   b) Un texto en reposo (por ejemplo «Atalaya Locator activo») que cambia a «Obteniendo la ubicación» mientras dura un
      one-shot y vuelve al de reposo al terminar.
   c) Otro.

3. **Si la persona del device descarta la notificación.** En Android 14 la persona puede deslizar y descartar la
   notificación de un servicio en primer plano, que sigue funcionando sin notificación en la barra (solo aparece en el
   «Administrador de tareas» del panel rápido).
   a) El locator vuelve a mostrar la notificación en cuanto se descarta, de modo que siempre está visible.
   b) Se acepta el comportamiento de Android: el servicio sigue y la notificación puede quedar descartada.
   c) Al descartarla, el servicio se detiene (y no hay servicio sin notificación).

4. **¿Se puede detener el servicio?**
   a) No hay orden para detenerlo: solo se detiene si Android lo mata, al forzar la detención de la app o al
      desinstalarla.
   b) Sí, desde un shell root, por ejemplo con `am stopservice -n com.jorge.locator/.LocationService`; la notificación
      desaparece.
   c) Otra (por ejemplo, un botón «Detener» en la notificación).

5. **Si Android mata el proceso del locator** (por memoria, por ejemplo) mientras el servicio funciona:
   a) El locator pide a Android que vuelva a arrancar el servicio en cuanto pueda (sin hacer un one-shot), con su
      notificación.
   b) No se reanuda solo; queda para el agente (#3) o para el siguiente arranque del device.

6. **Sin permiso de ubicación concedido.** Android 14 no deja que un servicio sin permiso de ubicación funcione como
   servicio en primer plano de tipo ubicación, y los permisos de la issue no incluyen otro tipo que sirva para un
   servicio permanente.
   a) Como hoy: arrancarlo hace el one-shot (que da `{ "error": "no_fix" }`), muestra la notificación mientras dura y se
      detiene; no queda servicio permanente hasta que se conceda el permiso. Al arrancar el device sin permiso no
      aparece nada.
   b) No arranca: ni notificación ni one-shot; `last.json` no cambia.
   c) Otra.
