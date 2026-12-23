# UC-AGENTKIOSK-007: Verificar el refuerzo

Especificación: `docs/specifications/agent-kiosk-hardening/functional.md`.

## Actor

Operador, que instala el módulo y lo comprueba en el device de referencia (Android 14).

## Precondiciones

- El cambio está implementado; el propietario va a hacer el merge (cambio privilegiado de Magisk, revisión humana).

## Flujo principal

1. El operador ejecuta `shellcheck`, `sh agent/tests/run.sh` y `busybox sh agent/tests/run.sh`; los tests usan
   comandos falsos y el reloj de los tests para comprobar los plazos de 10 s y 2 s sin esperar al ciclo de 5 minutos
   (FR-AGENTKIOSK-001, FR-AGENTKIOSK-006, FR-AGENTKIOSK-022).
2. Comprueba que el test de que el módulo no contiene órdenes de red ni de captura sigue igual de estricto
   (FR-AGENTKIOSK-018).
3. Lee `agent/README.md`, que describe el refuerzo (FR-AGENTKIOSK-019).
4. Recorre en el device la lista de comprobación manual: Inicio, Recientes y la barra no salen del kiosko; una app
   suspendida no se abre; el marcador normal devuelve el kiosko; llamada de emergencia, alarma y llamada entrante
   funcionan; la música en curso sigue y su app se suspende al pausarla; al pasar a `NORMAL` todo se restaura; y los
   reinicios dentro y fuera de la franja (FR-AGENTKIOSK-019).

## Flujos alternativos

- Un comando no funciona en Android 14: el operador no hace el merge y lo registra en la issue.

## Postcondiciones

- El refuerzo queda verificado con tests y en el device, y el agente sigue sin parar el locator, sin hablar con el
  server y sin capturar (FR-AGENTKIOSK-018).

## Requisitos

FR-AGENTKIOSK-018, FR-AGENTKIOSK-019, FR-AGENTKIOSK-022; plazos de FR-AGENTKIOSK-001 y FR-AGENTKIOSK-006.
