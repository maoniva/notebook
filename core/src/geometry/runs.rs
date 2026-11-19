use std::ops::Range;

use parley::{Affinity, BoundingBox, Cluster, ClusterSide, Cursor};

use super::SelectionRect;
use crate::layout::TextLayout;

pub struct Segment {
    pub area: BoundingBox,
    pub rtl: bool,
    pub has_start: bool,
    pub has_end: bool,
}

pub struct Span {
    pub bytes: Range<usize>,
    pub container: f64,
    pub continues: bool,
}

pub fn segments(layout: &TextLayout, span: &Span) -> Vec<Segment> {
    let bytes = span.bytes.clone();
    let mut found = Vec::new();
    if bytes.is_empty() {
        return found;
    }
    let rtl = layout.is_rtl();
    let count = layout.len();
    for (index, line) in layout.lines().enumerate() {
        let line_bytes = line.text_range();
        if line_bytes.end <= bytes.start || line_bytes.start >= bytes.end {
            continue;
        }
        let metrics = line.metrics();
        let top = f64::from(metrics.block_min_coord.min(metrics.content_block_min_coord));
        let bottom = f64::from(metrics.block_max_coord.max(metrics.content_block_max_coord));
        let mut x = f64::from(metrics.offset + metrics.inline_min_coord);
        let mut open: Option<Segment> = None;
        let first = found.len();
        for run in line.runs() {
            let rtl = run.is_rtl();
            for cluster in run.visual_clusters() {
                let advance = f64::from(cluster.advance());
                let text = cluster.text_range();
                let selected = text.start >= bytes.start && text.start < bytes.end;
                let joins = open.as_ref().is_some_and(|segment| segment.rtl == rtl && (segment.area.x1 - x).abs() < 0.01);
                if !selected || !joins {
                    found.extend(open.take());
                }
                if selected {
                    let segment = open.get_or_insert(Segment {
                        area: BoundingBox::new(x, top, x, bottom),
                        rtl,
                        has_start: false,
                        has_end: false,
                    });
                    segment.area.x1 = x + advance;
                    segment.has_start |= text.contains(&bytes.start);
                    segment.has_end |= text.start < bytes.end && text.end >= bytes.end;
                }
                x += advance;
            }
        }
        found.extend(open);
        let line_segments = &mut found[first..];
        let after = line_bytes.end < bytes.end || (span.continues && index + 1 == count);
        let before = line_bytes.start > bytes.start;
        if after {
            extend(line_segments, rtl, span.container);
        }
        if before {
            extend(line_segments, !rtl, span.container);
        }
    }
    found
}

fn extend(segments: &mut [Segment], leftward: bool, container: f64) {
    match leftward {
        true => {
            if let Some(segment) = segments.iter_mut().min_by(|a, b| a.area.x0.total_cmp(&b.area.x0)) {
                segment.area.x0 = 0.0;
            }
        }
        false => {
            if let Some(segment) = segments.iter_mut().max_by(|a, b| a.area.x1.total_cmp(&b.area.x1)) {
                segment.area.x1 = container;
            }
        }
    }
}

pub fn newline(layout: &TextLayout, width: f64, has_start: bool) -> Segment {
    let rtl = layout.is_rtl();
    let edge = Cursor::from_byte_index(layout, layout.text_len(), Affinity::Upstream).geometry(layout, 0.0);
    let x0 = if rtl { edge.x0 - width } else { edge.x0 };
    Segment {
        area: BoundingBox::new(x0, edge.y0, x0 + width, edge.y1),
        rtl,
        has_start,
        has_end: false,
    }
}

pub fn mark_ends(rects: &mut [SelectionRect]) {
    if !rects.iter().any(|rect| rect.contains_start)
        && let Some(first) = rects.first_mut()
    {
        first.contains_start = true;
    }
    if !rects.iter().any(|rect| rect.contains_end)
        && let Some(last) = rects.last_mut()
    {
        last.contains_end = true;
    }
}

pub fn boundary_x(layout: &TextLayout, byte: usize, upstream: bool) -> Option<f64> {
    let [before, after] = Cursor::from_byte_index(layout, byte, Affinity::Downstream).logical_clusters(layout);
    let (before, after) = (before?, after?);
    if before.is_rtl() == after.is_rtl() || before.line().text_range() != after.line().text_range() || after.is_hard_line_break() {
        return None;
    }
    let cluster = if upstream { before } else { after };
    let offset = f64::from(cluster.visual_offset()?);
    let at_right = cluster.is_rtl() != upstream;
    Some(if at_right { offset + f64::from(cluster.advance()) } else { offset })
}

pub fn hit(layout: &TextLayout, x: f32, y: f32) -> Cursor {
    let fallback = Cursor::from_point(layout, x, y);
    let Some((cluster, side)) = Cluster::from_point(layout, x, y) else {
        return fallback;
    };
    if cluster.is_rtl() == layout.is_rtl() {
        return fallback;
    }
    let Some(left) = cluster.visual_offset() else {
        return fallback;
    };
    let right_side = side == ClusterSide::Right;
    let edge = if right_side { left + cluster.advance() } else { left };
    let probe = if right_side { edge + 0.5 } else { edge - 0.5 };
    match Cluster::from_point_exact(layout, probe, y) {
        Some((neighbour, _)) if neighbour.is_rtl() == layout.is_rtl() && neighbour.line().text_range() == cluster.line().text_range() => {
            let range = neighbour.text_range();
            match !right_side == neighbour.is_rtl() {
                true => Cursor::from_byte_index(layout, range.start, Affinity::Downstream),
                false => Cursor::from_byte_index(layout, range.end, Affinity::Upstream),
            }
        }
        None if right_side == layout.is_rtl() => Cursor::from_byte_index(layout, cluster.line().text_range().start, Affinity::Downstream),
        _ => fallback,
    }
}
