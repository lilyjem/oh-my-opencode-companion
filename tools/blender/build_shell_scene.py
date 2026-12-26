"""Build Studio-Row-Shell.blend from Studio-Row-Refined.blend (read-only).

Adds collection SR_ShellTheater containing:
  - SH_Mira_Mug: ceramic coffee mug for Mira's shell-running sip animation (B1)
  - SH_Roomba_Root / SH_Roomba / SH_Roomba_Brush / SH_Roomba_Shadow: mini robot vacuum (B2)
  - SH_Desk_Coffee (+ SH_Desk_Coffee_Steam empty): Stage 1 desk coffee mug (>=5m)
  - SH_Desk_Pizza: Stage 2 kraft pizza box slightly open with cheese/pepperoni (>=15m)
  - SH_Window_Moon_*: Stage 3 twilight sky panes, crescent moon, and glowing stars (>=30m)

Also probes & prints verified head_yaw / torso_twist signs for left/right residents.

Usage:
  Blender -b Studio-Row-Refined.blend --python-exit-code 1 \
      --python artifacts/office-refined-tools/build_shell_scene.py
"""
import math
import os
import sys
import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

TOOLS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(TOOLS))
OUT_BLEND = os.path.join(REPO, "Studio-Row-Shell.blend")


def hex_lin(hexcol):
    h = hexcol.lstrip("#")
    def ch(v):
        v /= 255.0
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    return (ch(int(h[0:2], 16)), ch(int(h[2:4], 16)), ch(int(h[4:6], 16)), 1.0)


def make_mat(name, hexcol, rough=0.45, coat=0.18, emission=0.0, emission_hex=None):
    m = bpy.data.materials.get(name)
    if m is not None:
        return m
    col = hex_lin(hexcol)
    m = bpy.data.materials.new(name)
    m.diffuse_color = col
    m.use_nodes = True
    bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = col
    bsdf.inputs["Roughness"].default_value = rough
    if "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = coat
    if emission > 0.0:
        ecol = hex_lin(emission_hex or hexcol)
        bsdf.inputs["Emission Color"].default_value = ecol
        bsdf.inputs["Emission Strength"].default_value = emission
    return m


def make_blob_shadow_mat(name="SH_BlobShadow", strength=0.34):
    m = bpy.data.materials.get(name)
    if m is not None:
        return m
    m = bpy.data.materials.new(name)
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
    mult = nt.nodes.new("ShaderNodeMath")
    mult.operation = "MULTIPLY"
    mult.inputs[1].default_value = strength
    nt.links.new(tc.outputs["UV"], mp.inputs["Vector"])
    nt.links.new(mp.outputs["Vector"], grad.inputs["Vector"])
    nt.links.new(grad.outputs["Fac"], mult.inputs[0])
    nt.links.new(mult.outputs["Value"], mix.inputs["Fac"])
    nt.links.new(trans.outputs["BSDF"], mix.inputs[1])
    nt.links.new(diff.outputs["BSDF"], mix.inputs[2])
    nt.links.new(mix.outputs["Shader"], out.inputs["Surface"])
    return m


def link_obj(ob, coll, parent=None, loc=(0, 0, 0), rot=(0, 0, 0)):
    coll.objects.link(ob)
    if parent is not None:
        ob.parent = parent
        ob.matrix_parent_inverse = Matrix.Identity(4)
    ob.location = Vector(loc)
    ob.rotation_euler = Euler(rot, "XYZ")
    return ob


def make_empty(name, coll, parent=None, loc=(0, 0, 0)):
    ob = bpy.data.objects.new(name, None)
    ob.empty_display_size = 0.12
    return link_obj(ob, coll, parent, loc)


def make_cyl(name, mat, coll, parent, radius, depth, loc=(0, 0, 0), rot=(0, 0, 0), segs=32, bevel=0.0):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=segs, radius1=radius, radius2=radius, depth=depth)
    if bevel > 0.0:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=bevel, offset_type="OFFSET", segments=3, profile=0.5, affect="EDGES")
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    for p in me.polygons:
        p.use_smooth = True
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    return link_obj(ob, coll, parent, loc, rot)


def make_box(name, mat, coll, parent, size, loc=(0, 0, 0), rot=(0, 0, 0), bevel=0.0):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co.x *= size[0]
        v.co.y *= size[1]
        v.co.z *= size[2]
    if bevel > 0.0:
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=bevel, offset_type="OFFSET", segments=2, profile=0.5, affect="EDGES")
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    for p in me.polygons:
        p.use_smooth = True
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    return link_obj(ob, coll, parent, loc, rot)


def make_sphere(name, mat, coll, parent, radius, loc=(0, 0, 0), scale=(1, 1, 1), segs=20):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=segs, v_segments=max(10, segs // 2), radius=radius)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    for p in me.polygons:
        p.use_smooth = True
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    link_obj(ob, coll, parent, loc)
    ob.scale = Vector(scale)
    return ob


def make_torus_arc(name, mat, coll, parent, major_r, minor_r, loc=(0, 0, 0), rot=(0, 0, 0), arc=math.pi * 2.0, major_segs=28, minor_segs=12):
    bm = bmesh.new()
    rings = []
    closed = abs(arc - math.pi * 2.0) < 1e-4
    count = major_segs if closed else major_segs + 1
    for i in range(count):
        a = arc * (i / float(major_segs)) - arc * 0.5
        ca, sa = math.cos(a), math.sin(a)
        ring = []
        for j in range(minor_segs):
            b = math.pi * 2.0 * (j / float(minor_segs))
            cb, sb = math.cos(b), math.sin(b)
            r = major_r + minor_r * cb
            v = bm.verts.new((r * ca, r * sa, minor_r * sb))
            ring.append(v)
        rings.append(ring)
    n_rings = len(rings)
    for i in range(n_rings if closed else n_rings - 1):
        r0 = rings[i]
        r1 = rings[(i + 1) % n_rings]
        for j in range(minor_segs):
            j1 = (j + 1) % minor_segs
            bm.faces.new((r0[j], r1[j], r1[j1], r0[j1]))
    if not closed:
        bm.faces.new(list(reversed(rings[0])))
        bm.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    for p in me.polygons:
        p.use_smooth = True
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    return link_obj(ob, coll, parent, loc, rot)


def build_mug(prefix, coll, parent, loc, radius=0.145, height=0.26, with_coaster=False):
    m_cream = make_mat("SH_Ceramic_Cream", "#FFF6EA", rough=0.28, coat=0.45)
    m_band = make_mat("SH_Ceramic_Coral", "#EC826C", rough=0.30, coat=0.42)
    m_coffee = make_mat("SH_Espresso", "#3D2418", rough=0.18, coat=0.65)
    m_foam = make_mat("SH_LatteFoam", "#F4DFC6", rough=0.70, coat=0.05)
    m_wood = make_mat("SH_Coaster_Wood", "#BA8C62", rough=0.58, coat=0.12)

    root = make_empty(prefix + "_Root", coll, parent, loc)
    z0 = 0.0
    if with_coaster:
        make_cyl(prefix + "_Coaster", m_wood, coll, root, radius * 1.24, 0.030, loc=(0, 0, 0.015), bevel=0.008)
        z0 = 0.030
    make_cyl(prefix + "_Body", m_cream, coll, root, radius, height, loc=(0, 0, z0 + height * 0.5), bevel=radius * 0.14)
    make_cyl(prefix + "_Band", m_band, coll, root, radius * 1.018, height * 0.24, loc=(0, 0, z0 + height * 0.50), bevel=0.008)
    make_cyl(prefix + "_RimInner", m_coffee, coll, root, radius * 0.80, 0.025, loc=(0, 0, z0 + height - 0.010))
    make_cyl(prefix + "_Foam", m_foam, coll, root, radius * 0.42, 0.014, loc=(radius * 0.12, -radius * 0.08, z0 + height + 0.003))
    # Handle on +X side so it reads clearly in isometric camera
    make_torus_arc(
        prefix + "_Handle", m_cream, coll, root,
        major_r=radius * 0.54, minor_r=radius * 0.15,
        loc=(radius * 0.96, 0.0, z0 + height * 0.52),
        rot=(math.pi * 0.5, 0.0, 0.0),
        arc=math.pi * 1.15,
    )
    return root, z0 + height


def build_roomba(coll):
    m_body = make_mat("SH_Roomba_Cream", "#FFF4E6", rough=0.30, coat=0.38)
    m_mint = make_mat("SH_Roomba_Mint", "#74CFC0", rough=0.35, coat=0.30)
    m_dark = make_mat("SH_Roomba_Dark", "#2E2A2D", rough=0.22, coat=0.55)
    m_led = make_mat("SH_Roomba_LED", "#52E5CE", rough=0.20, coat=0.40, emission=2.0)
    m_btn = make_mat("SH_Roomba_Button", "#F07F6B", rough=0.32, coat=0.35)
    m_brush = make_mat("SH_Roomba_Brush", "#3F4952", rough=0.60, coat=0.05)

    root = make_empty("SH_Roomba_Root", coll, None, (0.0, 1.55, 0.088))
    # Main puck (radius 0.34, height 0.13)
    make_cyl("SH_Roomba_Body", m_body, coll, root, 0.34, 0.115, loc=(0, 0, 0.072), bevel=0.028, segs=36)
    make_cyl("SH_Roomba_Bumper", m_mint, coll, root, 0.352, 0.056, loc=(0, 0, 0.045), bevel=0.014, segs=36)
    # Recessed top accent ring + glowing teal LED ring
    make_cyl("SH_Roomba_TopRing", m_dark, coll, root, 0.23, 0.020, loc=(0, 0, 0.128), bevel=0.006, segs=32)
    make_torus_arc("SH_Roomba_LEDRing", m_led, coll, root, major_r=0.195, minor_r=0.014, loc=(0, 0, 0.140), major_segs=32, minor_segs=10)
    make_cyl("SH_Roomba_TopCap", m_body, coll, root, 0.175, 0.022, loc=(0, 0, 0.136), bevel=0.006, segs=28)
    # Cute coral button & espresso eye dots facing +X (forward direction)
    make_cyl("SH_Roomba_Button", m_btn, coll, root, 0.046, 0.022, loc=(0.0, 0.0, 0.148), bevel=0.006, segs=20)
    make_box("SH_Roomba_Sensor", m_dark, coll, root, (0.045, 0.22, 0.036), loc=(0.335, 0.0, 0.068), bevel=0.008)
    make_sphere("SH_Roomba_EyeL", m_dark, coll, root, 0.025, loc=(0.115, 0.068, 0.146))
    make_sphere("SH_Roomba_EyeR", m_dark, coll, root, 0.025, loc=(0.115, -0.068, 0.146))

    # Spinning 3-spoke side brush at front-right (+X, -Y)
    brush_pivot = make_empty("SH_Roomba_Brush", coll, root, (0.26, -0.22, 0.022))
    make_cyl("SH_Roomba_BrushHub", m_dark, coll, brush_pivot, 0.028, 0.020, segs=12)
    for k in range(3):
        ang = k * (math.pi * 2.0 / 3.0)
        make_box(
            f"SH_Roomba_BrushArm{k}", m_brush, coll, brush_pivot,
            (0.14, 0.016, 0.010),
            loc=(math.cos(ang) * 0.072, math.sin(ang) * 0.072, 0.0),
            rot=(0.0, 0.0, ang),
        )

    # Analytical feathered contact shadow plane
    m_sh = make_blob_shadow_mat("SH_RoombaShadowMat", strength=0.38)
    bm = bmesh.new()
    s = 0.56
    vs = [bm.verts.new((-s, -s, 0.0)), bm.verts.new((s, -s, 0.0)), bm.verts.new((s, s, 0.0)), bm.verts.new((-s, s, 0.0))]
    f = bm.faces.new(vs)
    uv = bm.loops.layers.uv.new("UVMap")
    for loop, coord in zip(f.loops, ((0, 0), (1, 0), (1, 1), (0, 1))):
        loop[uv].uv = coord
    me = bpy.data.meshes.new("SH_Roomba_Shadow")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(m_sh)
    sh = bpy.data.objects.new("SH_Roomba_Shadow", me)
    sh.visible_shadow = False
    link_obj(sh, coll, root, (0.0, 0.0, 0.008))
    return root


def build_pizza(coll):
    m_cream = make_mat("SH_Pizza_BoxCream", "#FFF4E3", rough=0.48, coat=0.14)
    m_red = make_mat("SH_Pizza_Red", "#DC4E44", rough=0.45, coat=0.18)
    m_kraft_dark = make_mat("SH_Pizza_KraftDark", "#B58550", rough=0.76, coat=0.04)
    m_crust = make_mat("SH_Pizza_Crust", "#DE9D55", rough=0.68, coat=0.06)
    m_cheese = make_mat("SH_Pizza_Cheese", "#F9CF48", rough=0.40, coat=0.22)
    m_pep = make_mat("SH_Pizza_Pepperoni", "#C93D35", rough=0.45, coat=0.20)
    m_basil = make_mat("SH_Pizza_Basil", "#3E8E5A", rough=0.50, coat=0.15)

    # Clear front-right wood corner of CommandDesk (x<=1.68, y>=5.10), completely clear of MonitorR & plaque.
    root = make_empty("SH_Desk_Pizza_Root", coll, None, (1.28, 5.34, 0.98))
    root.rotation_euler = Euler((0.0, 0.0, -0.22), "XYZ")
    # Cream & coral-red classic pizza box base
    make_box("SH_Pizza_Base", m_cream, coll, root, (0.52, 0.48, 0.062), loc=(0, 0, 0.031), bevel=0.008)
    make_box("SH_Pizza_BaseStripe", m_red, coll, root, (0.526, 0.486, 0.020), loc=(0, 0, 0.032), bevel=0.003)
    make_box("SH_Pizza_Inner", m_kraft_dark, coll, root, (0.47, 0.43, 0.012), loc=(0, 0, 0.060))
    # Cheese & crust disc peeking out the front opening
    make_cyl("SH_Pizza_Crust", m_crust, coll, root, 0.21, 0.022, loc=(0.0, -0.02, 0.068), segs=24)
    make_cyl("SH_Pizza_Cheese", m_cheese, coll, root, 0.185, 0.024, loc=(0.0, -0.02, 0.071), segs=24)
    for idx, (px, py) in enumerate([(-0.07, -0.07), (0.06, -0.09), (0.01, 0.03), (-0.09, 0.03), (0.09, 0.02)]):
        make_cyl(f"SH_Pizza_Pep{idx}", m_pep, coll, root, 0.034, 0.012, loc=(px, py, 0.084), segs=14)
    # Hinged lid cracked open ~24 degrees at back (+Y) edge with bold red/green emblem
    lid_pivot = make_empty("SH_Pizza_LidPivot", coll, root, (0.0, 0.235, 0.064))
    lid_pivot.rotation_euler = Euler((-math.radians(24.0), 0.0, 0.0), "XYZ")
    make_box("SH_Pizza_Lid", m_cream, coll, lid_pivot, (0.54, 0.50, 0.024), loc=(0.0, -0.235, 0.012), bevel=0.006)
    make_cyl("SH_Pizza_Sticker", m_red, coll, lid_pivot, 0.12, 0.008, loc=(0.0, -0.235, 0.026), segs=28)
    make_cyl("SH_Pizza_StickerLeaf", m_basil, coll, lid_pivot, 0.048, 0.010, loc=(0.0, -0.235, 0.028), segs=16)
    return root


def build_window_moon(coll):
    m_sky = make_mat("SH_NightSky", "#1B2447", rough=0.90, coat=0.0, emission=0.95, emission_hex="#253263")
    m_moon = make_mat("SH_MoonGlow", "#FFE894", rough=0.25, coat=0.0, emission=2.6, emission_hex="#FFE380")
    m_star = make_mat("SH_StarGlow", "#FFF5CC", rough=0.25, coat=0.0, emission=2.4, emission_hex="#FFF1BA")
    m_mask = make_mat("SH_MoonCut", "#1B2447", rough=0.90, coat=0.0, emission=0.95, emission_hex="#253263")

    root = make_empty("SH_Window_Moon_Root", coll, None, (0, 0, 0))
    # Place night sky panes just behind Sunroom_Window_Glass_1..3 (glass x=-4.215..-4.165)
    # Frames sit at x=-4.31..-4.20, mullions at x=-4.178..-4.133, so x=-4.198 sits behind mullions & inside frames!
    for i in (1, 2, 3):
        glass = bpy.data.objects[f"Sunroom_Window_Glass_{i}"]
        bb = [glass.matrix_world @ Vector(c) for c in glass.bound_box]
        y0, y1 = min(p.y for p in bb), max(p.y for p in bb)
        z0, z1 = min(p.z for p in bb), max(p.z for p in bb)
        cy, cz = (y0 + y1) * 0.5, (z0 + z1) * 0.5
        make_box(f"SH_Window_Sky_{i}", m_sky, coll, root, (0.012, (y1 - y0) + 0.04, (z1 - z0) + 0.04), loc=(-4.198, cy, cz))

    # Build a crisp crescent moon in Window 2 (upper-left pane region, visible in ortho camera!)
    # Ortho camera views from (+X, -Y, +Z), so inside the window face normal is +X.
    mc_y, mc_z = -4.22, 2.26
    make_cyl("SH_Moon_Disc", m_moon, coll, root, 0.25, 0.016, loc=(-4.184, mc_y, mc_z), rot=(0.0, math.pi * 0.5, 0.0), segs=32)
    make_cyl("SH_Moon_Shadow", m_mask, coll, root, 0.22, 0.020, loc=(-4.181, mc_y + 0.11, mc_z + 0.06), rot=(0.0, math.pi * 0.5, 0.0), segs=32)

    # Scatter 7 twinkling glowing star dots across all 3 panes
    stars = [
        (-5.70, 2.40, 0.045), (-5.10, 1.92, 0.032),
        (-3.60, 2.50, 0.040), (-3.55, 1.75, 0.030),
        (-2.82, 2.38, 0.048), (-2.18, 2.10, 0.034), (-2.75, 1.65, 0.028),
    ]
    for idx, (sy, sz, sr) in enumerate(stars):
        make_cyl(f"SH_Star_{idx}", m_star, coll, root, sr, 0.014, loc=(-4.184, sy, sz), rot=(0.0, math.pi * 0.5, 0.0), segs=12)
    return root


def probe_rig_directions():
    print("=== RIG DIRECTION PROBE ===")
    for name, rig_name, eye_l, eye_r in [
        ("Observer (L)", "RIG_Observer", "Observer_Eye_L", "Observer_Eye_R"),
        ("Designer (R)", "RIG_Designer", "Designer_Eye_L", "Designer_Eye_R"),
    ]:
        rig = bpy.data.objects[rig_name]
        for prop in ("head_yaw", "torso_twist"):
            saved_y = float(rig.get("head_yaw", 0.0))
            saved_t = float(rig.get("torso_twist", 0.0))
            vals = {}
            for v in (-0.5, 0.0, 0.5):
                rig["head_yaw"] = 0.0
                rig["torso_twist"] = 0.0
                rig[prop] = v
                rig.update_tag()
                bpy.context.view_layer.update()
                el = bpy.data.objects[eye_l].matrix_world.translation
                er = bpy.data.objects[eye_r].matrix_world.translation
                mid = (el + er) * 0.5
                vals[v] = (round(mid.x, 3), round(mid.y, 3))
            rig["head_yaw"] = saved_y
            rig["torso_twist"] = saved_t
            rig.update_tag()
            print(f"  {name} {prop}: {vals}")


def main():
    scene = bpy.data.scenes["Studio Row"]
    if bpy.context.window:
        bpy.context.window.scene = scene

    # Recreate clean SR_ShellTheater collection
    old = bpy.data.collections.get("SR_ShellTheater")
    if old is not None:
        for ob in list(old.objects):
            bpy.data.objects.remove(ob, do_unlink=True)
        bpy.data.collections.remove(old)
    coll = bpy.data.collections.new("SR_ShellTheater")
    scene.collection.children.link(coll)

    # B1: Mira's handheld mug (world-positioned during render, kept upright cleanly!)
    mira_mug, _ = build_mug("SH_Mira_Mug", coll, None, (0.38, 5.56, 2.02), radius=0.145, height=0.25, with_coaster=False)

    # B2: Roomba cruising on the central pink runner rug
    build_roomba(coll)

    # Stage 1: Desk coffee mug (chunkier front-left open wood corner on CommandDesk)
    desk_coffee, top_z = build_mug("SH_Desk_Coffee", coll, None, (-0.72, 5.29, 0.98), radius=0.145, height=0.26, with_coaster=True)
    make_empty("SH_Desk_Coffee_Steam", coll, desk_coffee, (0.0, 0.0, top_z + 0.06))

    # Stage 2: Pizza box (front-right open wood corner on CommandDesk)
    build_pizza(coll)

    # Stage 3: Night sky + crescent moon + stars behind sunroom windows
    build_window_moon(coll)

    # Verify kinematics before saving
    probe_rig_directions()

    # Keep all shell props hidden by default in Viewport/Render so Studio-Row-Shell matches Refined unless enabled
    for ob in coll.objects:
        ob.hide_render = True

    bpy.ops.wm.save_as_mainfile(filepath=OUT_BLEND)
    print(f"SAVED {OUT_BLEND} with {len(coll.objects)} objects in SR_ShellTheater")


if __name__ == "__main__":
    main()
