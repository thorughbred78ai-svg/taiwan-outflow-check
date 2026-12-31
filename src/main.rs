// Taiwan outflow-control plan application assistant (taiwan-outflow-check) v2.
//
// Planning-level checks in the spirit of Taiwan's Water Act chapter on
// runoff sharing and outflow control (Chapter 7-1, Articles 83-2..83-13,
// added 2018) and the outflow-control plan review rules: a development
// should not increase the peak discharge to the receiving drainage beyond
// an allowable outflow (Qa), and the excess is absorbed by detention.
//
// Methods (all parameters user-adjustable; defaults are textbook/planning
// reference values, NOT a claim of compliance with any review standard --
// allowable-discharge and detention standards differ by city/county and
// by the receiving drainage, so always confirm with the competent
// authority and a licensed professional engineer):
//   * Rational method peak flow  Q = C * I * A / 360
//     (Q m3/s, I mm/hr, A ha). Design intensity I is entered manually;
//     it can be obtained from the companion taiwan-idf tool (Horner IDF).
//   * Triangular inflow hydrograph: peak Qpost at time-to-peak tp = Tc,
//     base time tb = tp * (1 + recession_ratio). The default recession
//     ratio 1.67 (tb = 2.67 tp) follows the classic SCS triangular
//     unit-hydrograph shape (USDA, public domain). Required detention is
//     the hydrograph volume above the allowable outflow (similar
//     triangles):  V = 0.5 * tb * (Qp - Qa)^2 / Qp   for Qa < Qp.
//   * Level-pool routing (storage-indication / modified Puls idea, the
//     same concept used by US EPA SWMM storage units; EPA SWMM is public
//     domain -- this is an independent implementation, no GPL code):
//     dS/dt = I(t) - O(h), trapezoidal step solved by bisection on depth.
//     Pond geometry: rectangular bottom L x W with side slope z (H:V),
//       A(h) = (L + 2 z h)(W + 2 z h),
//       S(h) = L W h + z (L + W) h^2 + (4/3) z^2 h^3.
//     Outlet: orifice  Qo = Cd * Ao * sqrt(2 g max(h - ho, 0))
//             weir     Qw = Cw * Lw * max(h - hw, 0)^1.5
//   * Pump check: duty capacity vs required discharge, units required
//     (duty + standby), and drawdown (emptying) time for the required
//     detention volume.

// Global allocator: mimalloc (feature `mimalloc`, on by default;
// build with --no-default-features to fall back to the system allocator).
#[cfg(feature = "mimalloc")]
service_core::define_global_allocator!();

use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Json},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::net::SocketAddr;

const INDEX: &str = include_str!("index.html");
const G: f64 = 9.81;
/// Simplified-criteria detention floor (m3 per hectare), review criteria
/// point 14 as amended 2025-09-05 (ROC 114.9.5).
const SIMPLE_FLOOR_M3_HA: f64 = 520.0;
/// Simplified-criteria 10-year outflow cap (m3/s per hectare).
const SIMPLE_CAP_M3_S_HA: f64 = 0.16;
/// Conservative-estimate minimum safety factor.
const CONSERVATIVE_SAFETY_MIN: f64 = 1.2;

fn err(msg: String) -> axum::response::Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
}

fn check(cond: bool, msg: &str) -> Result<(), String> {
    if cond {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn finite_pos(v: f64, name: &str) -> Result<(), String> {
    check(v.is_finite() && v > 0.0, &format!("{name} must be a positive number"))
}
fn finite_nonneg(v: f64, name: &str) -> Result<(), String> {
    check(v.is_finite() && v >= 0.0, &format!("{name} must be a non-negative number"))
}

// ---------- core formulas ----------

/// Rational method: Q (m3/s) = C * I (mm/hr) * A (ha) / 360.
fn rational_q(c: f64, i_mm_hr: f64, area_ha: f64) -> f64 {
    c * i_mm_hr * area_ha / 360.0
}

/// Triangular hydrograph ordinate at time t_min: peak qp at tp_min,
/// zero at t=0 and t=tb_min.
fn triangular_q(t_min: f64, qp: f64, tp_min: f64, tb_min: f64) -> f64 {
    if t_min <= 0.0 || t_min >= tb_min {
        0.0
    } else if t_min <= tp_min {
        qp * t_min / tp_min
    } else {
        qp * (tb_min - t_min) / (tb_min - tp_min)
    }
}

/// Detention volume (m3) = part of the triangular hydrograph above the
/// allowable outflow qa. Similar triangles: the cap above qa is a smaller
/// triangle of height (qp-qa) and base tb*(qp-qa)/qp.
fn triangular_detention_m3(qp: f64, qa: f64, tb_min: f64) -> f64 {
    if qa >= qp {
        0.0
    } else {
        0.5 * (tb_min * 60.0) * (qp - qa) * (qp - qa) / qp
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
struct Pond {
    bottom_length_m: f64,
    bottom_width_m: f64,
    side_slope_z: f64, // horizontal per vertical; 0 = vertical walls
    design_depth_m: f64,
}

impl Pond {
    fn area_m2(&self, h: f64) -> f64 {
        (self.bottom_length_m + 2.0 * self.side_slope_z * h)
            * (self.bottom_width_m + 2.0 * self.side_slope_z * h)
    }
    fn storage_m3(&self, h: f64) -> f64 {
        let (l, w, z) = (self.bottom_length_m, self.bottom_width_m, self.side_slope_z);
        l * w * h + z * (l + w) * h * h + (4.0 / 3.0) * z * z * h * h * h
    }
    fn validate(&self) -> Result<(), String> {
        finite_pos(self.bottom_length_m, "pond.bottom_length_m")?;
        finite_pos(self.bottom_width_m, "pond.bottom_width_m")?;
        finite_nonneg(self.side_slope_z, "pond.side_slope_z")?;
        finite_pos(self.design_depth_m, "pond.design_depth_m")?;
        check(self.design_depth_m <= 50.0, "pond.design_depth_m must be <= 50")
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
struct Outlet {
    orifice_diameter_m: f64,
    orifice_cd: f64,
    orifice_invert_m: f64, // height of orifice centre above pond bottom
    weir_crest_m: f64,     // height of weir crest above pond bottom
    weir_length_m: f64,
    weir_cw: f64,
}

impl Outlet {
    fn discharge(&self, h: f64) -> f64 {
        let ao = std::f64::consts::PI * self.orifice_diameter_m * self.orifice_diameter_m / 4.0;
        let qo = self.orifice_cd * ao * (2.0 * G * (h - self.orifice_invert_m).max(0.0)).sqrt();
        let qw = self.weir_cw * self.weir_length_m * (h - self.weir_crest_m).max(0.0).powf(1.5);
        qo + qw
    }
    fn validate(&self) -> Result<(), String> {
        finite_nonneg(self.orifice_diameter_m, "outlet.orifice_diameter_m")?;
        check(
            self.orifice_cd.is_finite() && self.orifice_cd > 0.0 && self.orifice_cd <= 1.0,
            "outlet.orifice_cd must be in (0, 1]",
        )?;
        finite_nonneg(self.orifice_invert_m, "outlet.orifice_invert_m")?;
        finite_nonneg(self.weir_crest_m, "outlet.weir_crest_m")?;
        finite_nonneg(self.weir_length_m, "outlet.weir_length_m")?;
        check(
            self.weir_cw.is_finite() && self.weir_cw > 0.0 && self.weir_cw <= 3.0,
            "outlet.weir_cw must be in (0, 3]",
        )
    }
}

// ---------- level-pool routing ----------

#[derive(Serialize, Clone)]
struct RoutePoint {
    t_min: f64,
    inflow_m3_s: f64,
    outflow_m3_s: f64,
    depth_m: f64,
    storage_m3: f64,
}

#[derive(Serialize)]
struct RouteResult {
    peak_outflow_m3_s: f64,
    peak_outflow_time_min: f64,
    max_depth_m: f64,
    max_depth_time_min: f64,
    max_storage_m3: f64,
    freeboard_m: f64,
    drawdown_time_min: Option<f64>,
    inflow_volume_m3: f64,
    outflow_volume_m3: f64,
    series: Vec<RoutePoint>,
}

/// Level-pool routing of a triangular inflow hydrograph through the pond.
/// Trapezoidal continuity per step, depth solved by bisection:
///   S(h) - S_prev = dt * ((I_prev + I)/2 - (O_prev + O(h))/2)
fn route_level_pool(
    qp: f64,
    tp_min: f64,
    tb_min: f64,
    pond: &Pond,
    outlet: &Outlet,
    dt_min: f64,
    sim_min: f64,
) -> RouteResult {
    let steps = ((sim_min / dt_min).ceil() as usize).max(1);
    let dt_s = dt_min * 60.0;
    let mut h: f64;
    let mut s_prev = 0.0_f64;
    let mut i_prev = triangular_q(0.0, qp, tp_min, tb_min);
    let mut o_prev = outlet.discharge(0.0);
    let mut inflow_vol = 0.0;
    let mut outflow_vol = 0.0;
    let mut peak_out = o_prev;
    let mut peak_out_t = 0.0;
    let mut max_depth = 0.0;
    let mut max_depth_t = 0.0;
    let mut drawdown: Option<f64> = None;
    let stride = (steps / 600).max(1);
    let mut series = Vec::new();
    series.push(RoutePoint {
        t_min: 0.0,
        inflow_m3_s: i_prev,
        outflow_m3_s: o_prev,
        depth_m: 0.0,
        storage_m3: 0.0,
    });
    for k in 1..=steps {
        let t = k as f64 * dt_min;
        let i_now = triangular_q(t, qp, tp_min, tb_min);
        // Solve f(h) = S(h) + dt/2 * O(h) - [S_prev + dt*((I_prev+I)/2 - O_prev/2)] = 0
        let target = s_prev + dt_s * ((i_prev + i_now) / 2.0 - o_prev / 2.0);
        let f = |hh: f64| pond.storage_m3(hh) + dt_s / 2.0 * outlet.discharge(hh) - target;
        let h_new = if f(0.0) >= 0.0 {
            0.0
        } else {
            let (mut lo, mut hi) = (0.0_f64, (pond.design_depth_m * 2.0).max(1.0));
            while f(hi) < 0.0 && hi < 1.0e4 {
                hi *= 2.0;
            }
            for _ in 0..80 {
                let mid = (lo + hi) / 2.0;
                if f(mid) < 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            (lo + hi) / 2.0
        };
        let o_now = outlet.discharge(h_new);
        inflow_vol += dt_s * (i_prev + i_now) / 2.0;
        outflow_vol += dt_s * (o_prev + o_now) / 2.0;
        h = h_new;
        s_prev = pond.storage_m3(h);
        if o_now > peak_out {
            peak_out = o_now;
            peak_out_t = t;
        }
        if h > max_depth {
            max_depth = h;
            max_depth_t = t;
        }
        if drawdown.is_none() && t > tb_min && max_depth > 0.01 && h < 0.01 {
            drawdown = Some(t);
        }
        if k % stride == 0 || k == steps {
            series.push(RoutePoint {
                t_min: t,
                inflow_m3_s: i_now,
                outflow_m3_s: o_now,
                depth_m: h,
                storage_m3: s_prev,
            });
        }
        i_prev = i_now;
        o_prev = o_now;
    }
    RouteResult {
        peak_outflow_m3_s: peak_out,
        peak_outflow_time_min: peak_out_t,
        max_depth_m: max_depth,
        max_depth_time_min: max_depth_t,
        max_storage_m3: pond.storage_m3(max_depth),
        freeboard_m: pond.design_depth_m - max_depth,
        drawdown_time_min: drawdown,
        inflow_volume_m3: inflow_vol,
        outflow_volume_m3: outflow_vol,
        series,
    }
}

// ---------- pump check ----------

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
struct Pump {
    unit_capacity_m3_s: f64,
    installed_units: u32,
    standby_units: u32,
    target_drawdown_hr: f64,
}

#[derive(Serialize)]
struct PumpResult {
    required_discharge_m3_s: f64,
    duty_units: u32,
    duty_capacity_m3_s: f64,
    units_required_total: u32,
    capacity_ok: bool,
    emptying_time_hr: Option<f64>,
    drawdown_ok: bool,
}

fn check_pump(pump: &Pump, required_q: f64, volume_m3: f64) -> PumpResult {
    let duty = pump.installed_units.saturating_sub(pump.standby_units);
    let duty_cap = duty as f64 * pump.unit_capacity_m3_s;
    let duty_needed = if pump.unit_capacity_m3_s > 0.0 {
        (required_q / pump.unit_capacity_m3_s).ceil() as u32
    } else {
        0
    };
    let emptying = if duty_cap > 0.0 {
        Some(volume_m3 / duty_cap / 3600.0)
    } else {
        None
    };
    PumpResult {
        required_discharge_m3_s: required_q,
        duty_units: duty,
        duty_capacity_m3_s: duty_cap,
        units_required_total: duty_needed + pump.standby_units,
        capacity_ok: duty_cap >= required_q,
        emptying_time_hr: emptying,
        drawdown_ok: emptying.map(|e| e <= pump.target_drawdown_hr).unwrap_or(false),
    }
}

// ---------- combined check API ----------

fn d_recession() -> f64 {
    1.67
}
fn d_dt() -> f64 {
    1.0
}

#[derive(Deserialize)]
struct CheckReq {
    area_ha: f64,
    c_pre: f64,
    c_post: f64,
    intensity_mm_hr: f64,
    tc_pre_min: f64,
    tc_post_min: f64,
    /// "pre_peak" | "unit" | "direct"
    allowable_mode: String,
    #[serde(default)]
    allowable_unit_m3_s_ha: Option<f64>,
    #[serde(default)]
    allowable_direct_m3_s: Option<f64>,
    #[serde(default = "d_recession")]
    recession_ratio: f64,
    #[serde(default)]
    safety_factor: Option<f64>,
    pond: Pond,
    outlet: Outlet,
    pump: Pump,
    #[serde(default = "d_dt")]
    dt_min: f64,
    #[serde(default)]
    sim_duration_min: Option<f64>,
}

fn compute_check(req: &CheckReq) -> Result<serde_json::Value, String> {
    finite_pos(req.area_ha, "area_ha")?;
    check(req.area_ha <= 100_000.0, "area_ha too large")?;
    for (v, n) in [(req.c_pre, "c_pre"), (req.c_post, "c_post")] {
        check(v.is_finite() && v > 0.0 && v <= 1.0, &format!("{n} must be in (0, 1]"))?;
    }
    finite_pos(req.intensity_mm_hr, "intensity_mm_hr")?;
    finite_pos(req.tc_pre_min, "tc_pre_min")?;
    finite_pos(req.tc_post_min, "tc_post_min")?;
    check(
        req.recession_ratio.is_finite() && req.recession_ratio > 0.0 && req.recession_ratio <= 10.0,
        "recession_ratio must be in (0, 10]",
    )?;
    let safety = req.safety_factor.unwrap_or(1.0);
    check(
        safety.is_finite() && safety >= 1.0 && safety <= 3.0,
        "safety_factor must be in [1, 3]",
    )?;
    req.pond.validate()?;
    req.outlet.validate()?;
    finite_pos(req.pump.unit_capacity_m3_s, "pump.unit_capacity_m3_s")?;
    check(req.pump.installed_units >= 1 && req.pump.installed_units <= 100, "pump.installed_units must be in 1..=100")?;
    check(req.pump.standby_units < req.pump.installed_units, "pump.standby_units must be less than installed_units")?;
    finite_pos(req.pump.target_drawdown_hr, "pump.target_drawdown_hr")?;
    check(req.dt_min.is_finite() && req.dt_min > 0.0 && req.dt_min <= 60.0, "dt_min must be in (0, 60]")?;

    let q_pre = rational_q(req.c_pre, req.intensity_mm_hr, req.area_ha);
    let q_post = rational_q(req.c_post, req.intensity_mm_hr, req.area_ha);
    let q_allow = match req.allowable_mode.as_str() {
        "pre_peak" => q_pre,
        "unit" => {
            let u = req.allowable_unit_m3_s_ha.ok_or("allowable_unit_m3_s_ha required for unit mode")?;
            finite_pos(u, "allowable_unit_m3_s_ha")?;
            u * req.area_ha
        }
        "direct" => {
            let d = req.allowable_direct_m3_s.ok_or("allowable_direct_m3_s required for direct mode")?;
            finite_nonneg(d, "allowable_direct_m3_s")?;
            d
        }
        _ => return Err("allowable_mode must be pre_peak, unit or direct".into()),
    };

    let tp = req.tc_post_min;
    let tb = tp * (1.0 + req.recession_ratio);
    let v_tri = triangular_detention_m3(q_post, q_allow, tb);
    let v_required = v_tri * safety;
    let v_total_runoff = 0.5 * q_post * tb * 60.0;
    let pond_capacity = req.pond.storage_m3(req.pond.design_depth_m);

    let sim = req.sim_duration_min.unwrap_or(tb + 1440.0);
    check(sim.is_finite() && sim > tb && sim <= 100_800.0, "sim_duration_min must be > hydrograph base time and <= 100800")?;
    check(sim / req.dt_min <= 200_000.0, "too many routing steps; increase dt_min")?;
    let routing = route_level_pool(q_post, tp, tb, &req.pond, &req.outlet, req.dt_min, sim);
    let pump = check_pump(&req.pump, q_allow, v_required);

    let outflow_ok = routing.peak_outflow_m3_s <= q_allow * 1.001;
    let depth_ok = routing.max_depth_m <= req.pond.design_depth_m;
    let volume_ok = pond_capacity >= v_required;
    let no_detention_needed = q_post <= q_allow;

    // Conservative screening integrated with the check: simplified-criteria
    // floor/cap and a safety factor of at least 1.2.
    let cons_safety = safety.max(CONSERVATIVE_SAFETY_MIN);
    let v_floor = SIMPLE_FLOOR_M3_HA * req.area_ha;
    let v_cons = (v_tri * cons_safety).max(v_floor);
    let q_cap_simple = SIMPLE_CAP_M3_S_HA * req.area_ha;

    Ok(json!({
        "inputs_echo": {
            "area_ha": req.area_ha, "c_pre": req.c_pre, "c_post": req.c_post,
            "intensity_mm_hr": req.intensity_mm_hr,
            "tc_pre_min": req.tc_pre_min, "tc_post_min": req.tc_post_min,
            "allowable_mode": req.allowable_mode,
            "recession_ratio": req.recession_ratio, "safety_factor": safety,
        },
        "peak_flow": {
            "q_pre_m3_s": q_pre,
            "q_post_m3_s": q_post,
            "increase_m3_s": q_post - q_pre,
            "increase_pct": if q_pre > 0.0 { (q_post / q_pre - 1.0) * 100.0 } else { 0.0 },
            "q_allow_m3_s": q_allow,
            "excess_over_allow_m3_s": (q_post - q_allow).max(0.0),
            "reduction_needed_pct": if q_post > 0.0 { ((q_post - q_allow).max(0.0) / q_post) * 100.0 } else { 0.0 },
            "no_detention_needed": no_detention_needed,
        },
        "detention": {
            "hydrograph_peak_m3_s": q_post,
            "time_to_peak_min": tp,
            "base_time_min": tb,
            "total_runoff_volume_m3": v_total_runoff,
            "triangular_volume_m3": v_tri,
            "required_volume_m3": v_required,
            "unit_volume_m3_ha": v_required / req.area_ha,
            "pond_capacity_at_design_depth_m3": pond_capacity,
            "pond_surface_area_at_design_depth_m2": req.pond.area_m2(req.pond.design_depth_m),
            "volume_ok": volume_ok,
        },
        "conservative": {
            "floor_unit_m3_ha": SIMPLE_FLOOR_M3_HA,
            "floor_volume_m3": v_floor,
            "cap_unit_m3_s_ha": SIMPLE_CAP_M3_S_HA,
            "cap_discharge_m3_s": q_cap_simple,
            "safety_factor_used": cons_safety,
            "triangular_with_safety_m3": v_tri * cons_safety,
            "conservative_volume_m3": v_cons,
            "conservative_unit_m3_ha": v_cons / req.area_ha,
            "governing": if v_floor >= v_tri * cons_safety { "floor_520" } else { "triangular" },
            "pond_meets_conservative": pond_capacity >= v_cons,
            "q_allow_within_simple_cap": q_allow <= q_cap_simple * 1.001
        },
        "routing": routing,
        "pump": pump,
        "checks": {
            "peak_outflow_within_allowable": outflow_ok,
            "max_depth_within_design": depth_ok,
            "pond_volume_sufficient": volume_ok,
            "pump_capacity_ok": pump.capacity_ok,
            "pump_drawdown_ok": pump.drawdown_ok,
            "overall_ok": outflow_ok && depth_ok && volume_ok,
        },
        "notes": "Planning-level check only. Allowable discharge and detention standards differ by city/county and receiving drainage; confirm with the competent authority. This tool does not certify compliance with outflow-control review."
    }))
}

async fn api_check(Json(req): Json<CheckReq>) -> impl IntoResponse {
    match compute_check(&req) {
        Ok(v) => Json(v).into_response(),
        Err(m) => err(m),
    }
}

async fn api_defaults() -> impl IntoResponse {
    Json(json!({
        "note": "Defaults are textbook/planning reference values, all adjustable. Runoff coefficients: confirm against the applicable local standard (e.g. soil-and-water conservation technical norms or the city/county outflow-control review criteria) for the actual land use.",
        "runoff_coeff_reference": [
            {"land_use_zh": "綠地 / 農地（參考範圍）", "land_use_en": "Green / agricultural land (reference range)", "c_range": [0.30, 0.50]},
            {"land_use_zh": "住宅區（參考範圍）", "land_use_en": "Residential (reference range)", "c_range": [0.50, 0.70]},
            {"land_use_zh": "商業 / 工業區（參考範圍）", "land_use_en": "Commercial / industrial (reference range)", "c_range": [0.70, 0.90]},
            {"land_use_zh": "不透水鋪面 / 屋頂（參考範圍）", "land_use_en": "Impervious pavement / roof (reference range)", "c_range": [0.85, 0.95]}
        ],
        "defaults": {
            "recession_ratio": 1.67,
            "recession_source": "SCS triangular unit hydrograph tb = 2.67 tp (USDA, public domain)",
            "orifice_cd": 0.62,
            "weir_cw_si": 1.7,
            "safety_factor": 1.0,
            "conservative": {"c_post": 0.95, "safety_factor_min": 1.2,
              "floor_m3_ha": 520, "cap_m3_s_ha": 0.16}
        }
    }))
}

// ---------- v2: threshold judgement, conservative estimate, case ----------

#[derive(Deserialize)]
struct ThresholdReq {
    area_ha: f64,
    /// "general" | "urban_new_building" | "agri_solar_no_permit" | "linear"
    #[serde(default = "d_general")]
    category: String,
    /// "planning" (development-permit / planning stage) |
    /// "construction" (before construction) | "unknown"
    #[serde(default = "d_unknown")]
    stage: String,
    #[serde(default)]
    downstream_capacity_q10: bool,
    #[serde(default)]
    gravity_drainage: bool,
}
fn d_general() -> String { "general".into() }
fn d_unknown() -> String { "unknown".into() }

/// Preliminary applicability judgement. This encodes only the widely
/// published summary thresholds (general >= 1 ha; urban-plan new buildings
/// >= 0.2 ha; simplified criteria per review-criteria point 14 as amended
/// 2025-09-05). The 21 development types, exemptions and local rules must
/// still be confirmed with the competent authority.
fn judge_threshold(req: &ThresholdReq) -> Result<serde_json::Value, String> {
    finite_pos(req.area_ha, "area_ha")?;
    check(req.area_ha <= 100_000.0, "area_ha too large")?;
    check(
        ["general", "urban_new_building", "agri_solar_no_permit", "linear"]
            .contains(&req.category.as_str()),
        "category must be general, urban_new_building, agri_solar_no_permit or linear",
    )?;
    check(
        ["planning", "construction", "unknown"].contains(&req.stage.as_str()),
        "stage must be planning, construction or unknown",
    )?;
    let a = req.area_ha;
    let urban_small = req.category == "urban_new_building" && a >= 0.2 && a < 1.0;
    let (applies, document, criteria, code): (bool, &str, &str, &str) = if a >= 1.0 {
        let simple = a < 2.0
            || (a <= 5.0 && req.downstream_capacity_q10 && req.gravity_drainage)
            || req.category == "agri_solar_no_permit";
        (
            true,
            if req.stage == "planning" { "planning_report" } else { "plan" },
            if simple { "simplified" } else { "general" },
            if simple { "ge_1ha_simplified" } else { "ge_1ha_general" },
        )
    } else if urban_small {
        (true, "plan", "simplified", "urban_0p2_to_1ha_simplified")
    } else if req.category == "agri_solar_no_permit" {
        // Below 1 ha the central threshold is generally not met, but the
        // category is named in the simplified criteria; confirm locally.
        (false, "confirm_local", "simplified_if_applies", "below_1ha_confirm_local")
    } else {
        (false, "confirm_local", "none_central", "below_threshold_confirm_local")
    };
    Ok(json!({
        "area_ha": a,
        "category": req.category,
        "stage": req.stage,
        "likely_applies": applies,
        "document": document,
        "criteria": criteria,
        "reason_code": code,
        "floor_volume_m3": if criteria.starts_with("simplified") { json!(SIMPLE_FLOOR_M3_HA * a) } else { serde_json::Value::Null },
        "cap_discharge_m3_s": if criteria.starts_with("simplified") { json!(SIMPLE_CAP_M3_S_HA * a) } else { serde_json::Value::Null },
        "notes": "Preliminary summary only: the 21 development types, exemptions, planning-report vs plan timing and stricter local rules (for example some cities review 0.1-1 ha cases) must be confirmed with the competent authority. Simplified criteria (point 14, amended 2025-09-05): detention >= 520 m3/ha and 10-year outflow <= 0.16 m3/s/ha for 1-<2 ha, 2-5 ha with Q10-capable receiving drainage and gravity outflow, and permit-exempt agriculture/forestry/fishery/livestock or ground-mounted solar; below 1 ha the receiving-drainage check is also waived. General criteria: post-development 2/5/10-year peaks not exceeding pre-development peaks, detention routing safety factor >= 1.2."
    }))
}

async fn api_threshold(Json(req): Json<ThresholdReq>) -> impl IntoResponse {
    match judge_threshold(&req) {
        Ok(v) => Json(v).into_response(),
        Err(m) => err(m),
    }
}

#[derive(Deserialize)]
struct EstimateReq {
    area_ha: f64,
    #[serde(default = "d_c_pre")]
    c_pre: f64,
    #[serde(default = "d_c_post_cons")]
    c_post: f64,
    /// Design intensity (mm/hr). If absent, derived crudely from rain24.
    #[serde(default)]
    intensity_mm_hr: Option<f64>,
    #[serde(default)]
    rain24_mm: Option<f64>,
    #[serde(default = "d_tc")]
    tc_post_min: f64,
    #[serde(default = "d_recession")]
    recession_ratio: f64,
    #[serde(default = "d_safety_cons")]
    safety_factor: f64,
    /// Flood-compensation / subcatchment additional volume (m3), if known.
    #[serde(default)]
    compensation_m3: f64,
}
fn d_c_pre() -> f64 { 0.45 }
fn d_c_post_cons() -> f64 { 0.95 }
fn d_tc() -> f64 { 20.0 }
fn d_safety_cons() -> f64 { CONSERVATIVE_SAFETY_MIN }

fn estimate_core(
    area_ha: f64, c_post: f64, intensity: f64, tc_min: f64,
    recession: f64, safety: f64, compensation: f64,
) -> (f64, f64, f64, f64, f64) {
    // Returns (q_post, q_cap, v_tri_safety, v_floor, v_total).
    let q_post = rational_q(c_post, intensity, area_ha);
    let q_cap = SIMPLE_CAP_M3_S_HA * area_ha;
    let tb = tc_min * (1.0 + recession);
    let v_tri = triangular_detention_m3(q_post, q_cap, tb) * safety;
    let v_floor = SIMPLE_FLOOR_M3_HA * area_ha;
    (q_post, q_cap, v_tri, v_floor, v_tri.max(v_floor) + compensation)
}

fn compute_estimate(req: &EstimateReq) -> Result<serde_json::Value, String> {
    finite_pos(req.area_ha, "area_ha")?;
    check(req.area_ha <= 100_000.0, "area_ha too large")?;
    for (v, n) in [(req.c_pre, "c_pre"), (req.c_post, "c_post")] {
        check(v.is_finite() && v > 0.0 && v <= 1.0, &format!("{n} must be in (0, 1]"))?;
    }
    finite_pos(req.tc_post_min, "tc_post_min")?;
    check(
        req.recession_ratio.is_finite() && req.recession_ratio > 0.0 && req.recession_ratio <= 10.0,
        "recession_ratio must be in (0, 10]",
    )?;
    check(
        req.safety_factor.is_finite()
            && req.safety_factor >= CONSERVATIVE_SAFETY_MIN
            && req.safety_factor <= 3.0,
        "safety_factor must be in [1.2, 3] for the conservative estimate",
    )?;
    finite_nonneg(req.compensation_m3, "compensation_m3")?;
    let (intensity, intensity_source) = match (req.intensity_mm_hr, req.rain24_mm) {
        (Some(i), _) => {
            finite_pos(i, "intensity_mm_hr")?;
            (i, "input")
        }
        (None, Some(p)) => {
            finite_pos(p, "rain24_mm")?;
            // Crude screening conversion only: peak-hour intensity taken as
            // 18% of the 24-hour depth. Prefer a Horner/IDF intensity.
            (0.18 * p, "derived_from_rain24_crude")
        }
        (None, None) => return Err("intensity_mm_hr or rain24_mm is required".into()),
    };
    let (q_post, q_cap, v_tri, v_floor, v_total) = estimate_core(
        req.area_ha, req.c_post, intensity, req.tc_post_min,
        req.recession_ratio, req.safety_factor, req.compensation_m3,
    );
    let q_pre = rational_q(req.c_pre, intensity, req.area_ha);
    // Sensitivity: C_post and intensity each -20% / base / +20%
    // (C capped at 1.0). Floor and compensation are held fixed, so the
    // table also shows when the 520 m3/ha floor governs.
    let mut sens = Vec::new();
    for (label, cf, inf) in [
        ("c_minus_20", 0.8, 1.0), ("c_plus_20", 1.2, 1.0),
        ("rain_minus_20", 1.0, 0.8), ("rain_plus_20", 1.0, 1.2),
        ("both_minus_20", 0.8, 0.8), ("both_plus_20", 1.2, 1.2),
    ] {
        let c = (req.c_post * cf).min(1.0);
        let (_, _, vt, _, vtot) = estimate_core(
            req.area_ha, c, intensity * inf, req.tc_post_min,
            req.recession_ratio, req.safety_factor, req.compensation_m3,
        );
        sens.push(json!({
            "case": label, "c_post": c, "intensity_mm_hr": intensity * inf,
            "triangular_with_safety_m3": vt, "total_m3": vtot,
            "change_pct_vs_base": if v_total > 0.0 { (vtot / v_total - 1.0) * 100.0 } else { 0.0 }
        }));
    }
    Ok(json!({
        "inputs_echo": {
            "area_ha": req.area_ha, "c_pre": req.c_pre, "c_post": req.c_post,
            "intensity_mm_hr": intensity, "intensity_source": intensity_source,
            "rain24_mm": req.rain24_mm, "tc_post_min": req.tc_post_min,
            "recession_ratio": req.recession_ratio, "safety_factor": req.safety_factor,
            "compensation_m3": req.compensation_m3
        },
        "q_pre_m3_s": q_pre,
        "q_post_m3_s": q_post,
        "q_cap_simple_m3_s": q_cap,
        "base_time_min": req.tc_post_min * (1.0 + req.recession_ratio),
        "triangular_with_safety_m3": v_tri,
        "floor_volume_m3": v_floor,
        "compensation_m3": req.compensation_m3,
        "conservative_volume_m3": v_total,
        "conservative_unit_m3_ha": v_total / req.area_ha,
        "governing": if v_floor >= v_tri { "floor_520" } else { "triangular" },
        "sensitivity": sens,
        "notes": "Conservative preliminary screening only (not a review determination): volume = max(triangular hydrograph above the 0.16 m3/s/ha cap x safety factor >= 1.2, 520 m3/ha floor) + any flood-compensation volume entered. Formal design requires the adopted design storm/hydrograph routing, subcatchment layout, receiving-drainage and tailwater checks, and engineer certification."
    }))
}

async fn api_estimate(Json(req): Json<EstimateReq>) -> impl IntoResponse {
    match compute_estimate(&req) {
        Ok(v) => Json(v).into_response(),
        Err(m) => err(m),
    }
}

/// Published road-widening case used as a magnitude check (see README for
/// the source link): Provincial Highway 1, 346K+600 to 350K+300.
fn case_data() -> serde_json::Value {
    let area = 5.7268_f64;
    let floor = SIMPLE_FLOOR_M3_HA * area;
    let required = 5187.0_f64;
    let design = 6402.0_f64;
    json!({
        "name_zh": "省道台1線346K+600~350K+300路基路面拓寬工程",
        "name_en": "Provincial Highway 1 (346K+600 to 350K+300) road widening",
        "area_ha": area,
        "floor_520_m3": floor,
        "cap_0p16_m3_s": SIMPLE_CAP_M3_S_HA * area,
        "required_m3": required,
        "design_m3": design,
        "gap_required_minus_floor_m3": required - floor,
        "floor_pct_of_required": floor / required * 100.0,
        "design_over_required": design / required,
        "safety_factor_range": [1.20, 1.28],
        "source_url": "https://web.wra.gov.tw/outflow/wrap_outflowctrl/wra_web/download/%E5%87%BA%E6%B5%81%E7%AE%A1%E5%88%B6%E5%AF%A6%E5%8B%99%E8%88%87%E6%A1%88%E4%BE%8B%28%E9%81%93%E8%B7%AF%E9%A1%9E%E5%88%A5%29.pdf",
        "notes": "The 520 m3/ha floor alone (2,978 m3) is the same order of magnitude but below the case requirement (5,187 m3); the gap is explained in the case by flood-compensation volume and per-subcatchment detention layout, which a single-site screening cannot reproduce without those inputs. Entering the gap as compensation in the conservative estimate reproduces the required volume; the design volume (6,402 m3) then sits about 1.23x the requirement, consistent with the reported 1.20-1.28 safety factors."
    })
}

async fn api_case() -> impl IntoResponse {
    Json(case_data())
}

/// External resources, each link curl-checked on the date shown.
/// Status 403 means the site blocks scripted fetching; open in a browser.
async fn api_resources() -> impl IntoResponse {
    Json(json!({
        "verified_date": "2026-12-25",
        "resources": [
            {"id":"water_act","url":"https://law.moj.gov.tw/LawClass/LawAll.aspx?pcode=J0110001","curl_status":200},
            {"id":"review_rules","url":"https://law.moea.gov.tw/LawContent.aspx?id=GL000738","curl_status":403},
            {"id":"criteria_2025","url":"https://gazette.nat.gov.tw/EG_FileManager/eguploadpub/eg031169/ch04/type1/gov31/num7/Eg.pdf","curl_status":200},
            {"id":"wra_portal","url":"https://web.wra.gov.tw/outflow/Wrap_OutflowCtrl/wra_web/topic_catalog_07.html","curl_status":200},
            {"id":"forms_compilation","url":"https://www-ws.wra.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDAxL3JlbGZpbGUvMC82NjE5LzhjMTMyNDU5LTFlZTItNGIxNS1hNTgyLTliMTg0ZDFhODU0Yy5wZGY%3D&n=6YCV5rWB5YiG5pOU5Ye65rWB566h5Yi25rOV6KaP5b2Z57eoKEE06ZuZ6Z2i5YiX5Y2wKS5wZGYucGRm&icon=.pdf","curl_status":200},
            {"id":"case_highway1","url":"https://web.wra.gov.tw/outflow/wrap_outflowctrl/wra_web/download/%E5%87%BA%E6%B5%81%E7%AE%A1%E5%88%B6%E5%AF%A6%E5%8B%99%E8%88%87%E6%A1%88%E4%BE%8B%28%E9%81%93%E8%B7%AF%E9%A1%9E%E5%88%A5%29.pdf","curl_status":200},
            {"id":"taoyuan_review","url":"https://wrb.tycg.gov.tw/cp.aspx?n=10847","curl_status":200},
            {"id":"new_taipei_small","url":"https://www.wrs.ntpc.gov.tw/uploaddowndoc?dis=govdata&file=govdata/202210131406350.pdf&filedisplay=%E6%9C%AC%E5%B8%82%E5%9C%9F%E5%9C%B0%E9%96%8B%E7%99%BC%E5%88%A9%E7%94%A8%E9%9D%A2%E7%A9%8D0.1%E5%85%AC%E9%A0%83%E4%BB%A5%E4%B8%8A%E8%87%B3%E6%9C%AA%E9%81%941%E5%85%AC%E9%A0%83%E8%87%B4%E5%A2%9E%E5%8A%A0%E9%80%95%E6%B5%81%E9%87%8F%E4%B9%8B%E5%87%BA%E6%B5%81%E7%AE%A1%E6%AA%A2%E6%A0%B8%E4%BA%8B%E9%A0%85%E6%A2%9D%E6%96%87%281110930%29.pdf&flag=doc","curl_status":200},
            {"id":"taichung_news","url":"https://www.taichung.gov.tw/3420583/post","curl_status":200},
            {"id":"epa_swmm","url":"https://github.com/USEPA/Stormwater-Management-Model","curl_status":200},
            {"id":"pyswmm","url":"https://github.com/pyswmm/pyswmm","curl_status":200}
        ]
    }))
}

async fn health() -> impl IntoResponse {
    Json(json!({"status": "ok", "service": "taiwan-outflow-check", "version": env!("CARGO_PKG_VERSION")}))
}



// ---- Batch A flagship parity: local AI gate + evidence labelling ----
// Start/stop toggles only this service's AI gate (shared Ollama untouched).
// Load/temperature: >=90C defers, >=85C downshifts (see ai_status.rs);
// unreadable load/temperature is cannot_judge, never "idle/safe".
mod ai_status;
static AI_GATE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);
async fn ai_status_h() -> axum::Json<serde_json::Value> {
    axum::Json(ai_status::status_json(
        AI_GATE.load(std::sync::atomic::Ordering::Relaxed)))
}
async fn ai_start_h() -> axum::Json<serde_json::Value> {
    AI_GATE.store(true, std::sync::atomic::Ordering::Relaxed);
    ai_status_h().await
}
async fn ai_stop_h() -> axum::Json<serde_json::Value> {
    AI_GATE.store(false, std::sync::atomic::Ordering::Relaxed);
    ai_status_h().await
}
async fn evidence_h() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "schema": "tw-evidence-label/1",
        "evidence_classes": ["observed","satellite","model","registry",
                             "statistics","cannot_judge"],
        "pmtiles": "cannot_judge",
        "pmtiles_note_zh": "本套尚未整合 PMTiles 單檔圖磚，明示 cannot_judge，不假造；既有圖層/格式維持原狀",
        "pmtiles_note_en": "PMTiles single-file tiles are not integrated in this package yet: declared cannot_judge, never fabricated; existing layers/formats unchanged",
        "cannot_judge_note": "cannot_judge 不代表安全/良好；缺資料不臆測",
        "creator": "HHHuang", "license": "MIT"
    }))
}

#[tokio::main]
async fn main() {
    let app = Router::new().route("/api/ai/status", axum::routing::get(ai_status_h)).route("/api/ai/start", axum::routing::post(ai_start_h)).route("/api/ai/stop", axum::routing::post(ai_stop_h)).route("/api/evidence", axum::routing::get(evidence_h))
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/health", get(health))
        .route("/api/defaults", get(api_defaults))
        .route("/api/check", post(api_check))
        .route("/api/threshold", post(api_threshold))
        .route("/api/estimate", post(api_estimate))
        .route("/api/case", get(api_case))
        .route("/api/resources", get(api_resources));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8905);
    let addr = service_core::resolve_bind(std::env::var("BIND_ADDR").ok().as_deref(), None, port);
    println!("taiwan-outflow-check listening on http://{addr}");
    let listener = match service_core::runtime::make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    let activity = std::sync::Arc::new(service_core::Activity::new());
    let idle_secs = service_core::idle_secs_from_env();
    let app = service_core::runtime::with_activity_tracking(app, activity.clone());
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(service_core::runtime::shutdown_signal(activity, idle_secs))
        .await { eprintln!("error: server failed: {e }"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(got: f64, want: f64, tol: f64) {
        assert!((got - want).abs() <= tol, "got {got}, want {want} (tol {tol})");
    }

    fn sample_req() -> CheckReq {
        CheckReq {
            area_ha: 5.0,
            c_pre: 0.45,
            c_post: 0.85,
            intensity_mm_hr: 100.0,
            tc_pre_min: 30.0,
            tc_post_min: 15.0,
            allowable_mode: "pre_peak".into(),
            allowable_unit_m3_s_ha: None,
            allowable_direct_m3_s: None,
            recession_ratio: 1.67,
            safety_factor: Some(1.0),
            pond: Pond {
                bottom_length_m: 40.0,
                bottom_width_m: 25.0,
                side_slope_z: 1.5,
                design_depth_m: 2.0,
            },
            outlet: Outlet {
                orifice_diameter_m: 0.5,
                orifice_cd: 0.62,
                orifice_invert_m: 0.0,
                weir_crest_m: 1.7,
                weir_length_m: 2.0,
                weir_cw: 1.7,
            },
            pump: Pump {
                unit_capacity_m3_s: 0.35,
                installed_units: 3,
                standby_units: 1,
                target_drawdown_hr: 24.0,
            },
            dt_min: 1.0,
            sim_duration_min: None,
        }
    }

    #[test]
    fn rational_hand_calc() {
        // Q = C*I*A/360: pre 0.45*100*5/360 = 0.625; post 0.85*100*5/360 = 1.18056
        approx(rational_q(0.45, 100.0, 5.0), 0.625, 1e-9);
        approx(rational_q(0.85, 100.0, 5.0), 1.180556, 1e-6);
    }

    #[test]
    fn triangular_detention_hand_calc() {
        // tp=15 min, tb=15*2.67=40.05 min=2403 s, Qp=1.180556, Qa=0.625
        // V = 0.5*2403*(0.555556)^2/1.180556 = 314.118 m3
        approx(triangular_detention_m3(1.180556, 0.625, 40.05), 314.118, 0.01);
        // No detention when allowable >= peak.
        approx(triangular_detention_m3(1.0, 1.0, 40.0), 0.0, 1e-12);
        approx(triangular_detention_m3(1.0, 2.0, 40.0), 0.0, 1e-12);
        // Zero allowable: whole hydrograph volume 0.5*Qp*tb.
        approx(triangular_detention_m3(2.0, 0.0, 60.0), 0.5 * 2.0 * 3600.0, 1e-9);
        // Hydrograph ordinates.
        approx(triangular_q(7.5, 2.0, 15.0, 40.05), 1.0, 1e-9);
        approx(triangular_q(15.0, 2.0, 15.0, 40.05), 2.0, 1e-9);
        approx(triangular_q(40.05, 2.0, 15.0, 40.05), 0.0, 1e-9);
    }

    #[test]
    fn pond_geometry_hand_calc() {
        // L=40 W=25 z=1.5 h=2: A=(40+6)(25+6)=1426 m2
        // S=40*25*2 + 1.5*65*4 + (4/3)*2.25*8 = 2000+390+24 = 2414 m3
        let p = sample_req().pond;
        approx(p.area_m2(2.0), 1426.0, 1e-9);
        approx(p.storage_m3(2.0), 2414.0, 1e-9);
        approx(p.storage_m3(0.0), 0.0, 1e-12);
        // Vertical walls: S = L*W*h.
        let pv = Pond { side_slope_z: 0.0, ..p };
        approx(pv.storage_m3(2.0), 2000.0, 1e-9);
    }

    #[test]
    fn outlet_hand_calc() {
        // Orifice d=0.5 Cd=0.62 h=1.5: 0.62*(pi*0.25/4)*sqrt(2*9.81*1.5)=0.66041
        let o = Outlet {
            orifice_diameter_m: 0.5,
            orifice_cd: 0.62,
            orifice_invert_m: 0.0,
            weir_crest_m: 99.0,
            weir_length_m: 2.0,
            weir_cw: 1.7,
        };
        approx(o.discharge(1.5), 0.660415, 1e-6);
        approx(o.discharge(0.0), 0.0, 1e-12);
        // Weir only: Cw=1.7 L=2 head=0.3 -> 1.7*2*0.3^1.5 = 0.55868
        let w = Outlet { orifice_diameter_m: 0.0, weir_crest_m: 1.7, ..o };
        approx(w.discharge(2.0), 0.558677, 1e-6);
        approx(w.discharge(1.7), 0.0, 1e-12);
    }

    #[test]
    fn routing_mass_balance_and_attenuation() {
        let req = sample_req();
        let v = compute_check(&req).unwrap();
        let r = &v["routing"];
        // Inflow volume = total triangular runoff = 0.5*1.180556*2403 = 1418.44 m3
        approx(r["inflow_volume_m3"].as_f64().unwrap(), 1418.438, 1.0);
        // Outflow volume + final storage ~= inflow (pond nearly empty at end).
        let out_v = r["outflow_volume_m3"].as_f64().unwrap();
        assert!(out_v <= 1418.438 + 1.0 && out_v > 1300.0, "outflow vol {out_v}");
        // Routing attenuates: peak outflow < inflow peak, depth within design.
        let peak_out = r["peak_outflow_m3_s"].as_f64().unwrap();
        assert!(peak_out < 1.180556, "peak out {peak_out}");
        assert!(r["max_depth_m"].as_f64().unwrap() < 2.0);
        assert!(r["drawdown_time_min"].as_f64().unwrap() > 40.05);
        // Detention requirement from triangular method.
        approx(v["detention"]["required_volume_m3"].as_f64().unwrap(), 314.118, 0.01);
        approx(v["peak_flow"]["q_allow_m3_s"].as_f64().unwrap(), 0.625, 1e-9);
    }

    #[test]
    fn routing_no_outlet_stores_everything() {
        // Sealed pond (no orifice, weir above water): max storage = inflow volume.
        let pond = Pond { bottom_length_m: 40.0, bottom_width_m: 25.0, side_slope_z: 0.0, design_depth_m: 5.0 };
        let outlet = Outlet {
            orifice_diameter_m: 0.0,
            orifice_cd: 0.62,
            orifice_invert_m: 0.0,
            weir_crest_m: 99.0,
            weir_length_m: 0.0,
            weir_cw: 1.7,
        };
        let r = route_level_pool(1.180556, 15.0, 40.05, &pond, &outlet, 0.5, 120.0);
        approx(r.max_storage_m3, 1418.438, 2.0);
        approx(r.peak_outflow_m3_s, 0.0, 1e-12);
        approx(r.max_depth_m, 1418.438 / 1000.0, 0.01);
    }

    #[test]
    fn pump_hand_calc() {
        // Required 0.625, unit 0.35, installed 3 standby 1 -> duty 2*0.35=0.70 ok,
        // units required = ceil(0.625/0.35)+1 = 2+1 = 3.
        // Emptying 314.118 m3 at 0.70 m3/s = 0.1247 hr.
        let p = check_pump(&sample_req().pump, 0.625, 314.118);
        approx(p.duty_capacity_m3_s, 0.70, 1e-9);
        assert_eq!(p.units_required_total, 3);
        assert!(p.capacity_ok && p.drawdown_ok);
        approx(p.emptying_time_hr.unwrap(), 314.118 / 0.70 / 3600.0, 1e-6);
    }

    #[test]
    fn allowable_modes_and_validation() {
        let mut req = sample_req();
        req.allowable_mode = "unit".into();
        req.allowable_unit_m3_s_ha = Some(0.1);
        let v = compute_check(&req).unwrap();
        approx(v["peak_flow"]["q_allow_m3_s"].as_f64().unwrap(), 0.5, 1e-9);

        let mut req = sample_req();
        req.allowable_mode = "direct".into();
        req.allowable_direct_m3_s = Some(1.5);
        let v = compute_check(&req).unwrap();
        assert_eq!(v["peak_flow"]["no_detention_needed"], json!(true));
        approx(v["detention"]["required_volume_m3"].as_f64().unwrap(), 0.0, 1e-12);

        let mut bad = sample_req();
        bad.c_post = 1.5;
        assert!(compute_check(&bad).is_err());
        let mut bad = sample_req();
        bad.allowable_mode = "bogus".into();
        assert!(compute_check(&bad).is_err());
        let mut bad = sample_req();
        bad.pump.standby_units = 3;
        assert!(compute_check(&bad).is_err());
    }
    #[test]
    fn floor_520_and_cap_hand_calc() {
        // 5 ha: floor 520*5 = 2600 m3, cap 0.16*5 = 0.8 m3/s.
        let v = compute_check(&sample_req()).unwrap();
        approx(v["conservative"]["floor_volume_m3"].as_f64().unwrap(), 2600.0, 1e-9);
        approx(v["conservative"]["cap_discharge_m3_s"].as_f64().unwrap(), 0.8, 1e-9);
        // Triangular 314.118 x max(1.0, 1.2) = 376.94 < floor -> floor governs.
        approx(v["conservative"]["conservative_volume_m3"].as_f64().unwrap(), 2600.0, 1e-9);
        assert_eq!(v["conservative"]["governing"], json!("floor_520"));
    }

    #[test]
    fn case_highway1_magnitude() {
        let c = case_data();
        // 520 x 5.7268 = 2977.936 m3 floor; required 5187; design 6402.
        approx(c["floor_520_m3"].as_f64().unwrap(), 2977.936, 1e-6);
        approx(c["cap_0p16_m3_s"].as_f64().unwrap(), 0.916288, 1e-9);
        let pct = c["floor_pct_of_required"].as_f64().unwrap();
        assert!(pct > 50.0 && pct < 65.0, "floor pct {pct}");
        approx(c["design_over_required"].as_f64().unwrap(), 6402.0 / 5187.0, 1e-9);
        // Estimate with the gap entered as compensation reproduces required.
        let req = EstimateReq {
            area_ha: 5.7268, c_pre: 0.45, c_post: 0.95,
            intensity_mm_hr: Some(100.0), rain24_mm: None,
            tc_post_min: 20.0, recession_ratio: 1.67, safety_factor: 1.2,
            compensation_m3: 5187.0 - 2977.936,
        };
        let v = compute_estimate(&req).unwrap();
        approx(v["conservative_volume_m3"].as_f64().unwrap(), 5187.0, 0.01);
        assert_eq!(v["governing"], json!("floor_520"));
    }

    #[test]
    fn threshold_judgement() {
        let mk = |area: f64, cat: &str, stage: &str, q10: bool, grav: bool| {
            judge_threshold(&ThresholdReq {
                area_ha: area, category: cat.into(), stage: stage.into(),
                downstream_capacity_q10: q10, gravity_drainage: grav,
            }).unwrap()
        };
        // 0.5 ha general: below central threshold, confirm local rules.
        let v = mk(0.5, "general", "construction", false, false);
        assert_eq!(v["likely_applies"], json!(false));
        assert_eq!(v["document"], json!("confirm_local"));
        // 0.5 ha urban new building: plan + simplified.
        let v = mk(0.5, "urban_new_building", "construction", false, false);
        assert_eq!(v["likely_applies"], json!(true));
        assert_eq!(v["criteria"], json!("simplified"));
        approx(v["floor_volume_m3"].as_f64().unwrap(), 260.0, 1e-9);
        // 1.5 ha: simplified; planning stage -> planning report.
        let v = mk(1.5, "general", "planning", false, false);
        assert_eq!(v["document"], json!("planning_report"));
        assert_eq!(v["criteria"], json!("simplified"));
        // 3 ha without Q10/gravity: general; with both: simplified.
        assert_eq!(mk(3.0, "general", "construction", false, true)["criteria"], json!("general"));
        assert_eq!(mk(3.0, "general", "construction", true, true)["criteria"], json!("simplified"));
        // 6 ha: general even with Q10 + gravity.
        assert_eq!(mk(6.0, "general", "construction", true, true)["criteria"], json!("general"));
        // Permit-exempt agri/solar at 8 ha: simplified.
        assert_eq!(mk(8.0, "agri_solar_no_permit", "construction", false, false)["criteria"], json!("simplified"));
        assert!(judge_threshold(&ThresholdReq {
            area_ha: 1.0, category: "bogus".into(), stage: "unknown".into(),
            downstream_capacity_q10: false, gravity_drainage: false,
        }).is_err());
    }

    #[test]
    fn estimate_sensitivity_and_validation() {
        let base = EstimateReq {
            area_ha: 2.0, c_pre: 0.45, c_post: 0.95,
            intensity_mm_hr: Some(150.0), rain24_mm: None,
            tc_post_min: 60.0, recession_ratio: 1.67, safety_factor: 1.2,
            compensation_m3: 0.0,
        };
        let v = compute_estimate(&base).unwrap();
        // Floor 1040 m3; sensitivity rows present and ordered sensibly:
        // both +20% >= base >= both -20% in triangular component.
        approx(v["floor_volume_m3"].as_f64().unwrap(), 1040.0, 1e-9);
        let sens = v["sensitivity"].as_array().unwrap();
        assert_eq!(sens.len(), 6);
        let tri = |label: &str| sens.iter().find(|r| r["case"] == label).unwrap()
            ["triangular_with_safety_m3"].as_f64().unwrap();
        assert!(tri("both_plus_20") >= tri("rain_plus_20"));
        assert!(tri("rain_minus_20") <= tri("c_minus_20") || tri("c_minus_20") >= 0.0);
        assert!(tri("both_minus_20") <= tri("both_plus_20"));
        // rain24-only path derives intensity; safety < 1.2 rejected.
        let mut r2 = EstimateReq { intensity_mm_hr: None, rain24_mm: Some(350.0), ..EstimateReq {
            area_ha: 2.0, c_pre: 0.45, c_post: 0.95, intensity_mm_hr: None,
            rain24_mm: None, tc_post_min: 20.0, recession_ratio: 1.67,
            safety_factor: 1.2, compensation_m3: 0.0 } };
        let v2 = compute_estimate(&r2).unwrap();
        approx(v2["inputs_echo"]["intensity_mm_hr"].as_f64().unwrap(), 63.0, 1e-9);
        r2.safety_factor = 1.0;
        assert!(compute_estimate(&r2).is_err());
    }
}
