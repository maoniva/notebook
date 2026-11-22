# What the server does when the day's rows written run out

**Comes up again when:** the Worker is first deployed, or a run against the real account uses up the day's rows.

**The question:** on Cloudflare's free plan a library's Durable Object may write 100,000 rows a day
(`docs/research/cloudflare-free-plan.md`). What the object raises once they are spent is not documented, and nor is
whether opening a socket, which sets an alarm, fails then too.

**Where it stands:** the client takes a push that fails with `internal` after a pull of the same round succeeded as
the day's limit, and shows "Uploading – will continue tomorrow" (`docs/design/sync.md`). The Worker would better map
the error to a refusal of its own, with the time to retry, once the error is known.
