# The providers' APIs for transcribing photos (22 November 2026)

Ticket #179, for the map of Phase 4 (#169). The question: what do Anthropic, OpenAI, Google Gemini, xAI and
OpenRouter offer today for sending photos and getting text back, called from Rust with no async runtime, and what
changed since `old-app-sync-transcription.md` section 6 recorded them in October 2026.

Every figure comes from the provider's own documentation, fetched as Markdown on 22 November 2026. No provider's
API was called and no key was used, so nothing here is measured: a claim is what a page says. Where a page did not
say, the line is marked **inferred** or **not found**. The October state is the Solid rewrite's
`packages/engine/src/Transcription/Providers/` on `origin/rewrite/solid` in `~/code/notebook` (`ProviderTable.ts`,
`Pricing.ts` dated 2026-10-14, and the five transcribers), which this report calls "the October table".

The words here are the providers' own: a **request** is one HTTPS call holding several photos, a **reply** is what
comes back, and **thinking** is what the providers variously call thinking or reasoning. `GLOSSARY.md` has no words
for transcription yet; the 4.2 session settles them.

## Verdict

**Every provider still takes base64 JPEG photos inside one JSON `POST` and answers with one JSON body, so `ureq`
over `rustls`, the crates Phase 3 chose, are enough and ADR 0008 holds.** None needs a WebSocket, an upload step or
an SDK. A provider call is a blocking request on its own thread with a long read timeout.

What changed since October, in order of how much it matters:

1. **Models moved under three of the five.** OpenAI released GPT-6.2 Astra and GPT-6.2 Sol (17 November) and
   GPT-6.1 Terra (26 October). Google released Gemini 4 Carbon, Hydrogen and Neon (10, 12 and 18 November).
   Anthropic released Claude Fable 5.2 (9 November) at a lower price than Fable 5.1. xAI's `grok-4.7` is unchanged.
   A list of models compiled into the app is out of date within a month, and every provider has an endpoint that
   lists models.
2. **Three providers now steer away from the endpoint the old apps used.** Google calls `generateContent`
   "legacy" beside its Interactions API, xAI calls Chat Completions "legacy" and "deprecated" beside its Responses
   API, and OpenRouter's image guide is written for its Responses API. All three old endpoints still work and none
   has a shutdown date. Four of the five now speak nearly the same Responses shape.
3. **Storing is on by default in more places.** OpenAI, xAI and Google's Interactions API store a request unless
   it says `store: false`, and since 26 October new paid Google projects store `generateContent` requests too.
   The old Gemini request sent no `store` field.
4. **Limits loosened.** Anthropic's request limit went from 32 MB to 128 MB (28 October), and its page gives 10 MB
   an image. OpenAI's page gives 512 MB a request. Gemini's inline limit is still 20 MB a request, and it is now
   the tightest of the five by far.
5. **Gemini 4 Carbon and Argon cut a non-streaming reply at 32,768 output tokens,** thinking included. The old
   table asked Argon for 49,152. Past the cut the reply's status asks for a continuation call.
6. **Prices of the October models are unchanged,** except that Gemini 4 Argon's and Carbon's introductory prices
   end on 30 November and double on 1 December, and Gemini 3.8 Flash's doubles on 1 January 2027, both as the
   October table already expected.

## 1. What the five have in common

| | Anthropic | OpenAI | Gemini | xAI | OpenRouter |
|---|---|---|---|---|---|
| Endpoint the old apps used | `/v1/messages` | `/v1/responses` | `…:generateContent` | `/v1/chat/completions` | `/api/v1/chat/completions` |
| Endpoint the documentation leads with today | the same | the same | `/v1beta/interactions` | `/v1/responses` | `/api/v1/responses` |
| Key header | `x-api-key` or `Authorization: Bearer` | `Authorization: Bearer` | `x-goog-api-key` | `Authorization: Bearer` | `Authorization: Bearer` |
| Version header | `anthropic-version` (required) | none | `Api-Revision` on Interactions | none | none |
| Photo in the body | base64 block | data URL | base64 field | data URL | data URL |
| Image types | JPEG, PNG, GIF, WebP | PNG, JPEG, WebP, GIF | PNG, JPEG, WebP, HEIC, HEIF | JPEG, PNG | PNG, JPEG, WebP, GIF |
| Largest image | 10 MB base64 | not stated; 30,000 patches | not stated | 20 MiB | the upstream provider's |
| Images a request | 600 | 1,500 | 3,600 | no limit | not stated |
| Request bytes | 128 MB | 512 MB | 20 MB inline | not stated | not stated |
| Thinking setting | `output_config.effort` | `reasoning.effort` | `thinking_level` | `reasoning.effort` | `reasoning.effort` |
| Thinking billed as | output | output | output | output (**inferred**) | output |
| Cut off | `stop_reason: "max_tokens"` | `status: "incomplete"` | `finishReason: "MAX_TOKENS"` or `status: "incomplete"` | `status: "incomplete"` | `finish_reason: "length"` |
| Refused | `stop_reason: "refusal"` | `refusal` part, or `content_filter` | block reason or finish reason | `refusal` field | `content_filter`, or a 403 |
| Rate limit headers | `anthropic-ratelimit-*`, `retry-after` | `x-ratelimit-*`, `Retry-After` | none documented | none documented | `Retry-After` on errors only |
| List models | `GET /v1/models` | `GET /v1/models` | not read | `GET /v1/models` | `GET /api/v1/models` |
| A `store` field that defaults to on | no such field | yes | yes on Interactions | yes on Responses | no such field found |

Two things follow for a Rust caller, both **inferred** from the pages and neither tried:

- **One request body type does not fit all five, but two nearly do.** OpenAI, xAI and OpenRouter share the
  Responses shape (`input` holding `input_text` and `input_image` parts, `max_output_tokens`, `reasoning.effort`,
  `status` and `incomplete_details` in the reply). Anthropic and Gemini each need their own.
- **Base64 grows a photo by a third.** Eight photos of 5 MiB each are 53 MB of JSON, inside Anthropic's and
  OpenAI's limits and far over Gemini's 20 MB. The October table held Gemini to 14 MiB of images a request for
  this reason, and that figure still fits.

## 2. Anthropic

Sources, all read 22 November 2026:
[vision](https://platform.claude.com/docs/en/build-with-claude/vision),
[models overview](https://platform.claude.com/docs/en/about-claude/models/overview),
[pricing](https://platform.claude.com/docs/en/about-claude/pricing),
[effort](https://platform.claude.com/docs/en/build-with-claude/effort),
[stop reasons](https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons),
[refusals](https://platform.claude.com/docs/en/build-with-claude/refusals-and-fallback),
[rate limits](https://platform.claude.com/docs/en/api/rate-limits),
[errors](https://platform.claude.com/docs/en/api/errors),
[API overview](https://platform.claude.com/docs/en/api/overview),
[API versions](https://platform.claude.com/docs/en/api/versioning),
[list models](https://platform.claude.com/docs/en/api/models/list),
[release notes](https://platform.claude.com/docs/en/release-notes/overview).

### Request

`POST https://api.anthropic.com/v1/messages`, with `content-type: application/json`, `anthropic-version`, and the
key as `x-api-key` or `Authorization: Bearer`. The overview calls `x-api-key` a "legacy fallback … still
supported"; the SDKs moved to `Authorization` on 21 October.

```json
{
  "model": "claude-sonnet-5-5",
  "max_tokens": 32768,
  "thinking": { "type": "adaptive" },
  "output_config": { "effort": "medium" },
  "messages": [{
    "role": "user",
    "content": [
      { "type": "text", "text": "Image 1 of 2" },
      { "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": "<base64>" } },
      { "type": "text", "text": "<the photo prompt>" }
    ]
  }]
}
```

This is the October request unchanged. Two versions of the API exist: `2023-06-01`, which the old apps sent, and
`2026-10-21`, released 21 October. The newer one returns a 400 for `temperature`, `top_p` and `top_k` on every
model and changes nothing else this request uses. Both are served.

The old Solid transcriber also sent `anthropic-dangerous-direct-browser-access: true`, which a browser needed. A
native program sends no `Origin` header and does not need it (**inferred** from the errors page, which ties the
check to `Origin`).

### Models and prices

Per million tokens. Cache prices are left out: a transcription request shares no prefix worth caching.

| Model | Id | Input | Output | Default effort | Context | Largest reply |
|---|---|---|---|---|---|---|
| Claude Haiku 5.5 | `claude-haiku-5-5` | $0.10 | $0.50 | `medium` | 1M | 128K |
| Claude Sonnet 5.5 | `claude-sonnet-5-5` | $2 | $10 | `high` | 1M | 128K |
| Claude Opus 5.5 | `claude-opus-5-5` | $4 | $20 | `medium` | 1M | 128K |
| Claude Fable 5.2 | `claude-fable-5-2` | $8 | $40 | `high` | 1M | 128K |
| Claude Fable 5.1 | `claude-fable-5-1` | $10 | $50 | `high` | 1M | 128K |

- Haiku 5.5 costs five times as much, $0.50 and $2.50, for a request whose prompt is over 100,000 tokens. Eight
  photos at 4,784 tokens each are 38,272, so a transcription request stays under it.
- Thinking tokens are output tokens. The reply's `usage.output_tokens` is "the inclusive, authoritative total used
  for billing", and `usage.output_tokens_details.thinking_tokens` says how many of them were thinking.
- Model ids from the 4.6 generation on carry no date and are each "a pinned snapshot".
- Fable 5.2 and Fable 5.1 need 30 days of data retention and are refused to an organisation with zero retention.

### Limits

| Limit | Figure |
|---|---|
| Images a request | 600 (100 for a model with a 200k context window) |
| Image dimensions | 8000 × 8000 px; with more than 20 images in a request, keep each side to 3,000 px |
| Image size | 10 MB, base64-encoded |
| Request size | 128 MB for Messages; a 413 `request_too_large` past it |
| Image types | `image/jpeg`, `image/png`, `image/gif`, `image/webp` |

An image costs `⌈width / 28⌉ × ⌈height / 28⌉` tokens. Models from Claude 4.7 on take an image up to 2,576 px on its
long edge and 4,784 tokens, and scale a larger one down to fit. The old apps prepared photos to a long edge of
2,576 px and counted 4,784 tokens a photo, and both figures still match. A 2576 × 1932 photo (4:3) is 92 × 69 =
6,348 patches before scaling, so it is scaled down to the 4,784 limit: a 4:3 photo is over the token limit at the
old long edge and loses about 13% of each side (**worked out from the page's rule, not tried**).

### Thinking

`output_config.effort` takes `low`, `medium`, `high`, `xhigh` and `max`, and all five current models accept all
five. `thinking` is `{ "type": "adaptive" }` or left out. Fable 5.2, Fable 5.1 and Opus 5.5 refuse
`{ "type": "disabled" }` with a 400, and Sonnet 5.5 refuses it too. Every current model refuses
`{ "type": "enabled", "budget_tokens": … }`. The old apps' three levels, Low, Medium and High, map onto the first
three unchanged.

### Cut off, refused, failed

A finished call is HTTP 200 and its `stop_reason` says how it ended:

| `stop_reason` | Meaning |
|---|---|
| `end_turn` | Complete |
| `max_tokens` | Cut off at `max_tokens` |
| `model_context_window_exceeded` | Cut off at the context window |
| `refusal` | Declined; `stop_details` holds `category` and `explanation`, either of which can be `null` |

`stop_details.category` is one of `cyber`, `bio`, `frontier_llm`, `reasoning_extraction`, `general_harms` or
`null`. The explanation's "text is not stable, so display it rather than parse it". A refusal before any output is
billed only in the `bio`, `frontier_llm` and `reasoning_extraction` categories.

HTTP errors carry `{"type":"error","error":{"type":…,"message":…},"request_id":…}`: 400 `invalid_request_error`,
401 `authentication_error`, 402 `billing_error`, 403 `permission_error`, 404 `not_found_error`, 413
`request_too_large`, 429 `rate_limit_error`, 500 `api_error`, 504 `timeout_error`, 529 `overloaded_error`. A 400 is
also what a spend limit the organisation set returns.

### Rate limit headers

`retry-after` in seconds, and `anthropic-ratelimit-{requests,tokens,input-tokens,output-tokens}-{limit,remaining,reset}`,
where each `reset` is an RFC 3339 time. "Not every 429 carries" `retry-after`: one for the usage tier's monthly
spend cap never does and keeps failing until access resumes. Each reply also carries a `request-id` header.

### Listing models

`GET /v1/models`, with `limit` (1 to 1000, default 20), `after_id` and `before_id`. Each entry has `id`,
`display_name`, `created_at`, `lifecycle` (`active`, `deprecated` or `retired`), `line` (`haiku`, `sonnet`, `opus`,
`fable`, `mythos` or `null`), `max_input_tokens`, `max_tokens` and `capabilities`, which holds
`image_input.supported`, `effort.{low,medium,high,xhigh,max}.supported` and `thinking.types`. The list holds no
prices.

### Long requests

The errors page says to use streaming or batches "for long-running requests, especially those over 10 minutes",
and that the SDKs refuse a non-streaming request they expect to pass 10 minutes. The October table gave Anthropic
300 seconds, doubled for high thinking. A streamed reply is server-sent events over the same `POST`, read line by
line from a blocking body; an error can then arrive as an `event: error` after the 200.

## 3. OpenAI

Sources, all read 22 November 2026:
[images and vision](https://developers.openai.com/api/docs/guides/images-vision),
[models](https://developers.openai.com/api/docs/models) and the page of each model,
[pricing](https://developers.openai.com/api/docs/pricing),
[reasoning](https://developers.openai.com/api/docs/guides/reasoning),
[using GPT-6.2](https://developers.openai.com/api/docs/guides/latest-model),
[rate limits](https://developers.openai.com/api/docs/guides/rate-limits),
[error codes](https://developers.openai.com/api/docs/guides/error-codes),
[background mode](https://developers.openai.com/api/docs/guides/background),
[create a response](https://developers.openai.com/api/reference/resources/responses/methods/create),
[list models](https://developers.openai.com/api/reference/resources/models/methods/list),
[changelog](https://developers.openai.com/api/docs/changelog).

### Request

`POST https://api.openai.com/v1/responses` with `Authorization: Bearer`.

```json
{
  "model": "gpt-6.2-sol",
  "store": false,
  "max_output_tokens": 32768,
  "reasoning": { "effort": "medium" },
  "instructions": "<the photo prompt>",
  "input": [{
    "role": "user",
    "content": [
      { "type": "input_text", "text": "Image 1 of 2" },
      { "type": "input_image", "image_url": "data:image/jpeg;base64,<base64>", "detail": "high" }
    ]
  }]
}
```

This is the October request with a newer model. Three things about it changed or need a decision:

- **`store` defaults to `true`.** The old apps sent `false` and a new caller must too.
- **`instructions` moved.** "Models starting with GPT-6.2 append top-level `instructions` after `input`". Earlier
  models put it first. The old apps' request order ends with the photo prompt, which GPT-6.2 now gives for free
  and the GPT-6 and GPT-6.1 models do not.
- **`detail` gained `original`.** The values are `low`, `high`, `original` and `auto`, and the page recommends
  `original` for "optical character recognition (OCR)". `high` allows 2,500 patches of 32 px; `original` keeps the
  image's own size up to 30,000 patches, past which the request is rejected and not scaled. The sizing table names
  `gpt-6-astra` and the GPT-5 families and has **no row for GPT-6.1 or GPT-6.2**. A 2576 × 1932 photo is 81 × 61 =
  4,941 patches: `high` scales it down to 2,500, `original` keeps it. Tokens are patches × 1.2 on `gpt-6-astra`.

### Models and prices

Per million tokens, standard processing, for a request of at most 272,000 input tokens. Past that, input doubles
and output costs 1.5 times as much.

| Model | Id | Input | Output | Effort values | Default |
|---|---|---|---|---|---|
| GPT-6 Luna | `gpt-6-luna` | $0.10 | $0.50 | `none`, `low`, `medium`, `high`, `xhigh`, `max` | `medium` |
| GPT-6.1 Terra | `gpt-6.1-terra` | $1 | $5 | `none`, `low`, `medium`, `high`, … | `medium` |
| GPT-6.1 Sol | `gpt-6.1-sol` | $2 | $10 | `low`, `medium`, `high`, `xhigh`, … | `medium` |
| GPT-6.2 Sol | `gpt-6.2-sol` | $2 | $10 | not `none`; the rest **not found** | **not found** |
| GPT-6.2 Astra | `gpt-6.2-astra` | $8 | $40 | not `none`; the rest **not found** | **not found** |
| GPT-6 Astra | `gpt-6-astra` | $10 | $50 | `low`, `medium`, `high`, `xhigh`, `max` | **not found** |

- Each has a 1,050,000-token context window and a largest reply of 128,000 tokens. GPT-6.2 Sol's page also gives
  "Maximum input tokens: 922,000".
- The models page now recommends GPT-6.2 Astra, GPT-6.2 Sol and GPT-6 Luna. GPT-6.1 Sol and GPT-6 Astra, the
  October default and top model, are still listed and still priced as in October.
- Reasoning tokens "are billed as output tokens", and the reply's `usage.output_tokens_details.reasoning_tokens`
  counts them. `usage.input_tokens_details` holds `cached_tokens` and `cache_write_tokens`.
- A two-hour or eight-hour "completion window" in background mode costs 30% or 40% less (public beta, 17
  November), but "temporarily stores response data even when you set `store` to `false`" and is polled, so it does
  not suit a person waiting.

### Limits

| Limit | Figure |
|---|---|
| Images a request | 1,500 |
| Request size | 512 MB "total payload per request" |
| Image size | not stated in bytes; 30,000 patches of 32 px after resizing, each image separately |
| Image types | PNG, JPEG, WebP, non-animated GIF |

### Thinking

`reasoning.effort`. "Supported values are model-dependent and can include `none`, `minimal`, `low`, `medium`,
`high`, `xhigh`, and `max`." GPT-6.2 Astra, GPT-6.2 Sol and GPT-6 Astra answer `none` with a 400, and GPT-6.1 Sol
refuses `none` and `minimal`. `low`, `medium` and `high` are accepted by every model in the table (**inferred** for
the two GPT-6.2 models, whose pages only say what they reject).

### Cut off, refused, failed

The reply's `status` is `completed` or `incomplete`, and `incomplete_details.reason` is one of `max_output_tokens`,
`max_messages`, `content_filter` or `steered`. A cut-off reply "might occur before any visible output tokens are
produced", with the input and reasoning tokens still billed; the page recommends "reserving at least 25,000
tokens for reasoning and outputs". A refusal is a part `{ "type": "refusal", "refusal": "<text>" }` in the message's
`content`, where `output_text` would be.

HTTP errors: 401 for a bad key or an address outside an allow-list, 403 for an unsupported country, 429 for a rate
limit and also for `credit_balance_exhausted`, `organization_spend_limit_exceeded`,
`project_spend_limit_exceeded` and `organization_usage_limit_exceeded`, 500, and 503 `server_is_overloaded`.
"Retrying billing, spend, or quota errors won't restore API access": a 429 is told apart by `error.code`.

### Rate limit headers

`x-ratelimit-{limit,remaining,reset}-{requests,tokens}`, where a reset is a duration such as `1s` or `6m0s`, the
same three for `project-tokens` when a project limit applies, `Retry-After` in seconds on some 429 and 503
replies, and `x-request-id`. Usage tiers were renamed on 6 October from five to three: Build, Launch and Grow.

### Listing models

`GET /v1/models` returns `data`, each entry `{ id, object, created, owned_by, shutdown_date }`. It has no
capabilities, limits or prices, and it lists every model the key reaches, image generators and voice models
included, so it cannot by itself say which models read photos.

## 4. Google Gemini

Sources, all read 22 November 2026:
[image understanding](https://ai.google.dev/gemini-api/docs/image-understanding) in both its Interactions and
`generateContent` forms,
[Interactions API](https://ai.google.dev/gemini-api/docs/interactions),
[models](https://ai.google.dev/gemini-api/docs/models) and the page of each model,
[pricing](https://ai.google.dev/gemini-api/docs/pricing),
[thinking](https://ai.google.dev/gemini-api/docs/thinking),
[long decode](https://ai.google.dev/gemini-api/docs/long-decode),
[media resolution](https://ai.google.dev/gemini-api/docs/media-resolution),
[API errors](https://ai.google.dev/gemini-api/docs/api-errors),
[rate limits](https://ai.google.dev/gemini-api/docs/rate-limits),
[troubleshooting](https://ai.google.dev/gemini-api/docs/troubleshooting),
[API versions](https://ai.google.dev/gemini-api/docs/api-versions),
[release notes](https://ai.google.dev/gemini-api/docs/changelog).

### Two endpoints

The Interactions API has been generally available since June 2026 and is "the recommended interface for all new
projects". Of the endpoint the old apps used the page says: "While it is now considered legacy, the original
`generateContent` API remains fully supported." It adds that "new models and capabilities beyond the core mainline
family … will launch on the Interactions API". No shutdown date is given, and every Gemini 4 model's examples exist
in both forms.

`generateContent`, as the old apps called it:

```json
POST https://generativelanguage.googleapis.com/v1beta/models/gemini-4-hydrogen:generateContent
x-goog-api-key: <key>

{
  "systemInstruction": { "parts": [{ "text": "<the photo prompt>" }] },
  "contents": [{ "role": "user", "parts": [
    { "text": "Image 1 of 2" },
    { "inlineData": { "mimeType": "image/jpeg", "data": "<base64>" } }
  ]}],
  "generationConfig": { "maxOutputTokens": 32768, "thinkingConfig": { "thinkingLevel": "medium" } }
}
```

Interactions:

```json
POST https://generativelanguage.googleapis.com/v1beta/interactions
x-goog-api-key: <key>
Api-Revision: 2026-05-20

{
  "model": "gemini-4-hydrogen",
  "store": false,
  "system_instruction": "<the photo prompt>",
  "input": [
    { "type": "text", "text": "Image 1 of 2" },
    { "type": "image", "data": "<base64>", "mime_type": "image/jpeg" }
  ],
  "generation_config": { "max_output_tokens": 32768, "thinking_level": "medium" }
}
```

The first body is the October request; today's `generateContent` examples spell the same fields in snake case
(`inline_data`, `mime_type`) and the page shows both spellings. The second is put together from the image page's
example and the fields the overview and the long decode page name (`store`, `system_instruction`,
`generation_config`); the exact form of `system_instruction` is **inferred**. The Interactions API is also served
under `/v1`.

**Storing.** The Interactions API "stores requests" by default and `store=false` turns that off. Since 26 October,
"new projects using the Generate Content API … on the paid tier now store requests by default (`store=true`),
matching the Interactions API. Existing projects keep their current setting. To opt out, set `store=false` on
individual requests". The old request sent no such field.

### Models and prices

Per million tokens, paid tier. Output prices include thinking tokens.

| Model | Id | Input | Output | Free tier | Thinking levels | Default |
|---|---|---|---|---|---|---|
| Gemini 3.5 Flash-Lite | `gemini-3.5-flash-lite` | $0.30 | $2.50 | yes | `minimal`, `low`, `medium`, `high` | `minimal` |
| Gemini 3.8 Flash | `gemini-3.8-flash` | $0.75, then $1.50 from 1 January 2027 | $3.75, then $7.50 | yes | `low`, `medium`, `high` | `medium` |
| Gemini 4 Hydrogen | `gemini-4-hydrogen` | $1.50 | $7.50 | yes | `low`, `medium`, `high`, `xhigh` | `high` |
| Gemini 4 Neon | `gemini-4-neon` | $3 | $15 | no | `low`, `medium`, `high`, `xhigh` | `high` |
| Gemini 4 Argon | `gemini-4-argon` | $2, then $4 from 1 December 2026 | $10, then $20 | no | `low`, `medium`, `high` | `medium` |
| Gemini 4 Carbon | `gemini-4-carbon` | $2, then $4 from 1 December 2026 | $10, then $20 | no | `low`, `medium`, `high` | `medium` |

- Gemini 4 models have one context window of 1,048,576 tokens shared by input, thinking and output, and a default
  largest reply of 65,536 tokens. Gemini 3.8 Flash and 3.5 Flash-Lite have an output limit of 65,536.
- **A non-streaming call to Gemini 4 Carbon or Argon stops at 32,768 tokens,** thinking included; Neon and
  Hydrogen stop at 65,536. On the Interactions API the reply then has `status: "requires_continuation"` and the
  next call sends `previous_interaction_id` and `continuation_token`, which needs a stored interaction.
- The models page calls Gemini 3.8 Flash, the October default, "our previous-generation Flash model". Gemini 4
  Hydrogen is its successor and the only Gemini 4 model with a free tier.
- "Every token the model processes is counted and billed, including thinking tokens". In a `generateContent`
  reply `usageMetadata.thoughtsTokenCount` counts thinking apart from `candidatesTokenCount`; in an interaction
  `usage` holds `total_input_tokens`, `total_cached_tokens`, `total_output_tokens` and `total_thought_tokens`.
- Gemini 2.5 Pro and 2.5 Flash are deprecated and reroute to newer models on 1 December 2026.

### Limits

| Limit | Figure |
|---|---|
| Images a request | 3,600 |
| Request size with inline images | 20 MB, counting "text prompts, system instructions, and inline bytes" |
| Image size | not stated apart from the request limit |
| Image types | PNG, JPEG, WebP, HEIC, HEIF |

Past 20 MB a photo is first uploaded through the Files API and named by its address, which is a second kind of
call and leaves the photo on Google's servers until it is deleted or expires (**inferred**; the Files page was
not read for how long).

An image costs at most the tokens its `media_resolution` allows: 280 at `low`, 560 at `medium`, 1,120 at `high`
and by default, and 2,240 at `ultra_high`, which can be set on one image and not for the whole request. The
October table counted 1,120 a photo, which is still the default. Whether `ultra_high` reads handwriting better was
not tried.

### Thinking

`thinking_level`, in `generationConfig.thinkingConfig.thinkingLevel` or `generation_config.thinking_level`, with
the values in the table. Thinking cannot be turned off on a Gemini 4 model or on Gemini 3.8 Flash: `minimal` is
"not supported on Gemini 4 models or `gemini-3.8-flash`". The old apps' Low, Medium and High are accepted by all
six.

### Cut off, refused, failed

| | `generateContent` | Interactions |
|---|---|---|
| Complete | `candidates[0].finishReason: "STOP"` | `status: "completed"` |
| Cut off | `finishReason: "MAX_TOKENS"` | `status: "incomplete"`, and "text can be empty if the model was still thinking" |
| Refused | `promptFeedback.blockReason`, or a finish reason such as `SAFETY` or `RECITATION` | a blocked code: `safety`, `recitation`, `language`, `prohibited_content`, `spii`, `blocklist`, `content_blocked` |
| Failed | an HTTP error | `status: "failed"`, or an HTTP error |

The `generateContent` column is the old transcriber's reading and **was not found restated on a page read today**;
the Interactions column is from the long decode and API errors pages. HTTP errors carry `error.code` and
`error.message`: 400 `invalid_request`, 401 `authentication`, 402 `payment_required`, 403 `permission_denied`, 404
`model_not_found`, 429 `rate_limit_exceeded`, `quota_exceeded` or `too_many_requests`, 500 `api_error`, 503
`service_unavailable`, 504 `deadline_exceeded`. The old transcriber found a bad key as a 400 holding
`API_KEY_INVALID`; today's table gives 401, and which one `generateContent` returns **was not checked**.

### Rate limit headers

**None documented.** The rate limits page gives requests a minute, tokens a minute and requests a day, each for a
project and not a key, plus a spending rate over ten minutes ($10 on Tier 1), and says to "wait and retry". The
troubleshooting page says to back off from 1 second, doubling, with jitter, on 429, 408 and 5xx, and not to retry
400, 402 or 403.

### Listing models

**Not read.** The pages fetched today do not hold the reference for listing models. The old apps did not list
Gemini's models either; the transcriber refused any id outside its compiled list.

## 5. xAI

Sources, all read 22 November 2026:
[models](https://docs.x.ai/developers/models),
[Grok 4.7](https://docs.x.ai/developers/grok-4-7),
[image understanding](https://docs.x.ai/developers/model-capabilities/images/understanding),
[reasoning](https://docs.x.ai/developers/model-capabilities/text/reasoning),
[rate limits](https://docs.x.ai/developers/rate-limits),
[debugging errors](https://docs.x.ai/developers/debugging),
[chat completions](https://docs.x.ai/developers/model-capabilities/legacy/chat-completions),
[comparison with chat completions](https://docs.x.ai/developers/model-capabilities/text/comparison),
[responses reference](https://docs.x.ai/developers/rest-api-reference/inference/responses),
[models reference](https://docs.x.ai/developers/rest-api-reference/inference/models),
[release notes](https://docs.x.ai/developers/release-notes). The pages now name the company SpaceXSI.

### Request

The old apps called `POST https://api.x.ai/v1/chat/completions`. Its page now opens: "Chat Completions is offered
as a legacy endpoint. New features will come to the [Responses API] first", and the comparison page heads its
column "Chat Completions API (Deprecated)". Grok 4.7's own page lists only the Responses API. No shutdown date is
given, and the chat completions page's examples still use `grok-4.7`.

```json
POST https://api.x.ai/v1/responses
Authorization: Bearer <key>

{
  "model": "grok-4.7",
  "store": false,
  "max_output_tokens": 32768,
  "reasoning": { "effort": "low" },
  "input": [
    { "role": "system", "content": "<the photo prompt>" },
    { "role": "user", "content": [
      { "type": "input_text", "text": "Image 1 of 2" },
      { "type": "input_image", "image_url": "data:image/jpeg;base64,<base64>", "detail": "high" }
    ]}
  ]
}
```

- `store` defaults to `true` and a stored response is kept for 30 days. The image page warns: "When sending
  images, it is advised to not store request/response history on the server. Otherwise the request may fail."
- `max_output_tokens` "only applies to visible output tokens (i.e. does not apply to tokens used for reasoning
  or function calls)" and "defaults to 128,000 when unset". Thinking is therefore not held by it, which differs
  from the other four.
- On the Responses API `grok-4.7` always returns its encrypted reasoning in the reply. A single request ignores it.
- The old apps sent an `x-grok-conv-id` header with a fresh id on chat completions. Its purpose is cache routing;
  on the Responses API the field is `prompt_cache_key`. One request with nothing to reuse needs neither
  (**inferred**).

### Models and prices

| Model | Input | Cached input | Output | Context |
|---|---|---|---|---|
| `grok-4.7`, prompt under 200,000 tokens | $2 | $0.50 | $6 | 500k |
| `grok-4.7`, prompt of 200,000 tokens or more | $4 | $1 | $12 | 500k |

These match the October table. `grok-4.7` is the only model the page recommends for text, with "no text output
limit". `grok-4.6`, `grok-4.5` and `grok-4.3` are still listed. The reply's `usage` holds
`output_tokens_details.reasoning_tokens` and `cost_in_usd_ticks`, the request's exact cost, where
10,000,000,000 ticks are one dollar. That reasoning tokens are billed at the output price is **inferred**: the
pages count them toward the rate limit and report them and give no separate price.

### Limits

"Maximum image size: `20MiB`", "Maximum number of images: No limit", "Supported image file types: `jpg/jpeg` or
`png`", and "any image/text input order is accepted". No request size is given. The October table allowed 6 photos
and 20 MiB a request.

### Thinking

`reasoning.effort` on the Responses API, `reasoning_effort` on chat completions: `low`, `medium`, `high` (the
default) and `xhigh`. "Reasoning cannot be disabled." The old apps sent `low` for Low and `high` for everything
else; `medium` is now a documented value, so the three levels map one to one. A request with `presencePenalty`,
`frequencyPenalty` or `stop` is an error on a reasoning model.

### Cut off, refused, failed

On the Responses API the reply's `status` is `completed`, `in_progress` or `incomplete`, with
`incomplete_details`; its reasons are **not listed** on the page. On chat completions the choice holds
`finish_reason` and the message holds `refusal`, which is `null` in the page's example.

HTTP errors: 400, 401 (no key or a bad one), 403 (no permission), 404, 405, 415, 422 (a field of the wrong form)
and 429. The old transcriber also met 402 for no credit, and the codes `model_not_found` and
`model_not_supported`; the debugging page lists neither today.

### Rate limit headers

**None documented.** Limits are requests a second and tokens a minute for each model and tier: `grok-4.7` on the
lowest tier, with no spending, gets 150 requests a second and 50 million tokens a minute. Past one, the reply is a
429, and the page's advice is exponential backoff.

### Listing models

`GET /v1/models` lists ids. `GET /v1/language-models` adds, for each model, its input and output modalities, its
aliases, its default reasoning effort, and prices as whole numbers of "USD cents per 100 million tokens"
(`prompt_text_token_price`, `cached_prompt_text_token_price`, `completion_text_token_price`, and the same with
`_long_context`). xAI is the only one of the four first-party providers whose list holds prices.

## 6. OpenRouter

Sources, all read 22 November 2026:
[image inputs](https://openrouter.ai/docs/guides/overview/multimodal/image-understanding),
[API overview](https://openrouter.ai/docs/api_reference/overview),
[limits](https://openrouter.ai/docs/api_reference/limits),
[errors and debugging](https://openrouter.ai/docs/api_reference/errors-and-debugging),
[models API](https://openrouter.ai/docs/api_reference/models),
[reasoning tokens](https://openrouter.ai/docs/guides/best-practices/reasoning-tokens),
[provider routing](https://openrouter.ai/docs/guides/routing/provider-selection),
[API versioning](https://openrouter.ai/docs/api_reference/versioning).

### Request

OpenRouter serves three shapes over the same models: Chat Completions at `/api/v1/chat/completions`, which the old
apps used, Responses at `/api/v1/responses`, and Anthropic's Messages at `/api/v1/messages`. The image guide is
written for Responses; the overview still documents the chat completions image part
(`{ "type": "image_url", "image_url": { "url": … } }`). There is one version, `v1`, with no version header.

```json
POST https://openrouter.ai/api/v1/responses
Authorization: Bearer <key>

{
  "model": "google/gemini-4-hydrogen",
  "max_output_tokens": 32768,
  "reasoning": { "effort": "medium" },
  "provider": { "require_parameters": true },
  "input": [{ "role": "user", "content": [
    { "type": "input_text", "text": "Image 1 of 2" },
    { "type": "input_image", "image_url": "data:image/jpeg;base64,<base64>", "detail": "auto" }
  ]}]
}
```

`provider.require_parameters`, which the old apps sent, still exists: without it a provider that does not know a
parameter "can still receive the request, but will ignore" it. The model id in the example is **inferred** from
OpenRouter's `author/slug` form and was not looked up.

### Models, prices and limits

Any model in the catalogue, at that model's own price; OpenRouter's pages give no figures of their own for image
size, image count or request bytes, which are the upstream provider's. Image types are `image/png`, `image/jpeg`,
`image/webp` and `image/gif`. The old apps showed no estimate for OpenRouter (`null`); the catalogue's `pricing`
would allow one.

### Thinking

`reasoning.effort` takes `max`, `xhigh`, `high`, `medium`, `low`, `minimal` and `none`, and OpenRouter turns it
into what the model's provider takes. "Reasoning tokens are considered output tokens and charged accordingly." A
model's catalogue entry may hold `reasoning.supported_efforts`, `default_effort` and `mandatory`, which say which
values it accepts and whether thinking can be turned off.

### Cut off, refused, failed

- **Cut off.** Chat completions: `finish_reason: "length"`, and if thinking used the whole limit, "empty
  `content`, and the reasoning tokens are still billed". Responses: `status: "incomplete"` with
  `incomplete_details.reason: "max_output_tokens"`.
- **Refused by the model.** Chat completions: `message.refusal` with `finish_reason: "content_filter"`.
  Responses: `status: "incomplete"`, reason `content_filter`, and a `refusal` part.
- **Refused by a filter, or reported by the provider as an error.** A 403 whose `error_type` is
  `content_policy_violation` or `refusal`.
- **Failed.** "Errors during generation can still appear in the body of a 200 response, at the top level or on
  the choice next to partial content", so the body is checked for `error` even on a 200.

Every error carries a typed `error_type`, in `error.metadata.error_type` on chat completions and at the top level
on Responses. The old transcriber read ten of them and all ten still exist: `authentication`,
`content_policy_violation`, `refusal`, `max_tokens_exceeded`, `image_too_large`, `payload_too_large`, `not_found`,
`rate_limit_exceeded`, `provider_overloaded` and `timeout`. Others a caller may want: `payment_required` (402),
`permission_denied` (403), `provider_unavailable` (502), `context_length_exceeded`, `invalid_image`,
`unsupported_image_format` and `server` (500).

HTTP statuses: 400, 401, 402 (no credit), 403, 408, 429, 502 (the model is down), 503 (no provider fits).

### Rate limit headers

"Successful inference responses do not include `X-RateLimit-*` headers." `Retry-After`, in seconds, may come on a
429, a 503, and a 402 whose `error.metadata.limit_source` is `openrouter_in_flight_budget`, which means recent
requests filled a spending budget and waiting helps; any other 402 means credit is needed. Free models (`:free`)
allow 20 requests a minute and 50 a day, or 1,000 a day once $10 of credit has been bought. `GET /api/v1/key`
reports what a key has left.

### Listing models

`GET /api/v1/models`, which needs no key, takes `input_modalities=image`, `output_modalities` (default `text`) and
`supported_parameters=reasoning` as filters, so one call returns the models that read photos, write text and
think. Each entry holds `id`, `canonical_slug`, `context_length`, `architecture.input_modalities`,
`architecture.output_modalities`, `supported_parameters`, `top_provider.max_completion_tokens`, `pricing.prompt`
and `pricing.completion` as dollar amounts for one token, and `expiration_date`. These are the fields the old
catalogue read. `GET /api/v1/models/user` returns only what the key may use.

## 7. Calling them from Rust with no async runtime

`docs/design/sync.md` gives `notebook-sync-net` `ureq` 3.5.2 over `rustls` 0.23 with `ring` and
`rustls-platform-verifier`. crates.io lists 3.5.2 as ureq's newest version today. Checked against
[ureq's documentation](https://docs.rs/ureq/3.5.2/ureq/), read 22 November 2026:

| A provider call needs | ureq has |
|---|---|
| A `POST` of tens of megabytes of JSON | A body from bytes or a reader |
| A wait of minutes for the first byte | `timeout_recv_response`, `timeout_recv_body`, `timeout_global` and `timeout_per_call` on the configuration |
| The body of a 4xx or 5xx reply, which holds the typed error | `http_status_as_error(false)` |
| Response headers such as `retry-after` | Headers on the response |
| A streamed reply, if one is wanted | `Body::as_reader` and `into_reader`, a blocking `Read` to take lines from |
| A reply larger than the default | `Body::with_config`; the body page has a "default size limit" whose figure was not read |

What it does not have, and what a design must answer some other way:

- **Stopping a call in flight.** A blocking read returns when bytes or a timeout arrive. The Solid transport
  raced the request against a cancellation; a thread cannot. Either the person's stop takes effect when the reply
  comes and is thrown away, or a short read timeout on a streamed reply lets the thread look for a stop between
  events (**inferred**; neither tried). A request that is abandoned is still billed.
- **Building the body without two copies of every photo.** The Solid `RequestBody.ts` wrote base64 straight into
  the output buffer for this. `serde_json` with a `String` for each photo holds the base64 once and the JSON once.
  At Gemini's 20 MB that is harmless; at 53 MB for eight 5 MiB photos on an iPhone it may not be.
- **Hosts.** Five: `api.anthropic.com`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.x.ai` and
  `openrouter.ai`. The Solid shells allowed exactly these.

## 8. What changed since October 2026

| | October (`old-app-sync-transcription.md` §6, and the October table) | Today | When, and source |
|---|---|---|---|
| Anthropic models | Haiku 5.5, Sonnet 5.5 (default), Opus 5.5, Fable 5.1 | The same, plus Fable 5.2 at $8 and $40; Fable 5.1 stays at $10 and $50 | 9 November, release notes |
| Anthropic request size | 32 MB | 128 MB | 28 October, release notes |
| Anthropic image size | The apps held a photo to 5 MiB | The page says 10 MB base64; no release note found for a change | vision page |
| Anthropic API version | `2023-06-01` | `2026-10-21` also exists; the request is valid on both | 21 October, release notes |
| Anthropic key header | `x-api-key` | Still accepted, called a "legacy fallback"; SDKs send `Authorization: Bearer` | 21 October, migration guide |
| OpenAI models | GPT-6 Luna, GPT-6.1 Sol (default), GPT-6 Astra | Recommended: GPT-6.2 Astra, GPT-6.2 Sol, GPT-6 Luna. New: GPT-6.1 Terra. The October three remain at October prices | 26 October and 17 November, changelog |
| OpenAI `instructions` | Placed before `input` | From GPT-6.2, appended after `input` | 17 November, GPT-6.2 guide |
| OpenAI cache writes | One price | 30-minute and 12-hour prices; 12-hour is 2.5 times input | 20 October, changelog |
| OpenAI cheap slow processing | Flex | Not on GPT-6.2; background completion windows instead | 17 November, changelog |
| OpenAI usage tiers | Five | Three: Build, Launch, Grow | 6 October, changelog |
| Gemini models | 3.5 Flash-Lite, 3.8 Flash (default), 4 Argon | Those, plus 4 Carbon, 4 Hydrogen and 4 Neon; 3.8 Flash is "previous-generation" | 10, 12 and 18 November, release notes |
| Gemini thinking levels | `low`, `medium`, `high` sent | Also `xhigh` on Hydrogen and Neon | 12 November, release notes |
| Gemini Argon reply | Asked for 49,152 tokens, floor of 32,768 | A non-streaming call stops at 32,768 with thinking | thinking and long decode pages; date not found |
| Gemini storing | Not sent | New paid projects store `generateContent` requests unless `store=false` | 26 October, release notes |
| Gemini endpoint | `generateContent` | Still served, called "legacy"; Interactions recommended | GA June 2026, so before October; the old apps never moved |
| Gemini prices | Argon $2 and $10 until 1 December; 3.8 Flash $0.75 and $3.75 until 1 January | The same, with the same end dates | pricing page |
| Gemini old models | — | 2.5 Pro and 2.5 Flash reroute on 1 December | 2 November, release notes |
| xAI model | `grok-4.7` at $2, $0.50 and $6 | Unchanged | models page |
| xAI thinking | `low`, otherwise `high` | `low`, `medium`, `high`, `xhigh` documented | reasoning page; date not found |
| xAI endpoint | Chat completions | Still served, called "legacy" and "deprecated"; Responses recommended | date not found |
| xAI moderation | — | A `guidelines` field for `nsfw`, `violence` and `profanity` | October, release notes |
| OpenRouter endpoint | Chat completions | Still served; the image guide uses Responses | date not found |
| OpenRouter 402 | No credit | Also `in_flight_budget_exhausted`, which carries `Retry-After` and clears by waiting | date not found |
| OpenRouter typed errors | Ten read | All ten still exist; more were added | errors page |

"Date not found" means the provider's release notes for October and November do not mention it, so it may be older
than October and only new to this report. OpenRouter's changelog is a list of schema differences of 730,000
characters and was not read through.

## 9. What was not answered

- **Nothing was called.** Every request shape above is a page's, not a tried one. The first ticket that writes a
  provider call should record a real reply for each provider, as the Solid `tools/record-provider` did.
- **Which model reads handwriting best,** and whether OpenAI's `detail: "original"` or Gemini's `ultra_high`
  helps, is a question of quality that documentation cannot answer.
- **OpenAI's effort values and image sizing for GPT-6.1 and GPT-6.2.** Their pages say only what they reject, and
  the sizing table has no row for them.
- **Gemini's model list endpoint, and its `generateContent` finish reasons,** were not on a page read today.
- **xAI's `incomplete_details` reasons and its request size limit** are not on its pages.
- **OpenRouter's limits on images** are whichever provider serves the model.
- **Rate limits by tier** for Anthropic, OpenAI and Gemini are shown in each provider's console for an account and
  are not in this report.
