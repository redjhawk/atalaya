# Preguntas abiertas — #129

1. **Qué apps suspende el refuerzo («todo»).** Android se niega a suspender algunos paquetes (lanzador activo,
   marcador por defecto, instalador…), y suspender servicios del sistema como Google Play services rompería el rastreo
   del locator (`FR-HIACC`). Opciones:
   a) todas las apps con icono en el lanzador (lo que la persona puede abrir), salvo la lista mínima (recomendada);
   b) todos los paquetes instalados salvo la lista mínima y los que Android se niega a suspender;
   c) una lista que el operador fija en `agent.conf`.

2. **Llamadas entrantes durante el bloqueo.** `FR-KIOSK-027` dice que la pantalla de una llamada entrante sigue
   funcionando con el kiosko visible. Si la app de teléfono se suspende o su pantalla no está permitida al frente, las
   llamadas entrantes no se podrán contestar. Opciones:
   a) la app de teléfono entra en la lista mínima y solo su pantalla de llamada (entrante o en curso) está permitida al
      frente; las salientes que no sean de emergencia siguen sin poder hacerse porque el marcador normal no está
      permitido (recomendada);
   b) la app de teléfono se suspende y durante el bloqueo no se pueden contestar llamadas (cambia `FR-KIOSK-027`).

3. **Audio en curso.** `FR-KIOSK-027` dice que la reproducción de audio y vídeo en curso sigue con el kiosko visible,
   pero Android 14 deja sin sonido o para la reproducción de una app suspendida. Opciones:
   a) se acepta: con el refuerzo, el audio de una app suspendida se para (cambia `FR-KIOSK-027`);
   b) una app que está reproduciendo al aplicar el refuerzo no se suspende hasta que deja de reproducir;
   c) ninguna app de música o vídeo se suspende (habría que decir cuáles).

4. **Plazos del agente.** Hoy el agente hace un ciclo cada 5 minutos. ¿En cuánto tiempo, como mucho, debe
   a) aplicar o quitar el refuerzo tras cambiar el estado del kiosko, y
   b) devolver el kiosko al frente cuando otra pantalla no permitida pasa al frente?
   Opciones para cada uno: 2 s; 10 s; 1 min; el siguiente ciclo (hasta 5 min).
