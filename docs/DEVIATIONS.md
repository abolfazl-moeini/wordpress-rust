# Behavioral deviations

Standing product deviations are defined in SPEC.md §§2.3 and 5.3. The storage
consequence below follows the mandatory JSON format in §5.3.

## Autoload size measures JSON storage

Reference: wp-includes/option.php::wp_filter_default_autoload_value_via_option_size.
The default autoload heuristic measures the bytes produced by maybe_serialize.
Rust measures its actual SPEC §5.3 stored bytes, including the JSON string guard.
JSON and PHP serialization can have different byte lengths, so the inferred
`auto`/`auto-off` choice can differ near the filtered size threshold (150000 bytes
by default). Explicit boolean/on/off choices keep their source behavior. This is
a consequence of the required storage substitution, not a separate size policy.

The harness retains an unmodified PHP-storage oracle and reports every mismatch
as native-options:NNNN. A separate, explicitly labeled SPEC5.3 oracle runs the
same actual WordPress APIs and the actual WordPress size function, substituting
only the stored payload passed to that function. The direct 192-program policy
corpus remains unmodified. Native mismatches are never converted into passes or
excluded from reports. Both corpora and their source/storage metadata are checked.

## Initial single-site phase

Owner decision 2026-11-16: multisite, legacy/classic theme compatibility, XML-RPC
and WXR import/export are later work (SPEC §2.4; ADR 0011). Their detailed contracts
are retained, with feature-specific acceptance deferred. They are not reported as
working. Active core tests remain intact; shared single-site/block-theme behavior
is still required. PHP database opening remains unsupported, and startup messages
must not present deferred WXR as an available migration workflow.

## Unimplemented behavior

Unimplemented functions and HTTP entry points remain gaps, returning HTTP 501;
they are failures in the differential report, not accepted deviations.

The native harness decision is recorded in SPEC.md §11.1 and ADR 0001. The PHP
development server is test infrastructure, not a product behavior deviation or
an approved performance baseline.

## Failed fresh-install data initialization rolls back

The Rust fresh installer holds its empty-database lock through initialization and
wraps data writes in one transaction. If a later initialization step fails, its
earlier option/role writes are rolled back and the command reports failure.
MySQL's implicitly committed schema remains unmarked for inspection; retries
refuse it. WordPress's separate initialization queries do not provide this
transactional rollback. The operator therefore gets empty tables instead of a
partially populated failed installation. ADR 0012 records the choice.

`installer:default-options-roles` denies the final role upsert after the bulk
option insert, checks that data is empty despite advanced AUTO_INCREMENT state,
and verifies that the installer lock was released. Successful data state still
matches the pinned PHP initializer, apart from the mandated JSON storage codec.
