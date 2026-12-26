"""Compose Step 2 calibration zoom & Holdout A/B sheets using system python3 (PIL/numpy)."""
import json
import os
import numpy as np
from PIL import Image, ImageDraw, ImageFont

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), ".work", "cal")


def main():
    meta = json.load(open(os.path.join(OUT, "cal_meta.json")))
    box_a = tuple(meta["box_a"])
    box_b = tuple(meta["box_b"])
    full = Image.open(os.path.join(OUT, "cal_full.png")).convert("RGB")
    base_rgba = Image.open(os.path.join(OUT, "cal_base.png")).convert("RGBA")
    base = base_rgba.convert("RGB")

    # 1. Zoom contact sheet
    crops = [
        ("Mira + CommandDesk (ORCHESTRATOR)", (720, 120, 1240, 520)),
        ("Hall Left (Observer/Council/Oracle)", (440, 260, 920, 680)),
        ("Hall Right (Designer/Explorer/Fixer)", (760, 400, 1280, 800)),
        ("Sunroom Front (ACP 1 & ACP 2)", (200, 560, 980, 1040)),
        ("Sunroom Back (ACP 3 & ACP 4)", (340, 440, 1000, 900)),
        ("Base Empty Room (Dim Screens)", (220, 180, 1260, 980)),
    ]
    tw, th = 560, 420
    cols, rows, pad, hdr = 3, 2, 16, 32
    sheet = Image.new("RGB", (cols * (tw + pad) + pad, rows * (th + hdr + pad) + pad), (42, 38, 36))
    dr = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 18)
    except Exception:
        font = ImageFont.load_default()
    for i, (label, box) in enumerate(crops):
        src = base if "Base Empty" in label else full
        c = src.crop(box)
        sc = min(tw / c.width, th / c.height)
        nw, nh = int(c.width * sc), int(c.height * sc)
        c = c.resize((nw, nh), Image.LANCZOS)
        x = pad + (i % cols) * (tw + pad)
        y = pad + (i // cols) * (th + hdr + pad)
        dr.text((x + 4, y + 6), label, fill=(245, 232, 212), font=font)
        sheet.paste(c, (x + (tw - nw) // 2, y + hdr + (th - nh) // 2))
    sheet.save(os.path.join(OUT, "cal_zooms.png"))

    # 2. Method A vs Method B A/B comparison
    pa = Image.open(os.path.join(OUT, "cal_methodA.png")).convert("RGBA")
    pb = Image.open(os.path.join(OUT, "cal_methodB.png")).convert("RGBA")
    ca = base_rgba.copy(); ca.alpha_composite(pa, (box_a[0], box_a[1])); ca_rgb = ca.convert("RGB")
    cb = base_rgba.copy(); cb.alpha_composite(pb, (box_b[0], box_b[1])); cb_rgb = cb.convert("RGB")
    ux0 = max(0, min(box_a[0], box_b[0]) - 20)
    uy0 = max(0, min(box_a[1], box_b[1]) - 20)
    ux1 = min(1500, max(box_a[2], box_b[2]) + 20)
    uy1 = min(1200, max(box_a[3], box_b[3]) + 20)
    ubox = (ux0, uy0, ux1, uy1)
    fa = np.asarray(full.crop(ubox), dtype=np.int16)
    aa = np.asarray(ca_rgb.crop(ubox), dtype=np.int16)
    bb = np.asarray(cb_rgb.crop(ubox), dtype=np.int16)
    da = np.abs(fa - aa).mean()
    db = np.abs(fa - bb).mean()
    print(f"[AB] mean_abs_err vs full: MethodA(Holdout)={da:.2f} MethodB(Holdout+ShadowCatcher)={db:.2f}")

    def on_checker(im):
        w, h = im.size
        ck = np.zeros((h, w, 3), dtype=np.uint8)
        yy, xx = np.indices((h, w))
        m = ((yy // 10 + xx // 10) % 2) == 0
        ck[m] = (90, 90, 96); ck[~m] = (62, 62, 68)
        bg = Image.fromarray(ck, "RGB").convert("RGBA")
        bg.alpha_composite(im)
        return bg.convert("RGB")

    panels = [
        ("Direct Full Render", full.crop(ubox)),
        (f"Method A Holdout (err={da:.2f})", ca_rgb.crop(ubox)),
        (f"Method B +ShadowCatcher (err={db:.2f})", cb_rgb.crop(ubox)),
        ("Method A Alpha (checker)", on_checker(pa)),
        ("Method B Alpha (checker)", on_checker(pb)),
    ]
    tw2, th2, pad2, hdr2 = 340, 340, 12, 30
    out = Image.new("RGB", (len(panels) * (tw2 + pad2) + pad2, th2 + hdr2 + pad2 * 2), (36, 33, 32))
    dr2 = ImageDraw.Draw(out)
    try:
        font2 = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 13)
    except Exception:
        font2 = ImageFont.load_default()
    for i, (lab, im) in enumerate(panels):
        sc = min(tw2 / im.width, th2 / im.height)
        nw, nh = int(im.width * sc), int(im.height * sc)
        im_r = im.resize((nw, nh), Image.LANCZOS)
        x = pad2 + i * (tw2 + pad2)
        dr2.text((x + 4, pad2 + 6), lab, fill=(245, 232, 212), font=font2)
        out.paste(im_r, (x + (tw2 - nw) // 2, pad2 + hdr2 + (th2 - nh) // 2))
    out.save(os.path.join(OUT, "cal_ab.png"))
    print(f"Saved cal_zooms.png and cal_ab.png in {OUT}")


if __name__ == "__main__":
    main()
