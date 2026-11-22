# How long Cloudflare keeps a quiet socket open

**Comes up again when:** the Worker is first deployed, or Cloudflare closes a socket in the owner's use.

**The question:** a device hears of other devices' changes over a hibernating WebSocket. Cloudflare does not say how
long it keeps one open while nothing is sent (`docs/research/cloudflare-free-plan.md`).

**Where it stands:** the socket thread sends `{"type":"ping"}` every 30 s, which the Worker answers without waking,
and reconnects when the socket closes (`docs/design/sync.md`, "The sync thread"). Whether 30 s is too often or too
seldom is measured after deploying.
