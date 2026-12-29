# UC-ANTITHEFT-015: Rechazar un informe del device no válido

Especificación: `docs/specifications/anti-theft-mode/functional.md` (FR-ANTITHEFT-054 a FR-ANTITHEFT-056,
FR-ANTITHEFT-068, FR-ANTITHEFT-069, #228). Cambio sensible: requiere revisión humana.

## Actor

Device no identificado, device con un cuerpo erróneo o que informa de la activación de otro, o la persona del panel
que pide estas rutas.

## Precondiciones

- El server está en marcha con sus dos listeners.
- Existe un device con una activación vigente.

## Flujo principal

1. Alguien pide `POST /anti-theft-status/{device}/deactivate` o `/failed-deactivation` en el device API sin identidad
   válida: sin cabecera de huella, con una huella desconocida, con la de otro device, para un `{device}` que no existe
   o para un device revocado.
2. El server responde `401 Unauthorized`, idéntico al de `POST /telemetry/{device}` en los cinco casos
   (FR-ANTITHEFT-054).
3. No se crea ni cambia nada: ni eventos, ni cierre, ni comandos.

## Flujos alternativos

- **A1. Cuerpo inválido**: con la identidad correcta, un cuerpo que no es un objeto JSON, sin `activation_id` o sin
  `at`, con un `activation_id` que no es un entero positivo o un `at` que no es un entero mayor o igual que `0`: `400
  Bad Request` con un texto en español que nombra el campo; no cambia nada (FR-ANTITHEFT-055).
- **A2. Activación inexistente o de otro device**: `404 Not Found`, con la misma respuesta en los dos casos; no cambia
  nada. Un device nunca desactiva ni añade eventos a la activación de otro (FR-ANTITHEFT-056).
- **A3. Rutas en el panel**: las dos rutas reciben `404 Not Found` en el panel, con o sin cabecera de huella, y no
  cambian nada (FR-ANTITHEFT-069).
- **A4. Fallo de la base de datos**: `503 Service Unavailable`; no queda un `DEACTIVATED` sin su cierre, ni un cierre
  sin su evento, ni un evento sin sus comandos o al revés (FR-ANTITHEFT-068).

## Flujos de error

Los de arriba son el resultado esperado; no hay otros.

## Postcondiciones

- La activación, sus eventos y los comandos del device son los de antes de la petición.
- El último contacto del device no cambia.

## Requisitos cubiertos

FR-ANTITHEFT-054, FR-ANTITHEFT-055, FR-ANTITHEFT-056, FR-ANTITHEFT-068, FR-ANTITHEFT-069.
