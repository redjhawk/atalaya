# Issue #151 [#122] Avisar por SMS con ubicación y llamada a los números configurados del device

Part of #122

**Outcome**
El panel permite configurar por device los números de aviso del modo antirrobo (página de configuración y seguimiento del device). Cada activación, renovación y desactivación (también la automática) envía un SMS con la ubicación y hace una llamada a esos números. El aviso no puede suprimirse.

**Acceptance**
- Se pueden añadir, editar y quitar números en el panel; no se guardan datos reales en el código ni en los tests.
- Cada evento del ciclo dispara el SMS con la última ubicación y la llamada.
- Sin números configurados, el evento se registra y el panel avisa de que no hay destinatarios.
- Test con un fake del envío de SMS y de llamadas.

**Notes**
Supuesto: SMS y llamada salen del device (como la cascada del SOS), no del server; si se prefiere otro canal, el spec técnico lo decide. Requiere revisión humana.

## Blocked by

- #145

## Comments by trusted authors

### redjhawk at 2026-12-28T07:55:35Z

Respuestas del propietario (2026-12-28):

1. **Página: a)** Página nueva «Modo antirrobo» del device, enlazada desde el listado y el mapa: activar, renovar y desactivar, si está activo y hasta cuándo, los números de aviso y el resultado de los avisos. El historial completo llega en #153.
2. **Quién envía: a)** El locator. Declara `SEND_SMS` y `CALL_PHONE`; se corrigen `FR-FGSERVICE-008` y los permisos que concede el agente (`FR-AGENTPERM`). Sin permisos para leer SMS ni el registro de llamadas.
3. **Llamadas: b)** Primero el SMS a todos los números; después se llama a todos, uno tras otro, en el orden de la lista, contesten o no.
4. **Duración:** cada llamada se cuelga a los **30 s desde que empieza a marcar**. Cada llamada queda registrada con su hora y su número.
5. **SMS y ubicación:** la última ubicación que ya tenga el device, sin pedir una nueva. Textos:
   - `Atalaya: modo antirrobo ACTIVADO en <device>, 10:05`
   - `Atalaya: modo antirrobo RENOVADO en <device> hasta las 11:20`
   - `Atalaya: modo antirrobo DESACTIVADO en <device>, 10:40`
   - `Atalaya: modo antirrobo TERMINADO en <device> a las 11:05 (1 hora sin renovar)`
   - A todos se les añade `Ubicación de las 10:04, ±12 m: <enlace a OpenStreetMap>`, o `Sin ubicación`.
6. **Device sin datos:** al recuperar los datos avisa solo del estado actual (un SMS y una ronda de llamadas por el último cambio). Si el modo se activó y se cerró mientras tanto, no manda nada. Los avisos que no salieron quedan en el historial como «no enviado: móvil sin datos». Lo que el device sabe por sí mismo, como la llegada del fin, lo avisa en el momento aunque no tenga datos.
7. **Panel: a)** Resultado de cada aviso por evento y por número: SMS enviado, pendiente o fallido con su motivo; llamada hecha o fallida. «Enviado» es que la red aceptó el SMS; «hecha», que el device llamó. Además, un aviso fijo mientras no haya números configurados.
8. **Lista de números:**
   - Máximo 5 por device, cada uno con un nombre obligatorio. El orden se puede cambiar y es el de las llamadas.
   - Se admiten números **españoles y franceses**, y se guardan en E.164.
   - Sin prefijo, 9 cifras es español: `600 000 000` → `+34600000000`.
   - Sin prefijo, 10 cifras que empiezan por `0` es francés y se quita ese 0: `06 00 00 00 00` → `+33600000000`, `07 00 00 00 00` → `+33700000000`.
   - Con prefijo (`+34`, `0034`, `+33`, `0033`) se respeta el país indicado.
   - Un número no válido, o de otro país, se rechaza con un mensaje y no cambia la lista.
   - Los repetidos se rechazan aunque estén escritos de otra forma.
   - La lista se guarda también en el device, para avisar sin datos.

Los números de los ejemplos son ficticios. No se guardan números reales en el código ni en los tests.


### redjhawk at 2026-12-28T09:34:01Z

Conflicto del PR #236 resuelto: `main` está integrado en la rama. Cambios respecto a la spec original:

- Una activación hecha **desde el device** (#150) también produce su aviso. Caso de prueba nuevo: TC-074.
- `RELOAD_ANTI_THEFT` (avisos) y `ANTI_THEFT_CHANGED` (#146, rastreo) son comandos independientes; un evento puede crear los dos.
- La migración pasa a `20261228140000_anti_theft_alerts.sql`, posterior a las de #150 y #146. La parte del server va después de #238.

Continúa desde `split`.


