use interface_kit::DialogAnswer;

pub const CANCEL: u32 = 0;
pub const CONFIRM: u32 = 1;

pub const fn is_confirmed(answer: &DialogAnswer) -> bool {
    answer.button == CONFIRM
}
