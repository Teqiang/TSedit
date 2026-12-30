struct Uniforms {
    mvp: mat4x4<f32>,
    mv: mat4x4<f32>,
    normal_mat: mat4x4<f32>,
    eye_pos: vec4<f32>,
    // x: mode (0=wire, 1=clay/matcap, 2=unlit, 3=lit, 4=normals, 5=grid rgb, 6=stage floor)
    // y: alpha_test_ref, z: is_dark, w: use_clay_fallback
    params: vec4<f32>,
    // x: bump_strength, y: phong_boost, z: phong_exponent, w: flags (bit0=halflambert, bit1=rimlight, bit2=selfillum, bit3=sfm_engine)
    mat_props: vec4<f32>,
    // x,y,z: $phongfresnelranges, w: $rimlightboost
    mat_fresnel: vec4<f32>,
    // rgb: top/sky ambient cube tint, w: $rimlightexponent
    ambient_top: vec4<f32>,
    // rgb: bottom/bounce ambient cube tint, w: reserved
    ambient_bot: vec4<f32>,
    // rgb: fog color, w: fog density (0 = off)
    fog_params: vec4<f32>,
    // x: active_light_count (0..6), y: tonemap_exposure (0 = legacy studio), z: floor_shadow_strength, w: floor_shadow_radius
    scene_params: vec4<f32>,
    // xyz: view-space light pos, w: kind (0=Point, 1=Spot/Projected, 2=Directional)
    lights_pos: array<vec4<f32>, 6>,
    // xyz: view-space aim direction (from light toward target), w: cos(outer_half_fov)
    lights_dir: array<vec4<f32>, 6>,
    // rgb: color * intensity, w: attenuation range
    lights_col: array<vec4<f32>, 6>,
    // xyz: runtime material color tint ($color / Health proxy RGB), w: roughness
    mat_tint: vec4<f32>,
    // x: workbench_matcap_preset (0=Clay,1=RedWax,2=Pearl,3=Metal,4=Blender4Light)
    // y: cavity_strength (0..1.5), z: xray_alpha (1.0=opaque, <0.99=X-Ray), w: flags (bit0=wire_overlay_bias, bit1=outline)
    workbench: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

@group(1) @binding(0)
var mesh_tex: texture_2d<f32>;
@group(1) @binding(1)
var matcap_tex: texture_2d<f32>;
@group(1) @binding(2)
var tex_sampler: sampler;
@group(1) @binding(3)
var bump_tex: texture_2d<f32>;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) cavity: f32,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) view_normal: vec3<f32>,
    @location(2) uv_mesh: vec2<f32>,
    @location(3) uv_matcap: vec2<f32>,
    @location(4) view_dir: vec3<f32>,
    @location(5) view_pos: vec3<f32>,
    @location(6) world_pos: vec3<f32>,
    @location(7) cavity: f32,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip_pos = u.mvp * vec4<f32>(in.pos, 1.0);
    let wb_flags = i32(u.workbench.w + 0.5);
    if ((wb_flags & 1) != 0) {
        // Wireframe overlay push toward camera to eliminate z-fighting cleanly
        out.clip_pos.z -= 0.00028 * out.clip_pos.w;
    }
    out.world_normal = in.normal;
    out.world_pos = in.pos;
    out.uv_mesh = in.uv;
    out.cavity = in.cavity;

    let view_pos = (u.mv * vec4<f32>(in.pos, 1.0)).xyz;
    let e = normalize(-view_pos);
    let n_raw = (u.normal_mat * vec4<f32>(in.normal, 0.0)).xyz;
    let n_len = length(n_raw);
    let n = select(vec3<f32>(0.0, 1.0, 0.0), n_raw / n_len, n_len > 1e-5);
    out.view_normal = n;
    out.view_dir = e;
    out.view_pos = view_pos;

    // Blender Workbench orthonormal basis MatCap UVs (workbench_matcap.bsl.hh)
    let inv_ez = 1.0 / max(1.0 + e.z, 1e-4);
    let b_xy = -e.x * e.y * inv_ez;
    let b1 = vec3<f32>(1.0 - e.x * e.x * inv_ez, b_xy, -e.x);
    let b2 = vec3<f32>(b_xy, 1.0 - e.y * e.y * inv_ez, -e.y);
    out.uv_matcap = vec2<f32>(dot(b1, n), dot(b2, n)) * 0.496 + vec2<f32>(0.5, 0.5);
    return out;
}

fn perturb_normal(n: vec3<f32>, p_view: vec3<f32>, uv: vec2<f32>, map_n: vec3<f32>, bump_scale: f32) -> vec3<f32> {
    if (bump_scale <= 0.01) {
        return n;
    }
    let dp1 = dpdx(p_view);
    let dp2 = dpdy(p_view);
    let duv1 = dpdx(uv);
    let duv2 = dpdy(uv);
    let dp2perp = cross(dp2, n);
    let dp1perp = cross(n, dp1);
    let t = dp2perp * duv1.x + dp1perp * duv2.x;
    let b = dp2perp * duv1.y + dp1perp * duv2.y;
    let invmax = inverseSqrt(max(dot(t, t), dot(b, b)) + 1e-8);
    let tn_raw = map_n * 2.0 - vec3<f32>(1.0);
    let tn = vec3<f32>(tn_raw.x * bump_scale, -tn_raw.y * bump_scale, max(tn_raw.z, 0.02));
    return normalize((t * invmax) * tn.x + (b * invmax) * tn.y + n * tn.z);
}

fn source_fresnel(ndotv: f32, ranges: vec3<f32>) -> f32 {
    let f = 1.0 - clamp(ndotv, 0.0, 1.0);
    let f4 = f * f * f * f;
    let mid = clamp(4.0 * f * (1.0 - f), 0.0, 1.0);
    return clamp(mix(ranges.x, ranges.z, f4) + ranges.y * mid * 0.35, 0.0, 2.5);
}

fn eval_sfm_lights(
    n: vec3<f32>,
    v: vec3<f32>,
    view_pos: vec3<f32>,
    world_y_up_dot: f32,
    halflambert: bool,
    phong_boost: f32,
    phong_exp: f32,
    fresnel_ranges: vec3<f32>,
    rim_enabled: bool,
    rim_exp: f32,
    rim_boost: f32,
    light_count: i32,
) -> array<vec3<f32>, 2> {
    let hemi = clamp(0.5 + 0.5 * world_y_up_dot, 0.0, 1.0);
    var diff_accum = mix(u.ambient_bot.rgb, u.ambient_top.rgb, hemi);
    var spec_accum = vec3<f32>(0.0);

    let ndotv = max(dot(n, v), 0.0);
    let fresnel_val = source_fresnel(ndotv, fresnel_ranges);

    for (var i = 0; i < 6; i = i + 1) {
        if (i >= light_count) {
            break;
        }
        let lpos = u.lights_pos[i];
        let ldir_u = u.lights_dir[i];
        let lcol = u.lights_col[i];
        let kind = i32(lpos.w + 0.5);
        let range = max(lcol.w, 8.0);

        var ldir = vec3<f32>(0.0, 1.0, 0.0);
        var atten = 1.0;

        if (kind == 2) {
            // Directional light_environment (sun/sky)
            let dlen = length(ldir_u.xyz);
            ldir = select(vec3<f32>(0.3, 0.9, 0.3), -ldir_u.xyz / max(dlen, 1e-5), dlen > 1e-5);
            atten = 1.0;
        } else {
            let lvec = lpos.xyz - view_pos;
            let dist = max(length(lvec), 1.0);
            ldir = lvec / dist;
            let dnorm = dist / range;
            let range_win = pow(clamp(1.0 - pow(clamp(dnorm, 0.0, 1.0), 4.0), 0.0, 1.0), 2.0);
            atten = clamp((1.0 / (0.20 + 2.8 * dnorm * dnorm)) * range_win, 0.0, 2.2);
            if (kind == 1) {
                // Spot / env_projectedtexture / DmeProjectedLight
                let spot_axis = normalize(ldir_u.xyz);
                let cos_ang = dot(-ldir, spot_axis);
                let cos_outer = ldir_u.w;
                let cos_inner = mix(1.0, cos_outer, 0.58);
                let spot = smoothstep(cos_outer, cos_inner, cos_ang);
                atten = atten * spot;
            }
        }

        let ndl_raw = dot(n, ldir);
        let ndl_hl = pow(clamp(ndl_raw * 0.5 + 0.5, 0.0, 1.0), 2.0);
        let ndl_lambert = max(ndl_raw, 0.0);
        let diff = select(ndl_lambert, ndl_hl, halflambert);
        diff_accum = diff_accum + lcol.rgb * diff * atten;

        if (phong_boost > 0.001) {
            let half_v = normalize(ldir + v);
            let ndoth = max(dot(n, half_v), 0.0);
            let spec_gate = smoothstep(-0.08, 0.16, ndl_raw);
            let spec = pow(ndoth, max(phong_exp, 1.0)) * phong_boost * fresnel_val * spec_gate;
            spec_accum = spec_accum + lcol.rgb * spec * atten;
        }
    }

    if (rim_enabled && light_count > 0) {
        let rim = pow(clamp(1.0 - ndotv, 0.0, 1.0), max(rim_exp, 1.0)) * rim_boost;
        let rim_tint = mix(u.ambient_top.rgb * 0.65, vec3<f32>(0.85, 0.92, 1.0), 0.55);
        spec_accum = spec_accum + rim_tint * rim * (0.28 + 0.72 * hemi);
    }

    return array<vec3<f32>, 2>(diff_accum, spec_accum);
}

fn sfm_filmic_tonemap(hdr: vec3<f32>, exposure: f32) -> vec3<f32> {
    let x = hdr * max(exposure, 0.1);
    let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    return clamp(mapped, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn apply_saturated_vivid_albedo(c: vec3<f32>) -> vec3<f32> {
    let p = pow(clamp(c, vec3<f32>(1e-4), vec3<f32>(1.0)), vec3<f32>(0.89));
    let mx = max(max(p.r, p.g), p.b);
    let mn = min(min(p.r, p.g), p.b);
    let chroma = mx - mn;
    let lum = dot(p, vec3<f32>(0.2126, 0.7152, 0.0722));
    let sat_amt = mix(1.78, 1.54, clamp(chroma * 1.4, 0.0, 1.0));
    let vivid = clamp(mix(vec3<f32>(lum), p, sat_amt), vec3<f32>(0.0), vec3<f32>(1.0));
    return clamp((vivid - vec3<f32>(0.5)) * 1.14 + vec3<f32>(0.50), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn apply_saturated_soft_internal(c: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    // Richer vivid saturation & contrast with stronger internal fold shading (no external lights or rim)
    let vibrant_contrast = apply_saturated_vivid_albedo(c);

    // Slightly deeper internal self-shading inside folds/crevices (no outer silhouette darkening)
    let internal_wrap = clamp(dot(n, normalize(vec3<f32>(0.22, 0.58, 0.78))) * 0.5 + 0.5, 0.0, 1.0);
    let top_bias = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let internal_shade = mix(0.38, 1.07, clamp(internal_wrap * 0.70 + top_bias * 0.30, 0.0, 1.0));

    return clamp(vibrant_contrast * 1.06 * internal_shade, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn eval_studio_light_one(
    l: vec3<f32>,
    col: vec3<f32>,
    w: f32,
    n: vec3<f32>,
    v: vec3<f32>,
    r_vec: vec3<f32>,
    roughness: f32,
) -> array<vec3<f32>, 2> {
    let nl = dot(l, n);
    let w1 = w + 1.0;
    let wrapped = clamp((nl + w) / (w1 * w1), 0.0, 1.0);
    let diff = col * wrapped;

    let h = normalize(l + v);
    let spec_ang = clamp(dot(h, n), 1e-4, 1.0);
    let spec_nl = clamp(nl, 0.0, 1.0);
    let gloss = (1.0 - roughness) * (1.0 - w);
    let sh = exp2(9.0 * gloss + 1.0);
    let norm_f = sh * 0.125 + 1.0;
    let blinn = pow(spec_ang, sh) * spec_nl * norm_f;
    let w_env = mix(w, 1.0, roughness);
    let env_nl = clamp((dot(l, r_vec) + w_env) / ((1.0 + w_env) * (1.0 + w_env)), 0.0, 1.0);
    let spec = col * mix(blinn, env_nl, w * w);
    return array<vec3<f32>, 2>(diff, spec);
}

// Blender Workbench 4-light wrapped diffuse + normalized Blinn specular (workbench_world_light.bsl.hh)
fn eval_blender_studio_4light(base_col: vec3<f32>, n: vec3<f32>, v: vec3<f32>, roughness: f32, metallic: f32) -> vec3<f32> {
    let diff_col = mix(base_col, vec3<f32>(0.0), metallic);
    let spec_col = mix(vec3<f32>(0.05), base_col, metallic);
    let r_vec = reflect(-v, n);

    let s0 = eval_studio_light_one(normalize(vec3<f32>(0.52, 0.68, 0.52)), vec3<f32>(0.92, 0.88, 0.82), 0.45, n, v, r_vec, roughness);
    let s1 = eval_studio_light_one(normalize(vec3<f32>(-0.74, 0.25, 0.62)), vec3<f32>(0.34, 0.42, 0.54), 0.65, n, v, r_vec, roughness);
    let s2 = eval_studio_light_one(normalize(vec3<f32>(0.18, -0.45, 0.87)), vec3<f32>(0.22, 0.24, 0.28), 0.75, n, v, r_vec, roughness);
    let s3 = eval_studio_light_one(normalize(vec3<f32>(-0.22, 0.55, -0.80)), vec3<f32>(0.42, 0.46, 0.56), 0.55, n, v, r_vec, roughness);

    let diff_light = vec3<f32>(0.085, 0.092, 0.105) + s0[0] + s1[0] + s2[0] + s3[0];
    let spec_light = s0[1] + s1[1] + s2[1] + s3[1];

    let nv = clamp(dot(n, v), 0.0, 1.0);
    let brdf = mix(spec_col, vec3<f32>(1.0), exp2(-8.35 * nv) * (1.0 - roughness));
    let spec_out = spec_light * brdf;
    let spec_energy = dot(brdf, vec3<f32>(0.33333));
    return clamp(diff_light * diff_col * (1.0 - spec_energy * 0.65) + spec_out * 0.55, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn eval_workbench_clay(preset: i32, n: vec3<f32>, v: vec3<f32>, wn: vec3<f32>, matcap_rgb: vec3<f32>) -> vec3<f32> {
    if (preset == 1) {
        // ZBrush / Blender Red Sculpt Wax
        let base_wax = vec3<f32>(0.68, 0.22, 0.17);
        let l1 = normalize(vec3<f32>(0.42, 0.72, 0.55));
        let wrap = pow(clamp(dot(n, l1) * 0.55 + 0.45, 0.0, 1.0), 1.6);
        let h1 = normalize(l1 + v);
        let spec1 = pow(clamp(dot(n, h1), 0.0, 1.0), 42.0) * 0.44;
        let fres = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0) * 0.22;
        return clamp(base_wax * (0.28 + 0.92 * wrap) + vec3<f32>(0.98, 0.86, 0.80) * spec1 + vec3<f32>(0.85, 0.45, 0.36) * fres, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if (preset == 2) {
        // Pearl Studio Ceramic
        let base_pearl = vec3<f32>(0.85, 0.87, 0.91);
        let lit = eval_blender_studio_4light(base_pearl, n, v, 0.22, 0.05);
        return clamp(mix(lit, matcap_rgb, 0.18), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if (preset == 3) {
        // Brushed Studio Metal
        let base_met = vec3<f32>(0.62, 0.66, 0.72);
        let r_dir = reflect(-v, n);
        let sky_ref = mix(vec3<f32>(0.14, 0.16, 0.20), vec3<f32>(0.86, 0.90, 0.96), smoothstep(-0.35, 0.65, r_dir.y));
        let lit = eval_blender_studio_4light(base_met, n, v, 0.28, 0.78);
        return clamp(mix(lit, sky_ref, 0.32), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if (preset == 4) {
        // Pure Blender Workbench 4-Light Clay Rig
        return eval_blender_studio_4light(vec3<f32>(0.76, 0.78, 0.81), n, v, 0.58, 0.0);
    }
    // Default 0: Blender Clay + MatCap blend
    let hemi = 0.5 + 0.5 * wn.y;
    let clay = mix(vec3<f32>(0.74, 0.76, 0.80), matcap_rgb * 1.15, 0.45);
    let key_dir = normalize(vec3<f32>(0.42, 0.72, 0.56));
    let key_hl = pow(clamp(dot(n, key_dir) * 0.5 + 0.5, 0.0, 1.0), 2.0);
    let clay_l = mix(vec3<f32>(0.17), vec3<f32>(0.29), hemi) + vec3<f32>(0.96, 0.92, 0.86) * key_hl * 0.82;
    return clamp(clay * clay_l, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Blender Workbench Cavity (combines C++ geometric Laplace-Beltrami cavity + precomputed uniform screen-space edge)
fn apply_workbench_cavity(col: vec3<f32>, ss_edge: f32, geom_cav: f32, strength: f32) -> vec3<f32> {
    if (strength <= 0.01) {
        return col;
    }
    let combined = clamp(geom_cav * 0.65 + ss_edge * 0.45, -1.0, 1.0);
    let valley = max(-combined, 0.0);
    let ridge = max(combined, 0.0);
    let factor = clamp(1.0 - valley * 0.42 * strength + ridge * 0.24 * strength, 0.45, 1.32);
    return clamp(col * factor, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn apply_workbench_post(col: vec3<f32>, n_view: vec3<f32>, v: vec3<f32>, geom_cav: f32, ss_edge: f32, alpha: f32) -> vec4<f32> {
    var out_col = apply_workbench_cavity(col, ss_edge, geom_cav, u.workbench.y);
    var out_a = alpha;
    let wb_flags = i32(u.workbench.w + 0.5);
    if ((wb_flags & 2) != 0) {
        let fres = 1.0 - abs(dot(n_view, v));
        let edge_mask = smoothstep(0.62, 0.88, fres);
        let outline_col = select(vec3<f32>(0.04, 0.045, 0.055), vec3<f32>(0.96, 0.62, 0.22), u.params.z > 0.5);
        out_col = mix(out_col, outline_col, edge_mask * 0.78);
    }
    if (u.workbench.z < 0.99) {
        let rim = pow(1.0 - abs(dot(n_view, v)), 1.6);
        out_a = clamp(alpha * mix(u.workbench.z, min(u.workbench.z + 0.34, 0.92), rim), 0.12, 0.95);
    }
    return vec4<f32>(out_col, out_a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let matcap = textureSample(matcap_tex, tex_sampler, in.uv_matcap);
    let raw_sampled = textureSample(mesh_tex, tex_sampler, in.uv_mesh);
    let sampled_diffuse = vec4<f32>(raw_sampled.rgb * u.mat_tint.rgb, raw_sampled.a * u.mat_tint.a);
    let sampled_bump = textureSample(bump_tex, tex_sampler, in.uv_mesh);

    let n_geom = normalize(in.view_normal);
    let n = perturb_normal(n_geom, in.view_pos, in.uv_mesh, sampled_bump.rgb, u.mat_props.x);
    let dn_dx = dpdx(n);
    let dn_dy = dpdy(n);
    let ss_edge = clamp((dn_dx.x - dn_dy.y) * 1.35, -0.75, 0.75);
    let floor_fw_raw = max(fwidth(in.world_pos.x), fwidth(in.world_pos.z));
    let v = normalize(in.view_dir);
    let wn = normalize(in.world_normal);

    let mode = i32(u.params.x + 0.5);
    if (mode == 5) {
        return vec4<f32>(in.world_normal, 1.0);
    }
    if (mode == 11) {
        // Blender Viewport Wireframe Overlay over solid mesh
        return vec4<f32>(0.04, 0.05, 0.07, 0.65);
    }

    if (mode == 0) {
        return select(
            vec4<f32>(0.22, 0.28, 0.36, 1.0),
            vec4<f32>(0.90, 0.62, 0.24, 1.0),
            u.params.z > 0.5
        );
    }

    let flags = i32(u.mat_props.w + 0.5);
    let halflambert = (flags & 1) != 0;
    let rim_enabled = (flags & 2) != 0;
    let selfillum = (flags & 4) != 0;
    let use_sfm = (flags & 8) != 0;
    let is_translucent = (flags & 16) != 0;
    let pulse_npr = (flags & 32) != 0;
    let pulse_pbr = (flags & 64) != 0;
    let is_dark_room = (flags & 128) != 0;
    let light_count = i32(u.scene_params.x + 0.5);
    let exposure = u.scene_params.y;

    // Mode 8: Unified Stencil-Clean Planar Cast Floor Shadow (single shadow, washes out smoothly under bright/close lights)
    if (mode == 8) {
        let sdx = in.world_pos.x - u.eye_pos.x;
        let sdz = in.world_pos.z - u.eye_pos.z;
        let dist_c = length(vec2<f32>(sdx, sdz));
        let sr = max(u.scene_params.w, 12.0);
        let fade = 1.0 - smoothstep(sr * 1.4, sr * 6.2, dist_c);
        var light_wash = 1.0;
        if (light_count > 0) {
            let lres_sh = eval_sfm_lights(
                vec3<f32>(0.0, 1.0, 0.0),
                v,
                in.view_pos,
                1.0,
                false,
                0.0,
                16.0,
                vec3<f32>(0.0),
                false,
                4.0,
                0.0,
                light_count,
            );
            let floor_lum = dot(lres_sh[0], vec3<f32>(0.299, 0.587, 0.114));
            light_wash = clamp(1.0 - smoothstep(0.42, 2.05, floor_lum), 0.0, 1.0);
        }
        let strength = clamp(u.scene_params.z * light_wash, 0.0, 0.58);
        return vec4<f32>(0.02, 0.022, 0.028, clamp(strength * fade, 0.0, 0.58));
    }

    // Mode 9: Studio Backdrop Configurable Floor (0=Smooth, 1=Checkerboard, 2=Concrete)
    if (mode == 9) {
        let style_id = i32(u.scene_params.z + 0.5);
        if (style_id >= 3) {
            discard;
        }
        let dx = in.world_pos.x - u.eye_pos.x;
        let dz = in.world_pos.z - u.eye_pos.z;
        let radial = length(vec2<f32>(dx, dz));
        let sr = max(u.scene_params.w, 12.0);
        let edge_blur = 1.0 - smoothstep(sr * 1.6, sr * 7.8, radial);
        let near_soft = 0.88 - 0.14 * smoothstep(sr * 0.2, sr * 2.2, radial);

        var floor_col = vec3<f32>(0.135, 0.142, 0.156);
        if (style_id == 1) {
            let tile_sz = clamp(sr * 0.65, 16.0, 44.0);
            let gx = floor(in.world_pos.x / tile_sz);
            let gz = floor(in.world_pos.z / tile_sz);
            let fx = fract(in.world_pos.x / tile_sz);
            let fz = fract(in.world_pos.z / tile_sz);
            let fw = floor_fw_raw / tile_sz;
            let chk_raw = abs((gx + gz) - 2.0 * floor((gx + gz) * 0.5));
            let mip_blend = clamp(fw * 1.8, 0.0, 0.5);
            let chk = mix(chk_raw, 0.5, mip_blend);
            let dark_tile = vec3<f32>(0.105, 0.110, 0.122);
            let light_tile = vec3<f32>(0.175, 0.184, 0.200);
            floor_col = mix(dark_tile, light_tile, chk);
            let border_x = smoothstep(0.0, 0.04 + fw, min(fx, 1.0 - fx));
            let border_z = smoothstep(0.0, 0.04 + fw, min(fz, 1.0 - fz));
            let seam = 1.0 - (border_x * border_z);
            floor_col = mix(floor_col, vec3<f32>(0.095, 0.100, 0.112), seam * 0.22 * (1.0 - mip_blend));
        } else if (style_id == 2) {
            let n1 = sin(in.world_pos.x * 0.37) * cos(in.world_pos.z * 0.41);
            let n2 = cos((in.world_pos.x + in.world_pos.z) * 0.19);
            let grain = (n1 * 0.5 + n2 * 0.5) * 0.012;
            floor_col = vec3<f32>(0.148 + grain, 0.152 + grain, 0.162 + grain);
        }

        if (use_sfm && light_count > 0) {
            let lres = eval_sfm_lights(
                vec3<f32>(0.0, 1.0, 0.0),
                v,
                in.view_pos,
                1.0,
                false,
                0.08,
                18.0,
                vec3<f32>(0.02, 0.12, 0.35),
                false,
                4.0,
                0.0,
                light_count,
            );
            floor_col = floor_col * clamp(vec3<f32>(0.48) + lres[0] * 0.55, vec3<f32>(0.35), vec3<f32>(1.55));
        }

        let horizon_fog = vec3<f32>(0.185, 0.192, 0.210);
        let fog_mix = smoothstep(sr * 1.6, sr * 6.8, radial) * 0.82;
        let final_rgb = mix(floor_col, horizon_fog, fog_mix);
        return vec4<f32>(final_rgb, clamp(edge_blur * near_soft, 0.0, 0.96));
    }

    // Mode 6: In-Game / SFM lit stage floor with linear lighting, contact shadow & Source distance fog
    if (mode == 6) {
        let fx = floor(in.world_pos.x / 24.0);
        let fz = floor(in.world_pos.z / 24.0);
        let chk = (abs(fx + fz) % 2.0);
        let tile = mix(vec3<f32>(0.22, 0.23, 0.26), vec3<f32>(0.27, 0.29, 0.33), chk);
        let tile_lin = pow(tile, vec3<f32>(2.2));
        let lres = eval_sfm_lights(
            n_geom,
            v,
            in.view_pos,
            1.0,
            false,
            0.12,
            24.0,
            vec3<f32>(0.02, 0.12, 0.35),
            false,
            4.0,
            0.0,
            light_count,
        );
        let shadow_dx = in.world_pos.x - u.eye_pos.x;
        let shadow_dz = in.world_pos.z - u.eye_pos.z;
        let sd = length(vec2<f32>(shadow_dx, shadow_dz));
        let sr = max(u.scene_params.w, 8.0);
        let shadow_ao = 1.0 - u.scene_params.z * smoothstep(sr, sr * 0.15, sd);
        var stage_hdr = (tile_lin * lres[0] + lres[1] * 0.28) * shadow_ao;
        let stage_tm = sfm_filmic_tonemap(stage_hdr, max(exposure, 1.0));
        var stage_rgb = pow(clamp(stage_tm, vec3<f32>(1e-4), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
        let dist_cam = length(in.view_pos);
        let radial = length(vec2<f32>(shadow_dx, shadow_dz));
        let edge_fade = 1.0 - smoothstep(sr * 6.5, sr * 14.0, radial);
        let fog_f = clamp(u.fog_params.w * dist_cam * 0.0018, 0.0, 0.92);
        let fogged = mix(stage_rgb, u.fog_params.rgb, fog_f);
        let alpha = clamp(edge_fade * 0.94, 0.0, 1.0);
        return vec4<f32>(fogged, alpha);
    }

    // Legacy single movable white point-light test mode (eye_pos.w > 0.5)
    if (u.eye_pos.w > 0.5) {
        let lvec = u.eye_pos.xyz - in.view_pos;
        let ldist = max(length(lvec), 1.0);
        let ldir = lvec / ldist;
        let ndl = max(dot(n, ldir), 0.0);
        let half_l = normalize(ldir + v);
        let spec_l = pow(max(dot(n, half_l), 0.0), max(u.mat_props.z, 24.0)) * 0.45 * smoothstep(0.0, 0.12, ndl);
        let atten = clamp(1.25 / (1.0 + 0.00007 * ldist * ldist), 0.18, 1.38);
        let single_white = vec3<f32>(0.025) + vec3<f32>(1.08 * ndl * atten);

        if (mode == 1) {
            let clay = eval_workbench_clay(i32(u.workbench.x + 0.5), n, v, wn, matcap.rgb);
            return apply_workbench_post(clamp(clay * single_white + vec3<f32>(spec_l * atten), vec3<f32>(0.0), vec3<f32>(1.0)), n, v, in.cavity, ss_edge, 1.0);
        }
        if (mode == 4) {
            return apply_workbench_post(wn * 0.5 + vec3<f32>(0.5), n, v, in.cavity, ss_edge, 1.0);
        }
        let diffuse = select(
            sampled_diffuse,
            vec4<f32>(0.74, 0.77, 0.82, 1.0),
            u.params.w > 0.5
        );
        if (u.params.y > 0.0 && diffuse.a < u.params.y) {
            discard;
        }
        let lt_alpha = select(1.0, diffuse.a, is_translucent);
        if (mode == 7) {
            return apply_workbench_post(apply_saturated_soft_internal(diffuse.rgb, n), n, v, in.cavity, ss_edge, lt_alpha);
        }
        if (mode == 2) {
            return apply_workbench_post(diffuse.rgb * single_white, n, v, in.cavity, ss_edge, lt_alpha);
        }
        return apply_workbench_post(clamp(diffuse.rgb * single_white + vec3<f32>(spec_l * atten * 0.55), vec3<f32>(0.0), vec3<f32>(1.0)), n, v, in.cavity, ss_edge, lt_alpha);
    }

    if (mode == 4) {
        return apply_workbench_post(wn * 0.5 + vec3<f32>(0.5), n, v, in.cavity, ss_edge, 1.0);
    }

    let diffuse = select(
        sampled_diffuse,
        vec4<f32>(0.74, 0.77, 0.82, 1.0),
        u.params.w > 0.5
    );

    if (mode >= 2 && u.params.y > 0.0 && diffuse.a < u.params.y) {
        discard;
    }

    let solid_or_alpha = select(1.0, diffuse.a, is_translucent);

    if (mode == 2) {
        return apply_workbench_post(diffuse.rgb, n, v, in.cavity, ss_edge, solid_or_alpha);
    }
    if (mode == 7) {
        return apply_workbench_post(apply_saturated_soft_internal(diffuse.rgb, n), n, v, in.cavity, ss_edge, solid_or_alpha);
    }

    // Active SFM Engine Multi-Light + Dark Room + Source VertexLitGeneric pipeline
    if (use_sfm && (light_count > 0 || is_dark_room)) {
        if (is_dark_room && light_count == 0) {
            return vec4<f32>(0.0, 0.0, 0.0, select(solid_or_alpha, 1.0, mode == 1));
        }
        let lres = eval_sfm_lights(
            n,
            v,
            in.view_pos,
            wn.y,
            halflambert,
            u.mat_props.y,
            u.mat_props.z,
            u.mat_fresnel.xyz,
            rim_enabled && !is_dark_room,
            u.ambient_top.w,
            u.mat_fresnel.w,
            light_count,
        );
        let base_sat = select(diffuse.rgb, apply_saturated_vivid_albedo(diffuse.rgb) * 1.05, mode == 10);
        let albedo_srgb = select(
            base_sat,
            mix(vec3<f32>(0.74, 0.76, 0.80), matcap.rgb * 1.15, 0.38),
            mode == 1
        );
        let albedo_lin = pow(clamp(albedo_srgb, vec3<f32>(1e-4), vec3<f32>(1.0)), vec3<f32>(2.2));
        var hdr = albedo_lin * lres[0] + lres[1] * 0.55;
        let tm_lin = sfm_filmic_tonemap(hdr, max(exposure, 1.0));
        var out_rgb = pow(clamp(tm_lin, vec3<f32>(1e-4), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
        if (selfillum && mode != 1 && !is_dark_room) {
            out_rgb = max(out_rgb, base_sat * 0.92);
        }
        if (u.fog_params.w > 0.0001) {
            let fog_f = clamp(u.fog_params.w * length(in.view_pos) * 0.0018, 0.0, 0.88);
            out_rgb = mix(out_rgb, u.fog_params.rgb, fog_f);
        }
        let out_a = select(solid_or_alpha, 1.0, mode == 1);
        return apply_workbench_post(out_rgb, n, v, in.cavity, ss_edge, out_a);
    }

    // Default Source Engine In-Game Studio Lighting (L4D2-faithful linear sRGB Half-Lambert + warm key + deep crevices)
    let key_dir = normalize(vec3<f32>(0.42, 0.72, 0.56));
    let fill_dir = normalize(vec3<f32>(-0.72, 0.18, 0.48));
    let key_hl = pow(clamp(dot(n, key_dir) * 0.5 + 0.5, 0.0, 1.0), 2.0);
    let fill_diff = max(dot(n, fill_dir), 0.0);
    let hemi = 0.5 + 0.5 * wn.y;
    let fresnel = source_fresnel(max(dot(n, v), 0.0), u.mat_fresnel.xyz);
    let half_vec = normalize(key_dir + v);
    let has_phong = u.mat_props.y > 0.001;
    let phong_str = select(0.0, u.mat_props.y * 0.22, has_phong);
    let spec = pow(max(dot(n, half_vec), 0.0), max(u.mat_props.z, 24.0)) * phong_str * smoothstep(0.15, 0.55, key_hl);

    if (mode == 1) {
        let clay_lit = eval_workbench_clay(i32(u.workbench.x + 0.5), n, v, wn, matcap.rgb);
        return apply_workbench_post(clamp(clay_lit + vec3<f32>(spec), vec3<f32>(0.0), vec3<f32>(1.0)), n, v, in.cavity, ss_edge, 1.0);
    }

    let eff_rgb = select(diffuse.rgb, apply_saturated_vivid_albedo(diffuse.rgb) * 1.06, mode == 10);

    // PulseShader NPR (anime cel-shading: soft 2-band terminator + crisp rim + hair/eye highlight)
    if (pulse_npr && (mode == 3 || mode == 10)) {
        let ndl_key = clamp(dot(n, key_dir) * 0.5 + 0.5, 0.0, 1.0);
        let cel_band = smoothstep(0.42, 0.50, ndl_key);
        let shadow_tint = vec3<f32>(0.68, 0.66, 0.78);
        let npr_term = mix(shadow_tint, vec3<f32>(1.04, 1.01, 0.98), cel_band);
        let fresnel_npr = pow(1.0 - max(dot(n, v), 0.0), 3.6);
        let rim_npr = smoothstep(0.42, 0.72, fresnel_npr) * (0.28 + 0.45 * cel_band);
        let spec_step = smoothstep(0.86, 0.92, max(dot(n, half_vec), 0.0)) * 0.24 * cel_band;
        var out_npr = clamp(eff_rgb * npr_term + vec3<f32>(rim_npr * 0.28 + spec_step), vec3<f32>(0.0), vec3<f32>(1.0));
        if (selfillum) {
            out_npr = max(out_npr, eff_rgb * 0.94);
        }
        return apply_workbench_post(out_npr, n, v, in.cavity, ss_edge, solid_or_alpha);
    }

    // PulseShader PBR (metallic-roughness microfacet approximation under Studio Light)
    if (pulse_pbr && (mode == 3 || mode == 10)) {
        let rough = clamp(u.mat_tint.w, 0.04, 1.0);
        let metal = clamp(u.ambient_bot.w, 0.0, 1.0);
        let base_lin = pow(clamp(eff_rgb, vec3<f32>(1e-4), vec3<f32>(1.0)), vec3<f32>(2.2));
        let f0 = mix(vec3<f32>(0.04), base_lin, metal);
        let ndv = max(dot(n, v), 0.001);
        let ndl = max(dot(n, key_dir), 0.0);
        let ndh = max(dot(n, half_vec), 0.0);
        let a2 = rough * rough;
        let a4 = a2 * a2;
        let denom = ndh * ndh * (a4 - 1.0) + 1.0;
        let ndf = a4 / max(3.14159 * denom * denom, 1e-4);
        let fresnel_pbr = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - max(dot(half_vec, v), 0.0), 5.0);
        let spec_pbr = (ndf * fresnel_pbr) * (0.28 / max(ndv + ndl, 0.25)) * ndl;
        let kd = (vec3<f32>(1.0) - fresnel_pbr) * (1.0 - metal);
        let amb_pbr = mix(vec3<f32>(0.06, 0.065, 0.075), vec3<f32>(0.18, 0.20, 0.24), hemi);
        let env_refl = f0 * mix(0.28, 0.92, (1.0 - rough) * (0.4 + 0.6 * hemi));
        let pbr_lin = kd * base_lin * (amb_pbr + vec3<f32>(1.15, 1.02, 0.88) * ndl + vec3<f32>(0.22, 0.26, 0.32) * fill_diff) + spec_pbr + env_refl;
        var out_pbr = pow(clamp(pbr_lin / (pbr_lin + vec3<f32>(0.85)), vec3<f32>(1e-4), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
        if (selfillum) {
            out_pbr = max(out_pbr, eff_rgb * 0.94);
        }
        return apply_workbench_post(out_pbr, n, v, in.cavity, ss_edge, solid_or_alpha);
    }

    // Evaluate lighting in linear space so skin, denim, and shadows keep Image-2 L4D2 richness
    let diff_lin = pow(clamp(eff_rgb, vec3<f32>(1e-4), vec3<f32>(1.0)), vec3<f32>(2.0));
    let amb_lin = mix(vec3<f32>(0.032, 0.032, 0.036), vec3<f32>(0.095, 0.100, 0.112), hemi);
    let light_lin = amb_lin
        + vec3<f32>(1.18, 0.96, 0.74) * key_hl * 1.02
        + vec3<f32>(0.18, 0.22, 0.28) * fill_diff * 0.35
        + vec3<f32>(0.65, 0.70, 0.78) * fresnel * 0.05;
    let lit_lin = diff_lin * clamp(light_lin, vec3<f32>(0.02), vec3<f32>(1.65)) + vec3<f32>(spec * 0.35);
    var out_rgb = pow(clamp(lit_lin, vec3<f32>(1e-4), vec3<f32>(1.0)), vec3<f32>(0.50));
    if (selfillum) {
        out_rgb = max(out_rgb, eff_rgb * 0.92);
    }
    return apply_workbench_post(out_rgb, n, v, in.cavity, ss_edge, solid_or_alpha);
}
