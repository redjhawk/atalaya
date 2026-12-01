# Blocking review findings (round 1)

## R1-01 [spec] `apps/locator/app/src/main/java/com/jorge/locator/queue/QueueSender.kt:75`

FR-OFFQUEUE-012 says what a 200 does not include 'sigue en la cola', and FR-OFFQUEUE-013/026/027 say queued items are sent again later on their own. When a 200 confirms only some IDs, attempt() puts the unconfirmed IDs in `sent`, keeps going until nextBatch returns null, then cancels retryJob and resets `failures`. No retry is scheduled. Those items stay in the queue until a new report arrives or the network comes back, which on an idle device can be past 24 h, so they expire unsent. Suggested fix: if any element of a confirmed batch was not in the confirmation, treat the attempt as failed and schedule a retry (call failed()), or at least don't cancel the pending retry.

Triage: QueueSender.attempt() (lines 55-75) adds unconfirmed IDs of a 200 batch to `sent`, then cancels retryJob and schedules nothing, so items left in the queue wait for an external trigger and can expire unsent, against FR-OFFQUEUE-012/013.

