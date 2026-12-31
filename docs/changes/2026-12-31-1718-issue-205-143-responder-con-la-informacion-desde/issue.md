# Issue #205 [#143] Responder con la información desde el móvil

Part of #143

**Outcome**
Cuando el panel pide la información del device, el móvil responde con su batería, red, operador, SIM e IMEI, para que la familia sepa en qué estado está y con qué SIM.

**Situation**
El use case anterior hace llegar al móvil la petición de información y espera su respuesta. El locator ya recibe comandos y confirma. Leer el IMEI y el ICCID en Android 14 puede necesitar privilegios: si es así, el agente (root) los obtiene; la especificación técnica decide el reparto entre locator y agente.

**Visible behavior**
- Al recibir la petición, el móvil responde con: batería (porcentaje y si carga), red (wifi o datos y tipo), operador, SIM (insertada o no, ICCID y número) e IMEI.
- Lo que no puede leer lo manda como no disponible, sin fallar la respuesta entera.
- Sin red, responde en cuanto se conecta.

**Decision rules**
1. El número de la SIM se manda si el sistema lo tiene (Android o, con root, la configuración de telefonía); si no, no disponible.
2. La respuesta no incluye contactos, llamadas, mensajes ni ningún otro contenido del móvil.
3. Una petición recibida dos veces se responde una vez por cada una, sin fallar.

**Acceptance examples**
- Móvil con SIM y datos 4G → responde batería, «datos 4G», operador, ICCID, IMEI y el número si lo hay.
- Móvil sin SIM → «SIM: no insertada», sin ICCID ni operador; el IMEI sí.
- El sistema no da el número → «número: no disponible».

**Feature path**
1. Con el modo antirrobo activo, pulsar «Pedir información» en el panel.
2. El panel pasa de «pendiente» a los datos reales del móvil, con la hora.

**Out of scope**
- Cambios de SIM y avisos (otros use cases de #143).
- Una segunda SIM.

**Documentation**
- `apps/locator/README.md` (y `agent/README.md` si el agente interviene): qué datos se leen, qué permisos o privilegios hacen falta y la verificación manual en el device.
- No hay `CHANGELOG.md` en el repositorio: ninguna entrada.

**Depends on**
- #204 Pedir y mostrar la información del device en el panel


## Comments by trusted authors

