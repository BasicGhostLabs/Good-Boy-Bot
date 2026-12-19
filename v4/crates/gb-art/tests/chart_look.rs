#[test]
fn draws_a_chart() {
    let bars: Vec<(String, i64)> = (0..30).map(|i| (format!("12/{:02}", i + 1), (i * 37 % 90) as i64 + 5)).collect();
    let png = gb_art::chart::bars("Messages per day", "last 30 days · 1,234 in all", &bars, "#38bdf8").expect("png");
    assert!(png.len() > 1000);
    if let Ok(dir) = std::env::var("CHART_OUT") {
        std::fs::write(format!("{dir}/chart.png"), png).unwrap();
    }
}
