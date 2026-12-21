use geometry::{Scale, Size};

use super::{
    BlocksLaidOutInAFrame, DefaultTextSize, SceneLines, SceneWord, SidebarsAtFirstLaunch,
    read_launch_time, set_once,
};
use crate::script::time_zone_steps::read_time_zone;
use crate::script::window_steps::app_area_size;
use crate::script::words::Values;

impl SceneLines {
    pub(super) fn read_launch_condition(
        &mut self,
        scene_word: SceneWord,
        values: &mut Values<'_>,
    ) -> Result<(), String> {
        match scene_word {
            SceneWord::AppArea => {
                set_once(&mut self.app_area, read_app_area(values)?, "an app area")
            }
            SceneWord::LaunchedAt => set_once(
                &mut self.launched_at,
                read_launch_time(values)?,
                "a launch time",
            ),
            SceneWord::DefaultTextSize => set_once(
                &mut self.default_text_size,
                read_default_text_size(values)?,
                "a default text size",
            ),
            SceneWord::BlocksLaidOutInAFrame => set_once(
                &mut self.blocks_laid_out_in_a_frame,
                read_blocks_laid_out_in_a_frame(values)?,
                "how many blocks are laid out in a frame",
            ),
            SceneWord::TimeZone => {
                set_once(&mut self.time_zone, read_time_zone(values)?, "a time zone")
            }
            SceneWord::SidebarsAtFirstLaunch => set_once(
                &mut self.sidebars_at_first_launch,
                read_sidebars_at_first_launch(values)?,
                "the sidebars at first launch",
            ),
            _ => Err(format!(
                "{scene_word:?} is not a scene line that sets the launch"
            )),
        }
    }
}

fn read_app_area(values: &mut Values<'_>) -> Result<(Size, Scale), String> {
    let size = app_area_size(values)?;
    if !values.next_is("at") {
        return Ok((size, Scale(1.0)));
    }
    values.exactly("at")?;
    values.exactly("scale")?;
    let scale: f32 = values.number("a scale, in device pixels to a pixel")?;
    if scale.is_nan() || scale <= 0.0 {
        return Err(format!("a scale is above 0, and {scale} is not"));
    }
    Ok((size, Scale(scale)))
}

fn read_default_text_size(values: &mut Values<'_>) -> Result<DefaultTextSize, String> {
    if values.next_is("of") {
        values.exactly("of")?;
        values.exactly("the")?;
        values.exactly("app")?;
        return Ok(DefaultTextSize::TheApps);
    }
    Ok(DefaultTextSize::Pixels(
        values.number("a whole number of pixels, or \"of the app\"")?,
    ))
}

fn read_blocks_laid_out_in_a_frame(
    values: &mut Values<'_>,
) -> Result<BlocksLaidOutInAFrame, String> {
    if values.next_is("of") {
        values.exactly("of")?;
        values.exactly("the")?;
        values.exactly("app")?;
        return Ok(BlocksLaidOutInAFrame::TheApps);
    }
    Ok(BlocksLaidOutInAFrame::Blocks(
        values.number("a whole number of blocks, or \"of the app\"")?,
    ))
}

fn read_sidebars_at_first_launch(values: &mut Values<'_>) -> Result<SidebarsAtFirstLaunch, String> {
    if values.next_is("closed") {
        values.exactly("closed")?;
        return Ok(SidebarsAtFirstLaunch::Closed);
    }
    values.exactly("of")?;
    values.exactly("the")?;
    values.exactly("app")?;
    Ok(SidebarsAtFirstLaunch::TheApps)
}
