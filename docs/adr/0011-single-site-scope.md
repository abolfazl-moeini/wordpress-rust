# ADR 0011: Single-site core first

Date: 2026-11-16

## Context

The owner asked to stop multisite work and continue the actual core, then explicitly
approved deferring legacy theme compatibility, XML-RPC and WXR import/export.
These are phase decisions; the existing broad specification retained them as
requirements and needed consistent milestone/fixture boundaries.

## Decision

SPEC §2.4 now makes the current phase single-site and defers those four features.
Retain their detailed sections for later. Keep block themes, shared core APIs,
REST, auth/security, media, the editor/admin and single-site CLI in scope.
Classic-style theme integration is deferred; this does not remove shared Loop,
query, template-tag, navigation or widget behavior required by active core.

Fresh sites remain the supported starting point. The database ownership guard
continues to forbid opening PHP WordPress databases; deferred WXR must not be
advertised as an available migration route. Test-only fixture seeding/conversion
remains allowed. Unsupported feature paths stay explicit and are never counted
as passing implementations. Active milestone exits exclude the approved deferred
features; existing inexpensive regression cases remain intact.

Stop the unfinished extra multisite setup, archive its unverified scripts under
docs/deferred/multisite, and preserve ignored private resources without dropping
any databases. No extra multisite HTTP listener remains. No further feature cuts
have been approved; broad WP-CLI/editor/admin deferral remains only a suggestion.

## Consequences

Prioritize the single-site data/query and rendering path and its required
foundations. Multisite fixtures and classic-theme-only acceptance cases resume
later with owner direction. The current smoke fixture is still not the full
active M0 matrix, and these scope cuts do not turn existing core failures green.
