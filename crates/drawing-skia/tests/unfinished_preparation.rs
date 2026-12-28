use drawing_skia::{CardChoice, RendererPreparation};

const STAT_FIELDS_BETWEEN_NAME_AND_FLAGS: usize = 6;
const THREAD_IS_EXITING: u32 = 0x4;

fn threads_not_ending() -> usize {
    std::fs::read_dir("/proc/self/task")
        .expect("Linux lists the program's threads")
        .filter_map(|thread| std::fs::read_to_string(thread.ok()?.path().join("stat")).ok())
        .filter(|stat| {
            let (_, after_the_name) = stat.rsplit_once(") ").expect("the thread has a name");
            let flags: u32 = after_the_name
                .split(' ')
                .nth(STAT_FIELDS_BETWEEN_NAME_AND_FLAGS)
                .and_then(|flags| flags.parse().ok())
                .expect("the thread has flags");
            flags & THREAD_IS_EXITING == 0
        })
        .count()
}

#[test]
fn a_preparation_dropped_unfinished_leaves_no_thread_running() {
    let threads_before = threads_not_ending();

    drop(RendererPreparation::start(CardChoice::SoftwareDriver, None));

    assert_eq!(threads_not_ending(), threads_before);
    RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .finish()
        .expect("the software driver, whose loading the wait is for, is there");
}
