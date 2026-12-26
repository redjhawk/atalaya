# Preguntas abiertas (issue #146)

La especificación está en `docs/specifications/locator-anti-theft-tracking/functional.md` (`FR-ATTRACK`). Estas
preguntas deciden lo que falta.

1. **Cómo se entera el locator del estado del modo antirrobo y con qué rapidez.** La issue dice «por el canal de
   comandos/estado existente». Hoy el server da el estado en `GET /anti-theft-status/{device}` y, por #145, activar,
   renovar o desactivar no crea ningún comando. Opciones:
   - a) El server crea un comando de aviso (por ejemplo `ANTI_THEFT_CHANGED`, sin datos, como `UPDATE_CALL_POLICY`) al
     activar, renovar y desactivar; llega por la conexión de comandos o, sin conexión, por la cola; el locator consulta
     el estado al recibirlo, al arrancar el servicio y al reconectar. Con el device conectado, el rastreo de alta
     frecuencia empieza en segundos. Cambia el server (corrige la exclusión «comandos al device» de `FR-ANTITHEFT`).
   - b) El locator consulta el estado cada N minutos (¿1 min? ¿5 min?) y al arrancar el servicio, sin cambios en el
     server. La entrada y la desactivación tardan hasta N minutos, y la consulta gasta batería y datos todo el día.
   - c) Las dos: el comando de aviso para la rapidez y la consulta cada N minutos como respaldo.
   ¿Cuál, y cuál es el retraso máximo aceptable entre activar en el panel y el primer punto de alta frecuencia con el
   device conectado?

2. **Batería baja.** Con el modo antirrobo activo y la batería por debajo de 15 % sin cargar (rastreo reducido,
   `FR-LOWBATT`), ¿qué manda?
   - a) El modo antirrobo: alta precisión cada 30 s aunque la batería se agote antes.
   - b) El rastreo reducido: con batería baja no hay rastreo de alta frecuencia.
   - c) Un punto intermedio (por ejemplo cada 30 s con precisión equilibrada, o alta frecuencia hasta un mínimo como
     5 %).

3. **Texto de la notificación del servicio** en rastreo de alta frecuencia (sigue visible siempre, ADR 0005):
   - a) Sin cambios: «Rastreo activo» (o «Rastreo reducido: batería baja» si aplica).
   - b) Un texto propio, por ejemplo «Modo antirrobo activo».
   - c) Otro texto (¿cuál?).

4. **Estado del rastreo en el panel** (`tracking` de las muestras, línea «Rastreo: …» del mapa, `FR-TRKSTATUS`):
   - a) Un valor nuevo (por ejemplo `anti_theft`, «Rastreo: antirrobo»), con prioridad tras `no_permission`; el locator
     produce una muestra al entrar y al salir. Cambia el server (acepta el valor nuevo) y el panel.
   - b) Sin cambios: el panel sigue mostrando `moving`, `still` o `reduced`.

5. **Reinicio o muerte del proceso durante una activación, sin red.** Al volver el servicio:
   - a) El locator guarda el último estado conocido (`ends_at`) y retoma el rastreo de alta frecuencia hasta ese fin
     aunque no pueda consultar al server.
   - b) Empieza en rastreo normal hasta que obtenga el estado del server.

6. **Sin Google Play services** (el device de referencia los tiene). Hoy el rastreo nunca usa el proveedor `gps`
   sin ellos (FR-HIACC-009). En rastreo de alta frecuencia:
   - a) Proveedor `gps` de la plataforma cada 30 s.
   - b) Ubicación por red cada 30 s, sin `gps`.
