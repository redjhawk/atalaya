# UC-BURSTRET-001 Purgar las ráfagas con más de 30 días

Especificación: `docs/specifications/burst-retention/functional.md`.

## Actor

- Principal: server (sin intervención de nadie).
- Beneficiario: persona del panel, que deja de ver en la página de capturas las ráfagas borradas.

## Precondiciones

- El server está en marcha, con o sin `ATALAYA_RETENTION_HOURS` (cualquier valor válido).
- La base de datos guarda ráfagas, con sus archivos, de uno o varios devices, revocados o no, con `ts` diversos.

## Flujo principal

1. Llega la purga periódica (como máximo una hora después de la anterior) y, además de los fixes y las muestras, el
   server purga las ráfagas.
2. El server calcula la edad de cada ráfaga como la hora actual de su reloj menos el `ts` de la ráfaga (no el `ts` de
   su fix ni el momento en que la recibió).
3. El server borra cada ráfaga, de todos los devices, cuya edad es estrictamente mayor que 30 días (720 horas), con
   todos sus archivos, tenga los tres, algunos o ninguno.
4. El server conserva, con todos sus archivos y los mismos bytes, las ráfagas cuya edad es igual o menor que 30 días,
   incluidas las de edad negativa (`ts` posterior a la hora del server).
5. El server no cambia ningún otro dato: alta, último contacto, comandos, activaciones y eventos del modo antirrobo,
   números de aviso y resultados, alarma, información del device, política de llamadas, agenda y franjas. Los fixes y
   las muestras siguen solo su propia retención.
6. La persona del panel recarga la página de capturas o consulta `GET /anti-theft/{device}/bursts`: las ráfagas
   borradas no aparecen y las recientes siguen con sus fotos y su audio.
7. La persona pide un archivo de una ráfaga borrada: el server responde `404`.

## Flujos alternativos

- **A1. Nada que borrar**: en el paso 3 ninguna ráfaga supera los 30 días. No se borra nada y no cambia nada visible.
- **A2. Device sin ráfagas tras la purga**: en el paso 6 la página muestra «Sin capturas registradas» y la consulta
  devuelve `{"bursts": []}`.
- **A3. Límite**: una ráfaga de 30 días y 1 minuto se borra; una de exactamente 30 días, o de 29 días y 23 h 59 min, se
  conserva.
- **A4. Device revocado**: sus ráfagas antiguas se borran igual que las de un device con huella.
- **A5. Retención de fixes distinta**: con `ATALAYA_RETENTION_HOURS=24`, una ráfaga de 29 días se conserva y una de 31
  días se borra.

## Flujos de error

- Ver UC-BURSTRET-004 (la purga falla).

## Postcondiciones

- Ninguna ráfaga se conserva más de 30 días y una hora desde su `ts`.
- Ningún listener tiene una ruta nueva: la purga no se puede pedir por HTTP.

## Requisitos cubiertos

FR-BURSTRET-001, FR-BURSTRET-002, FR-BURSTRET-003, FR-BURSTRET-005, FR-BURSTRET-007.
