//! Geometria 2D e indice espacial para P&ID.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }

    pub fn distance_to(&self, other: &Point) -> f64 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
}

#[derive(Debug, Clone)]
pub struct Segment {
    pub start: Point,
    pub end: Point,
}

impl Segment {
    pub fn new(start: Point, end: Point) -> Self {
        Segment { start, end }
    }
}

/// Indice espacial simplificado (R-tree placeholder).
pub struct SpatialIndex {
    points: Vec<Point>,
}

impl SpatialIndex {
    pub fn new() -> Self {
        SpatialIndex { points: Vec::new() }
    }

    pub fn insert(&mut self, point: Point) {
        self.points.push(point);
    }

    pub fn nearest(&self, point: &Point) -> Option<&Point> {
        self.points.iter().min_by(|a, b| {
            a.distance_to(point)
                .partial_cmp(&b.distance_to(point))
                .unwrap()
        })
    }
}
