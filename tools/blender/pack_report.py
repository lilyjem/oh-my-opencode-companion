"""Step 4: Shelf-pack the 618 Cycles Holdout report frames into 2048x2048 RGBA atlas pages.

Writes:
  - animations/office/report/page_000.png (, page_001.png, ...)
  - animations/office/report/frames.json (version=1, canvas=[1500,1200], fps=12, lead_seat=0)
  - artifacts/office-refined-tools/.work/report/report_contact.png (composited visual strip)
"""
import json
import os
import sys
import time
import numpy as np
from PIL import Image, ImageDraw, ImageFont

TOOLS = os.path.dirname(os.path.abspath(__file__))
if TOOLS not in sys.path:
    sys.path.insert(0, TOOLS)
import refined_spec as spec  # noqa: E402

REPO = os.path.dirname(os.path.dirname(TOOLS))
WORK = os.path.join(os.path.dirname(os.path.dirname(TOOLS)), "artifacts", "blender-work", "report")
RAW = os.path.join(WORK, "raw")
OUT = os.path.join(REPO, "animations", "office", "report")
OFFICE_DIR = os.path.join(REPO, "animations", "office")
ALPHA_PAD = 2
SHELF_PAD = 4
NOISE_ALPHA_FLOOR = 2


def tight_crop(rgba):
    arr = rgba.copy()
    arr[arr[..., 3] <= NOISE_ALPHA_FLOOR, 3] = 0
    ys, xs = np.nonzero(arr[..., 3] > 0)
    assert len(xs) > 0, "empty report frame!"
    y0 = max(0, int(ys.min()) - ALPHA_PAD)
    y1 = min(arr.shape[0], int(ys.max()) + 1 + ALPHA_PAD)
    x0 = max(0, int(xs.min()) - ALPHA_PAD)
    x1 = min(arr.shape[1], int(xs.max()) + 1 + ALPHA_PAD)
    return arr[y0:y1, x0:x1], (x0, y0, x1 - x0, y1 - y0)


def pack_sprites(sprites, limit=spec.PAGE_LIMIT):
    order = sorted(sprites, key=lambda s: (-s["rgba"].shape[0], -s["rgba"].shape[1], s["id"]))
    pages = []
    placed = {}

    def new_page():
        return {"img": np.zeros((limit, limit, 4), dtype=np.uint8), "used_w": 0, "used_h": 0}

    page = new_page()
    x = y = shelf_h = 0
    for sp in order:
        img = sp["rgba"]
        h, w = img.shape[:2]
        assert w <= limit and h <= limit, f"sprite too large: {sp['id']} {w}x{h}"
        if x + w > limit:
            x = 0
            y += shelf_h + SHELF_PAD
            shelf_h = 0
        if y + h > limit:
            pages.append(page)
            page = new_page()
            x = y = shelf_h = 0
        idx = len(pages)
        page["img"][y:y + h, x:x + w] = img
        placed[sp["id"]] = (idx, [int(x), int(y), int(w), int(h)])
        page["used_w"] = max(page["used_w"], x + w)
        page["used_h"] = max(page["used_h"], y + h)
        x += w + SHELF_PAD
        shelf_h = max(shelf_h, h)
    pages.append(page)
    return pages, placed


def main():
    t0 = time.time()
    manifest = json.load(open(os.path.join(RAW, "render_manifest.json")))
    W, H = manifest["canvas"]
    assert (W, H) == spec.CANVAS, f"unexpected canvas {W}x{H}"

    sprites = []

    def add(rec, sid):
        rgba = np.asarray(Image.open(os.path.join(RAW, rec["file"])).convert("RGBA"))
        x0, y0, x1, y1 = rec["crop"]
        rh, rw = rgba.shape[:2]
        assert abs(rh - (y1 - y0)) <= 2 and abs(rw - (x1 - x0)) <= 2, f"shape mismatch {sid} {rgba.shape} vs {rec['crop']}"
        tight, (tx, ty, tw, th) = tight_crop(rgba)
        dx = max(0, x0 + tx)
        dy = max(0, y0 + ty)
        dw = min(W - dx, tw)
        dh = min(H - dy, th)
        sprites.append({
            "id": sid,
            "rgba": tight[:dh, :dw],
            "dst": [int(dx), int(dy), int(dw), int(dh)],
            "depth": int(rec["depth"]),
        })

    for sk in spec.REPORT_SEATS:
        fr = manifest["seats"][str(sk)]
        assert len(fr) == spec.TRIP_FRAMES, f"seat {sk} count {len(fr)}"
        for f, rec in enumerate(fr):
            add(rec, f"seat{sk}:f{f}")
    assert len(manifest["lead"]) == spec.LEAD_FRAMES
    for f, rec in enumerate(manifest["lead"]):
        add(rec, f"lead:f{f}")

    pages, placed = pack_sprites(sprites)
    os.makedirs(OUT, exist_ok=True)
    for fn in os.listdir(OUT):
        if fn.startswith("page_") and fn.endswith(".png"):
            os.remove(os.path.join(OUT, fn))

    page_names = []
    page_sizes = []
    page_bytes = 0
    for i, pg in enumerate(pages):
        w = max(4, ((pg["used_w"] + 3) // 4) * 4)
        h = max(4, ((pg["used_h"] + 3) // 4) * 4)
        name = f"page_{i:03d}.png"
        out_p = os.path.join(OUT, name)
        Image.fromarray(pg["img"][:h, :w], "RGBA").save(out_p, optimize=True)
        page_names.append(name)
        page_sizes.append([w, h])
        page_bytes += os.path.getsize(out_p)
        print(f"wrote {name} {w}x{h} ({os.path.getsize(out_p)//1024}KB)")

    by_id = {s["id"]: s for s in sprites}
    frames_json = {
        "version": 1,
        "canvas": [W, H],
        "fps": spec.FPS,
        "lead_seat": spec.LEAD_SEAT,
        "pages": page_names,
        "seats": {},
        "lead": [],
    }
    for sk in spec.REPORT_SEATS:
        arr = []
        for f in range(spec.TRIP_FRAMES):
            sid = f"seat{sk}:f{f}"
            pi, src = placed[sid]
            arr.append({"page": pi, "src": src, "dst": by_id[sid]["dst"], "depth": by_id[sid]["depth"]})
        frames_json["seats"][str(sk)] = arr
    for f in range(spec.LEAD_FRAMES):
        sid = f"lead:f{f}"
        pi, src = placed[sid]
        frames_json["lead"].append({"page": pi, "src": src, "dst": by_id[sid]["dst"], "depth": by_id[sid]["depth"]})

    fj_path = os.path.join(OUT, "frames.json")
    with open(fj_path, "w") as fh:
        json.dump(frames_json, fh, separators=(",", ":"))
        fh.write("\n")

    # Build composited contact sheet verifying rise/walk/handoff/return/sit
    base = Image.open(os.path.join(OFFICE_DIR, "office-base.png")).convert("RGBA")
    page_ims = [Image.open(os.path.join(OUT, n)).convert("RGBA") for n in page_names]
    seated_meta = json.load(open(os.path.join(os.path.dirname(os.path.dirname(TOOLS)), "artifacts", "blender-work", "seated", "metadata.json")))
    seated_sheets = {s["seat"]: (Image.open(os.path.join(OFFICE_DIR, s["file"])).convert("RGBA"), s["draw_rect"]) for s in seated_meta["seats"]}

    sample_seats = [1, 6, 7, 10]  # observer, fixer, acp1, acp4
    sample_frames = [2, 14, 30, 32, 40, 48, 57]
    tw, th, pad, hdr = 260, 210, 8, 26
    sheet = Image.new("RGB", (len(sample_frames) * (tw + pad) + pad, len(sample_seats) * (th + hdr + pad) + pad), (38, 34, 32))
    dr = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 14)
    except Exception:
        font = ImageFont.load_default()
    for ri, sk in enumerate(sample_seats):
        for ci, f in enumerate(sample_frames):
            comp = base.copy()
            rep = frames_json["seats"][str(sk)][f]
            lead_f = frames_json["lead"][f - 24] if 24 <= f < 42 else None
            def draw_rep(gap):
                if lead_f and lead_f["depth"] == gap:
                    sx, sy, sw, sh = lead_f["src"]
                    crop = page_ims[lead_f["page"]].crop((sx, sy, sx + sw, sy + sh))
                    comp.alpha_composite(crop, (lead_f["dst"][0], lead_f["dst"][1]))
                if rep["depth"] == gap:
                    sx, sy, sw, sh = rep["src"]
                    crop = page_ims[rep["page"]].crop((sx, sy, sx + sw, sy + sh))
                    comp.alpha_composite(crop, (rep["dst"][0], rep["dst"][1]))
            for gap, sidx in enumerate(spec.DRAW_ORDER):
                draw_rep(gap)
                if sidx == sk or (sidx == 0 and lead_f is not None):
                    continue
                sh_im, [dx, dy, dw, dh] = seated_sheets[sidx]
                tile = sh_im.crop((2 * dw, 0, 3 * dw, dh))
                comp.alpha_composite(tile, (dx, dy))
            draw_rep(len(spec.DRAW_ORDER))
            # Crop around reporter
            rx, ry, rw, rh = rep["dst"]
            cx0 = max(0, rx - 140); cy0 = max(0, ry - 90)
            cx1 = min(W, rx + rw + 140); cy1 = min(H, ry + rh + 90)
            panel = comp.convert("RGB").crop((cx0, cy0, cx1, cy1)).resize((tw, th), Image.LANCZOS)
            x = pad + ci * (tw + pad)
            y = pad + ri * (th + hdr + pad)
            dr.text((x + 4, y + 4), f"{spec.SEATS[sk]['id']} f{f} (d={rep['depth']})", fill=(245, 232, 212), font=font)
            sheet.paste(panel, (x, y + hdr))
    sheet.save(os.path.join(WORK, "report_contact.png"), optimize=True)
    print(f"REPORT PACK DONE in {time.time()-t0:.1f}s | {len(sprites)} sprites -> {len(pages)} pages {page_sizes} ({page_bytes/1024/1024:.2f} MB)")


if __name__ == "__main__":
    main()
