# Preguntas sobre #26

1. **¿Qué pide un fix one-shot en esta issue?** El locator aún no tiene conexión de comandos ni cola de comandos, así
   que nada en el device pide un fix. Opciones:
   - a) Solo la lógica: el one-shot, el reporte y la caché se construyen y se prueban con los tests de JVM; nada en el
     device los dispara hasta la issue que reciba `REQUEST_LOCATION`. En un device real aún no se escribe `last.json`.
   - b) También en el device: un servicio de ubicación que el agente (o el operador, con root) arranca como dice el
     README (`am start-foreground-service -n com.jorge.locator/.LocationService`), que hace un one-shot con las fuentes
     reales de Android y escribe `last.json`. Usaría la API de ubicación de la plataforma Android (sin Google Play
     services), porque añadir una librería es un cambio de build que solo puede hacer una persona.
   - c) Como b), pero con Google Play services (`FusedLocationProviderClient`), como sugiere el README: una persona
     añade antes la dependencia.

2. **¿Cuánto dura el tiempo límite de la fuente de alta precisión?** Opciones: 30 s; 60 s; otro valor. ¿Es fijo o
   configurable (y, en ese caso, desde dónde)?

3. **¿Qué alternativa va primero, y hay una antigüedad máxima para la última posición conocida?** Opciones:
   - a) Primero la última posición conocida; la ubicación por red solo si no hay última posición conocida.
   - b) Primero la ubicación por red; la última posición conocida solo si no hay ubicación por red.
   - c) Las dos, y se queda la de menor `acc`.
   - d) Como a), pero se descarta una última posición conocida más antigua que un límite (¿cuál?).

   Y pedir la ubicación por red, ¿tiene su propio tiempo límite (¿cuál?), o el one-shot tiene un único tiempo límite
   total que incluye la alternativa?

4. **¿Qué `ts` lleva un fix sacado de la última posición conocida?** FR-LOCSTATUS-012 dice que el `ts` de un fix sale
   siempre del reloj del locator, nunca de la lectura. Una última posición conocida puede tener horas, y ponerle la
   hora actual la mostraría en el mapa como si el device estuviera allí ahora. Opciones:
   - a) La hora actual del reloj, como dice hoy FR-LOCSTATUS-012.
   - b) La hora en que Android obtuvo esa posición (la hora propia de la lectura), solo para fixes de la última
     posición conocida; los de alta precisión y los de red siguen con la hora del reloj.
