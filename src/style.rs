use crate::{Point, grid::PITCH};

/**************************************************************************************************/

/// How often to go over each row of pixels: a single pass with such a thin marker leaves only specks.
const PASSES: usize = 10;

/// How much thickness, in the note's units, makes a pixel.
const UNITS_PER_PIXEL: f64 = 100.0;

/// Even, so that lines that start in the middle of a cell align too.
const DASHES_PER_CELL: f64 = 2.0;
const DOTS_PER_CELL: f64 = 4.0;

/// How much of the distance between dashes they fill.
const DASH_SHARE: f64 = 0.6;

/// The most pixels at which there is still enough space between that many.
const MAX_DASH_THICKNESS: f64 = 12.0;
const MAX_DOT_THICKNESS: f64 = 8.0;

/// The distance between the two halves of a double line, relative to their thickness.
const DOUBLE_GAP: f64 = 2.0;

/**************************************************************************************************/

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Solid,
    Dashed,
    Dotted,
    Double,
}

/**************************************************************************************************/

/// Bars to fill, by where they are along the line and across it.
#[derive(Clone, Copy)]
struct Bar {
    start: f64,
    end: f64,
    top: f64,
}

/**************************************************************************************************/

/// The left, top, right and bottom of the bars that make up a horizontal or vertical line; none if it is
/// solid.
pub fn bars(line: [Point; 2], style: Style, thickness: f64) -> Vec<[f64; 4]> {
    let rows = rows(thickness);

    split(line, style, rows)
        .into_iter()
        .map(|bar| {
            if is_horizontal(line) {
                [bar.start, bar.top, bar.end, bar.top + rows]
            } else {
                [bar.top, bar.start, bar.top + rows, bar.end]
            }
        })
        .collect()
}

/**************************************************************************************************/

/// The path of a single stroke that looks like several bars, for a horizontal or vertical line.
///
/// The note app cannot leave gaps in a stroke, but the thinnest marker only leaves a few specks where it
/// passes once. So it goes over the bars until they are black and crosses the gaps a single time.
pub fn draw(line: [Point; 2], style: Style, thickness: f64) -> Vec<Point> {
    if style == Style::Solid {
        return line.to_vec();
    }

    let rows = rows(thickness);
    let across = if is_horizontal(line) {
        line[0].y
    } else {
        line[0].x
    };
    let mut path = Vec::new();

    for bar in split(line, style, rows) {
        // Enters and leaves in the middle, for the shortest way between bars.
        let middle = |x| Point { x, y: across.round() };

        if style != Style::Double {
            path.push(middle(bar.start));
        }

        fill(bar, rows as usize, &mut path);

        if style != Style::Double {
            path.extend([bar.start, bar.end].map(middle));
        }
    }

    if !is_horizontal(line) {
        path.iter_mut().for_each(|p| *p = flip(*p));
    }

    path
}

/**************************************************************************************************/

fn is_horizontal(line: [Point; 2]) -> bool { line[0].y == line[1].y }

/**************************************************************************************************/

fn flip(p: Point) -> Point { Point { x: p.y, y: p.x } }

/**************************************************************************************************/

/// How many pixels thick to draw a bar.
fn rows(thickness: f64) -> f64 { (thickness / UNITS_PER_PIXEL).round().max(2.0) }

/**************************************************************************************************/

/// The bars of a line, as if it was horizontal.
fn split(line: [Point; 2], style: Style, rows: f64) -> Vec<Bar> {
    let [a, b] = if is_horizontal(line) {
        line
    } else {
        line.map(flip)
    };
    let (start, end) = (a.x.min(b.x), a.x.max(b.x));
    let length = end - start;

    let top = (a.y - (rows - 1.0) / 2.0).round();

    let bar = |from: f64, to: f64| Bar {
        start: (start + from).round(),
        end: (start + to).round(),
        top,
    };

    match style {
        Style::Solid => Vec::new(),
        Style::Dashed => {
            let (period, middles) = middles(length, DASHES_PER_CELL, rows / MAX_DASH_THICKNESS);
            let half = period * DASH_SHARE / 2.0;
            let clip = |at: f64| at.clamp(0.0, length);
            middles.map(|at| bar(clip(at - half), clip(at + half))).collect()
        }
        Style::Dotted => {
            let (_, middles) = middles(length, DOTS_PER_CELL, rows / MAX_DOT_THICKNESS);

            middles
                .map(|at| bar(at - rows / 2.0, at - rows / 2.0))
                .map(|dot| Bar { end: dot.start + rows, ..dot })
                .collect()
        }
        Style::Double => {
            let apart = (rows * (1.0 + DOUBLE_GAP) / 2.0).round();
            [top - apart, top + apart].map(|top| Bar { top, ..bar(0.0, length) }).to_vec()
        }
    }
}

/**************************************************************************************************/

/// The distance between dashes or dots, and where their middles are along a line.
///
/// There is one on each end of the line. As those are on the grid and the distance is a fraction of a cell,
/// lines next to each other align, however thick. Those `too_thick` for the distance by some factor only
/// have every second one, or fourth and so on.
fn middles(length: f64, per_cell: f64, too_thick: f64) -> (f64, impl Iterator<Item = f64>) {
    let halvings = too_thick.max(1.0).log2().ceil();
    let wanted = PITCH / per_cell * halvings.exp2();
    let count = (length / wanted).round().max(1.0);
    let period = length / count;

    (period, (0..=count as usize).map(move |i| i as f64 * period))
}

/**************************************************************************************************/

/// Goes back and forth over a bar; begins and ends at its start.
fn fill(bar: Bar, rows: usize, path: &mut Vec<Point>) {
    for row in 0..rows {
        let y = bar.top + row as f64;

        for pass in 0..PASSES {
            let (from, to) = if pass % 2 == 0 {
                (bar.start, bar.end)
            } else {
                (bar.end, bar.start)
            };

            path.extend([from, to].map(|x| Point { x, y }));

            // The marker leaves a dot every few pixels of its path. Steps back of varying lengths keep
            // the dots of all passes from ending up in the same places.
            let back = ((pass / 2 + row) % 4) as f64;

            if back > 0.0 {
                let x = to + back.min(bar.end - bar.start) * (from - to).signum();
                path.extend([x, to].map(|x| Point { x, y }));
            }
        }
    }
}

/**************************************************************************************************/

#[cfg(test)]
mod tests {
    use super::*;

    const THICKNESS: f64 = 400.0;

    fn horizontal(length: f64) -> [Point; 2] {
        [
            Point { x: 52.0, y: 109.0 },
            Point { x: 52.0 + length, y: 109.0 },
        ]
    }

    /// How many times the path passes over the middle of a pixel, from one column to the next.
    fn crossings(path: &[Point], x: f64) -> usize {
        path.windows(2)
            .filter(|p| p[0].x.min(p[1].x) < x && x < p[0].x.max(p[1].x))
            .count()
    }

    /// Lengths of the runs of columns that are filled or crossed once.
    fn runs(path: &[Point], length: usize) -> Vec<(bool, usize)> {
        let mut runs: Vec<(bool, usize)> = Vec::new();

        for i in 0..length {
            let crossings = crossings(path, 52.5 + i as f64);
            assert!(crossings == 1 || crossings > PASSES);

            match runs.last_mut() {
                Some((is_filled, count)) if *is_filled == (crossings > 1) => *count += 1,
                _ => runs.push((crossings > 1, 1)),
            }
        }

        runs
    }

    #[test]
    fn dashes_reach_both_ends_with_gaps_crossed_once() {
        for length in [30, 59, 118, 590, 1770] {
            for style in [Style::Dashed, Style::Dotted] {
                let path = draw(horizontal(length as f64), style, THICKNESS);
                let runs = runs(&path, length);

                assert!(runs.len() >= 3, "{style:?} {length}: {runs:?}");
                assert!(runs[0].0 && runs[runs.len() - 1].0);
            }
        }
    }

    /// The middles of the bars, from the start of the line; those at its ends are cut off there.
    fn filled(path: &[Point], length: usize) -> Vec<f64> {
        let mut at = 0;
        let mut middles = Vec::new();

        for (is_filled, count) in runs(path, length) {
            if is_filled {
                middles.push(at as f64 + count as f64 / 2.0);
            }

            at += count;
        }

        middles
    }

    #[test]
    fn thickness_does_not_move_dashes() {
        for style in [Style::Dashed, Style::Dotted] {
            let [thin, thick, thicker] =
                [300.0, 700.0, 1600.0].map(|t| filled(&draw(horizontal(590.0), style, t), 590));

            assert_eq!(thin.len(), thick.len());
            assert!(thin.iter().zip(&thick).all(|(a, b)| (a - b).abs() <= 3.0));
            assert!(thicker.len() < thin.len());
            assert!(thicker.iter().all(|a| thin.iter().any(|b| (a - b).abs() <= 5.0)));
        }
    }

    #[test]
    fn double_line_is_symmetric_and_open() {
        let path = draw(horizontal(590.0), Style::Double, THICKNESS);
        let mut rows: Vec<_> = path.iter().map(|p| p.y as i32).collect();
        rows.dedup();

        assert_eq!(rows, [102, 103, 104, 105, 114, 115, 116, 117]);

        let hops = path.windows(2).filter(|p| (p[1].y - p[0].y).abs() > 1.0);
        assert_eq!(hops.count(), 1);
    }

    #[test]
    fn vertical_lines_are_the_same_but_flipped() {
        let [a, b] = horizontal(590.0);
        let flip = |p: Point| Point { x: p.y, y: p.x };

        for style in [Style::Dashed, Style::Dotted, Style::Double] {
            let flipped: Vec<_> = draw([a, b], style, THICKNESS).into_iter().map(flip).collect();
            assert_eq!(draw([flip(b), flip(a)], style, THICKNESS), flipped);
        }
    }
}

/**************************************************************************************************/
