//! Geometria 2D e índice espacial R*-tree (`rstar 0.14.0`, MIT OR Apache-2.0) para P&ID.

use rstar::{PointDistance, RTree, RTreeObject, AABB};

/// Ponto 2D em coordenadas de engenharia (DXF/PDF).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }

    pub fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn distance_squared(&self, other: &Point) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }

    pub fn distance_to(&self, other: &Point) -> f64 {
        self.distance_squared(other).sqrt()
    }

    pub fn as_array(&self) -> [f64; 2] {
        [self.x, self.y]
    }
}

impl RTreeObject for Point {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        AABB::from_point([self.x, self.y])
    }
}

impl PointDistance for Point {
    fn distance_2(&self, point: &[f64; 2]) -> f64 {
        let dx = self.x - point[0];
        let dy = self.y - point[1];
        dx * dx + dy * dy
    }
}

/// Segmento de reta 2D (tubulação, linha de sinal ou aresta geométrica).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub start: Point,
    pub end: Point,
}

impl Segment {
    pub fn new(start: Point, end: Point) -> Self {
        Segment { start, end }
    }

    pub fn is_finite(&self) -> bool {
        self.start.is_finite() && self.end.is_finite()
    }

    pub fn length(&self) -> f64 {
        self.start.distance_to(&self.end)
    }

    /// Distância euclidiana ao quadrado entre este segmento e um ponto 2D.
    pub fn distance_squared_to_point(&self, px: f64, py: f64) -> f64 {
        let vx = self.end.x - self.start.x;
        let vy = self.end.y - self.start.y;
        let len_sq = vx * vx + vy * vy;
        if len_sq <= f64::EPSILON {
            let dx = px - self.start.x;
            let dy = py - self.start.y;
            return dx * dx + dy * dy;
        }
        let t = (((px - self.start.x) * vx + (py - self.start.y) * vy) / len_sq).clamp(0.0, 1.0);
        let proj_x = self.start.x + t * vx;
        let proj_y = self.start.y + t * vy;
        let dx = px - proj_x;
        let dy = py - proj_y;
        dx * dx + dy * dy
    }

    /// Distância euclidiana entre este segmento e um ponto.
    pub fn distance_to_point(&self, point: &Point) -> f64 {
        self.distance_squared_to_point(point.x, point.y).sqrt()
    }

    /// Envoltória AABB expandida opcionalmente por `padding`.
    pub fn aabb_with_padding(&self, padding: f64) -> AABB<[f64; 2]> {
        let pad = padding.max(0.0);
        let min_x = self.start.x.min(self.end.x) - pad;
        let min_y = self.start.y.min(self.end.y) - pad;
        let max_x = self.start.x.max(self.end.x) + pad;
        let max_y = self.start.y.max(self.end.y) + pad;
        AABB::from_corners([min_x, min_y], [max_x, max_y])
    }
}

impl RTreeObject for Segment {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.aabb_with_padding(0.0)
    }
}

impl PointDistance for Segment {
    fn distance_2(&self, point: &[f64; 2]) -> f64 {
        self.distance_squared_to_point(point[0], point[1])
    }
}

/// Índice espacial R*-tree para pontos 2D com consultas `O(log N)`.
#[derive(Debug, Clone, Default)]
pub struct SpatialIndex {
    tree: RTree<Point>,
}

impl SpatialIndex {
    pub fn new() -> Self {
        SpatialIndex { tree: RTree::new() }
    }

    /// Constrói o índice espacial em lote (`O(N log N)` STR bulk load), ignorando pontos não finitos.
    pub fn bulk_load(points: Vec<Point>) -> Self {
        let valid: Vec<Point> = points.into_iter().filter(Point::is_finite).collect();
        SpatialIndex {
            tree: RTree::bulk_load(valid),
        }
    }

    pub fn insert(&mut self, point: Point) {
        if point.is_finite() {
            self.tree.insert(point);
        }
    }

    pub fn len(&self) -> usize {
        self.tree.size()
    }

    pub fn is_empty(&self) -> bool {
        self.tree.size() == 0
    }

    /// Retorna o vizinho mais próximo em `O(log N)` sem `unwrap()`.
    pub fn nearest(&self, point: &Point) -> Option<&Point> {
        if !point.is_finite() {
            return None;
        }
        self.tree.nearest_neighbor(point.as_array())
    }

    /// Retorna todos os pontos dentro do raio euclidiano `radius`.
    pub fn within_distance(&self, point: &Point, radius: f64) -> Vec<&Point> {
        if !point.is_finite() || !radius.is_finite() || radius < 0.0 {
            return Vec::new();
        }
        self.tree
            .locate_within_distance(point.as_array(), radius * radius)
            .collect()
    }

    /// Retorna todos os pontos contidos na caixa delimitadora `[min, max]`.
    pub fn locate_in_envelope(&self, min: Point, max: Point) -> Vec<&Point> {
        if !min.is_finite() || !max.is_finite() {
            return Vec::new();
        }
        let envelope = AABB::from_corners(
            [min.x.min(max.x), min.y.min(max.y)],
            [min.x.max(max.x), min.y.max(max.y)],
        );
        self.tree.locate_in_envelope(envelope).collect()
    }
}

/// Ponto indexado carregando um payload genérico `T` (tag, símbolo, nó de equipamento).
#[derive(Debug, Clone)]
pub struct IndexedPoint<T> {
    pub point: Point,
    pub data: T,
}

impl<T> IndexedPoint<T> {
    pub fn new(point: Point, data: T) -> Self {
        Self { point, data }
    }
}

impl<T> RTreeObject for IndexedPoint<T> {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.point.envelope()
    }
}

impl<T> PointDistance for IndexedPoint<T> {
    fn distance_2(&self, point: &[f64; 2]) -> f64 {
        self.point.distance_2(point)
    }
}

/// Índice R*-tree genérico sobre pontos com payload associado.
#[derive(Debug, Clone)]
pub struct PointIndex<T> {
    tree: RTree<IndexedPoint<T>>,
}

impl<T> Default for PointIndex<T> {
    fn default() -> Self {
        Self { tree: RTree::new() }
    }
}

impl<T> PointIndex<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bulk_load(items: Vec<IndexedPoint<T>>) -> Self {
        let valid: Vec<IndexedPoint<T>> =
            items.into_iter().filter(|i| i.point.is_finite()).collect();
        Self {
            tree: RTree::bulk_load(valid),
        }
    }

    pub fn insert(&mut self, item: IndexedPoint<T>) {
        if item.point.is_finite() {
            self.tree.insert(item);
        }
    }

    pub fn len(&self) -> usize {
        self.tree.size()
    }

    pub fn is_empty(&self) -> bool {
        self.tree.size() == 0
    }

    pub fn nearest(&self, query: Point) -> Option<&IndexedPoint<T>> {
        if !query.is_finite() {
            return None;
        }
        self.tree.nearest_neighbor(query.as_array())
    }

    pub fn within_distance(&self, query: Point, radius: f64) -> Vec<&IndexedPoint<T>> {
        if !query.is_finite() || !radius.is_finite() || radius < 0.0 {
            return Vec::new();
        }
        self.tree
            .locate_within_distance(query.as_array(), radius * radius)
            .collect()
    }
}

/// Segmento indexado carregando um payload genérico `T` (ex.: índice de tubulação).
#[derive(Debug, Clone)]
pub struct IndexedSegment<T> {
    pub segment: Segment,
    pub data: T,
}

impl<T> IndexedSegment<T> {
    pub fn new(segment: Segment, data: T) -> Self {
        Self { segment, data }
    }
}

impl<T> RTreeObject for IndexedSegment<T> {
    type Envelope = AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.segment.envelope()
    }
}

impl<T> PointDistance for IndexedSegment<T> {
    fn distance_2(&self, point: &[f64; 2]) -> f64 {
        self.segment.distance_2(point)
    }
}

/// Índice R*-tree genérico sobre segmentos 2D (tubulações e linhas de sinal).
#[derive(Debug, Clone)]
pub struct SegmentIndex<T> {
    tree: RTree<IndexedSegment<T>>,
}

impl<T> Default for SegmentIndex<T> {
    fn default() -> Self {
        Self { tree: RTree::new() }
    }
}

impl<T> SegmentIndex<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bulk_load(items: Vec<IndexedSegment<T>>) -> Self {
        let valid: Vec<IndexedSegment<T>> = items
            .into_iter()
            .filter(|i| i.segment.is_finite())
            .collect();
        Self {
            tree: RTree::bulk_load(valid),
        }
    }

    pub fn len(&self) -> usize {
        self.tree.size()
    }

    pub fn is_empty(&self) -> bool {
        self.tree.size() == 0
    }

    /// Retorna segmentos cuja AABB intersecta a AABB do segmento consultado expandida por `tolerance`.
    pub fn intersecting_candidates(
        &self,
        segment: &Segment,
        tolerance: f64,
    ) -> Vec<&IndexedSegment<T>> {
        if !segment.is_finite() || !tolerance.is_finite() {
            return Vec::new();
        }
        let env = segment.aabb_with_padding(tolerance);
        self.tree.locate_in_envelope_intersecting(env).collect()
    }

    /// Retorna segmentos dentro da distância euclidiana `radius` de `query`.
    pub fn within_distance(&self, query: Point, radius: f64) -> Vec<&IndexedSegment<T>> {
        if !query.is_finite() || !radius.is_finite() || radius < 0.0 {
            return Vec::new();
        }
        self.tree
            .locate_within_distance(query.as_array(), radius * radius)
            .collect()
    }

    pub fn nearest(&self, query: Point) -> Option<&IndexedSegment<T>> {
        if !query.is_finite() {
            return None;
        }
        self.tree.nearest_neighbor(query.as_array())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spatial_index_nearest_and_radius_queries() {
        let idx = SpatialIndex::bulk_load(vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(100.0, 100.0),
            Point::new(f64::NAN, 5.0),
        ]);
        assert_eq!(idx.len(), 3);
        assert_eq!(
            idx.nearest(&Point::new(9.0, 1.0)),
            Some(&Point::new(10.0, 0.0))
        );
        assert_eq!(idx.nearest(&Point::new(f64::NAN, 0.0)), None);
        assert_eq!(idx.within_distance(&Point::new(5.0, 0.0), 6.0).len(), 2);
        assert_eq!(
            idx.locate_in_envelope(Point::new(-1.0, -1.0), Point::new(15.0, 5.0))
                .len(),
            2
        );
    }

    #[test]
    fn segment_index_finds_nearest_pipe_and_candidates() {
        let s1 = Segment::new(Point::new(0.0, 0.0), Point::new(100.0, 0.0));
        let s2 = Segment::new(Point::new(50.0, -20.0), Point::new(50.0, 20.0));
        let s3 = Segment::new(Point::new(500.0, 500.0), Point::new(600.0, 500.0));
        let index = SegmentIndex::bulk_load(vec![
            IndexedSegment::new(s1, "P1"),
            IndexedSegment::new(s2, "P2"),
            IndexedSegment::new(s3, "P3"),
        ]);

        let nearest = index
            .nearest(Point::new(50.0, 1.0))
            .expect("deve achar segmento");
        assert!(nearest.data == "P1" || nearest.data == "P2");

        let candidates = index.intersecting_candidates(&s1, 0.5);
        assert_eq!(candidates.len(), 2);
        assert!(candidates.iter().all(|c| c.data != "P3"));
    }
}
