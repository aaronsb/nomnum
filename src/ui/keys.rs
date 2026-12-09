//! Key → action mapping for every screen.
//!
//! Letters match either case. Keys held with Ctrl or Alt are ignored
//! (except Ctrl+C, which quits), and only key presses count: release and
//! repeat events from the kitty keyboard protocol are dropped.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::game::{Action, Dir, Phase};

/// Whether this event is a fresh key press (not a release or repeat).
pub fn is_press(key: &KeyEvent) -> bool {
    key.kind == KeyEventKind::Press
}

pub fn is_ctrl_c(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c' | 'C'))
}

/// The key as a lower-case letter, if it is a plain letter key.
fn letter(key: &KeyEvent) -> Option<char> {
    if key
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER)
    {
        return None;
    }
    match key.code {
        KeyCode::Char(c) => Some(c.to_ascii_lowercase()),
        _ => None,
    }
}

fn plain(key: &KeyEvent) -> bool {
    !key.modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER)
}

fn direction(key: &KeyEvent) -> Option<Dir> {
    if !plain(key) {
        return None;
    }
    match key.code {
        KeyCode::Up => Some(Dir::Up),
        KeyCode::Down => Some(Dir::Down),
        KeyCode::Left => Some(Dir::Left),
        KeyCode::Right => Some(Dir::Right),
        _ => match letter(key)? {
            'w' | 'k' => Some(Dir::Up),
            's' | 'j' => Some(Dir::Down),
            'a' | 'h' => Some(Dir::Left),
            'd' | 'l' => Some(Dir::Right),
            _ => None,
        },
    }
}

fn is_enter_or_space(key: &KeyEvent) -> bool {
    plain(key) && matches!(key.code, KeyCode::Enter | KeyCode::Char(' '))
}

fn is_back(key: &KeyEvent) -> bool {
    (plain(key) && key.code == KeyCode::Esc) || letter(key) == Some('q')
}

/// What a key does during play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayInput {
    Game(Action),
    /// M: background music on or off.
    ToggleMusic,
    /// N: sound effects on or off.
    ToggleSfx,
    /// Back to the menu (after a confirm).
    Quit,
}

/// Map a key during play. Space and Enter eat while playing; with an
/// overlay up (any other phase) they mean `Continue`; [`gate_keys`] then
/// narrows the gate box to Enter.
pub fn play_input(key: &KeyEvent, playing: bool) -> Option<PlayInput> {
    if let Some(dir) = direction(key) {
        return Some(PlayInput::Game(Action::Move(dir)));
    }
    if is_enter_or_space(key) {
        let action = if playing {
            Action::Eat
        } else {
            Action::Continue
        };
        return Some(PlayInput::Game(action));
    }
    if is_back(key) {
        return Some(PlayInput::Quit);
    }
    match letter(key)? {
        'p' => Some(PlayInput::Game(Action::TogglePause)),
        'x' => Some(PlayInput::Game(Action::ToggleMark)),
        'm' => Some(PlayInput::ToggleMusic),
        'n' => Some(PlayInput::ToggleSfx),
        _ => None,
    }
}

/// Keys in the gate box: Esc and Q close it, with no try, instead of
/// asking to quit, and only Enter takes the answer showing (the box says
/// so); Space does nothing there.
pub fn gate_keys(phase: &Phase, key: &KeyEvent, input: Option<PlayInput>) -> Option<PlayInput> {
    match (phase, input) {
        (Phase::Gate, Some(PlayInput::Quit)) => Some(PlayInput::Game(Action::Back)),
        (Phase::Gate, Some(PlayInput::Game(Action::Continue)))
            if !(plain(key) && key.code == KeyCode::Enter) =>
        {
            None
        }
        _ => input,
    }
}

/// Filter an action by phase, so the game only sees what makes sense now:
/// moves and eats only while playing, `Continue` only with an overlay up.
/// While paused, Space/Enter (`Continue`) also resume. In the gate box
/// `Continue` takes the answer showing and `Back` closes it; in the bonus
/// dash only moves count.
pub fn route_action(phase: &Phase, action: Action) -> Option<Action> {
    match (phase, action) {
        (Phase::Playing, Action::Continue | Action::Back) => None,
        (Phase::Playing, a) => Some(a),
        (Phase::Gate, Action::Back) => Some(Action::Back),
        (Phase::BonusDash, Action::Move(d)) => Some(Action::Move(d)),
        (Phase::BonusDash, _) => None,
        (Phase::Paused, Action::TogglePause | Action::Continue) => Some(Action::TogglePause),
        (Phase::Paused, _) => None,
        (Phase::GameOver, _) => None,
        (_, Action::Continue) => Some(Action::Continue),
        _ => None,
    }
}

/// Keys on the menus, lists and settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
}

pub fn menu_key(key: &KeyEvent) -> Option<MenuKey> {
    if is_enter_or_space(key) {
        return Some(MenuKey::Select);
    }
    if is_back(key) {
        return Some(MenuKey::Back);
    }
    Some(match direction(key)? {
        Dir::Up => MenuKey::Up,
        Dir::Down => MenuKey::Down,
        Dir::Left => MenuKey::Left,
        Dir::Right => MenuKey::Right,
    })
}

/// Answer to a yes/no question: Y or Enter is yes; N, Q or Esc is no.
pub fn confirm_key(key: &KeyEvent) -> Option<bool> {
    if plain(key) && key.code == KeyCode::Enter {
        return Some(true);
    }
    if plain(key) && key.code == KeyCode::Esc {
        return Some(false);
    }
    match letter(key)? {
        'y' => Some(true),
        'n' | 'q' => Some(false),
        _ => None,
    }
}

/// Typing a name for the high-score table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextKey {
    Char(char),
    Backspace,
    Done,
}

pub fn text_key(key: &KeyEvent) -> Option<TextKey> {
    if !plain(key) {
        return None;
    }
    match key.code {
        KeyCode::Enter | KeyCode::Esc => Some(TextKey::Done),
        KeyCode::Backspace => Some(TextKey::Backspace),
        KeyCode::Char(c) if c.is_alphanumeric() || " -_.'".contains(c) => Some(TextKey::Char(c)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEventState;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }
    fn ch(c: char) -> KeyEvent {
        key(KeyCode::Char(c))
    }
    fn with(code: KeyCode, mods: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, mods)
    }
    fn kind(code: KeyCode, kind: KeyEventKind) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind,
            state: KeyEventState::NONE,
        }
    }
    fn mv(d: Dir) -> Option<PlayInput> {
        Some(PlayInput::Game(Action::Move(d)))
    }

    #[test]
    fn arrows_wasd_and_hjkl_move() {
        for (k, d) in [
            (key(KeyCode::Up), Dir::Up),
            (key(KeyCode::Down), Dir::Down),
            (key(KeyCode::Left), Dir::Left),
            (key(KeyCode::Right), Dir::Right),
            (ch('w'), Dir::Up),
            (ch('a'), Dir::Left),
            (ch('s'), Dir::Down),
            (ch('d'), Dir::Right),
            (ch('k'), Dir::Up),
            (ch('h'), Dir::Left),
            (ch('j'), Dir::Down),
            (ch('l'), Dir::Right),
            (ch('W'), Dir::Up),
            (with(KeyCode::Char('L'), KeyModifiers::SHIFT), Dir::Right),
        ] {
            assert_eq!(play_input(&k, true), mv(d), "{k:?}");
        }
    }

    #[test]
    fn space_and_enter_eat_or_continue() {
        let eat = Some(PlayInput::Game(Action::Eat));
        let cont = Some(PlayInput::Game(Action::Continue));
        assert_eq!(play_input(&ch(' '), true), eat);
        assert_eq!(play_input(&key(KeyCode::Enter), true), eat);
        assert_eq!(play_input(&ch(' '), false), cont);
        assert_eq!(play_input(&key(KeyCode::Enter), false), cont);
    }

    #[test]
    fn pause_mute_quit() {
        let pause = Some(PlayInput::Game(Action::TogglePause));
        assert_eq!(play_input(&ch('p'), true), pause);
        assert_eq!(play_input(&ch('P'), false), pause);
        assert_eq!(play_input(&ch('m'), true), Some(PlayInput::ToggleMusic));
        assert_eq!(play_input(&ch('n'), true), Some(PlayInput::ToggleSfx));
        assert_eq!(play_input(&ch('q'), true), Some(PlayInput::Quit));
        assert_eq!(play_input(&ch('Q'), true), Some(PlayInput::Quit));
        assert_eq!(play_input(&key(KeyCode::Esc), true), Some(PlayInput::Quit));
        assert_eq!(play_input(&ch('z'), true), None);
        assert_eq!(play_input(&key(KeyCode::Tab), true), None);
    }

    #[test]
    fn x_crosses_out() {
        let mark = Some(PlayInput::Game(Action::ToggleMark));
        assert_eq!(play_input(&ch('x'), true), mark);
        assert_eq!(play_input(&ch('X'), true), mark);
        assert_eq!(
            play_input(&with(KeyCode::Char('x'), KeyModifiers::CONTROL), true),
            None
        );
        use Action::ToggleMark;
        assert_eq!(route_action(&Phase::Playing, ToggleMark), Some(ToggleMark));
        assert_eq!(route_action(&Phase::Paused, ToggleMark), None);
        assert_eq!(route_action(&Phase::LevelIntro, ToggleMark), None);
    }

    #[test]
    fn modified_keys_are_ignored() {
        assert_eq!(
            play_input(&with(KeyCode::Char('w'), KeyModifiers::CONTROL), true),
            None
        );
        assert_eq!(
            play_input(&with(KeyCode::Char('q'), KeyModifiers::ALT), true),
            None
        );
        assert_eq!(
            play_input(&with(KeyCode::Up, KeyModifiers::CONTROL), true),
            None
        );
        assert!(is_ctrl_c(&with(KeyCode::Char('c'), KeyModifiers::CONTROL)));
        assert!(!is_ctrl_c(&ch('c')));
    }

    #[test]
    fn only_presses_count() {
        assert!(is_press(&kind(KeyCode::Up, KeyEventKind::Press)));
        assert!(!is_press(&kind(KeyCode::Up, KeyEventKind::Release)));
        assert!(!is_press(&kind(KeyCode::Up, KeyEventKind::Repeat)));
    }

    #[test]
    fn routing_by_phase() {
        let up = Action::Move(Dir::Up);
        use Action::*;
        assert_eq!(route_action(&Phase::Playing, up), Some(up));
        assert_eq!(route_action(&Phase::Playing, Eat), Some(Eat));
        assert_eq!(
            route_action(&Phase::Playing, TogglePause),
            Some(TogglePause)
        );
        assert_eq!(route_action(&Phase::Playing, Continue), None);

        assert_eq!(route_action(&Phase::Paused, up), None);
        assert_eq!(route_action(&Phase::Paused, TogglePause), Some(TogglePause));
        assert_eq!(route_action(&Phase::Paused, Continue), Some(TogglePause));

        let explaining = Phase::Explaining("8+5 = 13, not 12.".into());
        for phase in [
            Phase::LevelIntro,
            explaining,
            Phase::LevelClear,
            Phase::Intermission,
        ] {
            assert_eq!(route_action(&phase, Continue), Some(Continue), "{phase:?}");
            assert_eq!(route_action(&phase, up), None, "{phase:?}");
            assert_eq!(route_action(&phase, TogglePause), None, "{phase:?}");
        }
        assert_eq!(route_action(&Phase::GameOver, Continue), None);
    }

    /// In the gate box Enter takes the answer showing, Space does nothing,
    /// and Esc or Q backs off, with no quit question; elsewhere Esc still
    /// asks to quit. In the bonus dash only moves count.
    #[test]
    fn gate_box_and_dash_keys() {
        use Action::*;
        let up = Move(Dir::Up);
        let esc = play_input(&key(KeyCode::Esc), false);
        let back = Some(PlayInput::Game(Back));
        let gate_key = |phase: &Phase, k: KeyEvent| gate_keys(phase, &k, play_input(&k, false));
        assert_eq!(gate_key(&Phase::Gate, key(KeyCode::Esc)), back);
        assert_eq!(gate_key(&Phase::Gate, ch('q')), back);
        assert_eq!(
            gate_key(&Phase::Playing, key(KeyCode::Esc)),
            Some(PlayInput::Quit)
        );
        let cont = Some(PlayInput::Game(Continue));
        assert_eq!(gate_key(&Phase::Gate, key(KeyCode::Enter)), cont);
        assert_eq!(gate_key(&Phase::Gate, ch(' ')), None, "Space does nothing");
        assert_eq!(gate_key(&Phase::Explaining("x".into()), ch(' ')), cont);
        assert_eq!(route_action(&Phase::Gate, Continue), Some(Continue));
        assert_eq!(route_action(&Phase::Gate, Back), Some(Back));
        assert_eq!(route_action(&Phase::Gate, up), None);
        assert_eq!(route_action(&Phase::Playing, Back), None);
        assert_eq!(route_action(&Phase::BonusDash, up), Some(up));
        for a in [Eat, Continue, TogglePause, ToggleMark, Back] {
            assert_eq!(route_action(&Phase::BonusDash, a), None, "{a:?}");
        }
    }

    #[test]
    fn menu_keys() {
        assert_eq!(menu_key(&key(KeyCode::Up)), Some(MenuKey::Up));
        assert_eq!(menu_key(&ch('j')), Some(MenuKey::Down));
        assert_eq!(menu_key(&ch('a')), Some(MenuKey::Left));
        assert_eq!(menu_key(&key(KeyCode::Right)), Some(MenuKey::Right));
        assert_eq!(menu_key(&key(KeyCode::Enter)), Some(MenuKey::Select));
        assert_eq!(menu_key(&ch(' ')), Some(MenuKey::Select));
        assert_eq!(menu_key(&key(KeyCode::Esc)), Some(MenuKey::Back));
        assert_eq!(menu_key(&ch('q')), Some(MenuKey::Back));
        assert_eq!(menu_key(&ch('z')), None);
    }

    #[test]
    fn confirm_keys() {
        assert_eq!(confirm_key(&ch('y')), Some(true));
        assert_eq!(confirm_key(&ch('Y')), Some(true));
        assert_eq!(confirm_key(&key(KeyCode::Enter)), Some(true));
        assert_eq!(confirm_key(&ch('n')), Some(false));
        assert_eq!(confirm_key(&ch('q')), Some(false));
        assert_eq!(confirm_key(&key(KeyCode::Esc)), Some(false));
        assert_eq!(confirm_key(&ch(' ')), None);
    }

    #[test]
    fn text_keys() {
        assert_eq!(text_key(&ch('q')), Some(TextKey::Char('q')));
        assert_eq!(text_key(&ch('Z')), Some(TextKey::Char('Z')));
        assert_eq!(text_key(&ch('7')), Some(TextKey::Char('7')));
        assert_eq!(text_key(&ch(' ')), Some(TextKey::Char(' ')));
        assert_eq!(text_key(&ch('/')), None);
        assert_eq!(text_key(&key(KeyCode::Backspace)), Some(TextKey::Backspace));
        assert_eq!(text_key(&key(KeyCode::Enter)), Some(TextKey::Done));
        assert_eq!(
            text_key(&with(KeyCode::Char('a'), KeyModifiers::CONTROL)),
            None
        );
    }
}
