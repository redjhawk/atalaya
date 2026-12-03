//! Stops: runs of fixes that stay within `RADIUS_M` of their first fix for
//! more than `MIN_SPAN_MS`. Pure: ordered points in, stops out.

const RADIUS_M: f64 = 100.0;
const MIN_SPAN_MS: i64 = 600_000;
const EARTH_RADIUS_M: f64 = 6_371_000.0;

#[derive(sqlx::FromRow)]
pub(crate) struct Point {
    pub lat: f64,
    pub lon: f64,
    pub ts: i64,
}

pub(crate) struct Stop {
    pub from: i64,
    pub to: i64,
    pub lat: f64,
    pub lon: f64,
}

/// Stops of `points`, which must be in range order (ts, then reception).
pub(crate) fn find(points: &[Point]) -> Vec<Stop> {
    let mut stops = Vec::new();
    let mut i = 0;
    while i < points.len() {
        let start = &points[i];
        let mut j = i;
        while j + 1 < points.len() && distance_m(start, &points[j + 1]) <= RADIUS_M {
            j += 1;
        }
        let last = &points[j];
        if last.ts - start.ts > MIN_SPAN_MS {
            stops.push(Stop {
                from: start.ts,
                to: last.ts,
                lat: start.lat,
                lon: start.lon,
            });
            i = j + 1;
        } else {
            i += 1;
        }
    }
    stops
}

/// Haversine great-circle distance in metres.
fn distance_m(a: &Point, b: &Point) -> f64 {
    let (phi1, phi2) = (a.lat.to_radians(), b.lat.to_radians());
    let d_phi = (b.lat - a.lat).to_radians();
    let d_lambda = (b.lon - a.lon).to_radians();
    let h = (d_phi / 2.0).sin().powi(2) + phi1.cos() * phi2.cos() * (d_lambda / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().min(1.0).asin()
}
