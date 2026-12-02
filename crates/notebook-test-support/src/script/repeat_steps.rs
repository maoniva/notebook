use crate::script::steps::{InputStep, Step, read_step};
use crate::script::words::Values;

pub fn read_repeat(values: &mut Values) -> Result<Step, String> {
    let steps = read_steps_to_repeat(values)?;
    if !steps.contains(&Step::Input(InputStep::Refresh)) {
        return Err("the steps to repeat need a refresh, or the repeat never ends".to_owned());
    }
    Ok(Step::RepeatUntilNoFrame(steps))
}

pub fn read_repeat_rounds(values: &mut Values) -> Result<Step, String> {
    let rounds = values.number("a whole number of rounds")?;
    values.exactly("times")?;
    Ok(Step::RepeatRounds(rounds, read_steps_to_repeat(values)?))
}

fn read_steps_to_repeat(values: &mut Values) -> Result<Vec<Step>, String> {
    let rest = values.rest();
    let mut parts = rest.split(|word| !word.quoted && word.text == ",");
    if parts.next().is_none_or(|before| !before.is_empty()) {
        return Err("expected a comma, then the steps to repeat".to_owned());
    }
    let mut steps = Vec::new();
    for step_words in parts {
        let step = read_step(step_words).unwrap_or_else(|| {
            Err(format!(
                "expected a step to repeat, but found \"{}\"",
                step_words
                    .iter()
                    .map(|word| word.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            ))
        })?;
        if matches!(step, Step::RepeatUntilNoFrame(_) | Step::RepeatRounds(..)) {
            return Err("a repeat cannot hold another repeat".to_owned());
        }
        steps.push(step);
    }
    Ok(steps)
}
