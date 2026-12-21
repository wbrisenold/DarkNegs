# Ticket governance

Tickets optimize for correct current behavior, not compatibility with incorrect behavior.

- Behavior may change when audit evidence shows current behavior is wrong or weaker.
- Legacy code, adapters, cache entries, serialized fields, and migration paths may be removed when no longer needed.
- Resetting state or invalidating caches is allowed when required for correctness.
- Do not preserve legacy behavior only to avoid migration work.
- Record removed behavior, reset scope, and user-visible impact in parent and child tickets.
- Keep safety boundaries: do not remove source originals, sidecars, export atomicity, licenses, or security controls without explicit ticket scope.
- Every child ticket inherits this policy and must reread parent ticket plus relevant repository scope before each implementation pass.
