//! `scriptvox edit-image` (docs/specs/edit-image.md) with a stub `sd-cli` that paints the whole picture blue: the flags
//! passed, the size kept, and with a mask only the white part changed. The real model runs are in the spec.
mod common;
use common::*;
use serde_json::Value;

#[cfg(unix)]
#[test]
fn edit_image_passes_the_picture_and_keeps_the_rest_outside_the_mask() {
    use scriptvox::provision as p;
    use std::os::unix::fs::PermissionsExt;
    let Some(ff) = ffmpeg_only() else {
        eprintln!("SKIPPED: no SCRIPTVOX_FFMPEG");
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let data = dir.join("data");
    std::env::set_var("SCRIPTVOX_DATA", &data);
    let args_to = dir.join("args.txt");
    let run = |args: &[&str]| -> (i32, Value) {
        let o = common::bin()
            .current_dir(dir)
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("SCRIPTVOX_DATA", &data)
            .env("SCRIPTVOX_CONFIG", dir.join("cfg"))
            .env("ARGS_TO", &args_to)
            .env_remove("SCRIPTVOX_SD_ARGS")
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice(&o.stdout).unwrap(),
        )
    };
    ffmpeg(
        &ff,
        dir,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=96x64",
            "-frames:v",
            "1",
            "pic.png",
        ],
    );
    // White on the left half: the part to change.
    ffmpeg(
        &ff,
        dir,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=96x64",
            "-vf",
            "drawbox=x=0:y=0:w=48:h=64:color=white:t=fill",
            "-frames:v",
            "1",
            "mask.png",
        ],
    );

    let (code, v) = run(&["edit-image", "pic.png", "--prompt", "make it blue"]);
    assert_eq!(code, 10, "not installed: {v}");
    assert!(v.to_string().contains("setup image-local"), "{v}");
    let (code, _) = run(&["edit-image", "pic.png", "--prompt", "x", "--out", "a.jpg"]);
    assert_eq!(code, 2);
    let (code, _) = run(&["edit-image", "pic.png", "--prompt", "x", "--out", "pic.png"]);
    assert_eq!(code, 2);

    if p::pin("sd-cli").is_none() {
        return;
    }
    let stub = "#!/bin/sh\nwhile [ $# -gt 0 ]; do case \"$1\" in -o) o=$2;; -W) w=$2;; -H) h=$2;; esac; a=\"$a $1\"; shift; done\necho \"$a\" > \"$ARGS_TO\"\n\"$SCRIPTVOX_FFMPEG\" -v error -y -f lavfi -i color=c=blue:s=${w}x${h} -frames:v 1 \"$o\"\n";
    for n in p::IMAGE_PINS {
        let pin = p::pin(n).unwrap();
        let f = p::tool_dir(&pin).join(&pin.bins[0]);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, stub).unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    let (code, v) = run(&[
        "edit-image",
        "pic.png",
        "--prompt",
        "make it blue",
        "--seed",
        "7",
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["mode"], "edit");
    assert_eq!(v["output_size"], serde_json::json!([96, 64]), "{v}");
    assert_eq!(v["findings"][0]["gate"], "edit_scope", "{v}");
    let args = std::fs::read_to_string(&args_to).unwrap();
    for want in [
        "-r pic.png",
        "-W 96 -H 64",
        "-s 7",
        "--steps 4",
        "-p make it blue",
    ] {
        assert!(args.contains(want), "{want}: {args}");
    }
    assert!(!args.contains("--mask"), "{args}");
    let out = v["artifacts"]["image"].as_str().unwrap();
    assert!(out.ends_with("scriptvox-out/pic-edit.png"), "{v}");

    // A new camera angle: the angle words first, the user's words last, the picture as the reference.
    std::fs::remove_file(&args_to).unwrap();
    let (code, v) = run(&["--plan", "edit-image", "pic.png", "--angle", "low_angle"]);
    assert_eq!(code, 0, "{v}");
    assert!(v.to_string().contains("pic-low_angle.png"), "{v}");
    assert!(!args_to.exists(), "--plan ran the model");
    let (code, v) = run(&[
        "edit-image",
        "pic.png",
        "--angle",
        "low_angle",
        "--prompt",
        "a red room",
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["mode"], "angle");
    assert_eq!(v["angle"], "low_angle");
    assert_eq!(v["findings"][0]["gate"], "angle", "{v}");
    // The fix tells the agent to name the colours (low_angle turned a wood table red without them, real run 4 Dec).
    assert!(
        v["findings"][0]["fix"]
            .as_str()
            .unwrap()
            .contains("colours and materials"),
        "{v}"
    );
    assert!(v["artifacts"]["image"]
        .as_str()
        .unwrap()
        .ends_with("scriptvox-out/pic-low_angle.png"));
    let args = std::fs::read_to_string(&args_to).unwrap();
    assert!(
        args.contains("-p Low angle view") && args.contains("layout. a red room -W"),
        "{args}"
    );
    assert!(args.contains("-r pic.png"), "{args}");
    for bad in [
        &["edit-image", "pic.png"][..],
        &["edit-image", "pic.png", "--angle", "behind"],
        &[
            "edit-image",
            "pic.png",
            "--angle",
            "wide",
            "--mask",
            "mask.png",
        ],
        &["--plan", "edit-image", "pic.png"],
        &[
            "--plan",
            "edit-image",
            "pic.png",
            "--angle",
            "wide",
            "--mask",
            "mask.png",
        ],
    ] {
        let (code, v) = run(bad);
        assert_eq!(code, 2, "{bad:?}: {v}");
    }

    let (code, v) = run(&[
        "edit-image",
        "pic.png",
        "--prompt",
        "blue left",
        "--mask",
        "mask.png",
        "--out",
        "m.png",
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["mode"], "inpaint");
    assert_eq!(v["output_size"], serde_json::json!([96, 64]), "{v}");
    // The model gets the crop around the mask (here the whole small picture) as its reference, not the mask.
    let args = std::fs::read_to_string(&args_to).unwrap();
    assert!(
        args.contains("m.part.crop.png") && args.contains("-W 96 -H 64"),
        "{args}"
    );
    assert!(!args.contains("--mask") && !args.contains(" -i "), "{args}");
    assert!(!dir.join("m.part.crop.png").exists());
    let px = frame(&ff, &dir.join("m.png"), 0.0, (96, 64));
    let (left, right) = (px[32 * 96 + 8], px[32 * 96 + 88]);
    assert!(
        left[2] > 200 && left[0] < 50,
        "inside the mask: the model's blue (all another colour, so no tone match) {left:?}"
    );
    assert!(
        right[0] > 200 && right[2] < 50,
        "outside the mask: the original red {right:?}"
    );
    assert!(!dir.join("m.part.png").exists() && !dir.join("m.part.merge.png").exists());

    ffmpeg(
        &ff,
        dir,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=96x64",
            "-frames:v",
            "1",
            "black.png",
        ],
    );
    let (code, v) = run(&[
        "edit-image",
        "pic.png",
        "--prompt",
        "x",
        "--mask",
        "black.png",
        "--out",
        "n.png",
    ]);
    assert_eq!(code, 2, "a mask with no white: {v}");

    // from_left and from_right are a depth turn: with no depth part, exit 10 that names it; the plan names the steps.
    let (code, v) = run(&["edit-image", "pic.png", "--angle", "from_left"]);
    assert_eq!(code, 10, "{v}");
    assert!(v.to_string().contains("setup depth"), "{v}");
    let (code, v) = run(&["--plan", "edit-image", "pic.png", "--angle", "from_left"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["plan"]["ready"], false, "{v}");
    assert!(v["steps"][0].as_str().unwrap().starts_with("depth"), "{v}");
    assert!(
        v["next"][0].as_str().unwrap().contains("setup depth"),
        "{v}"
    );
    // A stub depth part: the turn is the picture itself, the gap the left half (the mask above). It asks 40 degrees and
    // reaches 20 (the gaps stopped it), as the plugin says in its JSON.
    let plugin = data
        .join("plugins/depth")
        .join(scriptvox::depth::dir().file_name().unwrap());
    std::fs::create_dir_all(plugin.join("models")).unwrap();
    std::fs::write(plugin.join(".scriptvox-ready"), b"").unwrap();
    let bin = p::pin(scriptvox::depth::PINS[0]).unwrap().bins[0].clone();
    std::fs::write(plugin.join("models").join(bin), b"stub").unwrap();
    let uv = dir.join("stub-uv");
    std::fs::write(&uv, format!("#!/bin/sh\nwhile [ $# -gt 0 ]; do case \"$1\" in --image) i=$2;; --out) o=$2;; --turn) t=$2;; esac; shift; done\nmkdir -p \"$o\"; cp \"$i\" \"$o/t.png\"; cp {} \"$o/m.png\"\necho \"{{\\\"turn\\\": \\\"$o/t.png\\\", \\\"mask\\\": \\\"$o/m.png\\\", \\\"holes\\\": 0.5, \\\"parallax\\\": 0.12, \\\"degrees\\\": 20, \\\"asked\\\": $t}}\"\n", dir.join("mask.png").display())).unwrap();
    std::fs::set_permissions(&uv, std::fs::Permissions::from_mode(0o755)).unwrap();
    let o = common::bin()
        .current_dir(dir)
        .env("SCRIPTVOX_FFMPEG", &ff)
        .env("SCRIPTVOX_DATA", &data)
        .env("SCRIPTVOX_CONFIG", dir.join("cfg"))
        .env("SCRIPTVOX_UV", &uv)
        .env("ARGS_TO", &args_to)
        .env_remove("SCRIPTVOX_SD_ARGS")
        .args([
            "--json",
            "edit-image",
            "pic.png",
            "--angle",
            "from_left",
            "--prompt",
            "a red wall",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    assert_eq!(v["method"], "depth_turn", "{v}");
    assert_eq!(v["turn"]["degrees"], 20.0, "{v}");
    assert_eq!(v["turn"]["asked"], 40.0, "{v}");
    assert_eq!(v["turn"]["parallax"], 0.12, "{v}");
    assert_eq!(v["findings"][0]["status"], "warn", "{v}");
    assert!(
        v["findings"][0]["detail"]
            .as_str()
            .unwrap()
            .contains("small turn"),
        "{v}"
    );
    let args = std::fs::read_to_string(&args_to).unwrap();
    assert!(
        args.contains("-p The same scene") && args.contains("a red wall"),
        "{args}"
    );
    assert!(
        !args.contains("quarter circle"),
        "the fill does not get the angle words: {args}"
    );
    let px = frame(
        &ff,
        &dir.join("scriptvox-out/pic-from_left.png"),
        0.0,
        (96, 64),
    );
    assert!(
        px[32 * 96 + 8][2] > 200 && px[32 * 96 + 88][0] > 200,
        "the gap filled, the rest kept"
    );
    assert!(!dir.join("scriptvox-out/pic-from_left.part.turn").exists());
}
