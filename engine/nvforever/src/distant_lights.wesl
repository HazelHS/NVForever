// Distant lights at night (distant_lights.rs, docs/design/graphics-enhanced.md §3.22): an
// enhanced-look switch of NVForever's own, not a fact about the original game.
//
// One batched mesh of glows; each glow is four vertices (distant_lights.rs `glow_mesh`):
//   location 0 POSITION  the card's centre (game space under the world root);
//   location 1 NORMAL    a shaft's half vector from its centre to its bright end `a`
//                        (zero for a round card);
//   location 2 UV_0      the corner (-1..1);
//   location 3 UV_1      x: the round half size (world units), y: the motion code (0 steady,
//                        1 flicker, 2 pulse) plus a phase in its fraction;
//   location 4 TANGENT   x, y: a shaft's half widths at `a` and `b`, z: its light per pixel,
//                        w: the card's kind (0 round, 1 shaft, 2 shaft fading from `a`,
//                        3 a placed light's core and halo, 4 macro town skyglow dome,
//                        5 macro ground-bounce pool; `CARD_*`);
//   location 5 COLOR     rgb: normalized display colour (0..1); a: strength (merged lights,
//                        the record's fade, the hand-over with its cell's fade).
//
// Vertex, round: the card is spread in the plane of the view (always facing the camera), at
// least `glow.shape.w` output pixels and `glow.extra.z` render pixels in half size (the two
// differ under an upscaler) so a far light stays a few pixels wide; a card widened by that
// floor gives less light per pixel (its own area over the area drawn, held to
// `glow.extra.x`). Shaft: the card spans the segment between its ends, widened across by
// each end's half width (held to the same floors) and facing the camera around its axis
// (an axial billboard; CPU copy `axial_corners`), its fragments mapped across by their
// offset from the axis over the half width at that point (`shaft_x`); a shaft shorter on
// screen than two floors, seen end-on, or with an end behind the camera is drawn as its
// round card (`shaft_shows`).
// Faded out over the reach's last cells (`glow.shape.yz`), by the night (`glow.shape.x`,
// with the peak; `glow.atmo.x` for macro cards), with organic fire crackle on flickering
// sources and subtle atmospheric twinkling on clear distant nights.
//
// Fragment: in display mode, a soft round spot or core+halo added to the opaque frame behind
// in display values (`add_display`). In Physical lighting (`NVF_PHYSICAL_PBR`), a Nyquist-safe
// tight incandescent pinpoint core with warm-white core desaturation plus a weather-coupled
// Lorentzian Mie glare skirt, 3-channel spectral Rayleigh reddening over distance, macro town
// skyglow domes (live-coupled to weather turbidity) and subtle ground-bounce pools, added
// linearly to the HDR frame so bright landmarks feed the Jimenez bloom naturally. Both modes
// apply soft depth intersection against the opaque depth prepass (`DEPTH_PREPASS`) calibrated
// inside the camera pull distance so wall-mounted fixtures keep full brightness while
// foreground hillsides dissolve halos and searchlight shafts cleanly.

import bevy_pbr::{
    render::mesh_functions,
    render::mesh_view_bindings::{view, globals},
    render::view_transformations::position_world_to_clip,
};
@if(!NVF_PHYSICAL_PBR) import bevy_pbr::render::mesh_view_bindings::{view_transmission_texture, view_transmission_sampler};
@if(DISTANCE_FOG) import bevy_pbr::render::mesh_view_bindings::fog;
@if(DISTANCE_FOG) import bevy_pbr::render::pbr_functions::apply_fog;
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::tone_mapping;
@if(DEPTH_PREPASS) import bevy_pbr::prepass::utils as prepass_utils;
@if(DEPTH_PREPASS) import bevy_pbr::render::view_transformations::depth_ndc_to_view_z;
@if(NVF_PHYSICAL_PBR && NVF_AERIAL_LUT) import nvforever::physical_aerial::nvf_aerial;

struct GlowParams {
    // x: night share times the peak; y, z: distance where the reach fade starts and ends;
    // w: the smallest half size in pixels.
    shape: vec4<f32>,
    // x: the least light per pixel a widened card keeps; y: shimmer depth; z: the smallest
    // half size in render pixels; w: a placed light's halo share.
    extra: vec4<f32>,
    // x: raw night share (0..1, for macro skyglow/pool cards); y: weather turbidity (0..1);
    // z, w: unused.
    atmo: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> glow: GlowParams;

struct GlowVertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) offset: vec3<f32>,
    @location(2) corner: vec2<f32>,
    @location(3) size: vec2<f32>,
    @location(4) shape: vec4<f32>,
    @location(5) color: vec4<f32>,
}

struct GlowOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    // Round/macro: the corner (-1..1); shaft: x the offset across in world units (minus and
    // plus the drawn half width at each end), y along from `a` (0) to `b` (1).
    @location(1) corner: vec2<f32>,
    @location(2) color: vec4<f32>,
    // The kind drawn (a shaft drawn round is 0).
    @location(3) @interpolate(flat) kind: f32,
    // A shaft's drawn half widths at `a` and `b` (the same at all four corners).
    @location(4) @interpolate(flat) widths: vec2<f32>,
    // Soft depth intersection fade band (world units), interpolated per-end for tapered shafts.
    @location(5) soft_dist: f32,
    // Nyquist-safe upper bound on Physical pinpoint core exponent `core_k` so cores never
    // shrink below ~0.70 render pixels FWHM and strobe during camera pans.
    @location(6) @interpolate(flat) core_max_k: f32,
}

// Long-session-safe integer hash & 1D value noise (no float sin() precision decay).
fn hash_u32(v: u32) -> f32 {
    var x = v;
    x = (x ^ 61u) ^ (x >> 16u);
    x *= 9u;
    x = x ^ (x >> 4u);
    x *= 0x27d4eb2du;
    x = x ^ (x >> 15u);
    return f32(x & 0x00ffffffu) * (1.0 / 16777216.0);
}

fn vnoise(x: f32, seed_u: u32) -> f32 {
    let i = u32(max(floor(x), 0.0));
    let f = fract(x);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(hash_u32(i ^ seed_u), hash_u32((i + 1u) ^ seed_u), u);
}

// One output pixel's and one render pixel's size (world units) at distance `d` (the main
// pass's own height under an upscaler; both the same without one). CPU copy: `drawn_size`.
fn pixels(d: f32) -> vec2<f32> {
    let f = max(view.clip_from_view[1][1], 1e-4);
    return vec2<f32>(2.0 * d / (f * max(view.viewport.w, 1.0)), 2.0 * d / (f * max(view.main_pass_viewport.w, 1.0)));
}

// The smallest half size at distance `d`: the output and render pixel floors.
fn floor_half(d: f32) -> f32 {
    let px = pixels(d);
    return max(glow.shape.w * px.x, glow.extra.z * px.y);
}

@vertex
fn vertex(vertex: GlowVertex) -> GlowOut {
    var out: GlowOut;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let centre = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0)).xyz;
    let d = distance(centre, view.world_position.xyz);
    let own = max(vertex.size.x, 1e-3);
    let reach = 1.0 - smoothstep(glow.shape.y, glow.shape.z, d);
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    let to_cam = (view.world_position.xyz - centre) / max(d, 1e-4);
    let is_macro = vertex.shape.w > 3.5;

    if is_macro {
        let is_skyglow = vertex.shape.w < 4.5;
        let y_scale = select(0.30, 0.65, is_skyglow);
        // Pull ground-bounce pools slightly toward the camera so terrain at the cluster
        // centroid does not clip their lower half away.
        let pool_pull = select(min(min(own * 0.25, d * 0.02), 160.0), 0.0, is_skyglow);
        let world = centre + right * (vertex.corner.x * own) + up * (vertex.corner.y * own * y_scale) + to_cam * pool_pull;
        let macro_in = select(smoothstep(7500.0, 16000.0, d), smoothstep(10000.0, 24000.0, d), is_skyglow);
        let factor = vertex.color.a * glow.atmo.x * reach * macro_in;
        out.position = position_world_to_clip(world);
        out.world_position = world;
        out.corner = vertex.corner;
        out.kind = vertex.shape.w;
        out.widths = vec2<f32>(1.0, 1.0);
        out.soft_dist = select(clamp(own * 0.28, 32.0, 240.0), own * 0.65, is_skyglow);
        out.core_max_k = 24.0;
        let base_linear = pow(max(vertex.color.rgb, vec3<f32>(0.0)), vec3<f32>(2.2));
        out.color = vec4<f32>(base_linear * factor, 1.0);
        return out;
    }

    var half = max(own, floor_half(d));
    var share = clamp((own / half) * (own / half), glow.extra.x, 1.0);
    let base_turb = clamp(glow.atmo.y, 0.0, 1.0);
    @if(NVF_PHYSICAL_PBR) {
        // Give the Lorentzian Mie glare skirt extra card room under haze/overcast and over
        // long desert baselines without inflating clear-night cores or dimming their peak [design].
        let dist_haze = smoothstep(22000.0, 82000.0, d);
        let glare_pad = 1.0 + 0.30 * dist_haze + 0.80 * base_turb;
        half *= glare_pad;
    }
    let px = pixels(d);
    let half_render_px = half / max(max(px.x, px.y), 1e-4);
    let core_max_k = clamp(1.41 * half_render_px * half_render_px, 2.5, 28.0);

    let motion = floor(vertex.size.y);
    let seed = fract(vertex.size.y);
    let seed_u = u32(seed * 65535.0) * 2654435761u;
    let phase = seed * 6.2831853;
    let t_wrap = fract(globals.time * (1.0 / 1024.0)) * 1024.0;
    var shimmer: f32 = 1.0;
    var flame_tint = vec3<f32>(1.0, 1.0, 1.0);
    if motion > 0.5 && motion < 1.5 {
        // Organic 2-octave fire crackle; warm-amber dip tint gated by source warmth so
        // flickering white/blue neon keeps its true hue.
        let n = 0.65 * vnoise(t_wrap * 4.2, seed_u) + 0.35 * vnoise(t_wrap * 11.7, seed_u ^ 0x9e3779b9u);
        shimmer = 1.0 - glow.extra.y * 1.65 * (1.0 - n);
        let warm = smoothstep(0.05, 0.35, vertex.color.r - vertex.color.b);
        flame_tint = mix(vec3<f32>(1.0, 1.0, 1.0), mix(vec3<f32>(1.0, 0.86, 0.72), vec3<f32>(1.0, 1.0, 1.0), n), warm);
    } else if motion >= 1.5 {
        // Slow smooth pulse.
        shimmer = 1.0 - glow.extra.y * (0.5 + 0.5 * sin(t_wrap * 0.9 + phase));
    } else {
        // Subtle clear-sky desert scintillation on distant steady pinpoints, damped by mist.
        let tw = smoothstep(16000.0, 48000.0, d) * (1.0 - base_turb * 0.75);
        let sc = vnoise(t_wrap * 2.6, seed_u ^ 0x517cc1b7u) * 2.0 - 1.0;
        shimmer = 1.0 + 0.065 * tw * sc;
    }

    let pull = min(min(half * 0.35, d * 0.02), 120.0);
    var world = centre + (right * vertex.corner.x + up * vertex.corner.y) * half + to_cam * pull;
    var corner = vertex.corner;
    var widths = vec2<f32>(1.0, 1.0);
    var kind = select(0.0, 3.0, vertex.shape.w > 2.5);
    // Keep soft depth band strictly inside `pull` so unoccluded wall-mounted signs stay at
    // full brightness (`gap ≈ pull >= soft_dist`), while foreground ridges dissolve smoothly.
    var soft_dist = min(pull * 0.85, clamp(own * 0.35, 12.0, 90.0));
    var is_shaft = false;
    if vertex.shape.w > 0.5 && vertex.shape.w < 2.5 {
        // A shaft, when it shows as one: both ends in front of the camera, its length on
        // screen at least two pixel floors, not seen end-on.
        let a = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position + vertex.offset, 1.0)).xyz;
        let b = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position - vertex.offset, 1.0)).xyz;
        // Decided once for the whole card, from both ends (the same for all four corners):
        // both ends between the near and far planes (clip depth within 0..w), neither seen
        // end-on, and the length on screen at least two floors in output and in render pixels
        // (CPU copies: `axial_corners`, `shaft_shows`).
        let ca = position_world_to_clip(a);
        let cb = position_world_to_clip(b);
        let axis = normalize(b - a);
        let side_a = cross(axis, normalize(view.world_position.xyz - a));
        let side_b = cross(axis, normalize(view.world_position.xyz - b));
        let in_view = ca.w > 0.0 && cb.w > 0.0 && ca.z >= 0.0 && ca.z <= ca.w && cb.z >= 0.0 && cb.z <= cb.w;
        if in_view && dot(side_a, side_a) > 1e-8 && dot(side_b, side_b) > 1e-8 {
            let ndc = (ca.xy / ca.w - cb.xy / cb.w) * 0.5;
            let length_px = length(ndc * view.viewport.zw);
            let length_render = length(ndc * view.main_pass_viewport.zw);
            if length_px >= 2.0 * glow.shape.w && length_render >= 2.0 * glow.extra.z {
                let at_b = vertex.corner.y > 0.0;
                let end = select(a, b, at_b);
                let side = select(side_a, side_b, at_b);
                // Both ends' drawn half widths at every corner, for the fragment's mapping
                // across (`shaft_x`).
                let own_s = max(vertex.shape.xy, vec2<f32>(1e-3));
                let da = distance(a, view.world_position.xyz);
                let db = distance(b, view.world_position.xyz);
                widths = max(own_s, vec2<f32>(floor_half(da), floor_half(db)));
                let own_w = select(own_s.x, own_s.y, at_b);
                let half_w = select(widths.x, widths.y, at_b);
                let end_d = select(da, db, at_b);
                let end_pull = min(min(half_w * 0.35, end_d * 0.02), 80.0);
                share = clamp(own_w / half_w, glow.extra.x, 1.0) * vertex.shape.z;
                world = end + normalize(side) * (vertex.corner.x * half_w) + ((view.world_position.xyz - end) / max(end_d, 1e-4)) * end_pull;
                corner = vec2<f32>(vertex.corner.x * half_w, select(0.0, 1.0, at_b));
                kind = vertex.shape.w;
                // Per-end soft distance so narrow lamp bases are never eaten by the wide end.
                soft_dist = min(end_pull * 0.85, clamp(half_w * 0.65, 12.0, 160.0));
                is_shaft = true;
            }
        }
    }
    out.position = position_world_to_clip(world);
    out.world_position = world;
    out.corner = corner;
    out.kind = kind;
    out.widths = widths;
    out.soft_dist = soft_dist;
    out.core_max_k = core_max_k;
    var factor = vertex.color.a * glow.shape.x * share * reach * shimmer;
    let tinted = vertex.color.rgb * flame_tint;
    @if(NVF_PHYSICAL_PBR) {
        // Balance linear shaft peak against the higher Physical pinpoint peak so thin
        // searchlights stay crisp without blowing out HDR bloom.
        if is_shaft {
            factor *= 0.55;
        }
        // Decode only the normalized display hue to linear, then scale linearly by strength,
        // peak, night share, hand-over, reach fade, shaft gain, and shimmer so fades stay
        // proportional and thin shafts do not blow up under a power curve [design].
        let base_linear = pow(max(tinted, vec3<f32>(0.0)), vec3<f32>(2.2));
        out.color = vec4<f32>(base_linear * factor, 1.0);
    }
    @if(!NVF_PHYSICAL_PBR) {
        out.color = vec4<f32>(tinted * factor, 1.0);
    }
    return out;
}

// A shaft fragment's across coordinate (-1..1): the interpolated offset across `s` (world
// units) over the drawn half width at `v`, both linear in each of the card's triangles, so
// the profile is centred on the axis at every cross-section, as the CPU's energy integral
// assumes (CPU copy: `shaft_x`).
fn shaft_x(s: f32, v: f32, widths: vec2<f32>) -> f32 {
    return s / max(mix(widths.x, widths.y, clamp(v, 0.0, 1.0)), 1e-6);
}

// How bright a card is at `corner` for its `kind` (1 at its brightest; 0 outside): see the
// notes at the top. CPU copy: `card_profile`.
fn profile(corner: vec2<f32>, kind: f32) -> f32 {
    if kind > 0.5 && kind < 2.5 {
        let x = corner.x;
        if abs(x) >= 1.0 {
            return 0.0;
        }
        let v = clamp(corner.y, 0.0, 1.0);
        let across = exp(-4.0 * x * x) * (1.0 - x * x);
        let along = select(1.0 - (2.0 * v - 1.0) * (2.0 * v - 1.0), smoothstep(0.0, 0.08, v) * (1.0 - v) * (1.0 - v), kind > 1.5);
        return across * along;
    }
    let r2 = dot(corner, corner);
    if r2 >= 1.0 {
        return 0.0;
    }
    if kind > 3.5 && kind < 4.5 {
        let up_mask = smoothstep(-0.45, 0.22, corner.y);
        return exp(-1.8 * r2) * (1.0 - r2) * (1.0 - r2) * up_mask;
    }
    if kind >= 4.5 {
        return exp(-3.0 * r2) * (1.0 - r2) * (1.0 - r2);
    }
    if kind > 2.5 {
        let h = glow.extra.w;
        return (1.0 - h) * exp(-14.0 * r2) + h * exp(-3.0 * r2) * (1.0 - r2);
    }
    return exp(-4.0 * r2) * (1.0 - r2);
}

// Fragment-stage weather turbidity (0..1): couples Mie halo width and skyglow strength to
// the live physical aerial atmosphere uniform (`nvf_aerial`) when present, else falls back
// to CPU sky overcast (`glow.atmo.y`) plus gentle distance haze.
@if(NVF_PHYSICAL_PBR) fn fragment_turbidity(cam_d: f32) -> f32 {
    var base = clamp(glow.atmo.y, 0.0, 1.0);
    @if(NVF_AERIAL_LUT) {
        if nvf_aerial.weather_range.w >= 0.5 {
            let clearness = clamp(nvf_aerial.sun_dir.w, 0.0, 1.0);
            let mist_density = clamp(nvf_aerial.mist.z * 14.0, 0.0, 1.0);
            let overcast = clamp(nvf_aerial.mist.x, 0.0, 1.0);
            base = max(base, max(mist_density, (1.0 - clearness) * 0.65 + overcast * 0.35));
        }
    }
    let dist_haze = smoothstep(18000.0, 95000.0, cam_d);
    return clamp(base * 0.85 + dist_haze * 0.28, 0.0, 1.0);
}

// What ordinary materials' post-lighting step does to an additive light colour: applies
// the view's fog transmittance (with in-scatter fog colour zeroed so gamma-2.2 display fog
// applies exact transmittance without cross-term brightening against twilight/weather fog)
// and, in a view without HDR, tonemapping.
fn post(c: vec3<f32>, world_position: vec3<f32>, frag: vec2<f32>) -> vec3<f32> {
    var o = vec4<f32>(c, 1.0);
    @if(DISTANCE_FOG) {
        var zero_fog = fog;
        zero_fog.base_color = vec4<f32>(0.0, 0.0, 0.0, fog.base_color.a);
        zero_fog.directional_light_color = vec4<f32>(0.0, 0.0, 0.0, fog.directional_light_color.a);
        zero_fog.nvf_params[0] = vec4<f32>(0.0);
        zero_fog.nvf_params[1] = vec4<f32>(0.0, 0.0, 0.0, fog.nvf_params[1].w);
        zero_fog.nvf_params[2] = vec4<f32>(0.0, 0.0, 0.0, fog.nvf_params[2].w);
        o = apply_fog(zero_fog, o, world_position, view.world_position.xyz, frag);
    }
    @if(TONEMAP_IN_SHADER) {
        o = tone_mapping(o, view.color_grading);
    }
    return o.rgb;
}

// The frame behind a fragment: the view transmission texture at its pixel (the main pass's
// own region under an upscaler; as nif_material.wesl `transmission_uv`).
@if(!NVF_PHYSICAL_PBR) fn behind(frag: vec2<f32>) -> vec3<f32> {
    let lo = view.main_pass_viewport.xy + 0.5;
    let hi = view.main_pass_viewport.xy + view.main_pass_viewport.zw - 0.5;
    let uv = clamp(frag, lo, hi) / vec2<f32>(textureDimensions(view_transmission_texture));
    return textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv, 0.0).rgb;
}

// The linear light added over the frame `under` (linear) for the linear colour `colour`:
// the sum formed in display values (gamma 2.2), held to 2.0 or the frame's own value if
// brighter (nif_material.wesl `add_display` with alpha 1; CPU mirror nvf_assets
// `nif_material::add_display`).
@if(!NVF_PHYSICAL_PBR) fn add_display(colour: vec3<f32>, under: vec3<f32>) -> vec3<f32> {
    let b = max(under, vec3<f32>(0.0));
    let shown = pow(b, vec3<f32>(1.0 / 2.2));
    let added = pow(max(colour, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    let sum = min(shown + added, max(shown, vec3<f32>(2.0)));
    return max(pow(sum, vec3<f32>(2.2)) - b, vec3<f32>(0.0));
}

@fragment
fn fragment(in: GlowOut) -> @location(0) vec4<f32> {
    var corner = in.corner;
    if in.kind > 0.5 && in.kind < 2.5 {
        corner.x = shaft_x(corner.x, corner.y, in.widths);
    }
    let shape = profile(corner, in.kind);
    if shape <= 0.0 {
        discard;
    }
    // Soft depth intersection against the opaque depth prepass: dissolves halos, shafts,
    // skyglow domes, and ground pools smoothly where they meet ridges or rooftops instead of
    // slicing hard lines. Sky pixels (`scene_depth <= 0.0` in reverse-Z) stay unattenuated.
    var soft: f32 = 1.0;
    @if(DEPTH_PREPASS) {
        let scene_depth = prepass_utils::prepass_depth(in.position, 0u);
        if scene_depth > 0.0 {
            let gap = depth_ndc_to_view_z(max(in.position.z, 1e-7)) - depth_ndc_to_view_z(max(scene_depth, 1e-7));
            soft = smoothstep(0.0, max(in.soft_dist, 1.0), gap);
            if soft <= 0.001 {
                discard;
            }
        }
    }
    // Physical lighting: Nyquist-safe incandescent pinpoint core + Lorentzian atmospheric Mie
    // glare skirt, warm-white hot core desaturation, spectral Rayleigh reddening over distance,
    // and live-turbidity town skyglow domes & ground-bounce pools, added linearly to HDR.
    @if(NVF_PHYSICAL_PBR) {
        let base_rgb = max(in.color.rgb, vec3<f32>(0.0));
        let cam_d = distance(in.world_position, view.world_position.xyz);
        let turb = fragment_turbidity(cam_d);
        let round_card = in.kind < 0.5 || (in.kind > 2.5 && in.kind < 3.5);
        var linear = base_rgb * (shape * soft);
        if in.kind > 3.5 && in.kind < 4.5 {
            // Live weather coupling for macro town skyglow domes (no CPU mesh rebuild needed).
            linear *= 0.55 + 0.85 * turb;
        } else if round_card {
            let r2 = dot(corner, corner);
            let far_t = smoothstep(45000.0, 95000.0, cam_d);
            let raw_k = mix(select(16.0, 24.0, in.kind > 2.5), select(10.0, 14.0, in.kind > 2.5), far_t);
            let core_k = min(raw_k, in.core_max_k);
            let core = exp(-core_k * r2) * max(1.0 - r2, 0.0);
            let skirt_k = mix(11.0, 3.8, turb);
            let inv_s = 1.0 / (1.0 + skirt_k * r2);
            let skirt = inv_s * inv_s * max(1.0 - r2, 0.0);
            let skirt_w = mix(0.14, 0.42, turb) * select(0.72, 1.0, in.kind > 2.5);
            let peak_luma = dot(base_rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            let peak_max = max(max(base_rgb.r, base_rgb.g), base_rgb.b);
            let hot = smoothstep(1.2, 5.0, peak_luma) * core * core;
            let core_rgb = mix(base_rgb, vec3<f32>(1.0, 0.96, 0.88) * peak_max, hot * 0.45);
            linear = (core_rgb * core + base_rgb * (skirt * skirt_w)) * soft;
        }
        @if(NVF_AERIAL_LUT) {
            if nvf_aerial.weather_range.w >= 0.5 {
                // 3-channel Rayleigh wavelength-selective reddening normalized to unit
                // luminance so total attenuation still comes exclusively from `post()`.
                let d_km = cam_d * max(nvf_aerial.params.y, 1e-7);
                let t_rgb = exp(-vec3<f32>(5.802e-3, 13.558e-3, 33.100e-3) * (d_km * 1.15));
                let t_luma = max(dot(t_rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-4);
                linear *= clamp(t_rgb / t_luma, vec3<f32>(0.55), vec3<f32>(1.35));
            }
        }
        let added = max(post(linear, in.world_position, in.position.xy) - post(vec3<f32>(0.0), in.world_position, in.position.xy), vec3<f32>(0.0));
        return vec4<f32>(added, 0.0);
    }
    @if(!NVF_PHYSICAL_PBR) {
        let display = in.color.rgb * shape;
        let linear = pow(max(display, vec3<f32>(0.0)), vec3<f32>(2.2)) * soft;
        let added = max(post(linear, in.world_position, in.position.xy) - post(vec3<f32>(0.0), in.world_position, in.position.xy), vec3<f32>(0.0));
        return vec4<f32>(add_display(added, behind(in.position.xy)), 0.0);
    }
}
