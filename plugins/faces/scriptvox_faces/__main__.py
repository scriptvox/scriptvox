"""Face swap, one stream, one process (docs/specs/face-swap.md):

    python -m scriptvox_faces --models DIR --face SOURCE --size WxH  < frames > frames
    python -m scriptvox_faces --models DIR --size WxH --detect  < frames > one JSON line of boxes per frame
    python -m scriptvox_faces --models DIR --size WxH --restore [--strength 0.8]  < frames > frames

--restore (docs/specs/face-restore.md): every face in each frame goes through GFPGAN 1.4 at 512 px and back. The last
stderr line is JSON: frames, restored (frames with a restored face), faces, large (faces left as they were because
they are larger than the model's 512 px crop).

Frames are raw bgr24 of WxH on stdin and stdout, the same count. In each frame the largest face takes the identity of
the largest face in SOURCE. A frame with no face passes as it is. The last stderr line is JSON: frames, swapped.
Exit 3: no face in SOURCE.

Own code. The steps follow the published method of the models: YuNet finds a face and 5 points, a similarity
transform puts the points on the ArcFace template, ArcFace gives the identity, inswapper takes the 128 px face and the
identity (through the matrix stored as its last initializer) and gives the new face, which goes back with a soft mask.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import cv2
import numpy as np

# The ArcFace template at 112 px: eye, eye, nose, mouth corner, mouth corner, left to right in the picture.
TEMPLATE = np.array(
    [[38.2946, 51.6963], [73.5318, 51.5014], [56.0252, 71.7366], [41.5493, 92.3655], [70.7299, 92.2041]],
    dtype=np.float32,
)


# The FFHQ 512 px alignment of GFPGAN (the paper's training crop), the 5 points in the same order as TEMPLATE. The
# numbers are data from the published alignment, not code.
FFHQ512 = np.array(
    [[192.98138, 239.94708], [318.90277, 240.1936], [256.63416, 314.01935], [201.26117, 371.41043], [313.08905, 371.15118]],
    dtype=np.float32,
)


def five(row: np.ndarray) -> np.ndarray:
    """The 5 points of one YuNet row in template order: eyes and mouth corners left to right in the picture."""
    pts = row[4:14].reshape(5, 2).astype(np.float32)
    eyes = pts[:2][np.argsort(pts[:2, 0])]
    mouth = pts[3:5][np.argsort(pts[3:5, 0])]
    return np.vstack([eyes, pts[2:3], mouth])


def paste(img: np.ndarray, face: np.ndarray, m: np.ndarray) -> None:
    """Put a square face crop back into img through the inverse of m, with a soft mask: the square less its edge,
    eroded and blurred by the face's size in the frame."""
    size = face.shape[0]
    inv = cv2.invertAffineTransform(m)
    h, w = img.shape[:2]
    back = cv2.warpAffine(face, inv, (w, h), borderValue=0.0)
    edge = max(size // 21, 1)
    mask = np.zeros((size, size), np.float32)
    mask[edge:-edge, edge:-edge] = 1.0
    mask = cv2.warpAffine(mask, inv, (w, h))
    side = max(int(np.sqrt(mask.sum()) / 10), 1)
    mask = cv2.erode(mask, np.ones((side, side), np.uint8))
    k = 2 * side + 1
    mask = cv2.GaussianBlur(mask, (k, k), 0)[..., None]
    img[:] = (back * mask + img * (1.0 - mask)).astype(np.uint8)


class Faces:
    def __init__(self, models: Path):
        import onnx
        import onnxruntime as ort
        from onnx import numpy_helper

        opts = ort.SessionOptions()
        opts.log_severity_level = 3
        cpu = ["CPUExecutionProvider"]
        self.detector = cv2.FaceDetectorYN.create(str(models / "face_detection_yunet_2023mar.onnx"), "", (320, 320), 0.6, 0.3, 50)
        self.arcface = ort.InferenceSession(str(models / "arcface_w600k_r50.onnx"), opts, providers=cpu)
        swapper = models / "inswapper_128.onnx"
        self.swapper = ort.InferenceSession(str(swapper), opts, providers=cpu)
        # ponytail: loads the 555 MB graph a second time only to read the matrix; once per run.
        self.emap = numpy_helper.to_array(onnx.load(str(swapper)).graph.initializer[-1])
        self.swap_in = [i.name for i in self.swapper.get_inputs()]

    def largest(self, img: np.ndarray):
        """The 5 points of the largest face, in template order, or None."""
        h, w = img.shape[:2]
        self.detector.setInputSize((w, h))
        _, found = self.detector.detect(img)
        if found is None or len(found) == 0:
            return None
        return five(max(found, key=lambda r: r[2] * r[3]))

    @staticmethod
    def align(pts: np.ndarray, size: int) -> np.ndarray:
        # inswapper's 128 px template is the 112 px one moved 8 px right (the method's own rule for a size of 128).
        dst = TEMPLATE * (size / 112.0) if size % 112 == 0 else TEMPLATE + np.array([8.0, 0.0], dtype=np.float32)
        m, _ = cv2.estimateAffinePartial2D(pts, dst, method=cv2.LMEDS)
        return m

    def identity(self, img: np.ndarray, pts: np.ndarray) -> np.ndarray:
        crop = cv2.warpAffine(img, self.align(pts, 112), (112, 112), borderValue=0.0)
        blob = cv2.dnn.blobFromImage(crop, 1.0 / 127.5, (112, 112), (127.5, 127.5, 127.5), swapRB=True)
        e = self.arcface.run(None, {self.arcface.get_inputs()[0].name: blob})[0][0]
        latent = (e / np.linalg.norm(e)).reshape(1, -1) @ self.emap
        return (latent / np.linalg.norm(latent)).astype(np.float32)

    def swap(self, img: np.ndarray, latent: np.ndarray) -> bool:
        pts = self.largest(img)
        if pts is None:
            return False
        m = self.align(pts, 128)
        crop = cv2.warpAffine(img, m, (128, 128), borderValue=0.0)
        blob = cv2.dnn.blobFromImage(crop, 1.0 / 255.0, (128, 128), (0.0, 0.0, 0.0), swapRB=True)
        feed = {n: (blob if v == 0 else latent) for v, n in enumerate(self.swap_in)}
        out = self.swapper.run(None, feed)[0][0]
        face = cv2.cvtColor((out.transpose(1, 2, 0).clip(0, 1) * 255).astype(np.uint8), cv2.COLOR_RGB2BGR)
        paste(img, face, m)
        return True


def restore(models: Path, w: int, h: int, strength: float) -> None:
    """`--restore`: GFPGAN 1.4 on every face of each raw bgr24 frame, the frame out with the same size."""
    import onnxruntime as ort

    threads = int(__import__("os").environ.get("SCRIPTVOX_FACES_THREADS", "2"))
    cv2.setNumThreads(threads)
    opts = ort.SessionOptions()
    opts.log_severity_level = 3
    opts.intra_op_num_threads = threads
    opts.inter_op_num_threads = 1
    gfp = ort.InferenceSession(str(models / "gfpgan_1.4.onnx"), opts, providers=["CPUExecutionProvider"])
    feed = gfp.get_inputs()[0].name
    det = cv2.FaceDetectorYN.create(str(models / "face_detection_yunet_2023mar.onnx"), "", (w, h), 0.6, 0.3, 50)
    eyes512 = float(np.linalg.norm(FFHQ512[1] - FFHQ512[0]))
    n = restored = faces = large = 0
    size = w * h * 3
    inp, out = sys.stdin.buffer, sys.stdout.buffer
    while True:
        buf = inp.read(size)
        if len(buf) < size:
            break
        frame = np.frombuffer(buf, np.uint8).reshape(h, w, 3).copy()
        _, found = det.detect(frame)
        did = False
        # ponytail: the 8 largest faces a frame; a crowd shot keeps its small faces as they are.
        for row in sorted([] if found is None else found, key=lambda r: -r[2] * r[3])[:8]:
            pts = five(row)
            # A face larger than the 512 px crop would come back softer than it went in.
            if np.linalg.norm(pts[1] - pts[0]) > eyes512:
                large += 1
                continue
            m, _ = cv2.estimateAffinePartial2D(pts, FFHQ512, method=cv2.LMEDS)
            crop = cv2.warpAffine(frame, m, (512, 512), borderMode=cv2.BORDER_REFLECT101)
            blob = cv2.dnn.blobFromImage(crop, 1.0 / 127.5, (512, 512), (127.5, 127.5, 127.5), swapRB=True)
            o = gfp.run(None, {feed: blob})[0][0]
            face = cv2.cvtColor(((o.transpose(1, 2, 0).clip(-1, 1) + 1) * 127.5).round().astype(np.uint8), cv2.COLOR_RGB2BGR)
            if strength < 1.0:
                face = cv2.addWeighted(face, strength, crop, 1.0 - strength, 0.0)
            paste(frame, face, m)
            faces += 1
            did = True
        restored += did
        out.write(frame.tobytes())
        n += 1
    out.flush()
    print(json.dumps({"frames": n, "restored": restored, "faces": faces, "large": large}), file=sys.stderr)


def detect(models: Path, w: int, h: int) -> None:
    """`--detect`: the face boxes of each raw bgr24 frame on stdin, one JSON line per frame on stdout:
    [[x, y, w, h, score], ...] in pixels of the frame. YuNet only (MIT); the swap models are not loaded."""
    det = cv2.FaceDetectorYN.create(str(models / "face_detection_yunet_2023mar.onnx"), "", (w, h), 0.6, 0.3, 50)
    size = w * h * 3
    inp, out = sys.stdin.buffer, sys.stdout
    while True:
        buf = inp.read(size)
        if len(buf) < size:
            break
        frame = np.frombuffer(buf, np.uint8).reshape(h, w, 3)
        _, found = det.detect(frame)
        boxes = [] if found is None else [[round(float(v), 1) for v in r[:4]] + [round(float(r[14]), 3)] for r in found]
        out.write(json.dumps(boxes) + "\n")
    out.flush()


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--models", required=True, type=Path)
    p.add_argument("--face")
    p.add_argument("--size", required=True)
    p.add_argument("--detect", action="store_true")
    p.add_argument("--restore", action="store_true")
    p.add_argument("--strength", type=float, default=1.0)
    a = p.parse_args()
    w, h = (int(x) for x in a.size.split("x"))
    if a.detect:
        return detect(a.models, w, h)
    if a.restore:
        return restore(a.models, w, h, min(max(a.strength, 0.0), 1.0))
    if not a.face:
        p.error("--face is needed to swap")

    faces = Faces(a.models)
    src = cv2.imread(a.face, cv2.IMREAD_COLOR)
    pts = None if src is None else faces.largest(src)
    if pts is None:
        print(json.dumps({"error": "no face in the source picture"}), file=sys.stderr)
        sys.exit(3)
    latent = faces.identity(src, pts)

    n = swapped = 0
    size = w * h * 3
    inp, out = sys.stdin.buffer, sys.stdout.buffer
    while True:
        buf = inp.read(size)
        if len(buf) < size:
            break
        frame = np.frombuffer(buf, np.uint8).reshape(h, w, 3).copy()
        swapped += faces.swap(frame, latent)
        out.write(frame.tobytes())
        n += 1
    out.flush()
    print(json.dumps({"frames": n, "swapped": swapped}), file=sys.stderr)


if __name__ == "__main__":
    main()
