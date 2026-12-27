# Price shapes

Gap G014. A row held only `usd_per_s` and `usd_each`, so a row with a minimum charge, a source-length price, a reference price or a sound price could not be priced, and the spend cap could not hold.

Four optional fields in `generators.toml`, all from the provider's page: `usd_min`, `usd_per_input_s`, `usd_per_reference`, `usd_per_s_sound`. `cost_for(seconds, input_s, references)` adds them and applies the minimum. `generate`, `make` and a paid first frame use it. A row with any of these is paid. `plan` and `providers` (`price_also`) name them. `generate` refuses a paid source-length row when it cannot measure the source.

One row uses these fields today: `sync-lipsync-2-fal` has `usd_per_input_s = 0.05` (G035). It is `unverified`, so this ran only in unit tests and in its plan, and no provider call was made. A row with a sound price needs `generate_audio = true` in its `extra`.

## fal tiers and tokens (28 Dec 2026)

The resolution in `extra` selects the tier. Happy Wan costs $0.10/s at 720p. FLUX Fast costs $0.10/s at 720p
or $0.11/s on its reference endpoint (`reference_usd_per_s`). Start frames use the regular rate.
For Seedance 2.6, `token_price` uses 1280 × 720 × ceil(seconds × 24) / 1024 tokens, rounded up.
Multiply by $0.0234 per thousand ($0.0094 for Flash) and round up to cents per clip. A five-second shot plans
at $2.53 or $1.02. These are estimates from fal's approximate formula, before any promotion.
Gemini Omni Flash costs $0.0819/s at 720p plus $1.50 per million input tokens. The estimate reserves
$0.083/s and one extra cent for a start picture. The input token count is unknown before inference.
Nano Banana 3 also bills variable output and thinking tokens. Both rows use `price = "unknown"` and
reserve the explicit `generate --max-spend` amount. This local reservation cannot limit provider billing.
Lyria's $0.10 minimum is its entire charge. It has no duration field.
