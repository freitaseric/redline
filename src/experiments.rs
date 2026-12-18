//! RL-006 phase 1: acceptance tests (RL006-01..04, 07) and the D-05 experiments E1..E8.
//! Everything is headless and scripted by tick, so a run repeats exactly. Tolerances are
//! provisional (see the task). The experiments print their measurements (`--nocapture`); the
//! asserts only guard physical sanity and the criteria that are stated as numbers.

use crate::input::VehicleInput;
use crate::testkit::*;
use crate::track;
use crate::vehicle::{Gear, VehicleParams};
use bevy::prelude::*;
use std::time::Duration;

fn hold(speed: f32, steer: f32) -> impl Fn(&Sample) -> VehicleInput + Send + Sync + 'static {
    move |s| VehicleInput {
        throttle: if s.v_long < speed { 1.0 } else { 0.0 },
        brake: 0.0,
        steer,
    }
}

fn finite(samples: &[Sample]) -> bool {
    samples.iter().all(|s| {
        s.pos.is_finite() && s.linvel.is_finite() && s.angvel.is_finite() && s.rot.is_finite()
    })
}

fn mean(samples: &[Sample], f: impl Fn(&Sample) -> f32) -> f32 {
    samples.iter().map(f).sum::<f32>() / samples.len() as f32
}

fn window(samples: &[Sample], from: f32, to: f32) -> &[Sample] {
    &samples[secs(from) as usize..secs(to) as usize]
}

fn max_by(samples: &[Sample], f: impl Fn(&Sample) -> f32) -> f32 {
    samples.iter().map(f).fold(f32::MIN, f32::max)
}

fn deg(r: f32) -> f32 {
    r.to_degrees()
}

// ---------------------------------------------------------------- RL006-01

#[test]
fn rl006_01_rest_is_stable_on_four_wheels() {
    // 3 s to settle, then a 10 s observation window.
    let run = run(&Sim::new(), 13 * HZ, idle);
    let w = &run.samples[secs(3.0) as usize..];
    let start = w[0].pos;
    let hz = HZ as f32;
    let max_v = w
        .windows(2)
        .map(|p| (p[1].pos - p[0].pos).length() * hz)
        .fold(0.0, f32::max);
    let max_w = w
        .windows(2)
        .map(|p| p[1].rot.angle_between(p[0].rot) * hz)
        .fold(0.0, f32::max);
    let drift = w
        .iter()
        .map(|s| (s.pos - start).length())
        .fold(0.0, f32::max);
    let reported_h = max_by(w, |s| s.v_h);
    let reported_v = max_by(w, |s| s.linvel.length());
    let settled = at(&run.samples, 3.0).pos.y;
    let last = w.last().unwrap();
    println!(
        "RL006-01 rest: pose-derived |v| {max_v:.2e} m/s, |w| {max_w:.2e} rad/s, drift {drift:.2e} m; \
         reported horizontal |v| {reported_h:.2e}, full |v| {reported_v:.3} (vertical offset); \
         height {:.4} m (t=3 s {settled:.4}); v_long {:.4}",
        last.pos.y, last.v_long
    );
    // Four wheels in contact on every tick from the touch-down of the spawn drop on, through the settling.
    let first_full = run
        .samples
        .iter()
        .position(|s| s.contacts == 4)
        .expect("never 4 contacts");
    println!("RL006-01 rest: first tick with 4 contacts: {first_full}");
    // The chassis spawns 14 cm above its rest height and falls for a few ticks first.
    assert!(
        first_full <= 8,
        "spawn took {first_full} ticks to touch down"
    );
    assert!(run.samples[first_full..].iter().all(|s| s.contacts == 4));
    assert!(w.iter().all(|s| s.contacts == 4));
    assert!(max_v < 0.01 && max_w < 0.01 && drift < 0.01);
    assert!((last.pos.y - settled).abs() < 0.02);
    assert!(finite(&run.samples));
    assert!(
        last.pos.y > 0.35 + 0.1,
        "supported by the suspension, not the chassis box"
    );
}

// ---------------------------------------------------------------- RL006-02

#[test]
fn rl006_02_acceleration_is_monotonic_on_the_straight() {
    let run = run(&Sim::new(), 14 * HZ, |s| VehicleInput {
        throttle: if s.tick > 128 { 1.0 } else { 0.0 },
        ..default()
    });
    let p = VehicleParams::prototype();
    // The 100 m straight ends before 95% of v_max: check up to the 100 m mark.
    let upto: Vec<_> = run
        .samples
        .iter()
        .filter(|s| s.tick > 128 && s.pos.x < 100.0)
        .collect();
    // Every tick, not a sample of them: v_long may not fall from one tick
    // to the next (the spec's 0.05 m/s allowance covers the whole run, this is stricter).
    let worst_drop = upto
        .windows(2)
        .map(|p| p[0].v_long - p[1].v_long)
        .fold(f32::MIN, f32::max);
    println!("RL006-02 accel: worst per-tick drop of v_long {worst_drop:.4} m/s");
    assert!(
        worst_drop <= 0.01,
        "v_long fell {worst_drop} m/s in one tick"
    );
    let top = upto.last().unwrap();
    println!(
        "RL006-02 accel: {:.2} m/s at {:.1} m after {:.2} s of throttle ({:.0}% of v_max {}); 0-10 m/s in {:.2} s",
        top.v_long,
        top.pos.x,
        (top.tick - 128) as f32 / HZ as f32,
        top.v_long / p.engine.v_max * 100.0,
        p.engine.v_max,
        upto.iter()
            .find(|s| s.v_long >= 10.0)
            .map_or(f32::NAN, |s| (s.tick - 128) as f32 / HZ as f32)
    );
    assert!(finite(&run.samples));
}

/// Scenario A: S held until the car is below 1.0 m/s (above the reverse thresholds), then released.
fn brake_then_release(s: &Sample) -> VehicleInput {
    VehicleInput {
        brake: if s.tick == 0 || s.v_long > 1.0 {
            1.0
        } else {
            0.0
        },
        ..default()
    }
}

#[test]
fn rl006_02_scenario_a_braking_does_not_reverse() {
    for speed in [10.0, 15.0, 20.0] {
        let run = run(&Sim::new().at_speed(speed), 12 * HZ, brake_then_release);
        let s = &run.samples;
        let released = s.iter().position(|x| x.v_long <= 1.0).unwrap();
        let braking = &s[..released];
        let min_v = s.iter().map(|x| x.v_long).fold(f32::MAX, f32::min);
        // Per tick: a residual motor would show as a rise here (a tick of braking removes ~0.13 m/s).
        let worst_rise = braking
            .windows(2)
            .map(|p| p[1].v_long - p[0].v_long)
            .fold(f32::MIN, f32::max);
        println!(
            "RL006-02 A: worst per-tick rise of v_long while braking from {speed}: {worst_rise:.5} m/s"
        );
        let nonincreasing = worst_rise <= 0.001;
        let distance = s[released].pos.x - 0.0;
        println!(
            "RL006-02 A: from {speed} m/s, released at 1.0 m/s after {:.2} s and {distance:.1} m (mean decel {:.2} m/s2); \
             min v_long over 12 s {min_v:.3}; max pitch {:.1} deg; gear stays {:?}",
            released as f32 / HZ as f32,
            (speed - 1.0) / (released as f32 / HZ as f32),
            deg(max_by(braking, |x| x.pitch)),
            s.last().unwrap().gear
        );
        assert!(nonincreasing, "speed grew while braking from {speed}");
        assert!(min_v >= -0.05, "min v_long {min_v}");
        assert!(s.iter().all(|x| x.gear == Gear::Forward));
        assert!(finite(s));
    }
}

#[test]
fn rl006_02_same_inputs_same_result_at_30_60_144_fps_and_repeat() {
    fn scripted(s: &Sample) -> VehicleInput {
        let t = s.tick / HZ;
        let mut input = VehicleInput::default();
        match t {
            2..=5 => input.throttle = 1.0,
            6..=8 | 10..=12 => input.brake = 1.0,
            _ => {}
        }
        if (4..=5).contains(&t) {
            input.steer = 1.0;
        }
        input
    }
    let ticks = 13 * HZ;
    let frames = [
        ("30", Duration::from_nanos(33_333_333)),
        ("60", FRAME_60),
        ("144", Duration::from_nanos(6_944_444)),
    ];
    let runs: Vec<_> = frames
        .iter()
        .map(|&(n, f)| (n, run(&Sim::new().frame(f), ticks, scripted)))
        .collect();
    let reference = runs[1].1.samples.last().unwrap().pos;
    let travelled = (reference - runs[1].1.samples[0].pos).length();
    for (name, r) in &runs {
        let diff = (r.samples.last().unwrap().pos - reference).length();
        println!(
            "RL006-02 fps {name}: max ticks/frame {}, final diff {diff:.3e} m of {travelled:.2} m",
            r.max_ticks_per_frame
        );
        assert!(diff <= 0.01 * travelled);
    }
    let again = run(&Sim::new(), ticks, scripted);
    assert_eq!(
        again.samples, runs[1].1.samples,
        "native repeat must be bit for bit"
    );
}

#[test]
fn long_frames_are_clamped_by_max_delta() {
    let mut app = run_app(&Sim::new(), idle);
    while last_tick(&app) < 3 * HZ {
        app.update();
    }
    let max_delta = app.world().resource::<Time<Virtual>>().max_delta();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_secs(2),
    ));
    let before = last_tick(&app);
    app.update();
    let ticks = last_tick(&app) - before;
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(FRAME_60));
    for _ in 0..120 {
        app.update();
    }
    let last = *samples(&app).last().unwrap();
    println!(
        "stall: max_delta {max_delta:?}, ticks in the 2 s frame {ticks}, v_h after {:.2e}",
        last.v_h
    );
    assert_eq!(max_delta, Duration::from_millis(250));
    assert_eq!(ticks, 16);
    assert!(last.v_h < 0.01 && last.contacts == 4);
}

// ---------------------------------------------------------------- RL006-03

#[test]
fn rl006_03_steering_is_symmetric_and_follows_the_speed_curve() {
    let p = VehicleParams::prototype();
    for speed in [5.0, 10.0, 15.0] {
        // Start clear of the cones and the walls: the circles reach 2R on either side.
        let sim = Sim::new().at(Vec3::new(80.0, REST_Y, 0.0), 0.0, speed);
        let left = run(&sim, 8 * HZ, hold(speed, 1.0));
        let right = run(&sim, 8 * HZ, hold(speed, -1.0));
        let (l, r) = (
            window(&left.samples, 5.0, 8.0),
            window(&right.samples, 5.0, 8.0),
        );
        let (yl, yr) = (mean(l, |s| s.yaw_rate), mean(r, |s| s.yaw_rate));
        let ratio = yl / -yr;
        let want = crate::vehicle::steer_limit(mean(l, |s| s.v_long), &p.steering);
        let got = mean(l, |s| s.steer);
        println!(
            "RL006-03 steer at {speed} m/s: yaw rate L {:.3} R {:.3} rad/s (ratio {ratio:.3}); wheel angle {:.3} vs curve {want:.3} rad; \
             roll L {:.2} deg R {:.2} deg; min contacts {}",
            yl,
            yr,
            got,
            deg(mean(l, |s| s.roll)),
            deg(mean(r, |s| s.roll)),
            left.samples
                .iter()
                .skip(64)
                .map(|s| s.contacts)
                .min()
                .unwrap()
        );
        assert!(
            (0.95..=1.05).contains(&ratio),
            "asymmetric steering at {speed}: {ratio}"
        );
        assert!(
            (got - want).abs() <= 0.05 * want,
            "wheel angle {got} vs curve {want}"
        );
        assert!(finite(&left.samples) && finite(&right.samples));
        assert!(
            yl > 0.0 && yr < 0.0,
            "left must yaw positive and right negative"
        );
    }
}

// ---------------------------------------------------------------- RL006-04 (scenario B)

#[test]
fn rl006_04_scenario_b_s_held_through_the_stop_engages_reverse() {
    let p = VehicleParams::prototype();
    let run = run(&Sim::new().at_speed(10.0), 14 * HZ, |_| VehicleInput {
        brake: 1.0,
        ..default()
    });
    let s = &run.samples;
    let engage = s
        .iter()
        .position(|x| x.gear == Gear::Reverse)
        .expect("reverse never engaged");
    let before = &s[..engage];
    let crossing = s
        .iter()
        .position(|x| x.v_long < 0.0)
        .expect("never went backwards");
    let after_3s = s[(engage + secs(3.0) as usize).min(s.len() - 1)];
    println!(
        "RL006-04 B: reverse engaged at {:.2} s with v_long {:.3} m/s (< {}); v_long first negative at {:.2} s; \
         v_long {:.2} m/s 3 s after engage; braking never applied motor: {}",
        engage as f32 / HZ as f32,
        s[engage].v_long,
        p.gearbox.reverse_engage_speed,
        crossing as f32 / HZ as f32,
        after_3s.v_long,
        s.iter()
            .all(|x| x.engine.iter().all(|e| *e == 0.0) || x.brake.iter().all(|b| *b == 0.0))
    );
    assert!(s[engage].v_long < p.gearbox.reverse_engage_speed);
    assert!(
        before
            .iter()
            .all(|x| x.v_long > -0.05 && x.gear == Gear::Forward)
    );
    assert!(
        crossing >= engage,
        "v_long crossed zero before the gear changed"
    );
    assert!(
        after_3s.v_long <= -3.0,
        "reverse too slow: {}",
        after_3s.v_long
    );
    // I1 in the full simulation: engine and brake never on the same wheel.
    assert!(
        s.iter()
            .all(|x| (0..4).all(|w| x.engine[w] == 0.0 || x.brake[w] == 0.0))
    );
    assert!(finite(s));
}

#[test]
fn rl006_04_scenario_b_mirror_w_held_through_the_stop_engages_forward() {
    // S for 4 s (reverse), then W held: brake, engage Forward below the threshold, drive forward.
    let run = run(&Sim::new(), 14 * HZ, |s| {
        if s.tick < 4 * HZ {
            VehicleInput {
                brake: 1.0,
                ..default()
            }
        } else {
            VehicleInput {
                throttle: 1.0,
                ..default()
            }
        }
    });
    let s = &run.samples;
    let turn = secs(4.0) as usize;
    let back = s[turn].v_long;
    let engage = s[turn..]
        .iter()
        .position(|x| x.gear == Gear::Forward)
        .expect("forward never engaged")
        + turn;
    let crossing = s[turn..].iter().position(|x| x.v_long > 0.0).unwrap() + turn;
    println!(
        "RL006-04 B mirror: v_long {back:.2} m/s at the switch; forward engaged after {:.2} s at v_long {:.3}; first positive after {:.2} s; end {:.2} m/s",
        (engage - turn) as f32 / HZ as f32,
        s[engage].v_long,
        (crossing - turn) as f32 / HZ as f32,
        s.last().unwrap().v_long
    );
    assert!(back < -3.0);
    assert!(s[engage].v_long > -0.5);
    assert!(crossing >= engage);
    assert!(s.last().unwrap().v_long > 3.0);
    assert!(
        s[turn..engage]
            .iter()
            .all(|x| x.gear == Gear::Reverse && x.engine.iter().all(|e| *e == 0.0))
    );
}

// ---------------------------------------------------------------- RL006-07

fn corners(s: &Sample, half: Vec3) -> impl Iterator<Item = Vec3> + '_ {
    (0..8).map(move |i| {
        let sign = |b: u32| if i & b != 0 { 1.0 } else { -1.0 };
        s.pos + s.rot * Vec3::new(sign(1) * half.x, sign(2) * half.y, sign(4) * half.z)
    })
}

#[test]
fn rl006_07_barriers_hold_at_every_speed_and_angle() {
    let half = Vec3::from(VehicleParams::prototype().chassis.half_extents);
    let mut bad = Vec::new();
    for speed in [5.0_f32, 10.0, 15.0, 20.0] {
        for yaw_deg in [0.0_f32, 45.0, -45.0] {
            let sim = Sim::new().at(Vec3::new(95.0, REST_Y, 0.0), yaw_deg.to_radians(), speed);
            let run = run(&sim, 10 * HZ, idle);
            let max_x = run
                .samples
                .iter()
                .flat_map(|s| corners(s, half))
                .map(|c| c.x)
                .fold(f32::MIN, f32::max);
            let pen = max_x - track::X_MAX;
            println!(
                "RL006-07 barrier: {speed} m/s at {yaw_deg} deg: deepest corner {pen:+.3} m past the face, v_h at the end {:.2}",
                run.samples.last().unwrap().v_h
            );
            assert!(max_x > track::X_MAX - 1.0, "never reached the barrier");
            assert!(finite(&run.samples));
            if pen > 0.05 {
                bad.push((speed, yaw_deg, pen));
            }
        }
    }
    assert!(bad.is_empty(), "penetration over 5 cm: {bad:?}");
}

#[test]
fn rl006_07_barriers_hold_on_the_other_three_sides() {
    let half = Vec3::from(VehicleParams::prototype().chassis.half_extents);
    // -X face, heading -X; and +Z and -Z faces.
    for (pos, yaw, face) in [
        (Vec3::new(-5.0, REST_Y, 0.0), 180.0_f32, 0),
        (Vec3::new(20.0, REST_Y, 25.0), -90.0, 1),
        (Vec3::new(20.0, REST_Y, -25.0), 90.0, 2),
    ] {
        let run = run(&Sim::new().at(pos, yaw.to_radians(), 15.0), 8 * HZ, idle);
        let pen = run
            .samples
            .iter()
            .flat_map(|s| corners(s, half))
            .map(|c| match face {
                0 => track::X_MIN - c.x,
                1 => c.z - track::Z_MAX,
                _ => -track::Z_MAX - c.z,
            })
            .fold(f32::MIN, f32::max);
        println!("RL006-07 barrier face {face}: deepest corner {pen:+.3} m");
        assert!(pen <= 0.05 && finite(&run.samples));
    }
}

#[test]
fn rl006_07_step_and_ramp_hump_without_flipping_or_shaking() {
    for (name, start_x, end_x) in [
        ("step 0.1 m", 18.0_f32, 45.0_f32),
        ("ramp 8 deg", 50.0, 90.0),
    ] {
        let sim = Sim::new().at(Vec3::new(start_x, REST_Y, track::RAMP_LANE_Z), 0.0, 5.0);
        let run = run(&sim, 12 * HZ, hold(5.0, 0.0));
        let s = &run.samples;
        let tail = &s[s.len() - secs(1.0) as usize..];
        let min_up = s
            .iter()
            .map(|x| (x.rot * Vec3::Y).y)
            .fold(f32::MAX, f32::min);
        println!(
            "RL006-07 {name}: x {:.1} -> {:.1}; max |roll| {:.2} deg, max pitch {:.2} deg, min up.y {min_up:.3}, min contacts {}, \
             after: contacts {}, |yaw rate| max {:.3}, height {:.3}",
            s[0].pos.x,
            s.last().unwrap().pos.x,
            deg(max_by(s, |x| x.roll.abs())),
            deg(max_by(s, |x| x.pitch.abs())),
            s.iter().map(|x| x.contacts).min().unwrap(),
            tail.last().unwrap().contacts,
            max_by(tail, |x| x.yaw_rate.abs()),
            tail.last().unwrap().pos.y
        );
        assert!(s.last().unwrap().pos.x > end_x, "{name}: did not cross");
        assert!(min_up > 0.7, "{name}: nearly flipped");
        assert!(tail.iter().all(|x| x.contacts == 4) && max_by(tail, |x| x.yaw_rate.abs()) < 0.05);
        assert!((tail.last().unwrap().pos.y - REST_Y).abs() < 0.05);
        assert!(finite(s));
    }
}

// ---------------------------------------------------------------- D-05 experiments E1..E8
// Measurements only; asserts guard sanity (finite, still upright). Run with `--nocapture`.

const FREE: Vec3 = Vec3::new(80.0, REST_Y, 0.0);

/// Left circle from the top of its ring: starts at z = 25 so the ring (R up to ~32 m) stays between
/// the barriers, and 5 s is less than a half turn at 15 m/s so it never reaches the cones.
fn skidpad(speed: f32, steer: f32, params: impl FnOnce(&mut VehicleParams)) -> Vec<Sample> {
    let sim = Sim::new()
        .at(Vec3::new(80.0, REST_Y, 25.0), 0.0, speed)
        .params(params);
    run(&sim, 5 * HZ, hold(speed, steer)).samples
}

fn skid_report(tag: &str, s: &[Sample]) {
    let w = window(s, 3.0, 5.0);
    let (lat, lon) = (
        mean(w, |x| x.load_transfer().0),
        mean(w, |x| x.load_transfer().1),
    );
    println!(
        "{tag}: v_h {:.2} m/s, yaw {:.3} rad/s, a_lat {:.2} m/s2 ({:.2} g), slip angle {:.2} deg, roll {:.2} deg, pitch {:.2} deg, \
         load shift R-L {lat:+.3} F-R {lon:+.3}, saturation FL/FR/RL/RR {:.2}/{:.2}/{:.2}/{:.2}, min contacts {}",
        mean(w, |x| x.v_h),
        mean(w, |x| x.yaw_rate),
        mean(w, |x| x.lateral_accel()),
        mean(w, |x| x.lateral_accel()) / 9.81,
        deg(mean(w, |x| x.slip_angle())),
        deg(mean(w, |x| x.roll)),
        deg(mean(w, |x| x.pitch)),
        mean(w, |x| x.saturation(0)),
        mean(w, |x| x.saturation(1)),
        mean(w, |x| x.saturation(2)),
        mean(w, |x| x.saturation(3)),
        w.iter().map(|x| x.contacts).min().unwrap()
    );
    assert!(finite(s) && max_by(s, |x| x.roll.abs()) < 0.7);
}

#[test]
fn e1_coast_down() {
    // Starts at x = -15 so the 4 s window ends before the barrier even at 30 m/s.
    let p = VehicleParams::prototype();
    for v0 in [10.0_f32, 20.0, 30.0] {
        let s = run(
            &Sim::new().at(Vec3::new(-15.0, REST_Y, 0.0), 0.0, v0),
            4 * HZ,
            idle,
        )
        .samples;
        let w = &s[HZ as usize / 4..];
        let measured =
            (w[0].v_long - w.last().unwrap().v_long) / ((w.len() - 1) as f32 / HZ as f32);
        let mid = (w[0].v_long + w.last().unwrap().v_long) / 2.0;
        let model =
            (p.brakes.rolling_resistance + p.brakes.drag_coeff * mid * mid) / p.chassis.mass;
        println!(
            "E1 coast from {v0} m/s: speed after 1/2/4 s {:.2}/{:.2}/{:.2}; mean decel {measured:.3} m/s2 vs resistance model {model:.3} at the mean speed; \
             max |pitch| {:.2} deg; x at 4 s {:.1}",
            at(&s, 1.0).v_long,
            at(&s, 2.0).v_long,
            at(&s, 4.0).v_long,
            deg(max_by(&s, |x| x.pitch.abs())),
            s.last().unwrap().pos.x
        );
        assert!(finite(&s) && s.windows(2).all(|q| q[1].v_long <= q[0].v_long + 0.01));
        assert!(
            (measured - model).abs() < 0.05 * model.max(0.2),
            "coast decel {measured} vs {model}"
        );
    }
}

#[test]
fn e2_braking_distances_and_load_shift() {
    for v0 in [10.0_f32, 15.0, 20.0] {
        let s = run(&Sim::new().at_speed(v0), 10 * HZ, |x| VehicleInput {
            brake: (x.v_long > 1.0) as u8 as f32,
            ..default()
        })
        .samples;
        let end = s.iter().position(|x| x.v_long <= 1.0).unwrap();
        let b = &s[..end];
        println!(
            "E2 brake from {v0} m/s: {:.2} s, {:.1} m to 1 m/s; mean decel {:.2} m/s2 (limit force/m = {:.2}); max pitch {:.2} deg; front load share at peak {:+.3} (static {:+.3}); min contacts {}",
            end as f32 / HZ as f32,
            s[end].pos.x,
            (v0 - 1.0) / (end as f32 / HZ as f32),
            4.0 * VehicleParams::prototype().brakes.force_per_wheel / 1200.0,
            deg(max_by(b, |x| x.pitch)),
            max_by(b, |x| x.load_transfer().1),
            s.last().unwrap().load_transfer().1,
            b[4..].iter().map(|x| x.contacts).min().unwrap()
        );
        assert!(finite(&s));
    }
}

#[test]
fn e3_skidpad_steady_state() {
    for speed in [5.0_f32, 10.0, 15.0] {
        for steer in [1.0, 0.5] {
            let s = skidpad(speed, steer, |_| {});
            skid_report(&format!("E3 skidpad {speed} m/s steer {steer}"), &s);
        }
    }
}

#[test]
fn e4_steer_step_response() {
    let steering = VehicleParams::prototype().steering;
    for speed in [5.0_f32, 10.0, 15.0] {
        let sim = Sim::new().at(FREE, 0.0, speed);
        let s = run(&sim, 6 * HZ, move |x| VehicleInput {
            throttle: (x.v_long < speed) as u8 as f32,
            steer: if x.tick > 64 { 1.0 } else { 0.0 },
            ..default()
        })
        .samples;
        let after = &s[64..];
        let fin = mean(&s[s.len() - 64..], |x| x.yaw_rate);
        let first = |frac: f32| {
            after
                .iter()
                .position(|x| x.yaw_rate >= frac * fin)
                .map(|i| i as f32 / HZ as f32)
        };
        println!(
            "E4 steer step at {speed} m/s: final yaw {fin:.3} rad/s; 63% after {:?} s; 90% after {:?} s; overshoot {:.1}%; wheel angle reaches limit after {:?} s",
            first(0.63),
            first(0.9),
            (max_by(after, |x| x.yaw_rate) / fin - 1.0) * 100.0,
            after
                .iter()
                .position(|x| (x.steer - x.steer.max(0.0)).abs() < 1e-6
                    && x.steer >= 0.999 * crate::vehicle::steer_limit(x.v_long, &steering))
                .map(|i| i as f32 / HZ as f32)
        );
        assert!(finite(&s));
    }
}

#[test]
fn e5_slalom_sinusoid() {
    for period in [3.0_f32, 2.0] {
        let sim = Sim::new().at(Vec3::new(10.0, REST_Y, 0.0), 0.0, 10.0);
        let s = run(&sim, 6 * HZ, move |x| VehicleInput {
            throttle: (x.v_long < 10.0) as u8 as f32,
            steer: (std::f32::consts::TAU * x.tick as f32 / HZ as f32 / period).sin(),
            ..default()
        })
        .samples;
        println!(
            "E5 sinusoid period {period} s at 10 m/s: lateral excursion +/-{:.2} m, peak yaw {:.2} rad/s, peak a_lat {:.1} m/s2, peak roll {:.2} deg, min contacts {}, min speed {:.2}",
            max_by(&s, |x| x.pos.z.abs()),
            max_by(&s, |x| x.yaw_rate.abs()),
            max_by(&s, |x| x.lateral_accel().abs()),
            deg(max_by(&s, |x| x.roll.abs())),
            s.iter().map(|x| x.contacts).min().unwrap(),
            s.iter().map(|x| x.v_h).fold(f32::MAX, f32::min)
        );
        assert!(finite(&s));
    }
}

#[test]
fn e6_throttle_in_a_turn_and_load_transfer() {
    let sim = Sim::new().at(FREE, 0.0, 10.0);
    let s = run(&sim, 12 * HZ, |x| {
        let t = x.tick as f32 / HZ as f32;
        VehicleInput {
            throttle: if t < 4.0 {
                (x.v_long < 10.0) as u8 as f32
            } else if t < 8.0 {
                1.0
            } else {
                0.0
            },
            steer: 1.0,
            ..default()
        }
    })
    .samples;
    for (name, from, to) in [
        ("steady 10 m/s", 2.0, 4.0),
        ("throttle on", 5.0, 8.0),
        ("lift off", 8.5, 12.0),
    ] {
        let w = window(&s, from, to);
        println!(
            "E6 {name} ({from}-{to} s): v_h {:.1}, yaw {:.3}, slip {:.2} deg, load shift R-L {:+.3} F-R {:+.3}, saturation rear L/R {:.2}/{:.2} front L/R {:.2}/{:.2}",
            mean(w, |x| x.v_h),
            mean(w, |x| x.yaw_rate),
            deg(mean(w, |x| x.slip_angle())),
            mean(w, |x| x.load_transfer().0),
            mean(w, |x| x.load_transfer().1),
            mean(w, |x| x.saturation(2)),
            mean(w, |x| x.saturation(3)),
            mean(w, |x| x.saturation(0)),
            mean(w, |x| x.saturation(1))
        );
    }
    assert!(finite(&s));
}

#[test]
fn e7_friction_slip_by_axle() {
    for (name, front, rear) in [
        ("1.5/1.5 (baseline)", 1.5, 1.5),
        ("1.0/1.0", 1.0, 1.0),
        ("2.5/2.5", 2.5, 2.5),
        ("2.0/1.0 front grip", 2.0, 1.0),
        ("1.0/2.0 rear grip", 1.0, 2.0),
    ] {
        let s = skidpad(12.0, 1.0, |p| {
            p.tires.friction_slip_front = front;
            p.tires.friction_slip_rear = rear;
        });
        skid_report(&format!("E7 friction_slip {name} @12 m/s"), &s);
    }
}

#[test]
fn e8_roll_vs_stiffness_and_center_of_mass() {
    for (name, k, com) in [
        ("k 24.5 com 0", 24.5, 0.0),
        ("k 12 com 0", 12.0, 0.0),
        ("k 40 com 0", 40.0, 0.0),
        ("k 24.5 com +0.3", 24.5, 0.3),
        ("k 24.5 com -0.3", 24.5, -0.3),
    ] {
        let s = skidpad(12.0, 1.0, |p| {
            p.suspension.stiffness_front = k;
            p.suspension.stiffness_rear = k;
            p.chassis.com_offset_y = com;
        });
        skid_report(&format!("E8 {name} @12 m/s"), &s);
    }
}

// ---------------------------------------------------------------- RL006-06 camera and jitter

fn drive_script(s: &Sample) -> VehicleInput {
    let t = s.tick / HZ;
    match t {
        1..=4 => VehicleInput {
            throttle: 1.0,
            steer: 0.0,
            ..default()
        },
        5..=7 => VehicleInput {
            throttle: 1.0,
            steer: 1.0,
            ..default()
        },
        8..=11 => VehicleInput {
            brake: 1.0,
            steer: -1.0,
            ..default()
        },
        _ => VehicleInput {
            brake: 1.0,
            ..default()
        },
    }
}

#[test]
fn rl006_06_camera_path_is_the_same_at_30_60_144_fps() {
    let sim = Sim::new().at(Vec3::new(40.0, REST_Y, 0.0), 0.0, 0.0);
    let frames = [
        ("30", Duration::from_nanos(33_333_333)),
        ("60", FRAME_60),
        ("144", Duration::from_nanos(6_944_444)),
    ];
    let runs: Vec<_> = frames
        .iter()
        .map(|&(n, f)| (n, run(&sim.clone().frame(f), 14 * HZ, drive_script)))
        .collect();
    let reference = &runs[1].1.samples;
    for (name, r) in &runs {
        let worst = r
            .samples
            .iter()
            .zip(reference)
            .map(|(a, b)| a.camera.distance(b.camera))
            .fold(0.0, f32::max);
        println!(
            "RL006-06 camera at {name} FPS vs 60 FPS: max difference {worst:.2e} m over {} ticks",
            reference.len()
        );
        assert!(worst <= 0.02);
    }
}

#[test]
fn rl006_06_camera_keeps_facing_the_heading_in_reverse_and_in_turns() {
    let sim = Sim::new().at(Vec3::new(40.0, REST_Y, 0.0), 0.0, 0.0);
    let r = run(&sim, 14 * HZ, drive_script);
    let mut worst = 1.0_f32;
    let mut reversed = false;
    for (s, _) in r.samples.iter().zip(0..) {
        let cam_forward = (s.pos - s.camera).with_y(0.0).normalize();
        let car_forward = (s.rot * Vec3::X).with_y(0.0).normalize();
        worst = worst.min(cam_forward.dot(car_forward));
        reversed |= s.gear == Gear::Reverse && s.v_long < -1.0;
    }
    println!(
        "RL006-06 camera: min dot(camera heading, chassis heading) {worst:.3}; reverse driven: {reversed}"
    );
    assert!(reversed, "the script must actually reverse");
    assert!(worst > 0.8, "camera swung against the heading: {worst}");
}

#[test]
fn rl006_06_jitter_of_the_car_in_the_world_and_in_the_frame() {
    // Coasting from 10 m/s: smooth speed, so what is left is the 64 Hz tick against the frame rate.
    for (name, frame) in [
        ("30", Duration::from_nanos(33_333_333)),
        ("60", FRAME_60),
        ("144", Duration::from_nanos(6_944_444)),
    ] {
        let sim = Sim::new()
            .at(Vec3::new(-15.0, REST_Y, 0.0), 0.0, 10.0)
            .frame(frame);
        let r = run(&sim, 9 * HZ, idle);
        let f: Vec<_> = r
            .frames
            .iter()
            .filter(|x| (2.0..8.0).contains(&x.time))
            .collect();
        let step: Vec<f32> = f
            .windows(2)
            .map(|p| (p[1].chassis - p[0].chassis).with_y(0.0).length())
            .collect();
        let mean_step = step.iter().sum::<f32>() / step.len() as f32;
        let world: Vec<f32> = step.iter().map(|d| d - mean_step).collect();
        // Chassis position in the camera frame.
        let local: Vec<Vec3> = f
            .iter()
            .map(|x| x.camera_rot.inverse() * (x.chassis - x.camera))
            .collect();
        // Frame-to-frame change of that vector: 0 when the car holds its place in the view.
        let framing: Vec<f32> = local.windows(2).map(|p| p[1].distance(p[0])).collect();
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        let max = |v: &[f32]| v.iter().map(|x| x.abs()).fold(0.0, f32::max);
        println!(
            "RL006-06 jitter at {name} FPS (max ticks/frame {}): world step irregularity rms {:.1} cm, max {:.1} cm (mean step {:.1} cm); \
             car in camera frame, per-frame change: rms {:.1} cm, max {:.1} cm",
            r.max_ticks_per_frame,
            rms(&world) * 100.0,
            max(&world) * 100.0,
            mean_step * 100.0,
            rms(&framing) * 100.0,
            max(&framing) * 100.0
        );
        // Provisional limits: the car may lag or jump by about one tick of travel at 10 m/s (15.6 cm, with
        // margin) in the world, and must hold its place in the frame within 2 cm.
        assert!(
            max(&world) <= 0.20,
            "world jitter {} m at {name} FPS",
            max(&world)
        );
        assert!(
            max(&framing) <= 0.02,
            "framing jitter {} m at {name} FPS",
            max(&framing)
        );
        assert!(finite(&r.samples));
    }
}

// ---------------------------------------------------------------- RL006-07 stopped on the ramp and the step

#[test]
fn rl006_07_stopped_on_the_ramp_and_on_the_step() {
    // Dropped at rest, no input. On the 8 degree slope the car may roll down (rolling resistance
    // 120 N is less than the slope pull), but it must not flip, twitch or leave the ground for good.
    let ramp_x = track::RAMP_START_X + 3.0 * track::RAMP_ANGLE_DEG.to_radians().cos();
    for (name, x, y) in [
        ("8 deg ramp", ramp_x, REST_Y + 0.55),
        (
            "0.1 m step",
            track::STEP_CENTER.x - 4.0 - 1.4 + 1.5,
            REST_Y + 0.2,
        ),
    ] {
        let sim = Sim::new().at(Vec3::new(x, y, track::RAMP_LANE_Z), 0.0, 0.0);
        let s = run(&sim, 10 * HZ, idle).samples;
        let tail = &s[s.len() - secs(1.0) as usize..];
        let min_up = s
            .iter()
            .map(|v| (v.rot * Vec3::Y).y)
            .fold(f32::MAX, f32::min);
        println!(
            "RL006-07 {name} at rest: max pitch {:.2} deg, max |roll| {:.2} deg, min up.y {min_up:.3} (flat 1.0, 8 deg 0.990), \
             travelled {:.2} m, final speed {:.3} m/s, final contacts {}, final |yaw rate| {:.4}, final |pitch rate| window max {:.3}",
            deg(max_by(&s, |v| v.pitch.abs())),
            deg(max_by(&s, |v| v.roll.abs())),
            (s.last().unwrap().pos - s[0].pos).length(),
            tail.last().unwrap().v_h,
            tail.last().unwrap().contacts,
            max_by(tail, |v| v.yaw_rate.abs()),
            max_by(tail, |v| v.angvel.length())
        );
        assert!(finite(&s));
        assert!(min_up > 0.95, "{name}: tilted to up.y {min_up}");
        assert!(max_by(&s, |v| v.yaw_rate.abs()) < 0.2, "{name}: twisted");
        assert!(
            tail.iter().all(|v| v.contacts == 4) && max_by(tail, |v| v.angvel.length()) < 0.05,
            "{name}: not settled"
        );
    }
}
