"""Step 3: Cycles Metal + Holdout renderer for office-base.png and all 11 seated sprite sheets.

Outputs to artifacts/office-refined-tools/.work/seated/:
  - office-base.png (1500x1200, 96 samples + OIDN, all actors hidden, all monitors DIM)
  - s<seat>_r<row>_c<cell>.png (tight border-cropped straight RGBA, 32 samples + OIDN)
  - render_manifest.json (crop boxes, head_anchors, per-seat metadata)

Usage:
  Blender -b Studio-Row-Refined.blend --python-exit-code 1 \
      --python artifacts/office-refined-tools/render_seated.py -- [--samples 32] [--base-samples 96]
"""
import argparse
import json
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

WORK = os.path.join(os.path.dirname(os.path.dirname(TOOLS)), "artifacts", "blender-work", "seated")
os.makedirs(WORK, exist_ok=True)


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--samples", type=int, default=32)
    ap.add_argument("--base-samples", type=int, default=96)
    ap.add_argument("--only-work", action="store_true", help="reuse existing office-base.png and rest row 1")
    return ap.parse_args(argv)


def get_seat_actor_objs(sk):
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
    vid = info["id"]
    return [
        o
        for o in bpy.data.collections["SR_Visitors"].objects
        if o.type in {"MESH", "CURVE"} and o.name.startswith(f"Visitor_{vid}_")
    ]


def get_head_obj(sk):
    info = spec.SEATS[sk]
    if sk == 0:
        return bpy.data.objects["Figurine_Head"]
    elif info["kind"] == "resident":
        return bpy.data.objects[info["title"] + "_Head"]
    return bpy.data.objects[f"Visitor_{info['id']}_Head"]


def get_rig(sk):
    info = spec.SEATS[sk]
    if sk == 0:
        return bpy.data.objects["RIG_Mira"]
    elif info["kind"] == "resident":
        return bpy.data.objects["RIG_" + info["title"]]
    return bpy.data.objects["RIG_" + info["id"]]


def apply_pose(sk, row, cell):
    rig = get_rig(sk)
    pose = spec.typing_pose_for(spec.SEATS[sk]["id"], row, cell)
    for k, v in pose.items():
        rig[k] = float(v)
    rig.update_tag()


def set_screen_materials(scene, active_seat=None, boost=1.0):
    for o in scene.objects:
        sk = o.get("seat_screen")
        if sk is None:
            continue
        if active_seat is not None and sk == active_seat and boost > 0.0:
            mat = bpy.data.materials.get(o["mat_bright"])
            if mat and o.data.materials:
                o.data.materials[0] = mat
                bsdf = next((n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
                if bsdf is not None:
                    bsdf.inputs["Emission Strength"].default_value = 0.85 * boost
        else:
            mat = bpy.data.materials.get(o["mat_dim"])
            if mat and o.data.materials:
                o.data.materials[0] = mat


def configure_cycles(scene, samples):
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
    scene.cycles.max_bounces = 6
    scene.cycles.diffuse_bounces = 3
    scene.cycles.glossy_bounces = 2
    scene.cycles.transmission_bounces = 4
    scene.cycles.transparent_max_bounces = 6
    scene.cycles.sample_clamp_indirect = 5.0
    scene.cycles.sample_clamp_direct = 10.0
    scene.camera = bpy.data.objects["Camera_Ortho_StudioRow"]
    scene.render.resolution_x = spec.CANVAS[0]
    scene.render.resolution_y = spec.CANVAS[1]
    scene.render.resolution_percentage = 100
    scene.render.dither_intensity = 0.0
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_depth = "8"
    scene.render.image_settings.compression = 15


def proj_bbox(scene, objs, pad=18):
    dg = bpy.context.evaluated_depsgraph_get()
    cam = scene.camera
    w, h = spec.CANVAS
    bx0, by0, bx1, by1 = 1e9, 1e9, -1e9, -1e9
    for o in objs:
        if o.hide_render or o.type not in {"MESH", "CURVE", "FONT"}:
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
    return [x0, y0, x1, y1]


def proj_center(scene, ob):
    dg = bpy.context.evaluated_depsgraph_get()
    oe = ob.evaluated_get(dg)
    ctr = sum((oe.matrix_world @ Vector(b) for b in oe.bound_box), Vector()) / 8.0
    s = world_to_camera_view(scene, scene.camera, ctr)
    return [round(s.x * spec.CANVAS[0], 1), round((1.0 - s.y) * spec.CANVAS[1], 1)]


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


def main():
    args = parse_args()
    t0 = time.time()
    scene = bpy.data.scenes["Studio Row"]
    if bpy.context.window:
        bpy.context.window.scene = scene

    if not args.only_work:
        for fn in os.listdir(WORK):
            if fn.endswith(".png") or fn == "render_manifest.json":
                os.remove(os.path.join(WORK, fn))

    seat_objs = {sk: get_seat_actor_objs(sk) for sk in spec.SEATS}
    all_actor_names = {o.name for objs in seat_objs.values() for o in objs}
    seat_screen_names = {
        sk: {o.name for o in scene.objects if o.get("seat_screen") == sk or o.get("seat_screen_ui") == sk}
        for sk in spec.SEATS
    }

    # Verify every seat's bright screen material exists (fail loudly instead of silently rendering dim!)
    for sk in spec.SEATS:
        m_name = f"SR_Screen_Seat{sk}_Bright"
        assert bpy.data.materials.get(m_name) is not None, f"missing material {m_name}!"

    # 1. Render empty office-base.png (all actors hidden, all monitors DIM)
    if not args.only_work:
        configure_cycles(scene, args.base_samples)
        set_screen_materials(scene, active_seat=None, boost=0.0)
        for o in scene.objects:
            if o.type not in {"MESH", "CURVE", "FONT"}:
                continue
            o.is_holdout = False
            o.is_shadow_catcher = False
            o.hide_render = o.name in all_actor_names
        bpy.context.view_layer.update()
        t = time.time()
        render_to(scene, os.path.join(WORK, "office-base.png"), transparent=False)
        print(f"[base] office-base.png ({args.base_samples} smp) rendered in {time.time()-t:.1f}s", flush=True)

    # 2. Compute exact head anchors at mid normal work pose
    head_anchors = {}
    for sk in spec.SEATS:
        apply_pose(sk, 0, 2)
    bpy.context.view_layer.update()
    for sk in spec.SEATS:
        head_anchors[str(sk)] = proj_center(scene, get_head_obj(sk))
    print(f"[anchors] {head_anchors}", flush=True)

    # 3. Render all seated sprite frames with pure Cycles Holdout (incl. FONT!)
    configure_cycles(scene, args.samples)
    manifest_path = os.path.join(WORK, "render_manifest.json")
    if args.only_work and os.path.exists(manifest_path):
        manifest = json.load(open(manifest_path))
        manifest["head_anchors"] = head_anchors
    else:
        manifest = {
            "canvas": list(spec.CANVAS),
            "samples": args.samples,
            "base_samples": args.base_samples,
            "head_anchors": head_anchors,
            "seats": {},
        }

    for sk in spec.SEATS:
        info = spec.SEATS[sk]
        rows = (0, 1, 2, 3, 4) if info["kind"] == "resident" else (0, 1)
        act_names = {o.name for o in seat_objs[sk]}
        scr_names = seat_screen_names[sk]

        if args.only_work and str(sk) in manifest["seats"]:
            seat_box = manifest["seats"][str(sk)]["box"]
        else:
            # Compute one shared tight border box across all rows/cells of this seat
            union_objs = [o for o in scene.objects if o.name in act_names or o.name in scr_names]
            bx0, by0, bx1, by1 = 1e9, 1e9, -1e9, -1e9
            for r in rows:
                for c in range(spec.CELL_FRAMES):
                    apply_pose(sk, r, c)
                    bpy.context.view_layer.update()
                    for o in union_objs:
                        o.hide_render = False
                    b = proj_bbox(scene, union_objs, pad=18)
                    bx0 = min(bx0, b[0]); by0 = min(by0, b[1])
                    bx1 = max(bx1, b[2]); by1 = max(by1, b[3])
            seat_box = [int(bx0), int(by0), int(bx1), int(by1)]

        # Set visibility & Holdout once for this seat (all static meshes/curves/fonts = Holdout)
        for o in scene.objects:
            if o.type not in {"MESH", "CURVE", "FONT"}:
                continue
            if o.name in act_names:
                o.hide_render = False
                o.is_holdout = False
                o.is_shadow_catcher = False
            elif o.name in all_actor_names:
                o.hide_render = True
            elif o.name in scr_names:
                o.hide_render = False
                o.is_shadow_catcher = False
            else:
                o.hide_render = False
                o.is_holdout = True
                o.is_shadow_catcher = False

        t_seat = time.time()
        records = []
        rendered_count = 0
        for r in rows:
            is_work = spec.is_work_row(r)
            if args.only_work and not is_work:
                for c in range(spec.CELL_FRAMES):
                    records.append({"row": r, "cell": c, "file": f"s{sk:02d}_r{r}_c{c}.png", "box": seat_box})
                continue
            boost = spec.monitor_boost_for_row(r)
            set_screen_materials(scene, active_seat=sk if is_work else None, boost=boost)
            for o in scene.objects:
                if o.name in scr_names:
                    o.is_holdout = not is_work
            for c in range(spec.CELL_FRAMES):
                apply_pose(sk, r, c)
                bpy.context.view_layer.update()
                fname = f"s{sk:02d}_r{r}_c{c}.png"
                render_to(scene, os.path.join(WORK, fname), transparent=True, border=seat_box)
                records.append({"row": r, "cell": c, "file": fname, "box": seat_box})
                rendered_count += 1

        manifest["seats"][str(sk)] = {
            "id": info["id"],
            "kind": info["kind"],
            "rows": len(rows),
            "box": seat_box,
            "frames": records,
        }
        print(
            f"[seat {sk:2d} {info['id']:12s}] {rendered_count:2d} rendered box={seat_box} in {time.time()-t_seat:.1f}s (total {time.time()-t0:.1f}s)",
            flush=True,
        )

    with open(os.path.join(WORK, "render_manifest.json"), "w") as fh:
        json.dump(manifest, fh, indent=2)
    print(f"SEATED RENDER DONE in {time.time()-t0:.1f}s -> {WORK}", flush=True)


if __name__ == "__main__":
    main()
