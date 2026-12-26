# No use cases

Issue #224 is an internal refactoring: one helper for the "vigente" anti-theft query, used by `vigente` and `device_status` in `server/src/anti_theft.rs`. It adds no user-visible behaviour. The panel and the device keep seeing what `anti-theft-mode` already defines (FR-ANTITHEFT-017, FR-ANTITHEFT-032), and the existing use cases for that subject already cover it.
