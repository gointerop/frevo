# Register entries — `fix-server-form-overflow-reset`

No deviation, no known gap. One debt entry, `DEBT-0044` (appended to
`docs/tech-debt.md`, status proposed, awaiting the owner): only an over-limit
form body is swallowed, and `server.tomcat.max-swallow-size` is not honoured.
