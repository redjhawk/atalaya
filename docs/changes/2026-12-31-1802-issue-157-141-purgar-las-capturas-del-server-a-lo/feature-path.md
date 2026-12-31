# Feature path: retención de 30 días de las ráfagas (issue #157)

Precondición: el server está en marcha con su configuración por defecto y el device de prueba dado de alta con su
huella de ejemplo. Coordenadas ficticias; los archivos son unos pocos bytes de relleno, no fotos ni audios reales.

El borrado solo ocurre en una purga (al arrancar o cada hora), que el verificador no puede provocar ni esperar. Por
HTTP solo comprueba que una ráfaga reciente, aunque tenga casi 30 días, se conserva con sus archivos. Los tests de
integración, con el reloj del server controlado, cubren el borrado: criterios 1 a 5 (ráfaga de 31 días borrada con
sus archivos y de 29 días conservada, límite de 30 días, edad desde el `ts`, ráfagas incompletas, devices revocados),
6 (ningún otro dato cambia), 7 (independiente de `ATALAYA_RETENTION_HOURS`), 8 (purga al arrancar), 9 (registro de
nuevo de un ID purgado) y 10 (purga fallida) de `burst-retention`.

## Una ráfaga de hace 29 días sigue en el panel

1. El device, con su huella, registra la ráfaga `burst-demo-0157` con fecha y hora de hace 29 días y un fix ficticio.
   Observa `200` con `{"id": "burst-demo-0157", "files": []}`.
2. El device sube la foto frontal, la foto trasera y el audio de esa ráfaga. Observa `200` cada vez, hasta `files`
   `["front_photo", "back_photo", "audio"]`.
3. La persona del panel consulta las ráfagas del device. Observa `burst-demo-0157` con su fecha y hora de hace 29
   días, su fix y los tres archivos.
4. La persona del panel pide la foto frontal, la trasera y el audio de `burst-demo-0157`. Observa `200` con
   exactamente los bytes subidos en cada uno.
