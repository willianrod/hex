# Hex

Hex is a local, observable native voice appliance for dictation, meeting capture, and annotation. This glossary names the live meeting research concepts.

## Meeting research

**Research trigger**:
The user's action during a recording — a global shortcut or a configured spoken phrase heard on the local microphone — that starts a **research request**.
_Avoid_: wake word, command, query

**Research request**:
One lookup of a question that is asked in or inferred from the current meeting, run through the **research session** and shown on a **research card**. A newer **research trigger** supersedes any running request.
_Avoid_: search, lookup, prompt

**Research card**:
The overlay panel attached to the meeting capsule that shows a **research request**: the interpreted question, live status, streaming answer, **research sources**, and the Copy, Save, and Close actions.
_Avoid_: popup, popover, alert, transcript

**Research session**:
The dedicated agent conversation scoped to one meeting, in which **research requests** run and share context across triggers.
_Avoid_: chat, thread, job

**Research source**:
A meeting, document, issue, or message the agent consulted for a **research request**, identified by its service, title, and link when available.
_Avoid_: citation, reference, result

**Saved research**:
A finished **research request** — its question, answer, **research sources**, and time — that the user explicitly kept in the meeting's record. Only **saved research** survives the meeting; unsaved answers are never stored.
_Avoid_: note, bookmark, history

**Research workspace**:
The folder or code repository whose docs and code a **research session** treats as its project; it follows the agent's most recently active workspace unless the user pins one.
_Avoid_: repo, project, directory
