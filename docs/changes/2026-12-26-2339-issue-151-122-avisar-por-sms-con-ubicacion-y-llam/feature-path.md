# Feature path — #151 avisos del modo antirrobo

Provisional. The specification is partial, and how the numbers are edited in the panel and how the panel reports
"no recipients" are open questions (`questions.md`, 1 and 7). This file is rewritten once they are answered.
The SMS and the call happen outside what the verifier can reach. Automated tests cover them with fakes of the sender,
and so do expiry and deletion.

## Journey: anti-theft cycle with no alert numbers

1. The panel person opens the alert numbers of an enrolled example device that never had any saved. The list is empty.
2. The panel person activates the anti-theft mode of that device. The activation is created and recorded as before,
   with an end one hour later, even though there are no recipients.
3. The panel person renews and then deactivates it. Both events are recorded as before.

## Journey: configure alert numbers

1. The panel person adds the example number `+15555550101` to the device's alert numbers. The list now shows it.
2. The panel person tries to add `5555550102` (no `+`). The server refuses it, and the list still shows only
   `+15555550101`.
3. The panel person removes `+15555550101`. The list is empty again.
