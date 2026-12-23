# Agente: refuerzo del kiosko de reloj

Origen: issue #129 (padre #118), sobre #128 (`docs/specifications/locator-clock-kiosk/functional.md`, `FR-KIOSK`).
Amplía el contrato del agente con el locator (`agent/README.md`). **Cambio privilegiado del módulo Magisk: requiere
revisión humana.**

## Propósito

Con #128, el locator muestra el kiosko de reloj mientras el estado del kiosko es `LOCKED`, pero solo intercepta Atrás:
Inicio, Recientes, la barra de notificaciones o los ajustes rápidos sacan de él hasta la siguiente reaplicación. Con
este cambio, el agente (root) impide salir del kiosko mientras dura el bloqueo y, al terminar, deja el device como
estaba.

## Actores

- **Persona del device**: no puede salir del kiosko ni abrir otras apps mientras dura el bloqueo; fuera de él usa el
  device como siempre.
- **Agente** (`atalaya-agent`): sigue el estado del kiosko que decide el locator y, con `LOCKED`, aplica el refuerzo;
  con `NORMAL`, lo quita.
- **Locator**: decide el estado del kiosko y muestra el kiosko (`FR-KIOSK`, sin cambios de comportamiento).
- **Operador**: instala el módulo y comprueba el refuerzo con la lista manual en el device de referencia.

## Alcance

- Refuerzo mientras el estado del kiosko es `LOCKED`: kiosko como pantalla de inicio, barra de estado y ajustes
  rápidos desactivados, apps suspendidas salvo la lista mínima, y vuelta al kiosko si otra pantalla pasa al frente.
- Restauración completa al pasar a `NORMAL`.
- Reaplicación al arrancar el device.
- Contrato en `agent/README.md`, tests con comandos falsos y lista de comprobación manual en Android 14.

## Exclusiones

- Decidir el estado del kiosko: lo sigue decidiendo solo el locator (`FR-KIOSK-008` a `FR-KIOSK-025`). El agente no
  lee franjas, no recibe comandos y no habla con el server (ADR 0003).
- La lista blanca de llamadas y el bloqueo de apps por política: otras issues de #118.
- Sustituir la pantalla de bloqueo de Android o encender/apagar la pantalla (`FR-KIOSK-028`, sin cambios).
- Impedir que alguien con root o Magisk desactive el módulo: queda fuera, como en #94 (`SCOPE.md`).

## Definiciones

- **Refuerzo del kiosko** (*kiosk hardening*): lo que el agente aplica mientras el estado del kiosko es `LOCKED`
  (FR-AGENTKIOSK-003 a FR-AGENTKIOSK-007) y quita al pasar a `NORMAL`.
- **Lanzador real**: la app que es la pantalla de inicio del device justo antes de aplicar el refuerzo.
- **Lista mínima**: los paquetes que el refuerzo nunca suspende. Contiene al menos el marcador de emergencia, el reloj
  (y sus alarmas) y el locator; el resto está pendiente de las preguntas 1 y 2.
- **Suspendidas por el refuerzo**: los paquetes que el agente suspendió al aplicar el refuerzo y que no estaban ya
  suspendidos antes.

## Seguir el estado del kiosko

- **FR-AGENTKIOSK-001**: El agente aplica el refuerzo cuando el estado del kiosko que decide el locator pasa a `LOCKED`
  y lo quita cuando pasa a `NORMAL`. Un estado igual al ya aplicado no repite ningún cambio. (Plazo: pregunta 4.)
- **FR-AGENTKIOSK-002**: Si el locator no está instalado, el agente trata el estado del kiosko como `NORMAL` y quita el
  refuerzo si estaba aplicado: el device nunca queda con apps suspendidas y sin kiosko.

## Refuerzo con `LOCKED`

- **FR-AGENTKIOSK-003**: El kiosko es la pantalla de inicio del device: Inicio, con botón o con gesto, muestra el
  kiosko, y Android no ofrece elegir otro lanzador.
- **FR-AGENTKIOSK-004**: La barra de notificaciones y los ajustes rápidos no se pueden desplegar, y Recientes no abre
  otra app.
- **FR-AGENTKIOSK-005**: Todas las apps que el refuerzo suspende quedan suspendidas: no se pueden abrir y sus
  notificaciones no se ven. Ningún paquete de la lista mínima se suspende. (Qué apps se suspenden: pregunta 1.)
- **FR-AGENTKIOSK-006**: Si una pantalla que no está permitida pasa al frente, el agente vuelve a poner el kiosko al
  frente. Están permitidas: el kiosko, la pantalla de bloqueo de Android, el menú de encendido con su llamada de
  emergencia, el marcador de emergencia y la pantalla de una alarma del reloj (resto y plazo: preguntas 2 y 4).
- **FR-AGENTKIOSK-007**: El refuerzo no impide la llamada de emergencia ni el SOS de emergencia de Android (desde la
  pantalla de bloqueo, desde el menú de encendido o con el botón lateral), ni que suene una alarma del reloj y se pueda
  parar desde su pantalla, ni los botones de volumen y de encendido (`FR-KIOSK-027`, `SCOPE.md`).

## Restauración con `NORMAL`

- **FR-AGENTKIOSK-008**: Al quitar el refuerzo, el lanzador real vuelve a ser la pantalla de inicio: Inicio lo muestra
  sin preguntar.
- **FR-AGENTKIOSK-009**: La barra de notificaciones y los ajustes rápidos se pueden desplegar otra vez, y Recientes
  funciona como antes.
- **FR-AGENTKIOSK-010**: El agente deja de suspender exactamente las suspendidas por el refuerzo: vuelven a abrirse.
  Un paquete que ya estaba suspendido antes del refuerzo sigue suspendido.
- **FR-AGENTKIOSK-011**: El agente deja de devolver el kiosko al frente.
- **FR-AGENTKIOSK-012**: Tras quitar el refuerzo, el device queda como estaba antes de aplicarlo en lo que el refuerzo
  toca: pantalla de inicio, barra de estado, ajustes rápidos y suspensión de cada paquete.

## Arranque

- **FR-AGENTKIOSK-013**: El agente recuerda, en su propio directorio y tras reiniciar el device, si el refuerzo está
  aplicado, cuál era el lanzador real y cuáles son las suspendidas por el refuerzo.
- **FR-AGENTKIOSK-014**: Al arrancar el device, si el refuerzo estaba aplicado, el agente lo vuelve a aplicar en
  seguida, sin esperar al locator, y después sigue el estado del kiosko que decide el locator (FR-AGENTKIOSK-001): si
  es `NORMAL`, lo quita como en FR-AGENTKIOSK-008 a FR-AGENTKIOSK-012, con el lanzador real y las suspendidas
  recordadas.
- **FR-AGENTKIOSK-015**: Al arrancar el device con el refuerzo no aplicado, el agente no cambia nada hasta que el
  estado del kiosko sea `LOCKED`.

## Errores

- **FR-AGENTKIOSK-016**: Si un comando del refuerzo falla (p. ej. Android se niega a suspender un paquete), el agente
  aplica el resto, deja una línea en su log y lo reintenta en su siguiente ciclo mientras siga en `LOCKED`.
- **FR-AGENTKIOSK-017**: El log del agente registra la aplicación y la retirada del refuerzo con su hora, sin ids,
  huellas, ubicaciones ni la lista de apps del device. Un ciclo sin cambios de estado ni fallos no escribe nada
  (como hoy, `agent/README.md`).

## Lo que el refuerzo no toca

- **FR-AGENTKIOSK-018**: El agente sigue sin parar el locator, sin hablar con el server y sin capturar ni leer
  contenido privado; los permisos, la reinstalación y el arranque del locator funcionan igual (`FR-AGENTPERM`, #94).

## Documentación

- **FR-AGENTKIOSK-019**: `agent/README.md` describe el refuerzo: cuándo se aplica y se quita, qué hace, la lista
  mínima, qué recuerda para el arranque y cómo se restaura. Añade a la lista de comprobación manual en el device de
  referencia con Android 14, comprobando cada cosa: con el kiosko visible, Inicio, Recientes y deslizar la barra de
  notificaciones no salen de él; una app suspendida no se abre; la llamada de emergencia y una alarma funcionan; al
  pasar a `NORMAL` vuelven el lanzador real, la barra, los ajustes rápidos y las apps; y tras reiniciar el device dentro
  de una franja el refuerzo vuelve, y tras reiniciarlo fuera de ella todo queda restaurado.

## Flujos

- **Noche**: a las 22:00 el locator pasa a `LOCKED` y muestra el kiosko. El agente aplica el refuerzo: Inicio vuelve
  al kiosko, la barra no se despliega y las apps no se abren. A las 07:00 el locator pasa a `NORMAL`; el agente lo
  quita: vuelven el lanzador real, la barra y las apps.
- **Reinicio dentro de la franja**: el device se reinicia a las 23:30; al arrancar, el agente vuelve a aplicar el
  refuerzo y el locator muestra el kiosko.
- **Reinicio pasada la franja**: el device se apaga a las 06:00 y se enciende a las 08:00; el agente aplica el refuerzo
  recordado y, al ver que el locator decide `NORMAL`, lo quita y todo queda como antes.

## Criterios de aceptación

Tests en `agent/tests/run.sh` con comandos falsos (como los actuales `pm`, `am`, `dumpsys`…) que registran las órdenes
recibidas y simulan el estado del device (lanzador, barra, paquetes suspendidos, pantalla al frente):

1. Con `LOCKED`, el kiosko queda como pantalla de inicio, la barra y los ajustes rápidos desactivados y suspendidas
   todas las apps que el refuerzo suspende salvo la lista mínima (FR-AGENTKIOSK-003 a FR-AGENTKIOSK-005).
2. Al pasar a `NORMAL`, el estado simulado del device es idéntico al de antes del refuerzo, incluido un paquete que ya
   estaba suspendido antes y sigue suspendido (FR-AGENTKIOSK-008 a FR-AGENTKIOSK-012).
3. Una pantalla no permitida al frente con `LOCKED` devuelve el kiosko; una permitida (alarma, marcador de emergencia)
   no; con `NORMAL` nunca se devuelve (FR-AGENTKIOSK-006, FR-AGENTKIOSK-011).
4. Un estado repetido no emite órdenes; sin locator instalado se restaura todo (FR-AGENTKIOSK-001, FR-AGENTKIOSK-002).
5. Arranque con el refuerzo recordado: se reaplica; si después el estado es `NORMAL`, se restaura con el lanzador y las
   suspendidas recordadas. Arranque sin refuerzo recordado: ninguna orden (FR-AGENTKIOSK-013 a FR-AGENTKIOSK-015).
6. Un fallo de suspensión deja el resto aplicado, una línea de log y un reintento en el ciclo siguiente; el log no
   contiene ids, huellas, coordenadas ni nombres de paquetes del device (FR-AGENTKIOSK-016, FR-AGENTKIOSK-017).
7. Las comprobaciones existentes de que el módulo no contiene órdenes de red ni de captura siguen pasando
   (FR-AGENTKIOSK-018).
