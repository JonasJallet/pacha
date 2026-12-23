use super::states::Change;
use super::{Engine, Entry, Session, SessionState, attention_key, find_mut, waits};
use crate::card::on_one_line;
use crate::ids::{Nickname, SessionId};
use crate::text::{button_text, exact_name, folder_of, one_line, truncate, visible};
use crate::time::Millis;

const NAME_MAX: usize = 32;

pub(super) fn folder_name(session: &Session) -> String {
    let path = session.cwd.as_deref().unwrap_or_default();
    on_one_line(&folder_of(&exact_name(path)))
}

impl Engine {
    pub(super) fn name(&self, session: &Session) -> String {
        let own = folder_name(session);
        let folder = if own.is_empty() {
            "session".to_owned()
        } else {
            own
        };
        let twin = self
            .sessions
            .iter()
            .any(|other| other.id != session.id && folder_name(other) == folder);
        let number = session
            .derived_name
            .as_deref()
            .and_then(|name| name.rsplit_once('-'))
            .map(|(_, digits)| digits)
            .filter(|digits| {
                !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
            });
        let plain = match number {
            Some(number) if twin => format!("{folder} {number}"),
            _ => folder,
        };
        if self.env.discreet {
            return truncate(&plain, NAME_MAX);
        }
        if let Some(nickname) = self.nicknames.get(&session.id) {
            let joined = button_text(nickname.as_str());
            let shown = visible(&joined);
            return if shown == joined {
                shown
            } else {
                truncate(&shown, NAME_MAX)
            };
        }
        let given = session
            .given_name
            .as_deref()
            .or(session.title.as_deref())
            .or(session.ai_title.as_deref());
        truncate(
            &given.map_or(plain, |given| visible(&button_text(given))),
            NAME_MAX,
        )
    }

    pub fn set_nickname(&mut self, session_id: &SessionId, nickname: Option<Nickname>) {
        match nickname {
            Some(nickname) => {
                self.nicknames.insert(session_id.clone(), nickname);
            }
            None => {
                self.nicknames.remove(session_id);
            }
        }
    }

    pub fn session_title(&mut self, session_id: &SessionId, title: &str, at: Millis) {
        let Some(session) = find_mut(&mut self.sessions, session_id) else {
            return;
        };
        let clean = one_line(title);
        if !clean.is_empty() && session.ai_title.as_deref() != Some(clean.as_str()) {
            session.ai_title = Some(clean);
            self.evaluate(at);
        }
    }

    pub(super) fn mark_seen(&mut self, id: &SessionId, at: Millis) {
        if self.release_agents(id) {
            let back = Change::because("given back to the terminal");
            self.set_state(id, SessionState::Permission, at, back);
        }
        self.see(id, at);
    }

    pub(super) fn see(&mut self, id: &SessionId, at: Millis) {
        let Some(session) = find_mut(&mut self.sessions, id) else {
            return;
        };
        if !waits(session.state) && session.state != SessionState::Done {
            return;
        }
        session.seen = true;
        session.another_waits = false;
        self.drop_notice(&attention_key(id));
        self.hide_session(id, at);
        if let Some(session) = find_mut(&mut self.sessions, id)
            && session.state == SessionState::Done
        {
            session.state = SessionState::Idle;
        }
        self.log(Entry::Seen {
            at,
            session: id.clone(),
        });
    }
}
