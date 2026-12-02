# Issue #82 [#79] Agente: conceder el permiso de reconocimiento de actividad

Part of #79

**Outcome**
El locator puede saber si el móvil está parado o en movimiento sin que nadie toque el móvil, para rastrear solo en movimiento.

**Situation**
El agente (#3) concede y vuelve a conceder los permisos del locator en cada ciclo. El rastreo por movimiento necesita `android.permission.ACTIVITY_RECOGNITION`. Es un cambio privilegiado del módulo Magisk: lo implementa una persona o un agente fuera de la factoría (que no edita `agent/`) y requiere revisión humana (AGENTS.md).

**Visible behavior**
- Tras instalar el módulo y reiniciar, el permiso aparece concedido en `dumpsys package com.jorge.locator`.
- Si se revoca en Ajustes, vuelve a estar concedido en ≤ 1 ciclo (5 min).

**Decision rules**
1. El agente concede `ACTIVITY_RECOGNITION` con la misma lógica que los otros cuatro permisos.
2. El locator declara el permiso en su manifiesto, y el agente solo lo concede si está declarado.
3. El contrato del README del agente lista el permiso nuevo.

**Acceptance examples**
- Permiso revocado → el siguiente ciclo lo concede y anota «permissions applied».
- Locator sin el permiso declarado → el agente no falla y concede los demás.

**Feature path**
1. Instalar el módulo, reiniciar y comprobar el permiso concedido sin abrir nada.

**Out of scope**
- Firmar las actualizaciones del módulo (ADR 0002).

**Depends on**
- nada

