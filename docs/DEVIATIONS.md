# Behavioral deviations

Standing product deviations are defined in SPEC.md §2.3. No additional product
behavioral deviations have been approved or implemented.

Unimplemented functions and HTTP entry points remain gaps, returning HTTP 501;
they are failures in the differential report, not accepted deviations.

The native harness decision is recorded in SPEC.md §11.1 and ADR 0001. The PHP
development server is test infrastructure, not a product behavior deviation or
an approved performance baseline.
