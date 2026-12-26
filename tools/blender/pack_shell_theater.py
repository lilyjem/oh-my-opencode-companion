"""Pack Cycles Holdout shell theater frames into animations/office/shell/.

Writes:
  - animations/office/shell/lead_sip.png (5x1 RGBA)
  - animations/office/shell/roomba.png (24-frame shelf atlas)
  - animations/office/shell/prop_coffee.png
  - animations/office/shell/prop_pizza.png
  - animations/office/shell/overtime_moon.png
  - animations/office/shell/meta.json
  - artifacts/blender-work/shell/shell_preview.png (+ _360x288.png)
  - artifacts/blender-work/shell/mira_sip_strip.png
"""
import json
import os
import sys
import time
import numpy as np
from PIL import Image, ImageDraw

TOOLS = os.path.dirname(os.path.abspath(__file__))
if TOOLS not in sys.path:
    sys.path.insert(0, TOOLS)
import refined_spec as spec  # noqa: E402

REPO = os.path.dirname(os.path.dirname(TOOLS))
WORK = os.path.join(REPO, "artifacts", "blender-work", "shell")
_LEGACY_RAW = os.path.join(REPO, "artifacts", "office-refined-tools", ".work", "shell", "raw")
RAW = os.path.join(WORK, "raw")
if not os.path.exists(os.path.join(RAW, "render_manifest.json")) and os.path.exists(
    os.path.join(_LEGACY_RAW, "render_manifest.json")
):
    RAW = _LEGACY_RAW
OUT = os.path.join(REPO, "animations", "office", "shell")
OFFICE_DIR = os.path.join(REPO, "animations", "office")
CROP_PAD = 4
NOISE_ALPHA_FLOOR = 2
SHELF_PAD = 6


def normalize_rgba(path, crop):
    x0, y0, x1, y1 = crop
    bw, bh = x1 - x0, y1 - y0
    raw = np.asarray(Image.open(path).convert("RGBA")).copy()
    rh, rw = raw.shape[:2]
    assert abs(rh - bh) <= 2 and abs(rw - bw) <= 2, f"shape mismatch {path} {raw.shape} vs {(bh, bw)}"
    if rh != bh or rw != bw:
        arr = np.zeros((bh, bw, 4), dtype=np.uint8)
        arr[:min(rh, bh), :min(rw, bw)] = raw[:min(rh, bh), :min(rw, bw)]
    else:
        arr = raw
    arr[arr[..., 3] <= NOISE_ALPHA_FLOOR, 3] = 0
    return arr


def tight_crop_single(arr, crop, canvas, pad=CROP_PAD):
    W, H = canvas
    x0, y0, x1, y1 = crop
    bh, bw = arr.shape[:2]
    ys, xs = np.nonzero(arr[..., 3] > 0)
    assert len(xs) > 0, "empty frame!"
    tx0 = max(0, int(xs.min()) - pad)
    ty0 = max(0, int(ys.min()) - pad)
    tx1 = min(bw, int(xs.max()) + 1 + pad)
    ty1 = min(bh, int(ys.max()) + 1 + pad)
    dx = max(0, x0 + tx0)
    dy = max(0, y0 + ty0)
    dw = min(W - dx, tx1 - tx0)
    dh = min(H - dy, ty1 - ty0)
    return arr[ty0:ty0 + dh, tx0:tx0 + dw], [int(dx), int(dy), int(dw), int(dh)]


def pack_strip(files, crop, canvas, out_path):
    W, H = canvas
    x0, y0, x1, y1 = crop
    bw, bh = x1 - x0, y1 - y0
    frames = [normalize_rgba(os.path.join(RAW, fn), crop) for fn in files]
    ux0, uy0, ux1, uy1 = bw, bh, 0, 0
    for arr in frames:
        ys, xs = np.nonzero(arr[..., 3] > 0)
        if len(xs) > 0:
            ux0 = min(ux0, int(xs.min()))
            uy0 = min(uy0, int(ys.min()))
            ux1 = max(ux1, int(xs.max()) + 1)
            uy1 = max(uy1, int(ys.max()) + 1)
    assert ux1 > ux0 and uy1 > uy0, f"empty strip {out_path}"
    tx0 = max(0, ux0 - CROP_PAD)
    ty0 = max(0, uy0 - CROP_PAD)
    tx1 = min(bw, ux1 + CROP_PAD)
    ty1 = min(bh, uy1 + CROP_PAD)
    dx = max(0, x0 + tx0)
    dy = max(0, y0 + ty0)
    dw = min(W - dx, tx1 - tx0)
    dh = min(H - dy, ty1 - ty0)
    sheet = Image.new("RGBA", (len(frames) * dw, dh), (0, 0, 0, 0))
    for i, arr in enumerate(frames):
        sheet.paste(Image.fromarray(arr[ty0:ty0 + dh, tx0:tx0 + dw], "RGBA"), (i * dw, 0))
    sheet.save(out_path, optimize=True)
    return sheet, [int(dx), int(dy), int(dw), int(dh)]


def shelf_pack(items, limit=1024):
    order = sorted(enumerate(items), key=lambda it: (-it[1]["rgba"].shape[0], -it[1]["rgba"].shape[1], it[0]))
    atlas = np.zeros((limit, limit, 4), dtype=np.uint8)
    placed = [None] * len(items)
    x = y = shelf_h = used_w = used_h = 0
    for idx, sp in order:
        h, w = sp["rgba"].shape[:2]
        assert w <= limit and h <= limit
        if x + w > limit:
            x = 0
            y += shelf_h + SHELF_PAD
            shelf_h = 0
        assert y + h <= limit, f"roomba atlas overflow {limit}x{limit}"
        atlas[y:y + h, x:x + w] = sp["rgba"]
        placed[idx] = [int(x), int(y), int(w), int(h)]
        used_w = max(used_w, x + w)
        used_h = max(used_h, y + h)
        x += w + SHELF_PAD
        shelf_h = max(shelf_h, h)
    aw = max(4, ((used_w + 3) // 4) * 4)
    ah = max(4, ((used_h + 3) // 4) * 4)
    return Image.fromarray(atlas[:ah, :aw], "RGBA"), placed


def main():
    t0 = time.time()
    os.makedirs(OUT, exist_ok=True)
    manifest = json.load(open(os.path.join(RAW, "render_manifest.json")))
    canvas = manifest["canvas"]
    W, H = canvas

    # 1. Lead sip
    lead_sheet, lead_dst = pack_strip(
        manifest["lead_sip"]["files"], manifest["lead_sip"]["box"], canvas, os.path.join(OUT, "lead_sip.png")
    )
    print(f"packed lead_sip.png dst={lead_dst} sheet={lead_sheet.size} ({os.path.getsize(os.path.join(OUT, 'lead_sip.png'))//1024}KB)")

    # 2. Roomba atlas (24 frames)
    roomba_items = []
    for rec in manifest["roomba"]:
        arr = normalize_rgba(os.path.join(RAW, rec["file"]), rec["crop"])
        tight, dst = tight_crop_single(arr, rec["crop"], canvas, pad=3)
        roomba_items.append({"rgba": tight, "dst": dst, "depth": int(rec["depth"])})
    roomba_atlas, roomba_srcs = shelf_pack(roomba_items, limit=1024)
    roomba_path = os.path.join(OUT, "roomba.png")
    roomba_atlas.save(roomba_path, optimize=True)
    roomba_frames = [
        {"src": roomba_srcs[i], "dst": roomba_items[i]["dst"], "depth": roomba_items[i]["depth"]}
        for i in range(len(roomba_items))
    ]
    print(f"packed roomba.png atlas={roomba_atlas.size} ({os.path.getsize(roomba_path)//1024}KB)")

    # 4. Props
    props_meta = {}
    prop_imgs = {}
    for key, out_name in [("coffee", "prop_coffee.png"), ("pizza", "prop_pizza.png"), ("moon", "overtime_moon.png")]:
        rec = manifest["props"][key]
        arr = normalize_rgba(os.path.join(RAW, rec["file"]), rec["crop"])
        tight, dst = tight_crop_single(arr, rec["crop"], canvas, pad=4)
        im = Image.fromarray(tight, "RGBA")
        op = os.path.join(OUT, out_name)
        im.save(op, optimize=True)
        prop_imgs[key] = (im, dst)
        info = {"file": out_name, "dst": dst}
        if key == "coffee":
            info["steam_anchor"] = rec["steam_anchor"]
        props_meta[key] = info
        print(f"packed {out_name:20s} dst={dst} ({os.path.getsize(op)//1024}KB)")
    props_meta["sconces"] = manifest["props"]["sconces"]

    # 5. meta.json
    meta = {
        "version": 1,
        "canvas": canvas,
        "roomba_fps": 8,
        "lead_sip_frame_ms": 220,
        "lead_sip": {"file": "lead_sip.png", "dst": lead_dst, "cols": len(manifest["lead_sip"]["files"])},
        "roomba": {"file": "roomba.png", "frames": roomba_frames},
        "props": props_meta,
    }
    meta_path = os.path.join(OUT, "meta.json")
    with open(meta_path, "w") as fh:
        json.dump(meta, fh, indent=2)

    # 6. Visual inspection previews (idle residents rest calmly)
    os.makedirs(WORK, exist_ok=True)
    base = Image.open(os.path.join(OFFICE_DIR, "office-base.png")).convert("RGBA")
    prev = base.copy()
    prev.alpha_composite(prop_imgs["moon"][0], (prop_imgs["moon"][1][0], prop_imgs["moon"][1][1]))
    rf = roomba_frames[4]
    rtile = roomba_atlas.crop((rf["src"][0], rf["src"][1], rf["src"][0] + rf["src"][2], rf["src"][1] + rf["src"][3]))
    for gap, sk in enumerate(spec.DRAW_ORDER):
        if rf["depth"] == gap:
            prev.alpha_composite(rtile, (rf["dst"][0], rf["dst"][1]))
        if sk == 0:
            dw, dh = lead_dst[2], lead_dst[3]
            tile = lead_sheet.crop((3 * dw, 0, 4 * dw, dh))
            prev.alpha_composite(tile, (lead_dst[0], lead_dst[1]))
            prev.alpha_composite(prop_imgs["coffee"][0], (prop_imgs["coffee"][1][0], prop_imgs["coffee"][1][1]))
            prev.alpha_composite(prop_imgs["pizza"][0], (prop_imgs["pizza"][1][0], prop_imgs["pizza"][1][1]))
    prev_rgb = prev.convert("RGB")
    prev_rgb.save(os.path.join(WORK, "shell_preview.png"), optimize=True)
    prev_rgb.resize((360, 288), Image.LANCZOS).save(os.path.join(WORK, "shell_preview_360x288.png"), optimize=True)

    # 5-frame Mira sip strip zoomed cleanly over CommandDesk
    dw, dh = lead_dst[2], lead_dst[3]
    bx0, by0 = max(0, lead_dst[0] - 24), max(0, lead_dst[1] - 18)
    bx1, by1 = min(W, lead_dst[0] + dw + 24), min(H, lead_dst[1] + dh + 18)
    tw, th = bx1 - bx0, by1 - by0
    strip = Image.new("RGB", (tw * 5 + 16, th + 28), (242, 236, 228))
    dr = ImageDraw.Draw(strip)
    for c in range(5):
        fr = base.copy()
        tile = lead_sheet.crop((c * dw, 0, (c + 1) * dw, dh))
        fr.alpha_composite(tile, (lead_dst[0], lead_dst[1]))
        fr.alpha_composite(prop_imgs["coffee"][0], (prop_imgs["coffee"][1][0], prop_imgs["coffee"][1][1]))
        fr.alpha_composite(prop_imgs["pizza"][0], (prop_imgs["pizza"][1][0], prop_imgs["pizza"][1][1]))
        strip.paste(fr.convert("RGB").crop((bx0, by0, bx1, by1)), (c * (tw + 4), 24))
        dr.text((c * (tw + 4) + 8, 6), f"sip c{c}", fill=(55, 42, 36))
    strip.save(os.path.join(WORK, "mira_sip_strip.png"), optimize=True)

    total = sum(os.path.getsize(os.path.join(OUT, f)) for f in os.listdir(OUT))
    print(f"SHELL PACK DONE in {time.time()-t0:.1f}s | animations/office/shell = {total/1024:.0f} KB ({total/1024/1024:.2f} MB)")


if __name__ == "__main__":
    main()
