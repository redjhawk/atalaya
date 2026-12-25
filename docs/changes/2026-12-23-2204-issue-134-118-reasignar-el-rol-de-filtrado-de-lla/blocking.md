# Blocking review findings (round 1)

## R1-01 [spec] `agent/README.md:146`

FR-AGENTROLE-010 asks for the checklist step: 'tras reiniciar sin rol, el locator lo tiene tras el primer ciclo'. Step 7 says 'After a reboot, the call-screening role is still held', which checks that the role persists. It does not check that the agent assigns the role in the first cycle after boot (FR-AGENTROLE-003). A device that keeps the role across reboots passes this step even when the agent does nothing. Suggested fix: 'Remove the role, reboot: after the first cycle the log shows "call screening role assigned" and cmd role get-role-holders prints the locator.' Step 6 could also say 'or pick another call-screening app', as the FR does.

Triage: agent/README.md:146 step 7 only checks that the role persists after reboot. FR-AGENTROLE-010 asks to reboot without the role and check that it is assigned in the first cycle, so the requirement is not met.

