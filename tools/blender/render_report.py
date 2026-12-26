"""Step 4: Cycles Metal + Holdout renderer for the 618-frame Studio Row report walk atlas.

Opens Studio-Row-Refined.blend read-only (never modifies it), adds document props
and blob shadows in memory, reuses the unified residents (with built-in legs) and
unified 4 distinct visitors (SR_Visitors), and renders 10x60 seat frames + 18 lead
frames at 1500x1200 coordinate space with true anti-aliased Cycles Holdout alpha.
"""
import argparse
import json
import math
import os
import sys
import time
import bpy
import bmesh
from mathutils import Matrix, Vector
from bpy_extras.object_utils import world_to_camera_view

TOOLS = os.path.dirname(os.path.abspath(__file__))
if TOOLS not in sys.path:
    sys.path.insert(0, TOOLS)
import refined_spec as spec  # noqa: E402

WORK = os.path.join(os.path.dirname(os.path.dirname(TOOLS)), "artifacts", "blender-work", "report")
RAW = os.path.join(WORK, "raw")
os.makedirs(RAW, exist_ok=True)


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--samples", type=int, default=20)
    ap.add_argument("--seat", type=int, default=-1, help="optional single seat 0..10 for quick check")
    ap.add_argument("--seats-only", action="store_true", help="re-render seats 1..10 and keep existing lead frames")
    return ap.parse_args(argv)


def _mat(name, hexcol, rough=0.55, coat=0.15):
    m = bpy.data.materials.get(name)
    if m is not None:
        return m
    h = hexcol.lstrip("#")
    def lin(v):
        v = v / 255.0
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    col = tuple(lin(int(h[i:i + 2], 16)) for i in (0, 2, 4)) + (1.0,)
    m = bpy.data.materials.new(name)
    m.diffuse_color = col
    m.use_nodes = True
    bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = col
    bsdf.inputs["Roughness"].default_value = rough
    if "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = coat
    return m


def _empty(name, coll, parent=None, loc=(0, 0, 0)):
    ob = bpy.data.objects.new(name, None)
    ob.empty_display_size = 0.12
    coll.objects.link(ob)
    if parent is not None:
        ob.parent = parent
        ob.matrix_parent_inverse = Matrix.Identity(4)
    ob.location = Vector(loc)
    return ob


def _rbox(name, mat, coll, parent, loc, half, radius=0.02, segs=2):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co.x *= half[0] * 2.0
        v.co.y *= half[1] * 2.0
        v.co.z *= half[2] * 2.0
    if radius > 0:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=radius, offset_type="OFFSET", segments=segs, profile=0.5, affect="EDGES")
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    coll.objects.link(ob)
    ob.parent = parent
    ob.matrix_parent_inverse = Matrix.Identity(4)
    ob.location = Vector(loc)
    return ob


def _ellipsoid(name, mat, coll, parent, loc, scale):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=18, v_segments=12, radius=1.0)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    for p in me.polygons:
        p.use_smooth = True
    ob = bpy.data.objects.new(name, me)
    coll.objects.link(ob)
    ob.parent = parent
    ob.matrix_parent_inverse = Matrix.Identity(4)
    ob.location = Vector(loc)
    ob.scale = scale
    return ob


def _build_doc(prefix, rig, coll):
    pivot = _empty(prefix + "_DocPivot", coll, rig, (0, 0, 0))
    objs = []
    m_folder = _mat("RP_DocFolder", "#2C7873", rough=0.48, coat=0.2)
    m_paper = _mat("RP_DocPaper", "#FFF7E6", rough=0.65, coat=0.05)
    m_head = _mat("RP_DocHeader", "#E8615A", rough=0.48, coat=0.15)
    m_ink = _mat("RP_DocInk", "#35576A", rough=0.6, coat=0.05)
    m_seal = _mat("RP_DocSeal", "#F3B15D", rough=0.42, coat=0.25)
    m_teal = _mat("RP_DocAccent", "#4E9C95", rough=0.5, coat=0.12)
    objs.append(_rbox(prefix + "_DocFolder", m_folder, coll, pivot, (0, 0, 0), (0.252, 0.026, 0.312), radius=0.035, segs=3))
    for side in (-1.0, 1.0):
        tag = "F" if side < 0 else "B"
        yy = side * 0.031
        objs.append(_rbox(prefix + "_DocPaper" + tag, m_paper, coll, pivot, (0, yy, 0), (0.218, 0.011, 0.276), radius=0.022, segs=2))
        fy = side * 0.045
        objs.append(_rbox(prefix + "_DocHeader" + tag, m_head, coll, pivot, (0, fy, 0.19), (0.178, 0.006, 0.048), radius=0.014, segs=2))
        for i, (lx, lw, lz) in enumerate(((-0.04, 0.135, 0.085), (-0.065, 0.11, 0.02), (-0.05, 0.125, -0.045), (-0.09, 0.085, -0.11))):
            objs.append(_rbox(prefix + f"_DocLine{tag}{i+1}", m_ink, coll, pivot, (lx, fy, lz), (lw, 0.005, 0.014), radius=0.008, segs=1))
        objs.append(_ellipsoid(prefix + "_DocSeal" + tag, m_seal, coll, pivot, (0.095, fy, -0.165), (0.058, 0.008, 0.058)))
        objs.append(_rbox(prefix + "_DocTab" + tag, m_teal, coll, pivot, (-0.255, 0.0, 0.12), (0.03, 0.018, 0.085), radius=0.012, segs=2))
    return pivot, objs


def _shadow_tex():
    img = bpy.data.images.get("RP_ShadowTex")
    if img is not None:
        return img
    n = 64
    img = bpy.data.images.new("RP_ShadowTex", n, n, alpha=True, float_buffer=False)
    px = [0.0] * (n * n * 4)
    for j in range(n):
        v = (j + 0.5) / n * 2.0 - 1.0
        for i in range(n):
            u = (i + 0.5) / n * 2.0 - 1.0
            r = min(1.0, math.hypot(u, v))
            fall = 1.0 - r * r
            a = 0.36 * fall * fall
            k = (j * n + i) * 4
            px[k] = 0.09; px[k + 1] = 0.055; px[k + 2] = 0.045; px[k + 3] = a
    img.pixels.foreach_set(px)
    img.colorspace_settings.name = "sRGB"
    img.pack()
    return img


def _add_shadow(rig, prefix, coll, anchor):
    m = bpy.data.materials.get("RP_BlobShadow")
    if m is None:
        m = bpy.data.materials.new("RP_BlobShadow")
        m.use_nodes = True
        nt = m.node_tree
        nt.nodes.clear()
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        trans = nt.nodes.new("ShaderNodeBsdfTransparent")
        diff = nt.nodes.new("ShaderNodeBsdfDiffuse")
        diff.inputs["Color"].default_value = (0.04, 0.025, 0.02, 1.0)
        mix = nt.nodes.new("ShaderNodeMixShader")
        tc = nt.nodes.new("ShaderNodeTexCoord")
        mp = nt.nodes.new("ShaderNodeMapping")
        mp.inputs["Location"].default_value = (-1.0, -1.0, 0.0)
        mp.inputs["Scale"].default_value = (2.0, 2.0, 1.0)
        grad = nt.nodes.new("ShaderNodeTexGradient")
        grad.gradient_type = "QUADRATIC_SPHERE"
        scale = nt.nodes.new("ShaderNodeMath")
        scale.operation = "MULTIPLY"
        scale.inputs[1].default_value = 0.34
        nt.links.new(tc.outputs["UV"], mp.inputs["Vector"])
        nt.links.new(mp.outputs["Vector"], grad.inputs["Vector"])
        nt.links.new(grad.outputs["Fac"], scale.inputs[0])
        nt.links.new(scale.outputs["Value"], mix.inputs["Fac"])
        nt.links.new(trans.outputs["BSDF"], mix.inputs[1])
        nt.links.new(diff.outputs["BSDF"], mix.inputs[2])
        nt.links.new(mix.outputs["Shader"], out.inputs["Surface"])
    bm = bmesh.new()
    hx, hy = 0.58, 0.44
    v = [bm.verts.new((-hx, -hy, 0)), bm.verts.new((hx, -hy, 0)), bm.verts.new((hx, hy, 0)), bm.verts.new((-hx, hy, 0))]
    f = bm.faces.new(v)
    uv = bm.loops.layers.uv.new("UVMap")
    for loop, co in zip(f.loops, ((0, 0), (1, 0), (1, 1), (0, 1))):
        loop[uv].uv = co
    me = bpy.data.meshes.new(prefix + "_Shadow")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(m)
    ob = bpy.data.objects.new(prefix + "_Shadow", me)
    coll.objects.link(ob)
    ob.parent = rig
    ob.matrix_parent_inverse = Matrix.Identity(4)
    ob.location = Vector((anchor[0], anchor[1] + 0.03, 0.09))
    ob.visible_shadow = False
    return ob


def _find_legs(prefix):
    pivots = {}
    for side in ("L", "R"):
        h = bpy.data.objects.get(f"{prefix}_Hip{side}")
        k = bpy.data.objects.get(f"{prefix}_Knee{side}")
        f = bpy.data.objects.get(f"{prefix}_Foot{side}")
        if h and k and f:
            pivots[side] = (h, k, f)
    return pivots if len(pivots) == 2 else None


def _set_legs(actor, legs):
    if not actor.get("legs"):
        return
    hl, hr, kl, kr, fl, fr = legs
    for side, hip, knee, foot in (("L", hl, kl, fl), ("R", hr, kr, fr)):
        h, k, f = actor["legs"][side]
        h.rotation_euler = (hip, 0.0, 0.0)
        k.rotation_euler = (knee, 0.0, 0.0)
        f.rotation_euler = (foot, 0.0, 0.0)


def _set_doc(actor, doc, anchor=None):
    dp = actor["doc_pivot"]
    objs = actor["doc_objs"]
    if doc is None:
        for o in objs:
            o.hide_render = True
        dp.location = Vector((0, 0, -50))
        return
    ax, ay = (0.0, 0.0) if (anchor is None and actor["kind"] == "mira") else (anchor if anchor is not None else actor["anchor"])
    dp.location = Vector((ax + doc["dx"], ay + doc["dy"], doc["dz"]))
    dp.rotation_euler = (doc["rx"], doc.get("ry", 0.0), doc.get("rz", 0.0))
    for o in objs:
        o.hide_render = False


def _root_matrix(actor, x, y, z, heading):
    ax, ay = actor["anchor"]
    return Matrix.Translation((x, y, z)) @ Matrix.Rotation(heading, 4, "Z") @ Matrix.Translation((-ax, -ay, 0.0))


def apply_seat_pose(actor, pose):
    rig = actor["rig"]
    rig.matrix_world = _root_matrix(actor, pose["x"], pose["y"], pose["z"], pose["heading"])
    for k in spec.PROP_KEYS:
        rig[k] = float(pose["props"][k])
    rig.update_tag()
    _set_legs(actor, pose["legs"])
    if actor.get("shadow") is not None:
        ax, ay = actor["anchor"]
        actor["shadow"].location = Vector((ax, ay + 0.03, 0.09 - pose["z"]))
    _set_doc(actor, pose["doc"])


def apply_lead_pose(actor, props, doc):
    rig = actor["rig"]
    rig.matrix_world = Matrix.Identity(4)
    for k in spec.PROP_KEYS:
        rig[k] = float(props[k])
    rig.update_tag()
    _set_doc(actor, doc)


def hand_center(actor, side):
    dg = bpy.context.evaluated_depsgraph_get()
    oe = actor["hands"][side].evaluated_get(dg)
    return sum((oe.matrix_world @ Vector(b) for b in oe.bound_box), Vector()) / 8.0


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
    scene.cycles.adaptive_threshold = 0.025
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
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "8"
    scene.render.image_settings.compression = 15


def crop_box(scene, actor, margin=12):
    dg = bpy.context.evaluated_depsgraph_get()
    cam = scene.camera
    w, h = spec.CANVAS
    bx0, by0, bx1, by1 = 1e9, 1e9, -1e9, -1e9
    objs = list(actor["objs"]) + [o for o in actor["doc_objs"] if not o.hide_render]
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
    if bx0 > bx1:
        return [0, 0, 32, 32]
    x0 = max(0, (int(bx0 - margin) // 4) * 4)
    y0 = max(0, (int(by0 - margin) // 4) * 4)
    x1 = min(w, ((int(bx1 + margin + 3) // 4) * 4))
    y1 = min(h, ((int(by1 + margin + 3) // 4) * 4))
    return [x0, y0, max(x0 + 16, x1), max(y0 + 16, y1)]


def render_region(scene, box, path):
    w, h = spec.CANVAS
    x0, y0, x1, y1 = box
    scene.render.use_border = True
    scene.render.use_crop_to_border = True
    scene.render.border_min_x = x0 / float(w)
    scene.render.border_max_x = x1 / float(w)
    scene.render.border_min_y = (h - y1) / float(h)
    scene.render.border_max_y = (h - y0) / float(h)
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def build_actors(scene):
    coll = bpy.data.collections.get("SR_Report")
    if coll is None:
        coll = bpy.data.collections.new("SR_Report")
        scene.collection.children.link(coll)
    actors = {"lead": None, "seats": {}}

    # Mira (lead, seat 0)
    mira_rig = bpy.data.objects["RIG_Mira"]
    mira_objs = [
        o for o in bpy.data.collections["SR_04_Clay_Figurine"].objects
        if o.type in {"MESH", "CURVE"} and (o.name.startswith("Figurine_") or o.name.startswith("Mira_"))
    ]
    mdp, mdobjs = _build_doc("RP_Mira", mira_rig, coll)
    actors["lead"] = dict(
        seat_key=0, kind="mira", id="orchestrator", rig=mira_rig, anchor=(0.0, 0.0),
        objs=mira_objs, doc_pivot=mdp, doc_objs=mdobjs,
        hands={"L": bpy.data.objects["Figurine_Hand_L"], "R": bpy.data.objects["Figurine_Hand_R"]},
        legs=None, shadow=None,
    )

    # Residents 1..6 (already contain RF_<Title> legs inside SR_Resident_<Title>!)
    for sk in range(1, 7):
        info = spec.SEATS[sk]
        title = info["title"]
        rig = bpy.data.objects["RIG_" + title]
        objs = [o for o in bpy.data.collections["SR_Resident_" + title].objects if o.type in {"MESH", "CURVE"}]
        dp, dobjs = _build_doc("RP_" + info["id"], rig, coll)
        sh = _add_shadow(rig, "RP_" + info["id"], coll, info["anchor"])
        legs = _find_legs("RF_" + title)
        assert legs is not None, f"missing legs for {title}"
        actors["seats"][sk] = dict(
            seat_key=sk, kind="resident", id=info["id"], rig=rig, anchor=info["anchor"],
            objs=objs + [sh], doc_pivot=dp, doc_objs=dobjs, shadow=sh, legs=legs,
            hands={"L": bpy.data.objects[title + "_Hand_L"], "R": bpy.data.objects[title + "_Hand_R"]},
        )

    # Unified Visitors 7..10 (inside SR_Visitors!)
    vis_col = bpy.data.collections["SR_Visitors"]
    for sk in range(7, 11):
        info = spec.SEATS[sk]
        vid = info["id"]
        rig = bpy.data.objects["RIG_" + vid]
        objs = [o for o in vis_col.objects if o.type in {"MESH", "CURVE"} and o.name.startswith(f"Visitor_{vid}_")]
        dp, dobjs = _build_doc("RP_" + vid, rig, coll)
        sh = _add_shadow(rig, "RP_" + vid, coll, info["anchor"])
        legs = _find_legs("Visitor_" + vid)
        assert legs is not None, f"missing legs for {vid}"
        actors["seats"][sk] = dict(
            seat_key=sk, kind="visitor", id=vid, rig=rig, anchor=info["anchor"],
            objs=objs + [sh], doc_pivot=dp, doc_objs=dobjs, shadow=sh, legs=legs,
            hands={"L": bpy.data.objects[f"Visitor_{vid}_Hand_L"], "R": bpy.data.objects[f"Visitor_{vid}_Hand_R"]},
        )

    sweat_objs = [o for o in bpy.data.collections["SR_Workload"].objects if o.type in {"MESH", "CURVE"}]
    all_char = set(o.name for o in sweat_objs)
    for a in [actors["lead"]] + list(actors["seats"].values()):
        all_char.update(o.name for o in a["objs"])
        all_char.update(o.name for o in a["doc_objs"])
    actors["all_char_names"] = all_char
    return actors


def prepare_scene_for_actor(scene, actors, active_actor):
    active_names = {o.name for o in active_actor["objs"]}
    all_char = actors["all_char_names"]
    for o in scene.objects:
        if o.type not in {"MESH", "CURVE", "FONT"}:
            continue
        if o.name.startswith("Bunting_"):
            o.hide_render = True
            o.is_holdout = False
        elif o.name in active_names:
            o.hide_render = False
            o.is_holdout = False
            o.is_shadow_catcher = False
        elif o.name in all_char:
            o.hide_render = True
            o.is_holdout = False
        else:
            o.hide_render = False
            o.is_holdout = True
            o.is_shadow_catcher = False


def build_lead_docs(scene, actors, release_anchor):
    lead = actors["lead"]
    prepare_scene_for_actor(scene, actors, lead)
    hands = []
    for f in range(spec.LEAD_FRAMES):
        apply_lead_pose(lead, spec.lead_pose(f)["props"], None)
        bpy.context.view_layer.update()
        hands.append(hand_center(lead, "L").copy())
    rest = (spec.DESK_REST_DOC["dx"], spec.DESK_REST_DOC["dy"], spec.DESK_REST_DOC["dz"])
    docs = [None] * spec.LEAD_FRAMES
    p13 = tuple(hands[13][i] + spec.GRIP[i] for i in range(3))
    for f in range(spec.LEAD_TRANSFER, spec.LEAD_FRAMES):
        rx, ry, rz = spec.lead_doc_rotation(f)
        if f == spec.LEAD_TRANSFER:
            pos = release_anchor
        elif f <= 13:
            pos = tuple(hands[f][i] + spec.GRIP[i] for i in range(3))
        else:
            t = spec.smooth((f - 13) / 4.0)
            pos = tuple(spec.lerp(p13[i], rest[i], t) for i in range(3))
        docs[f] = dict(dx=pos[0], dy=pos[1], dz=pos[2], rx=rx, ry=ry, rz=rz)
    return docs


def main():
    args = parse_args()
    t0 = time.time()
    scene = bpy.data.scenes["Studio Row"]
    if bpy.context.window:
        bpy.context.window.scene = scene

    # All monitors DIM during report passes
    for o in scene.objects:
        if o.get("seat_screen") is not None:
            mat = bpy.data.materials.get(o["mat_dim"])
            if mat and o.data.materials:
                o.data.materials[0] = mat

    configure_cycles(scene, args.samples)
    actors = build_actors(scene)

    manifest_path = os.path.join(RAW, "render_manifest.json")
    if args.seats_only and os.path.exists(manifest_path):
        manifest = json.load(open(manifest_path))
        manifest["samples"] = args.samples
        seats_to_run = spec.REPORT_SEATS
        run_lead = False
    elif args.seat < 0:
        for fn in os.listdir(RAW):
            if fn.endswith(".png") or fn == "render_manifest.json":
                os.remove(os.path.join(RAW, fn))
        manifest = {"canvas": list(spec.CANVAS), "fps": spec.FPS, "samples": args.samples, "seats": {}, "lead": []}
        seats_to_run = spec.REPORT_SEATS
        run_lead = True
    else:
        manifest = json.load(open(manifest_path)) if os.path.exists(manifest_path) else {"canvas": list(spec.CANVAS), "fps": spec.FPS, "samples": args.samples, "seats": {}, "lead": []}
        seats_to_run = [args.seat] if args.seat > 0 else []
        run_lead = args.seat == 0

    for sk in seats_to_run:
        actor = actors["seats"][sk]
        prepare_scene_for_actor(scene, actors, actor)
        t_s = time.time()
        frames = []
        for f in range(spec.TRIP_FRAMES):
            pose = spec.seat_pose(sk, f)
            apply_seat_pose(actor, pose)
            bpy.context.view_layer.update()
            box = crop_box(scene, actor, margin=10)
            fname = f"s{sk:02d}_f{f:02d}.png"
            render_region(scene, box, os.path.join(RAW, fname))
            frames.append({
                "file": fname,
                "crop": box,
                "depth": spec.depth_gap(pose["x"], pose["y"]),
                "phase": pose["phase"],
            })
        manifest["seats"][str(sk)] = frames
        # Reset seat rig to rest origin so next seat doesn't see stale matrix (already hidden anyway)
        actor["rig"].matrix_world = Matrix.Identity(4)
        print(f"[report seat {sk:2d} {spec.SEATS[sk]['id']:10s}] 60 frames in {time.time()-t_s:.1f}s (total {time.time()-t0:.1f}s)", flush=True)

    if run_lead:
        t_l = time.time()
        lead = actors["lead"]
        release_anchor = spec.RELEASE_DOC_WORLD
        lead_docs = build_lead_docs(scene, actors, release_anchor)
        prepare_scene_for_actor(scene, actors, lead)
        lead_frames = []
        for f in range(spec.LEAD_FRAMES):
            apply_lead_pose(lead, spec.lead_pose(f)["props"], lead_docs[f])
            bpy.context.view_layer.update()
            box = crop_box(scene, lead, margin=10)
            fname = f"lead_f{f:02d}.png"
            render_region(scene, box, os.path.join(RAW, fname))
            lead_frames.append({"file": fname, "crop": box, "depth": 1})
        manifest["lead"] = lead_frames
        print(f"[report lead] 18 frames in {time.time()-t_l:.1f}s (total {time.time()-t0:.1f}s)", flush=True)

    with open(manifest_path, "w") as fh:
        json.dump(manifest, fh, indent=1)
    print(f"REPORT RENDER DONE in {time.time()-t0:.1f}s -> {RAW}", flush=True)


if __name__ == "__main__":
    main()
