#include "tsedit_ragdoll_solver.hpp"

#include <algorithm>
#include <cmath>
#include <cstring>

namespace tsedit::rag {

struct Vec3f {
    float x, y, z;
};

static inline Vec3f vadd(Vec3f a, Vec3f b) { return {a.x + b.x, a.y + b.y, a.z + b.z}; }
static inline Vec3f vsub(Vec3f a, Vec3f b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
static inline Vec3f vmul(Vec3f a, float s) { return {a.x * s, a.y * s, a.z * s}; }
static inline float vdot(Vec3f a, Vec3f b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static inline float vlen2(Vec3f a) { return vdot(a, a); }
static inline float vlen(Vec3f a) { return std::sqrt(vlen2(a)); }
static inline Vec3f vlerp(Vec3f a, Vec3f b, float t) { return vadd(vmul(a, 1.0f - t), vmul(b, t)); }
static inline Vec3f vclamp_len(Vec3f a, float max_l) {
    const float l2 = vlen2(a);
    if (l2 > max_l * max_l && l2 > 1e-12f) {
        return vmul(a, max_l / std::sqrt(l2));
    }
    return a;
}
static inline Vec3f vload(const float* p) { return {p[0], p[1], p[2]}; }
static inline void vstore(float* p, Vec3f v) { p[0] = v.x; p[1] = v.y; p[2] = v.z; }

}  // namespace tsedit::rag

extern "C" void ts_closest_pts_seg_seg(
    const float a_in[3], const float b_in[3], const float c_in[3], const float d_in[3], float out_st_pa_pb[8]
) {
    using namespace tsedit::rag;
    if (!a_in || !b_in || !c_in || !d_in || !out_st_pa_pb) return;
    const Vec3f p1 = vload(a_in), q1 = vload(b_in), p2 = vload(c_in), q2 = vload(d_in);
    const Vec3f d1 = vsub(q1, p1), d2 = vsub(q2, p2), r = vsub(p1, p2);
    const float a = vlen2(d1), e = vlen2(d2), f = vdot(d2, r);
    float s = 0.0f, t = 0.0f;

    if (a <= 1e-6f && e <= 1e-6f) {
        s = t = 0.0f;
    } else if (a <= 1e-6f) {
        s = 0.0f;
        t = std::clamp(f / e, 0.0f, 1.0f);
    } else {
        const float c = vdot(d1, r);
        if (e <= 1e-6f) {
            t = 0.0f;
            s = std::clamp(-c / a, 0.0f, 1.0f);
        } else {
            const float b = vdot(d1, d2);
            const float denom = a * e - b * b;
            s = (denom != 0.0f) ? std::clamp((b * f - c * e) / denom, 0.0f, 1.0f) : 0.0f;
            t = (b * s + f) / e;
            if (t < 0.0f) {
                t = 0.0f;
                s = std::clamp(-c / a, 0.0f, 1.0f);
            } else if (t > 1.0f) {
                t = 1.0f;
                s = std::clamp((b - c) / a, 0.0f, 1.0f);
            }
        }
    }
    const Vec3f pa = vadd(p1, vmul(d1, s));
    const Vec3f pb = vadd(p2, vmul(d2, t));
    out_st_pa_pb[0] = s; out_st_pa_pb[1] = t;
    vstore(out_st_pa_pb + 2, pa);
    vstore(out_st_pa_pb + 5, pb);
}

extern "C" void ts_step_floor_ragdoll_substeps(
    float dt_in, float floor_y, int32_t grabbed_bone, const float grabbed_target_xyz[3],
    uint32_t nb, float* pos_xyz, float* vel_xyz, float* pre_pos_xyz,
    const uint8_t* is_sim, const uint8_t* frozen, const float* bone_radius,
    uint32_t num_constraints, const uint32_t* constraints_ab, const float* constraints_param,
    uint32_t num_min_c, const uint32_t* min_c_ab, const float* min_c_param,
    uint32_t num_cones, const uint32_t* cone_gpc, const float* cone_cos_max,
    const uint32_t* colliders_ab, uint32_t num_pairs, const uint32_t* collider_pairs_ij, const float* collider_pairs_min_d
) {
    using namespace tsedit::rag;
    if (nb == 0 || !pos_xyz || !vel_xyz || !pre_pos_xyz || !is_sim || !frozen || !bone_radius) return;

    const float dt = std::clamp(dt_in, 0.002f, 0.030f);
    constexpr int kSubsteps = 8;
    const float sub_dt = dt / static_cast<float>(kSubsteps);
    const Vec3f grav{0.0f, -600.0f, 0.0f};
    const bool has_grab = (grabbed_bone >= 0 && static_cast<uint32_t>(grabbed_bone) < nb && grabbed_target_xyz != nullptr);

    for (int sub = 0; sub < kSubsteps; ++sub) {
        for (uint32_t i = 0; i < nb; ++i) {
            Vec3f pi = vload(pos_xyz + i * 3);
            vstore(pre_pos_xyz + i * 3, pi);
            if (!is_sim[i] || frozen[i]) {
                vstore(vel_xyz + i * 3, Vec3f{0, 0, 0});
                continue;
            }
            if (has_grab && static_cast<uint32_t>(grabbed_bone) == i) continue;

            const float floor_surface = floor_y + bone_radius[i];
            const bool on_floor = (pi.y <= floor_surface + 0.30f);
            Vec3f vi = vload(vel_xyz + i * 3);
            if (on_floor && !has_grab && vlen2(vi) < 9.0f) {
                vstore(vel_xyz + i * 3, Vec3f{0, 0, 0});
                continue;
            }
            const float air_drag = std::clamp(1.0f - 0.65f * sub_dt, 0.5f, 1.0f);
            vi = vmul(vadd(vi, vmul(grav, sub_dt)), air_drag);
            if (on_floor) {
                vi.x *= 0.68f;
                vi.z *= 0.68f;
                if (vi.y < 0.0f) vi.y = 0.0f;
            }
            vi = vclamp_len(vi, 650.0f);
            pi = vadd(pi, vmul(vi, sub_dt));
            if (pi.y < floor_surface) pi.y = floor_surface;
            vstore(pos_xyz + i * 3, pi);
            vstore(vel_xyz + i * 3, vi);
        }

        if (has_grab) {
            const uint32_t gi = static_cast<uint32_t>(grabbed_bone);
            Vec3f tp = vload(grabbed_target_xyz);
            tp.y = std::max(tp.y, floor_y + bone_radius[gi]);
            const float alpha = std::min(0.35f + 0.15f * (static_cast<float>(sub) / kSubsteps), 0.65f);
            Vec3f gp = vlerp(vload(pos_xyz + gi * 3), tp, alpha);
            vstore(pos_xyz + gi * 3, gp);
        }

        for (int iter = 0; iter < 4; ++iter) {
            for (uint32_t k = 0; k < num_constraints; ++k) {
                const uint32_t a = constraints_ab[k * 2];
                const uint32_t b = constraints_ab[k * 2 + 1];
                if (a >= nb || b >= nb) continue;
                const float rest = constraints_param[k * 2];
                const float stiff = constraints_param[k * 2 + 1];
                Vec3f pa = vload(pos_xyz + a * 3), pb = vload(pos_xyz + b * 3);
                const Vec3f delta = vsub(pb, pa);
                const float d = vlen(delta);
                if (d > 1e-4f) {
                    const float diff = ((d - rest) / d) * stiff;
                    const bool ap = frozen[a] || (has_grab && static_cast<uint32_t>(grabbed_bone) == a);
                    const bool bp = frozen[b] || (has_grab && static_cast<uint32_t>(grabbed_bone) == b);
                    if (ap && !bp) vstore(pos_xyz + b * 3, vsub(pb, vmul(delta, diff * 0.90f)));
                    else if (!ap && bp) vstore(pos_xyz + a * 3, vadd(pa, vmul(delta, diff * 0.90f)));
                    else if (!ap && !bp) {
                        const Vec3f corr = vmul(delta, diff * 0.48f);
                        vstore(pos_xyz + a * 3, vadd(pa, corr));
                        vstore(pos_xyz + b * 3, vsub(pb, corr));
                    }
                }
            }

            for (uint32_t k = 0; k < num_min_c; ++k) {
                const uint32_t a = min_c_ab[k * 2], b = min_c_ab[k * 2 + 1];
                if (a >= nb || b >= nb) continue;
                const float min_len = min_c_param[k * 2], stiff = min_c_param[k * 2 + 1];
                Vec3f pa = vload(pos_xyz + a * 3), pb = vload(pos_xyz + b * 3);
                const Vec3f delta = vsub(pb, pa);
                const float d = vlen(delta);
                if (d > 1e-4f && d < min_len) {
                    const float diff = ((min_len - d) / d) * stiff;
                    const bool ap = frozen[a] || (has_grab && static_cast<uint32_t>(grabbed_bone) == a);
                    const bool bp = frozen[b] || (has_grab && static_cast<uint32_t>(grabbed_bone) == b);
                    if (ap && !bp) vstore(pos_xyz + b * 3, vadd(pb, vmul(delta, diff * 0.90f)));
                    else if (!ap && bp) vstore(pos_xyz + a * 3, vsub(pa, vmul(delta, diff * 0.90f)));
                    else if (!ap && !bp) {
                        const Vec3f corr = vmul(delta, diff * 0.50f);
                        vstore(pos_xyz + a * 3, vsub(pa, corr));
                        vstore(pos_xyz + b * 3, vadd(pb, corr));
                    }
                }
            }

            if (iter == 2) {
                for (uint32_t k = 0; k < num_cones; ++k) {
                    const uint32_t gp = cone_gpc[k * 3], p = cone_gpc[k * 3 + 1], c = cone_gpc[k * 3 + 2];
                    if (gp >= nb || p >= nb || c >= nb) continue;
                    const Vec3f pgp = vload(pos_xyz + gp * 3), pp = vload(pos_xyz + p * 3), pc = vload(pos_xyz + c * 3);
                    const bool pf = (pp.y <= floor_y + bone_radius[p] + 0.30f);
                    const bool cf = (pc.y <= floor_y + bone_radius[c] + 0.30f);
                    if (pf && cf && !has_grab) continue;
                    const Vec3f pd_raw = vsub(pp, pgp);
                    const float pd_len = vlen(pd_raw);
                    const Vec3f seg = vsub(pc, pp);
                    const float seg_len = vlen(seg);
                    if (pd_len > 0.707f && seg_len > 0.25f) {
                        const Vec3f pdir = vmul(pd_raw, 1.0f / pd_len);
                        const Vec3f cdir = vmul(seg, 1.0f / seg_len);
                        const float dot = vdot(cdir, pdir);
                        const float cos_max = cone_cos_max[k];
                        if (dot < cos_max) {
                            Vec3f ortho = vsub(cdir, vmul(pdir, dot));
                            const float ol = vlen(ortho);
                            ortho = (ol > 1e-5f) ? vmul(ortho, 1.0f / ol) : Vec3f{1, 0, 0};
                            const float sin_max = std::sqrt(std::max(1.0f - cos_max * cos_max, 0.0f));
                            Vec3f c_dir = vadd(vmul(pdir, cos_max), vmul(ortho, sin_max));
                            const float cl = vlen(c_dir);
                            if (cl > 1e-5f) c_dir = vmul(c_dir, 1.0f / cl);
                            const Vec3f desired = vadd(pp, vmul(c_dir, seg_len));
                            const bool cp = frozen[c] || (has_grab && static_cast<uint32_t>(grabbed_bone) == c);
                            if (!cp) vstore(pos_xyz + c * 3, vlerp(pc, desired, 0.08f));
                        }
                    }
                }
            }

            if ((iter == 1 || iter == 3) && colliders_ab && collider_pairs_ij && collider_pairs_min_d) {
                for (uint32_t k = 0; k < num_pairs; ++k) {
                    const uint32_t ci = collider_pairs_ij[k * 2];
                    const uint32_t cj = collider_pairs_ij[k * 2 + 1];
                    const float min_d = collider_pairs_min_d[k];
                    const uint32_t a1 = colliders_ab[ci * 2], a2 = colliders_ab[ci * 2 + 1];
                    const uint32_t b1 = colliders_ab[cj * 2], b2 = colliders_ab[cj * 2 + 1];
                    if (a1 >= nb || a2 >= nb || b1 >= nb || b2 >= nb) continue;
                    float st_pa_pb[8];
                    ts_closest_pts_seg_seg(pos_xyz + a1 * 3, pos_xyz + a2 * 3, pos_xyz + b1 * 3, pos_xyz + b2 * 3, st_pa_pb);
                    const Vec3f pa = vload(st_pa_pb + 2), pb = vload(st_pa_pb + 5);
                    const Vec3f sep = vsub(pa, pb);
                    const float dist2 = vlen2(sep);
                    if (dist2 < min_d * min_d) {
                        const float dist = std::sqrt(dist2);
                        const Vec3f nrm = (dist > 1e-4f) ? vmul(sep, 1.0f / dist) : Vec3f{0, 1, 0};
                        const float pen = (min_d - dist) * 0.60f;
                        const bool ap = frozen[a1] || frozen[a2] || (has_grab && (static_cast<uint32_t>(grabbed_bone) == a1 || static_cast<uint32_t>(grabbed_bone) == a2));
                        const bool bp = frozen[b1] || frozen[b2] || (has_grab && (static_cast<uint32_t>(grabbed_bone) == b1 || static_cast<uint32_t>(grabbed_bone) == b2));
                        const float wa = ap ? 0.0f : (bp ? 1.0f : 0.5f);
                        const float wb = bp ? 0.0f : (ap ? 1.0f : 0.5f);
                        const float s = st_pa_pb[0], t = st_pa_pb[1];
                        if (wa > 0.0f) {
                            const Vec3f push_a = vmul(nrm, pen * wa);
                            if (a1 == a2) vstore(pos_xyz + a1 * 3, vadd(vload(pos_xyz + a1 * 3), push_a));
                            else {
                                vstore(pos_xyz + a1 * 3, vadd(vload(pos_xyz + a1 * 3), vmul(push_a, 1.0f - s)));
                                vstore(pos_xyz + a2 * 3, vadd(vload(pos_xyz + a2 * 3), vmul(push_a, s)));
                            }
                        }
                        if (wb > 0.0f) {
                            const Vec3f push_b = vmul(nrm, -pen * wb);
                            if (b1 == b2) vstore(pos_xyz + b1 * 3, vadd(vload(pos_xyz + b1 * 3), push_b));
                            else {
                                vstore(pos_xyz + b1 * 3, vadd(vload(pos_xyz + b1 * 3), vmul(push_b, 1.0f - t)));
                                vstore(pos_xyz + b2 * 3, vadd(vload(pos_xyz + b2 * 3), vmul(push_b, t)));
                            }
                        }
                    }
                }
            }

            for (uint32_t i = 0; i < nb; ++i) {
                if (is_sim[i] && !frozen[i]) {
                    const float floor_surface = floor_y + bone_radius[i];
                    if (pos_xyz[i * 3 + 1] < floor_surface) pos_xyz[i * 3 + 1] = floor_surface;
                }
            }
        }

        for (uint32_t i = 0; i < nb; ++i) {
            if (!is_sim[i] || frozen[i]) {
                vstore(vel_xyz + i * 3, Vec3f{0, 0, 0});
                continue;
            }
            const Vec3f pi = vload(pos_xyz + i * 3), pre = vload(pre_pos_xyz + i * 3);
            Vec3f v = vmul(vclamp_len(vmul(vsub(pi, pre), 1.0f / sub_dt), 420.0f), 0.96f);
            const float floor_surface = floor_y + bone_radius[i];
            if (pi.y <= floor_surface + 0.30f) {
                v.x *= 0.68f; v.z *= 0.68f;
                if (v.y > 0.0f && v.y < 20.0f) v.y = 0.0f;
                if (!has_grab && vlen(v) < 6.0f) v = Vec3f{0, 0, 0};
            } else if (!has_grab && vlen(v) < 1.5f) {
                v = Vec3f{0, 0, 0};
            }
            vstore(vel_xyz + i * 3, v);
        }
    }
}
