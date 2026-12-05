# Brief `motion_blur` (MILESTONE-RIVALS M5, 2 Dec 2026)

Why: Remotion added real motion blur in November 2026 (v4.0.545; idea only, its licence is custom). A fast pan or a
quick generated shot looks sharper than a camera would show it.

- `"motion_blur": true`: each frame of the picture is blended with the frame before and the frame after it, weights
  1, 2, 1 (FFmpeg `tmix`). A still part of the picture does not change; a moving part smears along its path.
- It goes on after the colour look and before the cards, the captions, the `html` layers, the end card and the logo,
  so text stays sharp. In the plan id only when set: an old brief keeps its id.

Measured, 2 Dec 2026: a 1080x1920 clip with a bar that crosses 1600 px a second, made with and without the field. At
frame 30 the bar with motion blur shows the blended trail of its neighbours, the one without is a plain bar. A slow
camera move over a still page: the two videos differ (PSNR 30 dB) and look alike to the eye, as they should.

Not done: true sub-frame blur (several renders per frame, as Remotion does): it would cost N renders.
