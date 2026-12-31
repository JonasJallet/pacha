pub(crate) type Point = (f64, f64);

pub(crate) const UNDER_THE_SCREENS: i32 = 1;
const HEIGHT: i32 = 130;
const MARGIN: i32 = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

fn in_pixels(units: i32, height: i32) -> i32 {
    (f64::from(units * height) / 300.0).round() as i32
}

pub(crate) fn window_size(height: i32) -> (i32, i32) {
    (in_pixels(512, height), in_pixels(412, height))
}

pub(crate) fn usual_size() -> (i32, i32) {
    window_size(HEIGHT)
}

pub(crate) fn corner_edge(edge: i32, margin: i32, height: i32) -> i32 {
    edge + (in_pixels(80, height) - margin).min(in_pixels(66, height))
}

pub(crate) fn usual_corner(edge: i32) -> i32 {
    corner_edge(edge, MARGIN, HEIGHT)
}

pub(crate) fn beside((x, y): Point, (across, down): Point) -> Point {
    (x + across, y + down)
}

impl Rect {
    pub(crate) fn right(&self) -> i32 {
        self.x + self.width
    }

    pub(crate) fn bottom(&self) -> i32 {
        self.y + self.height
    }

    pub(crate) fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub(crate) fn at(&self, across: f64, down: f64) -> Point {
        (
            (f64::from(self.x) + f64::from(self.width) * across).round(),
            (f64::from(self.y) + f64::from(self.height) * down).round(),
        )
    }

    pub(crate) fn middle(&self) -> Point {
        self.at(0.5, 0.5)
    }

    pub(crate) fn body(&self) -> Point {
        self.at(0.5, 0.86)
    }

    pub(crate) fn holds(&self, (x, y): Point) -> bool {
        let across = f64::from(self.x)..f64::from(self.right());
        let down = f64::from(self.y)..f64::from(self.bottom());
        across.contains(&x) && down.contains(&y)
    }

    pub(crate) fn is_cat_inside(&self, screen: &Rect) -> bool {
        let empty = in_pixels(66, HEIGHT);
        self.x + empty >= screen.x
            && self.right() - empty <= screen.right()
            && self.y >= screen.y
            && self.bottom() <= screen.bottom()
    }

    pub(crate) fn is_near(&self, other: &Rect, most: i32) -> bool {
        (self.x - other.x).abs() <= most
            && (self.y - other.y).abs() <= most
            && (self.width - other.width).abs() <= most
            && (self.height - other.height).abs() <= most
    }
}
