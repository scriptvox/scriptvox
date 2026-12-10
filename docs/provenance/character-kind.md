# Characters of kind place and object (`Character::kind`): learned from ArcReel, our own code

Licence backlog row 23 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 10 Dec 2026: ArcReel, https://github.com/ArcReel/ArcReel, commit `548133f2e9a31d04f21e624d4118dc455495e9de`, AGPL-3.0: `lib/prompts/prompt_builders.py` (one builder per asset type), the asset sheet partials (`layout`, `guard`, `exclusions` for character, scene, prop and product) and `docs/adr/0066-asset-sheet-layout-by-consumer.md` (one view for a scene, a prop or a product; three for a character).

What we learned: a place, an object and a person are the same kind of reference with different framing; a place has nobody in it; an object stands alone on plain grey; only a person needs turnaround views.

What is ours: `kind` on our existing character, our own framing words, a person's words unchanged so stored pictures stay valid, object views as a number with object words, the face warning for a person only. DramaClaw was not read. No line, template or comment of ArcReel was copied.
