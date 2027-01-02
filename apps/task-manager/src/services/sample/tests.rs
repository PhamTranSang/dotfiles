use super::{Instant, Sampler, Stat};

#[test]
fn reads_a_name_with_brackets() {
    let text = "42 (a) b (c)) S 7 42 42 0 -1 4 1 2 3 4 100 50 0 0 20 0 9 0 1234 5 6";
    let stat = Stat::parse(text).unwrap();
    assert_eq!(stat.name, "a) b (c)");
    assert_eq!((stat.state, stat.parent, stat.ticks), ('S', 7, 150));
    assert_eq!((stat.threads, stat.start), (9, 1234));
    assert!(Stat::parse("").is_none());
}

#[test]
fn finds_itself_working() {
    let mut sampler = Sampler::new();
    sampler.sample();
    let start = Instant::now();
    while start.elapsed().as_millis() < 400 {
        std::hint::black_box(0);
    }
    let (machine, processes) = sampler.sample();
    let me = std::process::id() as i32;
    let me = processes.iter().find(|process| process.id.pid == me);
    let me = me.expect("this process");
    // One busy thread of the machine.
    let one = 100.0 / machine.cores.len() as f64;
    assert!(me.cpu > one * 0.7, "{} of {one}", me.cpu);
    assert!(me.memory > 0 && me.disk.is_some());
    assert!(machine.cpu > one * 0.7 && machine.cpu <= 100.0);
    assert!(machine.memory.available < machine.memory.total);
}
