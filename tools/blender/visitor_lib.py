"""Unified full-body clay visitor builder (shared by seated sheets & report walks).

All 4 visitors (acp1..acp4) share the exact same two-segment arm rig and custom
property driver scheme as the 6 resident characters, plus full articulated legs
and 4 distinct cozy palettes & headwear styles.
"""
import math
import bpy
import bmesh
from mathutils import Matrix, Vector

import refined_spec as spec

VISITOR_PALETTES = {
    "A": dict(
        label="mint-teal-beanie",
        outfit="#9ED0B9",
        outfit_dark="#6EA68E",
        accent="#3F8E85",
        accent_dark="#2B6962",
        trim="#F7EAD7",
        pants="#386E6B",
        skin="#F0C7A8",
        skin_warm="#DCA884",
        hair="#4D362A",
        hair_dark="#31221B",
        hair_hi="#6E4F3D",
        shoe="#F4E5CF",
        blush="#EA9E8A",
        hair_style="curly",
        hat="beanie",
    ),
    "B": dict(
        label="peach-lilac-sunhat",
        outfit="#F0B196",
        outfit_dark="#D48B6E",
        accent="#B598DB",
        accent_dark="#896AB3",
        trim="#F8ECDC",
        pants="#7D699E",
        skin="#C9926E",
        skin_warm="#AD7855",
        hair="#D9B172",
        hair_dark="#AC854B",
        hair_hi="#EACA94",
        shoe="#6C4636",
        blush="#DD8E74",
        hair_style="curtain",
        hat="sunhat",
    ),
    "C": dict(
        label="butter-sage-beret",
        outfit="#F2D48A",
        outfit_dark="#CFA959",
        accent="#7FA368",
        accent_dark="#567542",
        trim="#FFF3DF",
        pants="#56694A",
        skin="#E5B692",
        skin_warm="#CC9671",
        hair="#6E4432",
        hair_dark="#4B2E22",
        hair_hi="#925F48",
        shoe="#7A523B",
        blush="#E5957D",
        hair_style="bob",
        hat="beret",
    ),
    "D": dict(
        label="sky-berry-bucket",
        outfit="#A4BCE8",
        outfit_dark="#7690C4",
        accent="#DE788E",
        accent_dark="#B35268",
        trim="#FAF0E4",
        pants="#4B5F8A",
        skin="#D49E76",
        skin_warm="#B9825A",
        hair="#3A2B26",
        hair_dark="#231916",
        hair_hi="#5A433A",
        shoe="#F0DEC8",
        blush="#E58F89",
        hair_style="neat",
        hat="bucket",
    ),
}


def srgb_to_lin(hexcol):
    h = hexcol.lstrip("#")
    def c2l(v):
        v = v / 255.0
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    return tuple(c2l(int(h[i:i + 2], 16)) for i in (0, 2, 4)) + (1.0,)


def make_mat(name, hexcol, rough=0.52, coat=0.14, metal=0.0, sss=0.0):
    m = bpy.data.materials.get(name)
    if m is None:
        m = bpy.data.materials.new(name)
    col = srgb_to_lin(hexcol)
    m.diffuse_color = col
    m.use_nodes = True
    bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = col
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metal
    if "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = coat
        bsdf.inputs["Coat Roughness"].default_value = 0.16
    if sss > 0 and "Subsurface Weight" in bsdf.inputs:
        bsdf.inputs["Subsurface Weight"].default_value = sss
        bsdf.inputs["Subsurface Scale"].default_value = 0.035
        if "Subsurface Radius" in bsdf.inputs:
            bsdf.inputs["Subsurface Radius"].default_value = (0.85, 0.38, 0.22)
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


def _ellipsoid(name, mat, coll, parent, loc, scale, rot=(0, 0, 0), segs=26, rings=18):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=segs, v_segments=rings, radius=1.0)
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
    ob.scale = scale
    return ob


def _capsule_between(name, mat, coll, parent, p1, p2, r, segs=20, rings=10):
    v1 = Vector(p1)
    v2 = Vector(p2)
    mid = (v1 + v2) * 0.5
    dv = v2 - v1
    length = dv.length
    ob = _ellipsoid(name, mat, coll, parent, mid, (r, r, max(r, length * 0.55)), segs=segs, rings=rings)
    if length > 1e-6:
        ob.rotation_euler = dv.normalized().to_track_quat("Z", "Y").to_euler()
    return ob


def _smile(name, mat, coll, parent, y, z, width=0.072, depth=0.030, bevel=0.013):
    cu = bpy.data.curves.new(name, "CURVE")
    cu.dimensions = "3D"
    cu.resolution_u = 10
    cu.bevel_depth = bevel
    cu.bevel_resolution = 3
    sp = cu.splines.new("NURBS")
    n = 5
    sp.points.add(n - 1)
    for i in range(n):
        t = i / (n - 1.0) * 2.0 - 1.0
        sp.points[i].co = (t * width, y + 0.012 * (1.0 - t * t), z - depth * (1.0 - t * t), 1.0)
    sp.use_endpoint_u = True
    sp.order_u = 3
    if mat is not None:
        cu.materials.append(mat)
    ob = bpy.data.objects.new(name, cu)
    coll.objects.link(ob)
    if parent is not None:
        ob.parent = parent
        ob.matrix_parent_inverse = Matrix.Identity(4)
    return ob


def add_legs(rig, prefix, coll, anchor, pants, shoe, sole, scale=1.0):
    """Add articulated Pelvis + Hip/Knee/Foot legs matching resident clay style."""
    ax, ay = anchor
    objs = []
    hip_z = 0.86
    dx = 0.145 * scale
    objs.append(
        _ellipsoid(
            prefix + "_Pelvis",
            pants,
            coll,
            rig,
            (ax, ay + 0.03, 0.93),
            (0.255 * scale, 0.215 * scale, 0.155 * scale),
            segs=24,
            rings=16,
        )
    )
    pivots = {}
    for side, sign in (("L", -1.0), ("R", 1.0)):
        hip = _empty(prefix + "_Hip" + side, coll, rig, (ax + sign * dx, ay + 0.03, hip_z))
        objs.append(
            _ellipsoid(
                prefix + "_Thigh" + side,
                pants,
                coll,
                hip,
                (0, 0, -0.145),
                (0.108 * scale, 0.116 * scale, 0.205 * scale),
                segs=20,
                rings=14,
            )
        )
        knee = _empty(prefix + "_Knee" + side, coll, hip, (0, 0, -0.31))
        objs.append(
            _ellipsoid(
                prefix + "_Shin" + side,
                pants,
                coll,
                knee,
                (0, 0, -0.14),
                (0.090 * scale, 0.098 * scale, 0.188 * scale),
                segs=20,
                rings=14,
            )
        )
        foot = _empty(prefix + "_Foot" + side, coll, knee, (0, 0, -0.30))
        objs.append(
            _ellipsoid(
                prefix + "_Shoe" + side,
                shoe,
                coll,
                foot,
                (0, -0.085, -0.062),
                (0.110 * scale, 0.198 * scale, 0.100 * scale),
                segs=20,
                rings=12,
            )
        )
        objs.append(
            _ellipsoid(
                prefix + "_Sole" + side,
                sole,
                coll,
                foot,
                (0, -0.085, -0.134),
                (0.113 * scale, 0.202 * scale, 0.036 * scale),
                segs=20,
                rings=10,
            )
        )
        pivots[side] = (hip, knee, foot)
    return objs, pivots


def set_legs(pivots, legs):
    hl, hr, kl, kr, fl, fr = legs
    for side, hip, knee, foot in (("L", hl, kl, fl), ("R", hr, kr, fr)):
        h, k, f = pivots[side]
        h.rotation_euler = (hip, 0.0, 0.0)
        k.rotation_euler = (knee, 0.0, 0.0)
        f.rotation_euler = (foot, 0.0, 0.0)


def _add_driver(obj, path, index, rig, prop, base=0.0):
    fc = obj.driver_add(path, index)
    d = fc.driver
    d.type = "SCRIPTED"
    v = d.variables.new()
    v.name = prop
    v.type = "SINGLE_PROP"
    v.targets[0].id = rig
    v.targets[0].data_path = '["' + prop + '"]'
    d.expression = prop if base is None else ("%.6f + %s" % (base, prop))
    return fc


def _bind_rig_drivers(rig, torso, head, armL, armR, eyes, accent, torso_base_z, accent_base_z):
    for p in spec.ALL_PROPS:
        rig[p] = 1.0 if p == "eye_open" else 0.0
    _add_driver(torso, "location", 2, rig, "body_bob", torso_base_z)
    _add_driver(torso, "rotation_euler", 0, rig, "body_lean", 0.0)
    _add_driver(torso, "rotation_euler", 2, rig, "torso_twist", 0.0)
    _add_driver(head, "rotation_euler", 0, rig, "head_pitch", 0.0)
    _add_driver(head, "rotation_euler", 1, rig, "head_roll", 0.0)
    _add_driver(head, "rotation_euler", 2, rig, "head_yaw", 0.0)
    _add_driver(armL, "rotation_euler", 0, rig, "arm_L_x", 0.0)
    _add_driver(armL, "rotation_euler", 1, rig, "arm_L_y", 0.0)
    _add_driver(armL, "rotation_euler", 2, rig, "arm_L_z", 0.0)
    _add_driver(armR, "rotation_euler", 0, rig, "arm_R_x", 0.0)
    _add_driver(armR, "rotation_euler", 1, rig, "arm_R_y", 0.0)
    _add_driver(armR, "rotation_euler", 2, rig, "arm_R_z", 0.0)
    _add_driver(eyes, "scale", 2, rig, "eye_open", None)
    _add_driver(accent, "rotation_euler", 0, rig, "accent_pitch", 0.0)
    _add_driver(accent, "rotation_euler", 1, rig, "accent_roll", 0.0)
    _add_driver(accent, "location", 2, rig, "accent_lift", accent_base_z)


def build_visitor(coll, seat_key):
    """Build a unified full-body visitor matching resident rig proportions & drivers."""
    info = spec.SEATS[seat_key]
    vid = info["id"]
    variant = info["variant"]
    pal = VISITOR_PALETTES[variant]
    ax, ay = info["anchor"]
    prefix = "Visitor_" + vid

    mp = "SR_Vis_" + vid + "_"
    M = dict(
        outfit=make_mat(mp + "Outfit", pal["outfit"], 0.56, 0.10),
        outfit_dark=make_mat(mp + "OutfitDark", pal["outfit_dark"], 0.56, 0.10),
        accent=make_mat(mp + "Accent", pal["accent"], 0.50, 0.14),
        accent_dark=make_mat(mp + "AccentDark", pal["accent_dark"], 0.50, 0.14),
        trim=make_mat(mp + "Trim", pal["trim"], 0.56, 0.10),
        pants=make_mat(mp + "Pants", pal["pants"], 0.58, 0.08),
        skin=make_mat(mp + "Skin", pal["skin"], 0.44, 0.14, sss=0.14),
        skin_warm=make_mat(mp + "SkinWarm", pal["skin_warm"], 0.46, 0.10, sss=0.12),
        hair=make_mat(mp + "Hair", pal["hair"], 0.45, 0.18),
        hair_dark=make_mat(mp + "HairDark", pal["hair_dark"], 0.46, 0.12),
        hair_hi=make_mat(mp + "HairHi", pal["hair_hi"], 0.38, 0.22),
        shoe=make_mat(mp + "Shoe", pal["shoe"], 0.50, 0.20),
        blush=make_mat(mp + "Blush", pal["blush"], 0.58, 0.05),
        mouth=make_mat("SR_Vis_Mouth", "#5B3A30", 0.52, 0.08),
        eye=make_mat("SR_Vis_Eye", "#2B211E", 0.18, 0.55),
        white=make_mat("SR_Vis_White", "#FFFFFF", 0.26, 0.25),
        sole=make_mat("SR_Vis_Sole", "#47322A", 0.62, 0.08),
        brass=make_mat("SR_Vis_Brass", "#D6A149", 0.24, 0.25, metal=0.88),
    )

    rig = _empty("RIG_" + vid, coll, None, (0.0, 0.0, 0.0))
    rig["visitor_seat"] = seat_key
    rig["visitor_variant"] = variant
    torso_base_z = 1.02
    accent_base_z = 0.62
    torso_p = _empty(prefix + "_TorsoPivot", coll, rig, (ax, ay, torso_base_z))
    head_p = _empty(prefix + "_HeadPivot", coll, torso_p, (0.0, -0.04, 0.42))
    armL_p = _empty(prefix + "_ArmLPivot", coll, torso_p, (-0.285, -0.05, 0.33))
    armR_p = _empty(prefix + "_ArmRPivot", coll, torso_p, (0.285, -0.05, 0.33))
    # EyesPivot positioned at face front for clean blinking scale around eye center
    eyes_p = _empty(prefix + "_EyesPivot", coll, head_p, (0.0, -0.28, 0.305))
    accent_p = _empty(prefix + "_AccentPivot", coll, head_p, (0.0, 0.0, accent_base_z))

    objs = []
    # ---- Torso + collar + badge ----
    objs.append(_ellipsoid(prefix + "_Torso", M["outfit"], coll, torso_p, (0, 0, 0.13), (0.255, 0.205, 0.32)))
    objs.append(_ellipsoid(prefix + "_TorsoFront", M["trim"], coll, torso_p, (0, -0.175, 0.10), (0.150, 0.055, 0.205)))
    objs.append(_ellipsoid(prefix + "_Neck", M["skin"], coll, torso_p, (0, -0.04, 0.41), (0.112, 0.112, 0.105)))
    for sx, tag in ((-1.0, "L"), (1.0, "R")):
        objs.append(
            _ellipsoid(
                prefix + "_Collar" + tag,
                M["trim"],
                coll,
                torso_p,
                (sx * 0.085, -0.19, 0.385),
                (0.08, 0.045, 0.055),
                rot=(0, 0, sx * -0.35),
                segs=18,
                rings=10,
            )
        )
    # Guest ID badge on chest
    objs.append(_ellipsoid(prefix + "_Badge", M["brass"], coll, torso_p, (0.11, -0.215, 0.22), (0.048, 0.018, 0.052), segs=16, rings=10))
    objs.append(_ellipsoid(prefix + "_BadgeDot", M["accent_dark"], coll, torso_p, (0.11, -0.232, 0.22), (0.026, 0.012, 0.028), segs=14, rings=8))

    # ---- Two-segment arms matching resident clay kinematics (reach keyboard cleanly!) ----
    # Relative to ArmLPivot at (ax ± 0.285, ay - 0.05, 1.35):
    # At bind pose, hands sit at (ax ± 0.205, ay - 0.498, 0.947) -> desk + 0.067!
    hands = {}
    for sx, tag, piv in ((-1.0, "L", armL_p), (1.0, "R", armR_p)):
        shoulder = (sx * 0.03, 0.0, 0.0)
        elbow = (sx * 0.095, -0.22, -0.25)
        wrist = (sx * -0.05, -0.43, -0.38)
        objs.append(_capsule_between(prefix + "_UpperArm_" + tag, M["outfit"], coll, piv, shoulder, elbow, 0.098))
        objs.append(_ellipsoid(prefix + "_Elbow_" + tag, M["outfit_dark"], coll, piv, elbow, (0.092, 0.092, 0.092), segs=18, rings=12))
        objs.append(_capsule_between(prefix + "_Forearm_" + tag, M["outfit"], coll, piv, elbow, wrist, 0.082))
        objs.append(_ellipsoid(prefix + "_Cuff_" + tag, M["trim"], coll, piv, (sx * -0.02, -0.39, -0.365), (0.082, 0.072, 0.055), segs=18, rings=10))
        h = _ellipsoid(
            prefix + "_Hand_" + tag,
            M["skin"],
            coll,
            piv,
            (sx * -0.08, -0.45, -0.403),
            (0.084, 0.102, 0.063),
            rot=(0, 0, sx * -0.18),
            segs=22,
            rings=14,
        )
        objs.append(h)
        objs.append(
            _ellipsoid(
                prefix + "_Thumb_" + tag,
                M["skin"],
                coll,
                piv,
                (sx * -0.165, -0.475, -0.399),
                (0.036, 0.055, 0.040),
                rot=(0, 0, sx * 0.35),
                segs=16,
                rings=10,
            )
        )
        hands[tag] = h

    # ---- Head + face ----
    hx, hy, hz = 0.335, 0.30, 0.315
    h_ctr = (0.0, 0.0, 0.30)
    objs.append(_ellipsoid(prefix + "_Head", M["skin"], coll, head_p, h_ctr, (hx, hy, hz), segs=34, rings=22))
    for sx, tag in ((-1.0, "L"), (1.0, "R")):
        objs.append(_ellipsoid(prefix + "_Ear" + tag, M["skin"], coll, head_p, (sx * 0.325, 0.01, 0.28), (0.072, 0.062, 0.092), segs=20, rings=12))
        objs.append(_ellipsoid(prefix + "_InnerEar" + tag, M["blush"], coll, head_p, (sx * 0.355, -0.028, 0.28), (0.030, 0.032, 0.048), segs=16, rings=10))
        # Eyes relative to eyes_p at (0, -0.28, 0.305)
        objs.append(_ellipsoid(prefix + "_Eye" + tag, M["eye"], coll, eyes_p, (sx * 0.125, -0.005, 0.0), (0.058, 0.042, 0.080), segs=22, rings=14))
        objs.append(_ellipsoid(prefix + "_Glint" + tag, M["white"], coll, eyes_p, (sx * 0.125 + 0.020, -0.040, 0.026), (0.019, 0.012, 0.023), segs=14, rings=10))
        objs.append(_ellipsoid(prefix + "_GlintS" + tag, M["white"], coll, eyes_p, (sx * 0.125 - 0.016, -0.040, -0.024), (0.009, 0.007, 0.011), segs=12, rings=8))
        objs.append(
            _ellipsoid(
                prefix + "_Brow" + tag,
                M["hair_dark"],
                coll,
                head_p,
                (sx * 0.125, -0.265, 0.415),
                (0.060, 0.020, 0.020),
                rot=(0, sx * 0.12, 0),
                segs=16,
                rings=10,
            )
        )
        objs.append(_ellipsoid(prefix + "_Blush" + tag, M["blush"], coll, head_p, (sx * 0.205, -0.245, 0.20), (0.064, 0.022, 0.038), segs=18, rings=10))
    objs.append(_ellipsoid(prefix + "_Nose", M["skin_warm"], coll, head_p, (0.0, -0.305, 0.265), (0.030, 0.033, 0.027), segs=16, rings=10))
    objs.append(_smile(prefix + "_Smile", M["mouth"], coll, head_p, -0.285, 0.202))

    # ---- Hair ----
    objs.append(_ellipsoid(prefix + "_HairCap", M["hair"], coll, head_p, (0.0, 0.055, 0.355), (0.355, 0.305, 0.31), segs=30, rings=18))
    hs = pal["hair_style"]
    if hs == "curly":
        objs.append(_ellipsoid(prefix + "_BangL", M["hair"], coll, head_p, (-0.12, -0.225, 0.51), (0.17, 0.095, 0.075), rot=(0, -0.24, 0), segs=20, rings=12))
        objs.append(_ellipsoid(prefix + "_BangR", M["hair"], coll, head_p, (0.12, -0.22, 0.51), (0.165, 0.095, 0.075), rot=(0, 0.24, 0), segs=20, rings=12))
        for sx, tag in ((-1.0, "L"), (1.0, "R")):
            objs.append(_ellipsoid(prefix + "_Curl" + tag, M["hair"], coll, head_p, (sx * 0.305, 0.04, 0.20), (0.085, 0.13, 0.15), segs=18, rings=12))
    elif hs == "bob":
        objs.append(_ellipsoid(prefix + "_Fringe", M["hair"], coll, head_p, (0.0, -0.225, 0.50), (0.24, 0.095, 0.075), segs=24, rings=12))
        for sx, tag in ((-1.0, "L"), (1.0, "R")):
            objs.append(_ellipsoid(prefix + "_Bob" + tag, M["hair"], coll, head_p, (sx * 0.295, -0.02, 0.23), (0.078, 0.11, 0.19), segs=20, rings=12))
    elif hs == "neat":
        objs.append(_ellipsoid(prefix + "_BangL", M["hair"], coll, head_p, (-0.11, -0.225, 0.51), (0.17, 0.095, 0.072), rot=(0, -0.22, 0), segs=20, rings=12))
        objs.append(_ellipsoid(prefix + "_BangR", M["hair"], coll, head_p, (0.12, -0.22, 0.51), (0.16, 0.095, 0.072), rot=(0, 0.22, 0), segs=20, rings=12))
        for sx, tag in ((-1.0, "L"), (1.0, "R")):
            objs.append(_ellipsoid(prefix + "_Side" + tag, M["hair"], coll, head_p, (sx * 0.30, -0.04, 0.28), (0.055, 0.085, 0.135), segs=16, rings=10))
    else:  # curtain
        objs.append(_ellipsoid(prefix + "_BangL", M["hair"], coll, head_p, (-0.13, -0.225, 0.51), (0.175, 0.095, 0.075), rot=(0, -0.20, 0), segs=20, rings=12))
        objs.append(_ellipsoid(prefix + "_BangR", M["hair"], coll, head_p, (0.13, -0.225, 0.51), (0.175, 0.095, 0.075), rot=(0, 0.20, 0), segs=20, rings=12))
        for sx, tag in ((-1.0, "L"), (1.0, "R")):
            objs.append(_ellipsoid(prefix + "_Lock" + tag, M["hair"], coll, head_p, (sx * 0.295, -0.03, 0.25), (0.072, 0.10, 0.175), segs=18, rings=12))
    objs.append(_ellipsoid(prefix + "_HairHi", M["hair_hi"], coll, head_p, (-0.10, -0.28, 0.55), (0.10, 0.025, 0.024), rot=(0, -0.20, 0), segs=16, rings=10))

    # ---- Distinct headwear per visitor ----
    hat = pal["hat"]
    if hat == "beanie":
        objs.append(_ellipsoid(prefix + "_BeanieDome", M["accent"], coll, accent_p, (0, 0.02, 0.01), (0.34, 0.31, 0.19), segs=28, rings=18))
        objs.append(_ellipsoid(prefix + "_BeanieBand", M["trim"], coll, accent_p, (0, 0.02, -0.055), (0.348, 0.316, 0.062), segs=28, rings=14))
        objs.append(_ellipsoid(prefix + "_BeaniePom", M["brass"], coll, accent_p, (0, 0.02, 0.20), (0.082, 0.082, 0.082), segs=18, rings=12))
    elif hat == "sunhat":
        objs.append(_ellipsoid(prefix + "_HatBrim", M["accent_dark"], coll, accent_p, (0, 0.0, -0.04), (0.43, 0.40, 0.045), segs=32, rings=14))
        objs.append(_ellipsoid(prefix + "_HatDome", M["accent"], coll, accent_p, (0, 0.0, 0.04), (0.29, 0.28, 0.15), segs=28, rings=16))
        objs.append(_ellipsoid(prefix + "_HatBand", M["trim"], coll, accent_p, (0, 0.0, -0.01), (0.298, 0.286, 0.040), segs=28, rings=12))
        objs.append(_ellipsoid(prefix + "_HatBow", M["outfit_dark"], coll, accent_p, (0.18, -0.21, 0.02), (0.065, 0.032, 0.042), segs=14, rings=10))
    elif hat == "beret":
        objs.append(_ellipsoid(prefix + "_BeretPuff", M["accent"], coll, accent_p, (0.03, 0.02, 0.03), (0.36, 0.32, 0.145), rot=(0.06, 0.14, 0.0), segs=28, rings=16))
        objs.append(_ellipsoid(prefix + "_BeretBand", M["accent_dark"], coll, accent_p, (0.0, 0.01, -0.04), (0.30, 0.28, 0.052), rot=(0.04, 0.10, 0.0), segs=26, rings=12))
        objs.append(_ellipsoid(prefix + "_BeretStem", M["accent_dark"], coll, accent_p, (0.06, 0.02, 0.175), (0.03, 0.03, 0.05), segs=12, rings=8))
        objs.append(_ellipsoid(prefix + "_BeretPin", M["brass"], coll, accent_p, (-0.17, -0.22, 0.00), (0.046, 0.026, 0.046), segs=16, rings=10))
    else:  # bucket hat
        objs.append(_ellipsoid(prefix + "_BucketBrim", M["accent_dark"], coll, accent_p, (0, 0.0, -0.045), (0.39, 0.36, 0.055), rot=(0.08, 0, 0), segs=30, rings=14))
        objs.append(_ellipsoid(prefix + "_BucketCrown", M["accent"], coll, accent_p, (0, 0.01, 0.05), (0.28, 0.26, 0.14), segs=28, rings=16))
        objs.append(_ellipsoid(prefix + "_BucketBand", M["trim"], coll, accent_p, (0, 0.01, -0.01), (0.292, 0.272, 0.040), segs=28, rings=12))

    # ---- Legs ----
    leg_objs, legs = add_legs(rig, prefix, coll, info["anchor"], M["pants"], M["shoe"], M["sole"])
    objs.extend(leg_objs)
    set_legs(legs, spec.SEATED_LEGS)

    _bind_rig_drivers(rig, torso_p, head_p, armL_p, armR_p, eyes_p, accent_p, torso_base_z, accent_base_z)
    return dict(
        key="seat%d" % seat_key,
        seat_key=seat_key,
        kind="visitor",
        id=vid,
        rig=rig,
        anchor=info["anchor"],
        objs=objs,
        legs=legs,
        hands=hands,
        pivots=dict(torso=torso_p, head=head_p, armL=armL_p, armR=armR_p, eyes=eyes_p, accent=accent_p),
    )
