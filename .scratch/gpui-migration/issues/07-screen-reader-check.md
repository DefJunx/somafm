# 07 Screen-reader and keyboard check

Status: resolved
Blocked by: 03, 04, 05, 06

## Goal
A manual check that the GPUI app is usable with a screen reader and the keyboard alone. Covers user stories 35 and 36. This phase can block cutover.

## Spec sections
- [Implementation Decisions](../spec.md#implementation-decisions) (Accessibility, phase 7)
- [Testing Decisions](../spec.md#testing-decisions) (manual checks)
- [Further Notes](../spec.md#further-notes) (AccessKit quality unverified)
- [User Stories](../spec.md#user-stories)

## Acceptance criteria
- [ ] Manual check: write a CHECK checklist under `## Manual check` covering Orca on Linux, plus VoiceOver and Narrator when available.
- [ ] The checklist covers each control announced with role, name and state: Tiles, transport, volume, heart, settings, and the window opened from the tray.
- [ ] The checklist covers keyboard use: every control reachable and operable, with visible focus.
- [ ] Results are recorded under the checklist with the OS, screen reader version and pass/fail per item.
- [ ] Any failure is listed in the issue with what was heard or seen, so it can be triaged before cutover.

## Comments

2026-12-14: Manual check not run. The owner accepted any screen-reader and keyboard failures to unblock cutover (issue 09). Failures found later are triaged as new issues.
