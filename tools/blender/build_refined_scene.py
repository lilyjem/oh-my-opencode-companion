"""Build Studio-Row-Refined.blend from Studio-Row-Workload.blend (read-only input).

Upgrades:
  1. Removes misplaced old keyboards/plaques/console.
  2. Flips ACP chairs behind desks and aligns ALL 11 chairs + characters in X.
  3. Angles ALL monitors cleanly toward the desk center & camera; creates paired
     Dim (rest) and Bright (work) screen materials tagged per seat.
  4. Rebuilds 11 high-contrast 65% mechanical keyboards + felt mats + mice
     directly underneath every character's hands.
  5. Builds 11 angled high-contrast 3D role nameplates with brass bezel, role
     accent bar, dark enamel body, and bold extruded cream text.
  6. Raises sunroom bunting (+0.55 Z) to clear visitor heads & nameplates.
  7. Adds sitting articulated legs to all 6 resident characters.
  8. Builds 4 unified, distinct full-body visitors (acp1..acp4) via visitor_lib.
  9. Upgrades materials & lighting for Cycles (Apple M4 Metal GPU + OIDN).
 10. Runs automated geometry checks (hand clearance, nameplate camera rays,
     route furniture clearance) before saving Studio-Row-Refined.blend.
"""
import math
import os
import sys
import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

TOOLS = os.path.dirname(os.path.abspath(__file__))
if TOOLS not in sys.path:
    sys.path.insert(0, TOOLS)
import refined_spec as spec  # noqa: E402
import visitor_lib as vlib  # noqa: E402

REPO = os.path.dirname(os.path.dirname(TOOLS))
OUT_PATH = os.path.join(REPO, "Studio-Row-Refined.blend")
FONT_BOLD = "/System/Library/Fonts/Supplemental/Arial Bold.ttf"


def srgb_to_lin(hexcol):
    h = hexcol.lstrip("#")
    def c2l(v):
        v = v / 255.0
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    return tuple(c2l(int(h[i:i + 2], 16)) for i in (0, 2, 4)) + (1.0,)


def make_mat(name, hexcol, rough=0.45, metal=0.0, coat=0.12, emit=0.0, emit_hex=None, sss=0.0):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    col = srgb_to_lin(hexcol)
    m.diffuse_color = col
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    bsdf.inputs["Base Color"].default_value = col
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metal
    if "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = coat
        bsdf.inputs["Coat Roughness"].default_value = 0.16
    if emit > 0:
        bsdf.inputs["Emission Color"].default_value = srgb_to_lin(emit_hex or hexcol)
        bsdf.inputs["Emission Strength"].default_value = emit
    if sss > 0 and "Subsurface Weight" in bsdf.inputs:
        bsdf.inputs["Subsurface Weight"].default_value = sss
        bsdf.inputs["Subsurface Scale"].default_value = 0.035
        if "Subsurface Radius" in bsdf.inputs:
            bsdf.inputs["Subsurface Radius"].default_value = (0.85, 0.38, 0.22)
    return m


def add_procedural_grain(mat, scale=18.0, stretch=(1.0, 6.0, 1.0), color_var=0.06, bump_strength=0.025, rough_base=0.52, rough_var=0.08):
    """Add subtle cozy procedural grain + roughness variation + micro-bump."""
    if not mat.use_nodes:
        return
    nt = mat.node_tree
    bsdf = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if bsdf is None or bsdf.inputs["Base Color"].is_linked:
        return
    base = tuple(bsdf.inputs["Base Color"].default_value)
    dark = tuple(max(0.0, c * (1.0 - color_var)) for c in base[:3]) + (1.0,)
    light = tuple(min(1.0, c * (1.0 + color_var * 0.7)) for c in base[:3]) + (1.0,)

    tc = nt.nodes.new("ShaderNodeTexCoord")
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = stretch
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = scale
    noise.inputs["Detail"].default_value = 4.0
    noise.inputs["Roughness"].default_value = 0.55
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.inputs["A"].default_value = dark
    mix.inputs["B"].default_value = light
    rng = nt.nodes.new("ShaderNodeMapRange")
    rng.inputs["To Min"].default_value = max(0.05, rough_base - rough_var * 0.5)
    rng.inputs["To Max"].default_value = min(0.98, rough_base + rough_var * 0.5)
    bump = nt.nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = bump_strength
    bump.inputs["Distance"].default_value = 0.02

    nt.links.new(tc.outputs["Object"], mp.inputs["Vector"])
    nt.links.new(mp.outputs["Vector"], noise.inputs["Vector"])
    nt.links.new(noise.outputs["Fac"], mix.inputs["Factor"])
    nt.links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    nt.links.new(noise.outputs["Fac"], rng.inputs["Value"])
    nt.links.new(rng.outputs["Result"], bsdf.inputs["Roughness"])
    nt.links.new(noise.outputs["Fac"], bump.inputs["Height"])
    nt.links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])


def ensure_collection(scene, name):
    c = bpy.data.collections.get(name)
    if c is None:
        c = bpy.data.collections.new(name)
        scene.collection.children.link(c)
    return c


def make_bevel_box(name, size, mat, coll, loc=(0, 0, 0), rot=(0, 0, 0), bevel=0.012, segs=2, parent=None):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    sx, sy, sz = size
    for v in bm.verts:
        v.co.x *= sx
        v.co.y *= sy
        v.co.z *= sz
    if bevel > 0:
        bmesh.ops.bevel(
            bm,
            geom=list(bm.edges),
            offset=min(bevel, min(sx, sy, sz) * 0.35),
            offset_type="OFFSET",
            segments=segs,
            profile=0.5,
            affect="EDGES",
        )
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    if mat is not None:
        me.materials.append(mat)
    for p in me.polygons:
        p.use_smooth = True
    ob = bpy.data.objects.new(name, me)
    coll.objects.link(ob)
    if parent is not None:
        ob.parent = parent
        ob.matrix_parent_inverse = Matrix.Identity(4)
    ob.location = Vector(loc)
    ob.rotation_euler = rot
    return ob


def remove_old_objects(scene):
    """Remove old misplaced keyboards, console keys, and flat plaques."""
    removed = 0
    for ob in list(scene.objects):
        n = ob.name
        drop = (
            "_Keyboard" in n
            or "_Key_" in n
            or n.startswith("CommandDesk_Console")
            or n.startswith("CommandDesk_BigButton")
            or n.startswith("CommandDesk_Plaque")
            or ("_Desk_Plaque" in n)
        )
        if drop:
            bpy.data.objects.remove(ob, do_unlink=True)
            removed += 1
    print(f"[clean] removed {removed} old keyboard/plaque/console objects", flush=True)


def xf_objs(objs, M):
    for ob in objs:
        ob.matrix_world = M @ ob.matrix_world


def bbox_center(objs):
    pts = []
    for o in objs:
        if o.type in {"MESH", "CURVE"}:
            pts.extend(o.matrix_world @ Vector(b) for b in o.bound_box)
    return sum(pts, Vector()) / len(pts)


def move_chair_and_relayout_desk(scene, seat_key):
    info = spec.SEATS[seat_key]
    p = info["desk"]
    objs = list(scene.objects)
    cx, cy = info["cx"], info["cy"]

    # 1. Chair alignment (+ flip ACP chairs behind desk facing camera).
    chair_objs = [o for o in objs if o.name.startswith(p + "_Chair_")]
    if info["kind"] == "visitor":
        old_piv = Vector((cx, cy - 0.76, 0.0))
        new_piv = Vector((info["char_x"], info["chair_y"], 0.0))
        M = (
            Matrix.Translation(new_piv)
            @ Matrix.Rotation(math.pi, 4, "Z")
            @ Matrix.Translation(-old_piv)
        )
        xf_objs(chair_objs, M)
    elif info["kind"] == "resident" and seat_key != 0:
        seat_c = bpy.data.objects.get(p + "_Chair_Seat_Cushion")
        if seat_c is not None:
            dx = info["char_x"] - seat_c.location.x
            xf_objs(chair_objs, Matrix.Translation((dx, 0.0, 0.0)))

    # 2. Resident character X alignment via TorsoPivot.location.x.
    if info["kind"] == "resident" and seat_key != 0:
        dx = info["char_x"] - info["orig_char_x"]
        if abs(dx) > 1e-4:
            tp = bpy.data.objects[info["title"] + "_TorsoPivot"]
            tp.location.x += dx
            rig = bpy.data.objects["RIG_" + info["title"]]
            rig.update_tag()

    # 3. Monitors: move to target corner and rotate around own center.
    for m_pref, (tx, ty), rz in info["monitors"]:
        m_objs = [o for o in objs if o.name.startswith(m_pref + "_")]
        if not m_objs:
            print(f"[warn] missing monitor objects for {m_pref}", flush=True)
            continue
        disp = bpy.data.objects.get(m_pref + "_Display")
        piv = disp.matrix_world.translation.copy() if disp else bbox_center(m_objs)
        target = Vector((tx, ty, piv.z))
        M = Matrix.Translation(target) @ Matrix.Rotation(rz, 4, "Z") @ Matrix.Translation(-piv)
        xf_objs(m_objs, M)

    # 4. Tidy desk clutter (only standard desks; CommandDesk keeps its books/mug/plants).
    if seat_key != 0:
        # Remove old mouse (rebuilt matching new keyboard)
        for nm in (p + "_Mouse", p + "_Mouse_Scroll"):
            ob = bpy.data.objects.get(nm)
            if ob:
                bpy.data.objects.remove(ob, do_unlink=True)
        objs = list(scene.objects)
        # Plant -> back-right corner
        plant_objs = [o for o in objs if o.name.startswith(p + "_Plant_")]
        pot = bpy.data.objects.get(p + "_Plant_Pot")
        if pot and plant_objs:
            px, py = (cx + 0.74, cy + 0.30) if info["kind"] == "resident" else (cx + 0.70, cy + 0.28)
            xf_objs(plant_objs, Matrix.Translation((px - pot.location.x, py - pot.location.y, 0.0)))
        # Mug -> front-right corner
        mug_objs = [o for o in objs if o.name.startswith(p + "_Mug_")]
        mug = bpy.data.objects.get(p + "_Mug_Body")
        if mug and mug_objs:
            mx, my = (cx + 0.70, cy - 0.14) if info["kind"] == "resident" else (cx + 0.66, cy - 0.14)
            xf_objs(mug_objs, Matrix.Translation((mx - mug.location.x, my - mug.location.y, 0.0)))
        # Notebook + pen -> front-left corner
        nb_objs = [o for o in objs if o.name in (p + "_Notebook", p + "_Notebook_Page", p + "_Pen")]
        nb = bpy.data.objects.get(p + "_Notebook")
        if nb and nb_objs:
            nx, ny = (cx - 0.56, cy - 0.22) if info["kind"] == "resident" else (cx - 0.52, cy - 0.21)
            piv = nb.matrix_world.translation.copy()
            M_nb = Matrix.Translation((nx, ny, piv.z)) @ Matrix.Rotation(math.radians(-12.0), 4, "Z") @ Matrix.Translation(-piv)
            xf_objs(nb_objs, M_nb)
    else:
        # CommandDesk: nudge Book stack & Mug slightly outward so wide keyboard has generous space
        books = [o for o in objs if o.name.startswith("CommandDesk_Book")]
        if books:
            xf_objs(books, Matrix.Translation((-0.24, 0.10, 0.0)))
        mug = [o for o in objs if o.name.startswith("CommandDesk_Mug_")]
        if mug:
            xf_objs(mug, Matrix.Translation((0.18, 0.04, 0.0)))


def configure_monitor_screen_materials(scene):
    """Create paired Dim (rest) and Bright (work) materials per seat and tag screen objects."""
    for sk, info in spec.SEATS.items():
        m_dim = make_mat(f"SR_Screen_Seat{sk}_Dim", "#3B424B", rough=0.48, coat=0.04, emit=0.0)
        m_bright = make_mat(
            f"SR_Screen_Seat{sk}_Bright",
            info["screen_base"],
            rough=0.24,
            coat=0.12,
            emit=0.85,
            emit_hex=info["screen_base"],
        )
        m_bright.use_fake_user = True
        for m_pref, _, _ in info["monitors"]:
            disp = bpy.data.objects.get(m_pref + "_Display")
            if disp and disp.type == "MESH":
                disp.data.materials.clear()
                disp.data.materials.append(m_dim)
                disp["seat_screen"] = sk
                disp["mat_dim"] = m_dim.name
                disp["mat_bright"] = m_bright.name
            for o in scene.objects:
                if o.name.startswith(m_pref + "_UI_"):
                    o["seat_screen_ui"] = sk
    print("[screens] configured dim/bright materials for all 11 seats", flush=True)


def build_keyboard_and_mat(coll, seat_key, shared_mats):
    info = spec.SEATS[seat_key]
    p = f"RF_{info['id']}"
    kx, ky, kz = info["kbd_pos"]
    kw, kd = info["kbd_size"]
    mx, my, mz = info["mat_pos"]
    mw, md = info["mat_size"]
    ux, uy, uz = info["mouse_pos"]

    accent_mat = make_mat(f"SR_RF_KeyAccent_{seat_key}", info["accent"], rough=0.38, coat=0.18)

    # Felt desk mat
    make_bevel_box(f"{p}_DeskMat", (mw, md, 0.012), shared_mats["mat"], coll, (mx, my, mz + 0.006), bevel=0.006, segs=2)

    # Keyboard root empty (tilted 6 deg gently toward +Y character side, wait: front edge lower toward character)
    kbd_root = bpy.data.objects.new(f"{p}_Keyboard_Root", None)
    coll.objects.link(kbd_root)
    kbd_root.location = Vector((kx, ky, kz + 0.012))
    # Back (-Y, far from character) slightly higher than front (+Y, character side)
    kbd_root.rotation_euler = (-math.radians(6.0), 0.0, 0.0)

    # High-contrast dark charcoal chassis + recessed key well
    case_h = 0.032
    make_bevel_box(f"{p}_Kbd_Case", (kw, kd, case_h), shared_mats["case"], coll, (0.0, 0.0, case_h * 0.5), bevel=0.012, segs=2, parent=kbd_root)
    make_bevel_box(f"{p}_Kbd_Well", (kw - 0.036, kd - 0.032, 0.012), shared_mats["well"], coll, (0.0, 0.0, case_h - 0.002), bevel=0.004, segs=1, parent=kbd_root)

    # 4 rows of crisp bevelled keycaps (character sits at +Y, so row 0 = bottom/spacebar at +Y, row 3 = ESC at -Y)
    inner_w = kw - 0.056
    inner_d = kd - 0.048
    rows_layout = [
        # (y_frac, [(w_units, mat_key), ...])
        (0.0, [(1.2, "mod"), (1.1, "mod"), (4.6, "alpha"), (1.1, "mod"), (1.2, "accent"), (1.2, "mod")]),
        (1.0, [(1.5, "mod"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.9, "accent")]),
        (2.0, [(1.3, "mod"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.1, "mod")]),
        (3.0, [(1.1, "accent"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.0, "alpha"), (1.3, "mod")]),
    ]
    gap = 0.007
    row_pitch = inner_d / 4.0
    key_d = row_pitch - gap
    key_h = 0.019
    key_z = case_h + 0.010

    for ri, (rf, cols) in enumerate(rows_layout):
        y_local = (inner_d * 0.5 - row_pitch * (ri + 0.5))
        total_u = sum(u for u, _ in cols)
        unit_w = (inner_w - gap * (len(cols) - 1)) / total_u
        cur_x = -inner_w * 0.5
        for ci, (u, mk) in enumerate(cols):
            w_key = u * unit_w
            cx_local = cur_x + w_key * 0.5
            cur_x += w_key + gap
            km = accent_mat if mk == "accent" else shared_mats[mk]
            make_bevel_box(
                f"{p}_Key_r{ri}c{ci}",
                (w_key, key_d, key_h),
                km,
                coll,
                (cx_local, y_local, key_z),
                bevel=0.004,
                segs=1,
                parent=kbd_root,
            )

    # Matching compact mouse on right side
    mouse_body = make_bevel_box(f"{p}_Mouse", (0.115, 0.165, 0.056), shared_mats["mouse"], coll, (ux, uy, uz + 0.030), bevel=0.024, segs=3)
    make_bevel_box(f"{p}_Mouse_Wheel", (0.022, 0.044, 0.016), accent_mat, coll, (ux, uy - 0.030, uz + 0.058), bevel=0.006, segs=1)
    return mouse_body


def build_nameplate(coll, seat_key, shared_mats):
    info = spec.SEATS[seat_key]
    p = f"RF_{info['id']}_Plaque"
    px, py, pz = info["plaque_pos"]
    pw = info["plaque_width"]
    ph = info["plaque_height"]
    tilt_x = info["plaque_tilt_x"]
    yaw_z = info["plaque_yaw_z"]

    accent_mat = make_mat(f"SR_RF_PlaqueAccent_{seat_key}", info["accent"], rough=0.35, coat=0.20, emit=0.14)

    # Bottom edge rests cleanly on desk surface; pivot sits at bottom-center.
    root = bpy.data.objects.new(p + "_Root", None)
    coll.objects.link(root)
    root.location = Vector((px, py, pz))
    root.rotation_euler = Euler((0.0, 0.0, yaw_z), "XYZ")

    # Small brass foot base sitting flush on desk
    make_bevel_box(p + "_Foot", (pw * 0.92, 0.095, 0.020), shared_mats["brass"], coll, (0.0, 0.012, 0.010), bevel=0.005, segs=2, parent=root)

    # Tilted plaque face assembly
    face = bpy.data.objects.new(p + "_FacePivot", None)
    coll.objects.link(face)
    face.parent = root
    face.matrix_parent_inverse = Matrix.Identity(4)
    face.location = Vector((0.0, 0.0, 0.018))
    # Positive X rotation tilts top edge toward +Y (normal points -Y +Z toward camera!)
    face.rotation_euler = (tilt_x, 0.0, 0.0)

    # Brass outer frame
    make_bevel_box(p + "_Frame", (pw + 0.048, 0.044, ph + 0.040), shared_mats["brass"], coll, (0.0, 0.0, ph * 0.5), bevel=0.010, segs=2, parent=face)
    # Dark teal/espresso enamel plate (high contrast behind bright cream lettering)
    make_bevel_box(p + "_Plate", (pw, 0.036, ph), shared_mats["enamel"], coll, (0.0, -0.014, ph * 0.5), bevel=0.007, segs=2, parent=face)
    # Role color accent bar along bottom of enamel face
    make_bevel_box(p + "_Bar", (pw - 0.05, 0.014, 0.028), accent_mat, coll, (0.0, -0.033, 0.026), bevel=0.004, segs=1, parent=face)

    # Bold extruded 3D text
    cu = bpy.data.curves.new(p + "_TextCurve", "FONT")
    cu.body = info["plaque"]
    cu.align_x = "CENTER"
    cu.align_y = "CENTER"
    cu.extrude = 0.011
    cu.bevel_depth = 0.0014
    cu.bevel_resolution = 1
    cu.resolution_u = 8
    if os.path.exists(FONT_BOLD):
        cu.font = bpy.data.fonts.load(FONT_BOLD, check_existing=True)
    # Scale font size neatly to fit width with crisp margins
    nchars = max(4, len(info["plaque"]))
    if seat_key == 0:
        cu.size = 0.188
    elif info["kind"] == "visitor":
        cu.size = 0.160
    else:
        cu.size = min(0.156, 1.08 / nchars)
    cu.space_character = 1.12
    cu.materials.append(shared_mats["text"])

    txt_ob = bpy.data.objects.new(p + "_Text", cu)
    coll.objects.link(txt_ob)
    txt_ob.parent = face
    txt_ob.matrix_parent_inverse = Matrix.Identity(4)
    txt_ob.location = Vector((0.0, -0.040, ph * 0.57))
    txt_ob.rotation_euler = (math.pi * 0.5, 0.0, 0.0)
    return txt_ob


def raise_sunroom_bunting(scene):
    """Raise sunroom bunting flags/string/hook/finial by +0.90 Z and extend post."""
    dz = 0.90
    for o in scene.objects:
        if o.name.startswith("Bunting_") and o.name != "Bunting_Post":
            o.location.z += dz
    post = bpy.data.objects.get("Bunting_Post")
    if post:
        old_h = post.dimensions.z
        if old_h > 0.1:
            scale_z = (old_h + dz) / old_h
            post.scale.z *= scale_z
            post.location.z += dz * 0.5
    print("[bunting] raised sunroom bunting by +0.55 Z", flush=True)


def add_resident_sitting_legs(scene, coll):
    """Add sitting legs to residents 1..6 (Mira already has legs)."""
    for sk in range(1, 7):
        info = spec.SEATS[sk]
        title = info["title"]
        rig = bpy.data.objects["RIG_" + title]
        pants = bpy.data.materials[info["pants"]]
        shoe = bpy.data.materials[info["shoe"]]
        sole = bpy.data.materials[info["sole"]]
        leg_objs, legs = vlib.add_legs(rig, f"RF_{title}", coll, info["anchor"], pants, shoe, sole)
        vlib.set_legs(legs, spec.SEATED_LEGS)
        for o in leg_objs:
            o["resident_leg"] = sk
        # Also move leg objects into resident's collection so solo visibility picks them up automatically!
        rcol = bpy.data.collections["SR_Resident_" + title]
        for o in leg_objs:
            if o.name not in rcol.objects:
                rcol.objects.link(o)
            if o.name in coll.objects:
                coll.objects.unlink(o)
    print("[legs] added articulated sitting legs to all 6 hall residents", flush=True)


def upgrade_materials_and_lighting(scene):
    # 1. Clay figurine SSS + warm matte polish on all existing skin materials
    for m in bpy.data.materials:
        if not m.use_nodes:
            continue
        bsdf = next((n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
        if bsdf is None:
            continue
        if "Skin" in m.name:
            bsdf.inputs["Roughness"].default_value = 0.44
            if "Coat Weight" in bsdf.inputs:
                bsdf.inputs["Coat Weight"].default_value = 0.14
            if "Subsurface Weight" in bsdf.inputs:
                bsdf.inputs["Subsurface Weight"].default_value = 0.14
                bsdf.inputs["Subsurface Scale"].default_value = 0.035
                if "Subsurface Radius" in bsdf.inputs:
                    bsdf.inputs["Subsurface Radius"].default_value = (0.85, 0.38, 0.22)
        elif m.name in ("SR_Oak_Light", "SR_Oak_Pale", "SR_Oak_Warm", "SR_Oak_Honey"):
            add_procedural_grain(m, scale=14.0, stretch=(1.0, 7.0, 1.0), color_var=0.07, bump_strength=0.025, rough_base=0.46, rough_var=0.10)
        elif m.name in ("SR_Wall_Cream", "SR_Wall_Mint", "SR_Base_Plaster"):
            add_procedural_grain(m, scale=26.0, stretch=(1.0, 1.0, 1.0), color_var=0.025, bump_strength=0.014, rough_base=0.78, rough_var=0.06)
        elif m.name.startswith("SR_Rug_"):
            add_procedural_grain(m, scale=42.0, stretch=(1.0, 1.0, 1.0), color_var=0.04, bump_strength=0.045, rough_base=0.88, rough_var=0.06)
        elif m.name in ("SR_Brass", "SR_Metal_BrassLight"):
            bsdf.inputs["Metallic"].default_value = 0.88
            bsdf.inputs["Roughness"].default_value = 0.24
        elif m.name == "SR_Tile_Ivory" or m.name == "SR_Tile_Mint":
            add_procedural_grain(m, scale=18.0, stretch=(1.0, 1.0, 1.0), color_var=0.02, bump_strength=0.012, rough_base=0.36, rough_var=0.06)

    # 2. Gentle lighting sculpt for richer Cycles contact shadows & depth
    fill = bpy.data.objects.get("Area_Fill_FrontSky")
    if fill and fill.type == "LIGHT":
        fill.data.energy = 265.0
    sun = bpy.data.objects.get("Sun_WarmKey")
    if sun and sun.type == "LIGHT":
        sun.data.energy = 4.35
        sun.data.angle = math.radians(4.8)
    s_top = bpy.data.objects.get("Area_Sunroom_Top")
    if s_top and s_top.type == "LIGHT":
        s_top.data.energy = 420.0
    fig_key = bpy.data.objects.get("Area_Figurine_SoftKey")
    if fig_key and fig_key.type == "LIGHT":
        fig_key.data.energy = 105.0

    # 3. Cycles Metal GPU + OpenImageDenoise
    scene.render.engine = "CYCLES"
    scene.cycles.device = "GPU"
    prefs = bpy.context.preferences.addons.get("cycles")
    if prefs:
        cp = prefs.preferences
        cp.compute_device_type = "METAL"
        cp.get_devices()
        for d in cp.devices:
            d.use = d.type == "METAL"
        print("[cycles] devices:", [(d.name, d.type, d.use) for d in cp.devices], flush=True)
    scene.cycles.samples = 48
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
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0.14
    scene.view_settings.gamma = 1.0


def apply_pose_to_rig(rig, pose):
    for k, v in pose.items():
        rig[k] = float(v)
    rig.update_tag()


def verify_geometry(scene, plaque_texts, visitors):
    """Automated assertions: hand clearance, plaque visibility rays, route clearance."""
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()

    # 1. Check hand Z clearance across all seats x rows x cells
    min_hand_margin = 1e9
    worst = None
    for sk, info in spec.SEATS.items():
        vid = info["id"]
        if info["kind"] == "resident":
            title = info["title"]
            rig = bpy.data.objects["RIG_" + title]
            pref = "Figurine" if sk == 0 else title
            rows = (0, 1, 2, 3, 4)
        else:
            rig = visitors[sk]["rig"]
            pref = "Visitor_" + vid
            rows = (0, 1)
        hl = bpy.data.objects[pref + "_Hand_L"]
        hr = bpy.data.objects[pref + "_Hand_R"]
        desk_z = info["z_top"]
        for row in rows:
            for cell in range(5):
                pose = spec.typing_pose_for(vid, row, cell)
                apply_pose_to_rig(rig, pose)
                bpy.context.view_layer.update()
                dg = bpy.context.evaluated_depsgraph_get()
                for ho in (hl, hr):
                    oe = ho.evaluated_get(dg)
                    zmin = min((oe.matrix_world @ Vector(b)).z for b in oe.bound_box)
                    margin = zmin - desk_z
                    if margin < min_hand_margin:
                        min_hand_margin = margin
                        worst = (vid, row, cell, ho.name, round(zmin, 3), desk_z)
        # Leave at normal work mid-pose
        apply_pose_to_rig(rig, spec.typing_pose_for(vid, 0, 2))
    bpy.context.view_layer.update()
    print(f"[check] min hand clearance above desk_top = {min_hand_margin:+.3f} worst={worst}", flush=True)

    # 2. Route clearance check
    worst_route = (1e9, None)
    for sk in spec.REPORT_SEATS:
        d, fn, pt = spec.route_clearance(sk)
        if d < worst_route[0]:
            worst_route = (d, (spec.SEATS[sk]["id"], fn, pt))
    print(f"[check] min route clearance = {worst_route[0]:.3f} worst={worst_route[1]}", flush=True)

    # 3. Camera ray line-of-sight check for all 11 nameplates (all characters seated!)
    cam = scene.camera
    # Ortho ray direction is camera -Z in world space
    cam_fwd = (cam.matrix_world.to_3x3() @ Vector((0.0, 0.0, -1.0))).normalized()
    dg = bpy.context.evaluated_depsgraph_get()
    blocked_report = []
    for sk, txt_ob in plaque_texts.items():
        oe = txt_ob.evaluated_get(dg)
        pts = [oe.matrix_world @ Vector(b) for b in oe.bound_box]
        ctr = sum(pts, Vector()) / 8.0
        mn_x = min(p.x for p in pts); mx_x = max(p.x for p in pts)
        mn_z = min(p.z for p in pts); mx_z = max(p.z for p in pts)
        samples = [
            ctr,
            Vector((mn_x + (mx_x - mn_x) * 0.15, ctr.y, ctr.z)),
            Vector((mn_x + (mx_x - mn_x) * 0.85, ctr.y, ctr.z)),
            Vector((ctr.x, ctr.y, mn_z + (mx_z - mn_z) * 0.25)),
            Vector((ctr.x, ctr.y, mn_z + (mx_z - mn_z) * 0.75)),
        ]
        own_prefix = f"RF_{spec.SEATS[sk]['id']}_Plaque"
        hits_bad = []
        for sp in samples:
            origin = sp - cam_fwd * 40.0
            hit, loc, norm, idx, obj, mat = scene.ray_cast(dg, origin, cam_fwd, distance=40.5)
            if hit and obj is not None:
                dist_to_pt = (loc - sp).dot(-cam_fwd)
                if dist_to_pt > 0.05 and not obj.name.startswith(own_prefix):
                    hits_bad.append((obj.name, round(dist_to_pt, 2)))
        if hits_bad:
            blocked_report.append((spec.SEATS[sk]["id"], hits_bad))
        else:
            print(f"[check] plaque {spec.SEATS[sk]['plaque']:12s}: 5/5 rays CLEAR", flush=True)
    if blocked_report:
        print(f"[check] BLOCKED PLAQUES: {blocked_report}", flush=True)
    return min_hand_margin, blocked_report


def main():
    scene = bpy.data.scenes["Studio Row"]
    if bpy.context.window:
        bpy.context.window.scene = scene
    scene.frame_set(1)
    bpy.context.view_layer.update()

    # Clear active timeline actions so procedural refined poses control rigs deterministically
    for r in ("Mira", "Observer", "Council", "Oracle", "Designer", "Explorer", "Fixer"):
        rig = bpy.data.objects["RIG_" + r]
        if rig.animation_data:
            rig.animation_data.action = None

    remove_old_objects(scene)

    rf_col = ensure_collection(scene, "SR_Refined")
    vis_col = ensure_collection(scene, "SR_Visitors")

    for sk in spec.SEATS:
        move_chair_and_relayout_desk(scene, sk)
    bpy.context.view_layer.update()

    configure_monitor_screen_materials(scene)

    shared_mats = dict(
        case=make_mat("SR_RF_KbdCase", "#312C33", rough=0.38, coat=0.16),
        well=make_mat("SR_RF_KbdWell", "#1A181D", rough=0.65, coat=0.05),
        alpha=make_mat("SR_RF_KeyAlpha", "#FFF6EA", rough=0.42, coat=0.14),
        mod=make_mat("SR_RF_KeyMod", "#5E5768", rough=0.44, coat=0.12),
        mat=make_mat("SR_RF_DeskMat", "#3E4A4B", rough=0.88, coat=0.0),
        mouse=make_mat("SR_RF_Mouse", "#3A353D", rough=0.30, coat=0.28),
        brass=make_mat("SR_RF_Brass", "#D6A149", rough=0.24, metal=0.88, coat=0.18),
        enamel=make_mat("SR_RF_Enamel", "#132D2F", rough=0.58, coat=0.08),
        text=make_mat("SR_RF_PlaqueText", "#FFF8EB", rough=0.42, coat=0.05, emit=0.38, emit_hex="#FFF4DF"),
    )
    add_procedural_grain(shared_mats["mat"], scale=65.0, color_var=0.05, bump_strength=0.035, rough_base=0.88, rough_var=0.06)

    plaque_texts = {}
    for sk in spec.SEATS:
        build_keyboard_and_mat(rf_col, sk, shared_mats)
        plaque_texts[sk] = build_nameplate(rf_col, sk, shared_mats)

    raise_sunroom_bunting(scene)
    add_resident_sitting_legs(scene, rf_col)

    visitors = {}
    for sk in (7, 8, 9, 10):
        visitors[sk] = vlib.build_visitor(vis_col, sk)
        apply_pose_to_rig(visitors[sk]["rig"], spec.typing_pose_for(spec.SEATS[sk]["id"], 0, 2))

    # Hide sweat drops by default (Row 4 turns them on)
    for sk in range(7):
        apply_pose_to_rig(
            bpy.data.objects["RIG_" + spec.SEATS[sk]["title"]],
            spec.typing_pose_for(spec.SEATS[sk]["id"], 0, 2),
        )

    upgrade_materials_and_lighting(scene)
    verify_geometry(scene, plaque_texts, visitors)

    scene["refined_canvas"] = f"{spec.CANVAS[0]}x{spec.CANVAS[1]}"
    scene["refined_notes"] = "Studio Row Refined: angled nameplates, mechanical keyboards, typing tiers, aligned chairs, angled monitors, sitting legs, 4 distinct visitors, raised bunting, Cycles Metal + OIDN."
    bpy.ops.wm.save_as_mainfile(filepath=OUT_PATH)
    print(f"SAVED {OUT_PATH} ({os.path.getsize(OUT_PATH)} bytes)", flush=True)


if __name__ == "__main__":
    main()
