# Issue #80 [#79] Server: retención de 7 días por defecto

Part of #79

**Outcome**
La persona que usa el panel puede ver en el mapa el recorrido de los últimos 7 días, no solo de las últimas 24 h.

**Situation**
`ATALAYA_RETENTION_HOURS` vale `24` por defecto (#18). Con el rastreo continuo, a media mañana ya no se ve la tarde anterior. Decisión Q7 de #79: 7 días.

**Visible behavior**
- Sin `ATALAYA_RETENTION_HOURS`, el server conserva fixes y muestras 168 h. Una fila de hace 6 días sigue en el mapa; una de hace 8 días se purga.
- Con `ATALAYA_RETENTION_HOURS` definido, manda ese valor, como hoy (1 a 87600).

**Decision rules**
1. El valor por defecto es 168 h. El resto de la purga (edad por `ts`, cada hora, al arrancar) no cambia.
2. La documentación (README del server, OPERATIONS, especificación de retención) dice 7 días.

**Acceptance examples**
- Sin la variable, un fix con `ts` de hace 167 h → se conserva tras la purga.
- Sin la variable, un fix con `ts` de hace 169 h → se borra.
- `ATALAYA_RETENTION_HOURS=24` → se comporta como hoy.

**Feature path**
1. Arrancar el server sin `ATALAYA_RETENTION_HOURS`, enviar un fix con `ts` de hace 3 días → `GET /locations/{device}` de ese día lo devuelve.

**Out of scope**
- Cambiar la configuración del T310 en producción: lo hace el owner al desplegar.

**Depends on**
- nada


## Comments by trusted authors

