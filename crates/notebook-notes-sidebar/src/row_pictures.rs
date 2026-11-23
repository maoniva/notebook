use interface_kit::{Picture, PictureStep};

pub const CROSS: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(6.0, 6.0),
        PictureStep::LineTo(18.0, 18.0),
        PictureStep::MoveTo(18.0, 6.0),
        PictureStep::LineTo(6.0, 18.0),
    ],
};

pub const ARROW_TURNING_BACK: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(8.0, 4.0),
        PictureStep::LineTo(4.0, 8.0),
        PictureStep::LineTo(8.0, 12.0),
        PictureStep::MoveTo(4.0, 8.0),
        PictureStep::LineTo(14.0, 8.0),
        PictureStep::CubicTo(22.0, 8.0, 22.0, 20.0, 14.0, 20.0),
        PictureStep::LineTo(9.0, 20.0),
    ],
};

pub const TRASH: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(4.0, 6.0),
        PictureStep::LineTo(20.0, 6.0),
        PictureStep::MoveTo(9.0, 6.0),
        PictureStep::LineTo(9.0, 3.0),
        PictureStep::LineTo(15.0, 3.0),
        PictureStep::LineTo(15.0, 6.0),
        PictureStep::MoveTo(6.0, 6.0),
        PictureStep::LineTo(7.0, 21.0),
        PictureStep::LineTo(17.0, 21.0),
        PictureStep::LineTo(18.0, 6.0),
        PictureStep::MoveTo(10.0, 10.0),
        PictureStep::LineTo(10.0, 17.0),
        PictureStep::MoveTo(14.0, 10.0),
        PictureStep::LineTo(14.0, 17.0),
    ],
};
