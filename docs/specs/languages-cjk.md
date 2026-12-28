# Chinese, Japanese, Korean, Italian, Russian, Turkish and Hindi (2 Dec 2026)

Before: 7 languages had a voice (en, ar, es, fr, de, pt, id). A Chinese or Japanese script was one long word: one caption page ran out of the frame, and the captions had no font for it. Own design; no code of another tool was read.

## What a user or an agent does

Nothing new. `make` (CLI or the MCP tool) with a script in one of these languages gets a voice of that language and captions in its own font. `lang` in the brief (or `--lang`) sets it by hand: `zh`, `ja`, `ko`, `it`, `ru`, `tr`, `hi`, or the name of the language (`chinese`, `中文`, `日本語`, `한국어`, `italiano`, `русский`, `türkçe`, `हिन्दी`).

The first video in Chinese, Japanese, Korean or Hindi downloads its caption font (0.25 to 8.5 MB). `plan` lists it under `downloads`. `scriptvox setup fonts` (MCP: `setup` with `what: fonts`) gets all four now.

## What is there

| Part | What |
|---|---|
| Voices | Edge, free, network: `zh-CN-YunxiNeural`, `zh-CN-XiaoxiaoNeural`, `ja-JP-KeitaNeural`, `ja-JP-NanamiNeural`, `ko-KR-InJoonNeural`, `ko-KR-SunHiNeural`, `it-IT-DiegoNeural`, `it-IT-ElsaNeural`, `ru-RU-SvetlanaNeural`, `tr-TR-AhmetNeural`, `tr-TR-EmelNeural`, `hi-IN-MadhurNeural`, `hi-IN-SwaraNeural`. Ids from the live list of 2 Dec 2026, and each one spoke that day. The first row of a language is its default |
| No voice | `tts: none` takes the seven languages |
| Detection | `make::detect_lang`, by script first: kana is Japanese, Hangul Korean, Han with no kana Chinese, Cyrillic Russian, Devanagari Hindi (a script share over 30 percent). Italian by its short words, as the Latin languages; its list lost the words that are also English (`per`, `non`, `con`, `e`, `la`, `un`), because a hit now picks the Italian voice. Checked: of 59,591 lines of 5 words or more in the repo (docs, tests, code), none in English is taken as Italian, Russian, Hindi, Chinese, Japanese or Korean. Turkish needs `lang` (no word list: such lists gave false hits on English lines before) |
| Words | Chinese and Japanese write no spaces. At the start of `make`, `captions::cjk_space` puts a space before each Han or kana character, so every count, scene start and caption page that splits on spaces sees one word per character. Closing marks (`。、！？」`) and the small kana (`ッ`, `ょ`, `ー`) stay with the character before; opening marks (`「（`) with the one after. Latin and digit runs stay whole (`2026年` is `2026` and `年`). The voice gets the text back without these spaces (`cjk_unspace`, in `voice_key`). Text with no Han or kana is not touched, so the cache keys and plan ids of other languages do not change |
| Word times | Edge sends `雨水` as one event: `align` shares it over its characters by letter count, as it does for an event with two English words |
| Captions | A page line is joined with no space between two CJK words (`join_words`, also in the karaoke ASS). `。！？` end a sentence. Lines break between any two characters |
| Rate for `fit` | Chinese and Japanese in characters a second, the others in words. Table below |
| Fonts | `template::SCRIPT_FONTS`: Noto Sans SC, JP and KR (the region subsets of Noto Sans CJK, Bold) and Noto Sans Devanagari Bold. Pinned in `toolchain.lock` (address, sha256, size), downloaded by `provision::install`, never in git or the binary. A video uses its language's font, and every installed script font is in the font folder, so a Chinese word in a Japanese line still draws. `textlint` takes their letters as covered |
| `words` gate | Chinese and Japanese are compared one character at a time on both sides |
| `resume --brief` | The parent's request holds the spaced script: scenes are compared in that form, so only a changed scene is voiced again |
| `edit --captions`, `clips` | Get the caption font of their language the same way |
| Preview | `voices --preview <id>` has a built-in sentence in each language |

## Font pins

| Pin | File | Size | sha256 | Licence |
|---|---|---|---|---|
| `font-sc` | `notofonts/noto-cjk` at 523d033 (tag Sans2.004), `Sans/SubsetOTF/SC/NotoSansSC-Bold.otf` | 8,543,168 | c6cb5a93abaa9edc8ee7463b7ebb7f42d618d40e6ed2f7a5371c97b0b64767c0 | OFL-1.1 |
| `font-jp` | the same, `JP/NotoSansJP-Bold.otf` | 4,656,448 | 1b0edfb500b73a4fa8a4fcaae1bbbd403994e08e73e3e0da37e70d3853f42c5f | OFL-1.1 |
| `font-kr` | the same, `KR/NotoSansKR-Bold.otf` | 4,816,044 | 5a6ceb287ed2fc6cfc6213144ebea68cbd94b20fc9eb873d8486493bf02d9bda | OFL-1.1 |
| `font-deva` | `notofonts/notofonts.github.io` at 4272183, `fonts/NotoSansDevanagari/hinted/ttf/NotoSansDevanagari-Bold.ttf` | 250,176 | 6a09c8d797cfc803d32cdc731e809424d74cbaff59f503de34ade421a08e5bc2 | OFL-1.1 |

The licence texts were read: the `LICENSE` file of noto-cjk at that tag and the `OFL.txt` of notofonts/devanagari, both SIL Open Font License 1.1. The pins were proven by `scriptvox setup fonts` itself (download and sha256 check), 2 Dec 2026.

## Measured rate, 2 Dec 2026

Two or three plain texts of 9 to 14 s for each voice, no numbers. Speech time is from the first to the last word event of Edge. Chinese and Japanese: Han and kana characters a second; the others: words a second.

| Language | Voice | Texts | Table value |
|---|---|---|---|
| Chinese | Yunxi 4.69, 5.03, 4.54; Xiaoxiao 4.24, 4.28, 4.39 | characters | 4.5 |
| Japanese | Keita 5.87, 5.68, 4.82; Nanami 5.29, 5.15, 4.53 | characters | 5.2 |
| Korean | InJoon 1.87, 1.92, 1.77; SunHi 1.93, 2.08, 1.95 | words | 1.9 |
| Italian | Diego 2.89, 2.67; Elsa 2.98, 2.86 | words | 2.85 |
| Russian | Svetlana 2.24, 2.14 | words | 2.2 |
| Turkish | Ahmet 2.17, 1.95; Emel 2.31, 2.19 | words | 2.15 |
| Hindi | Madhur 2.66, 2.31; Swara 2.50, 2.51 | words | 2.5 |

With no voice, the reading pace is 5 characters a second in Chinese and 6 in Japanese.

## Real videos, 2 Dec 2026

The worktree build, `tts: edge`, the fonts from `setup fonts`. The `words` gate is from `check <run> --hear` with an empty config folder, so the local speech model (`whisper-small-local`) listened: the speech row of this machine answered HTTP 503 in `make`.

| Language | Brief | Voice picked | Length | Gates |
|---|---|---|---|---|
| Chinese, 9:16 | `lang: zh`, 2 scenes, a hook, a year and a number | zh-CN-YunxiNeural | 16.7 s (plan said about 16) | 11 pass; `words` 67 of 73 characters (92 percent) |
| Japanese, 16:9 | `lang: ja`, 2 scenes, `「」` quotes, katakana words | ja-JP-KeitaNeural | 14.0 s | 11 pass; `words` 71 of 77 (92 percent) |
| Japanese, 16:9, through MCP | the same brief, `scriptvox_make` over `scriptvox mcp` (it detached), then `wait` | ja-JP-KeitaNeural | 14.0 s | 11 pass |
| Korean, 9:16 | no `lang` (detected) | ko-KR-InJoonNeural | 8.8 s | 11 pass; `words` 9 of 10 |
| Hindi, 9:16 | no `lang` (detected) | hi-IN-MadhurNeural | 9.4 s | 11 pass; `words` not run |
| Chinese, `tts: none`, empty data folder | 2 scenes, a hook | none | 10.4 s (47 characters) | 9 pass. `plan` listed `font-sc` (8,543,168 bytes) under `downloads`; `make` printed `downloading font-sc` and fetched it |
| Chinese, `resume r_25d44a --brief` with scene 2 changed | | zh-CN-YunxiNeural | 15.2 s | `voiced_again: [2]`, `voice_reused: true`, 11 pass |

Seen in the frames (`snapshot`, read by eye): the hook `城市的雨水去哪里？` and the captions `城市里的雨水需要很快流走。`, `2026年，城市新建了12座泵站！` in the Chinese font, the karaoke colour moving one character at a time; `「大雨の後も道路が使えるように」とエンジ` / `ニアは言います。` in the Japanese font; `도시의 빗물은 빨리 흘러가야 합니다.` in the Korean font; `शहर में बारिश का पानी जल्दी बह` / `जाना चाहिए।` in the Devanagari font with its joined letters. No box for a missing letter, no space between two characters, every caption inside the frame (`text_bounds` pass).

## Limits

- One character is one word. A line can break inside a Chinese or Japanese word (`确保道` / `路在暴雨`). A word list (jieba, MeCab) would give real words.
- A space the script had between a CJK character and a Latin word (`AI は`) is not kept on screen or in the voice.
- Symbols (`≤`, `×`) are said in English in these seven languages.
- The pop and reveal caption styles show one character at a time in Chinese and Japanese.
- Han in an English video draws with the Chinese font, but the caption measurer uses Noto Sans for it: a long line of Han in an English script can be measured too short.
- Fonts are Bold only, as the other caption fonts.
- A `say` or `emphasis` term with Han or kana does not match the spaced script.
- A long Chinese or Japanese script goes to Edge as one part (`tts_edge._chunks` counts spaces), so it is read at about real time, with no parts at once.

## Not done

- Vietnamese: both Edge voices sent no audio on 2 Dec 2026 (also `ru-RU-DmitryNeural`): no row. The Latin font has its letters. (3 Dec 2026: both spoke, rows in `languages-more.md`.)
- Thai: no spaces, and its marks join the letter before; one character a word would break them. Not started.
- Turkish is not detected: give `lang`. A Russian script is taken as Russian, also when it is Ukrainian or Bulgarian.
- No open voice (`selfhost`, Chatterbox) rows for these languages: Chatterbox speaks zh, ja, ko, it, ru, tr and hi, but the open voice path splits its text on spaces (`opentts::speak`) and would need the same change.
- Italian, Russian and Turkish videos were not rendered; their rates were measured on Edge, and the Latin font has their letters (test).
- Nobody listened to the videos; the proof is the frames and the gates.

Tests: `captions::tests::a_script_with_no_spaces_is_a_word_per_character_and_comes_back_whole`, `captions::tests::chinese_and_japanese_pages_stay_inside_the_frame`, `captions::tests::align_shares_a_cjk_event_over_its_characters`, `captions::tests::cjk_captions_with_the_real_fonts_pass_the_bounds_gate` (needs the fonts; without them it prints SKIPPED and passes), `captions::tests::the_caption_font_has_the_letters_of_italian_russian_and_turkish`, `make::tests::detects_the_languages_with_their_own_script`, `make::tests::a_video_names_the_script_fonts_it_needs`, `fit::tests::cjk_and_other_languages_have_their_rate`, `gates::tests::chinese_and_japanese_are_heard_one_character_at_a_time`, `make::tests::resume_keeps_a_chinese_scene_that_did_not_change`, `make::tests::short_english_lines_stay_english` (two lines added).

Chinese pop captions keep a few common two-character words together. Reliable word boundaries need a dictionary.
