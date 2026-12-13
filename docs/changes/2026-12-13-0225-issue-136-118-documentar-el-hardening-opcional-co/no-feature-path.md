# No feature path

This change only adds a section to `docs/OPERATIONS.md` about the optional fixed dialing (FDN) on the device's SIM. The
operator enables it by hand on the device. No component changes: the server, the panel, the locator and the agent
behave the same. The running server shows nothing new over HTTP, so the verify stage has nothing to drive. Review the
documentation against `docs/specifications/fdn-hardening/functional.md` (FR-FDN-001 to FR-FDN-010).
