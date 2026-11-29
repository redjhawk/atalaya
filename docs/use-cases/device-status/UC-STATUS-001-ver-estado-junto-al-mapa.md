# UC-STATUS-001: Ver el estado del device junto al mapa

Especificación: `docs/specifications/device-status/functional.md`.

## Actor

Persona del panel, en un navegador, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con el panel (puerto 8081) accesible.
- El device de ejemplo `dev-ejemplo-1` está dado de alta.
- El server ha aceptado telemetría de ese device: su última muestra es batería 72, sin cargar, red `mobile` con
  señal -90, y su último contacto es de hace menos de un minuto.

## Flujo principal

1. La persona del panel abre la página del mapa de `dev-ejemplo-1` (`GET /map/dev-ejemplo-1`).
2. La página pide el estado del device al server (UC-STATUS-002) sin que la persona pulse nada.
3. Mientras llega la respuesta, el bloque de estado indica que se está cargando.
4. Junto al mapa, la página muestra:
   - batería "72 %" y "sin cargar";
   - red "Datos móviles" con "-90 dBm";
   - última vez visto "hace menos de 1 min".
5. La persona deja la página abierta más de dos minutos. Sin recargar ni pedir datos de nuevo al server, la última
   vez visto pasa a "hace 2 min" o más (se actualiza al menos una vez por minuto).
6. La persona cambia el día seleccionado en el mapa. La traza cambia; el bloque de estado sigue igual.

## Flujos alternativos

- **A1. Device cargando**: la última muestra trae `charging: true`; la batería se muestra con "cargando".
- **A2. Red WiFi**: la red es `wifi`; se muestra "WiFi" y su señal en dBm.
- **A3. Muestra sin señal**: la muestra no trae `signal` y el tipo no es `none`; se muestra el tipo de red y
  "señal desconocida".
- **A4. Device sin cobertura**: la red de la última muestra es `none` y el último contacto es de hace 3 horas; se
  muestra "Sin red", sin señal, y "hace 3 h".
- **A5. Último contacto antiguo**: la última vez visto sigue el redondeo hacia abajo: "hace N min" de 1 minuto a
  menos de 1 hora, "hace N h" de 1 hora a menos de 24 horas, "hace N d" a partir de 24 horas.
- **A6. Reloj del navegador atrasado**: el último contacto es posterior al reloj del navegador; se muestra "hace
  menos de 1 min".
- **A7. Device que nunca ha reportado**: el device está dado de alta pero el server nunca aceptó telemetría suya
  (`last_contact` es `null`). En el paso 4 la página muestra un mensaje que dice que el device no ha reportado
  nunca, sin batería, red ni última vez visto.
- **A8. Contacto sin muestras**: el device tiene último contacto pero ninguna muestra (solo envió fixes). En el
  paso 4 la página muestra la última vez visto y dice que no hay datos de batería ni de red.

## Flujos de error

- **E1. Falla la carga del estado**: el server responde con error (p. ej. `503`) o la red falla. El bloque de
  estado muestra un mensaje de error y no muestra batería, red ni última vez visto. El mapa y la traza siguen
  funcionando.
- **E2. Device inexistente**: la persona abre el mapa de `dev-no-existe`. La página muestra el mensaje de device
  inexistente (FR-MAP-020) y no muestra estado.

## Postcondiciones

- La persona del panel sabe la batería, la red y hace cuánto se supo del device, o que nunca ha reportado.
- Ningún dato del server cambia.

## Requisitos cubiertos

FR-STATUS-011, FR-STATUS-012, FR-STATUS-013, FR-STATUS-014, FR-STATUS-015, FR-STATUS-016, FR-STATUS-017,
FR-STATUS-018, FR-STATUS-019, FR-STATUS-020, FR-STATUS-021.
