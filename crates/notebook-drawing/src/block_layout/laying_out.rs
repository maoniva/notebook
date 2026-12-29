use geometry::{whole_pixels_covering, whole_pixels_nearest, whole_pixels_u16};
use notebook_model::{Block, Formats, Kind, ListPlace};
use text_layout::{Fonts, Paragraph, StyledRange, TextStyle};

use super::{BlockLayout, KeptDrawing, Look, SpaceBelow};
use crate::theme::{DEFAULT_SIDE_MARGIN, KindTypography, Typography};
use crate::type_settings::TextLayoutEnvironment;

const BULLET: &str = "•";
const DASH: &str = "–";

/// Lays out a block in `environment`, with its type and spacing from the typography of the environment's settings.
///
/// The block is moved right and narrowed by its indent and, for a list item, by the step its list marker sits in.
///
/// A numbered item draws `list_place`'s number, which a block of another kind ignores, and a block that is not a
/// heading and has another item of its list after it has the space between list items below it. A body block at indent
/// 0 that is no section break starts its first line at the first line indent. Neither indent takes more than half the
/// width given to text.
///
/// A number wider than its step reaches left of the text. Where the room beside the text is narrower than the default
/// side margin, its item moves right by the part of the number that the default would have kept on the screen.
pub fn lay_out_block(
    fonts: &mut Fonts,
    block: &Block,
    list_place: ListPlace,
    environment: TextLayoutEnvironment,
) -> BlockLayout {
    let typography = Typography::of(environment.type_settings);
    let kind_typography = kind_typography(&typography, block.kind());
    let steps = u16::from(block.indent().get()) + u16::from(block.kind().is_list_item());
    let look = look_of(
        fonts,
        block,
        list_place.number,
        &typography,
        environment.text_width,
    );
    let indent = typography.indent_step * steps;
    let text_left = (indent + moved_right_for_number(&look, indent, &typography, environment))
        .min(environment.text_width / 2);
    let styled_ranges = styled_ranges(block);
    let first_line_indent = first_line_indent(fonts, block, kind_typography, environment);
    let paragraph = fonts.lay_out_paragraph(
        Paragraph {
            text: block.text(),
            styled_ranges: &styled_ranges,
            style: kind_typography.paragraph,
            first_line_indent,
        },
        environment.text_width - text_left,
    );
    BlockLayout {
        height_above_space_below: u32::from(kind_typography.space_above) + paragraph.height(),
        space_below: SpaceBelow {
            before_an_item_of_its_list: match block.kind() {
                Kind::LargeHeading | Kind::SmallHeading => kind_typography.space_below,
                _ => typography.space_between_list_items,
            },
            otherwise: kind_typography.space_below,
            item_follows: list_place.item_follows,
        },
        paragraph,
        look,
        text_left,
        text_top: kind_typography.space_above,
        text_width: environment.text_width - text_left,
        line_height: kind_typography.paragraph.line_height,
        text_size: kind_typography.paragraph.font_size,
        marker_gap: typography.marker_gap,
        checkbox_size: typography.checkbox_size,
        checkbox_border: typography.checkbox_border(),
        caret_width: typography.caret_width,
        narrow_room_beside_text: environment.narrow_room_beside_text,
        line_break_width: typography.line_break_width,
        kept_drawing: KeptDrawing::default(),
    }
}

fn moved_right_for_number(
    look: &Look,
    indent: u16,
    typography: &Typography,
    environment: TextLayoutEnvironment,
) -> u16 {
    let (Look::Numbered { marker, .. }, Some(room_beside_text)) =
        (look, environment.narrow_room_beside_text)
    else {
        return 0;
    };
    let reach = whole_pixels_covering(marker.width()) + u32::from(typography.marker_gap);
    whole_pixels_u16(reach.saturating_sub(u32::from(indent)))
        .min(DEFAULT_SIDE_MARGIN)
        .saturating_sub(room_beside_text)
}

fn look_of(
    fonts: &mut Fonts,
    block: &Block,
    list_number: Option<u32>,
    typography: &Typography,
    text_width: u16,
) -> Look {
    let mut marker = |text: &str| {
        fonts.lay_out_paragraph(
            Paragraph::plain(text, typography.body.paragraph),
            text_width,
        )
    };
    match block.kind() {
        Kind::Body if block.is_section_break() => Look::SectionBreak {
            divider_width: typography.section_break_width,
            divider_thickness: typography.section_break_thickness,
        },
        Kind::Body | Kind::LargeHeading | Kind::SmallHeading => Look::Text,
        Kind::Bullet => Look::BulletOrDash {
            marker: marker(BULLET),
        },
        Kind::Dash => Look::BulletOrDash {
            marker: marker(DASH),
        },
        Kind::Numbered => {
            let number = list_number.unwrap_or(1);
            Look::Numbered {
                number,
                marker: marker(&format!("{number}.")),
            }
        }
        Kind::Checkbox { checked } => Look::Checkbox { checked },
    }
}

fn first_line_indent(
    fonts: &mut Fonts,
    block: &Block,
    body: KindTypography,
    environment: TextLayoutEnvironment,
) -> u16 {
    let share = environment.type_settings.first_line_indent;
    let is_indented = share > 0
        && block.kind() == Kind::Body
        && block.indent().get() == 0
        && !block.is_section_break();
    if !is_indented {
        return 0;
    }
    let digits_wide = f64::from(share) / 10_000.0;
    let indent =
        whole_pixels_nearest(f64::from(fonts.digit_zero_width(body.paragraph)) * digits_wide);
    u16::try_from(indent)
        .unwrap_or(u16::MAX)
        .min(environment.text_width / 2)
}

const fn kind_typography(typography: &Typography, kind: Kind) -> KindTypography {
    match kind {
        Kind::LargeHeading => typography.large_heading,
        Kind::SmallHeading => typography.small_heading,
        Kind::Body | Kind::Bullet | Kind::Dash | Kind::Numbered | Kind::Checkbox { .. } => {
            typography.body
        }
    }
}

fn styled_ranges(block: &Block) -> Vec<StyledRange> {
    const STYLES: [(Formats, TextStyle); 5] = [
        (Formats::BOLD, TextStyle::BOLD),
        (Formats::ITALIC, TextStyle::ITALIC),
        (Formats::UNDERLINE, TextStyle::UNDERLINE),
        (Formats::STRIKETHROUGH, TextStyle::STRIKETHROUGH),
        (Formats::HIGHLIGHT, TextStyle::HIGHLIGHT),
    ];
    block
        .spans()
        .iter()
        .map(|span| StyledRange {
            range: span.start.get()..span.end.get(),
            style: STYLES
                .iter()
                .filter(|(format, _)| span.formats.contains(*format))
                .fold(TextStyle::PLAIN, |style, (_, text_style)| {
                    style.with(*text_style)
                }),
        })
        .collect()
}
