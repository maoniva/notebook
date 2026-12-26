use geometry::{Scale, Size};

use super::layers_off::{read_layer_kinds, read_layers_off};
use super::{
    BlocksLaidOutInAFrame, DefaultTextSize, SceneLines, SidebarsAtFirstLaunch, SystemFont,
    read_launch_time, set_once,
};
use crate::script::time_zone_steps::read_time_zone;
use crate::script::window_steps::{app_area_size, read_scale};
use crate::script::words::Values;

#[derive(Clone, Copy, Debug)]
pub(super) enum LaunchCondition {
    AppArea,
    LaunchedAt,
    DefaultTextSize,
    BlocksLaidOutInAFrame,
    SidebarsAtFirstLaunch,
    SystemFont,
    LayersOff,
    LayersOn,
    TimeZone,
}

impl SceneLines {
    pub(super) fn read_launch_condition(
        &mut self,
        condition: LaunchCondition,
        values: &mut Values<'_>,
    ) -> Result<(), String> {
        match condition {
            LaunchCondition::AppArea => {
                set_once(&mut self.app_area, read_app_area(values)?, "an app area")
            }
            LaunchCondition::LaunchedAt => set_once(
                &mut self.launched_at,
                read_launch_time(values)?,
                "a launch time",
            ),
            LaunchCondition::DefaultTextSize => set_once(
                &mut self.default_text_size,
                read_default_text_size(values)?,
                "a default text size",
            ),
            LaunchCondition::BlocksLaidOutInAFrame => set_once(
                &mut self.blocks_laid_out_in_a_frame,
                read_blocks_laid_out_in_a_frame(values)?,
                "how many blocks are laid out in a frame",
            ),
            LaunchCondition::TimeZone => {
                set_once(&mut self.time_zone, read_time_zone(values)?, "a time zone")
            }
            LaunchCondition::SystemFont => {
                values.exactly("stand-in")?;
                set_once(&mut self.system_font, SystemFont::StandIn, "a system font")
            }
            LaunchCondition::LayersOff => set_once(
                &mut self.layers_off,
                read_layers_off(values)?,
                "which layers are off",
            ),
            LaunchCondition::LayersOn => set_once(
                &mut self.layers_on,
                read_layer_kinds(values)?,
                "which layers are on",
            ),
            LaunchCondition::SidebarsAtFirstLaunch => set_once(
                &mut self.sidebars_at_first_launch,
                read_sidebars_at_first_launch(values)?,
                "the sidebars at first launch",
            ),
        }
    }
}

pub(super) fn read_app_area(values: &mut Values<'_>) -> Result<(Size, Scale), String> {
    let size = app_area_size(values)?;
    if !values.next_is("at") {
        return Ok((size, Scale(1.0)));
    }
    values.exactly("at")?;
    values.exactly("scale")?;
    Ok((size, read_scale(values)?))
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
