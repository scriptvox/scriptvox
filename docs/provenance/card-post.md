# The `post` card (`card_post.rs`): learned from RedditVideoMakerBot, our own code

Licence backlog row 28 (`docs/plan/LICENCE-REWRITE.md`), G221, owner rule of 8 Dec 2026.

Read on 11 and 13 Dec 2026: RedditVideoMakerBot, https://github.com/elebumm/RedditVideoMakerBot, commit `569f25098a64f85d2b30b3045c9c8b6232a3c758`, GPL-3.0: the README, `video_creation/background.py` (a random part of a long background clip), `video_creation/final_video.py` (the post and each comment as its own picture over the background, each as long as its own voice clip), `TTS/engine_wrapper.py` (comments read until a total length is reached).

What we learned: the video kind is a post, then replies one at a time, each heard as it is shown, over a long clip.

What is ours: no screenshots of a web page; the post and replies are drawn as one card in our ASS card system, with their own panels and our sizing rule that fits every frame and Arabic; a reply comes on its spoken words; the length comes from the scene's words, and the agent chooses the background part. No line, name, asset or look of RedditVideoMakerBot or of any site was copied.
