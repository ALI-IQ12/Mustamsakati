// Deliberately shared by the two Rust versions on the same CI host. Measures
// dispatch through producing preview pixels (not Android rendering or display).
use anyhow::Result;
use mustamsakati::{
    app::{stamp, App},
    views,
};
use std::{fs, time::Instant};
fn bench(app: &mut App, tag: &str, values: &[&str]) -> Result<()> {
    let mut times = Vec::new();
    for &v in values {
        let start = Instant::now();
        app.event(tag, v)?;
        std::hint::black_box(views::tree(app)?);
        times.push(start.elapsed().as_micros());
    }
    times.sort_unstable();
    println!(
        "PERF {} {} median_us={} max_us={} n={}",
        env!("CARGO_PKG_VERSION"),
        tag,
        times[times.len() / 2],
        times.last().unwrap(),
        times.len()
    );
    Ok(())
}
#[test]
fn repeat_card_and_sheet_changes() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("compare-{}-{}", stamp(), std::process::id()));
    fs::create_dir_all(&dir)?;
    let mut a = App::load(&dir)?;
    a.event("democards", "")?;
    a.event(&format!("quickedit:{},0", a.lib.docs[0].id), "")?;
    a.event("preset:2", "")?;
    bench(
        &mut a,
        "slider:0",
        &[
            "15", "30", "45", "65", "78", "82", "73", "49", "20", "50", "61", "59", "75",
        ],
    )?;
    a.event("apply", "")?;
    a.event("preview", "")?;
    bench(
        &mut a,
        "slider:7",
        &["22", "45", "67", "76", "35", "21", "42"],
    )?;
    a.event("back", "")?;
    bench(&mut a, "directsave", &["", "", ""])?;
    fs::remove_dir_all(dir)?;
    Ok(())
}
