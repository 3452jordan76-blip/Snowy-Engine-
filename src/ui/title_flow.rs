//! Lógica pura del título de Psych Engine 1.0.4 (`TitleState`): línea de tiempo
//! de la intro, pulso de "Press Enter", baile de GF y fases de aceptación.
//!
//! No dibuja ni reproduce sonido: devuelve eventos y las pantallas los aplican.
//! El tiempo viene siempre del reloj de la música (no de temporizadores visuales).
//!
//! Correspondencia con Psych: su contador `sickBeats` = beat de música + 1,
//! porque Psych reinicia la música en el primer `beatHit`.

pub const DEFAULT_BPM: f64 = 102.0;
pub const FADE_IN_SECONDS: f32 = 4.0;
pub const FADE_IN_VOLUME: f32 = 0.7;
pub const SKIP_FLASH_SECONDS: f32 = 4.0;
pub const ENTER_FLASH_SECONDS: f32 = 1.0;
pub const ENTER_TRANSITION_SECONDS: f32 = 1.0;
pub const CONFIRM_SOUND_VOLUME: f32 = 0.7;
pub const ENTER_COLORS: [u32; 2] = [0xFF33FFFF, 0xFF3333CC];
pub const ENTER_ALPHAS: [f32; 2] = [1.0, 0.64];
pub const FLASH_WHITE: u32 = 0xFFFFFFFF;
pub const FLASH_SOFT: u32 = 0x4CFFFFFF;
pub const TEXT_ROW_HEIGHT: f32 = 60.0;
pub const TEXT_TOP: f32 = 200.0;

/// Máximo de beats que se procesan de una vez tras una pausa larga.
const MAX_CATCH_UP_BEATS: i64 = 64;

/// Beat de música (0 = inicio de la pista). `-1` si el tiempo no es válido.
pub fn beat_at(music_seconds: f64, bpm: f64) -> i64 {
    if !music_seconds.is_finite() || !bpm.is_finite() || bpm <= 0.0 || music_seconds < 0.0 {
        return -1;
    }
    (music_seconds * bpm / 60.0).floor() as i64
}

/// Altura de una fila de texto de la intro (`createCoolText` / `addMoreText`).
pub fn text_row_y(existing_rows: usize, offset: f32) -> f32 {
    existing_rows as f32 * TEXT_ROW_HEIGHT + TEXT_TOP + offset
}

#[derive(Debug, Clone, PartialEq)]
pub enum IntroCue {
    /// Reproducir la música con fundido de 4 s hasta 0,7.
    StartMusic,
    CreateText { lines: Vec<String>, offset: f32 },
    AddText { text: String, offset: f32 },
    ClearText,
    ShowNewgrounds(bool),
    Finish,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IntroScript {
    entries: Vec<(u32, IntroCue)>,
}

impl IntroScript {
    /// Guion de Psych 1.0.4 con su frase aleatoria. Las claves son `sickBeats`.
    pub fn psych(wacky: (&str, &str)) -> Self {
        use IntroCue::*;
        let s = |text: &str| text.to_string();

        Self {
            entries: vec![
                (1, StartMusic),
                (2, CreateText { lines: vec![s("Psych Engine by")], offset: 40.0 }),
                (4, AddText { text: s("Shadow Mario"), offset: 40.0 }),
                (4, AddText { text: s("Riveren"), offset: 40.0 }),
                (5, ClearText),
                (6, CreateText { lines: vec![s("Not associated"), s("with")], offset: -40.0 }),
                (8, AddText { text: s("newgrounds"), offset: -40.0 }),
                (8, ShowNewgrounds(true)),
                (9, ClearText),
                (9, ShowNewgrounds(false)),
                (10, CreateText { lines: vec![s(wacky.0)], offset: 0.0 }),
                (12, AddText { text: s(wacky.1), offset: 0.0 }),
                (13, ClearText),
                (14, AddText { text: s("Friday"), offset: 0.0 }),
                (15, AddText { text: s("Night"), offset: 0.0 }),
                (16, AddText { text: s("Funkin"), offset: 0.0 }),
                (17, Finish),
            ],
        }
    }

    pub fn cues_for(&self, sick_beat: u32) -> Vec<IntroCue> {
        self.entries
            .iter()
            .filter(|(beat, _)| *beat == sick_beat)
            .map(|(_, cue)| cue.clone())
            .collect()
    }
}

/// Divide `introText.txt` en pares (`primera--segunda`), como Psych. Se ignoran
/// las líneas vacías o sin `--` (en Psych romperían al leer la segunda parte).
pub fn parse_intro_text(contents: &str) -> Vec<(String, String)> {
    contents
        .lines()
        .filter_map(|line| {
            let mut parts = line.split("--");
            let first = parts.next()?;
            let second = parts.next()?;
            Some((first.to_string(), second.to_string()))
        })
        .collect()
}

pub fn pick_pair(pairs: &[(String, String)], seed: u64) -> Option<&(String, String)> {
    if pairs.is_empty() {
        None
    } else {
        pairs.get((seed % pairs.len() as u64) as usize)
    }
}

/// Convierte la posición de la música en beats nuevos, sin saltarse ninguno.
#[derive(Debug, Clone)]
pub struct BeatClock {
    bpm: f64,
    last: i64,
}

impl BeatClock {
    pub fn new(bpm: f64) -> Self {
        Self { bpm, last: -1 }
    }

    pub fn advance(&mut self, music_seconds: f64) -> Vec<i64> {
        let beat = beat_at(music_seconds, self.bpm);
        if beat <= self.last {
            return Vec::new();
        }
        let from = (self.last + 1).max(beat - (MAX_CATCH_UP_BEATS - 1));
        self.last = beat;
        (from..=beat).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlePhase {
    Intro,
    Waiting,
    Transitioning,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TitleEvent {
    /// Un beat de la música: el logo hace `bump` y GF baila.
    Beat { beat: i64, gf_right: bool },
    Cue(IntroCue),
    Flash { seconds: f32, color: u32 },
    /// El texto pasa a blanco, opacidad 1 y animación `press`.
    EnterPressed,
    PlayConfirmSound { volume: f32 },
    GoToMainMenu,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnterStyle {
    pub color: u32,
    pub alpha: f32,
}

fn quad_in_out(t: f32) -> f32 {
    if t < 0.5 {
        2.0 * t * t
    } else {
        -2.0 * t * t + 4.0 * t - 1.0
    }
}

fn lerp_color(a: u32, b: u32, factor: f32) -> u32 {
    let mut out = 0u32;
    for shift in [24u32, 16, 8, 0] {
        let ca = ((a >> shift) & 0xFF) as f32;
        let cb = ((b >> shift) & 0xFF) as f32;
        let channel = ((cb - ca) * factor + ca) as u8; // se trunca, como Std.int
        out |= (channel as u32) << shift;
    }
    out
}

/// Color y opacidad de "Press Enter" mientras espera (ciclo de 2 s).
pub fn enter_pulse(timer: f32) -> EnterStyle {
    let wrapped = if timer.is_finite() { timer.rem_euclid(2.0) } else { 0.0 };
    let t = if wrapped >= 1.0 { 2.0 - wrapped } else { wrapped };
    let eased = quad_in_out(t);

    EnterStyle {
        color: lerp_color(ENTER_COLORS[0], ENTER_COLORS[1], eased),
        alpha: ENTER_ALPHAS[0] + (ENTER_ALPHAS[1] - ENTER_ALPHAS[0]) * eased,
    }
}

pub struct TitleFlow {
    clock: BeatClock,
    script: IntroScript,
    phase: TitlePhase,
    enter_timer: f32,
    transition_left: f32,
    flashing: bool,
}

impl TitleFlow {
    /// Primera vez: intro completa. `flashing` es la opción de destellos del usuario.
    pub fn new(bpm: f64, script: IntroScript, flashing: bool) -> Self {
        Self {
            clock: BeatClock::new(bpm),
            script,
            phase: TitlePhase::Intro,
            enter_timer: 0.0,
            transition_left: 0.0,
            flashing,
        }
    }

    /// Al volver desde el menú: sin intro, con el destello de `skipIntro`.
    pub fn returning(bpm: f64, flashing: bool) -> (Self, Vec<TitleEvent>) {
        let mut flow = Self::new(bpm, IntroScript::psych(("", "")), flashing);
        let mut events = Vec::new();
        flow.finish_intro(&mut events);
        (flow, events)
    }

    pub fn phase(&self) -> TitlePhase {
        self.phase
    }

    fn finish_intro(&mut self, events: &mut Vec<TitleEvent>) {
        self.phase = TitlePhase::Waiting;
        events.push(TitleEvent::Cue(IntroCue::Finish));
        events.push(TitleEvent::Flash { seconds: SKIP_FLASH_SECONDS, color: FLASH_WHITE });
    }

    /// `music_seconds`: posición de la música desde su inicio; `dt`: segundos del frame.
    pub fn update(&mut self, music_seconds: f64, dt: f32) -> Vec<TitleEvent> {
        let mut events = Vec::new();
        let dt = if dt.is_finite() { dt.clamp(0.0, 1.0) } else { 0.0 };

        self.enter_timer += dt;
        if self.enter_timer > 2.0 {
            self.enter_timer -= 2.0;
        }

        for beat in self.clock.advance(music_seconds) {
            events.push(TitleEvent::Beat { beat, gf_right: beat % 2 == 0 });

            if self.phase != TitlePhase::Intro {
                continue;
            }
            for cue in self.script.cues_for((beat + 1) as u32) {
                if cue == IntroCue::Finish {
                    self.finish_intro(&mut events);
                    break;
                }
                events.push(TitleEvent::Cue(cue));
            }
        }

        if self.phase == TitlePhase::Transitioning {
            self.transition_left -= dt;
            if self.transition_left <= 0.0 {
                self.phase = TitlePhase::Done;
                events.push(TitleEvent::GoToMainMenu);
            }
        }

        events
    }

    /// Enter, Aceptar, toque en cualquier parte o Start del mando.
    pub fn press(&mut self) -> Vec<TitleEvent> {
        let mut events = Vec::new();

        match self.phase {
            TitlePhase::Intro => self.finish_intro(&mut events),
            TitlePhase::Waiting => {
                self.phase = TitlePhase::Transitioning;
                self.transition_left = ENTER_TRANSITION_SECONDS;
                events.push(TitleEvent::EnterPressed);
                events.push(TitleEvent::Flash {
                    seconds: ENTER_FLASH_SECONDS,
                    color: if self.flashing { FLASH_WHITE } else { FLASH_SOFT },
                });
                events.push(TitleEvent::PlayConfirmSound { volume: CONFIRM_SOUND_VOLUME });
            }
            TitlePhase::Transitioning | TitlePhase::Done => {}
        }

        events
    }

    /// Estilo del texto mientras se espera (`None` si no está esperando).
    pub fn enter_style(&self) -> Option<EnterStyle> {
        (self.phase == TitlePhase::Waiting).then(|| enter_pulse(self.enter_timer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CROCHET: f64 = 60.0 / DEFAULT_BPM;

    fn flow() -> TitleFlow {
        TitleFlow::new(DEFAULT_BPM, IntroScript::psych(("Uno", "Dos")), true)
    }

    fn at_beat(beat: i64) -> f64 {
        beat as f64 * CROCHET + 0.001
    }

    fn cues(events: &[TitleEvent]) -> Vec<IntroCue> {
        events
            .iter()
            .filter_map(|e| match e {
                TitleEvent::Cue(c) => Some(c.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn calcula_el_beat_desde_la_musica() {
        assert_eq!(beat_at(0.0, 102.0), 0);
        assert_eq!(beat_at(CROCHET - 0.001, 102.0), 0);
        assert_eq!(beat_at(CROCHET + 0.001, 102.0), 1);
        assert_eq!(beat_at(-1.0, 102.0), -1);
        assert_eq!(beat_at(f64::NAN, 102.0), -1);
        assert_eq!(beat_at(1.0, 0.0), -1);
    }

    #[test]
    fn alturas_de_las_filas_de_texto() {
        assert_eq!(text_row_y(0, 40.0), 240.0);
        assert_eq!(text_row_y(2, 40.0), 360.0);
        assert_eq!(text_row_y(1, 0.0), 260.0);
        assert_eq!(text_row_y(0, -40.0), 160.0);
    }

    #[test]
    fn el_guion_sigue_la_tabla_de_psych() {
        let script = IntroScript::psych(("Uno", "Dos"));
        assert_eq!(script.cues_for(1), vec![IntroCue::StartMusic]);
        assert_eq!(
            script.cues_for(2),
            vec![IntroCue::CreateText { lines: vec!["Psych Engine by".into()], offset: 40.0 }]
        );
        assert!(script.cues_for(3).is_empty());
        assert_eq!(script.cues_for(4).len(), 2);
        assert_eq!(script.cues_for(5), vec![IntroCue::ClearText]);
        assert_eq!(
            script.cues_for(10),
            vec![IntroCue::CreateText { lines: vec!["Uno".into()], offset: 0.0 }]
        );
        assert_eq!(
            script.cues_for(12),
            vec![IntroCue::AddText { text: "Dos".into(), offset: 0.0 }]
        );
        assert_eq!(script.cues_for(17), vec![IntroCue::Finish]);
        assert!(script.cues_for(18).is_empty());
    }

    #[test]
    fn la_musica_arranca_en_el_beat_cero() {
        let mut f = flow();
        let events = f.update(0.0, 0.016);
        assert!(cues(&events).contains(&IntroCue::StartMusic));
        assert!(matches!(events[0], TitleEvent::Beat { beat: 0, gf_right: true }));
    }

    #[test]
    fn cada_cue_llega_un_beat_antes_que_su_sickbeats() {
        let mut f = flow();
        f.update(0.0, 0.0);
        let events = f.update(at_beat(1), 0.0);
        assert_eq!(
            cues(&events),
            vec![IntroCue::CreateText { lines: vec!["Psych Engine by".into()], offset: 40.0 }]
        );
        for beat in 2..13 {
            f.update(at_beat(beat), 0.0);
        }
        let friday = f.update(at_beat(13), 0.0);
        assert_eq!(
            cues(&friday),
            vec![IntroCue::AddText { text: "Friday".into(), offset: 0.0 }]
        );
    }

    #[test]
    fn termina_la_intro_en_el_beat_16_con_destello_largo() {
        let mut f = flow();
        for beat in 0..16 {
            f.update(at_beat(beat), 0.0);
        }
        assert_eq!(f.phase(), TitlePhase::Intro);
        let events = f.update(at_beat(16), 0.0);
        assert!(cues(&events).contains(&IntroCue::Finish));
        assert!(events.contains(&TitleEvent::Flash { seconds: 4.0, color: FLASH_WHITE }));
        assert_eq!(f.phase(), TitlePhase::Waiting);
        assert!(f.update(at_beat(17), 0.0).iter().all(|e| !matches!(e, TitleEvent::Cue(_))));
    }

    #[test]
    fn un_frame_largo_no_se_salta_cues() {
        let mut f = flow();
        let events = f.update(at_beat(9), 0.0);
        let list = cues(&events);
        assert_eq!(list.first(), Some(&IntroCue::StartMusic));
        assert_eq!(
            list.last(),
            Some(&IntroCue::CreateText { lines: vec!["Uno".into()], offset: 0.0 })
        );
        assert!(list.contains(&IntroCue::ShowNewgrounds(true)));
        assert!(list.contains(&IntroCue::ShowNewgrounds(false)));
    }

    #[test]
    fn gf_alterna_empezando_por_la_derecha() {
        let mut f = flow();
        let mut rights = Vec::new();
        for beat in 0..4 {
            for event in f.update(at_beat(beat), 0.0) {
                if let TitleEvent::Beat { gf_right, .. } = event {
                    rights.push(gf_right);
                }
            }
        }
        assert_eq!(rights, vec![true, false, true, false]);
    }

    #[test]
    fn pulsar_durante_la_intro_la_salta() {
        let mut f = flow();
        f.update(at_beat(3), 0.0);
        let events = f.press();
        assert!(cues(&events).contains(&IntroCue::Finish));
        assert!(events.contains(&TitleEvent::Flash { seconds: 4.0, color: FLASH_WHITE }));
        assert_eq!(f.phase(), TitlePhase::Waiting);
    }

    #[test]
    fn aceptar_lleva_al_menu_tras_un_segundo() {
        let mut f = flow();
        f.press();
        let events = f.press();
        assert_eq!(
            events,
            vec![
                TitleEvent::EnterPressed,
                TitleEvent::Flash { seconds: 1.0, color: FLASH_WHITE },
                TitleEvent::PlayConfirmSound { volume: 0.7 },
            ]
        );
        assert_eq!(f.phase(), TitlePhase::Transitioning);
        assert!(f.update(at_beat(0), 0.5).iter().all(|e| *e != TitleEvent::GoToMainMenu));
        assert!(f.update(at_beat(1), 0.6).contains(&TitleEvent::GoToMainMenu));
        assert_eq!(f.phase(), TitlePhase::Done);
        assert!(f.press().is_empty());
        assert!(f.update(at_beat(2), 2.0).iter().all(|e| *e != TitleEvent::GoToMainMenu));
    }

    #[test]
    fn sin_destellos_el_flash_es_suave() {
        let mut f = TitleFlow::new(DEFAULT_BPM, IntroScript::psych(("a", "b")), false);
        f.press();
        let events = f.press();
        assert!(events.contains(&TitleEvent::Flash { seconds: 1.0, color: FLASH_SOFT }));
    }

    #[test]
    fn al_volver_del_menu_no_hay_intro() {
        let (mut f, events) = TitleFlow::returning(DEFAULT_BPM, true);
        assert_eq!(f.phase(), TitlePhase::Waiting);
        assert!(cues(&events).contains(&IntroCue::Finish));
        assert!(f.update(at_beat(2), 0.0).iter().all(|e| !matches!(e, TitleEvent::Cue(_))));
    }

    #[test]
    fn el_pulso_de_enter_va_de_un_color_al_otro() {
        let start = enter_pulse(0.0);
        assert_eq!(start.color, ENTER_COLORS[0]);
        assert!((start.alpha - 1.0).abs() < 0.001);

        let end = enter_pulse(1.0);
        assert_eq!(end.color, ENTER_COLORS[1]);
        assert!((end.alpha - 0.64).abs() < 0.001);

        let mid = enter_pulse(0.5);
        assert_eq!(mid.color, 0xFF3399E5);
        assert!((mid.alpha - 0.82).abs() < 0.001);
        assert_eq!(enter_pulse(1.5).color, mid.color);
        assert_eq!(enter_pulse(2.0).color, start.color);
    }

    #[test]
    fn el_estilo_solo_existe_mientras_espera() {
        let mut f = flow();
        assert!(f.enter_style().is_none());
        f.press();
        assert!(f.enter_style().is_some());
        f.press();
        assert!(f.enter_style().is_none());
    }

    #[test]
    fn lee_el_texto_de_la_intro() {
        let text = "uno--dos\r\n\nsin separador\ntres--cuatro--cinco\n";
        let pairs = parse_intro_text(text);
        assert_eq!(
            pairs,
            vec![("uno".into(), "dos".into()), ("tres".into(), "cuatro".into())]
        );
        assert_eq!(pick_pair(&pairs, 3), Some(&pairs[1]));
        assert_eq!(pick_pair(&[], 3), None);
    }

    #[test]
    fn entradas_invalidas_no_fallan() {
        let mut f = flow();
        assert!(f.update(f64::NAN, f32::NAN).is_empty());
        assert!(f.update(-5.0, -1.0).is_empty());
        let mut clock = BeatClock::new(102.0);
        assert_eq!(clock.advance(10_000.0).len(), 64);
    }
}
