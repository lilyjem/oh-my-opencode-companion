"""Step 3: Pack rendered Cycles Holdout RGBA frames into animations/office/ runtime sheets.

Writes:
  - animations/office/office-base.png
  - animations/office/sheets/role_<id>.png (5x5 RGBA, smooth AA alpha, 3px transparent pad)
  - animations/office/sheets/visitor_acp<N>.png (5x2 RGBA, smooth AA alpha, 3px transparent pad)
  - artifacts/office-refined-tools/.work/seated/{metadata.json, preview.png, preview_360x288.png, workload_comparison.png}
"""
import json
import os
import shutil
import sys
import time
import numpy as np
from PIL import Image, ImageDraw, ImageFont

TOOLS = os.path.dirname(os.path.abspath(__file__))
if TOOLS not in sys.path:
    sys.path.insert(0, TOOLS)
import refined_spec as spec  # noqa: E402

REPO = os.path.dirname(os.path.dirname(TOOLS))
WORK = os.path.join(os.path.dirname(os.path.dirname(TOOLS)), "artifacts", "blender-work", "seated")
OUT_OFFICE = os.path.join(REPO, "animations", "office")
OUT_SHEETS = os.path.join(OUT_OFFICE, "sheets")
CROP_PAD = 3  # >=2px transparent margin prevents bilinear bleed under TextureOptions::LINEAR
NOISE_ALPHA_FLOOR = 2


def main():
    t0 = time.time()
    manifest = json.load(open(os.path.join(WORK, "render_manifest.json")))
    W, H = manifest["canvas"]
    os.makedirs(OUT_SHEETS, exist_ok=True)

    # Copy base image
    base_src = os.path.join(WORK, "office-base.png")
    base_dst = os.path.join(OUT_OFFICE, "office-base.png")
    shutil.copyfile(base_src, base_dst)
    base_rgb = Image.open(base_dst).convert("RGB")
    assert base_rgb.size == (W, H), f"unexpected base size {base_rgb.size}"

    sheets_meta = []
    sheet_imgs = {}

    for sk in range(len(spec.SEAT_ORDER)):
        info = spec.SEATS[sk]
        sdata = manifest["seats"][str(sk)]
        nrows = sdata["rows"]
        bx0, by0, bx1, by1 = sdata["box"]
        bw, bh = bx1 - bx0, by1 - by0

        # Load frames & compute tight non-empty union bbox across all rows/cells
        loaded = {}
        # Normalize every frame to (bh, bw) in case Blender's border rounded by +-1px
        ux0, uy0, ux1, uy1 = bw, bh, 0, 0
        for rec in sdata["frames"]:
            raw = np.asarray(Image.open(os.path.join(WORK, rec["file"])).convert("RGBA")).copy()
            rh, rw = raw.shape[:2]
            assert abs(rh - bh) <= 2 and abs(rw - bw) <= 2, f"shape mismatch {rec['file']} {raw.shape} vs {(bh, bw)}"
            if rh != bh or rw != bw:
                arr = np.zeros((bh, bw, 4), dtype=np.uint8)
                ch, cw = min(rh, bh), min(rw, bw)
                arr[:ch, :cw] = raw[:ch, :cw]
            else:
                arr = raw
            # Clean near-zero denoiser specks while preserving smooth AA edges
            alpha = arr[..., 3]
            arr[alpha <= NOISE_ALPHA_FLOOR, 3] = 0
            ys, xs = np.nonzero(arr[..., 3] > 0)
            if len(xs) > 0:
                ux0 = min(ux0, int(xs.min()))
                uy0 = min(uy0, int(ys.min()))
                ux1 = max(ux1, int(xs.max()) + 1)
                uy1 = max(uy1, int(ys.max()) + 1)
            loaded[(rec["row"], rec["cell"])] = arr

        assert ux1 > ux0 and uy1 > uy0, f"empty sprite for seat {sk} {info['id']}"

        # Apply transparent padding clamped to canvas bounds
        tx0 = max(0, ux0 - CROP_PAD)
        ty0 = max(0, uy0 - CROP_PAD)
        tx1 = min(bw, ux1 + CROP_PAD)
        ty1 = min(bh, uy1 + CROP_PAD)

        # Ensure full canvas draw_rect stays within [0, W] x [0, H]
        dx = max(0, bx0 + tx0)
        dy = max(0, by0 + ty0)
        dw = min(W - dx, tx1 - tx0)
        dh = min(H - dy, ty1 - ty0)
        draw_rect = [int(dx), int(dy), int(dw), int(dh)]

        # Assemble 5 x nrows RGBA sheet
        sheet = Image.new("RGBA", (spec.SHEET_COLS * dw, nrows * dh), (0, 0, 0, 0))
        for r in range(nrows):
            for c in range(spec.CELL_FRAMES):
                tile = loaded[(r, c)][ty0:ty0 + dh, tx0:tx0 + dw]
                sheet.paste(Image.fromarray(tile, "RGBA"), (c * dw, r * dh))

        fname = f"role_{info['id']}.png" if info["kind"] == "resident" else f"visitor_{info['id']}.png"
        out_path = os.path.join(OUT_SHEETS, fname)
        sheet.save(out_path, optimize=True)
        sheet_imgs[sk] = (sheet, draw_rect)
        sheets_meta.append({
            "seat": sk,
            "id": info["id"],
            "kind": info["kind"],
            "file": f"sheets/{fname}",
            "rows": nrows,
            "draw_rect": draw_rect,
            "sheet_size": [sheet.width, sheet.height],
            "head_anchor": manifest["head_anchors"][str(sk)],
            "bytes": os.path.getsize(out_path),
        })
        print(f"packed {fname:24s} draw_rect={draw_rect} sheet={sheet.width}x{sheet.height} size={os.path.getsize(out_path)//1024}KB")

    # Save metadata.json
    metadata = {
        "canvas": [W, H],
        "draw_order": spec.DRAW_ORDER,
        "head_anchors": [manifest["head_anchors"][str(i)] for i in range(len(spec.SEAT_ORDER))],
        "seats": sheets_meta,
    }
    meta_path = os.path.join(WORK, "metadata.json")
    with open(meta_path, "w") as fh:
        json.dump(metadata, fh, indent=2)

    # Compose mixed preview (1500x1200 + 360x288)
    mixed_rows = {
        0: 0,  # orchestrator: normal work
        1: 0,  # observer: normal work
        2: 2,  # council: 2 tasks
        3: 4,  # oracle: 4+ tasks (sweat!)
        4: 1,  # designer: rest (dim monitor!)
        5: 3,  # explorer: 3 tasks
        6: 4,  # fixer: 4+ tasks (sweat!)
        7: 0,  # acp1: work
        8: 1,  # acp2: rest (dim monitor!)
        9: 0,  # acp3: work
        10: 0, # acp4: work
    }
    canvas = base_rgb.convert("RGBA")
    for sk in spec.DRAW_ORDER:
        sheet, [dx, dy, dw, dh] = sheet_imgs[sk]
        row = mixed_rows[sk]
        col = 2
        tile = sheet.crop((col * dw, row * dh, (col + 1) * dw, (row + 1) * dh))
        canvas.alpha_composite(tile, (dx, dy))
    prev = canvas.convert("RGB")
    prev.save(os.path.join(WORK, "preview.png"), optimize=True)
    prev.resize((360, 288), Image.LANCZOS).save(os.path.join(WORK, "preview_360x288.png"), optimize=True)
    prev.resize((480, 384), Image.LANCZOS).save(os.path.join(WORK, "preview_480x384.png"), optimize=True)

    # Workload escalation comparison (all 7 residents across 5 tiers)
    col_labels = [("Rest (r1)", 1), ("Work (r0)", 0), ("2 Tasks (r2)", 2), ("3 Tasks (r3)", 3), ("4+ Tasks (r4)", 4)]
    tw, th, lw, hh, gap, pad = 280, 230, 140, 64, 8, 14
    cw = pad * 2 + lw + 5 * tw + 4 * gap
    ch = hh + 7 * (th + gap) + pad
    cmp_im = Image.new("RGB", (cw, ch), (240, 232, 222))
    dr = ImageDraw.Draw(cmp_im)
    try:
        fh_font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 18)
        fr_font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 20)
    except Exception:
        fh_font = fr_font = ImageFont.load_default()
    for ci, (lab, _) in enumerate(col_labels):
        dr.text((pad + lw + ci * (tw + gap) + 8, 22), lab, fill=(52, 42, 36), font=fh_font)
    for ri in range(7):
        sheet, [dx, dy, dw, dh] = sheet_imgs[ri]
        ty = hh + ri * (th + gap)
        dr.text((pad + 6, ty + th // 2 - 12), spec.SEATS[ri]["title"], fill=(52, 42, 36), font=fr_font)
        bx0 = max(0, dx - 36); by0 = max(0, dy - 26)
        bx1 = min(W, dx + dw + 36); by1 = min(H, dy + dh + 26)
        bw2, bh2 = bx1 - bx0, by1 - by0
        sc = min(tw / bw2, th / bh2)
        nw, nh = max(1, int(bw2 * sc)), max(1, int(bh2 * sc))
        for ci, (_, row) in enumerate(col_labels):
            c_im = base_rgb.convert("RGBA")
            # Cell 0 shows strong L/R typing lift contrast
            cell_idx = 0 if row in (0, 2, 3, 4) else 2
            tile = sheet.crop((cell_idx * dw, row * dh, (cell_idx + 1) * dw, (row + 1) * dh))
            c_im.alpha_composite(tile, (dx, dy))
            cr = c_im.convert("RGB").crop((bx0, by0, bx1, by1)).resize((nw, nh), Image.LANCZOS)
            tx = pad + lw + ci * (tw + gap)
            dr.rectangle((tx - 1, ty - 1, tx + tw, ty + th), fill=(198, 184, 168))
            cmp_im.paste(cr, (tx + (tw - nw) // 2, ty + (th - nh) // 2))
    cmp_im.save(os.path.join(WORK, "workload_comparison.png"), optimize=True)

    total_bytes = os.path.getsize(base_dst) + sum(s["bytes"] for s in sheets_meta)
    print(f"PACK DONE in {time.time()-t0:.1f}s | base+11 sheets = {total_bytes/1024/1024:.2f} MB")
    print(f"metadata -> {meta_path}")


if __name__ == "__main__":
    main()
