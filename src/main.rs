// Taiwan development outflow-control check (taiwan-outflow-check).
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
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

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
            "safety_factor": 1.0
        }
    }))
}

async fn health() -> impl IntoResponse {
    Json(json!({"status": "ok", "service": "taiwan-outflow-check", "version": env!("CARGO_PKG_VERSION")}))
}

// systemd socket activation + idle auto-exit (no extra dependencies).
static LAST_ACTIVITY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn idle_now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

async fn track_activity(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    next.run(req).await
}

fn spawn_idle_exit() {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    let timeout: u64 = std::env::var("IDLE_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    if timeout == 0 {
        return;
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(timeout.min(5).max(1)));
        let last = LAST_ACTIVITY.load(std::sync::atomic::Ordering::Relaxed);
        if idle_now_secs().saturating_sub(last) >= timeout {
            println!("idle timeout ({timeout}s) reached, exiting");
            std::process::exit(0);
        }
    });
}

async fn make_listener(addr: &str) -> std::io::Result<tokio::net::TcpListener> {
    let listen_fds: i32 = std::env::var("LISTEN_FDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if listen_fds >= 1 {
        use std::os::unix::io::FromRawFd;
        // systemd passes the listening socket as fd 3.
        let std_listener = unsafe { std::net::TcpListener::from_raw_fd(3) };
        std_listener.set_nonblocking(true)?;
        tokio::net::TcpListener::from_std(std_listener)
    } else {
        tokio::net::TcpListener::bind(addr).await
    }
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/health", get(health))
        .route("/api/defaults", get(api_defaults))
        .route("/api/check", post(api_check));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8905);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    println!("taiwan-outflow-check listening on http://{addr}");
    let listener = make_listener(&addr.to_string())
        .await
        .expect("bind 8905");
    spawn_idle_exit();
    let app = app.layer(axum::middleware::from_fn(track_activity));
    axum::serve(listener, app).await.expect("serve");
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
}
