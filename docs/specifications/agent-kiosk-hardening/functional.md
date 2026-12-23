# Agente: refuerzo del kiosko de reloj

Origen: issue #129 (padre #118), sobre #128 (`docs/specifications/locator-clock-kiosk/functional.md`, `FR-KIOSK`).
Amplía el contrato del agente con el locator (`agent/README.md`). **Cambio privilegiado del módulo Magisk: requiere
revisión humana.** El propietario hace el merge tras probar cada comando en el device de referencia (Android 14).

## Propósito

Con #128, el locator muestra el kiosko de reloj mientras el estado del kiosko es `LOCKED`, pero solo intercepta Atrás:
Inicio, Recientes, la barra de notificaciones o los ajustes rápidos sacan de él hasta la siguiente reaplicación. Con
este cambio, el agente (root) impide salir del kiosko mientras dura el bloqueo y, al terminar, deja el device como
estaba.

## Actores

- **Persona del device**: no puede salir del kiosko ni abrir otras apps mientras dura el bloqueo, salvo la llamada de
  emergencia, las alarmas y contestar llamadas; fuera de él usa el device como siempre.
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
  lee franjas, no recibe comandos y no habla con el server (ADR 0003). Cómo conoce el agente la decisión del locator es
  del diseño técnico; si exige un cambio en el locator, es un cambio aparte del componente `locator`.
- La lista blanca de llamadas y el bloqueo de apps por política: otras issues de #118.
- Sustituir la pantalla de bloqueo de Android o encender/apagar la pantalla (`FR-KIOSK-028`, sin cambios).
- Impedir que alguien con root o Magisk desactive el módulo: queda fuera, como en #94 (`SCOPE.md`).
- Suspender servicios del sistema sin icono en el lanzador (p. ej. Google Play services), de los que dependen el
  rastreo y la ubicación (`FR-HIACC`).

## Definiciones

- **Refuerzo del kiosko** (*kiosk hardening*): lo que el agente aplica mientras el estado del kiosko es `LOCKED`
  (FR-AGENTKIOSK-003 a FR-AGENTKIOSK-007) y quita al pasar a `NORMAL`.
- **Lanzador real**: la app que es la pantalla de inicio del device justo antes de aplicar el refuerzo.
- **App con icono**: un paquete instalado que tiene un icono en el lanzador, es decir, que la persona del device puede
  abrir desde él.
- **Lista mínima**: los paquetes que el refuerzo nunca suspende: el marcador de emergencia, el reloj (con sus alarmas),
  la app de teléfono y el locator.
- **Pantalla de llamada**: la pantalla de la app de teléfono de una llamada entrante o en curso. No incluye el marcador
  normal, el registro de llamadas ni los contactos.
- **App reproduciendo**: una app con una sesión multimedia en estado de reproducción, según el estado de las sesiones
  multimedia de Android.
- **Suspendidas por el refuerzo**: los paquetes que el agente suspendió al aplicar el refuerzo y que no estaban ya
  suspendidos antes.

## Seguir el estado del kiosko

- **FR-AGENTKIOSK-001**: El agente aplica el refuerzo como mucho 10 s después de que el estado del kiosko que decide el
  locator pase a `LOCKED`, y lo quita como mucho 10 s después de que pase a `NORMAL`. Un estado igual al ya aplicado no
  repite ningún cambio.
- **FR-AGENTKIOSK-002**: Si el locator no está instalado, el agente trata el estado del kiosko como `NORMAL` y quita el
  refuerzo si estaba aplicado: el device nunca queda con apps suspendidas y sin kiosko.

## Refuerzo con `LOCKED`

- **FR-AGENTKIOSK-003**: El kiosko es la pantalla de inicio del device: Inicio, con botón o con gesto, muestra el
  kiosko, y Android no ofrece elegir otro lanzador.
- **FR-AGENTKIOSK-004**: La barra de notificaciones y los ajustes rápidos no se pueden desplegar, y Recientes no abre
  otra app.
- **FR-AGENTKIOSK-005**: Al aplicar el refuerzo, el agente suspende todas las apps con icono salvo las de la lista
  mínima, las apps reproduciendo (FR-AGENTKIOSK-020) y las que Android se niega a suspender (FR-AGENTKIOSK-016). Una app
  suspendida no se puede abrir y sus notificaciones no se ven. Ningún paquete sin icono se suspende.
- **FR-AGENTKIOSK-006**: Si una pantalla que no está permitida pasa al frente, el agente vuelve a poner el kiosko al
  frente como mucho 2 s después. Están permitidas solo: el kiosko, la pantalla de bloqueo de Android, el menú de
  encendido con su llamada de emergencia, el marcador de emergencia, la pantalla de una alarma del reloj y la pantalla
  de llamada. El marcador normal de la app de teléfono no está permitido: no se pueden hacer llamadas salientes que no
  sean de emergencia.
- **FR-AGENTKIOSK-007**: El refuerzo no impide la llamada de emergencia ni el SOS de emergencia de Android (desde la
  pantalla de bloqueo, desde el menú de encendido o con el botón lateral), ni que suene una alarma del reloj y se pueda
  parar desde su pantalla, ni contestar, hablar y colgar una llamada entrante desde la pantalla de llamada, ni los
  botones de volumen y de encendido (`FR-KIOSK-027`, `SCOPE.md`). Al terminar la alarma o la llamada, se ve el kiosko.
- **FR-AGENTKIOSK-021**: Una app con icono que se instala con el refuerzo aplicado se suspende como mucho en el
  siguiente ciclo del watchdog, con las mismas reglas que FR-AGENTKIOSK-005, y cuenta como suspendida por el refuerzo.

## Reproducción en curso

- **FR-AGENTKIOSK-020**: Una app reproduciendo al aplicar el refuerzo no se suspende mientras siga reproduciendo: su
  audio o vídeo sigue sonando con el kiosko visible (`FR-KIOSK-027`). Su pantalla no está permitida al frente
  (FR-AGENTKIOSK-006). Cuando deja de reproducir (pausa, parada o fin), el agente la suspende como mucho en el
  siguiente ciclo del watchdog y cuenta como suspendida por el refuerzo. El agente sabe si una app reproduce solo por el
  estado de las sesiones multimedia; nunca captura, graba ni escucha nada (FR-AGENTKIOSK-018).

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
- **FR-AGENTKIOSK-014**: Al arrancar el device, si el refuerzo estaba aplicado, el agente lo vuelve a aplicar como mucho
  10 s después de arrancar él, sin esperar al locator, y después sigue el estado del kiosko que decide el locator
  (FR-AGENTKIOSK-001): si es `NORMAL`, lo quita como en FR-AGENTKIOSK-008 a FR-AGENTKIOSK-012, con el lanzador real y
  las suspendidas recordadas.
- **FR-AGENTKIOSK-015**: Al arrancar el device con el refuerzo no aplicado, el agente no cambia nada hasta que el
  estado del kiosko sea `LOCKED`.

## Errores

- **FR-AGENTKIOSK-016**: Un paquete que Android se niega a suspender se queda sin suspender y no cuenta como suspendido
  por el refuerzo; el agente lo anota, sin nombrarlo, una vez en su log por cada aplicación del refuerzo y no lo
  reintenta mientras dure. Si falla otro comando del refuerzo (pantalla de inicio, barra de estado, ajustes rápidos), el agente aplica el
  resto, deja una línea en su log y lo reintenta en su siguiente ciclo mientras siga en `LOCKED`.
- **FR-AGENTKIOSK-017**: El log del agente registra la aplicación y la retirada del refuerzo con su hora, sin ids,
  huellas, ubicaciones ni la lista de apps del device. Un ciclo sin cambios de estado ni fallos nuevos no escribe nada
  (como hoy, `agent/README.md`), tampoco la comprobación de la pantalla al frente.

## Lo que el refuerzo no toca

- **FR-AGENTKIOSK-018**: El agente sigue sin parar el locator, sin hablar con el server y sin capturar ni leer
  contenido privado; los permisos, la reinstalación y el arranque del locator funcionan igual (`FR-AGENTPERM`, #94). La
  comprobación existente de que el módulo no contiene órdenes de red ni de captura sigue igual de estricta.
- **FR-AGENTKIOSK-022**: El resto del watchdog sigue con su ciclo de 5 minutos (o el `WATCH_INTERVAL` configurado);
  solo seguir el estado del kiosko y devolver el kiosko al frente tienen los plazos de FR-AGENTKIOSK-001,
  FR-AGENTKIOSK-006 y FR-AGENTKIOSK-014.

## Documentación

- **FR-AGENTKIOSK-019**: `agent/README.md` describe el refuerzo: cuándo se aplica y se quita y con qué plazos, qué hace,
  qué apps suspende, la lista mínima, las pantallas permitidas al frente, la reproducción en curso, qué recuerda para el
  arranque y cómo se restaura. Añade a la lista de comprobación manual en el device de referencia con Android 14,
  comprobando cada cosa: con el kiosko visible, Inicio, Recientes y deslizar la barra de notificaciones no salen de él;
  una app suspendida no se abre; abrir el marcador normal devuelve el kiosko; la llamada de emergencia, una alarma y
  contestar una llamada entrante funcionan; una música que sonaba al aplicar el refuerzo sigue sonando y su app se
  suspende tras pausarla; al pasar a `NORMAL` vuelven el lanzador real, la barra, los ajustes rápidos y las apps; y tras
  reiniciar el device dentro de una franja el refuerzo vuelve, y tras reiniciarlo fuera de ella todo queda restaurado.

## Flujos

- **Noche**: a las 22:00 el locator pasa a `LOCKED` y muestra el kiosko. En menos de 10 s el agente aplica el refuerzo:
  Inicio vuelve al kiosko, la barra no se despliega y las apps no se abren. A las 07:00 el locator pasa a `NORMAL`; en
  menos de 10 s el agente lo quita: vuelven el lanzador real, la barra y las apps.
- **Llamada entrante**: a las 23:00 entra una llamada; la pantalla de llamada se ve y se puede contestar. Al colgar, se
  ve el kiosko.
- **Música en curso**: a las 22:00 suena música en una app; sigue sonando con el kiosko. A las 22:20 se pausa; en el
  siguiente ciclo la app queda suspendida y a las 07:00 vuelve a abrirse.
- **Pantalla no permitida**: con el kiosko visible, la persona del device abre el marcador desde una llamada perdida;
  en menos de 2 s vuelve el kiosko.
- **Reinicio dentro de la franja**: el device se reinicia a las 23:30; al arrancar, el agente vuelve a aplicar el
  refuerzo y el locator muestra el kiosko.
- **Reinicio pasada la franja**: el device se apaga a las 06:00 y se enciende a las 08:00; el agente aplica el refuerzo
  recordado y, al ver que el locator decide `NORMAL`, lo quita y todo queda como antes.

## Estados vacíos y errores

- Sin locator instalado: nunca hay refuerzo (FR-AGENTKIOSK-002).
- Ninguna app que suspender (todas en la lista mínima, reproduciendo o rechazadas por Android): el resto del refuerzo
  se aplica igual.
- Un paquete que Android no deja suspender: sigue abriéndose, pero su pantalla no está permitida al frente.

## Criterios de aceptación

Tests en `agent/tests/run.sh` con comandos falsos (como los actuales `pm`, `am`, `dumpsys`…, y los nuevos que haga
falta) que registran las órdenes recibidas y simulan el estado del device (lanzador, barra, apps con icono, paquetes
suspendidos, sesiones multimedia, pantalla al frente):

1. Con `LOCKED`, el kiosko queda como pantalla de inicio, la barra y los ajustes rápidos desactivados y suspendidas
   todas las apps con icono salvo la lista mínima; un paquete sin icono no se suspende (FR-AGENTKIOSK-003 a
   FR-AGENTKIOSK-005).
2. Al pasar a `NORMAL`, el estado simulado del device es idéntico al de antes del refuerzo, incluido un paquete que ya
   estaba suspendido antes y sigue suspendido (FR-AGENTKIOSK-008 a FR-AGENTKIOSK-012).
3. Con `LOCKED`, una pantalla no permitida al frente (otra app, el marcador normal) devuelve el kiosko; una permitida
   (alarma, marcador de emergencia, pantalla de llamada) no; con `NORMAL` nunca se devuelve (FR-AGENTKIOSK-006,
   FR-AGENTKIOSK-011).
4. Un cambio de estado se aplica dentro de 10 s y una pantalla no permitida se corrige dentro de 2 s, medidos con el
   reloj de los tests sin esperar el ciclo de 5 minutos (FR-AGENTKIOSK-001, FR-AGENTKIOSK-006, FR-AGENTKIOSK-022).
5. Un estado repetido no emite órdenes; sin locator instalado se restaura todo (FR-AGENTKIOSK-001, FR-AGENTKIOSK-002).
6. Una app reproduciendo no se suspende; al pasar su sesión a pausa se suspende en el ciclo siguiente y se restaura al
   pasar a `NORMAL` (FR-AGENTKIOSK-020). Una app con icono instalada durante el refuerzo se suspende en el ciclo
   siguiente (FR-AGENTKIOSK-021).
7. Arranque con el refuerzo recordado: se reaplica; si después el estado es `NORMAL`, se restaura con el lanzador y las
   suspendidas recordadas. Arranque sin refuerzo recordado: ninguna orden (FR-AGENTKIOSK-013 a FR-AGENTKIOSK-015).
8. Un paquete que Android rechaza suspender queda fuera, con una sola línea de log y sin reintento; un fallo de otro
   comando deja el resto aplicado, una línea de log y un reintento en el ciclo siguiente; el log no contiene ids,
   huellas, coordenadas ni nombres de paquetes del device (FR-AGENTKIOSK-016, FR-AGENTKIOSK-017).
9. Las comprobaciones existentes de que el módulo no contiene órdenes de red ni de captura siguen pasando sin
   relajarse (FR-AGENTKIOSK-018).
