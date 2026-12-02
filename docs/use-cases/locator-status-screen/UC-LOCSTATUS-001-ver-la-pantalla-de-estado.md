# UC-LOCSTATUS-001: Ver la pantalla de estado del locator

Especificación: `docs/specifications/locator-status-screen/functional.md`.

## Actor

Persona del device (o el operador al desplegarlo), en el device.

## Precondiciones

- El locator está instalado en el device, en la versión "0.1.0".
- Android tiene concedidos a la app la ubicación precisa y las notificaciones, y no la ubicación en segundo plano.
- El idioma del device puede ser cualquiera (p. ej. inglés).

## Flujo principal

1. La persona abre el locator desde el lanzador.
2. El locator muestra la pantalla de estado (FR-LOCSTATUS-001) y lee en ese momento la versión y el estado de los
   permisos.
3. La pantalla muestra, en español:
   - "Atalaya Locator" y la versión "0.1.0", la misma que figura en los ajustes de Android para la app;
   - "Ubicación precisa: concedido";
   - "Ubicación en segundo plano: no concedido";
   - "Notificaciones: concedido";
   - bajo los apartados de alta y conexión: último fix, último envío al server y conexión de comandos, los tres con
     "sin datos". Desde #27, último envío al server muestra el último lote confirmado y la pantalla añade "Elementos
     en cola" (UC-OFFQUEUE-005).
4. La persona deja la pantalla abierta. Mientras está en primer plano, nada de lo mostrado cambia.

## Flujos alternativos

- **A1. Instalación nueva, sin permisos**: Android no tiene concedido ningún permiso a la app. En el paso 3 los tres
  permisos aparecen como "no concedido". La pantalla no pide ninguno.
- **A2. Solo ubicación aproximada**: Android tiene concedida la ubicación aproximada pero no la precisa. En el paso 3
  la pantalla muestra "Ubicación precisa: no concedido".
- **A3. Permiso cambiado en los ajustes**: con la pantalla abierta, la persona va a los ajustes de Android, concede
  la ubicación en segundo plano y vuelve al locator. Al volver a primer plano la pantalla lee de nuevo los datos y
  muestra "Ubicación en segundo plano: concedido". Si la persona retira un permiso y vuelve, ese permiso pasa a
  "no concedido".
- **A4. Busca una acción**: la persona busca un botón para conceder permisos o ir a los ajustes. La pantalla no tiene
  botones ni acciones; los permisos solo se cambian desde los ajustes de Android.

## Flujos de error

No hay estados de carga ni de error: todos los datos son locales y se leen al instante.

## Postcondiciones

- La persona sabe qué app y versión tiene instalada y qué permisos tiene concedidos.
- Abrir la pantalla no ha pedido ningún permiso ni cambiado ningún ajuste del device.
- No se ha obtenido ubicación, enviado nada al server ni abierto la conexión de comandos.

## Requisitos cubiertos

FR-LOCSTATUS-001, FR-LOCSTATUS-002, FR-LOCSTATUS-003, FR-LOCSTATUS-004, FR-LOCSTATUS-005, FR-LOCSTATUS-006,
FR-LOCSTATUS-007, FR-LOCSTATUS-008.
