# Preguntas — issue #25 (locator: esqueleto con pantalla de estado)

The issue body was written by a non-trusted author, so the factory cannot use it, and there are no comments by trusted authors yet. The title alone does not set the behaviour. Please answer in an issue comment; you may also repeat the original body as a comment so it counts as yours.

1. **Qué muestra la pantalla de estado.** ¿Qué datos ve la persona que abre el locator? Opciones:
   (a) solo nombre y versión de la app;
   (b) (a) + el estado de los permisos que necesita el locator (ubicación precisa, ubicación en segundo plano, notificaciones), cada uno como concedido / no concedido;
   (c) (b) + datos de funcionamiento que todavía no existen (último fix, último envío al server, conexión de comandos), mostrados como «sin datos» hasta que otros issues los rellenen;
   (d) otra lista.
2. **Interacción.** ¿La pantalla es solo lectura, o tiene acciones (p. ej. pedir un permiso que falta, abrir los ajustes de la app)? Si las tiene, ¿cuáles?
3. **Actualización.** ¿Los datos se leen al abrir la pantalla y al volver a ella (onResume), o deben cambiar en vivo mientras está abierta?
4. **Idioma de los textos.** ¿Los textos de la pantalla están en español, en inglés, o en ambos según el idioma del device?
5. **Primer test de comportamiento en la JVM.** ¿Qué comportamiento debe probar como mínimo? Opciones: (a) que la pantalla de estado presenta cada dato según su origen (p. ej. permiso concedido → «concedido»), probado con fakes; (b) solo que la app construye y sus tests corren (ya lo hace el smoke test actual); (c) otro.
6. **CI.** El commit «Gradle base, CI and factory configuration for the locator» (#61) ya añadió el workflow de CI del locator (assembleDebug, lintDebug, testDebugUnitTest). ¿Falta algo de CI en este issue, o esa parte ya está cubierta?
