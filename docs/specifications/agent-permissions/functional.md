# Permisos del locator concedidos por el agente

Origen: issue #82 (caso de uso de #79). Amplía el contrato del agente con el locator de #3 (`agent/README.md`).

## Propósito

El locator tiene siempre los permisos que necesita sin que nadie toque el móvil. Con #79, eso incluye el
reconocimiento de actividad, que el rastreo continuo usa para saber si el móvil está parado o en movimiento.

## Actores

- **Agente** (`atalaya-agent`): módulo Magisk que corre como root y hace un ciclo cada 5 minutos.
- **Locator**: la app `com.jorge.locator`.

## Alcance

- Conjunto de permisos que el agente concede y vuelve a conceder.
- Comportamiento con un locator que todavía no declara alguno de ellos.

## Exclusiones

- Declarar el permiso en el manifiesto del locator y usarlo: es el rastreo continuo (#83).
- Fijar los permisos por política: el device de referencia no lo admite (`agent/README.md`).
- Firmar las actualizaciones del módulo (ADR 0002).

## Requisitos

- **FR-AGENTPERM-001**: El agente concede al locator `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`,
  `ACCESS_BACKGROUND_LOCATION`, `POST_NOTIFICATIONS` y `ACTIVITY_RECOGNITION`. Lo hace en el primer ciclo tras
  arrancar y cada vez que el locator se instala o se actualiza.
- **FR-AGENTPERM-002**: Si uno de esos permisos está revocado, el agente lo vuelve a conceder en el ciclo siguiente.
- **FR-AGENTPERM-003**: El agente solo concede y comprueba los permisos que el locator declara. Uno no declarado no se
  concede, no cuenta como revocado y no deja fallos en el log. Así, con un locator anterior a #83, un ciclo sin
  cambios sigue sin escribir nada.
- **FR-AGENTPERM-004**: Si no puede leer qué permisos declara el locator, el agente concede los cinco.
- **FR-AGENTPERM-005**: El contrato del agente en `agent/README.md` lista los cinco permisos y la regla de
  FR-AGENTPERM-003.

> **Cambio (2026-12-28, #151):** la lista de FR-AGENTPERM-001 incluye además `SEND_SMS`, `CALL_PHONE` y
> `ANSWER_PHONE_CALLS` (avisos del modo antirrobo, FR-ANTIALERT-054); FR-AGENTPERM-004 y FR-AGENTPERM-005 cuentan
> los ocho. FR-AGENTPERM-003 no cambia: con un locator anterior a #151, que no los declara, no se conceden.
