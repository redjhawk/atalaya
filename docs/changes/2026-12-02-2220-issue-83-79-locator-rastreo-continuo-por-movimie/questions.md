# Questions for issue #83

1. **Texto de la notificación.** La issue dice: «Siempre que el servicio corre, la notificación permanente dice
   «rastreo activo»». Hoy (FR-FGSERVICE-012) dice «Atalaya activo» en reposo y «Obteniendo la ubicación» durante un
   fix one-shot, y la comprobación manual del agente (`agent/README.md`) busca «Atalaya activo». ¿Qué texto debe
   mostrar?
   - a) «Rastreo activo» siempre, también durante un one-shot (desaparece «Obteniendo la ubicación»).
   - b) «Rastreo activo» en reposo (sustituye a «Atalaya activo») y «Obteniendo la ubicación» durante un one-shot.
   - c) Otro texto u otra combinación (por ejemplo, distinto si el device está quieto o en movimiento); indicad cuál.

   Con a) o b), la comprobación manual del agente que busca «Atalaya activo» tendrá que cambiar fuera de la factoría,
   porque la factoría no edita `agent/`.
