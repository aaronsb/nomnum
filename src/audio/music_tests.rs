//! Tests of the tunes, the director, the ambience and the reflect cue.

use super::ambience::{Ambience, Counts};
use super::director::{Plan, Rng, Section, params};
use super::music::{self, Music, MusicCmd, Now};
use super::synth::{self, RENDER_RATE};
use super::tunes::{Loop, POOL, TITLE};
use super::{Sfx, Track};

/// A low rate for long simulated runs; the timing logic is the same.
const FAST_RATE: u32 = 8_000;

fn every_tune() -> Vec<(&'static str, MusicCmd, &'static Loop)> {
    let mut v = vec![("title", MusicCmd::Play(Track::Title), &TITLE)];
    for (n, l) in POOL.iter().enumerate() {
        v.push((l.name, MusicCmd::Loop(n), *l));
    }
    v
}

fn peak(b: &[f32]) -> f32 {
    b.iter().fold(0.0f32, |m, x| m.max(x.abs()))
}

fn rms(b: &[f32]) -> f32 {
    (b.iter().map(|x| x * x).sum::<f32>() / b.len().max(1) as f32).sqrt()
}

fn fnv(b: &[f32]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for s in b {
        for byte in s.to_bits().to_le_bytes() {
            h = (h ^ byte as u64).wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

/// Seconds in one pass of a tune, calm.
fn pass_secs(l: &Loop) -> f32 {
    l.bars as f32 * 16.0 * 60.0 / (l.bpm * 4.0)
}

#[test]
fn tunes_are_well_formed() {
    assert!(POOL.len() >= 8);
    for (name, _, l) in every_tune() {
        let total: usize = l.lead.iter().map(|&(_, n)| n as usize).sum();
        assert_eq!(total, l.bars * 16, "{name} lead length");
        // Every bar line falls between two notes.
        let mut at = 0;
        let mut starts = vec![];
        for &(_, n) in l.lead {
            starts.push(at);
            at += n as usize;
        }
        for bar in 0..l.bars {
            assert!(starts.contains(&(bar * 16)), "{name} bar {bar}");
        }
        assert_eq!(l.chords.len(), l.bars, "{name}");
        assert!((8..=16).contains(&l.bars), "{name}");
        assert_eq!(l.bass.len(), 16, "{name}");
        assert!(l.bass.bytes().all(|b| b"rotf.".contains(&b)), "{name}");
        assert!(l.drums.iter().all(|d| d.len() == 16), "{name}");
        assert!((100.0..=140.0).contains(&l.bpm), "{name}");
        assert!((0.0..0.4).contains(&l.swing), "{name}");
        assert!(
            l.lead
                .iter()
                .all(|&(m, _)| m == 0 || (60..=96).contains(&m))
        );
    }
}

/// Checksums of the title and the first three level tunes as the
/// operator approved them, before the director existed.
#[test]
fn existing_tunes_unchanged() {
    // Goldens re-captured when the tune lead was softened (4 dB down, wider
    // duty, one-pole low-pass): the tunes changed on purpose. Effects, steps,
    // ambience and the reflect cue are pinned elsewhere and did not move.
    let gold = [
        (
            MusicCmd::Play(Track::Title),
            "079c6ccda61f81c0",
            "b387ea7cb2ebf722",
        ),
        (MusicCmd::Loop(0), "a41c4cbd5fdf884b", "db8df63dcc85004d"),
        (MusicCmd::Loop(1), "a7cb2c26d919305d", "e931fec84e956b0b"),
        (MusicCmd::Loop(2), "2cf7540bb2388fd1", "554e8caece77eae8"),
    ];
    for (cmd, calm, hurry) in gold {
        assert_eq!(fnv(&music::render(cmd, false, 2)), calm, "{cmd:?} calm");
        assert_eq!(fnv(&music::render(cmd, true, 2)), hurry, "{cmd:?} hurry");
    }
}

/// A lead note as the tunes played it before the softening: duty as the
/// tune writes it, level 0.28, no filter.
fn old_lead(f: f32, duty: f32, len: u32) -> Vec<f32> {
    let mut v = music::MVoice::IDLE;
    v.start(synth::Wave::Pulse, f, f, duty, 0.28, len);
    (0..len).map(|_| v.next(RENDER_RATE as f32)).collect()
}

fn new_lead(f: f32, duty: f32, len: u32) -> Vec<f32> {
    let mut v = music::MVoice::IDLE;
    v.start_lead(f, duty, len);
    (0..len).map(|_| v.next(RENDER_RATE as f32)).collect()
}

fn energy(b: &[f32]) -> f32 {
    b.iter().map(|x| x * x).sum::<f32>()
}

/// Energy of the first difference: it weights the highs, which is what
/// makes a pulse sound harsh.
fn diff_energy(b: &[f32]) -> f32 {
    b.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>()
}

#[test]
fn the_lead_is_softer_than_it_was() {
    for duty in [0.125, 0.25, 0.5] {
        for f in [880.0, 440.0] {
            let len = RENDER_RATE / 2;
            let (old, new) = (old_lead(f, duty, len), new_lead(f, duty, len));
            // Skip the guard ramps at the ends of the note.
            let (o, n) = (&old[2000..old.len() - 2000], &new[2000..new.len() - 2000]);
            assert!(
                peak(n) < peak(o) * 0.75,
                "duty {duty} f {f}: peak {} vs {}",
                peak(n),
                peak(o)
            );
            // The share of the energy that is high-frequency, new over old.
            let share = (diff_energy(n) / energy(n)) / (diff_energy(o) / energy(o));
            assert!(
                share < 0.5,
                "duty {duty} f {f}: high-frequency share {share}"
            );
        }
    }
}

#[test]
fn tunes_render_sanely() {
    for (name, cmd, _) in every_tune() {
        for hurry in [false, true] {
            let b = music::render(cmd, hurry, 1);
            assert!(b.iter().all(|x| x.is_finite()), "{name}");
            let p = peak(&b);
            assert!(p > 0.05 && p <= 1.0, "{name} peak {p}");
        }
    }
}

#[test]
fn tunes_mix_under_effects() {
    for (name, cmd, _) in every_tune() {
        let mut s = synth::Synth::new(RENDER_RATE);
        s.music_command(MusicCmd::Hurry(name.len() % 2 == 0));
        s.music_command(cmd);
        let mut out = Vec::new();
        for i in 0..RENDER_RATE * 3 {
            if i % 3000 == 0 {
                s.trigger(Sfx::ALL[(i / 3000) as usize % Sfx::ALL.len()]);
            }
            out.push(s.next_sample());
        }
        assert!(
            out.iter().all(|x| x.is_finite() && x.abs() <= 1.0),
            "{name}"
        );
        assert!(rms(&out) > 0.02, "{name} silent");
    }
}

#[test]
fn hurry_is_shorter() {
    for (name, cmd, _) in every_tune() {
        let calm = music::render(cmd, false, 1).len() as f32;
        let hurry = music::render(cmd, true, 1).len() as f32;
        let ratio = calm / hurry;
        assert!((ratio - 1.2).abs() < 0.01, "{name} ratio {ratio}");
    }
}

fn mix(music_muted: bool, sfx_muted: bool, with_music: bool, with_sfx: bool) -> Vec<f32> {
    let mut s = synth::Synth::new(RENDER_RATE);
    s.music_muted = music_muted;
    s.sfx_muted = sfx_muted;
    if with_music {
        s.music_command(MusicCmd::Play(Track::Play(3)));
    }
    let mut out = Vec::new();
    for i in 0..RENDER_RATE {
        if with_sfx && i % 4000 == 0 {
            s.trigger(Sfx::Caught);
            s.trigger(Sfx::Intermission);
        }
        out.push(s.next_sample());
    }
    out
}

#[test]
fn music_and_sfx_mutes_are_independent() {
    let sfx_only = mix(false, false, false, true);
    assert_eq!(mix(true, false, true, true), sfx_only);
    let music_only = mix(false, false, true, false);
    assert_eq!(mix(false, true, true, true), music_only);
    assert!(music_only.iter().any(|&x| x != 0.0));
    let both = mix(true, true, true, true);
    assert!(both.iter().all(|&x| x == 0.0));
    let all = mix(false, false, true, true);
    assert!(all.iter().all(|x| x.abs() <= 1.0 && x.is_finite()));
}

#[test]
fn plan_alternates_and_never_repeats_a_tune() {
    let (lo, hi) = params::AMBIENT_SECS;
    for seed in 0..300 {
        let mut last: Vec<usize> = vec![];
        for (i, s) in Plan::fresh(seed).take(120).enumerate() {
            match s {
                Section::Tune { tune, passes } => {
                    assert_eq!(i % 2, 0, "seed {seed}: a tune must follow ambience");
                    assert!(!last.contains(&tune), "seed {seed}: tune {tune} again");
                    assert!((1..=2).contains(&passes));
                    last.insert(0, tune);
                    last.truncate(params::AVOID_RECENT);
                }
                Section::Ambient { secs } => {
                    assert_eq!(i % 2, 1, "seed {seed}");
                    assert!((lo..hi).contains(&secs), "seed {seed}: {secs}");
                }
            }
        }
    }
}

#[test]
fn plan_uses_the_whole_pool_and_both_pass_counts() {
    let mut seen = [0; POOL.len()];
    let mut passes = [0; 3];
    for s in Plan::fresh(42).take(400) {
        if let Section::Tune { tune, passes: p } = s {
            seen[tune] += 1;
            passes[p as usize] += 1;
        }
    }
    assert!(seen.iter().all(|&n| n > 5), "{seen:?}");
    assert!(passes[1] > 40 && passes[2] > 40, "{passes:?}");
}

#[test]
fn a_new_level_does_not_open_with_the_last_tune() {
    for seed in 0..100 {
        let mut first = Plan::fresh(seed);
        let Some(Section::Tune { tune, .. }) = first.next() else {
            panic!("a level starts with a tune");
        };
        let mut next = Plan::new(seed + 1, first.recent());
        let Some(Section::Tune { tune: t2, .. }) = next.next() else {
            panic!("a level starts with a tune");
        };
        assert_ne!(tune, t2);
    }
}

/// The sections a level actually plays, as (start second, what).
fn timeline(seed: u64, secs: f32) -> Vec<(f32, Now)> {
    let mut m = Music::new(FAST_RATE);
    m.command(MusicCmd::Play(Track::Play(seed)));
    let mut out: Vec<(f32, Now)> = vec![];
    for i in 0..(secs * FAST_RATE as f32) as usize {
        m.next_sample();
        let now = m.now();
        if out.last().map(|l| l.1) != Some(now) {
            out.push((i as f32 / FAST_RATE as f32, now));
        }
    }
    out
}

#[test]
fn director_follows_its_plan() {
    for seed in [1, 2, 99] {
        let tl = timeline(seed, 600.0);
        let plan: Vec<Section> = Plan::fresh(seed).take(tl.len()).collect();
        assert!(tl.len() >= 10, "seed {seed}: only {} sections", tl.len());
        for (i, w) in tl.windows(2).enumerate() {
            let len = w[1].0 - w[0].0;
            match (w[0].1, plan[i]) {
                (Now::Tune(t), Section::Tune { tune, passes }) => {
                    assert_eq!(t, tune, "seed {seed} section {i}");
                    let want = passes as f32 * pass_secs(POOL[t]);
                    assert!((len - want).abs() < 0.01, "seed {seed}: {len} vs {want}");
                }
                (Now::Ambient, Section::Ambient { secs }) => {
                    assert!((len - secs).abs() < 0.02, "seed {seed}: {len} vs {secs}");
                    let (lo, hi) = params::AMBIENT_SECS;
                    assert!((lo - 0.02..hi + 0.02).contains(&len));
                }
                other => panic!("seed {seed} section {i}: {other:?}"),
            }
        }
    }
}

#[test]
fn seeded_run_is_deterministic() {
    let run = |seed| {
        let mut m = Music::new(FAST_RATE);
        m.command(MusicCmd::Play(Track::Play(seed)));
        (0..FAST_RATE * 90)
            .map(|_| m.next_sample())
            .collect::<Vec<_>>()
    };
    let a = run(5);
    assert_eq!(a, run(5));
    assert_ne!(a, run(6));
}

/// The tune each level of a game opens on: start every seed in turn,
/// each a little later than the last into the level before.
fn openings(m: &mut Music, seeds: &[u64]) -> Vec<Now> {
    let mut out = vec![];
    for (i, &seed) in seeds.iter().enumerate() {
        m.command(MusicCmd::Play(Track::Play(seed)));
        // A tune playing switches at its next bar line.
        for _ in 0..FAST_RATE * 3 {
            m.next_sample();
        }
        out.push(m.now());
        for _ in 0..FAST_RATE * (5 + 7 * i as u32) {
            m.next_sample();
        }
    }
    out
}

#[test]
fn every_game_with_the_same_seeds_opens_the_same_way() {
    let seeds = [10, 11, 12];
    let mut m = Music::new(FAST_RATE);
    m.command(MusicCmd::Play(Track::Title));
    let first = openings(&mut m, &seeds);
    assert!(first.iter().all(|n| matches!(n, Now::Tune(_))), "{first:?}");
    // Back to the title and a second game.
    m.command(MusicCmd::Play(Track::Title));
    for _ in 0..FAST_RATE * 3 {
        m.next_sample();
    }
    assert_eq!(m.now(), Now::Title);
    assert_eq!(openings(&mut m, &seeds), first);
    // The same after a stop.
    m.command(MusicCmd::Stop);
    assert_eq!(openings(&mut m, &seeds), first);
}

#[test]
fn a_request_in_the_last_bar_does_not_wait_out_the_ambience() {
    for seed in [1, 2, 3] {
        let mut first = Plan::fresh(seed);
        let Some(Section::Tune { tune, passes }) = first.next() else {
            panic!("a level starts with a tune");
        };
        let Some(Section::Tune { tune: next, .. }) = Plan::new(seed + 100, first.recent()).next()
        else {
            panic!("a level starts with a tune");
        };
        let l = POOL[tune];
        let end = passes as f32 * pass_secs(l);
        let bar = 240.0 / l.bpm;
        let mut m = Music::new(FAST_RATE);
        m.command(MusicCmd::Play(Track::Play(seed)));
        for _ in 0..((end - bar / 2.0) * FAST_RATE as f32) as usize {
            m.next_sample();
        }
        assert_eq!(m.now(), Now::Tune(tune), "seed {seed}");
        m.command(MusicCmd::Play(Track::Play(seed + 100)));
        for _ in 0..((bar * 0.75) * FAST_RATE as f32) as usize {
            m.next_sample();
        }
        assert_eq!(m.now(), Now::Tune(next), "seed {seed}");
    }
}

/// The largest jump between neighbouring samples across a hold and a
/// resume of a level, taken at its loudest sample around 3 s, against
/// the steepest the notes make themselves.
fn hold_jumps(hold: MusicCmd, release: MusicCmd) -> (f32, f32, f32) {
    let rate = RENDER_RATE as usize;
    let level = MusicCmd::Play(Track::Play(1));
    let mut probe = Music::new(RENDER_RATE);
    probe.command(level);
    let playing: Vec<f32> = (0..rate * 4).map(|_| probe.next_sample()).collect();
    let at = (rate * 3..rate * 4)
        .max_by(|&i, &j| playing[i].abs().total_cmp(&playing[j].abs()))
        .unwrap();
    assert!(playing[at].abs() > 0.2, "not mid-note: {}", playing[at]);
    let normal = max_jump(&playing[rate..at + 1]);

    let mut m = Music::new(RENDER_RATE);
    m.command(level);
    for _ in 0..=at {
        m.next_sample();
    }
    m.command(hold);
    let mut stop = vec![playing[at]];
    stop.extend((0..rate / 20).map(|_| m.next_sample()));
    assert!(stop[ramp_len(RENDER_RATE) + 1..].iter().all(|&x| x == 0.0));
    m.command(release);
    let mut resume = vec![*stop.last().unwrap()];
    resume.extend((0..rate / 20).map(|_| m.next_sample()));
    // Back at the held note.
    assert_eq!(resume[rate / 40], playing[at + rate / 40]);
    (max_jump(&stop), max_jump(&resume), normal)
}

#[test]
fn a_hold_fades_the_music_without_a_click() {
    for (hold, release) in [
        (MusicCmd::Pause(true), MusicCmd::Pause(false)),
        (MusicCmd::Reflect(true), MusicCmd::Reflect(false)),
    ] {
        let (stop, resume, normal) = hold_jumps(hold, release);
        assert!(stop <= normal * 1.05, "{hold:?}: jump {stop} vs {normal}");
        assert!(
            resume <= normal * 1.05,
            "{release:?}: jump {resume} vs {normal}"
        );
    }
}

#[test]
fn a_level_starts_with_a_tune() {
    let mut m = Music::new(FAST_RATE);
    m.command(MusicCmd::Play(Track::Play(1)));
    m.next_sample();
    assert!(matches!(m.now(), Now::Tune(_)));
    while m.now() != Now::Ambient {
        m.next_sample();
    }
    // A new level during ambience starts its tune at once.
    m.command(MusicCmd::Play(Track::Play(2)));
    assert!(matches!(m.now(), Now::Tune(_)));
    // Resending the same level changes nothing.
    let before = m.now();
    for _ in 0..1000 {
        m.next_sample();
    }
    m.command(MusicCmd::Play(Track::Play(2)));
    assert_eq!(m.now(), before);
}

/// Samples in the hold and resume ramp at `rate`, with one to spare.
fn ramp_len(rate: u32) -> usize {
    (music::HOLD_RAMP * rate as f32).ceil() as usize + 1
}

/// Pause a copy of the music at `at` samples for a while; once resumed
/// and ramped back in it must sound exactly like the copy that never
/// paused.
fn pause_matches(cmd: MusicCmd, at: usize) -> Now {
    let ramp = ramp_len(FAST_RATE);
    let mut a = Music::new(FAST_RATE);
    let mut b = Music::new(FAST_RATE);
    a.command(cmd);
    b.command(cmd);
    for _ in 0..at {
        a.next_sample();
        b.next_sample();
    }
    let now = a.now();
    b.command(MusicCmd::Pause(true));
    let held: Vec<f32> = (0..FAST_RATE * 5).map(|_| b.next_sample()).collect();
    assert!(held[ramp..].iter().all(|&x| x == 0.0));
    assert_eq!(b.now(), now);
    b.command(MusicCmd::Pause(false));
    let rest_a: Vec<f32> = (0..FAST_RATE * 60).map(|_| a.next_sample()).collect();
    let rest_b: Vec<f32> = (0..FAST_RATE * 60).map(|_| b.next_sample()).collect();
    assert_eq!(rest_a[ramp..], rest_b[ramp..], "{cmd:?} at {at}");
    now
}

#[test]
fn pause_holds_position() {
    let r = FAST_RATE as usize;
    assert_eq!(
        pause_matches(MusicCmd::Play(Track::Title), r / 2),
        Now::Title
    );
    let level = MusicCmd::Play(Track::Play(1));
    assert!(matches!(pause_matches(level, r * 3), Now::Tune(_)));
    let tl = timeline(1, 120.0);
    let amb = tl.iter().find(|s| s.1 == Now::Ambient).unwrap().0;
    let at = ((amb + 5.0) * FAST_RATE as f32) as usize;
    assert_eq!(pause_matches(level, at), Now::Ambient);
}

#[test]
fn ambience_is_quiet_and_sparse() {
    for (n, l) in POOL.iter().enumerate() {
        let amb = music::render_ambient(n, n as u64, 30.0, false);
        assert!((amb.len() as f32 / RENDER_RATE as f32 - 30.0).abs() < 0.02);
        assert!(amb.iter().all(|x| x.is_finite()));
        let tune = music::render(MusicCmd::Loop(n), false, 1);
        let (a, t) = (rms(&amb), rms(&tune));
        assert!(a > 0.002, "{} ambience silent: {a}", l.name);
        assert!(a < t * 0.35, "{}: ambience {a} vs tune {t}", l.name);
        assert!(peak(&amb) < peak(&tune), "{}", l.name);
    }
}

#[test]
fn ambience_ends_quietly() {
    // Nothing is left sounding when the next tune starts.
    for seed in 0..20 {
        let amb = music::render_ambient(seed as usize % POOL.len(), seed, 15.0, false);
        let tail = &amb[amb.len() - RENDER_RATE as usize / 4..];
        assert!(tail.iter().all(|&x| x == 0.0), "seed {seed}");
    }
}

/// Run ambient stretches for seeds `0..seeds` and add up their events.
fn ambience_counts(seeds: u64, secs: f32, hurry: bool) -> Counts {
    let mut total = Counts::default();
    for seed in 0..seeds {
        let mut amb = Ambience::IDLE;
        let mut rng = Rng::new(seed);
        let mut v = [music::MVoice::IDLE; 4];
        amb.start(secs, 45, false, &mut rng, FAST_RATE as f32);
        while amb.step(&mut v, &mut rng, hurry) {}
        let c = amb.counts;
        total.drones += c.drones;
        total.fragments += c.fragments;
        total.chirps += c.chirps;
        total.gusts += c.gusts;
        total.walks += c.walks;
        total.creaks += c.creaks;
    }
    total
}

#[test]
fn hurry_speeds_up_the_blips() {
    let calm = ambience_counts(10, 40.0, false);
    let hurry = ambience_counts(10, 40.0, true);
    let blips = |c: Counts| (c.fragments + c.chirps) as f32;
    assert!(blips(hurry) > blips(calm) * 1.4, "{calm:?} {hurry:?}");
}

#[test]
fn ambience_uses_every_sound_sparingly() {
    let secs = 30.0;
    let c = ambience_counts(20, secs, false);
    let per_stretch = |n: u32| n as f32 / 20.0;
    assert!(
        c.chirps > 0 && c.creaks > 0 && c.gusts > 0 && c.walks > 0,
        "{c:?}"
    );
    // Sparse: a few texture events and a handful of blips per stretch.
    assert!(per_stretch(c.gusts + c.walks) <= 4.0, "{c:?}");
    assert!(per_stretch(c.creaks) <= 2.0, "{c:?}");
    assert!(per_stretch(c.fragments + c.chirps) <= secs / 2.0, "{c:?}");
}

/// Mean loudness of 30 s of ambience after each tune.
fn ambience_rms() -> f32 {
    let all: f32 = (0..POOL.len())
        .map(|n| rms(&music::render_ambient(n, n as u64, 30.0, false)))
        .sum();
    all / POOL.len() as f32
}

/// Largest jump between neighbouring samples: a click shows up here.
fn max_jump(b: &[f32]) -> f32 {
    b.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()))
}

#[test]
fn reflect_waits_for_the_buzz_to_end() {
    let rate = RENDER_RATE as usize;
    let mut s = synth::Synth::new(RENDER_RATE);
    s.music_command(MusicCmd::Play(Track::Play(1)));
    s.music_command(MusicCmd::Pause(true));
    s.music_command(MusicCmd::Reflect(true));
    s.trigger(Sfx::Wrong);
    let out: Vec<f32> = (0..rate * 3).map(|_| s.next_sample()).collect();
    let wrong = synth::render(Sfx::Wrong);
    // The buzz alone, then quiet for the delay, then the cue.
    assert_eq!(&out[..wrong.len()], &wrong[..]);
    let first = out[wrong.len()..].iter().position(|&x| x != 0.0).unwrap();
    let delay = first as f32 / rate as f32;
    let want = super::reflect::params::DELAY;
    assert!(
        (delay - want).abs() < 0.01,
        "started {delay} s after the buzz"
    );
    assert!(s.music_reflecting());
    // It fades in: the first notes are quieter than the steady loop.
    let start = wrong.len() + first;
    let opening = peak(&out[start..start + rate / 3]);
    let steady = peak(&out[start + rate * 2..]);
    assert!(opening < steady * 0.5, "{opening} vs {steady}");
}

#[test]
fn reflect_stops_on_dismissal_without_a_click() {
    let rate = RENDER_RATE as usize;
    // Dismiss at several points, mid-note and between notes.
    for ms in [5_000, 5_123, 6_250, 7_777] {
        let mut m = Music::new(RENDER_RATE);
        m.command(MusicCmd::Reflect(true));
        let playing: Vec<f32> = (0..rate * ms / 1000).map(|_| m.next_sample()).collect();
        assert!(m.reflecting());
        m.command(MusicCmd::Reflect(false));
        let mut stop = vec![*playing.last().unwrap()];
        stop.extend((0..rate / 20).map(|_| m.next_sample()));
        // Silent within 50 ms, with no jump past the steepest the notes
        // make themselves; the fade adds only a sliver of slope.
        assert!(!m.reflecting(), "still sounding at {ms} ms");
        assert!(stop[rate / 30..].iter().all(|&x| x == 0.0), "{ms} ms");
        let (jump, normal) = (max_jump(&stop), max_jump(&playing[rate..]));
        assert!(jump <= normal * 1.05, "{ms} ms: jump {jump} vs {normal}");
    }
}

/// Hold a copy of the level under the reflect cue at `at` samples, with
/// or without a pause beside it; after dismissal and the cue's short
/// fade-out it must sound exactly like the copy that never stopped.
fn reflect_resumes(at: usize, pause: bool) -> Now {
    let level = MusicCmd::Play(Track::Play(1));
    let mut a = Music::new(FAST_RATE);
    let mut b = Music::new(FAST_RATE);
    a.command(level);
    b.command(level);
    for _ in 0..at {
        a.next_sample();
        b.next_sample();
    }
    let now = a.now();
    b.command(MusicCmd::Reflect(true));
    if pause {
        b.command(MusicCmd::Pause(true));
    }
    for _ in 0..FAST_RATE * 10 {
        b.next_sample();
    }
    assert!(b.reflecting());
    assert_eq!(b.now(), now);
    b.command(MusicCmd::Reflect(false));
    if pause {
        b.command(MusicCmd::Pause(false));
    }
    let rest_a: Vec<f32> = (0..FAST_RATE * 60).map(|_| a.next_sample()).collect();
    let rest_b: Vec<f32> = (0..FAST_RATE * 60).map(|_| b.next_sample()).collect();
    let fade = FAST_RATE as usize / 20;
    assert_eq!(rest_a[fade..], rest_b[fade..], "at {at}, pause {pause}");
    now
}

#[test]
fn the_level_resumes_where_it_was_after_the_cue() {
    let r = FAST_RATE as usize;
    for pause in [true, false] {
        assert!(matches!(reflect_resumes(r * 3, pause), Now::Tune(_)));
        let tl = timeline(1, 120.0);
        let amb = tl.iter().find(|s| s.1 == Now::Ambient).unwrap().0;
        let at = ((amb + 5.0) * FAST_RATE as f32) as usize;
        assert_eq!(reflect_resumes(at, pause), Now::Ambient);
    }
}

#[test]
fn reflect_is_soft_like_the_ambience() {
    let cue = music::render_reflect(60.0);
    assert!(cue.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    let steady = rms(&cue[RENDER_RATE as usize * 4..]);
    let amb = ambience_rms();
    let ratio = steady / amb;
    assert!(
        (0.7..1.4).contains(&ratio),
        "cue {steady} vs ambience {amb}"
    );
    let tune = music::render(MusicCmd::Loop(0), false, 1);
    assert!(peak(&cue) < peak(&tune));
}

#[test]
fn hurry_does_not_touch_the_cue_and_the_music_mute_does() {
    // A level plays past its first beats, so Hurry has latched, then the
    // box comes up. The director is held, so once its fade-out is over
    // the output is the cue alone.
    let ramp = ramp_len(FAST_RATE);
    let run = |hurry: bool| {
        let mut m = Music::new(FAST_RATE);
        m.command(MusicCmd::Hurry(hurry));
        m.command(MusicCmd::Play(Track::Play(1)));
        let level: Vec<f32> = (0..FAST_RATE).map(|_| m.next_sample()).collect();
        m.command(MusicCmd::Reflect(true));
        let cue: Vec<f32> = (0..FAST_RATE * 20).map(|_| m.next_sample()).collect();
        assert!(m.reflecting());
        (level, cue[ramp..].to_vec())
    };
    let (calm, calm_cue) = run(false);
    let (hurry, hurry_cue) = run(true);
    assert_ne!(calm, hurry, "Hurry never reached the director");
    assert!(calm_cue.iter().any(|&x| x != 0.0));
    assert_eq!(calm_cue, hurry_cue);
    for (music_muted, muted) in [(true, false), (false, true)] {
        let mut s = synth::Synth::new(FAST_RATE);
        s.music_muted = music_muted;
        s.muted = muted;
        s.music_command(MusicCmd::Reflect(true));
        for _ in 0..FAST_RATE * 5 {
            assert_eq!(s.next_sample(), 0.0);
        }
        assert!(s.music_reflecting());
    }
}

/// A level's director sample by sample, with what it was playing, the
/// tunes and the ambience muted as given.
fn level_run(seed: u64, secs: f32, tunes_muted: bool, ambience_muted: bool) -> Vec<(Now, f32)> {
    let mut m = Music::new(FAST_RATE);
    m.tunes_muted = tunes_muted;
    m.ambience_muted = ambience_muted;
    m.command(MusicCmd::Play(Track::Play(seed)));
    (0..(secs * FAST_RATE as f32) as usize)
        .map(|_| {
            let s = m.next_sample();
            (m.now(), s)
        })
        .collect()
}

/// With the music off the director plays its ambience where it always
/// did, between silent tunes; with the ambience off it plays the tunes
/// and keeps quiet between them. Either way it keeps time: the same
/// sections start on the same samples, each section that is on sounds
/// exactly as with everything on once a 2 ms ramp is past, and each
/// that is off is silent past the same ramp. (The one exception: with the
/// music off the tune's last notes do not ring into the ambience as they
/// do with everything on, so the ambience is compared from its first
/// event; `a_muted_tune_does_not_ring_into_the_ambience` covers the
/// silence before it.)
#[test]
fn music_and_ambience_mute_apart_and_the_director_keeps_time() {
    let ramp = ramp_len(FAST_RATE);
    let first_event = (super::ambience::params::DRONE_FIRST.0 * FAST_RATE as f32) as usize;
    for seed in [1, 2] {
        let all = level_run(seed, 240.0, false, false);
        let no_music = level_run(seed, 240.0, true, false);
        let no_ambience = level_run(seed, 240.0, false, true);
        let sections = |run: &[(Now, f32)]| run.iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(sections(&no_music), sections(&all), "seed {seed}");
        assert_eq!(sections(&no_ambience), sections(&all), "seed {seed}");
        let mut since_change = usize::MAX;
        let mut heard = [0usize; 2];
        for i in 0..all.len() {
            since_change = if i > 0 && all[i].0 != all[i - 1].0 {
                0
            } else {
                since_change.saturating_add(1)
            };
            if since_change < ramp {
                continue;
            }
            let (now, full) = all[i];
            let (on, off) = match now {
                Now::Ambient => (no_music[i].1, no_ambience[i].1),
                _ => (no_ambience[i].1, no_music[i].1),
            };
            let tail = now == Now::Ambient && since_change < first_event;
            if !tail {
                assert_eq!(on, full, "seed {seed} sample {i} {now:?}");
            }
            assert_eq!(off, 0.0, "seed {seed} sample {i} {now:?}");
            heard[usize::from(now == Now::Ambient)] += usize::from(on != 0.0 && !tail);
        }
        assert!(heard[0] > 0 && heard[1] > 0, "seed {seed}: {heard:?}");
    }
}

/// With the music off and the ambience on, nothing sounds from each
/// tune-to-ambience handover (once the gate's ramp is past) until the
/// ambience's first event: the muted tune's last bass note and drum hit
/// do not ring into the stretch.
#[test]
fn a_muted_tune_does_not_ring_into_the_ambience() {
    let ramp = ramp_len(FAST_RATE);
    let quiet = (super::ambience::params::DRONE_FIRST.0 * FAST_RATE as f32) as usize;
    let mut boundaries = 0;
    for seed in 1..=5 {
        let run = level_run(seed, 300.0, true, false);
        for i in 1..run.len() {
            if run[i].0 == Now::Ambient && run[i - 1].0 != Now::Ambient {
                boundaries += 1;
                let end = (i + quiet).min(run.len());
                for (j, x) in run.iter().enumerate().take(end).skip(i + ramp) {
                    assert_eq!(x.1, 0.0, "seed {seed} boundary {i} sample {j}");
                }
            }
        }
    }
    assert!(boundaries >= 5, "only {boundaries} boundaries");
}

/// Muting the music cuts the tune at once, as it always has, and the
/// ambience comes in on time at the next ambient stretch; muting both
/// is silence.
#[test]
fn muting_mid_level_cuts_the_tune_and_keeps_the_ambience() {
    let tl = timeline(3, 200.0);
    let amb = tl.iter().find(|s| s.1 == Now::Ambient).unwrap().0;
    let mut s = synth::Synth::new(FAST_RATE);
    s.music_command(MusicCmd::Play(Track::Play(3)));
    let rate = FAST_RATE as f32;
    for _ in 0..(rate * 2.0) as usize {
        s.next_sample();
    }
    s.music_muted = true;
    let tune: Vec<f32> = (0..((amb - 2.0) * rate) as usize)
        .map(|_| s.next_sample())
        .collect();
    assert!(tune.iter().all(|&x| x == 0.0), "the tune went on");
    let ambience: Vec<f32> = (0..(rate * 10.0) as usize)
        .map(|_| s.next_sample())
        .collect();
    assert!(ambience.iter().any(|&x| x != 0.0), "no ambience");
    s.ambience_muted = true;
    assert!((0..rate as usize).all(|_| s.next_sample() == 0.0));
}

fn note_name(m: u8) -> String {
    const N: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    format!("{}{}", N[m as usize % 12], m / 12 - 1)
}

/// Numbers for the operator, who cannot be asked to listen to every
/// render: `cargo test --release music_report -- --ignored --nocapture`.
#[test]
#[ignore = "prints a report"]
fn music_report() {
    println!("\nTUNES");
    println!(
        "  # | name                 | key | bpm | swing | bars | notes | range    | pass s | rms"
    );
    for (i, (name, cmd, l)) in every_tune().into_iter().enumerate() {
        let notes: Vec<u8> = l.lead.iter().map(|n| n.0).filter(|&m| m != 0).collect();
        let lo = *notes.iter().min().unwrap();
        let hi = *notes.iter().max().unwrap();
        let (root, major) = l.chords[0];
        let key = format!(
            "{}{}",
            note_name(root).trim_end_matches(char::is_numeric),
            if major { "" } else { "m" }
        );
        let r = rms(&music::render(cmd, false, 1));
        let idx = if i == 0 {
            "T".to_string()
        } else {
            (i - 1).to_string()
        };
        println!(
            "  {idx} | {name:20} | {key:3} | {:3} | {:5.2} | {:4} | {:5} | {:>3}–{:<4} | {:6.1} | {:.3}",
            l.bpm,
            l.swing,
            l.bars,
            notes.len(),
            note_name(lo),
            note_name(hi),
            pass_secs(l),
            r
        );
    }
    println!("\nAMBIENCE vs TUNE (RMS, 30 s ambience vs one pass)");
    for (n, l) in POOL.iter().enumerate() {
        let a = rms(&music::render_ambient(n, 7, 30.0, false));
        let t = rms(&music::render(MusicCmd::Loop(n), false, 1));
        println!(
            "  after {n} {:20} ambience {a:.4}  tune {t:.4}  ratio {:.2}",
            l.name,
            a / t
        );
    }
    let cue = music::render_reflect(60.0);
    let steady = rms(&cue[RENDER_RATE as usize * 4..]);
    let amb = ambience_rms();
    println!(
        "\nREFLECT cue {steady:.4}  ambience mean {amb:.4}  ratio {:.2}  peak {:.3}",
        steady / amb,
        peak(&cue)
    );
    let c = ambience_counts(100, 30.0, false);
    println!("\nAMBIENCE events per 30 s stretch, mean of 100 seeds: {c:?} / 100");
    let h = ambience_counts(100, 30.0, true);
    println!("  in Hurry: {h:?} / 100");
    for seed in [1u64, 2] {
        println!("\nLEVEL seed {seed}, 10 minutes");
        let tl = timeline(seed, 600.0);
        for (i, (at, now)) in tl.iter().enumerate() {
            let end = tl.get(i + 1).map(|n| n.0).unwrap_or(600.0);
            let what = match now {
                Now::Tune(t) => format!("tune {t} {}", POOL[*t].name),
                other => format!("{other:?}"),
            };
            println!(
                "  {:3}:{:04.1} – {:3}:{:04.1}  {:5.1}s  {what}",
                (at / 60.0) as u32,
                at % 60.0,
                (end / 60.0) as u32,
                end % 60.0,
                end - at
            );
        }
    }
}
