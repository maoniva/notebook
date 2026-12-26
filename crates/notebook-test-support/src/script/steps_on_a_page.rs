use host_test_apps::ControlsPage;
use stored_images::StoredImages;

use crate::script::controls_run::ControlsRun;
use crate::script::scene::Scene;
use crate::script::{Failure, StepOrStart, caught};

pub(super) fn take_steps_on_a_page(
    scene: &Scene,
    page: ControlsPage,
    stored_images: &StoredImages,
    first_line: usize,
    steps: &[(usize, StepOrStart)],
) -> Result<(), Failure> {
    let several_hosts = scene.hosts.len() > 1;
    for host in &scene.hosts {
        let mut run = ControlsRun::start(scene, page, *host, stored_images);
        let mut last_line = first_line;
        let on_host = |message: String| {
            if several_hosts {
                format!("on {}: {message}", host.words())
            } else {
                message
            }
        };
        for (line, step) in steps {
            let StepOrStart::Step(step, _) = step else {
                unreachable!("only the first entry starts the run");
            };
            last_line = *line;
            caught(|| run.take(step)).map_err(|message| Failure {
                line: *line,
                message: on_host(message),
            })?;
        }
        caught(|| run.finish()).map_err(|message| Failure {
            line: last_line,
            message: on_host(format!("after the last step, {message}")),
        })?;
    }
    Ok(())
}
