# 0003. Preserve the admin experience during the Rust transition

**Status:** Proposed

**Date:** 2026-12-26

## Context

Administrators need existing links, forms, search results, downloads and saved records to keep working through upgrades.

## Decision

Move one behavior at a time to Rust. Begin with release naming and submission readiness, then move shared formats, service operations and screens. Render pages on the server and use standard browser controls where they preserve the existing interaction. Test any compiled browser component in the supported browsers under the same settings as the current panel before adopting it.

## Consequences

Each step must reproduce the existing results for the same inputs, including empty states and failures. Compare downloads byte for byte. Check focus, keyboard navigation, themes and layouts on phone, tablet and desktop. Keep the previous version usable with records created by the new version.

Check generated browser bindings and assets separately. A screen that still depends on application code written in JavaScript or TypeScript is only partially migrated. A screen remains on its current implementation until the entire workflow is available.

## Compatibility checklist

- [ ] Every role can reach the same screens and perform the same actions. A restricted action still returns the same result.
- [ ] Sign-in, renewal, expiry and sign-out preserve the current destinations and messages, including invitations and open tabs.
- [ ] History keeps the same entries and order after simultaneous updates, restarts and upgrades. Filters and downloads agree.
- [ ] Existing clients receive the same fields, types, status codes, headers and error responses for valid and invalid requests.
- [ ] An older version can read and update records that the new version created without losing fields or repeating an action.
- [ ] Existing forms, downloads and integrations produce the same results with synthetic records, including retries and failed submissions.
- [ ] In a browser, compare navigation, focus, loading and error states, both themes, and small and large screens before and after each change.
- [ ] Compare response times, interaction delays and download sizes on the same inputs.

## Alternatives considered

Switching all screens together would make differences harder to isolate and reverse.
