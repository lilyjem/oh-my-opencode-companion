"""Cycles Metal + Holdout renderer for Studio Row shell theater assets.

Reads Studio-Row-Shell.blend and writes raw PNGs + render_manifest.json into
artifacts/office-refined-tools/.work/shell/:
  - lead_sip_c0..c4.png (5 frames, Mira bright monitors + sipping mug)
  - roomba_f00..f23.png (24 frames, closed ellipse around central pink rug)
  - prop_coffee.png, prop_pizza.png, overtime_moon.png

Usage:
  Blender -b Studio-Row-Shell.blend --python-exit-code 1 \
      --python tools/blender/render_shell_theater.py -- [--samples 32]
"""
import argparse
import json
import math
import os
import sys
import time
import bpy
from mathutils import Euler, Vector
from bpy_extras.object_utils import world_to_camera_view

TOOLS = os.path.dirname(os.path.abspath(__file__))
if TOOLS not in sys.path:
    sys.path.insert(0, TOOLS)
import refined_spec as spec  # noqa: E402
import render_seated as rs  # noqa: E402

WORK = os.path.join(os.path.dirname(os.path.dirname(TOOLS)), "artifacts", "blender-work", "shell")
RAW = os.path.join(WORK, "raw")
os.makedirs(RAW, exist_ok=True)

ROOMBA_FRAMES = 24
SIP_FRAMES = 5
MIRA_XY = (0.0, 5.62)


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--samples", type=int, default=32)
    ap.add_argument("--prop-samples", type=int, default=48)
    ap.add_argument("--only", type=str, default="", help="optional comma list: lead,roomba,props")
    return ap.parse_args(argv)


def objs_by_prefix(coll, prefix):
    return [o for o in coll.objects if o.name.startswith(prefix) and o.type in {"MESH", "CURVE"}]


def project_px(scene, pt):
    s = world_to_camera_view(scene, scene.camera, Vector(pt))
    return [round(s.x * spec.CANVAS[0], 1), round((1.0 - s.y) * spec.CANVAS[1], 1)]


def union_boxes(boxes):
    return [
        min(b[0] for b in boxes),
        min(b[1] for b in boxes),
        max(b[2] for b in boxes),
        max(b[3] for b in boxes),
    ]


def depth_gap_for(score):
    # Insert right before the first seat in DRAW_ORDER with a strictly larger depth score.
    for gap, sk in enumerate(spec.DRAW_ORDER):
        if score < spec.SEAT_SCORE[sk]:
            return gap
    return len(spec.DRAW_ORDER)


def set_scene_visibility(scene, visible_names, hidden_names=()):
    hidden_set = set(hidden_names)
    for o in scene.objects:
        if o.type not in {"MESH", "CURVE", "FONT"}:
            continue
        if o.name in visible_names:
            o.hide_render = False
            o.is_holdout = False
        elif o.name in hidden_set:
            o.hide_render = True
            o.is_holdout = False
        else:
            o.hide_render = False
            o.is_holdout = True


def verify_yaw_sign(rig_name, eye_l, eye_r):
    """Return +1 if positive head_yaw moves eyes toward +X, -1 otherwise."""
    rig = bpy.data.objects[rig_name]
    saved = float(rig.get("head_yaw", 0.0))
    rig["head_yaw"] = 0.5
    rig["torso_twist"] = 0.0
    rig.update_tag()
    bpy.context.view_layer.update()
    xp = ((bpy.data.objects[eye_l].matrix_world.translation + bpy.data.objects[eye_r].matrix_world.translation) * 0.5).x
    rig["head_yaw"] = -0.5
    rig.update_tag()
    bpy.context.view_layer.update()
    xm = ((bpy.data.objects[eye_l].matrix_world.translation + bpy.data.objects[eye_r].matrix_world.translation) * 0.5).x
    rig["head_yaw"] = saved
    rig.update_tag()
    return 1.0 if xp > xm else -1.0


def mira_sip_pose(cell):
    # 0 -> holding near chest watching monitors
    # 1 -> raising mug halfway
    # 2 -> lifting close to mouth
    # 3 -> cozy sip (head tilted back slightly, eyes happily squinted)
    # 4 -> gentle pause mid-sip
    lift_t = [0.0, 0.35, 0.78, 1.0, 0.92][cell]
    sip_t = [0.0, 0.0, 0.25, 1.0, 0.85][cell]
    return {
        "body_bob": 0.012 * lift_t,
        "body_lean": -0.02 + 0.03 * lift_t,
        "torso_twist": -0.06 * lift_t,
        "head_pitch": 0.05 - 0.14 * sip_t,
        "head_roll": -0.05 * lift_t,
        "head_yaw": 0.10 - 0.18 * lift_t,
        "arm_L_x": -0.14 - 0.03 * lift_t,
        "arm_L_y": -0.04,
        "arm_L_z": -0.03,
        # Right arm lifts mug from chest (-0.82) right up toward mouth (-1.48)
        "arm_R_x": -0.82 - 0.66 * lift_t,
        "arm_R_y": 0.14 + 0.22 * lift_t,
        "arm_R_z": -0.08 - 0.24 * lift_t,
        "eye_open": 1.02 - 0.82 * sip_t,
        "accent_pitch": 0.04 * lift_t,
        "accent_roll": -0.04 * lift_t,
        "accent_lift": 0.008 * lift_t,
        "sweat": 0.0,
    }, lift_t, sip_t


def place_mira_mug(mug_root, sip_t):
    hand = bpy.data.objects["Figurine_Hand_R"].matrix_world.translation
    # Position mug cleanly cradled in front of right hand and slightly inward toward mouth
    mug_root.location = Vector((hand.x - 0.10, hand.y - 0.13, hand.z - 0.02))
    # Subtle sip tilt toward Mira (+Y) on peak sip frames
    mug_root.rotation_euler = Euler((-0.34 * sip_t, -0.08 * sip_t, 0.25), "XYZ")


def main():
    args = parse_args()
    t0 = time.time()
    only = {s.strip() for s in args.only.split(",") if s.strip()} if args.only else {"lead", "roomba", "props"}
    scene = bpy.data.scenes["Studio Row"]
    if bpy.context.window:
        bpy.context.window.scene = scene

    shell_coll = bpy.data.collections["SR_ShellTheater"]
    all_shell_names = {o.name for o in shell_coll.objects if o.type in {"MESH", "CURVE"}}
    seat_objs = {sk: rs.get_seat_actor_objs(sk) for sk in spec.SEATS}
    all_actor_names = {o.name for objs in seat_objs.values() for o in objs}
    mira_mug_objs = objs_by_prefix(shell_coll, "SH_Mira_Mug")
    roomba_objs = objs_by_prefix(shell_coll, "SH_Roomba")
    coffee_objs = objs_by_prefix(shell_coll, "SH_Desk_Coffee")
    pizza_objs = objs_by_prefix(shell_coll, "SH_Pizza")
    moon_objs = [o for o in shell_coll.objects if o.name.startswith(("SH_Window_Sky", "SH_Moon", "SH_Star")) and o.type in {"MESH", "CURVE"}]

    manifest_path = os.path.join(RAW, "render_manifest.json")
    manifest = json.load(open(manifest_path)) if (args.only and os.path.exists(manifest_path)) else {
        "canvas": list(spec.CANVAS),
        "lead_sip": None,
        "roomba": [],
        "props": {},
    }

    # 1. B1: Mira coffee-sip (5 frames, bright monitors)
    if "lead" in only:
        rs.configure_cycles(scene, args.samples)
        rs.set_screen_materials(scene, active_seat=0, boost=1.0)
        mira_names = {o.name for o in seat_objs[0]} | {o.name for o in mira_mug_objs}
        hidden_others = (all_actor_names | all_shell_names) - mira_names
        set_scene_visibility(scene, mira_names, hidden_others)
        mug_root = bpy.data.objects["SH_Mira_Mug_Root"]
        rig = rs.get_rig(0)
        boxes = []
        files = []
        # Compute union crop box over all 5 frames
        for c in range(SIP_FRAMES):
            pose, _, sip_t = mira_sip_pose(c)
            for k, v in pose.items():
                rig[k] = float(v)
            rig.update_tag()
            bpy.context.view_layer.update()
            place_mira_mug(mug_root, sip_t)
            bpy.context.view_layer.update()
            boxes.append(rs.proj_bbox(scene, seat_objs[0] + mira_mug_objs, pad=18))
        crop = union_boxes(boxes)
        for c in range(SIP_FRAMES):
            pose, _, sip_t = mira_sip_pose(c)
            for k, v in pose.items():
                rig[k] = float(v)
            rig.update_tag()
            bpy.context.view_layer.update()
            place_mira_mug(mug_root, sip_t)
            bpy.context.view_layer.update()
            fn = f"lead_sip_c{c}.png"
            rs.render_to(scene, os.path.join(RAW, fn), transparent=True, border=crop)
            files.append(fn)
        manifest["lead_sip"] = {"box": crop, "files": files}
        print(f"[lead_sip] rendered 5 frames box={crop} ({time.time()-t0:.1f}s)", flush=True)

    # 2. B2: Roomba cruising on central pink rug (24 frames)
    if "roomba" in only:
        rs.configure_cycles(scene, args.samples)
        rs.set_screen_materials(scene, active_seat=None, boost=0.0)
        r_names = {o.name for o in roomba_objs}
        hidden_others = (all_actor_names | all_shell_names) - r_names
        set_scene_visibility(scene, r_names, hidden_others)
        roomba_root = bpy.data.objects["SH_Roomba_Root"]
        brush = bpy.data.objects["SH_Roomba_Brush"]
        led_mat = bpy.data.materials.get("SH_Roomba_LED")
        led_bsdf = next((n for n in led_mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None) if led_mat else None
        frames_meta = []
        for f in range(ROOMBA_FRAMES):
            th = 2.0 * math.pi * f / float(ROOMBA_FRAMES)
            x = 0.42 * math.sin(th)
            y = 1.55 + 1.80 * math.cos(th)
            dx = 0.42 * math.cos(th)
            dy = -1.80 * math.sin(th)
            yaw = math.atan2(dy, dx)
            roomba_root.location = Vector((x, y, 0.088))
            roomba_root.rotation_euler = Euler((0.0, 0.0, yaw), "XYZ")
            brush.rotation_euler = Euler((0.0, 0.0, f * (2.0 * math.pi * 3.0 / ROOMBA_FRAMES)), "XYZ")
            if led_bsdf is not None:
                # Smooth breathing teal ring pulse
                led_bsdf.inputs["Emission Strength"].default_value = 1.1 + 1.4 * (0.5 + 0.5 * math.sin(th * 3.0))
            bpy.context.view_layer.update()
            crop = rs.proj_bbox(scene, roomba_objs, pad=10)
            depth = depth_gap_for(spec.seat_depth_score(x, y, 0.14))
            fn = f"roomba_f{f:02d}.png"
            rs.render_to(scene, os.path.join(RAW, fn), transparent=True, border=crop)
            frames_meta.append({"file": fn, "crop": crop, "depth": depth, "pos": [round(x, 3), round(y, 3)]})
        manifest["roomba"] = frames_meta
        print(f"[roomba] rendered {ROOMBA_FRAMES} frames ({time.time()-t0:.1f}s)", flush=True)

    # 4. Props: Coffee (5m), Pizza (15m), Window Moon (30m) + Sconce screen coords
    if "props" in only:
        rs.configure_cycles(scene, args.prop_samples)
        rs.set_screen_materials(scene, active_seat=None, boost=0.0)

        # Coffee mug
        c_names = {o.name for o in coffee_objs}
        set_scene_visibility(scene, c_names, (all_actor_names | all_shell_names) - c_names)
        bpy.context.view_layer.update()
        c_crop = rs.proj_bbox(scene, coffee_objs, pad=12)
        rs.render_to(scene, os.path.join(RAW, "prop_coffee.png"), transparent=True, border=c_crop)
        steam_pt = bpy.data.objects["SH_Desk_Coffee_Steam"].matrix_world.translation
        manifest["props"]["coffee"] = {
            "file": "prop_coffee.png",
            "crop": c_crop,
            "steam_anchor": project_px(scene, steam_pt),
        }
        print(f"[prop] coffee box={c_crop} steam={manifest['props']['coffee']['steam_anchor']}", flush=True)

        # Pizza box
        p_names = {o.name for o in pizza_objs}
        set_scene_visibility(scene, p_names, (all_actor_names | all_shell_names) - p_names)
        bpy.context.view_layer.update()
        p_crop = rs.proj_bbox(scene, pizza_objs, pad=12)
        rs.render_to(scene, os.path.join(RAW, "prop_pizza.png"), transparent=True, border=p_crop)
        manifest["props"]["pizza"] = {"file": "prop_pizza.png", "crop": p_crop}
        print(f"[prop] pizza box={p_crop}", flush=True)

        # Window moon (hide daylight glass + sun discs so night sky is unblocked behind Holdout frames/mullions)
        m_names = {o.name for o in moon_objs}
        day_glass = {f"Sunroom_Window_Glass_{i}" for i in (1, 2, 3)} | {f"Sunroom_Window_Sun_{i}" for i in (1, 2, 3)}
        set_scene_visibility(scene, m_names, ((all_actor_names | all_shell_names) - m_names) | day_glass)
        bpy.context.view_layer.update()
        m_crop = rs.proj_bbox(scene, moon_objs, pad=8)
        rs.render_to(scene, os.path.join(RAW, "overtime_moon.png"), transparent=True, border=m_crop)
        manifest["props"]["moon"] = {"file": "overtime_moon.png", "crop": m_crop}
        print(f"[prop] moon box={m_crop}", flush=True)

        # Wall sconce screen positions for overtime warm glow halos
        sconces = []
        for sname in ("Sconce_L_Globe", "Sconce_R_Globe"):
            so = bpy.data.objects.get(sname)
            if so is not None:
                sconces.append(project_px(scene, so.matrix_world.translation))
        manifest["props"]["sconces"] = sconces
        print(f"[prop] sconces={sconces} ({time.time()-t0:.1f}s)", flush=True)

    with open(manifest_path, "w") as fh:
        json.dump(manifest, fh, indent=2)
    print(f"SHELL RENDER DONE in {time.time()-t0:.1f}s -> {manifest_path}", flush=True)


if __name__ == "__main__":
    main()
