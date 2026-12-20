# Register entries — `fix-server-form-overflow-reset`

No new deviation, no known gap.

- `DEBT-0044` (appended to `docs/tech-debt.md`, proposed, awaits the owner):
  what the fix leaves unverified, and `server.tomcat.max-swallow-size`.
- **Proposed amendment to `DEV-0047`, awaiting the owner** (not made here, as
  an amendment is the owner's): add `server.tomcat.max-swallow-size` to the
  keys that bind and do nothing (HAPI: it sets how much of an unread request
  body Tomcat swallows; Frevo: a fixed 2 MiB), `Scenario IDs` +
  `server.params.010`, and `Debt: DEBT-0044`; `DEBT-0044`'s Origin then cites
  `DEV-0047`.
