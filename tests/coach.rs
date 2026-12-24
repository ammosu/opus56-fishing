//! 新手導覽：照提示做的人、手忙腳亂的人，第一條魚都要釣得到；沒開導覽時不能有任何影響
use bass::game::*;
fn first(seed: u64, style: Style) -> Option<f32> {
    let mut g = Game::new(seed); g.coach.start(0); let mut a = Auto::new(seed, style);
    for _ in 0..60 * 150 { let i = a.drive(&g, 1.0 / 60.0); g.update(1.0 / 60.0, &i); if g.count > 0 { return Some(g.time); } } None
}
fn all(style: Style) {
    let hs: Vec<_> = (1..=10).map(|s| std::thread::spawn(move || (s, first(s, style)))).collect();
    let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect(); println!("{style:?} 第一條魚上手（秒）{r:?}");
    assert!(r.iter().all(|x| x.1.is_some()), "有人釣不到第一條魚");
}
#[test] fn student() { all(Style::Student); }
#[test] fn clumsy() { all(Style::Clumsy); }
#[test] fn ends_and_restores() {
    let mut g = Game::new(3); g.coach.start(0); let mut a = Auto::new(3, Style::Student);
    for _ in 0..60 * 150 { let i = a.drive(&g, 1.0 / 60.0); g.update(1.0 / 60.0, &i); if !g.coach.on { break; } }
    assert!(!g.coach.on && g.coach.learned && g.coach.cue.is_none()); g.update(1.0 / 60.0, &Input::default()); assert!(!g.w.gentle);
    g.update(1.0 / 60.0, &Input { help: true, ..Default::default() }); assert!(g.coach.on && g.w.gentle, "按 H 要能重新開始");
}
