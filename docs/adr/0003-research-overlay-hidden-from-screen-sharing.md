# Research overlay is hidden from screen sharing by default

A **research card** can show internal Slack, Confluence, GitHub, and past-meeting content mid-call, so the overlay is excluded from OS screen sharing and capture by default (macOS `sharingType = none`, Windows display affinity, best effort per compositor on Linux) and is never included in Hex's own captures unless the user opts in to showing overlays. The overlay still appears locally on the user's display, including over the call app, as a non-activating Rune overlay attached to the meeting capsule.

## Considered Options

- **Treating it like other Hex overlays**: rejected because a card shown while sharing a screen or recording would expose internal research to call participants or end up in recordings; placement on another display is not a reliable guard, especially on single-display setups.

## Consequences

- On platforms or compositors where exclusion is unavailable, the card falls back to normal overlay behavior; the limitation is documented rather than silently assumed.
- Users who want research visible in recordings or shares can opt in, mirroring the existing capture-overlay preference.
