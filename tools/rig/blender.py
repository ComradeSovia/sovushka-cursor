"""Create an offline editable project. Run in Blender's background Python."""

import json
from pathlib import Path
import sys
import bpy
import numpy as np
from mathutils import Vector

base = Path.cwd()
meta = json.loads((base / "art/rigged/rig.json").read_text())
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.name = "Sovushka | action library"
sc.render.fps = meta["fps"]
sc.render.fps_base = 1.0
bpy.ops.import_scene.gltf(filepath=str(base / "dist/Sovushka.glb"))
arm = next(o for o in sc.objects if o.type == "ARMATURE")
mesh = next(o for o in sc.objects if o.type == "MESH" and o.parent == arm)
mesh.name = "Sovushka | skinned character"
assert len(arm.data.bones) == len(meta["bones"]) and len(mesh.data.polygons) == meta["indices"] // 3
assert len(bpy.data.actions) == 39
for obj in sc.objects:
    if obj not in (arm, mesh):
        obj.hide_render = True
        obj.hide_set(True)
arm.show_in_front = True
arm.data.display_type = "STICK"
arm.data.show_names = False
for pb in arm.pose.bones:
    pb.custom_shape = None
    pb.color.palette = (
        "THEME04" if pb.name.endswith(".L") else "THEME03" if pb.name.endswith(".R") else "THEME09"
    )

# Keep separate Actions and place them in sequence on one editable NLA track.
ad = arm.animation_data
ad.action = None
for tr in list(ad.nla_tracks):
    ad.nla_tracks.remove(tr)
for pb in arm.pose.bones:
    pb.matrix_basis.identity()
track = ad.nla_tracks.new()
track.name = "Sovushka • 39 actions"
start = 1
shots = []
library = {a[0]: a for a in meta["tracks"]}
for name in list(library) + [
    "TapLeftWing",
    "TiltLeftWing",
    "HoldLeftWing",
    "RollRight",
    "StumbleRight",
    "KickLeftBoot",
    "CurlRight",
    "RiseRight",
    "SleepRight",
    "WakeRight",
    "GlanceRight",
    "TugLeftWing",
    "SlideRight",
]:
    a = bpy.data.actions[name]
    a.use_fake_user = True
    strip = track.strips.new(name, start, a)
    strip.extrapolation = "NOTHING"
    strip.action_slot = a.slots[0]
    strip.name = name
    sc.timeline_markers.new(name, frame=start)
    src, offset, length, loop = library[
        name.removesuffix("LeftWing").removesuffix("LeftBoot").removesuffix("Right")
    ]
    assert abs(strip.frame_end - start - length) < 0.001
    if name.endswith(("LeftWing", "LeftBoot", "Right")):
        offset += meta["half"]
    shots.append((name, start, length, offset))
    start += length + 1
sc.frame_start = 1
sc.frame_end = start - 1
sc.sync_mode = "FRAME_DROP"

# Check the actual evaluated NLA pose against the data consumed on both clients.
# Blender is Z-up. The GLB and shaders use Y-up.
frames = np.fromfile(base / "art/runtime/assets/motion.bin", "<f4").reshape(-1, meta["stride"])
conv = np.array(
    [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
)
worst = (0.0, "", 0, "")
for name, first, length, offset in shots:
    for k in range(length + 1):
        sc.frame_set(first + k)
        rows = frames[offset + k, 4:].reshape(-1, 3, 4)
        for j, b in enumerate(meta["bones"]):
            bone = arm.pose.bones[b["name"]]
            skin = np.array(bone.matrix @ bone.bone.matrix_local.inverted())
            err = float(np.max(np.abs((conv.T @ skin @ conv)[:3] - rows[j])))
            if err > worst[0]:
                worst = (err, name, k, b["name"])
print("NLA matrix comparison", worst)
assert worst[0] < 0.00004, worst

# Simple studio lights and soft contact shadows are editable, separate from the rig.
studio = bpy.data.collections.new("Studio | lights, camera and floor")
sc.collection.children.link(studio)


def add_object(data, position):
    obj = bpy.data.objects.new(data.name, data)
    studio.objects.link(obj)
    obj.location = position
    return obj


look = Vector((0.0, -0.064, 0.01))


def point(obj):
    obj.rotation_euler = (look - obj.location).to_track_quat("-Z", "Y").to_euler()
    return obj


portrait = point(add_object(bpy.data.cameras.new("Portrait"), (2.9, -3.6, 0.69)))
portrait.data.type = "ORTHO"
portrait.data.ortho_scale = 1.45
# Equal offsets along the three world axes give the orthographic
# isometric camera used for the desktop and the browser field.
cam = point(add_object(bpy.data.cameras.new("Isometric"), look + Vector((3.1,-3.1,3.1))))
cam.data.type = "ORTHO"
cam.data.ortho_scale = 1.35
sc.camera = cam
for name, pos, color, power, size in [
    ("Key", (-1.6, -2.8, 3.8), (1.0, 0.86, 0.75), 190.0, 3.0),
    ("Fill", (2.0, -2.0, 1.4), (0.87, 0.94, 1.0), 86.0, 2.8),
    ("Edge", (0.1, 2.4, 2.4), (1.0, 0.77, 0.52), 175.0, 2.0),
]:
    light = bpy.data.lights.new(name, "AREA")
    light.energy = power
    light.shape = "DISK"
    light.size = size
    light.color = color
    point(add_object(light, pos))
floor = bpy.data.meshes.new("Paper floor")
floor.from_pydata([(-12, -12, 0), (12, -12, 0), (12, 12, 0), (-12, 12, 0)], [], [(0, 1, 2, 3)])
plane = add_object(floor, (0, 0, -0.505))
mat = bpy.data.materials.new("Paper | powder blue")
if mat.node_tree is None:
    mat.use_nodes = True
mat.node_tree.nodes.get("Principled BSDF").inputs["Base Color"].default_value = (
    0.61,
    0.76,
    0.83,
    1,
)
mat.node_tree.nodes.get("Principled BSDF").inputs["Roughness"].default_value = 0.95
plane.data.materials.append(mat)
sc.world = bpy.data.worlds.new("Studio sky")
if sc.world.node_tree is None:
    sc.world.use_nodes = True
sc.world.node_tree.nodes.get("Background").inputs[0].default_value = (0.76, 0.86, 0.96, 1.0)
sc.world.node_tree.nodes.get("Background").inputs[1].default_value = 0.56
sc.render.engine = "CYCLES"
sc.cycles.samples = 32
sc.cycles.use_denoising = True
sc.view_settings.view_transform = "Standard"
sc.view_settings.exposure = -0.68
sc.render.resolution_x = sc.render.resolution_y = 1200
sc.render.resolution_percentage = 100
sc.render.image_settings.file_format = "PNG"
sc.render.filepath = "//renders/pose-"
sc.render.film_transparent = False
sc.frame_set(1)
for obj in sc.objects:
    obj.select_set(False)
bpy.context.view_layer.objects.active = arm
arm.select_set(True)
studio.hide_viewport = True
for screen in bpy.data.screens:
    for area in screen.areas:
        if area.type == "VIEW_3D":
            window = area.spaces.active
            window.overlay.show_overlays = False
            window.shading.type = "MATERIAL"
            window.region_3d.view_rotation = cam.rotation_euler.to_quaternion()
            window.region_3d.view_location = look
            window.region_3d.view_distance = 1.72
            window.region_3d.view_perspective = "ORTHO"

readme = bpy.data.texts.new("Start here")
readme.write("Sovushka | Offline character and motion library\n\n")
readme.write("Space plays the library. Markers name each action.\n")
readme.write("Use the viewport overlay button to inspect the skeleton.\n")
readme.write("Select the rig and enter Pose Mode to inspect joints.\n")
readme.write("In the NLA editor, select a strip and press Tab to edit its Action.\n")
readme.write("The Studio collection is hidden in the viewport. It is included in renders.\n\n")
readme.write("Isometric is the game camera. Portrait is a lower angle for inspecting expressions.\n")
readme.write("Frames at 25 fps\n")
for name, first, length, offset in shots:
    readme.write(f"{first:03d} - {first + length:03d}  {name}\n")
assert all(im.packed_file for im in bpy.data.images if im.type == "IMAGE")
bpy.context.preferences.filepaths.save_version = 0
bpy.ops.wm.save_as_mainfile(filepath=str(base / "dist/Sovushka.blend"), compress=True)
if "--proof" in sys.argv:
    sc.frame_set(next(s[1] for s in shots if s[0] == "Tap") + 2)
    sc.cycles.samples = 10
    sc.render.resolution_percentage = 55
    for sample_name, relative in [
        ("Tap", 2),
        ("Kick", 3),
        ("Roll", 0),
        ("Preen", 16),
        ("Rest", 15),
        ("Glide", 5),
        ("Sleep", 56),
        ("Glance", 21),
        ("Tug", 16),
        ("Hold", 9),
        ("Walk", 6),
        ("Run", 6),
        ("Slide", 4),
        ("Blink", 6),
    ]:
        sc.camera = cam if sample_name in {"Walk","Run","Slide","Blink"} else portrait
        sc.frame_set(next(s[1] for s in shots if s[0] == sample_name) + relative)
        sc.render.filepath = str(base / ("work/rig/" + sample_name + ".png"))
        bpy.ops.render.render(write_still=True)
