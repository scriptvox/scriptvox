# Brief `character`: the same person in every scene (5 Nov 2026)

Gap: MoneyPrinterTurbo #21 and users of every text-to-video tool: a person changes from shot to shot. ComfyUI does it with a hand-built graph.

- Brief `character`: `{"prompt": "..."}`, `{"file": "hero.png"}`, or both (the file is the picture, the words are for clip rows). Scene `generate.character: false` leaves it out.
- A prompt: one picture from an image row with `takes_reference` (`flux2-klein-4b-self`), framed full body on a plain background, kept in the content store (same prompt, aspect and `style`: the same person, also in another run). `style` applies.
- Each still and first frame sends the picture as `image_urls` to the row. A clip with no first frame gets one from its own prompt, then image to video.
- The clip prompt also includes the character description. See G052 below for direct video references.
- Content keys hold the character, so a new one makes new pictures, and a change of look makes none. A scene with its own `image` is not touched.
- Service: `FluxKlein` takes up to 4 data URIs (`image_urls`). Image `rawivox-gen:20261105a`. Only free rows take a reference today, so the plan shows no cost for the picture. A paid row needs that line first.

Measured before the service change, on the pod, FLUX.2 klein 768x1344: with the reference 1.9 s a picture, jacket, trousers, hair and glasses the same in a market and on a site; with text alone the jacket changed cut and the trousers changed colour.

Real run, r_1f9355 and r_03f64f (4 scenes, Edge, 9:16): stills through the row with the same hard hat, abaya and glasses by eye; the skyline with `character: false` has no person. All gates pass, 3 scenes reused free on the second run.

Fault found by eye: clip scene on FastWan, frame 0 exact, by frame 15 the abaya turned grey and the glasses became sunglasses. With the words in the clip prompt: hat, glasses and scarf hold, the navy still fades toward grey. Base Wan (r_b24a7b, about 4 min) holds the person and the navy to frame 60. So FastWan loses exact colours; base Wan, the default free row, does not.

## Two or more people (5 Nov 2026)

Brief `characters`: a list, each with a `name`. Scene `generate.who` names who is in it, at most 4 pictures for stills and first frames; default all. Each picture is made once, `character.png`, `character2.png`. A clip prompt starts with the words of those in the scene. `character` and `characters` together stop at `plan`.

Real run r_82d767, 4 scenes: a woman and a man each hold their clothes and face, alone and together on one shore, and the sea wall with `character: false` has no person. All gates pass. Small drift: her trousers went from black to brown in one still. Stills from the reference, 1.9 s each.

A picture out of the store is copied to `character.png`, `character2.png` by this run's order, whatever name it was first kept under. More than 4 in a picture, or more than 28 MB of file references in one scene, stops at `plan`. A scene's content key has no `character` field when it has no cast, so older clips keep their key.

## Real run, 2 Dec 2026: one face in 3 shots (MILESTONE-RIVALS row 58)

A k8s Job on a GPU cluster (one H100 through HAMi), the gen server in the Job, rows `flux2-klein-4b-self` (the
reference picture and 2 stills) and `fastwan22-self` (a clip of 5 s from a first frame made with the reference).
Brief: a made-up woman (short black hair, round glasses, green scarf), 3 scenes, seed 7, `tts: none`. `make`: 64 s,
ok, no warning. The reference, both stills and the middle frame of the clip show the same person, glasses, scarf
and sweater, looked at by eye. Review folder item 30. No face-similarity score is measured yet.


## Turnaround: character `views` (2 Dec 2026, G207, MILESTONE-RIVALS row 76)

OpenArt Multi-View makes a sheet of one character from several angles. Own design, ideas only.

- Character `views`: 1 to 3. The angles are side, back and three quarters, in that order. 3 gives all of them.
- After the reference picture, the image row with `takes_reference` makes each view from it: the reference goes as
  `image_urls`, and the prompt asks for the same person from that angle. A `file` character gets views too.
- Every still and first frame of the person then gets the reference and all views as `image_urls`. Later shots keep
  the person from any angle.
- A picture takes at most 4 references. The sum over the people in a scene (1 plus their views each) above 4 stops at
  `plan` (exit 2), and so does `views` outside 1 to 3.
- Each view is a priced stage `character_view` in the plan, with "already made, no call and no charge" when the store
  has it. The view's store key holds the character's own key (or its file's hash), so a rerun makes nothing again.
- The scene keys hold `views`, so adding views makes new stills. A brief with no `views` keeps its keys.
- The run folder gets `character_views.png` (the reference, then each view, in one row; `character2_views.png` for a
  second person). The result gives it as `artifacts.character_views`.
- Agent use: put `{"character": {"prompt": "a woman with short black hair and round glasses", "views": 3}}` in the
  brief, then `scriptvox make --brief b.json --json` (or the MCP tool `scriptvox_make` with `{"brief": "b.json"}`).
  `scriptvox plan --brief b.json --json` lists the `character_view` stages first.

Test: `character_views_are_made_once_and_every_still_gets_all_of_them` (fake rows: 3 view submits, each still with 4
references, the sheet, a rerun with no submit, too many references and views 4 stop at plan).

Open: a real run on a GPU row; no face-similarity score yet.

### Nine named angles (3 Dec 2026, OpenArt row "Multi-view: 9 angles of one character")

- `views` also takes a list of 1 to 9 angle names, each once, in the order the agent wants: `front`,
  `three_quarters_left`, `three_quarters_right`, `profile_left`, `profile_right`, `back`, `from_above`, `from_below`,
  `close_up`. Left and right are as seen in the picture: `profile_left` faces the left edge of the picture. The names
  are an enum in `scriptvox schema brief` (`$defs.Angle`).
- Each angle has its own framing words (a close-up is head and shoulders, not full body). The angle words come
  first, then "The same character as in the reference picture, turned:" and the character's words. With the angle
  last (as the number form has it), the local row copied the reference 3 times of 3. `from_below` says "seen from
  below:" in place of "turned:".
- `back` is made from a profile view (`profile_left`, else `profile_right`) in place of the reference, when the list
  has one; the profile is made first. Its store key holds the profile's key, and the plan says "one still from the
  profile left view". With no profile in the list, back is made from the reference.
- A number 1 to 3 keeps its old words and keys, so views made before stay in the store.
- A picture takes at most 4 references, so a still or first frame gets the reference and the first 3 views of the
  list. The others are on the sheet only. Put the angles the shots need first.
- The sheet is one row up to 4 pictures, then rows of 5: the reference and 9 views make 2 rows of 5. Each view is also
  in the run folder as `character_view1.png` and on, in list order (and in `.cast/`).
- Agent use: `{"character": {"prompt": "a small robot", "views": ["front", "three_quarters_left",
  "three_quarters_right", "profile_left", "profile_right", "back", "from_above", "from_below", "close_up"]}}`, then
  `scriptvox plan` (9 `character_view` stages, named) and `scriptvox make`.

Test: `nine_named_views_make_a_sheet_and_the_still_gets_the_first_three` (fake rows: 9 view submits, a still with 4
references, the sheet, the plan says back is from the profile, and a new scene finds all 9 views made). A repeated
name, an empty list and an unknown name stop at plan (exit 2). Unit test `back_comes_after_its_profile` (the order
and the fallback). Test `back_is_made_from_the_profile_view` (a `file` character, back listed first: the profile is
made first, and back gets the made profile, not the file; it fails with the chain off).

Real run of `views`, 2 Dec 2026 (k8s Job on a GPU cluster, FLUX.2 klein self row in the Job): a made-up woman, `views: 3`,
3 stills (facing the camera, side view, from behind), seed 7. `make`: 42 s, ok. `character_views.png` shows the same
person from the front, the side, the back and three quarters, and each still shows her from the angle its prompt asks
(review folder items 35 and 36).

## Real run, 3 Dec 2026: a face from a picture, local only, on the CPU (ViMax row "Put a person or pet from a photo in shots")

The photo is a face that the tool made (owner rule: no picture of a real person): `generate --kind image --model
flux2-klein-4b-local --aspect 1:1 --seed 7`, a woman with short dark curly hair and a small mole on her left cheek
(`fixtures/photos/made-face-clean.jpg`, prompt in `PROVENANCE.tsv`). Brief: `character: {"file": "face.png", "prompt": "the same woman as in the reference picture"}`,
`tts: none`, `aspect: 1:1`, `seed: 7`, 3 `still: true` scenes (reading by a window, a fruit market, a beach at
sunset; the scene prompts say "the woman from the reference picture" and name no hair, eyes or mole, so the
reference carries them). `scriptvox make --brief brief.json --local-only --use-system`: row `flux2-klein-4b-local` with the picture as
`-r`, sd.cpp on the CPU, 512x512 (`SCRIPTVOX_SD_ARGS="-W 512 -H 512 -t 4 --vae-tiling"`), `nice -n 19`, a busy
machine. 29 min in all: 587 s, 614 s and 541 s for the stills (560 s for the face with no reference). All gates pass.

By eye, the face, then each still, then the 4 faces turned and scaled so the eyes sit level at the same spacing
(YuNet points):

| Still | Seen |
|---|---|
| Market, smiling | Clearly the same woman: brows, brown eyes, nose, the mole in the same place, the curls. The smile makes the face a little wider |
| Beach | The same woman, but nearly the pose, light and expression of the picture: the model kept close to the reference, so it proves little about a new scene |
| Window, reading | The same hair, brows and mole, but the face is narrower, the cheeks hollower and she looks older. The face is small in this still (61 px between the eyes, against 102 in the picture). Not clearly the same person |

So: 2 of 3 clearly her, one drifts in face shape (cause and a 4 of 4 run: the 4 Dec part at the end). The row stayed partial. No face similarity score is measured. A
real person's photo was not used, by rule; a pet was not tried; a clip from the stills was not tried. Worth trying
next: a closer shot in the prompt (a larger face), `views`, or a second reference.

Real run, 3 Dec 2026, local only on the CPU: `flux2-klein-4b-local` (sd.cpp, 4 steps, 512x512, `-t 4`, `nice -n 19`,
another image run on the same machine). A made-up robot (boxy grey body, one camera eye, a red arm, a blue arm, a
yellow pack with a black X, a green antenna ball), seed 7, all 9 angles, 1 still. The reference: 6 min. Each view: 6.5
to 11 min, about 8 on average (all 9 in about 75 min). Read by eye, each PNG and the sheet:

| Angle | Seen | Right angle |
|---|---|---|
| front | Nearly the reference: the eye faces the camera, the body keeps its slight turn | yes, weak |
| three quarters left | A copy of the reference (a slight turn, not 45 degrees) | no |
| three quarters right | A copy of the reference, turned the wrong way | no |
| profile left | A true side view facing the left edge: eye ring, red arm, pack on the back | yes |
| profile right | A true side view facing the right edge. The arm seen is red again; from this side it is the blue one | yes |
| back | The eye is gone and the pack is in the middle, but the arms keep their sides and the pose is the reference's | no |
| from above | High angle: the top of the box, the body smaller toward the feet | yes |
| from below | A copy of the reference at eye level | no |
| close up | The robot fills the frame, the legs cut off | yes |

The same robot in all 9 (box, eye, arms, pack, antenna). The angle is right in 5 of 9. The model keeps close to the
reference: three quarters, back and from below are the angles it does not turn to. Which arm is which does not hold.
The still (a garden, the reference and the first 3 views as references, about 10 min) shows the same robot. `make`
exit 0. A GPU row (2 Dec, the number form) turned to side, back and three quarters, so this is the local 4 step row at 512.

Two faults found and fixed in this run: the angle words first (above), and a view not in the store now removes an old
picture of its name in the run folder first (the local row gave the old copy back as done).

### Second real run, 4 Dec 2026: 9 of 9 angles on the local CPU row

Probes first, each one picture through sd.cpp with the row's own flags (`flux2-klein-4b-local`, 4 steps, 512x512,
`-t 4`, `--backend cpu`, `nice -n 19`, seed 42 as a view request has none), a new made-up robot (boxy grey body,
one blue camera eye, a red arm, a blue arm, a yellow pack with a black X, a green antenna ball), made facing the
camera straight on:

| Probe | Seen | Right angle |
|---|---|---|
| back, the reference and the left profile | Eye gone, pack in the middle, but the front pose and feet of the reference | no |
| back, the left profile alone | A rear view in a new pose: heels, hands from behind, the pack fills the back | yes |
| three quarters left, the reference and the left profile | A copy of the profile | no |
| three quarters left, new words ("its box body is seen at its corner"), the reference | Turned 45 degrees, front and side both seen | yes |
| from below, worm's-eye words, the reference | Feet large in front, the underside of the body, the head small | yes |

So: back is made from the profile alone; three quarters and from below get new words, no second reference. sd.cpp
has no reference weight (`--strength` is for img2img); a smaller reference through `--image-preprocess` was not
needed and not tried. The shipped three quarters words say "its front and its side are both visible", not "box
body", so they fit any character; the real run below uses the shipped words.

Real run r_5c131d: the reference was the probe picture (made by sd.cpp with the words above plus "standing and
facing the camera straight on"), given as a `file`: brief `character: {"file": "robot.png", "prompt": "<the robot's
words>", "views": <all 9>}`, one
still (the robot watering plants), `tts: none`, `aspect: 1:1`, `seed: 7`, `scriptvox make --local-only
--use-system`. Exit 0, all 9 gates pass. 123 min in all on a busy machine (load 16 to 54): each view 8 to 20 min,
the still 22 min. Back's one reference is the left profile picture (same sha256). Read by eye, each PNG and the
sheet:

| Angle | Seen | Right angle |
|---|---|---|
| front | Straight on, both arms equally seen | yes |
| three quarters left | Turned toward the left edge, front face (eye, X) and its left side (blue arm) both seen at an angle | yes |
| three quarters right | Turned toward the right edge, front and side both seen; nearer 60 degrees than 45 | yes, weak |
| profile left | A true side view facing the left edge. The arm seen is red; from this side it is the blue one (red is the right arm in the front view) | yes |
| profile right | A true side view facing the right edge, the red arm, as it should be | yes |
| back | A rear view: eye hidden, the pack fills the back, heels and hands from behind, a new pose. The red arm stays on the left of the picture; from behind it is on the right | yes |
| from above | The top of the box, the body smaller toward the feet | yes |
| from below | Worm's-eye: the feet large in front, the underside of the body | yes |
| close up | Head and upper body fill the frame | yes |

The same robot in all 9 and in the still. The angle is right in 9 of 9 (was 5 of 9); with back not counted for its
arm colours, 8 of 9, and then the eighth is three quarters right, which is weak. Which arm is which does not hold
in profile left and back. The still (a garden, the reference and the first 3 views) shows the same robot.

Not run: a `prompt` character with no `file` (the reference made in the run, with no "facing the camera" words);
the run's binary was built before the plan said "from the profile left view" (the views code is the same).

Open: the same 9 on a GPU row (the named angles never ran on one); a `prompt` only character; the arm colours in
profile left and back.

## A face from a picture, second real run, 4 Dec 2026: why the window still drifted, and 4 of 4

Cause, from the code and 4 probes: no view and no second reference was in that run (no `views`), and the file went in
as it is (one `-r`). The scene asked for a woman reading, so she looked down at the book in three quarters, with a
small face: the face was hidden, so it could not be clearly her. The rebuilt P0 shows a hidden face, not the
narrower face of 3 Dec. Also, the still's prompt was the scene's words only (the character's words never reached a
still), but putting them first (P1) did not change the shot. What made the shot pass was asking for the face.

Probes, the window scene only, seed 7, the fixture face as `file`, the same row and flags as 3 Dec plus
`--backend cpu`. The 3 Dec brief was not kept, so P0 is a rebuild of its words:

| Probe | Prompt | Seen | Pass |
|---|---|---|---|
| P0 | the scene's words only ("the woman from the reference picture sits by a window at home reading a book") | Hair, brows and the mole on the right side, but she looks down in three quarters, eyes not seen | no, not clearly her |
| P1 | the same-person words first, then the scene | The same pose and framing as P0, the face a little fuller: the order alone does not show the face | no, not clearly her |
| P2 | P1 plus "medium close-up, her face turned toward the camera", the book on her lap | Clearly her: brows, brown eyes, nose, the mole on her right cheek (the left of the picture), the curls; window and book there | yes |
| P3 (control) | the face words of P2, with no same-person words first (the binary before the fix) | Nearly the same picture as P2 and as the run's window still below: clearly her | yes |

Fix: (1) code, the key words first, for the order the 4 Dec lesson asks for; P1 and P3 show no measured effect of
it on this row at this seed, and the run below is with it: a still or first frame with the cast now starts with "The same person as in the reference picture, same face, hair and eyes: <the character's words>." and then the scene (two or more: "The same people as in the
reference pictures, ..."). The clip prompt is not changed. This changes the content key of every still with a
cast, so they are made again once. (2) Brief guidance for an agent: a scene that must show who it is asks for the
face toward the camera and a medium close-up or medium shot; "reading", "looking down" or a wide shot hides the face
on the local row.

Real run r_2c4614 with the fix (binary from commit 8aec8784), brief: `character: {"file": "face.jpg", "prompt": "the
same woman as in the reference picture"}`, `tts: none`, `aspect: 1:1`, `seed: 7`, 4 `still: true` scenes, each with
the face toward the camera; `scriptvox make --brief full.json --local-only --use-system`, `SCRIPTVOX_SD_ARGS="-W 512
-H 512 -t 4 --vae-tiling --backend cpu"`, `nice -n 19`, another image run on the machine. Read by eye, each PNG, then
each face cut out and set beside the reference:

| Scene | Seen | Clearly her |
|---|---|---|
| Window, book on her lap, soft daylight | Brows, brown eyes, nose, the mole on her right cheek, the curls; a new pose, seated, looking at the camera | yes |
| Fruit market, smiling, an orange in her hand, morning sun | The same brows, eyes and nose; the mole in its place; the smile makes the face a little wider | yes |
| Beach at sunset, wind in her hair | Brows, eyes, nose, lips and the mole the same. Frontal and neutral, near the reference's pose, but the light, hair and place are new | yes |
| Cafe at night, a cup of coffee | The same brows, eyes, nose and lips, the mole in its place, the short dark curls; cut out with the eyes on the reference's eye points (no gamma), the face has the same width at the cheeks. Frontal, like the reference, in a new place and light | yes |

4 of 4 clearly her (3 Dec: 2 of 3), one seed. Two of the 4 (window, market) are new poses; beach and cafe are
frontal, near the reference's pose. `make` exit 0, all gates pass, 38 min in all: 585 s, 577 s, 554 s and 572 s for
the stills (load about 11 to 16). The probes: 588 s, 598 s, 654 s and 552 s.

Agent first (4 Dec): the `character` field doc (so `scriptvox schema brief` and the reference skill) tells an agent to
ask for the face toward the camera where the person must be recognised. `plan` gives a warn finding, gate
`character_face`, for a `generate` scene that makes a character when its prompt or `first_frame` has words that likely
hide the face (a fixed list: looking down, looks down, from behind, back to the camera, head bowed, reading, reads,
face hidden, hidden face, silhouette, turned away). The finding names the scene and the fix. It is a word list only:
other words for a hidden face pass, and a word can match inside a longer word.

Not done: a face similarity score (by eye only); a pet; a clip from these stills; a GPU row with the new prompt
order; a `prompt` only character with the new order; a second seed.

## A place or an object (licence backlog row 23, G095, 10 Dec 2026)

- `"kind": "person"` (default), `"place"` or `"object"` on a character. The same mechanism: one reference picture, kept in the store, given to every scene that names it in `who`.
- The reference picture's words: a person keeps `<prompt>, full body, standing, plain grey background` (the words of 2 Dec, so pictures already made stay in the store); a place gets `<prompt>, a wide establishing view of the whole place, no people`; an object gets `<prompt>, the object alone, centred, plain light grey background, even light, no people`. Before this, a place was asked "full body, standing".
- `views`: a place takes none (exit 2, "a place has one picture"); an object takes a number, 1 to 3, with object words ("the same object as in the reference picture, same shape, colours and markings"); an object with angle names is refused (they describe a body).
- The `character_face` warning (a scene's words that hide a face) is only for a person: a place in a "reading" scene gives none (plan run, 10 Dec; the same brief with the place left a person warns).
- Not run: a real picture of a place or an object (the image row is the GPU service, which needs the owner's yes). The views' words have a unit test; the reference picture's words have none.
- From reading ArcReel's asset sheet templates (`lib/prompts/prompt_templates/templates/partials/asset/sheet/`, commit `548133f2`, AGPL-3.0): a scene is one wide establishing picture with nobody in it, a prop one picture on plain light grey, a character three views. Our words are our own.


## G052, pictures sent to video rows (28 Dec 2026)

In a CLI or MCP brief set `generate.model` to a row with `r2v`, select the cast with `who` and omit `image` and `first_frame`.
The first segment gets each selected picture and its views in brief order. Later segments use the preceding last frame.
`plan` checks `max_references` before submission and shows the count and extra fee. The cache key includes the route.
Kling 4.5 takes 9, both Seedance 2.6 rows use a limit of 10 and FLUX Fast takes 8 via `image_urls`.
Muse Video 2 takes 20 and Happy Wan takes 50 via `reference_image_urls`. Other rows keep the first-frame path.
