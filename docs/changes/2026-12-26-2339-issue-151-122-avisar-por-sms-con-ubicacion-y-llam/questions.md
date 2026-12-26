# Preguntas abiertas — #151 avisar por SMS y llamada en el modo antirrobo

El alcance está dentro de `SCOPE.md` («cada activación se registra y se avisa por SMS y llamada a los números
configurados del device») y #145 ya está en `main`. Lo que falta es funcional. La especificación parcial
(`docs/specifications/anti-theft-alerts/functional.md`) solo tiene lo que no depende de estas respuestas.

1. **Página del panel.** No hay ninguna «página de configuración y seguimiento del device»: #145 dejó solo las rutas
   del modo antirrobo, sin página. ¿Qué incluye este cambio?
   - (a) Una página nueva «Modo antirrobo» del device, enlazada desde el listado y el mapa, con los números de aviso
     (añadir, editar, quitar) y el aviso de que no hay destinatarios. ¿Lleva también activar, renovar y desactivar,
     y el historial?
   - (b) Solo las rutas del panel para los números y el aviso de que no hay destinatarios. La página va en otra issue
     de #122.
   - (c) Una sección de números en una página que ya existe (mapa o «Bloqueo»).

2. **Desde dónde salen el SMS y la llamada.** La issue supone que salen del device. Pero hoy `FR-FGSERVICE-008`
   prohíbe que el locator declare `SEND_SMS` y `CALL_PHONE`. ¿Qué opción?
   - (a) El locator los envía. Declara `SEND_SMS` y `CALL_PHONE`, y se cambian `FR-FGSERVICE-008` y los permisos que
     concede el agente (`FR-AGENTPERM`).
   - (b) El agente los envía con root, sin añadir permisos al locator.
   - (c) Los envía el server mediante un proveedor de SMS y voz. Esto pide una cuenta, credenciales y seguramente un
     crate nuevo, así que un humano tendría que intervenir.
   Con (a) o (b), el device solo se entera del evento cuando tiene datos (pregunta 6).

3. **Orden de las llamadas.** ¿Cómo se llama a los números?
   - (a) En cascada, como el SOS: el número 1 y, si no contesta en N s, el siguiente. Se para en cuanto uno contesta.
     ¿Cuánto vale N (¿30 s?)?
   - (b) A todos, uno tras otro, contesten o no.
   - (c) Solo al primero.
   ¿Cuenta el orden de la lista?

4. **Qué pasa cuando contestan.** Una llamada atendida deja abierto el micrófono del device, y eso es audio del
   entorno. ¿Qué hace la llamada?
   - (a) Cuelga sola a los X s de contestar. ¿Cuánto vale X?
   - (b) Sigue hasta que cuelgue quien recibe la llamada. Hay que acotarla, porque `SCOPE.md` exige que la captura sea
     de duración limitada y quede registrada.
   - (c) Suena y se corta sin conversación: es solo un toque.

5. **Texto del SMS y ubicación.**
   - ¿Qué dice el SMS en cada evento (activación, renovación, desactivación, expiración)?
   - ¿Cómo va la ubicación: coordenadas, enlace a OpenStreetMap o las dos cosas? ¿Lleva `acc` y la hora del fix?
   - ¿Qué es la «última ubicación»? (a) El último fix que ya tiene el device (caché del último fix). (b) Un fix
     one-shot nuevo, con su tiempo límite de 30 s.
   - Sin ningún fix, ¿se manda el SMS diciendo «sin ubicación»?

6. **Device sin datos.** Si el device no tiene datos cuando ocurre un evento, no puede saber que ocurrió.
   - Al volver la red, ¿manda los avisos atrasados? Opciones: todos, solo el del último evento, o ninguno si la
     activación ya se cerró.
   - Para la expiración: el device ya conoce `ends_at`. ¿Avisa él mismo al llegar el fin, aunque no tenga datos, o solo
     cuando el server le dice que la activación expiró?

7. **Qué ve el panel de cada aviso.** ¿Basta con avisar de que no hay destinatarios, o el panel muestra también cómo
   fue cada aviso, por evento y por número (enviado, pendiente, fallido)? Y el aviso de que no hay destinatarios:
   - (a) ¿Va en la respuesta de activar, renovar y desactivar y en cada evento del historial? Eso cambia el objeto
     activación de `FR-ANTITHEFT`, que hoy tiene exactamente seis campos.
   - (b) ¿O es un aviso fijo junto a los números mientras la lista está vacía?

8. **Lista de números.** ¿Hay un máximo de números por device (¿5?)? ¿Lleva cada número un nombre o etiqueta? ¿Se
   rechazan los números repetidos o se ignoran?
