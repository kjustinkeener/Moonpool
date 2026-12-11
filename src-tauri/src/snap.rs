//! Edge snapping for the main window, and the remembered edge or corner.
//!
//! A dragged window sticks to a work-area edge it comes near; the edges it is dropped on,
//! or past, are saved as its anchor and it always ends up wholly inside the area. Only a drag changes the anchor: any other move
//! or resize (restore, pane collapse, zoom, something Windows did) puts the window
//! back on it.

use serde::{Deserialize, Serialize};

/// How close, in logical pixels, a dragged edge must come to snap.
pub const SNAP_PX: f64 = 20.0;

/// Which side of one axis the window is held to: `Near` is left or top.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Near,
    Far,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub x: Option<Side>,
    pub y: Option<Side>,
}

/// One axis of a rect, in physical pixels.
#[derive(Clone, Copy)]
pub struct Span {
    pub start: i32,
    pub len: i32,
}

/// The side of `area` that `win` is within `reach` pixels of; the nearer one if both.
pub fn side_of(win: Span, area: Span, reach: i32) -> Option<Side> {
    let near = (win.start - area.start).abs();
    let far = (area.start + area.len - win.start - win.len).abs();
    match (near <= reach, far <= reach) {
        (true, true) if far < near => Some(Side::Far),
        (true, _) => Some(Side::Near),
        (false, true) => Some(Side::Far),
        _ => None,
    }
}

/// The side a dropped `win` belongs to: within `reach` of it, or hanging past it.
pub fn dropped_on(win: Span, area: Span, reach: i32) -> Option<Side> {
    let near = win.start - area.start;
    let far = area.start + area.len - win.start - win.len;
    (near.min(far) <= reach).then_some(if far < near { Side::Far } else { Side::Near })
}

/// `win` pulled flush to an edge of `area` it is within `reach` of, else where it is.
pub fn magnet(win: Span, area: Span, reach: i32) -> i32 {
    match side_of(win, area, reach) {
        Some(side) => place(Some(side), win, area),
        None => win.start,
    }
}

/// Where `win` starts when held to `side`. An unheld axis stays put, pulled inside
/// `area`; a window longer than the area sits at its start.
pub fn place(side: Option<Side>, win: Span, area: Span) -> i32 {
    let far = (area.start + area.len - win.len).max(area.start);
    match side {
        Some(Side::Near) => area.start,
        Some(Side::Far) => far,
        None => win.start.clamp(area.start, far),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Span = Span {
        start: 0,
        len: 1000,
    };

    fn win(start: i32) -> Span {
        Span { start, len: 300 }
    }

    #[test]
    fn snaps_only_within_reach() {
        assert_eq!(side_of(win(15), AREA, 20), Some(Side::Near));
        assert_eq!(side_of(win(690), AREA, 20), Some(Side::Far));
        assert_eq!(side_of(win(-12), AREA, 20), Some(Side::Near));
        assert_eq!(side_of(win(200), AREA, 20), None);
    }

    #[test]
    fn a_drop_past_an_edge_belongs_to_it() {
        assert_eq!(dropped_on(win(-200), AREA, 20), Some(Side::Near));
        assert_eq!(dropped_on(win(900), AREA, 20), Some(Side::Far));
        assert_eq!(dropped_on(win(200), AREA, 20), None);
    }

    #[test]
    fn a_drag_sticks_near_an_edge_but_can_leave_the_area() {
        assert_eq!(magnet(win(-12), AREA, 20), 0);
        assert_eq!(magnet(win(710), AREA, 20), 700);
        assert_eq!(magnet(win(-200), AREA, 20), -200);
    }

    #[test]
    fn places_on_the_held_side_or_inside_the_area() {
        assert_eq!(place(Some(Side::Near), win(500), AREA), 0);
        assert_eq!(place(Some(Side::Far), win(500), AREA), 700);
        assert_eq!(place(None, win(900), AREA), 700);
        assert_eq!(place(None, win(200), AREA), 200);
        let long = Span {
            start: 50,
            len: 1200,
        };
        assert_eq!(place(Some(Side::Far), long, AREA), 0);
    }
}
