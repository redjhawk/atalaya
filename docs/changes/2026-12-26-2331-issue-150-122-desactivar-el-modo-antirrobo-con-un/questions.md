# Questions for #150

1. One acceptance criterion says "el botón desactiva la activación vigente y el rastreo y las ráfagas cesan". The
   locator on `main` does neither the high-frequency tracking (one fix every 30 s) nor the bursts: it has no
   anti-theft code at all, and no merged issue builds them. #155 only adds burst intake on the server. Which do you want?
   - a) This issue waits for the issue that makes the locator do high-frequency tracking and bursts. Please give its
     number; the factory resumes once it is merged, and this spec then adds "tracking and bursts stop within N s of a
     successful deactivation".
   - b) Build #150 now without that criterion. The button closes the activation on the server and the locator shows the
     mode as inactive. The issue that adds tracking and bursts must then stop them when the mode is no longer active,
     and it checks that in its own tests.
   - c) Something else (describe it).

Already specified, change them if you disagree:
- The button sends the request straight away, with no confirmation dialog. The PIN is left to #140.
- Without a connection the button fails and says so. Nothing is queued for later.
- Deactivating from the device when nothing is active returns `200` "inactive", not `409`.
- The device cannot renew.
- The button sits on the locator's status screen.
