# Local voices of more languages: Meta MMS-TTS (3 Dec 2026)

Before: 70 languages had a voice and captions, all of the new ones on Edge (`languages-more.md`). Edge has 75 languages, so the OpenCreator row ("Translate video, 120 languages") could not pass 75 on Edge. MMS-TTS (Meta, VITS, 1,100+ languages, one model of about 145 MB a language) runs on the CPU. Own design; no code of another tool was read. The weights are CC BY-NC 4.0: that is data on the rows (`terms`, `commercial: false`), never a gate.

Count now: **130 languages** with a voice and captions (70 on Edge, 60 new on MMS), all of them under the rule below. See "How a language is counted".

## What a user or an agent does

```
scriptvox setup voice-mms --lang hausa        # or --lang ha; --dry-run lists the 5 files, their sha256 and the licence
scriptvox voices --lang ha                    # the row: engine mms, id hau, local, free, timing estimated
scriptvox voices --preview hau --lang ha      # the first sentence of the language's sample line
scriptvox make --brief b.json                 # b.json: {"script": "...", "lang": "ha", "tts": "mms"}
```

MCP: the `setup` tool with `what: voice-mms` and `lang` (real call over `scriptvox mcp`, 3 Dec: `{"what": "voice-mms", "lang": "tajik", "dry_run": true}` listed the 5 `mms-tgk-*` files and the terms). A language with only an MMS row picks it with no `tts` (it is the only voice). With nothing installed, `make` stops with `needs_input` "Install the local voice of 'ha' once: `scriptvox setup voice-mms --lang ha`". Give `lang`: these languages are not found from the text (a Tigrinya script is taken as Amharic, Maithili as Hindi, the Latin ones as English).

## What is there

| Part | What |
|---|---|
| Table | `registry/mms.toml`: per language the code, the MMS id, names, script, the Hugging Face revision, the 5 files with size and sha256, the measured rate, and a sample line with its source |
| Rows | `mms::voices`: one row a language, engine `mms`, id the MMS id (`hau`, `uig-script_arabic`), `network = false`, `cost = free`, `timing = estimated`, `commercial = false`, `terms` with the licence, `model` with the revision. `voices::all` adds them to `registry/voices.toml` |
| Setup | `setup voice-mms --lang`: the 5 files through `provision::install` (one lock a file, a part resumed, sha256 checked, a bad file deleted), hard links into `<data>/mms/<id>/`, the plugin written and prepared once (`uv sync --frozen`). One language at a time; another language is another `setup` |
| Plugin | `plugins/mms` (Apache-2.0): `transformers` 4.57.3 `VitsModel`, `torch` 2.9.1 CPU wheels (the `pytorch-cpu` index, so no CUDA libraries), `uroman` 1.3.1.1. Its own process, `CUDA_VISIBLE_DEVICES=""`, offline (`HF_HUB_OFFLINE`), 2 threads, seed 0 (the same text gives the same audio). About 900 MB of packages once (measured: torch 677 MB of it) |
| Letters | The VITS tokenizer drops every character outside the model's `vocab.json` with no error. The plugin says a letter the model lacks as the nearest one it has (`ʼ` as `'`, Tsonga `à` as `a`) and returns `letters_kept`, `letters` and `letters_changed`. Digits are not letters and are dropped: write numbers as words |
| Word times | MMS gives none. The speech-to-text part cannot align them: whisper does not read these languages (`reads_well`). The plugin spreads the audio over the words by letter count, as the Kokoro plugin does; the row says `timing: estimated` |
| Rate | `fit::words_per_s` takes the table's `words_per_s`. `fit::takes_rate("mms")` is false: the plugin speaks at its one pace, so the fitter goes to `atempo` or stops |
| Fonts | The Latin and Cyrillic languages use the bundled Noto Sans; Uyghur and South Azerbaijani the bundled Noto Sans Arabic, right to left (`captions::arabic_script_lang`); Maithili, Magahi and Awadhi `font-deva`, Assamese `font-beng`, Tigrinya `font-ethi` (`template::SCRIPT_FONTS`). No new font pin |
| Names | `voices::lang_code` takes the names of the table (`hausa`, `тоҷикӣ`, `ئۇيغۇرچە`) |
| Preview | `voices --preview <id>` with no text says the first sentence of the sample line |

## How a language is counted

A language counts when it has a voice and captions, and one of these is true:

1. A real video in it was made with the voice and a frame of it was looked at.
2. It shares script, caption font and engine with a language of rule 1, and its voice spoke a test line that day. For MMS: `setup voice-mms --lang` downloaded its model (sha256 good) and the model spoke its whole sample line, with every letter of the line said (`letters_kept == letters` after the nearest-letter step), at most 5 percent of the letters said only as a near letter, the audio not silent (RMS over 0.02) and a plausible length (0.04 to 0.2 s a letter). For Edge: the voice spoke a text with word events (`languages-more.md`, `languages-cjk.md`, `latin-languages.md`).

The rule holds for all 130, Edge too. Edge groups and their rule 1 video:

| Engine, script and font | Rule 1 videos | Languages |
|---|---|---|
| Edge, Latin, Noto Sans | en, es, fr, de, pt, id (earlier specs), vi (`languages-more.md`) | 42: en es fr de pt id it tr vi af az bs ca cs cy da et fi fil ga gl hr hu is jv lt lv ms mt nb nl pl ro sk sl so sq su sv sw uz zu |
| Edge, Cyrillic, Noto Sans | ru (this change, below) | 7: ru bg kk mk mn sr uk |
| Edge, Greek, Noto Sans | el | 1 |
| Edge, Arabic script, Noto Sans Arabic | ar, fa | 4: ar fa ur ps |
| Edge, Hebrew, Ethiopic, Georgian, Bengali, Tamil, Malayalam (own pins) | he, am, ka, bn, ta, ml | 6 |
| Edge, Devanagari | hi | 3: hi mr ne |
| Edge, Gujarati, Telugu, Kannada, Sinhala (own pins) | gu, te, kn, si (this change, below) | 4 |
| Edge, Chinese, Japanese, Korean (own pins) | zh, ja, ko | 3 |
| MMS, Latin | ha, yo, qu, rw | 45 |
| MMS, Cyrillic | tg, ky | 8 |
| MMS, Arabic script | ug | 2 |
| MMS, Ethiopic | ti | 1 |
| MMS, Devanagari | mai | 3 |
| MMS, Bengali | as | 1 |

Before this change no Edge video in Cyrillic, Gujarati, Telugu, Kannada or Sinhala had been made, so those 11 Edge languages did not meet the rule (59 + 61 would have been 120 with no margin). Five short Edge videos closed that (below).

A variety is not a second language: one row for Quechua (Cusco, `quz`), Guarani (`grn`), Oromo (`orm`); South Azerbaijani (`azb`, Arabic script) is counted apart from Azerbaijani (`az`, Latin, Edge) because it is written in another script and has its own ISO 639-3 code. No MMS row is given to a language that Edge already speaks (a test checks it): Uzbek, Zulu and Tagalog add nothing.

## The MMS languages, 3 Dec 2026

Each row: `setup voice-mms` downloaded the 5 files (sha256 good), the model spoke the whole sample line. Rate: words of the line over the seconds spoken. Changed: letters said as their nearest (see Letters). Rule: 1 is a real video with its frame looked at; 2 is the same script, font and engine as a rule 1 language.

| Code | Language | MMS id | Script | Line | Seconds | Rate | Changed | Rule |
|---|---|---|---|---|---|---|---|---|
| ha | Hausa | `hau` | Latin | UDHR 1 | 20.32 | 2.07 | 0 | 1 (9:16) |
| yo | Yoruba | `yor` | Latin | UDHR 1 | 10.82 | 3.33 | 0 | 1 (16:9) |
| rw | Kinyarwanda | `kin` | Latin | UDHR 1 | 8.13 | 1.97 | 0 | 1 (16:9) |
| lg | Luganda | `lug` | Latin | UDHR 1 | 18.38 | 1.41 | 0 | 2 |
| sn | Shona | `sna` | Latin | UDHR 1 | 14.18 | 1.48 | 0 | 2 |
| ny | Chichewa | `nya` | Latin | UDHR 1 | 17.65 | 1.42 | 0 | 2 |
| ts | Tsonga | `tso` | Latin | UDHR 1 | 15.49 | 2.32 | 3 | 2 |
| ee | Ewe | `ewe` | Latin | UDHR 1 | 14.54 | 1.86 | 0 | 2 |
| ki | Kikuyu | `kik` | Latin | FLORES 40 | 6.86 | 1.89 | 0 | 2 |
| rn | Kirundi | `run` | Latin | UDHR 1 | 8.96 | 2.23 | 0 | 2 |
| mg | Malagasy | `mlg` | Latin | UDHR 1 | 9.09 | 2.09 | 0 | 2 |
| sm | Samoan | `smo` | Latin | UDHR 1 | 21.31 | 2.44 | 0 | 2 |
| fj | Fijian | `fij` | Latin | UDHR 1 | 11.82 | 2.79 | 0 | 2 |
| ht | Haitian Creole | `hat` | Latin | UDHR 1 | 10.78 | 2.87 | 0 | 2 |
| gn | Guarani | `grn` | Latin | UDHR 1 | 13.97 | 1.93 | 2 | 2 |
| ay | Aymara | `ayr` | Latin | UDHR 1 | 12.45 | 0.96 | 0 | 2 |
| qu | Quechua | `quz` | Latin | UDHR 1 | 14.37 | 1.6 | 0 | 1 (9:16) |
| om | Oromo | `orm` | Latin | UDHR 1 | 15.44 | 1.49 | 0 | 2 |
| ceb | Cebuano | `ceb` | Latin | UDHR 1 | 15.57 | 1.8 | 0 | 2 |
| ilo | Ilocano | `ilo` | Latin | UDHR 1 | 19.62 | 1.73 | 0 | 2 |
| hil | Hiligaynon | `hil` | Latin | UDHR 1 | 15.41 | 1.82 | 0 | 2 |
| war | Waray | `war` | Latin | UDHR 1 | 20.35 | 1.82 | 0 | 2 |
| pag | Pangasinan | `pag` | Latin | FLORES 40 | 11.73 | 1.79 | 0 | 2 |
| bcl | Bikol | `bcl` | Latin | UDHR 1 | 14.77 | 2.03 | 0 | 2 |
| ak | Akan | `aka` | Latin | UDHR 1 | 9.65 | 2.8 | 0 | 2 |
| bm | Bambara | `bam` | Latin | UDHR 1 | 9.78 | 2.76 | 0 | 2 |
| eu | Basque | `eus` | Latin | UDHR 1 | 13.9 | 1.65 | 0 | 2 |
| fo | Faroese | `fao` | Latin | UDHR 1 | 11.87 | 2.11 | 0 | 2 |
| la | Latin | `lat` | Latin | UDHR 1 | 13.39 | 1.57 | 0 | 2 |
| kab | Kabyle | `kab` | Latin | FLORES 40 | 7.15 | 2.1 | 0 | 2 |
| min | Minangkabau | `min` | Latin | UDHR 1 | 14.5 | 1.72 | 0 | 2 |
| ace | Acehnese | `ace` | Latin | UDHR 1 | 10.59 | 1.98 | 0 | 2 |
| ban | Balinese | `ban` | Latin | UDHR 1 | 17.01 | 1.47 | 0 | 2 |
| mad | Madurese | `mad` | Latin | UDHR 1 | 12.75 | 1.73 | 0 | 2 |
| ff | Fula | `ful` | Latin | UDHR 1 | 12.45 | 1.93 | 0 | 2 |
| fon | Fon | `fon` | Latin | UDHR 1 | 12.5 | 2.72 | 1 | 2 |
| tk | Turkmen | `tuk-script_latin` | Latin | UDHR 1 | 17.38 | 1.44 | 0 | 2 |
| kmr | Kurmanji | `kmr-script_latin` | Latin | UDHR 1 | 12.59 | 2.14 | 0 | 2 |
| pap | Papiamento | `pap` | Latin | UDHR 1 | 12.7 | 2.6 | 0 | 2 |
| tpi | Tok Pisin | `tpi` | Latin | UDHR 1 | 19.42 | 2.42 | 0 | 2 |
| crs | Seychellois Creole | `crs` | Latin | UDHR 1 | 15.47 | 2.13 | 0 | 2 |
| bis | Bislama | `bis` | Latin | UDHR 1 | 12.03 | 2.58 | 0 | 2 |
| bem | Bemba | `bem` | Latin | UDHR 1 | 18.99 | 1.11 | 0 | 2 |
| nyn | Runyankole | `nyn` | Latin | UDHR 1 | 13.18 | 1.67 | 0 | 2 |
| sg | Sango | `sag` | Latin | UDHR 1 | 12.37 | 2.75 | 5 | 2 |
| tg | Tajik | `tgk` | Cyrillic | UDHR 1 | 13.04 | 1.99 | 0 | 1 (9:16) |
| ky | Kyrgyz | `kir` | Cyrillic | UDHR 1 | 17.09 | 1.35 | 0 | 1 (16:9) |
| ba | Bashkir | `bak` | Cyrillic | FLORES 40 | 7.02 | 1.85 | 0 | 2 |
| cv | Chuvash | `chv` | Cyrillic | UDHR 1 | 24.82 | 1.77 | 0 | 2 |
| sah | Yakut | `sah` | Cyrillic | UDHR 1 | 15.07 | 1.66 | 0 | 2 |
| os | Ossetian | `oss` | Cyrillic | UDHR 1 | 10.13 | 2.17 | 0 | 2 |
| alt | Southern Altai | `alt` | Cyrillic | UDHR 1 | 11.23 | 2.05 | 0 | 2 |
| kjh | Khakas | `kjh` | Cyrillic | UDHR 1 | 14.61 | 1.78 | 0 | 2 |
| ug | Uyghur | `uig-script_arabic` | Arabic | UDHR 1 | 19.47 | 1.28 | 0 | 1 (9:16) |
| azb | South Azerbaijani | `azb` | Arabic | FLORES 40 | 8.1 | 1.61 | 0 | 2 |
| ti | Tigrinya | `tir` | Ethiopic | UDHR 1 | 11.49 | 1.57 | 0 | 1 (16:9) |
| mai | Maithili | `mai` | Devanagari | UDHR 1 | 16.24 | 1.6 | 2 | 1 (9:16) |
| mag | Magahi | `mag` | Devanagari | UDHR 1 | 17.07 | 2.05 | 0 | 2 |
| awa | Awadhi | `awa` | Devanagari | FLORES 40 | 9.94 | 2.21 | 0 | 2 |
| as | Assamese | `asm` | Bengali | FLORES 40 | 8.06 | 1.98 | 2 | 1 (16:9) |

The first pass checked letters only; the nearest-letter step and the count of marks came after it. Every language that passed the first pass was checked again against its `vocab.json` with marks counted: none lacks a letter or mark of its line. The 14 that had failed or crashed in the first pass were run again with the final plugin. The glyphs of the 5 pinned-font samples (Maithili, Magahi, Awadhi, Assamese, Tigrinya) were checked against the installed fonts with `fc-query`: none missing (the unit test cannot see installed fonts).

## Real videos, 3 Dec 2026

The worktree build, an empty data folder (`SCRIPTVOX_DATA`), `setup fonts`, then for each language `setup voice-mms --lang` and `make` of a brief with the sample line as the script, `lang` and `tts: mms`; the weights were deleted after each. `make` exit 0 and 11 gates pass in each (`black`, `first_frame`, `flashes`, `blank_cut`, `slideshow`, `silence`, `loudness`, `av_drift`, `captions`, `text_bounds`, `contrast`); `words` was not run (no speech row in that data folder, and none reads these languages). Two frames of each (`snapshot --at`), read by eye.

| Language | Size | Length | Seen in the frames |
|---|---|---|---|
| Hausa | 9:16 | 20.9 s | `’yantattu, kuma kowannensu na da mutunci`, `abin da za su aikata wa juna` |
| Yoruba | 16:9 | 11.4 s | `Gbogbo ènìyàn ni a bí ní òmìnira`, `ẹ̀tọ́ kọ̀ọ̀kan`, `Wọ́n ní ẹ̀bùn`: dots below and tone marks stacked |
| Quechua (Cusco) | 9:16 | 15.0 s | `allin kausaypi, chaninchasqa`, `yuyayniyoq, yachayniyoq runa` |
| Kinyarwanda | 16:9 | 8.7 s | `Abantu bose bavuka aliko bakwiye agaciro`, `n'umutima, bagomba` |
| Tajik | 9:16 | 13.6 s | `Онҳо соҳиби ақлу виҷдонанд`, `ҳам баробар ба дунё меоянд.` with `ҳ ӣ ҷ қ` |
| Kyrgyz | 16:9 | 17.7 s | `укуктарында эркин жана тең`, `бири-бирине бир` |
| Uyghur | 9:16 | 20.1 s | Arabic font, right to left, joined, with `ۋ ې ۇ ۆ`: `باپباراۋەر بولۇپ تۇغۇلغان.`, the full stop at the left end |
| Tigrinya | 16:9 | 12.1 s | Ethiopic font: `ብመንፅር ክብርን መሰልን ኩሎም ሰባት`, `ብምኳኖም ንሕድሕዶም` |
| Maithili | 9:16 | 16.8 s | Devanagari font, joined letters: `आ’ अधिकारमे समान अछि।`, `सभकेँ एक दोसराक प्रति सौहार्दपूर्ण` |
| Assamese | 16:9 | 8.7 s | Bengali font with the Assamese `ৰ` in two lines of each frame: `শিশুসকলে চাব লাগিব` |

No box for a missing letter, every caption inside the frame. Nobody listened.

Edge, the same way (`tts: edge`, the network voice), for the groups no earlier spec had rendered: exit 0, 11 gates pass each, two frames read by eye.

| Language | Size | Length | Seen in the frames |
|---|---|---|---|
| Russian | 9:16 | 8.5 s | `Дождевая вода в городе должна быстро уходить.`, `Новые насосы помогают улицам оставаться сухими.` |
| Gujarati | 16:9 | 5.3 s | `શહેરમાં વરસાદનું પાણી ઝડપથી વહી જવું જોઈએ.` in the Gujarati font |
| Telugu | 9:16 | 4.1 s | `నగరంలో వర్షపు నీరు త్వరగా` / `ప్రవహించి వెళ్ళాలి.` with joined letters |
| Kannada | 16:9 | 4.3 s | `ನಗರದಲ್ಲಿ ಮಳೆನೀರು ಬೇಗನೆ` / `ಹರಿದು ಹೋಗಬೇಕು.` |
| Sinhala | 9:16 | 3.6 s | `නගරයේ වැසි ජලය ඉක්මනින්` / `ගලා යා යුතුය.` |

## Pins

Each model: `https://huggingface.co/facebook/mms-tts-<id>/resolve/<revision>/<file>`, 5 files (`config.json`, `model.safetensors`, `special_tokens_map.json`, `tokenizer_config.json`, `vocab.json`). `model.safetensors` is pinned by the LFS sha256 Hugging Face publishes in the tree at that revision; the 4 small files by the sha256 of a download on 3 Dec 2026. `setup` checked all 5 of each language again on 3 Dec. Revisions and sums are in `registry/mms.toml`; the model card licence read from the Hugging Face API is `cc-by-nc-4.0` for every one. Packages: `plugins/mms/uv.lock`, licences in `licenses/python-packages.tsv`.

## Sample lines

Article 1 of the Universal Declaration of Human Rights in the OHCHR translation of the language, from the UDHR in XML project (github.com/eric-muller/udhr at e6a1b6f). For 7 languages of the table that project has no text (Kikuyu, Pangasinan, Kabyle, Bashkir, South Azerbaijani, Awadhi, Assamese): line 40 of the FLORES-200 dev set (CC BY-SA 4.0). No line was written by the agent. The source of each is on its row.

## Left out

- **Odia, Punjabi (Gurmukhi), Armenian**: MMS has models (`ory`, `pan`); there is no caption font pin for their scripts.
- **Thai, Lao, Khmer, Myanmar**: as in `languages-more.md`, no word breaks for captions.
- **Udmurt, Erzya, Chechen, Avar, Karachay-Balkar, Kumyk, Nogai, Kalmyk, Meadow Mari, Komi**: MMS has models, but neither source has a sample line, and the agent did not write one.
- **Igbo, Xhosa, Lingala, Wolof, Tswana, Sesotho, Northern Sotho, Maori, Tongan, Belarusian, Sindhi, Sorani, Breton, Luxembourgish, Scottish Gaelic, Esperanto**: no `facebook/mms-tts-*` model (the list of 1,140 ids read 3 Dec 2026).
- **Did not pass the speak check** (setup and audio fine): Tatar loses `җ ң һ ө` (8 of 156), Chhattisgarhi `श` (2 of 80), Mossi `ʊ` (3 of 154), Krio `ŋ` (1 of 121), Nigerian Pidgin `q` (1 of 191); Dyula keeps every letter but 20 of 117 only as near letters (its tone marks), over the 5 percent limit. No row for them.

## Limits

- Nobody listened. The proof is: the model spoke every letter of a public sentence, a plausible length, not silent; and the frames of the renders. Whether a native speaker understands it was not checked.
- One voice a language, its own speaker; no gender choice, no speaking rate (`voice_rate` refuses `mms`).
- Word times are estimated: the karaoke colour can run ahead of or behind the voice by a word.
- Digits and letters the model has no near letter for are not said. `fit` does not spell numbers in these languages.
- The `words` gate cannot check these languages: the local speech rows do not read them (it warns).
- The weights are CC BY-NC 4.0 (`commercial: false` on the rows, `business_use` in `voices`). The user decides.
- Rates are from one sample line each.
- The caption test checks the glyphs of the 5 pinned-font languages (Maithili, Magahi, Awadhi, Assamese, Tigrinya) only where `setup fonts` has run; in this test run it printed SKIPPED for them, and the renders of Maithili, Assamese and Tigrinya are the proof.
- The sample lines are formal (UDHR, news); there was no test with a casual script, a number or a name.

Tests: `mms::tests::the_mms_table_is_whole_and_adds_only_new_languages`, `captions::tests::mms_languages_have_their_letters_and_fit_the_frame` (every sample: glyphs in its font, pages inside the frame at 9:16 and 16:9), `tests/voice_mms.rs` (dry run with the 5 pinned addresses, usage errors, the row in `voices`, `make --local-only` points to `setup voice-mms --lang ha`), `licenses::tests::every_locked_python_package_has_a_licence_row` (with the plugin's lock), and `python/tests/test_mms_plugin.py` (word spread, lost letters, nearest letter).
