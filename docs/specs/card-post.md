# The `post` card: a post and its replies, read aloud (13 Dec 2026, G221)

Gap: the "a post and its replies, read by a voice over a background clip" kind of video (RedditVideoMakerBot,
GPL-3.0, licence backlog row 28). ScriptVox had a `quote` card (one text and its speaker) and nothing that shows a
post with replies that come in turn. Our own design and Rust code (`card_post.rs`); no site name, logo, icon or
colour of any site.

## Use

A scene card, in the brief or through MCP `make`:

```json
{"script": "Sam asks: my cat opens the fridge at night. Lee says: put a child lock on it. Ana says: give her a cheese of her own.",
 "media": "background.mp4", "media_from": 40,
 "card": {"kind": "post", "label": "Sam", "text": "My cat opens the fridge at night. What do I do?",
          "items": ["Lee: Put a child lock on it.", "Ana: Give her a cheese of her own."]}}
```

- `text`: the post, 1 to 240 characters. `label`: its author (optional, at most 40). `items`: 0 to 3 replies, each
  1 to 140 characters; the part before the first `": "` (at most 30 characters) is the reply's author.
- The post's panel is there from the card's start. Each reply has its own panel, set in under the post on the
  reading side, and comes in when the voice says its first words, the author's name included (the `list` card's
  rule), else at an even step. Write the script as "Lee says: ..." and the reply comes on "Lee".
- Everything shrinks together until the post and all replies fit above the captions, on every frame (9:16, 16:9,
  4:3, 21:9). Arabic mirrors the side.
- A longer thread is more scenes, one post card each: the voice reads each scene's text, so the length follows the
  words. A background clip from any point is the scene's `media` with `media_from` (no random pick: the agent says
  where).
- Fields a post does not draw (`values`, `mark` and the rest) are refused with the list of the ones it takes.

## Tests

Unit (`card_post.rs`): the checks and their messages; a long post with three replies stays inside all four frames
in English and Arabic; the first reply comes at its spoken word, not at the start.

## Real run (13 Dec 2026)

One 9:16 scene, the built-in background, Edge voice, the brief above with Sam, Lee and Ana: `make` ok, every gate
passes (text_bounds 11 boxes inside, contrast lowest 8.0 to 1, words 32 of 35 heard). A sheet of 6 frames read by
eye: the post from the start, Lee's reply under it, then Ana's. Ana's reply came after "Ana says" was heard,
because a reply was keyed on its text alone; it is now keyed on the whole reply, the author's name included. Run
again (r_b81d9f), sheet of 9 frames: Lee's reply comes with "Lee says", Ana's panel fades in as "Ana" is said;
all gates pass.

## Not done

Not watched by a person. No avatar or score on a panel.
