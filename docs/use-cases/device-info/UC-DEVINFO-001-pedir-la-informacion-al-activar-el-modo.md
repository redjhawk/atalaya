# UC-DEVINFO-001: Pedir la información al activar el modo

Especificación: `docs/specifications/device-info/functional.md` (#204, parte de #143).

## Actor

Persona del panel (o la persona que lleva el device, desde él). Secundario: server.

## Precondiciones

- El device está dado de alta y no tiene activación vigente (o la activación crea una nueva).

## Flujo principal

1. Se activa el modo antirrobo y la activación responde `201` (desde el panel o desde el device).
2. El server, en la misma operación, crea una petición de información en `pending` con `requested_by` `server` y
   `requested_at` la hora de la activación, y un comando `REQUEST_DEVICE_INFO` en `pending` con su `request_id`
   (FR-DEVINFO-001, FR-DEVINFO-004).
3. La activación, su petición y su comando se guardan juntos (FR-DEVINFO-006).
4. La página del modo muestra «Información: pendiente» (UC-DEVINFO-008).

## Flujos alternativos

- **A1. Ya hay una petición en `pending`**: la activación no crea otra petición ni otro comando (FR-DEVINFO-004).
- **A2. La activación responde `200` con la vigente, renovar, desactivar, expirar, peticiones rechazadas y consultas**:
  no crean ninguna petición (FR-DEVINFO-005).
- **A3. Sin avisos**: no manda SMS ni llamadas, no crea `RELOAD_ANTI_THEFT` ni `ANTI_THEFT_CHANGED` por la petición
  (FR-DEVINFO-022).
- **A4. Peticiones simultáneas**: una activación simultánea con «Pedir información» deja una sola petición `pending`
  (FR-DEVINFO-010).

## Flujos de error

- **E1. Fallo de la base de datos**: `503`; no queda la activación sin su petición ni una petición sin su activación o
  sin su comando (FR-DEVINFO-006).

## Postcondiciones

- Hay una petición `pending` y un `REQUEST_DEVICE_INFO` a la espera del device.

## Requisitos cubiertos

FR-DEVINFO-001, FR-DEVINFO-004 a FR-DEVINFO-006, FR-DEVINFO-010, FR-DEVINFO-022.
