# UC-ATTRACK-009: Sin interruptor y sin delatar el modo

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146). Respeta ADR 0005 y ADR 0006.

## Actor

Persona del device. Quien tenga el device en la mano.

## Precondiciones

- El locator está en rastreo de alta frecuencia.

## Flujo principal

1. La persona del device mira la notificación del servicio: sigue siendo la única, silenciosa, con el texto del modo de
   batería («Rastreo activo» en rastreo normal, «Rastreo reducido: batería baja» en rastreo reducido) y sin ninguna
   señal del modo antirrobo (FR-ATTRACK-015).
2. Entrar y salir del rastreo de alta frecuencia no cambia el texto, el icono, el canal ni las acciones de la
   notificación y no la vuelve a publicar con sonido ni vibración (FR-ATTRACK-015).
3. Si la persona descarta la notificación, vuelve como siempre (FR-FGSERVICE-012 a FR-FGSERVICE-015).
4. Ningún botón de la notificación ni de la pantalla de estado, ninguna orden del shell, intent ni ajuste activa,
   desactiva ni fuerza el rastreo de alta frecuencia: solo lo deciden el estado que da el server, su `ends_at` y la
   batería (FR-ATTRACK-014).
5. Ni el rastreo de alta frecuencia ni su salida apagan o pausan el rastreo continuo (FR-ATTRACK-014).

## Flujos alternativos

- **A1. Fix one-shot**: la notificación muestra «Obteniendo la ubicación» durante el one-shot, como siempre
  (FR-ATTRACK-015, FR-ATTRACK-016).
- **A2. Pantalla de estado**: no muestra el modo antirrobo.

## Flujos de error

- Ninguno.

## Postcondiciones

- Ningún log del locator contiene coordenadas; un log de entrada o salida puede nombrar el modo, el motivo y el `ends_at`
  (FR-ATTRACK-017).
- El manifiesto no declara ningún permiso nuevo (FR-ATTRACK-018).

## Requisitos cubiertos

FR-ATTRACK-014, FR-ATTRACK-015, FR-ATTRACK-016, FR-ATTRACK-017, FR-ATTRACK-018.
