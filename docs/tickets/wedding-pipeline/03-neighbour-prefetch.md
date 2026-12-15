# 03: Neighbour prefetch for the strip

Spec: [`docs/specs/wedding-pipeline.md`](../../specs/wedding-pipeline.md)

**What to build:** The strip prepares the next and previous photograph's cached
develop and thumbnail before the arrow is pressed. Stepping through a wedding
folder has no decode pause. A fast scrub does not fill memory with frames that
were skipped.

**Blocked by:** None

**Status:** ready-for-agent

- [ ] A step requests the next and previous item's cached develop, through the
      existing preview cache and kept-develop store. No new decoder.
- [ ] The request is cancelled when the source changes, and a result that
      arrives for another photograph is dropped.
- [ ] At most two neighbours are prepared, and a fast scrub does not queue more.
- [ ] A prepared neighbour makes the next open show a developed frame instead
      of the placeholder, on the test folder.
- [ ] The interactive preview stays within the 38% contract; prefetch never
      reads full size.
- [ ] Memory stays bounded with 300 items: the prepared set is two, and the
      existing cache limits still apply.
- [ ] The step shows no placeholder frame when the neighbour was prepared.
- [ ] A timing record goes in this ticket: host, build mode, image size,
      preview scale, step time warm and cold.

**Notes:** Thumbnail prefetch already exists in the grid and strip through the
rules module. This extends the same idea to the develop frame, using the cache
that already serves a return to a photograph.
