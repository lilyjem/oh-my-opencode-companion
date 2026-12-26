"""Single source of truth for Studio Row Refined (1500x1200, Cycles Metal + Holdout).

Shared by build_refined_scene.py, calibrate_preview.py, render_seated.py,
pack_seated.py, render_report.py, and pack_report.py.
"""
import math

CANVAS = (1500, 1200)
ASPECT = "5:4"
FPS = 12
PAGE_LIMIT = 2048

ROLE_ORDER = [
    "orchestrator",
    "observer",
    "council",
    "oracle",
    "designer",
    "explorer",
    "fixer",
]
ACP_ORDER = ["acp1", "acp2", "acp3", "acp4"]
SEAT_ORDER = ROLE_ORDER + ACP_ORDER

# Back-to-front painter's order (matches src/app/office/art.rs DRAW_ORDER).
DRAW_ORDER = [3, 0, 2, 6, 1, 5, 4, 9, 7, 10, 8]

SHEET_COLS = 5
RESIDENT_ROWS = 5
VISITOR_ROWS = 2
CELL_FRAMES = 5
ROW_LABELS = ["normal_work", "rest", "two_tasks", "three_tasks", "four_plus_tasks"]
ROW_FOR_LOAD = {"0": 1, "1": 0, "2": 2, "3": 3, "4+": 4}
FRAME_MS = {0: 250, 1: 150, 2: 120, 3: 95, 4: 75}

# Report trip timing (12 fps, 60 frames per seat, 18 lead ack frames).
TRIP_FRAMES = 60
LEAD_FRAMES = 18
LEAD_SEAT = 0
REPORT_SEATS = list(range(1, 11))
RISE_END = 5
WALK_END = 23
HANDOFF_START = 24
TRANSFER_FRAME = 32
HANDOFF_END = 41
RETURN_START = 42
WALK_BACK_END = 53
SIT_END = 59
LEAD_TRANSFER = 8
DOC_VISIBLE_SEAT = (2, TRANSFER_FRAME - 1)
DOC_VISIBLE_LEAD = (LEAD_TRANSFER, LEAD_FRAMES - 1)

# Desk & seat geometry (world units).
# Resident desks: Desk_L1..L3 (cx=-2.50), Desk_R1..R3 (cx=+2.50), cy in {0.30, 2.20, 4.10}.
# All 6 resident desks share a clean consistent ergonomic layout shifted +0.18 in X
# so chair, character, keyboard, and mat all align while the angled monitor sits
# cleanly on the back-left corner.
SEATS = {
    0: dict(
        id="orchestrator",
        title="Mira",
        plaque="ORCHESTRATOR",
        desk="CommandDesk",
        kind="resident",
        accent="#F2846E",
        accent_dark="#C95F4D",
        screen_base="#F0A87A",
        cx=0.0,
        cy=5.62,
        z_top=0.98,
        char_x=0.0,
        orig_char_x=0.0,
        anchor=(0.0, 6.30),
        chair_y=6.42,
        kbd_pos=(0.0, 5.78, 0.98),
        kbd_size=(0.84, 0.28),
        mat_pos=(0.06, 5.76, 0.98),
        mat_size=(1.32, 0.44),
        mouse_pos=(0.55, 5.78, 0.98),
        plaque_pos=(0.0, 5.14, 0.98),
        plaque_width=1.80,
        plaque_height=0.28,
        plaque_tilt_x=0.40,
        plaque_yaw_z=0.14,
        monitors=[
            ("CommandDesk_MonitorL", (-1.08, 5.66), math.radians(36.0)),
            ("CommandDesk_MonitorR", (1.08, 5.66), math.radians(-18.0)),
        ],
        pants="SR_Cloth_Fixer_Teal",
        shoe="SR_Cloth_Fixer_Cream",
        sole="SR_Espresso_Dark",
    ),
    1: dict(
        id="observer",
        title="Observer",
        plaque="OBSERVER",
        desk="Desk_L1",
        kind="resident",
        accent="#6BB6E8",
        accent_dark="#3E79A8",
        screen_base="#5CC9A4",
        cx=-2.50,
        cy=0.30,
        z_top=0.88,
        char_x=-2.32,
        orig_char_x=-2.70,
        anchor=(-2.32, 1.07),
        chair_y=1.13,
        kbd_pos=(-2.32, 0.51, 0.88),
        kbd_size=(0.58, 0.21),
        mat_pos=(-2.27, 0.49, 0.88),
        mat_size=(0.90, 0.38),
        mouse_pos=(-1.93, 0.51, 0.88),
        plaque_pos=(-2.04, -0.09, 0.88),
        plaque_width=0.92,
        plaque_height=0.25,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("Desk_L1_Monitor", (-3.04, 0.44), math.radians(48.0))],
        route=[(-2.32, 1.07), (-0.78, 1.20), (-0.85, 4.80)],
        pants="SR_Cloth_Observer_Navy",
        shoe="SR_Cloth_Observer_Cream",
        sole="SR_Espresso_Dark",
    ),
    2: dict(
        id="council",
        title="Council",
        plaque="COUNCIL",
        desk="Desk_L2",
        kind="resident",
        accent="#C893E6",
        accent_dark="#7B4C96",
        screen_base="#ED9A74",
        cx=-2.50,
        cy=2.20,
        z_top=0.88,
        char_x=-2.32,
        orig_char_x=-2.30,
        anchor=(-2.32, 2.97),
        chair_y=3.03,
        kbd_pos=(-2.32, 2.41, 0.88),
        kbd_size=(0.58, 0.21),
        mat_pos=(-2.27, 2.39, 0.88),
        mat_size=(0.90, 0.38),
        mouse_pos=(-1.93, 2.41, 0.88),
        plaque_pos=(-2.04, 1.81, 0.88),
        plaque_width=0.92,
        plaque_height=0.25,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("Desk_L2_Monitor", (-3.04, 2.34), math.radians(48.0))],
        route=[(-2.32, 2.97), (-0.78, 2.97), (-0.85, 4.80)],
        pants="SR_Cloth_Council_PlumDark",
        shoe="SR_Cloth_Council_Cream",
        sole="SR_Espresso_Dark",
    ),
    3: dict(
        id="oracle",
        title="Oracle",
        plaque="ORACLE",
        desk="Desk_L3",
        kind="resident",
        accent="#9C7BF2",
        accent_dark="#5A3FA6",
        screen_base="#6CB2F0",
        cx=-2.50,
        cy=4.10,
        z_top=0.88,
        char_x=-2.32,
        orig_char_x=-2.70,
        anchor=(-2.32, 4.87),
        chair_y=4.93,
        kbd_pos=(-2.32, 4.31, 0.88),
        kbd_size=(0.58, 0.21),
        mat_pos=(-2.27, 4.29, 0.88),
        mat_size=(0.90, 0.38),
        mouse_pos=(-1.93, 4.31, 0.88),
        plaque_pos=(-2.04, 3.71, 0.88),
        plaque_width=0.92,
        plaque_height=0.25,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("Desk_L3_Monitor", (-3.04, 4.24), math.radians(48.0))],
        route=[(-2.32, 4.87), (-1.20, 4.76), (-0.85, 4.80)],
        pants="SR_Cloth_Oracle_VioletDark",
        shoe="SR_Cloth_Oracle_Gold",
        sole="SR_Espresso_Dark",
    ),
    4: dict(
        id="designer",
        title="Designer",
        plaque="DESIGNER",
        desk="Desk_R1",
        kind="resident",
        accent="#F29182",
        accent_dark="#B8564B",
        screen_base="#F0C454",
        cx=2.50,
        cy=0.30,
        z_top=0.88,
        char_x=2.68,
        orig_char_x=2.30,
        anchor=(2.68, 1.07),
        chair_y=1.13,
        kbd_pos=(2.68, 0.51, 0.88),
        kbd_size=(0.58, 0.21),
        mat_pos=(2.73, 0.49, 0.88),
        mat_size=(0.90, 0.38),
        mouse_pos=(3.07, 0.51, 0.88),
        plaque_pos=(2.96, -0.09, 0.88),
        plaque_width=0.92,
        plaque_height=0.25,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("Desk_R1_Monitor", (1.96, 0.44), math.radians(48.0))],
        route=[(2.68, 1.07), (0.78, 1.20), (-0.85, 4.80)],
        pants="SR_Cloth_Designer_SageDark",
        shoe="SR_Cloth_Designer_Coral",
        sole="SR_Espresso_Dark",
    ),
    5: dict(
        id="explorer",
        title="Explorer",
        plaque="EXPLORER",
        desk="Desk_R2",
        kind="resident",
        accent="#55B09B",
        accent_dark="#2D7565",
        screen_base="#AE8EE8",
        cx=2.50,
        cy=2.20,
        z_top=0.88,
        char_x=2.68,
        orig_char_x=2.70,
        anchor=(2.68, 2.97),
        chair_y=3.03,
        kbd_pos=(2.68, 2.41, 0.88),
        kbd_size=(0.58, 0.21),
        mat_pos=(2.73, 2.39, 0.88),
        mat_size=(0.90, 0.38),
        mouse_pos=(3.07, 2.41, 0.88),
        plaque_pos=(2.96, 1.81, 0.88),
        plaque_width=0.92,
        plaque_height=0.25,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("Desk_R2_Monitor", (1.96, 2.34), math.radians(48.0))],
        route=[(2.68, 2.97), (0.78, 2.97), (-0.85, 4.80)],
        pants="SR_Cloth_Explorer_KhakiDark",
        shoe="SR_Cloth_Explorer_Leather",
        sole="SR_Espresso_Dark",
    ),
    6: dict(
        id="fixer",
        title="Fixer",
        plaque="FIXER",
        desk="Desk_R3",
        kind="resident",
        accent="#F2B84B",
        accent_dark="#B57B1B",
        screen_base="#6CB2F0",
        cx=2.50,
        cy=4.10,
        z_top=0.88,
        char_x=2.68,
        orig_char_x=2.30,
        anchor=(2.68, 4.87),
        chair_y=4.93,
        kbd_pos=(2.68, 4.31, 0.88),
        kbd_size=(0.58, 0.21),
        mat_pos=(2.73, 4.29, 0.88),
        mat_size=(0.90, 0.38),
        mouse_pos=(3.07, 4.31, 0.88),
        plaque_pos=(2.96, 3.71, 0.88),
        plaque_width=0.92,
        plaque_height=0.25,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("Desk_R3_Monitor", (1.96, 4.24), math.radians(48.0))],
        route=[(2.68, 4.87), (1.42, 4.76), (0.50, 4.35), (-0.70, 4.30), (-0.85, 4.80)],
        pants="SR_Cloth_Fixer_Teal",
        shoe="SR_Cloth_Fixer_Cream",
        sole="SR_Espresso_Dark",
    ),
    7: dict(
        id="acp1",
        title="acp1",
        plaque="ACP 1",
        desk="ACP1_Desk",
        kind="visitor",
        variant="A",
        accent="#5CC2B3",
        accent_dark="#317D74",
        screen_base="#5CC9A4",
        cx=-2.12,
        cy=-4.78,
        z_top=0.88,
        char_x=-1.94,
        anchor=(-1.94, -4.08),
        chair_y=-3.96,
        kbd_pos=(-1.94, -4.58, 0.88),
        kbd_size=(0.56, 0.20),
        mat_pos=(-1.89, -4.60, 0.88),
        mat_size=(0.86, 0.36),
        mouse_pos=(-1.56, -4.58, 0.88),
        plaque_pos=(-1.66, -5.15, 0.88),
        plaque_width=0.74,
        plaque_height=0.23,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("ACP1_Desk_Monitor", (-2.64, -4.65), math.radians(48.0))],
        route=[(-1.94, -4.08), (-0.78, -4.06), (-0.85, 4.80)],
    ),
    8: dict(
        id="acp2",
        title="acp2",
        plaque="ACP 2",
        desk="ACP2_Desk",
        kind="visitor",
        variant="B",
        accent="#C19EEB",
        accent_dark="#7856A3",
        screen_base="#F0C454",
        cx=2.12,
        cy=-4.78,
        z_top=0.88,
        char_x=2.30,
        anchor=(2.30, -4.08),
        chair_y=-3.96,
        kbd_pos=(2.30, -4.58, 0.88),
        kbd_size=(0.56, 0.20),
        mat_pos=(2.35, -4.60, 0.88),
        mat_size=(0.86, 0.36),
        mouse_pos=(2.68, -4.58, 0.88),
        plaque_pos=(2.58, -5.15, 0.88),
        plaque_width=0.74,
        plaque_height=0.23,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("ACP2_Desk_Monitor", (1.60, -4.65), math.radians(48.0))],
        route=[(2.30, -4.08), (0.78, -4.06), (-0.85, 4.80)],
    ),
    9: dict(
        id="acp3",
        title="acp3",
        plaque="ACP 3",
        desk="ACP3_Desk",
        kind="visitor",
        variant="C",
        accent="#9AB86E",
        accent_dark="#5A7336",
        screen_base="#6CB2F0",
        cx=-2.12,
        cy=-2.98,
        z_top=0.88,
        char_x=-1.94,
        anchor=(-1.94, -2.28),
        chair_y=-2.16,
        kbd_pos=(-1.94, -2.78, 0.88),
        kbd_size=(0.56, 0.20),
        mat_pos=(-1.89, -2.80, 0.88),
        mat_size=(0.86, 0.36),
        mouse_pos=(-1.56, -2.78, 0.88),
        plaque_pos=(-1.66, -3.35, 0.88),
        plaque_width=0.74,
        plaque_height=0.23,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("ACP3_Desk_Monitor", (-2.64, -2.85), math.radians(48.0))],
        route=[(-1.94, -2.28), (-0.78, -2.28), (-0.85, 4.80)],
    ),
    10: dict(
        id="acp4",
        title="acp4",
        plaque="ACP 4",
        desk="ACP4_Desk",
        kind="visitor",
        variant="D",
        accent="#E88296",
        accent_dark="#A34559",
        screen_base="#AE8EE8",
        cx=2.12,
        cy=-2.98,
        z_top=0.88,
        char_x=2.30,
        anchor=(2.30, -2.28),
        chair_y=-2.16,
        kbd_pos=(2.30, -2.78, 0.88),
        kbd_size=(0.56, 0.20),
        mat_pos=(2.35, -2.80, 0.88),
        mat_size=(0.86, 0.36),
        mouse_pos=(2.68, -2.78, 0.88),
        plaque_pos=(2.58, -3.35, 0.88),
        plaque_width=0.74,
        plaque_height=0.23,
        plaque_tilt_x=0.42,
        plaque_yaw_z=0.18,
        monitors=[("ACP4_Desk_Monitor", (1.60, -2.85), math.radians(48.0))],
        route=[(2.30, -2.28), (0.78, -2.28), (-0.85, 4.80)],
    ),
}

SEAT_INDEX_BY_ID = {SEATS[k]["id"]: k for k in SEATS}


def seat_depth_score(x, y, z=0.06):
    return 0.4635 * x - 0.687 * y + 0.559 * z


SEAT_SCORE = {k: seat_depth_score(*SEATS[k]["anchor"]) for k in SEATS}

# Reception & handoff constants (shared with report exporter).
RECEPTION = (-0.85, 4.80)
MIRA_POS = (0.0, 6.30)
HANDOFF_HEADING = 2.626044  # direction RECEPTION -> MIRA_POS
CARRY_DOC = dict(dx=-0.42, dy=-0.52, dz=1.34, rx=0.15, ry=-0.08, rz=0.10)
PRESENT_DOC = dict(dx=-0.05, dy=-0.60, dz=1.50, rx=0.12, ry=0.0, rz=-1.30)
PRESENT_LEAN = {"resident": 0.42, "visitor": 0.42}
PRESENT_TWIST = -0.35
PRESENT_HEAD_YAW = 0.30
PRESENT_HEAD_PITCH = -0.06
PRESENT_ARMS = {
    "resident": dict(L=(-1.581, 0.445, 0.50), R=(-1.98, -0.543, 0.843)),
    "visitor": dict(L=(-1.581, 0.445, 0.50), R=(-1.98, -0.543, 0.843)),
}
CARRY_ARM_L = dict(x=-0.80, y=0.60, z=-0.60)
VISITOR_CARRY_ARM_L = dict(x=-0.82, y=0.58, z=-0.58)
SEATED_LEGS = (-1.20, -1.20, 1.42, 1.42, -0.20, -0.20)
STAND_LEGS = (0.0, 0.0, 0.07, 0.07, 0.0, 0.0)
GRIP = (-0.014, -0.055, -0.043)
# Cleanly between Mira's keyboard (y=5.64..5.92) and front nameplate (y=5.14)
DESK_REST_DOC = dict(dx=-0.38, dy=5.38, dz=1.035)
DESK_REST_ROT = (1.44, 0.0, 0.16)

ALL_PROPS = [
    "body_bob",
    "body_lean",
    "head_pitch",
    "head_roll",
    "head_yaw",
    "arm_L_x",
    "arm_L_y",
    "arm_L_z",
    "arm_R_x",
    "arm_R_y",
    "arm_R_z",
    "torso_twist",
    "eye_open",
    "accent_pitch",
    "accent_roll",
    "accent_lift",
    "sweat",
]
PROP_KEYS = list(ALL_PROPS)

# ---------------------------------------------------------------------------
# Realistic 5-tier keyboard typing poses (cells 0..4, ping-pong friendly)
# ---------------------------------------------------------------------------
# Kinematics verified in Blender on Studio-Row-Workload.blend:
#   - body_lean > 0 pitches torso forward and drops hands (~-0.49 * lean in Z)
#   - arm_x < 0 lifts hands forward (-Y toward keyboard) and UP (+0.50 * -arm_x in Z)
#   - So arm_x <= -(0.96 * lean + 0.10) keeps hands cleanly above keycaps!
#   - Row 1 = Rest (eyes closed, hands relaxed back off keyboard)
#   - Row 0 = Normal work (1 task): steady alternating keystrokes
#   - Row 2 = Two tasks: brisker alternating typing, wider key reach
#   - Row 3 = Three tasks: rapid energetic typing, quick monitor-kbd scans
#   - Row 4 = Four+ tasks: frantic overdrive typing + blue sweat drops
# ---------------------------------------------------------------------------
Q = [-1.0, -0.70710678, 0.0, 0.70710678, 1.0]
B = [0.0, 0.70710678, 1.0, 0.70710678, 0.0]

# Role flavor tweaks (subtle silhouette diversity while keeping hands on keyboard).
ROLE_FLAVOR = {
    "orchestrator": dict(lean=0.88, lift=1.00, yaw=0.05, accent=(0.03, 0.05, 0.01)),
    "observer":     dict(lean=1.00, lift=1.00, yaw=0.08, accent=(0.04, 0.06, 0.02)),
    "council":      dict(lean=0.95, lift=0.96, yaw=0.06, accent=(0.04, 0.05, 0.01)),
    "oracle":       dict(lean=0.95, lift=1.04, yaw=0.08, accent=(0.03, 0.09, 0.04)),
    "designer":     dict(lean=1.02, lift=1.02, yaw=0.07, accent=(0.05, 0.08, 0.01)),
    "explorer":     dict(lean=1.04, lift=1.00, yaw=0.10, accent=(0.05, 0.06, 0.01)),
    "fixer":        dict(lean=1.05, lift=1.03, yaw=0.07, accent=(0.05, 0.07, 0.01)),
    "acp1":         dict(lean=1.00, lift=1.00, yaw=0.07, accent=(0.04, 0.05, 0.01)),
    "acp2":         dict(lean=0.98, lift=1.00, yaw=0.06, accent=(0.04, 0.05, 0.01)),
    "acp3":         dict(lean=1.02, lift=1.00, yaw=0.08, accent=(0.04, 0.05, 0.01)),
    "acp4":         dict(lean=0.96, lift=1.00, yaw=0.07, accent=(0.04, 0.05, 0.01)),
}

# Row config: (lean_base, lean_b, contact_extra, tap_amp, tap_bounce, z_reach, pitch_base, pitch_b, yaw_amp, roll_amp, twist_amp, bob_amp)
TYPING_ROW_CFG = {
    0: dict(lean=0.06, lean_b=0.015, extra=0.12, tap=0.14, tb=0.02, zr=0.09, pitch=0.09, pb=0.03, yaw=0.07, roll=0.035, twist=0.04, bob=0.008),
    2: dict(lean=0.12, lean_b=0.018, extra=0.13, tap=0.22, tb=0.04, zr=0.13, pitch=0.12, pb=0.04, yaw=0.11, roll=0.050, twist=0.07, bob=0.012),
    3: dict(lean=0.18, lean_b=0.020, extra=0.14, tap=0.28, tb=0.06, zr=0.16, pitch=0.14, pb=0.05, yaw=0.16, roll=0.065, twist=0.11, bob=0.018),
    4: dict(lean=0.24, lean_b=0.025, extra=0.15, tap=0.35, tb=0.09, zr=0.19, pitch=0.16, pb=0.06, yaw=0.21, roll=0.085, twist=0.15, bob=0.026),
}


def typing_pose_for(role_id, row, cell):
    """Return rig custom property dict for seat `role_id`, sheet `row` (0..4), `cell` (0..4)."""
    flav = ROLE_FLAVOR[role_id]
    q = Q[cell]
    b = B[cell]
    aq = abs(q)
    rL = max(0.0, -q)
    rR = max(0.0, q)

    if row == 1:
        # Rest: eyes closed, slight lean back, hands resting softly clear of desk edge.
        s = 1.0 if role_id in ("observer", "oracle", "designer", "acp1", "acp3") else -1.0
        return {
            "body_bob": 0.018 * b,
            "body_lean": -0.065 + 0.014 * b,
            "torso_twist": 0.015 * s * (b - 0.5),
            "head_pitch": 0.135 + 0.032 * b,
            "head_roll": s * (0.095 + 0.022 * q),
            "head_yaw": s * 0.035 * b,
            "arm_L_x": -0.10 + 0.015 * b,
            "arm_L_y": -0.03,
            "arm_L_z": -0.02,
            "arm_R_x": -0.10 + 0.015 * b,
            "arm_R_y": 0.03,
            "arm_R_z": 0.02,
            "eye_open": 0.08,
            "accent_pitch": 0.06 + 0.03 * b,
            "accent_roll": s * 0.04 * b,
            "accent_lift": 0.004 * b,
            "sweat": 0.0,
        }

    cfg = TYPING_ROW_CFG[row]
    lean = (cfg["lean"] + cfg["lean_b"] * b) * flav["lean"]
    # Base arm lift keeps hands cleanly right above the keycaps at any torso lean.
    base_lift = -(1.05 * lean + cfg["extra"]) * flav["lift"]
    # On Mira (larger torso/arm radius), compensate slightly higher.
    if role_id == "orchestrator":
        base_lift -= 0.05

    tap_L = cfg["tap"] * rL + cfg["tb"] * b
    tap_R = cfg["tap"] * rR + cfg["tb"] * b
    # Keep hands strictly above keycaps: negative arm_x raises hands up for the typing wind-up,
    # while resting hand stays on keycaps at base_lift (never dipping below -0.96*lean-0.08).
    arm_L_x = base_lift - tap_L
    arm_R_x = base_lift - tap_R
    # Slight lateral sweep across the keyboard rows/columns.
    arm_L_z = -0.04 - cfg["zr"] * q * 0.55 - 0.03 * rL
    arm_R_z = 0.04 + cfg["zr"] * q * 0.55 + 0.03 * rR
    arm_L_y = -0.05 - 0.06 * rL
    arm_R_y = 0.05 + 0.06 * rR

    ap_b, ar_a, al_b = flav["accent"]
    scale_acc = {0: 1.0, 2: 1.35, 3: 1.75, 4: 2.2}[row]
    return {
        "body_bob": cfg["bob"] * b,
        "body_lean": lean,
        "torso_twist": cfg["twist"] * q,
        "head_pitch": cfg["pitch"] + cfg["pb"] * b,
        "head_roll": cfg["roll"] * q,
        # Slight positive yaw glances toward the angled monitor on the desk's left side.
        "head_yaw": flav["yaw"] + cfg["yaw"] * q,
        "arm_L_x": arm_L_x,
        "arm_L_y": arm_L_y,
        "arm_L_z": arm_L_z,
        "arm_R_x": arm_R_x,
        "arm_R_y": arm_R_y,
        "arm_R_z": arm_R_z,
        "eye_open": 1.0 + (0.04 if row >= 3 else 0.0) + (0.04 * b if row == 4 else 0.0),
        "accent_pitch": (ap_b * b + 0.02 * aq) * scale_acc,
        "accent_roll": ar_a * q * scale_acc,
        "accent_lift": al_b * b * scale_acc,
        "sweat": 1.0 if row == 4 else 0.0,
    }


def is_work_row(row):
    return row != 1


def monitor_boost_for_row(row):
    """Screen emission multiplier per sheet row (0=work, 1=rest/dim, 2..4=brighter)."""
    return {0: 1.0, 1: 0.0, 2: 1.15, 3: 1.32, 4: 1.48}[row]


# ---------------------------------------------------------------------------
# Report math helpers
# ---------------------------------------------------------------------------
SEATED_PROPS = typing_pose_for("observer", 0, 2)


def doc_world_for(anchor, heading, doc):
    c, s = math.cos(heading), math.sin(heading)
    return (
        anchor[0] + doc["dx"] * c - doc["dy"] * s,
        anchor[1] + doc["dx"] * s + doc["dy"] * c,
        doc["dz"],
    )


RELEASE_DOC_WORLD = doc_world_for(RECEPTION, HANDOFF_HEADING, PRESENT_DOC)
RELEASE_DOC_ROT = (PRESENT_DOC["rx"], 0.0, HANDOFF_HEADING + PRESENT_DOC["rz"])


def clamp(v, lo, hi):
    return lo if v < lo else hi if v > hi else v


def lerp(a, b, t):
    return a + (b - a) * t


def smooth(t):
    t = clamp(t, 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def wrap_angle(a):
    while a > math.pi:
        a -= 2.0 * math.pi
    while a < -math.pi:
        a += 2.0 * math.pi
    return a


def ang_lerp(a, b, t):
    return a + wrap_angle(b - a) * t


def step_toward(a, b, max_step):
    d = wrap_angle(b - a)
    if d > max_step:
        d = max_step
    elif d < -max_step:
        d = -max_step
    return a + d


def dir_angle(a, b):
    return math.atan2(b[0] - a[0], -(b[1] - a[1]))


def route_lengths(route):
    segs = []
    total = 0.0
    for a, b in zip(route, route[1:]):
        d = math.hypot(b[0] - a[0], b[1] - a[1])
        segs.append((total, d))
        total += d
    return total, segs


def point_at(route, s):
    total, segs = route_lengths(route)
    s = clamp(s, 0.0, total)
    for (a, b), (start, d) in zip(zip(route, route[1:]), segs):
        if s <= start + d + 1e-9:
            t = 0.0 if d == 0 else (s - start) / d
            return (lerp(a[0], b[0], t), lerp(a[1], b[1], t))
    return route[-1]


def _amp_for(dist, cycles):
    s = clamp(dist / (4.0 * cycles * 0.68), 0.08, 0.74)
    return round(max(0.35, math.asin(s)), 4)


def seat_plan(seat_key):
    route = SEATS[seat_key]["route"]
    total, _ = route_lengths(route)
    d_rise = min(0.62, 0.30 * total)
    dist = total - d_rise
    cyc_out = int(clamp(round(dist / 2.9), 1, 3))
    cyc_back = int(clamp(round(dist / 2.4), 1, 2))
    return dict(
        total=total,
        d_rise=d_rise,
        dist=dist,
        cyc_out=cyc_out,
        cyc_back=cyc_back,
        amp_out=_amp_for(dist, cyc_out),
        amp_back=_amp_for(dist, cyc_back),
    )


_MOTION_CACHE = {}


def motion_table(seat_key):
    if seat_key in _MOTION_CACHE:
        return _MOTION_CACHE[seat_key]
    plan = seat_plan(seat_key)
    route = SEATS[seat_key]["route"]
    L = plan["total"]
    D = plan["d_rise"]
    arc = {}
    phases = {}
    for f in range(TRIP_FRAMES):
        if f <= RISE_END:
            s = D * smooth(f / float(RISE_END))
            phase = "rise"
        elif f <= WALK_END:
            s = D + (L - D) * ((f - 5) / 18.0)
            phase = "walk"
        elif f <= HANDOFF_END:
            s = L
            phase = "handoff"
        elif f <= WALK_BACK_END:
            s = L - (L - D) * ((f - RETURN_START) / 11.0)
            phase = "back"
        else:
            s = D * (1.0 - smooth((f - WALK_BACK_END) / 6.0))
            phase = "sit"
        arc[f] = s
        phases[f] = phase

    h = [0.0] * TRIP_FRAMES
    first_dir = dir_angle(route[0], route[1])
    h[0] = 0.0
    for f in range(1, RISE_END + 1):
        h[f] = ang_lerp(0.0, first_dir, smooth(f / 4.5))
    for f in range(6, WALK_END + 1):
        s = arc[f]
        desired = dir_angle(point_at(route, s - 0.10), point_at(route, s + 0.10))
        h[f] = step_toward(h[f - 1], desired, 0.62)
    h_end_out = h[WALK_END]
    for f in range(HANDOFF_START, 30):
        h[f] = ang_lerp(h_end_out, HANDOFF_HEADING, smooth((f - 23) / 6.0))
    for f in range(30, 36):
        h[f] = HANDOFF_HEADING
    ret0 = dir_angle(point_at(route, L), point_at(route, L - 0.14))
    for f in range(36, RETURN_START):
        h[f] = ang_lerp(HANDOFF_HEADING, ret0, smooth((f - 35) / 6.0))
    for f in range(RETURN_START, WALK_BACK_END + 1):
        s = arc[f]
        desired = dir_angle(point_at(route, s + 0.08), point_at(route, s - 0.08))
        h[f] = step_toward(h[f - 1], desired, 0.62)
    for f in range(WALK_BACK_END + 1, SIT_END + 1):
        h[f] = ang_lerp(h[WALK_BACK_END], 0.0, smooth((f - WALK_BACK_END) / 6.0))

    rows = []
    for f in range(TRIP_FRAMES):
        p = point_at(route, arc[f])
        rows.append([phases[f], arc[f], p[0], p[1], h[f]])
    _MOTION_CACHE[seat_key] = (rows, plan)
    return _MOTION_CACHE[seat_key]


def depth_gap(x, y, z=0.06):
    score = seat_depth_score(x, y, z)
    return sum(1 for idx in DRAW_ORDER if SEAT_SCORE[idx] < score - 1e-6)


def _mix_props(a, b, t):
    return {k: lerp(a[k], b[k], t) for k in PROP_KEYS}


def _mix_legs(a, b, t):
    return tuple(lerp(x, y, t) for x, y in zip(a, b))


def _mix_doc(a, b, t):
    if a is None:
        return None if b is None else dict(b)
    if b is None:
        return dict(a)
    return {k: lerp(a[k], b[k], t) for k in a}


def _walk(phi, amp, carrying, kind, env=1.0):
    a = amp * env
    s = math.sin(phi)
    c = math.cos(phi)
    hip_l = -a * s
    hip_r = a * s
    knee_l = 0.07 + 0.92 * a * max(0.0, c) ** 1.4
    knee_r = 0.07 + 0.92 * a * max(0.0, -c) ** 1.4
    foot_l = -0.45 * (knee_l - 0.07) - 0.18 * max(0.0, s) * env
    foot_r = -0.45 * (knee_r - 0.07) - 0.18 * max(0.0, -s) * env
    drop = 0.74 * (1.0 - math.cos(a)) * 0.5 * (1.0 - math.cos(2.0 * phi))
    zoff = -drop
    arm_l = CARRY_ARM_L if kind == "resident" else VISITOR_CARRY_ARM_L
    swing = 0.58 * (a / 0.72)
    props = {
        "body_bob": 0.010 * math.cos(2.0 * phi) * env,
        "body_lean": 0.145 + 0.025 * math.cos(2.0 * phi) * env,
        "torso_twist": (0.030 * s if carrying else 0.070 * s) * env,
        "head_pitch": -0.025 + 0.020 * math.cos(2.0 * phi) * env,
        "head_roll": 0.035 * s * env,
        "head_yaw": (0.030 * s * env) if carrying else 0.0,
        "arm_L_x": (arm_l["x"] + 0.040 * math.cos(2.0 * phi) * env)
        if carrying
        else 0.08 + swing * s,
        "arm_L_y": arm_l["y"] if carrying else 0.05,
        "arm_L_z": arm_l["z"] if carrying else 0.0,
        "arm_R_x": 0.08 - swing * s,
        "arm_R_y": 0.05,
        "arm_R_z": 0.0,
        "eye_open": 1.0,
        "accent_pitch": (-0.04 + 0.11 * math.cos(2.0 * phi)) * env,
        "accent_roll": -0.055 * s * env,
        "accent_lift": (0.012 + 0.028 * math.cos(2.0 * phi)) * env,
        "sweat": 0.0,
    }
    legs = (hip_l, hip_r, knee_l, knee_r, foot_l, foot_r)
    return props, legs, zoff


def _present_props(kind):
    arms = PRESENT_ARMS[kind]
    return {
        "body_bob": 0.0,
        "body_lean": PRESENT_LEAN[kind],
        "torso_twist": PRESENT_TWIST,
        "head_pitch": PRESENT_HEAD_PITCH,
        "head_roll": 0.0,
        "head_yaw": PRESENT_HEAD_YAW,
        "arm_L_x": arms["L"][0],
        "arm_L_y": arms["L"][1],
        "arm_L_z": arms["L"][2],
        "arm_R_x": arms["R"][0],
        "arm_R_y": arms["R"][1],
        "arm_R_z": arms["R"][2],
        "eye_open": 1.0,
        "accent_pitch": -0.03,
        "accent_roll": 0.0,
        "accent_lift": 0.0,
        "sweat": 0.0,
    }


def _stand_props(kind, carrying=True):
    p, _, _ = _walk(0.0, 0.0, carrying, kind, env=0.0)
    p["body_lean"] = 0.11
    p["head_pitch"] = 0.0
    return p


def seat_pose(seat_key, f):
    rows, plan = motion_table(seat_key)
    info = SEATS[seat_key]
    kind = info["kind"]
    seated_base = typing_pose_for(info["id"], 0, 2)
    phase, s, x, y, heading = rows[f]
    amp_out, cyc_out = plan["amp_out"], plan["cyc_out"]
    amp_back, cyc_back = plan["amp_back"], plan["cyc_back"]

    props = dict(seated_base)
    legs = SEATED_LEGS
    zoff = 0.0
    doc = None
    walk_end_legs = _walk(2.0 * math.pi * cyc_out, amp_out, True, kind, env=1.0)[1]

    if phase == "rise":
        stand_props, stand_legs, _ = _walk(0.0, amp_out, True, kind, env=0.0)
        w = smooth((f - 1.0) / 4.0)
        wl = smooth(f / 3.4)
        arch = math.sin(math.pi * clamp((f - 0.5) / 3.2, 0.0, 1.0))
        props = _mix_props(seated_base, stand_props, w)
        props["body_lean"] += 0.17 * arch
        props["body_bob"] -= 0.055 * arch
        legs = _mix_legs(SEATED_LEGS, stand_legs, wl)
        zoff = -0.05 * arch
        if f >= DOC_VISIBLE_SEAT[0]:
            u = clamp((f - 2) / 3.0, 0.0, 1.0)
            start = dict(dx=-0.30, dy=-0.42, dz=1.02, rx=0.42, ry=0.0, rz=0.18)
            doc = _mix_doc(start, CARRY_DOC, smooth(u))
            doc["dz"] += 0.05 * math.sin(math.pi * u)
    elif phase == "walk":
        p = (f - 6) / 17.0
        env = smooth(p / 0.10)
        phi = cyc_out * 2.0 * math.pi * p
        props, legs, zoff = _walk(phi, amp_out, True, kind, env=env)
        doc = dict(CARRY_DOC)
        doc["dz"] += 0.012 * math.cos(2.0 * phi) * env
    elif phase == "handoff":
        u = f - HANDOFF_START
        arrive_props = _stand_props(kind)
        arrive_props["body_lean"] = 0.13
        present = _present_props(kind)
        raise_t = smooth(u / 6.0)
        legs = _mix_legs(walk_end_legs, STAND_LEGS, smooth(u / 4.0))
        if u <= 6:
            props = _mix_props(arrive_props, present, raise_t)
            knock = math.sin(math.pi * clamp(u / 4.0, 0.0, 1.0))
            zoff = -0.02 * knock
        else:
            props = dict(present)
            props["head_pitch"] = lerp(PRESENT_HEAD_PITCH, -0.03, smooth((u - 5.0) / 3.0))
            props["head_yaw"] = lerp(PRESENT_HEAD_YAW, 0.26, smooth((u - 5.0) / 3.0))
        if u >= 8:
            rel = smooth((u - 8.0) / 5.0)
            nod_env = math.sin(math.pi * clamp((u - 8.0) / 5.0, 0.0, 1.0))
            neutral = _stand_props(kind, carrying=False)
            held = dict(present)
            held["head_pitch"] = -0.03
            held["head_yaw"] = 0.26
            props = _mix_props(held, neutral, rel)
            props["head_pitch"] += 0.18 * nod_env
            props["body_lean"] += 0.03 * nod_env
            props["accent_pitch"] = (
                lerp(held["accent_pitch"], neutral["accent_pitch"], rel) + 0.07 * nod_env
            )
            props["accent_lift"] = 0.012 * nod_env
        if u >= 12:
            t = (u - 12) / 6.0
            sh = math.sin(2.0 * math.pi * clamp(t, 0.0, 1.0))
            legs = (
                -0.22 * sh,
                0.22 * sh,
                STAND_LEGS[2] + 0.12 * max(0.0, sh),
                STAND_LEGS[3] + 0.12 * max(0.0, -sh),
                0.0,
                0.0,
            )
        if f <= TRANSFER_FRAME - 1:
            doc = _mix_doc(CARRY_DOC, PRESENT_DOC, raise_t)
    elif phase == "back":
        p = (f - RETURN_START) / 11.0
        env = smooth(p / 0.12) * smooth((1.0 - p) / 0.12)
        phi = cyc_back * 2.0 * math.pi * p
        props, legs, zoff = _walk(phi, amp_back, False, kind, env=env)
        props["body_lean"] = 0.110 + 0.020 * math.cos(2.0 * phi) * env
        props["head_pitch"] = 0.015 + 0.018 * math.cos(2.0 * phi) * env
        props["head_yaw"] = 0.04 * math.sin(phi) * env
        props["torso_twist"] = 0.05 * math.sin(phi) * env
    elif phase == "sit":
        u = clamp((f - WALK_BACK_END) / 6.0, 0.0, 1.0)
        w = smooth(u)
        stand_props = _stand_props(kind, carrying=False)
        props = _mix_props(stand_props, seated_base, w)
        arch = math.sin(math.pi * clamp(u * 1.15, 0.0, 1.0))
        props["body_lean"] += 0.10 * arch
        props["body_bob"] -= 0.035 * arch
        legs = _mix_legs(STAND_LEGS, SEATED_LEGS, smooth(u * 1.15))
        step = math.sin(math.pi * clamp(u / 0.55, 0.0, 1.0)) * (1.0 - w)
        h0, h1, k0, k1, ft0, ft1 = legs
        legs = (
            h0 - 0.24 * step,
            h1 + 0.10 * step,
            k0 + 0.16 * step,
            k1 + 0.02 * step,
            ft0,
            ft1,
        )
        zoff = 0.02 * arch * (1.0 - w)
    if f in (0, SIT_END):
        props = dict(seated_base)
        legs = SEATED_LEGS
        zoff = 0.0

    return dict(x=x, y=y, z=zoff, heading=heading, props=props, legs=legs, doc=doc, phase=phase)


LEAD_REST_PROPS = typing_pose_for("orchestrator", 0, 2)


def _lead_key(**kw):
    p = dict(LEAD_REST_PROPS)
    p.update(kw)
    return p


LEAD_KEYS = {
    0: _lead_key(),
    3: _lead_key(
        body_lean=0.14, torso_twist=-0.03, head_pitch=0.07, head_yaw=-0.20,
        head_roll=-0.03, arm_L_x=-0.18, arm_L_y=0.05, arm_L_z=-0.02,
        arm_R_x=-0.14, arm_R_y=0.10, eye_open=1.05, accent_pitch=-0.06,
        accent_roll=0.04, accent_lift=0.004,
    ),
    8: _lead_key(
        body_lean=0.36, torso_twist=-0.10, head_pitch=0.16, head_yaw=-0.20,
        head_roll=-0.04, arm_L_x=-1.552, arm_L_y=0.797, arm_L_z=-0.40,
        arm_R_x=-0.22, arm_R_y=0.10, eye_open=1.08, accent_pitch=-0.03,
        accent_roll=0.03, accent_lift=0.0,
    ),
    10: _lead_key(
        body_lean=0.33, torso_twist=-0.09, body_bob=-0.006, head_pitch=0.22,
        head_yaw=-0.18, head_roll=-0.04, arm_L_x=-1.28, arm_L_y=0.62,
        arm_L_z=-0.34, arm_R_x=-0.20, arm_R_y=0.10, eye_open=1.06,
        accent_pitch=-0.02, accent_roll=0.03, accent_lift=0.0,
    ),
    12: _lead_key(
        body_lean=0.30, torso_twist=-0.08, body_bob=0.010, head_pitch=0.30,
        head_yaw=-0.15, head_roll=-0.03, arm_L_x=-1.00, arm_L_y=0.45,
        arm_L_z=-0.25, arm_R_x=-0.18, arm_R_y=0.10, eye_open=1.04,
        accent_pitch=0.05, accent_roll=0.03, accent_lift=0.012,
    ),
    14: _lead_key(
        body_lean=0.28, torso_twist=-0.08, body_bob=0.004, head_pitch=0.20,
        head_yaw=-0.11, head_roll=-0.03, arm_L_x=-0.90, arm_L_y=0.36,
        arm_L_z=-0.16, arm_R_x=-0.18, arm_R_y=0.10, eye_open=1.02,
        accent_pitch=-0.04, accent_roll=0.03, accent_lift=0.004,
    ),
    15: _lead_key(
        body_lean=0.25, torso_twist=-0.08, body_bob=0.0, head_pitch=0.14,
        head_yaw=-0.08, head_roll=-0.02, arm_L_x=-0.62, arm_L_y=0.55,
        arm_L_z=0.20, arm_R_x=-0.18, arm_R_y=0.10, eye_open=1.0,
        accent_pitch=-0.07, accent_roll=0.03, accent_lift=0.0,
    ),
    17: _lead_key(),
}


def _lead_props_at(f):
    ks = sorted(LEAD_KEYS)
    f = clamp(f, ks[0], ks[-1])
    for a, b in zip(ks, ks[1:]):
        if a <= f <= b:
            t = smooth((f - a) / float(b - a))
            return {k: lerp(LEAD_KEYS[a][k], LEAD_KEYS[b][k], t) for k in PROP_KEYS}
    return dict(LEAD_KEYS[ks[-1]])


def _piecewise(f, keys):
    for (fa, va), (fb, vb) in zip(keys, keys[1:]):
        if fa <= f <= fb:
            return lerp(va, vb, smooth((f - fa) / float(fb - fa)))
    return keys[-1][1] if f > keys[-1][0] else keys[0][1]


def lead_pose(f):
    return dict(props=_lead_props_at(f), doc=None)


def lead_doc_rotation(f):
    rx = _piecewise(
        f,
        [
            (8, PRESENT_DOC["rx"]),
            (11, 0.16),
            (14, 0.42),
            (15, 0.92),
            (16, 1.28),
            (17, DESK_REST_ROT[0]),
        ],
    )
    rz = _piecewise(
        f,
        [
            (8, HANDOFF_HEADING + PRESENT_DOC["rz"]),
            (13, 1.30),
            (15, 0.95),
            (17, DESK_REST_ROT[2]),
        ],
    )
    return (rx, 0.0, rz)


FURNITURE_RECTS = {
    "desk_L1": (-3.37, -1.63, -0.13, 0.73),
    "desk_L2": (-3.37, -1.63, 1.77, 2.63),
    "desk_L3": (-3.37, -1.63, 3.67, 4.53),
    "desk_R1": (1.63, 3.37, -0.13, 0.73),
    "desk_R2": (1.63, 3.37, 1.77, 2.63),
    "desk_R3": (1.63, 3.37, 3.67, 4.53),
    "command_desk": (-1.73, 1.72, 5.05, 6.14),
    "acp1_desk": (-2.95, -1.29, -5.19, -4.37),
    "acp2_desk": (1.29, 2.95, -5.19, -4.37),
    "acp3_desk": (-2.95, -1.29, -3.39, -2.57),
    "acp4_desk": (1.29, 2.95, -3.39, -2.57),
}


def rect_distance(x, y, rect):
    x0, x1, y0, y1 = rect
    dx = max(x0 - x, 0.0, x - x1)
    dy = max(y0 - y, 0.0, y - y1)
    return math.hypot(dx, dy)


def route_clearance(seat_key, step=0.02):
    route = SEATS[seat_key]["route"]
    total, _ = route_lengths(route)
    best = (1e9, None, None)
    n = max(1, int(total / step))
    for i in range(n + 1):
        s = total * i / n
        x, y = point_at(route, s)
        for name, rect in FURNITURE_RECTS.items():
            d = rect_distance(x, y, rect)
            if d < best[0]:
                best = (d, name, (round(x, 2), round(y, 2)))
    return best
