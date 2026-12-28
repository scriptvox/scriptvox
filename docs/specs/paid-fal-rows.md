# Paid image and speech to text rows through fal (5 Nov 2026)

Gap: a user with no GPU service has no image row and no speech to text row. Rows are data, but the row rules refused any price not by time.

- New field `usd_each`: the price of one picture, image rows only. On a speech to text row `usd_per_s` is per second of the audio sent. Other non-timed kinds stay free. A hosted row with no price is refused.
- `flux-pro-ultra-fal`: `fal-ai/flux-pro/v1.1-ultra`, $0.06 an image, `price = "base"` because the page also speaks of rounded megapixels. `scribe-fal`: `fal-ai/elevenlabs/speech-to-text`, $0.03 a minute. Fields read from fal's OpenAPI document on 5 Nov.
- `unverified = true`: **no call was ever made to these rows.** `providers`, `tools` and `plan` say "not run live yet". The tests use a fake queue. A data URI as `audio_url` is not stated on fal's page, so that may need a fix on the first real run.
- Not purely data: fal returns a transcript in the result itself, so `output = "inline"` keeps the result JSON as the file (one branch in `genjob`). The `generate` path passes the estimate for the audio's length, so the spend cap holds; a paid transcript with an unmeasured length is refused.
- `scribe-fal` works only through `generate --model`, with a plan and approval. The result is the provider's JSON. `edit`, `clips`, `analyze` and `check --hear` have no approval step, so they use only self-hosted rows. Local speech to text is the way to free them (RELEASE row 8).

Found and fixed, money:
- `analyze --transcript` took any speech row with a key. A fal row and a fal key would have paid with no plan. Now self-hosted only.
- A paid first frame would not have been on the plan's bill. Now it is.
- The image row choice took the first in the file. Now the cheapest, so a free row goes before a paid one.

Audit fixes, 9 Nov 2026, from fal's OpenAPI schema and model pages read directly, not through a summary. No real call has confirmed a field or a price.

- `grok-imagine`: `resolution = "720p"`, fal's default and its highest. $0.07/s plus $0.002 for an image input, as $0.0704/s, so 6 s plans at $0.43.
- `minimax-h3-max-turbo`: `resolution = "768P"`, fal's default. $0.04/s is the rate from 16 Nov 2026 ($0.028 before), and the output can run 0.7 s long, so $0.046/s and 5 s plans at $0.23. Until 15 Nov the plan is above the bill.
- `kling-2.6-pro`: new row field `image_field = "start_image_url"`. The image to video schema requires that name and has no `image_url`.
- A resolution of 480p on these rows would be cheaper, but a setting the service ignores would then bill above the plan.

## 28 Dec 2026

Checked each endpoint's `llms.txt` on fal.ai. The registry gives the source URLs. Use list prices for the pinned resolution.
All new rows and start-frame routes are **not run live yet**. Kling 3.0 Pro has an earlier text-only measurement.
Kling 3 and 4, Seedance 2, Ray 3.2 and Gemini Omni Flash 1.2 now take a start picture.
Ray uses 5 s segments because its image endpoint cannot take 10 s. See `character.md` for the six direct reference rows.
No old row meets the retirement test on this evidence.

For a still use FLUX 3.1, or call Nano Banana 3 explicitly with a budget. Its edit requires `--image`.
For sound use Mirelo 2.1 from a prompt or video, or ElevenLabs SFX v3 from text. Sonilo scores a video.
The video routes require `--video` and request one sample. Lyria 3.5 takes a duration hint in the prompt.
The provider chooses the length. It charges once per generation.

### Endpoint price check, 28 Dec 2026

List rates in USD. Each link opens the fal page for that route. Plans use the row's resolution and one sample.
No live generation was used for this check.

| Row | fal pages | Billing at the requested settings |
|---|---|---|
| `luma-ray-3.2-fal` | [text-to-video](https://fal.ai/models/luma/agent/ray/v3.2/text-to-video/llms.txt), [image-to-video](https://fal.ai/models/luma/agent/ray/v3.2/image-to-video/llms.txt) | 720p SDR costs $0.30 for 5 s on both routes, or $0.06/s. The row does not request HDR or EXR. |
| `kling-4.0-fal` | [text-to-video](https://fal.ai/models/kling/v4/text-to-video/llms.txt), [image-to-video](https://fal.ai/models/kling/v4/image-to-video/llms.txt) | 1080p SDR costs $0.235/s of output. HDR would add $0.047/s. |
| `kling-4.5-fal` | [text-to-video](https://fal.ai/models/kling/v4.5-preview/text-to-video/llms.txt), [image-to-video](https://fal.ai/models/kling/v4.5-preview/image-to-video/llms.txt), [reference-to-video](https://fal.ai/models/kling/v4.5-preview/reference-to-video/llms.txt) | 1080p costs $0.246/s of output on all three routes. The $0.066/s rate applies only to 480p drafts. |
| `muse-video-2-fal` | [text-to-video](https://fal.ai/models/meta/muse-video-2/text-to-video/llms.txt), [image-to-video](https://fal.ai/models/meta/muse-video-2/image-to-video/llms.txt), [reference-to-video](https://fal.ai/models/meta/muse-video-2/reference-to-video/llms.txt) | All three routes offer 720p at $0.08/s of output. |
| `flux-3.1-video-fast-fal` | [text-to-video](https://fal.ai/models/blackforestlabs/flux-3.1/fast/text-to-video/llms.txt), [image-to-video](https://fal.ai/models/blackforestlabs/flux-3.1/fast/image-to-video/llms.txt), [reference-to-video](https://fal.ai/models/blackforestlabs/flux-3.1/fast/reference-to-video/llms.txt) | At 720p, text and start image cost $0.10/s. References cost $0.11/s. The MP4 includes audio by default. No audio switch or surcharge is listed. Reference media are free. Plans omit the temporary discount. |
| `sonilo-video-to-music-fal` | [video-to-music](https://fal.ai/models/sonilo/v1.1/video-to-music/llms.txt) | $0.009/s of output per sample. The requested duration selects the segment to score. Omitting it scores the remaining video. |
| `mirelo-sfx-2.1-text-fal`, `mirelo-sfx-2.1-video-fal` | [text-to-audio](https://fal.ai/models/mirelo-ai/sfx2.1/text-to-audio/llms.txt), [video-to-audio](https://fal.ai/models/mirelo-ai/sfx2.1/video-to-audio/llms.txt) | Both cost $0.020/s of generated sound per sample. Video input caps the requested output at the source length. |

### Queue recovery

F001. On a fal result HTTP 403, report the account lock or balance reason without echoing the response body.
Only a top-level boolean `charged: false` or `billed: false` without conflicting evidence can release a missing result.
Exit 6 keeps an uncertain job. For a deliberate new purchase change `--prompt` or the scene prompt and approve the new plan.
A lock alone can hide a paid file. Keep the job and fetch it again on retry. Never resubmit on an uncertain charge.
F002. A status timeout retries the same status URL within the wait budget. After it expires return still-running
and keep the job. A new invocation resumes polling. Tests use the loopback queue only.

### Mischief 2

The image-to-video endpoint also accepts a prompt alone. Use original prompt processing and 768p.
On 28 Dec 2026 the endpoint page gave $0.02/s with or without sound. The start picture and optional
last picture require HTTPS. An approved submission initiates storage at rest.fal.ai with the key,
then sends each picture to the signed PUT address without the key. Use the public address resolver and disable redirects.
Upload before reserving funds. Report the failed step and HTTP code without signed addresses. Plans and retries identify pictures by content, never by signed URL.

## Black edges on generated pictures (28 Dec 2026, F006)

With FFmpeg available, `generate` and `make` inspect generated stills, including
generated first frames. The `clip_bars` warning reports possible black bands on
opposite edges in a 320 by 320 grayscale sample. Each band must span at least
two lines and the pair at least six. The picture stays unchanged.
