"""Step 2 visual calibration & Holdout A/B checkpoint on Studio-Row-Refined.blend.

Renders:
  1. cal_full.png      (1500x1200, 48 samples, all 11 actors seated & working, monitors BRIGHT)
  2. cal_base.png      (1500x1200, 48 samples, empty room, monitors DIM)
  3. cal_methodA.png   (Observer work + rest using pure is_holdout + blob shadow)
  4. cal_methodB.png   (Observer work + rest using is_shadow_catcher on own desk/floor + is_holdout elsewhere)
  5. cal_zooms.png     (Contact sheet zooming in on nameplates, keyboards+hands, monitors, visitors, legs)
  6. cal_ab.png        (Side-by-side: Direct full render vs Method A composite vs Method B composite)
"""
import json
import math
import os
import sys
import time
import bpy
from mathutils import Vector
from bpy_extras.object_utils import world_to_camera_view

TOOLS = os.path.dirname(os.path.abspath(__file__))
if TOOLS not in sys.path:
    sys.path.insert(0, TOOLS)
import refined_spec as spec  # noqa: E402

OUT = os.path.join(os.path.dirname(os.path.dirname(TOOLS)), "artifacts", "blender-work", "cal")
os.makedirs(OUT, exist_ok=True)


def get_seat_actor_objs(scene, sk):
    info = spec.SEATS[sk]
    if sk == 0:
        objs = [
            o
            for o in bpy.data.collections["SR_04_Clay_Figurine"].objects
            if o.type in {"MESH", "CURVE"}
            and (o.name.startswith("Figurine_") or o.name.startswith("Mira_"))
        ]
        sweat = [
            o
            for o in bpy.data.collections["SR_Workload"].objects
            if o.type == "MESH" and o.name.startswith("WL_Mira_SweatDrop")
        ]
        return objs + sweat
    elif info["kind"] == "resident":
        col = bpy.data.collections["SR_Resident_" + info["title"]]
        objs = [o for o in col.objects if o.type in {"MESH", "CURVE"}]
        sweat = [
            o
            for o in bpy.data.collections["SR_Workload"].objects
            if o.type == "MESH" and o.name.startswith(f"WL_{info['title']}_SweatDrop")
        ]
        return objs + sweat
    else:
        vid = info["id"]
        return [
            o
            for o in bpy.data.collections["SR_Visitors"].objects
            if o.type in {"MESH", "CURVE"} and o.name.startswith(f"Visitor_{vid}_")
        ]


def set_screens_state(scene, mode="dim", active_seat=None):
    for o in scene.objects:
        sk = o.get("seat_screen")
        if sk is None:
            continue
        is_bright = mode == "all_bright" or (mode == "seat_bright" and sk == active_seat)
        mat_name = o["mat_bright"] if is_bright else o["mat_dim"]
        mat = bpy.data.materials.get(mat_name)
        if mat and o.data.materials:
            o.data.materials[0] = mat


def apply_pose(sk, row, cell):
    info = spec.SEATS[sk]
    if sk == 0:
        rig = bpy.data.objects["RIG_Mira"]
    elif info["kind"] == "resident":
        rig = bpy.data.objects["RIG_" + info["title"]]
    else:
        rig = bpy.data.objects["RIG_" + info["id"]]
    pose = spec.typing_pose_for(info["id"], row, cell)
    for k, v in pose.items():
        rig[k] = float(v)
    rig.update_tag()


def configure_cycles(scene, samples=48):
    scene.render.engine = "CYCLES"
    scene.cycles.device = "GPU"
    prefs = bpy.context.preferences.addons.get("cycles")
    if prefs:
        cp = prefs.preferences
        cp.compute_device_type = "METAL"
        cp.get_devices()
        for d in cp.devices:
            d.use = d.type == "METAL"
    scene.cycles.samples = samples
    scene.cycles.use_adaptive_sampling = True
    scene.cycles.adaptive_threshold = 0.02
    scene.cycles.use_denoising = True
    scene.cycles.denoiser = "OPENIMAGEDENOISE"
    scene.cycles.denoising_input_passes = "RGB_ALBEDO_NORMAL"
    scene.render.resolution_x = spec.CANVAS[0]
    scene.render.resolution_y = spec.CANVAS[1]
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_depth = "8"
    scene.render.image_settings.compression = 15
    scene.render.use_border = False
    scene.render.use_crop_to_border = False


def render_to(scene, path, transparent=False, border=None):
    scene.render.film_transparent = transparent
    scene.render.image_settings.color_mode = "RGBA" if transparent else "RGB"
    if border is not None:
        x0, y0, x1, y1 = border
        w, h = spec.CANVAS
        scene.render.use_border = True
        scene.render.use_crop_to_border = True
        scene.render.border_min_x = x0 / float(w)
        scene.render.border_max_x = x1 / float(w)
        scene.render.border_min_y = (h - y1) / float(h)
        scene.render.border_max_y = (h - y0) / float(h)
    else:
        scene.render.use_border = False
        scene.render.use_crop_to_border = False
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def proj_bbox(scene, objs, pad=20):
    dg = bpy.context.evaluated_depsgraph_get()
    cam = scene.camera
    w, h = spec.CANVAS
    bx0, by0, bx1, by1 = 1e9, 1e9, -1e9, -1e9
    for o in objs:
        if o.hide_render or o.type not in {"MESH", "CURVE"}:
            continue
        oe = o.evaluated_get(dg)
        for c in oe.bound_box:
            p = oe.matrix_world @ Vector(c)
            s = world_to_camera_view(scene, cam, p)
            sx, sy = s.x * w, (1.0 - s.y) * h
            bx0 = min(bx0, sx); by0 = min(by0, sy)
            bx1 = max(bx1, sx); by1 = max(by1, sy)
    x0 = max(0, (int(bx0 - pad) // 4) * 4)
    y0 = max(0, (int(by0 - pad) // 4) * 4)
    x1 = min(w, ((int(bx1 + pad + 3) // 4) * 4))
    y1 = min(h, ((int(by1 + pad + 3) // 4) * 4))
    return (x0, y0, x1, y1)


def make_zoom_sheet(full_path, base_path, out_path):
    full = Image.open(full_path).convert("RGB")
    base = Image.open(base_path).convert("RGB")
    W, H = full.size
    # Crops on 1500x1200 canvas (centered on key areas of interest)
    crops = [
        ("Mira + CommandDesk (ORCHESTRATOR)", (720, 120, 1220, 500)),
        ("Hall Left (Observer/Council/Oracle)", (440, 260, 900, 650)),
        ("Hall Right (Designer/Explorer/Fixer)", (760, 400, 1240, 770)),
        ("Sunroom Front (ACP 1 & ACP 2)", (220, 560, 960, 1020)),
        ("Sunroom Back (ACP 3 & ACP 4)", (340, 460, 980, 900)),
        ("Base Empty Room (Dim Screens)", (220, 180, 1260, 980)),
    ]
    tw, th = 560, 420
    cols = 3
    rows = 2
    pad = 16
    hdr = 32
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
    sheet.save(out_path)


def make_ab_sheet(full_path, base_path, path_a, box_a, path_b, box_b, out_path):
    full = Image.open(full_path).convert("RGB")
    base = Image.open(base_path).convert("RGBA")
    pa = Image.open(path_a).convert("RGBA")
    pb = Image.open(path_b).convert("RGBA")

    ca = base.copy()
    ca.alpha_composite(pa, (box_a[0], box_a[1]))
    ca_rgb = ca.convert("RGB")

    cb = base.copy()
    cb.alpha_composite(pb, (box_b[0], box_b[1]))
    cb_rgb = cb.convert("RGB")

    # Zoom region around observer (union of box_a and box_b)
    ux0 = min(box_a[0], box_b[0]) - 20
    uy0 = min(box_a[1], box_b[1]) - 20
    ux1 = max(box_a[2], box_b[2]) + 20
    uy1 = max(box_a[3], box_b[3]) + 20
    ubox = (max(0, ux0), max(0, uy0), min(1500, ux1), min(1200, uy1))

    # Measure diffs against direct full render inside observer box
    fa = np.asarray(full.crop(ubox), dtype=np.int16)
    aa = np.asarray(ca_rgb.crop(ubox), dtype=np.int16)
    bb = np.asarray(cb_rgb.crop(ubox), dtype=np.int16)
    da = np.abs(fa - aa).mean()
    db = np.abs(fa - bb).mean()
    print(f"[AB] mean_abs_err vs full: MethodA(Holdout)={da:.2f} MethodB(Holdout+ShadowCatcher)={db:.2f}", flush=True)

    # Also save checkerboard view of alpha for both methods
    def on_checker(im):
        w, h = im.size
        ck = np.zeros((h, w, 3), dtype=np.uint8)
        yy, xx = np.indices((h, w))
        m = ((yy // 10 + xx // 10) % 2) == 0
        ck[m] = (90, 90, 96)
        ck[~m] = (62, 62, 68)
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
    tw, th = 360, 360
    pad, hdr = 14, 30
    out = Image.new("RGB", (len(panels) * (tw + pad) + pad, th + hdr + pad * 2), (36, 33, 32))
    dr = ImageDraw.Draw(out)
    try:
        font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 14)
    except Exception:
        font = ImageFont.load_default()
    for i, (lab, im) in enumerate(panels):
        sc = min(tw / im.width, th / im.height)
        nw, nh = int(im.width * sc), int(im.height * sc)
        im_r = im.resize((nw, nh), Image.LANCZOS)
        x = pad + i * (tw + pad)
        dr.text((x + 4, pad + 6), lab, fill=(245, 232, 212), font=font)
        out.paste(im_r, (x + (tw - nw) // 2, pad + hdr + (th - nh) // 2))
    out.save(out_path)


def main():
    t0 = time.time()
    scene = bpy.data.scenes["Studio Row"]
    if bpy.context.window:
        bpy.context.window.scene = scene
    configure_cycles(scene, samples=48)

    all_actor_objs = {}
    every_actor = set()
    for sk in spec.SEATS:
        objs = get_seat_actor_objs(scene, sk)
        all_actor_objs[sk] = objs
        every_actor.update(o.name for o in objs)

    # Set mixed poses (include row 4 sweat on oracle & fixer so we can check sweat too!)
    pose_map = {0: (0, 2), 1: (0, 2), 2: (2, 2), 3: (4, 2), 4: (0, 2), 5: (3, 2), 6: (1, 2), 7: (0, 2), 8: (0, 2), 9: (0, 2), 10: (0, 2)}
    for sk, (r, c) in pose_map.items():
        apply_pose(sk, r, c)
    bpy.context.view_layer.update()

    # 1. Full scene render (all 11 seated, all screens bright)
    t = time.time()
    set_screens_state(scene, mode="all_bright")
    for o in scene.objects:
        if o.type in {"MESH", "CURVE"}:
            o.is_holdout = False
            o.is_shadow_catcher = False
            if o.name in every_actor:
                o.hide_render = False
    full_path = os.path.join(OUT, "cal_full.png")
    render_to(scene, full_path, transparent=False)
    print(f"[cal] cal_full.png rendered in {time.time()-t:.1f}s", flush=True)

    # 2. Empty base room (all actors hidden, all screens dim)
    t = time.time()
    set_screens_state(scene, mode="dim")
    for o in scene.objects:
        if o.name in every_actor:
            o.hide_render = True
    base_path = os.path.join(OUT, "cal_base.png")
    render_to(scene, base_path, transparent=False)
    print(f"[cal] cal_base.png rendered in {time.time()-t:.1f}s", flush=True)

    # 3. Method A: Observer (seat 1) work frame, pure is_holdout on static room/furniture (except active monitor screen)
    t = time.time()
    obs_objs = set(o.name for o in all_actor_objs[1])
    obs_screen_objs = set(o.name for o in scene.objects if o.get("seat_screen") == 1 or o.get("seat_screen_ui") == 1)
    set_screens_state(scene, mode="seat_bright", active_seat=1)
    apply_pose(1, 0, 2)
    bpy.context.view_layer.update()
    for o in scene.objects:
        if o.type not in {"MESH", "CURVE", "FONT"}:
            continue
        if o.name in obs_objs:
            o.hide_render = False
            o.is_holdout = False
            o.is_shadow_catcher = False
        elif o.name in every_actor:
            o.hide_render = True
        elif o.name in obs_screen_objs:
            o.hide_render = False
            o.is_holdout = False
            o.is_shadow_catcher = False
        else:
            o.hide_render = False
            o.is_holdout = True
            o.is_shadow_catcher = False
    box_a = proj_bbox(scene, [o for o in scene.objects if o.name in obs_objs or o.name in obs_screen_objs], pad=20)
    path_a = os.path.join(OUT, "cal_methodA.png")
    render_to(scene, path_a, transparent=True, border=box_a)
    print(f"[cal] cal_methodA.png {box_a} rendered in {time.time()-t:.1f}s", flush=True)

    # 4. Method B: Observer work frame, is_shadow_catcher on Desk_L1 top/mat/chair/floor + holdout elsewhere
    t = time.time()
    catch_names = set()
    for o in scene.objects:
        if o.type not in {"MESH", "CURVE"}:
            continue
        if (
            o.name.startswith("Desk_L1_Top")
            or o.name.startswith("Desk_L1_Chair_")
            or o.name.startswith("RF_observer_DeskMat")
            or o.name.startswith("RF_observer_Kbd_")
            or o.name.startswith("RF_observer_Key_")
            or o.name.startswith("RF_observer_Mouse")
            or o.name.startswith("Floor_Plank")
            or o.name.startswith("Hall_Floor")
            or o.name.startswith("Wood_Plank")
            or o.name.startswith("Rug_")
        ):
            catch_names.add(o.name)
    for o in scene.objects:
        if o.type not in {"MESH", "CURVE"}:
            continue
        if o.name in obs_objs or o.name in obs_screen_objs:
            o.hide_render = False
            o.is_holdout = False
            o.is_shadow_catcher = False
        elif o.name in every_actor:
            o.hide_render = True
        elif o.name in catch_names:
            o.hide_render = False
            o.is_holdout = False
            o.is_shadow_catcher = True
        else:
            o.hide_render = False
            o.is_holdout = True
            o.is_shadow_catcher = False
    box_b = proj_bbox(scene, [o for o in scene.objects if o.name in obs_objs or o.name in obs_screen_objs], pad=40)
    path_b = os.path.join(OUT, "cal_methodB.png")
    render_to(scene, path_b, transparent=True, border=box_b)
    print(f"[cal] cal_methodB.png {box_b} rendered in {time.time()-t:.1f}s", flush=True)

    # Save box metadata for system python3 contact sheet composition
    with open(os.path.join(OUT, "cal_meta.json"), "w") as fh:
        json.dump({"box_a": list(box_a), "box_b": list(box_b)}, fh)
    print(f"CAL DONE in {time.time()-t0:.1f}s -> {OUT}", flush=True)


if __name__ == "__main__":
    main()
