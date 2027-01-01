# Talking scenes in 0.2.2

## Muse through fal

Record permission for each voice sample. Use `--own` for your own voice only. For another actor use
`scriptvox voices add --sample amy.mp3 --consent release.txt`. The record follows the sample bytes.
A replacement needs its own permission and changes the plan. Keep the files inside the project.

```sh
scriptvox generate --model muse-video-2-fal --seconds 5 --image first.png \
  --ref-image amy.png --ref-voice amy.mp3 --prompt '@Image2 says hello with @Audio1' --plan
```

Repeat either reference flag in order. In MCP use arrays `ref_image` and `ref_voice` on
`scriptvox_generate`. In a brief use `"ref_images":["amy.png"],"ref_voices":["amy.mp3"]`
inside `generate`. Use `sound` on the scene to keep clip audio. Without it the video is muted.

For a recurring cast, after recording permission for both samples, run

```sh
scriptvox persona add amy --picture amy.png --voice-sample amy.mp3
scriptvox persona add ben --picture ben.png --voice-sample ben.wav
```

Save this brief and run `scriptvox make --brief cast.json --plan`.

```json
{
  "tts": "none",
  "characters": [{"persona":"amy"}, {"persona":"ben"}],
  "scenes": [{
    "seconds": 5, "sound": "under",
    "generate": {
      "model": "muse-video-2-fal", "image": "first.png", "who": ["ben","amy"],
      "prompt": "Ben asks 'Ready?' Amy says 'Yes.'"
    }
  }]
}
```

The first picture is @Image1. ScriptVox adds “ben is @Image2 with voice @Audio1” and
“amy is @Image3 with voice @Audio2” to the prompt. Extra explicit references come before
the cast. Additional views count as pictures. Use one clip, without a last frame.
Review the cost and repeat the command with `--approve PLAN_ID` in place of `--plan`.
Only an approved job uploads the files.

The [Muse schema](https://fal.ai/models/meta/muse-video-2/reference-to-video/api) allows up to
20 images and five voice clips. ScriptVox requires at least one picture and refuses clips over
30 seconds to avoid truncation. Local limits are 10 MB per PNG, JPEG or WebP and 25 MB per
MP3, WAV, FLAC or Ogg sample. The schema does not list every accepted audio format.
Use the [720p list price](https://fal.ai/muse-video-2) of $0.08/s in plans, including during the
half-price offer ending 1 January 2027.

## ElevenLabs narration

Use a separate scene for each line. Replace the example IDs with 20-character ElevenLabs voice IDs.

```json
{
  "tts":"elevenlabs", "tts_model":"eleven_v4",
  "scenes":[
    {"voice":"AAAAAAAAAAAAAAAAAAAA","script":"[whispers] Go now."},
    {"voice":"BBBBBBBBBBBBBBBBBBBB","script":"[voice breaking] Wait here."}
  ]
}
```

The [timestamped speech request](https://elevenlabs.io/docs/api-reference/text-to-speech/convert-with-timestamps)
keeps the directions. Captions show the dialogue. Directions count toward price and the 10,000-character
limit per speech part. ScriptVox pause tags still create silence. Omitting `tts_model` keeps the usual voice model.
[Sound effects](https://elevenlabs.io/docs/api-reference/text-to-sound-effects/convert) use a separate request.
The existing `elevenlabs-sfx-v3-fal` row takes whole seconds from 1 to 30.
