//! Sounds to start from. What is not said is in its default.

use crate::catalog::Preset;

const fn p(group: &'static str, name: &'static str, params: &'static str) -> Preset {
    Preset { group, name, params }
}

pub static PRESETS: &[Preset] = &[
    p("Bass", "sub sync", "a_warp=sync a_warp_amt=0.1 sub=0.7 f1_cutoff=180 f1_reso=0.45 f1_drive=12 f1_env=3.5 e2_decay=0.3 mode=mono glide=0.03 m1_from=env2 m1_to=a_warp_amt m1_amt=0.4 level=-3.1"),
    p("Bass", "acid", "a_shape=0.67 f1_cutoff=260 f1_reso=0.88 f1_drive=9 f1_env=3 e2_decay=0.22 e1_decay=0.4 e1_sustain=0.6 e1_release=0.05 mode=mono glide=0.06 m1_from=velocity m1_to=f1_cutoff m1_amt=0.3 level=-1.9"),
    p("Bass", "reese", "a_unison=2 a_detune=22 b_level=0.7 b_shape=0.67 b_semi=-12 b_unison=2 b_detune=14 sub=0.4 f1_cutoff=700 f1_drive=8 f2_type=notch f2_cutoff=500 mode=mono m1_from=lfo1 m1_to=f2_cutoff m1_amt=0.35 lfo1_rate=0.25 level=-3.2"),
    p("Bass", "growl", "a_table=vocal a_shape=0.3 a_warp=fm a_warp_amt=0.45 b_shape=0 b_semi=0 sub=0.6 f1_type=lp24 f1_cutoff=1800 f1_drive=14 mode=mono m1_from=lfo1 m1_to=a_shape m1_amt=0.4 m2_from=lfo1 m2_to=f1_cutoff m2_amt=0.3 lfo1_sync=1/8 level=-1.8"),
    p("Bass", "rubber string", "a_engine=string a_shape=0.25 bright=0.55 decay=3 spot=0.3 sub=0.25 f1_cutoff=1800 f1_drive=6 e1_sustain=1 e1_release=0.08 mode=mono level=6"),
    p("Bass", "fm knock", "a_shape=0 a_warp=fm a_warp_amt=0.15 b_shape=0 b_semi=12 sub=0.3 f1_cutoff=4000 e2_decay=0.15 e1_decay=0.7 e1_sustain=0.3 mode=mono m1_from=env2 m1_to=a_warp_amt m1_amt=0.6 level=3.8"),

    p("Lead", "super saw", "a_unison=7 a_detune=24 a_spread=1 b_level=0.4 b_shape=0.67 b_semi=12 b_unison=5 b_detune=18 f1_cutoff=9000 e1_release=0.4 level=-4.5"),
    p("Lead", "sync scream", "a_warp=sync a_warp_amt=0.2 a_unison=2 a_detune=8 f1_cutoff=7000 f1_drive=6 mode=mono glide=0.05 e3_attack=0.01 e3_decay=1.2 e3_sustain=0.2 m1_from=env3 m1_to=a_warp_amt m1_amt=0.6 m2_from=lfo1 m2_to=pitch m2_amt=0.008 lfo1_rate=5.5 lfo1_fade=0.6 level=-7.1"),
    p("Lead", "folded sine", "a_shape=0 a_warp=fold a_warp_amt=0.15 f1_type=lp12 f1_cutoff=8000 mode=mono glide=0.08 m1_from=velocity m1_to=a_warp_amt m1_amt=0.3 m2_from=lfo1 m2_to=a_warp_amt m2_amt=0.1 lfo1_rate=4 lfo1_fade=0.8 level=-3.7"),
    p("Lead", "talking", "a_table=vocal a_shape=0 a_warp=none f1_cutoff=6000 mode=mono glide=0.07 e3_attack=0.25 e3_decay=0.8 e3_sustain=0.4 m1_from=env3 m1_to=a_shape m1_amt=0.6 m2_from=lfo1 m2_to=pitch m2_amt=0.006 lfo1_rate=5 lfo1_fade=0.7 level=0.6"),
    p("Lead", "electric bow", "a_engine=string a_shape=0.3 bow=0.7 bright=0.7 decay=3 f1_cutoff=5000 f1_drive=6 mode=mono glide=0.12 e1_attack=0.05 e1_sustain=1 m1_from=lfo1 m1_to=pitch m1_amt=0.007 lfo1_rate=5.2 lfo1_fade=0.8 level=-7.6"),

    p("Pad", "vowels", "a_table=vocal a_shape=0.2 a_unison=6 a_detune=14 b_engine=cloud b_table=sweep b_shape=0.3 b_unison=7 b_level=0.4 b_semi=12 f1_cutoff=3500 e1_attack=0.5 e1_release=1.5 m1_from=lfo2 m1_to=a_shape m1_amt=0.45 level=-4.5"),
    p("Pad", "warm", "a_unison=5 a_detune=16 b_shape=0.4 b_level=0.6 b_semi=-12 b_unison=3 f1_cutoff=900 f1_env=1.5 e2_attack=0.9 e2_decay=3 e2_sustain=0.5 e1_attack=0.4 e1_release=1.4 drift=0.4 level=-8.2"),
    p("Pad", "glass choir", "a_engine=spectral a_table=organ a_shape=0.8 a_detune=10 a_spread=1 stretch=0.12 bright=0.45 b_table=vocal b_shape=0.6 b_level=0.4 b_unison=4 f1_type=off e1_attack=0.8 e1_release=2.5 m1_from=lfo2 m1_to=spot m1_amt=0.4 level=-9.6"),
    p("Pad", "frozen cloud", "a_engine=cloud a_table=chaos a_shape=0.15 a_unison=8 a_detune=9 a_spread=1 spot=0.6 grain=0.35 b_engine=cloud b_table=comb b_shape=0.5 b_unison=8 b_semi=12 b_level=0.35 f1_type=lp12 f1_cutoff=3000 e1_attack=1.2 e1_release=3 m1_from=lfo2 m1_to=f1_cutoff m1_amt=0.25 level=-4.4"),
    p("Pad", "bowed metal", "a_engine=modal a_table=comb a_shape=0.3 stretch=0.55 bow=0.9 decay=4 bright=0.7 f1_type=off e1_attack=0.6 e1_sustain=1 e1_release=2.5 m1_from=lfo2 m1_to=spot m1_amt=0.3 level=-6.2"),

    p("Keys", "drawbars", "a_table=organ a_shape=0.55 b_table=organ b_shape=0.9 b_level=0.25 f1_cutoff=7000 f1_drive=5 vel=0.2 e1_attack=0.002 e1_sustain=1 e1_release=0.06 m1_from=lfo1 m1_to=pitch m1_amt=0.004 lfo1_rate=6.5 level=-14.8"),
    p("Keys", "fm piano", "a_shape=0 a_warp=fm a_warp_amt=0.12 b_shape=0 b_semi=36 f1_cutoff=9000 e1_decay=2.5 e1_sustain=0 e1_release=0.3 e2_decay=0.5 m1_from=env2 m1_to=a_warp_amt m1_amt=0.18 m2_from=velocity m2_to=a_warp_amt m2_amt=0.12 level=-4.6"),
    p("Keys", "clav", "a_engine=string a_shape=0.9 bright=0.85 decay=1.2 spot=0.8 f1_type=hp f1_cutoff=150 f2_type=lp12 f2_cutoff=6000 f2_drive=8 e1_sustain=1 e1_release=0.05 level=-7.3"),
    p("Keys", "soft chord", "a_unison=2 a_detune=8 a_shape=0.5 f1_cutoff=700 f1_env=2 f1_reso=0.2 e2_decay=0.6 e1_decay=1.2 e1_sustain=0.4 e1_release=0.4 m1_from=velocity m1_to=f1_cutoff m1_amt=0.25 level=-4.2"),

    p("Pluck", "nylon", "a_engine=string a_shape=0.45 bright=0.62 decay=3 spot=0.45 stretch=0.05 f1_type=off e1_sustain=1 e1_release=0.4 m1_from=random m1_to=spot m1_amt=0.15 m2_from=velocity m2_to=bright m2_amt=0.15 level=1.3"),
    p("Pluck", "harp of wire", "a_engine=string a_shape=0.85 bright=0.9 decay=6 spot=0.6 stretch=0.3 b_engine=string b_shape=0.6 b_level=0.5 b_fine=6 f1_type=off e1_sustain=1 e1_release=1.2 level=-6"),
    p("Pluck", "marimba", "a_engine=modal a_table=classic a_shape=0.2 stretch=0.6 decay=0.7 bright=0.35 spot=0.2 f1_type=off e1_sustain=1 e1_release=0.5 level=-1"),
    p("Pluck", "glass bell", "a_engine=modal a_table=comb a_shape=0.4 stretch=0.75 decay=5 bright=0.75 f1_type=off e1_sustain=1 e1_release=2.5 level=-8"),
    p("Pluck", "tuned comb", "a_engine=noise a_shape=0 f1_type=comb f1_cutoff=261.6 f1_key=1 f1_reso=0.93 f2_type=lp12 f2_cutoff=5000 e1_decay=1 e1_sustain=0 e1_release=0.6 level=6"),
    p("Pluck", "chirp", "a_shape=0.67 f1_type=disperse f1_cutoff=900 f1_reso=0.9 f2_type=ladder f2_cutoff=600 f2_env=4 f2_reso=0.4 e2_decay=0.15 e1_decay=0.5 e1_sustain=0 e1_release=0.3 level=0"),

    p("Neural", "wandering orchestra", "a_engine=neural a_shape=0.5 a_spread=1 spot=0.5 f1_type=off e1_attack=0.05 e1_sustain=1 e1_release=0.5 m1_from=lfo2 m1_to=a_shape m1_amt=0.45 m2_from=lfo1 m2_to=spot m2_amt=0.4 lfo1_shape=chaos lfo1_rate=0.25 lfo2_rate=0.2 level=-3.6"),
    p("Neural", "no such reed", "a_engine=neural a_shape=0.17 spot=0.1 f1_type=off e1_attack=0.03 e1_sustain=1 e1_release=0.15 mode=mono glide=0.05 m1_from=lfo1 m1_to=pitch m1_amt=0.006 lfo1_rate=5 lfo1_fade=0.7 m2_from=velocity m2_to=bright m2_amt=0.2 level=-0.4"),
    p("Neural", "ghost strings", "a_engine=neural a_shape=0.1 a_spread=1 spot=0.5 b_engine=neural b_shape=0.6 b_level=0.7 b_fine=7 f1_type=off e1_attack=0.35 e1_sustain=1 e1_release=1 drift=0.4 m1_from=lfo2 m1_to=b_shape m1_amt=0.3 level=-5.6"),
    p("Neural", "bent keys", "a_engine=neural a_shape=0.33 spot=1 stretch=0.35 decay=3 f1_type=off e1_sustain=1 e1_release=0.5 a_spread=0.8 level=-5"),
    p("Neural", "slow time", "a_engine=neural a_shape=0.67 spot=0.45 decay=12 a_spread=1 b_engine=neural b_shape=0.2 b_semi=12 b_level=0.4 f1_type=lp12 f1_cutoff=5000 e1_attack=0.2 e1_sustain=1 e1_release=2 level=-2.3"),

    p("Sample", "plain sample", "a_engine=sample a_shape=0 f1_type=off e1_sustain=1 vel=0.7 level=-8.1"),
    p("Sample", "time stretch", "a_engine=grains a_shape=0 a_unison=8 a_detune=0 a_spread=0.4 grain=0.12 scan=0.5 spot=0.02 f1_type=off e1_sustain=1 e1_release=0.5 level=-7.7"),
    p("Sample", "frozen moment", "a_engine=grains a_shape=0.3 a_unison=8 a_detune=8 a_spread=1 grain=0.3 scan=0 spot=0.15 f1_type=lp12 f1_cutoff=5000 e1_attack=0.6 e1_sustain=1 e1_release=2 m1_from=lfo2 m1_to=a_shape m1_amt=0.2 lfo2_rate=0.1 level=-6.2"),
    p("Sample", "shards", "a_engine=grains a_shape=0.5 a_unison=6 a_detune=60 a_spread=1 grain=0.04 scan=0.3 spot=0.8 f1_type=bp f1_cutoff=1800 f1_reso=0.3 e1_attack=0.05 e1_sustain=1 e1_release=0.6 m1_from=lfo1 m1_to=f1_cutoff m1_amt=0.4 lfo1_shape=smooth level=2"),
    p("Sample", "vinyl keys", "a_engine=sample a_shape=0 a_unison=2 a_detune=9 f1_cutoff=2600 f1_drive=6 e1_decay=2 e1_sustain=0.5 e1_release=0.3 drift=0.8 m1_from=lfo1 m1_to=pitch m1_amt=0.006 lfo1_rate=0.7 level=-7.9"),
    p("Lead", "wide as a road", "a_table=classic a_shape=0.67 a_unison=16 a_detune=32 a_spread=1 b_table=classic b_shape=0.67 b_unison=7 b_semi=12 b_detune=20 b_level=0.4 f1_cutoff=9000 a_after=push a_after_amt=0.3 echo=0.25 hall=0.35 level=-8"),
    p("Lead", "stairs of light", "a_table=classic a_shape=0.8 a_warp=sync a_warp_amt=0.2 a_after=fold a_after_amt=0.15 m1_from=lfo1 m1_to=a_warp_amt m1_amt=0.4 lfo1_sync=4_bars f1_type=lp24 f1_cutoff=900 f1_env=3 e2_decay=0.2 e1_sustain=0.3 e1_release=0.1 arp=up_and_down arp_oct=2 echo=0.35 hall=0.25"),
];
