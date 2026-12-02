# Persistencia del locator: vuelve si se desinstala

Origen: issue #94. Amplía el contrato del agente con el locator de #3 (`agent/README.md`) con la responsabilidad de
*root persistence* que el README ya anunciaba y que `SCOPE.md` recoge ("app y agente systemizados").

## Propósito

El locator sigue presente y funcionando en el device aunque alguien lo desinstale por el flujo normal, sin que nadie
toque el móvil. Es el modelo de un antirrobo propio y consentido (Family Link + botón de pánico, `SCOPE.md`), no
stalkerware.

## Actores

- **Agente** (`atalaya-agent`): módulo Magisk que corre como root y hace un ciclo cada 5 minutos.
- **Locator**: la app `com.jorge.locator`.

## Alcance

- Guardar una copia local del APK instalado del locator.
- Reinstalar el locator desde esa copia cuando desaparece.

## Exclusiones

- **Sin red.** La copia son los bytes que ya están en el device; el agente sigue sin hablar con el server ni
  descargar artefactos (ADR 0003). No es el canal de actualización firmada de builds nuevos (ADR 0002).
- **No systemizar** la APK montándola en `/system/priv-app`: posible fase posterior, fuera de esta spec.
- **No fijar por política** (`policy-fixed`): el device de referencia no lo admite (`agent/README.md`).

## Límite conocido

En un device rooteado no existe "imposible de desinstalar": quien tenga root y conozca Magisk puede borrar el módulo
(`touch /data/adb/modules/atalaya-agent/remove` + reboot) o la copia. El objetivo es que el flujo normal
(desinstalar desde Ajustes) deje de bastar, coherente con el principio de `SCOPE.md`.

## Requisitos

- **FR-PERSIST-001**: Cuando el locator está instalado y su ruta de APK cambia (primera vez que se ve, instalación o
  actualización), el agente guarda una copia local de sus APK (base y splits) en `/data/adb/atalaya/apk/`.
- **FR-PERSIST-002**: Cuando el locator no está instalado y existe una copia guardada, el agente lo reinstala desde
  ella en el ciclo siguiente y lo registra (`locator reinstalled`). Como una desinstalación destruye la clave y el
  certificado del locator, el reinstalado queda **sin enrolar** y no reporta hasta un alta presencial (ADR 0003); el
  agente lo señala con `enrolment needed`, sin leer el almacenamiento del locator y sin poder re-enrolarlo.
- **FR-PERSIST-003**: Si la reinstalación falla, el agente lo registra (`locator reinstall failed`) y no escribe
  además `locator not installed`. Si **no** hay copia guardada, se mantiene el comportamiento actual: registra
  `locator not installed`.
- **FR-PERSIST-004**: Tras una reinstalación con éxito, el agente trata al locator como recién instalado: concede sus
  permisos declarados y arranca el servicio.
- **FR-PERSIST-005**: La persistencia no rompe el ciclo silencioso: un ciclo con el locator instalado, con sus
  permisos y en marcha, sigue sin escribir nada y sin copiar nada.
- **FR-PERSIST-006**: El contrato del agente en `agent/README.md` documenta la copia local
  (`/data/adb/atalaya/apk/`), la reinstalación y la nota de que es una copia local sin red.
