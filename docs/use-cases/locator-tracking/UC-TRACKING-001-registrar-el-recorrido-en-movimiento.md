# UC-TRACKING-001: Registrar el recorrido en movimiento con red

Especificación: `docs/specifications/locator-tracking/functional.md`.

## Actor

Locator, sin intervención de nadie. Android da el reconocimiento de actividad y las lecturas de la fuente de ubicación;
el server recibe los lotes (contrato de #13); la persona del panel ve la traza del día.

## Precondiciones

- El servicio de ubicación funciona con permiso de ubicación y de notificaciones, sin ningún one-shot en curso.
- El device tiene red, el locator tiene configurada la dirección del device API y el server acepta su identidad.
- La persona del device sale a caminar; el reconocimiento de actividad informa de una actividad que no es `STILL`, o
  todavía no ha informado de nada.

## Flujo principal

1. El device está en movimiento y la notificación del servicio dice «Rastreo activo» (FR-TRACKING-024).
2. El locator mantiene una petición de ubicación activa con precisión equilibrada (`PRIORITY_BALANCED_POWER_ACCURACY`),
   intervalo de como mucho 5 min y distancia mínima de 50 m, sin esperar una ubicación precisa
   (`waitForAccurateLocation` desactivado) (FR-TRACKING-004, FR-TRACKING-027). Solo pasa a alta precisión tras una
   lectura con mala precisión (UC-HYBRID-001).
3. La fuente de ubicación entrega una lectura con proveedor `fused` y `lat`, `lon` y `acc` válidos (FR-TRACKING-012).
4. El locator la guarda como punto del rastreo, con `lat`, `lon`, `acc`, `ts` (hora de la lectura) y `prov` de la
   lectura (FR-TRACKING-005).
5. El punto entra en la cola offline como un fix, con su propio ID de cliente y sin muestra (FR-TRACKING-013).
6. Como hay red, el locator intenta enviar la cola en ese momento y el server responde `200`; el punto llega al server
   como mucho 1 min después de obtener la lectura y se borra de la cola (FR-TRACKING-014).
7. Mientras la persona sigue caminando, se repiten los pasos 3 a 6: entre dos puntos seguidos no pasan más de 5 min y
   dos puntos seguidos de esa petición están a 50 m o más (FR-TRACKING-005). Un paseo de 20 min deja al menos 4
   puntos (FR-TRACKING-006).
8. La persona del panel recarga el mapa del día y ve los puntos nuevos en la traza (FR-TRACKING-014).
9. Ningún log del locator contiene las coordenadas de las lecturas ni de los puntos (FR-TRACKING-018).

## Flujos alternativos

- **A1. Sin Google Play services**: en el paso 2 la petición va a la ubicación por red de la plataforma
  (`LocationManager` con `NETWORK_PROVIDER`) con el mismo intervalo y la misma distancia mínima; en el paso 3 el
  proveedor es `network` (FR-TRACKING-004).
- **A2. Sin reconocimiento de actividad** (sin permiso `ACTIVITY_RECOGNITION` o sin Google Play services): el device
  nunca pasa a quieto y el flujo principal se mantiene mientras funciona el servicio (FR-TRACKING-010).
- **A3. La fuente de ubicación no da lecturas** (p. ej. sin cobertura de red ni Wi-Fi): no hay puntos mientras no
  haya lecturas; el intervalo de 5 min no se cumple solo en ese caso (FR-TRACKING-005).
- **A4. Sin red**: en el paso 6 no hay envío; sigue UC-TRACKING-004.

## Flujos de error

- **E1. Lectura no válida**: en el paso 3 la lectura tiene un proveedor que no es `gps`, `fused` ni `network`, o
  `lat`, `lon` o `acc` no válidos para el lote. No se guarda como punto ni entra en la cola (FR-TRACKING-012).
- **E2. El server no confirma** (sin respuesta, `401`, `503`…): el punto sigue en la cola y se reintenta según la cola
  offline (FR-TRACKING-013, UC-OFFQUEUE-003). Un `400` borra el lote (UC-OFFQUEUE-001, E1).

## Postcondiciones

- El server tiene un fix por cada punto del rastreo, sin muestra, y la traza del día del mapa los muestra.
- La cola offline está vacía (salvo E2 y A4).
- `last.json` no cambia (FR-TRACKING-017).

## Requisitos cubiertos

FR-TRACKING-004, FR-TRACKING-005, FR-TRACKING-006, FR-TRACKING-010, FR-TRACKING-012, FR-TRACKING-013,
FR-TRACKING-014, FR-TRACKING-017, FR-TRACKING-018, FR-TRACKING-024, FR-TRACKING-027.
