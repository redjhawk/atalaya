# UC-ALARM-001: Hacer sonar la alarma

Especificación: `docs/specifications/anti-theft-alarm/functional.md` (#199, parte de #142).

## Actor

Persona del panel, con su sesión. Secundario: device (simulado en este cambio).

## Precondiciones

- El server está en marcha con sus dos listeners; el device está dado de alta.
- El device tiene una activación del modo antirrobo vigente (UC-ANTITHEFT-001).

## Flujo principal

1. La persona del panel pide hacer sonar: `POST /anti-theft/{device}/alarm/sound`.
2. Sin alarma actual en `pending` ni en `ringing`, el server crea una alarma `pending` y un comando `SOUND_ALARM` en
   `pending`, juntos, y responde `201` con la alarma (FR-ALARM-002).
3. El device recibe el comando por la conexión de comandos (en menos de 1 s) o por `GET /commands/{device}`. La alarma
   sigue `pending` (FR-ALARM-007).
4. El device confirma con ack `ok`: la alarma pasa a `ringing`, con `started_at` la hora del ack y `ends_at` 15 minutos
   después (FR-ALARM-010).
5. Hacer sonar no crea `RELOAD_ANTI_THEFT` ni `ANTI_THEFT_CHANGED`, no registra evento ni aviso y no manda SMS ni
   llamadas (FR-ALARM-033). El comando no cuenta como pendiente para otros comandos (FR-ALARM-032).

## Flujos alternativos

- **A1. Ya pendiente o sonando**: `200` con la alarma actual, sin crear nada (FR-ALARM-003). Peticiones simultáneas dejan
  una alarma y un `SOUND_ALARM`, con el mismo `id` en todas las respuestas (FR-ALARM-006).
- **A2. Tras una alarma parada o en error**: se crea otra con otro `id` (`201`); la anterior no cambia (FR-ALARM-005).
- **A3. El device responde `error`**: la alarma pasa a `error`, con `ended_at` la hora del ack; se puede volver a pulsar
  (FR-ALARM-011).
- **A4. Ack tardío**: el ack de un `SOUND_ALARM` cuya alarma ya terminó sigue las reglas del ack y no cambia la alarma
  (FR-ALARM-012).
- **A5. Formato y reglas de comando**: `SOUND_ALARM` lleva `id`, `type`, `alarm_id`, `status` y `created_at`, y se entrega
  y confirma como cualquier comando (FR-ALARM-030, FR-ALARM-031).

## Flujos de error

- **E1. Sin activación vigente** (nunca activado, desactivado o con el fin pasado): `409` con texto de modo no activo; no
  se crea alarma ni comando (FR-ALARM-004).
- **E2. Device inexistente**: `404`, sin crear nada (FR-ALARM-038).
- **E3. Fallo de la base de datos**: `503`; no queda una alarma sin su `SOUND_ALARM` ni un ack que cambie el comando sin
  la alarma (FR-ALARM-040).

## Postcondiciones

- Una alarma nueva en `pending` con su `SOUND_ALARM`, o la ya existente sin cambios; el estado solo pasa a `ringing` o
  `error` cuando el device confirma. Las alarmas de otros devices no cambian (FR-ALARM-039).

## Requisitos cubiertos

FR-ALARM-001 a FR-ALARM-007, FR-ALARM-010 a FR-ALARM-012, FR-ALARM-030 a FR-ALARM-033, FR-ALARM-038 a FR-ALARM-040.
