# 06: Saved research in Markdown export and `hex meetings show --md`

**What to build:** **Saved research** appears in the exported meeting Markdown and in `hex meetings show --md` under a `## Research` section, following existing export ownership and retention rules.

**Blocked by:** 05 — Save research to the meeting record and Meetings detail

**Status:** done

- [x] The exported meeting Markdown includes a `## Research` section when saved entries exist, with each entry's question, time, answer, and sources; the section is omitted when there is no saved research.
- [x] The Research section is written on the initial finish export and preserved on later Hex-owned export rewrites (notes regeneration, tag changes, renames, and other existing rewrite paths).
- [x] Existing export ownership and hash guards are respected: user-edited exported Markdown is never overwritten, while Hex-owned files get the updated Research section; export naming and separate notes-file behavior stay intact.
- [x] `hex meetings show --md` renders the same saved Research section in trigger order with question, time, answer, and sources; `hex meetings show --json` and MCP response contracts remain unchanged.
- [x] Meetings recorded before this feature or with no saved research render unchanged in exports and CLI output; retention expiry and `hex meetings delete`/Trash follow the meeting record without altering exported Markdown beyond existing rules.
- [x] Tests cover finish export with saved research, notes/tag/rename rewrites preserving the section, user-edited export not overwritten, empty omission, `hex meetings show --md` output, unchanged JSON output, and old meetings.

## Closure

Implemented and merged in `2634f041`; final feature fixes landed through `76d4b232`. Acceptance verified on `feature/meeting-research` (full Linux verification recorded in `spec.md`).
