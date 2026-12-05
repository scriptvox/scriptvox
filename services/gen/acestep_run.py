"""acestep_run.py <job.json>: one song through the ACE-Step 1.5 handler (MIT, github.com/ace-step/ACE-Step-1.5), in
its own process. One process per take, so one adapter per process (the handler's unload does not give the base
weights back). The engine `acestep-sft/music` calls it; a GPU Job can call it directly with the same job file.

job.json: {"caption", "lyrics", "duration", "out", "tmp", optional "guide" (audio path), "strength", "bpm", "seed",
"lang", "adapter" (a PEFT folder), "config" (checkpoint name, default acestep-v15-xl-sft)}.
Env: ACESTEP_ROOT (the ACE-Step-1.5 checkout), ACESTEP_PROJECT (the folder with checkpoints/).
"""

import json
import os
import shutil
import sys


def params(job: dict) -> dict:
    """The handler's GenerationParams for a job: SFT settings (40 steps, guidance 5), cover when there is a guide."""
    p = {
        "thinking": False,
        "vocal_language": job.get("lang", "ar"),
        "duration": float(job["duration"]),
        "caption": job["caption"],
        "lyrics": job.get("lyrics", ""),
        "seed": int(job.get("seed", 11)),
        "inference_steps": 40,
        "guidance_scale": 5.0,
        "task_type": "text2music",
    }
    if job.get("bpm"):
        p["bpm"] = int(job["bpm"])
    if job.get("guide"):
        p.update(task_type="cover", src_audio=job["guide"], audio_cover_strength=float(job.get("strength", 0.5)))
    return p


def main(path: str) -> None:
    with open(path) as f:
        job = json.load(f)
    sys.path.insert(0, os.environ.get("ACESTEP_ROOT", "/data/acestep-train/ACE-Step-1.5"))
    from acestep.handler import AceStepHandler
    from acestep.inference import GenerationConfig, GenerationParams, generate_music

    h = AceStepHandler()
    msg, ok = h.initialize_service(
        project_root=os.environ.get("ACESTEP_PROJECT", "/data/acestep-train"),
        config_path=job.get("config", "acestep-v15-xl-sft"),
        device="cuda",
        use_mlx_dit=False,
    )
    if not ok:
        raise SystemExit(f"init failed: {str(msg)[:300]}")
    if job.get("adapter"):
        print("lora", h.load_lora(job["adapter"]), flush=True)
    p = params(job)
    cfg = GenerationConfig(batch_size=1, audio_format="wav", use_random_seed=False, seeds=[p["seed"]])
    r = generate_music(h, None, params=GenerationParams(**p), config=cfg, save_dir=job["tmp"])
    if not (r.success and r.audios):
        raise SystemExit(f"generation failed: {r.status_message}")
    shutil.move(r.audios[0]["path"], job["out"])
    print("ok", job["out"], flush=True)


if __name__ == "__main__":
    if sys.argv[1:] == ["selftest"]:
        a = params({"caption": "c", "duration": 30})
        b = params({"caption": "c", "duration": 30, "guide": "/g.wav", "strength": 0.4, "bpm": 96, "seed": 7})
        assert a["task_type"] == "text2music" and "src_audio" not in a and a["inference_steps"] == 40
        assert b["task_type"] == "cover" and b["audio_cover_strength"] == 0.4 and b["bpm"] == 96 and b["seed"] == 7
        print("selftest ok")
    else:
        main(sys.argv[1])
