# Preguntas para #27

La especificación parcial está en `docs/specifications/locator-offline-queue/functional.md`. Estas preguntas deciden lo
que falta.

1. **¿A qué server, con qué id de device y con qué certificado envía el locator en el device?** Hoy el locator no tiene
   dirección del server, id de device ni certificado de cliente (la pantalla de estado muestra «sin datos» en alta y
   conexión, y el device API exige mTLS, ADR 0003). Opciones:
   - a) Fuera de esta issue: el envío existe y se prueba contra el servidor de prueba local, pero en el device, mientras
     no haya alta del locator (otra issue, ¿cuál?), no se envía nada y los reportes se quedan en la cola hasta caducar.
   - b) Esta issue añade una configuración mínima (dirección del device API e id del device) fijada al desplegar, por
     ejemplo con un shell root; sin certificado el edge rechazará los envíos hasta que otra issue añada mTLS.
   - c) Esta issue incluye también el certificado de cliente (clave en el Android Keystore, mTLS): sería un cambio de
     alta y de secretos que requiere revisión humana.

2. **¿Cuál es el tamaño máximo de la cola y en qué se mide?** Opciones:
   - a) número de elementos (fixes + muestras), p. ej. 5000;
   - b) número de reportes, p. ej. 2000;
   - c) espacio en disco, p. ej. 1 MiB.

   Con un fix one-shot cada pocos minutos, 24 horas son unos cientos de reportes; el rastreo continuo (otra issue)
   producirá muchos más.

3. **¿Cuándo se reintenta un envío fallido además de al volver la red?** Tras `503`, `401`, una confirmación perdida o
   un server inalcanzable con red. Opciones:
   - a) solo al volver la red y al entrar un reporte nuevo en la cola;
   - b) además, reintentos automáticos con espera creciente (p. ej. 30 s, 1 min, 2 min… hasta un máximo de 15 min);
   - c) además, cada N minutos fijos mientras la cola no esté vacía (¿cuántos?).

   Relacionado: ¿se envía en el momento de producir cada reporte cuando hay red, o solo al volver la red y en los
   reintentos?

4. **¿La pantalla de estado empieza a mostrar «Último envío al server» en esta issue?** Opciones:
   - a) no, sigue «sin datos» (FR-LOCSTATUS-006) y otra issue lo rellena;
   - b) sí, la hora del último lote confirmado con `200`, y «sin datos» si nunca hubo uno; ¿también cuántos elementos
     quedan en la cola?
