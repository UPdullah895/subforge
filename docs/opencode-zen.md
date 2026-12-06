# OpenCode Zen: what SubForge does, and what the terms allow

SubForge uses **OpenCode Zen** only as an HTTP API the user points it at. There
is no OpenCode code in this repository, no bundled key, and no proxy: the
request goes from the user's machine to `https://opencode.ai/zen/v1` with the
key that user saved in Settings (kept in the OS keyring).

## Why this is a normal integration

- OpenCode Zen is documented as a model provider with a public model catalog and an
  OpenAI-compatible `chat/completions` endpoint. SubForge calls those documented
  endpoints for paid models.
- **Free models are different:** OpenCode's docs state that "free-tier chat models
  require OpenCode; use paid models or Go from other clients." SubForge therefore
  does not call them over the API. It runs them through the user's own installed
  `opencode` CLI, which *is* the OpenCode client. That respects the restriction
  instead of spoofing a client identity.
- The catalog at `GET https://opencode.ai/zen/v1/models` marks each model's price.
  SubForge reads it at runtime, so it does not clone or redistribute anything, and
  free models are only selectable when the CLI is present.
- OpenCode's open-source agent is MIT. SubForge does not embed it, so GPL-3.0
  and MIT do not interact here.

## The clauses that do matter

The [OpenCode Terms of Use](https://opencode.ai/legal/terms-of-service) say, in
substance:

1. **"You will only use the Services for your own internal use, and not on behalf
   of or for the benefit of any third party."** A user translating their own
   subtitles with their own key is internal use. This is why SubForge must not
   ship a shared key, resell Zen inference, or expose a multi-tenant proxy — any
   of those would be using the service for third parties.
2. **On an unpaid account, content may be used to develop and improve the
   Services.** Free models are therefore not appropriate for confidential
   material. The app says this next to the model picker, and the free models are
   marked as free rather than silently preferred.
3. **Third-party models keep their own provider's retention policy.** Zen routes
   some models to their original providers; their terms apply to that content.
4. **You keep ownership of input and output**, subject to the licence you have
   for the subtitle itself — the same responsibility as with DeepL or OpenAI.

## Practical rules for this project

- Never commit a Zen key, never embed one in a release, never add a "free tier"
  that uses the maintainer's key on behalf of users.
- Keep calling only the documented endpoints and the official CLI; do not scrape
  the web UI, spoof the OpenCode client, or work around auth or rate limits.
- Free model availability is not a promise. The UI reads the live list, only offers
  free models when the CLI is installed, and falls back to a saved model id, which
  is why a vanished model shows a clear error instead of a hard-coded failure.

If OpenCode changes its terms so that an API client like this is no longer
permitted, the engine can be removed without touching the other providers: the
integration lives in `crates/subforge-core/src/translate.rs` (`OpenCode Zen`
section) plus one arm in each command's engine match.
