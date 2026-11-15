# Deferred multisite draft

Owner decision, 2026-11-16: postpone multisite and return to single-site core.
The disabled files here preserve the unfinished installer/fixture draft. They are
not active harness entrypoints and must not be used as acceptance evidence.

The attempted setup created separate project-local database accounts/databases
and an ignored site copy under harness/.local/wordpress-multisite. Fixture setup
failed because the copy did not bootstrap as multisite. No validated multisite
fixture transfer or Rust target configuration exists. The extra HTTP listener on
127.0.0.1:8082 is stopped; the original reference remains on 127.0.0.1:8081.

Partial databases/site files and their mode-0600 credentials remain ignored and
inactive, preserving work without dropping data. The draft uses the shared,
isolated native MySQL instance; it does not install Docker or alter system MySQL.
Resume only after the owner reactivates this feature and revalidate the actual
resources before running anything. No multisite completion is claimed.
