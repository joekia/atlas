// A small path tracer for the drafts of the volume knob (Dec 31, 2026, second round).
//     knobs KIND VALUE VIEW SIZE SPP OUT      KIND 1 wheel, 2 halo, 3 dots · VALUE 0..100 · VIEW top | hero | sheet | land
// `sheet` is the knob with what surrounds it, for the phone: the panel is all there, and the knob stands on a raised landing.
// `land` is the same seen at an angle.
// It writes two pictures into OUT as raw f32 (w*h*6, little endian): the room's light, and the knob's own
// light at strength 1. compose.py puts them together, so how bright and what colour the light is are chosen
// afterwards, without tracing again.
use std::f32::consts::PI; use std::io::Write; use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}};
#[derive(Clone, Copy)] struct V(f32, f32, f32);
impl std::ops::Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0+o.0, self.1+o.1, self.2+o.2) } }
impl std::ops::Sub for V { type Output = V; fn sub(self, o: V) -> V { V(self.0-o.0, self.1-o.1, self.2-o.2) } }
impl std::ops::Mul<f32> for V { type Output = V; fn mul(self, o: f32) -> V { V(self.0*o, self.1*o, self.2*o) } }
impl std::ops::Mul<V> for V { type Output = V; fn mul(self, o: V) -> V { V(self.0*o.0, self.1*o.1, self.2*o.2) } }
fn dot(a: V, b: V) -> f32 { a.0*b.0+a.1*b.1+a.2*b.2 }
fn cross(a: V, b: V) -> V { V(a.1*b.2-a.2*b.1, a.2*b.0-a.0*b.2, a.0*b.1-a.1*b.0) }
fn unit(a: V) -> V { a*(1.0/dot(a, a).sqrt().max(1e-9)) }
fn g(x: f32) -> V { V(x, x, x) }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x-a)/(b-a)).clamp(0.0, 1.0); t*t*(3.0-2.0*t) }
struct Rng(u64);
impl Rng { fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; ((self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 40) as f32)/16777216.0 } }

const SWEEP: f32 = 270.0;
// Where a value from 0 to 1 stands: 0 at the lower left, 1 at the lower right, over the top. 21 notches, one every 5%.
fn place(share: f32) -> f32 { (225.0 - SWEEP*share).to_radians() }
fn share_of(p: V) -> f32 { let mut a = p.1.atan2(p.0).to_degrees(); if a < -90.0 { a += 360.0 } (225.0-a)/SWEEP }
// The notch next to p, and p seen from it: along the spoke, and across it.
fn notch(p: V) -> (usize, f32, f32) { let n = (share_of(p)*20.0).round().clamp(0.0, 20.0); let (s, c) = place(n/20.0).sin_cos(); (n as usize, p.0*c+p.1*s, -p.0*s+p.1*c) }
#[derive(Clone, Copy)] struct Lamp { at: V, rad: f32 }
struct Knob { kind: u8, hand: f32, value: f32, lamps: Vec<Lamp>, panel: bool }
#[derive(Clone, Copy)] struct Mat { base: V, metal: bool, rough: f32, rough2: f32, spun: bool, glow: f32 }
fn mat(base: V, metal: bool, rough: f32) -> Mat { Mat { base, metal, rough, rough2: rough, spun: false, glow: 0.0 } }
fn lit(glow: f32) -> Mat { Mat { base: g(0.5), metal: false, rough: 0.5, rough2: 0.5, spun: false, glow } }
fn smin(a: f32, b: f32, k: f32) -> f32 { let h = (k-(a-b).abs()).max(0.0)/k; a.min(b)-h*h*k*0.25 }
fn smax(a: f32, b: f32, k: f32) -> f32 { -smin(-a, -b, k) }
// A turned disc: radius rad, its top at `top`, the edge rounded by e. It has no foot.
fn disc(r: f32, z: f32, rad: f32, top: f32, e: f32) -> f32 { let (x, y) = (r-rad+e, z-top+e); x.max(y).min(0.0)+(x.max(0.0).powi(2)+y.max(0.0).powi(2)).sqrt()-e }
fn turned(p: V, a: f32) -> (f32, f32) { let (s, c) = a.sin_cos(); (p.0*c+p.1*s, -p.0*s+p.1*c) }
fn bar(x: f32, y: f32, mid: f32, half: f32, wide: f32) -> f32 { let q = ((x-mid).abs()-half).max(0.0); (q*q+y*y).sqrt()-wide }

impl Knob {
    fn new(kind: u8, value: f32, panel: bool) -> Knob {
        let mut k = Knob { kind, value, hand: place(value), lamps: vec![], panel }; if value <= 0.0 { return k }
        let spoke = |a: f32, r: f32, z: f32| V(r*a.cos(), r*a.sin(), z);
        match kind {
            1 => { for n in 0..21 { if k.on(n) { for r in [1.39, 1.46, 1.53] { k.lamps.push(Lamp { at: spoke(place(n as f32/20.0), r, 0.145), rad: 0.037 }) } } }
                   for r in [0.71f32, 0.82] { k.lamps.push(Lamp { at: spoke(k.hand, r, 0.66-0.10*r*r+0.025), rad: 0.05 }) } }
            2 => { let m = (value*SWEEP.to_radians()*1.18/0.07).ceil().max(1.0) as usize;
                   for i in 0..m { k.lamps.push(Lamp { at: spoke(place(value*(i as f32+0.5)/m as f32), 1.18, 0.135), rad: 0.0615 }) } }
            _ => { for n in 0..21 { if k.on(n) { let rho = if n % 2 == 0 { 0.058 } else { 0.028 }; k.lamps.push(Lamp { at: spoke(place(n as f32/20.0), 1.42, -0.07+rho*0.5+0.014), rad: rho }) } }
                   for r in [0.62f32, 0.73, 0.84] { k.lamps.push(Lamp { at: spoke(k.hand, r, 0.40-0.06*r*r), rad: 0.032 }) } }
        }
        k
    }
    // The panel around the plate: flat, or (with what surrounds it) a raised landing with a long soft shoulder.
    fn land(&self, r: f32, z: f32) -> f32 { if self.panel { (z-0.085*(1.0-smooth(1.98, 2.54, r)))*0.9 } else { z } }
    fn on(&self, n: usize) -> bool { self.value > 0.0 && n as f32 <= self.value*20.0+0.01 }
    // Distance, and which part it is.
    fn d(&self, p: V) -> (f32, u8) {
        let r = (p.0*p.0+p.1*p.1).sqrt(); let z = p.2; let a = p.1.atan2(p.0);
        let (_, u, w) = notch(p); let (hx, hy) = turned(p, self.hand);
        let mut best = (1e9f32, 0u8); let mut put = |d: f32, id: u8| if d < best.0 { best = (d, id) };
        match self.kind {
            1 => { // The wheel: today's, made of real things. A dark turned grip in a socket, a spun face, a hand of light, 21 slits of light.
                let top = 0.12;
                let plate = smax(disc(r, z, 1.72, top, 0.035), -(r-1.17).max(0.02-z), 0.03);
                put((self.land(r, z)).min(plate), 0);
                put(bar(u, w, 1.46, 0.10, 0.026).max(z-(top+0.010)).max(top-0.05-z), 10);
                let flute = 0.007*(a*84.0).cos()*smooth(0.16, 0.24, z)*(1.0-smooth(0.46, 0.54, z));
                let body = disc(r, z, 1.0+flute, 0.66, 0.14).max(z-(0.66-0.10*r*r)).max(0.035-z);
                put(body*0.75, 1);
                put(disc(r, z, 0.60, 0.675, 0.02).max(0.5-z), 2);
                put(bar(hx, hy, 0.765, 0.105, 0.034).max(body-0.010).max(-(body+0.05)), 3);
            }
            2 => { // The halo: a black fluted knob with a spun cap, and one ring of light around its foot.
                let top = 0.10;
                let plate = smax(disc(r, z, 1.70, top, 0.03), -(r-1.05).max(0.02-z), 0.02);
                put((self.land(r, z)).min(plate), 0);
                let s = share_of(p); let over = (-s).max(s-1.0).max(0.0)*SWEEP.to_radians()*1.18; let dr = r-1.18;
                let halo = (dr*dr+over*over).sqrt()-0.085; let crown = top+0.004+0.016*(1.0-(dr/0.085).powi(2)).max(0.0);
                put(halo.max(z-crown).max(top-0.05-z)*0.9, 10);
                let rad = 1.0-0.11*((z-0.02)/0.93).clamp(0.0, 1.0);
                let flute = -0.016*(0.5+0.5*(a*40.0).cos()).powi(3)*smooth(0.12, 0.22, z)*(1.0-smooth(0.72, 0.82, z));
                put(disc(r, z, rad+flute, 0.88, 0.03).max(0.03-z)*0.7, 1);
                let hand = bar(hx, hy, 0.60, 0.20, 0.032);
                put(smax(disc(r, z, 0.875, 1.0, 0.04).max(0.86-z), -hand.max(0.975-z), 0.006), 2);
                put(hand.max(z-0.978).max(0.9-z), 3);
            }
            _ => { // The dots: the knob of the ATLAS icon. Soft black in a shallow dish, a line of light, 11 dots and 10 small ones.
                let floor = -0.07*(1.0-smooth(1.62, 1.86, r))-if self.panel { 0.17*smooth(2.02, 2.56, r) } else { 0.0 };
                put((z-floor)*0.9, 0);
                let (n, _, _) = notch(p); let rho = if n % 2 == 0 { 0.058 } else { 0.028 };
                put((((u-1.42).powi(2)+w*w+((z-floor)*2.0).powi(2)).sqrt()-rho)*0.5, 10);
                put(disc(r, z-floor, 1.085, 0.05, 0.022), 4);
                let top = floor+0.44;
                let knob = disc(r, z, 1.0, top, 0.15).max(z-(top-0.06*r*r)).max(floor+0.03-z);
                put(knob*0.9, 1);
                put(bar(hx, hy, 0.73, 0.15, 0.021).max(knob-0.006).max(-(knob+0.04)), 3);
            }
        }
        best
    }
    fn normal(&self, p: V) -> V { let e = 0.0009; let f = |x, y, z| self.d(p+V(x, y, z)).0; unit(V(f(e,0.,0.)-f(-e,0.,0.), f(0.,e,0.)-f(0.,-e,0.), f(0.,0.,e)-f(0.,0.,-e))) }
    fn mat(&self, p: V, id: u8) -> Mat {
        let r = (p.0*p.0+p.1*p.1).sqrt(); let (n, u, w) = notch(p);
        match (self.kind, id) {
            (1, 0) => if p.2 > 0.01 || self.panel { mat(g(0.020), false, 0.46) } else { mat(g(0.004), false, 0.6) },
            (1, 1) => mat(V(0.085, 0.087, 0.094), true, 0.36),
            (1, 2) => { let line = 0.92+0.08*(r*420.0).sin()*(r*173.0).cos(); let mut m = mat(V(0.135, 0.138, 0.148)*line, true, 0.40); m.rough2 = 0.16; m.spun = true; m }
            (1, 3) | (3, 3) => lit(if self.value > 0.0 { 1.0 } else { 0.04 }),
            (2, 0) => { if p.2 < 0.01 && !self.panel { return mat(g(0.004), false, 0.6) }
                let (half, wide) = if n % 2 == 0 { (0.075, 0.015) } else { (0.035, 0.011) };
                if bar(u, w, 1.475, half, wide) < 0.0 { mat(g(0.42), false, 0.5) } else { mat(g(0.020), false, 0.46) } }
            (2, 1) => mat(g(0.016), false, 0.26),
            (2, 2) => if p.2 > 0.992 && r < 0.84 { let line = 0.94+0.06*(r*390.0).sin()*(r*151.0).cos(); let mut m = mat(V(0.60, 0.595, 0.58)*line, true, 0.36); m.rough2 = 0.15; m.spun = true; m } else { mat(V(0.86, 0.85, 0.83), true, 0.14) },
            (2, 3) => mat(g(0.006), false, 0.4),
            (2, 10) => { let s = share_of(p); let on = if self.value > 0.0 { smooth(self.value+0.006, self.value-0.006, s) } else { 0.0 }; if on > 0.02 { lit(on) } else { mat(g(0.045), false, 0.30) } }
            (_, 10) => if self.on(n) { lit(1.0) } else { mat(g(0.030), false, 0.14) },
            (3, 1) => mat(g(0.019), false, 0.46),
            (3, 4) => mat(V(0.20, 0.20, 0.21), true, 0.30),
            _ => mat(g(0.016), false, 0.50),
        }
    }
}
// The room: a large softbox at the upper left, a strip at the right, a weak one below, and a dim ceiling.
const KEY: V = V(-0.47, 0.60, 0.65);
fn boxed(d: V, to: V, w: f32, h: f32, soft: f32) -> f32 { let to = unit(to); let k = dot(d, to); if k <= 0.0 { return 0.0 } let side = unit(cross(V(0.0, 0.0, 1.0), to)); let side = if dot(side, side) < 0.5 { V(1.0, 0.0, 0.0) } else { side }; let up = cross(to, side); let (x, y) = (dot(d, side)/k, dot(d, up)/k); smooth(w+soft, w-soft, x.abs())*smooth(h+soft, h-soft, y.abs()) }
fn room(d: V, key: bool) -> V {
    let mut l = V(0.030, 0.032, 0.036)*(0.4+d.2.max(0.0)*0.9);
    if key { l = l+V(9.0, 8.9, 8.6)*boxed(d, KEY, 0.50, 0.30, 0.05) }
    l = l+V(3.0, 3.2, 3.6)*boxed(d, V(0.86, -0.12, 0.42), 0.10, 0.55, 0.05);
    l = l+V(0.55, 0.52, 0.48)*boxed(d, V(0.15, -0.92, 0.36), 0.8, 0.12, 0.08);
    l+V(0.16, 0.165, 0.175)*boxed(d, V(0.25, 0.10, 1.0), 0.34, 0.34, 0.24)
}
const ROOF: f32 = 1.12;
fn march(k: &Knob, o: V, d: V, far: f32) -> Option<(V, u8)> {
    let mut t = 0.0; if o.2 > ROOF && d.2 < 0.0 { t = (ROOF-o.2)/d.2 }
    for _ in 0..240 { let p = o+d*t; if p.2 > ROOF+0.01 && d.2 >= 0.0 { return None } let (s, id) = k.d(p); if s < 0.0004 { return Some((p, id)) } t += s*0.85; if t > far { return None } } None }
fn basis(n: V) -> (V, V) { let a = if n.2.abs() < 0.9 { V(0.0, 0.0, 1.0) } else { V(1.0, 0.0, 0.0) }; let t = unit(cross(a, n)); (t, cross(n, t)) }
fn fres(f0: V, c: f32) -> V { let k = (1.0-c.clamp(0.0, 1.0)).powi(5); V(f0.0+(1.0-f0.0)*k, f0.1+(1.0-f0.1)*k, f0.2+(1.0-f0.2)*k) }
fn half(v: V, ax: f32, ay: f32, r: &mut Rng) -> V { // Heitz, visible normals
    let vh = unit(V(ax*v.0, ay*v.1, v.2)); let l = vh.0*vh.0+vh.1*vh.1; let t1 = if l > 1e-9 { V(-vh.1, vh.0, 0.0)*(1.0/l.sqrt()) } else { V(1.0, 0.0, 0.0) }; let t2 = cross(vh, t1);
    let (u, w) = (r.f().sqrt(), 2.0*PI*r.f()); let p1 = u*w.cos(); let mut p2 = u*w.sin(); let s = 0.5*(1.0+vh.2); p2 = (1.0-s)*(1.0-p1*p1).max(0.0).sqrt()+s*p2;
    let n = t1*p1+t2*p2+vh*(1.0-p1*p1-p2*p2).max(0.0).sqrt(); unit(V(ax*n.0, ay*n.1, n.2.max(1e-6))) }
fn shade(v: V, ax: f32, ay: f32) -> f32 { let t = ((ax*v.0).powi(2)+(ay*v.1).powi(2))/(v.2*v.2).max(1e-9); 2.0/(1.0+(1.0+t).sqrt()) }
fn capped(v: V, most: f32) -> V { let c = v.0.max(v.1).max(v.2); if c > most { v*(most/c) } else { v } }
// What one ray brings back: the room's light, and the knob's own.
fn trace(k: &Knob, mut o: V, mut d: V, r: &mut Rng) -> (V, V) {
    let (mut room_l, mut own, mut thr, mut key, mut seen) = (g(0.0), g(0.0), g(1.0), true, true);
    for depth in 0..6 {
        let Some((p, id)) = march(k, o, d, 40.0) else { room_l = room_l+thr*room(d, key); break };
        let n = k.normal(p); let n = if dot(n, d) > 0.0 { n*-1.0 } else { n }; let m = k.mat(p, id);
        if m.glow > 0.0 { if seen { own = own+thr*m.glow } break }
        o = p+n*0.0016;
        let (mut t, mut b) = basis(n);
        if m.spun { let round = unit(V(-p.1, p.0, 0.0)); b = unit(cross(n, round)); t = cross(b, n); }
        let v = d*-1.0; let vl = V(dot(v, t), dot(v, b), dot(v, n).max(0.001));
        let f0 = if m.metal { m.base } else { g(0.04) };
        let spec = if m.metal { 1.0 } else { let f = fres(f0, vl.2).0; (f/(f+m.base.0*0.9+0.02)).clamp(0.15, 0.85) };
        let (ax, ay) = if m.spun { (m.rough2.powi(2).max(0.002), m.rough.powi(2)) } else { (m.rough.powi(2).max(0.0012), m.rough.powi(2).max(0.0012)) };
        let alb = if m.metal { g(0.0) } else { m.base };
        let glossy = ax.min(ay) < 0.03; // too smooth to ask a lamp directly: its mirror picture is found by the ray instead
        if !k.lamps.is_empty() { // one lamp, asked directly
            let many = k.lamps.len(); let lamp = k.lamps[((r.f()*many as f32) as usize).min(many-1)];
            let to = lamp.at-o; let far2 = dot(to, to); let far = far2.sqrt(); let l = to*(1.0/far); let c = dot(n, l);
            if c > 0.0 {
                let open = match march(k, o, l, far) { None => true, Some((q, _)) => { let e = q-lamp.at; dot(e, e).sqrt() < lamp.rad*2.5 } };
                if open {
                    let out = (0.25-0.75*l.2).max(0.0);
                    let much = PI*lamp.rad*lamp.rad*out/far2.max(lamp.rad*lamp.rad)*many as f32;
                    let ll = V(dot(l, t), dot(l, b), c); let h = unit(vl+ll);
                    let fs = if glossy { g(0.0) } else { let q = (h.0/ax).powi(2)+(h.1/ay).powi(2)+h.2*h.2; let dd = 1.0/(PI*ax*ay*q*q); fres(f0, dot(vl, h))*(dd*shade(vl, ax, ay)*shade(ll, ax, ay)/(4.0*vl.2*c)).min(40.0) };
                    own = own+capped(thr*(alb*(1.0/PI)+fs)*(much*c), 6.0);
                }
            }
        }
        if r.f() < spec {
            let h = half(vl, ax, ay, r); let c = dot(vl, h); let l = h*(2.0*c)-vl; if l.2 <= 0.0 { break }
            thr = thr*fres(f0, c)*(shade(l, ax, ay)/spec); d = unit(t*l.0+b*l.1+n*l.2); key = true; seen = glossy;
        } else {
            let alb = alb*(1.0/(1.0-spec));
            let to = unit(KEY); let side = unit(cross(V(0.0, 0.0, 1.0), to)); let up = cross(to, side); let (x, y) = ((r.f()*2.0-1.0)*0.55, (r.f()*2.0-1.0)*0.35);
            let l = to+side*x+up*y; let far2 = dot(l, l); let l = unit(l); let c = dot(n, l);
            if c > 0.0 && march(k, o, l, 12.0).is_none() { let area = 4.0*0.55*0.35; let cl = dot(l, to); room_l = room_l+thr*alb*(V(9.0, 8.9, 8.6)*boxed(l, KEY, 0.50, 0.30, 0.05))*(c*cl*area/far2/PI) }
            let (u, w) = (r.f(), 2.0*PI*r.f()); let s = u.sqrt(); d = unit(t*(s*w.cos())+b*(s*w.sin())+n*(1.0-u).sqrt()); thr = thr*alb; key = false; seen = false;
        }
        if depth > 2 { let q = thr.0.max(thr.1).max(thr.2).min(0.95); if r.f() > q { break } thr = thr*(1.0/q) }
    }
    (capped(room_l, 5.0), capped(own, 8.0))
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let kind: u8 = a[1].parse().unwrap(); let value: f32 = a[2].parse::<f32>().unwrap()/100.0;
    let (w, hero) = (a[4].parse::<usize>().unwrap(), a[3] == "hero" || a[3] == "land"); let spp: usize = a[5].parse().unwrap();
    let cap = a[3] == "cap"; let sheet = a[3] == "sheet" || cap; let land = a[3] == "land"; let k = Arc::new(Knob::new(kind, value, sheet || land)); let h = if hero { w*3/4 } else if sheet && !cap { w*47/39 } else { w };
    let img = Arc::new(Mutex::new(vec![(g(0.0), g(0.0)); w*h])); let next = Arc::new(AtomicUsize::new(0));
    let (eye, aim, wide) = if hero { (V(-1.7, -5.2, 6.2), V(0.0, 0.05, if kind == 2 { 0.36 } else { 0.14 }), if land { 0.31f32 } else if kind == 2 { 0.24f32 } else { 0.225f32 }) } else { (V(0.0, 0.0, 16.0), V(0.0, 0.0, 0.0), if cap { 0.174f32*0.42 } else if sheet { 0.174f32 } else { 0.125f32 }) };
    let fw = unit(aim-eye); let rt = if hero { unit(cross(fw, V(0.0, 0.0, 1.0))) } else { V(1.0, 0.0, 0.0) }; let up = cross(rt, fw);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let all: Vec<_> = (0..threads).map(|_| { let (k, img, next) = (k.clone(), img.clone(), next.clone()); std::thread::spawn(move || loop {
        let y = next.fetch_add(1, Ordering::Relaxed); if y >= h { break } let mut row = vec![(g(0.0), g(0.0)); w]; let mut r = Rng(0x9E3779B97F4A7C15u64.wrapping_mul(y as u64+7)|1); for _ in 0..8 { r.f(); }
        for x in 0..w { let (mut s, mut s2) = (g(0.0), g(0.0)); for _ in 0..spp { let px = ((x as f32+r.f())/w as f32*2.0-1.0)*wide; let py = (h as f32-2.0*(y as f32+r.f()))/w as f32*wide; let (c, c2) = trace(&k, eye, unit(fw+rt*px+up*py), &mut r); if c.0.is_finite() && c.1.is_finite() && c.2.is_finite() && c2.0.is_finite() && c2.1.is_finite() && c2.2.is_finite() { s = s+c; s2 = s2+c2 } } row[x] = (s*(1.0/spp as f32), s2*(1.0/spp as f32)) }
        img.lock().unwrap()[y*w..(y+1)*w].copy_from_slice(&row) }) }).collect(); for t in all { t.join().unwrap() }
    let img = img.lock().unwrap(); let mut out = Vec::with_capacity(w*h*24);
    for (c, c2) in img.iter() { for x in [c.0, c.1, c.2, c2.0, c2.1, c2.2] { out.extend_from_slice(&x.to_le_bytes()) } }
    std::fs::File::create(&a[6]).unwrap().write_all(&out).unwrap();
}
