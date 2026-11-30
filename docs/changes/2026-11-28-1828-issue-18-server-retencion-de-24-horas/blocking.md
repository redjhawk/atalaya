# Blocking findings of the verify stage

## Step failed: Default retention 4: operator stops and restarts server with same configuration

Not executable: this stage may only drive the server over HTTP and must not run the server binary, so it cannot restart the server.

## Step failed: Default retention 5: after reload, today still shows 1 h fix, previous day empty, status unchanged

Not verified because the restart could not be done. Before any restart the 30 h fix is still stored, which is expected: the purge only runs at startup.

## Step failed: Configured retention 1-4: start with 2 h retention, send fixes from 3 h and 1 h ago, restart, map shows only 1 h fix

Not executable: the stage cannot start or restart the server with a retention setting.

